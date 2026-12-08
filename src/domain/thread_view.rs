//! Thread rules that do not depend on the window: which replies may leave the
//! main conversation, who is in a thread, and which replies are new.
//!
//! Keybase has no threads of its own. A reply is an ordinary message that points
//! at an earlier one, and Zbase groups replies under the root they lead back to.
//! Everything here only changes what this app shows; nothing is sent.

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::domain::{
    ids::{ConversationId, MessageId, UserId},
    message::{MessageFragment, MessageRecord, MessageSendState},
};

const NON_TEXT_PLACEHOLDER_BODY: &str = "<non-text message>";

/// Orders message ids as Keybase numbers them, so "9" comes before "10".
pub fn compare_message_ids(left: &MessageId, right: &MessageId) -> Ordering {
    match (left.0.parse::<u64>().ok(), right.0.parse::<u64>().ok()) {
        (Some(l), Some(r)) => l.cmp(&r).then_with(|| left.0.cmp(&right.0)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => left.0.cmp(&right.0),
    }
}

fn same_user(left: &UserId, right: &UserId) -> bool {
    left.0.eq_ignore_ascii_case(&right.0)
}

/// The thread root a reply belongs to, when it is a reply at all.
pub fn reply_root(message: &MessageRecord) -> Option<&MessageId> {
    message.reply_to.as_ref()?;
    let root = message
        .thread_root_id
        .as_ref()
        .or(message.reply_to.as_ref())?;
    (*root != message.id).then_some(root)
}

/// A message the conversation shows as a message of its own: not a system
/// event, not a deletion, not the placeholder Keybase sends for content Zbase
/// cannot show.
fn renders_as_message(message: &MessageRecord) -> bool {
    if message.event.is_some() {
        return false;
    }
    let placeholder = message.attachments.is_empty()
        && message.link_previews.is_empty()
        && matches!(
            message.fragments.as_slice(),
            [MessageFragment::Text(text)] if text.trim() == NON_TEXT_PLACEHOLDER_BODY
        );
    !placeholder
}

/// The replies left out of the main conversation when the person has turned on
/// "Keep thread replies out of the conversation".
///
/// A reply leaves the conversation only while its thread can be reached from
/// it: its root is loaded in the same conversation and shown there as a
/// message (so it carries the "N replies" line), and the reply itself was sent.
/// A reply still sending or that failed stays in view, so a failure is never
/// hidden. Everything else shows as it always has.
pub fn replies_kept_out(messages: &[MessageRecord], keep_out: bool) -> HashSet<MessageId> {
    let mut kept_out = HashSet::new();
    if !keep_out {
        return kept_out;
    }
    let deleted: HashSet<&MessageId> = messages
        .iter()
        .filter_map(|message| match &message.event {
            Some(crate::domain::message::ChatEvent::MessageDeleted {
                target_message_id: Some(target),
            }) => Some(target),
            _ => None,
        })
        .collect();
    // A root must be a top-level message: a reply standing in as a root (its
    // real root was not cached when it arrived) does not carry the thread line.
    let shown_roots: HashSet<&MessageId> = messages
        .iter()
        .filter(|message| {
            message.reply_to.is_none()
                && renders_as_message(message)
                && !deleted.contains(&message.id)
        })
        .map(|message| &message.id)
        .collect();
    for message in messages {
        let Some(root) = reply_root(message) else {
            continue;
        };
        if !matches!(message.send_state, MessageSendState::Sent) {
            continue;
        }
        if !renders_as_message(message) || deleted.contains(&message.id) {
            continue;
        }
        if shown_roots.contains(root) && root_is_in_conversation(messages, root, message) {
            kept_out.insert(message.id.clone());
        }
    }
    kept_out
}

fn root_is_in_conversation(
    messages: &[MessageRecord],
    root: &MessageId,
    reply: &MessageRecord,
) -> bool {
    messages
        .iter()
        .any(|message| &message.id == root && message.conversation_id == reply.conversation_id)
}

fn mentions(message: &MessageRecord, me: &UserId) -> bool {
    message
        .fragments
        .iter()
        .any(|fragment| matches!(fragment, MessageFragment::Mention(user) if same_user(user, me)))
}

/// Whether the person is in this thread: they wrote the root or a reply, or a
/// message in it names them. "@channel" and "@here" do not count.
pub fn participates(root: &MessageRecord, replies: &[MessageRecord], me: &UserId) -> bool {
    std::iter::once(root)
        .chain(replies.iter())
        .any(|message| same_user(&message.author_id, me) || mentions(message, me))
}

/// Replies by other people after the last reply the person saw. With no mark
/// at all nothing counts as new: the app never invents unread replies.
pub fn new_reply_count(
    replies: &[MessageRecord],
    seen_mark: Option<&MessageId>,
    me: &UserId,
) -> usize {
    let Some(mark) = seen_mark else {
        return 0;
    };
    replies
        .iter()
        .filter(|reply| !same_user(&reply.author_id, me))
        .filter(|reply| compare_message_ids(&reply.id, mark).is_gt())
        .count()
}

/// New replies in one thread. With a mark stored on this computer, those after
/// it. With none, those sent after Zbase started keeping thread marks here, so
/// a thread nobody has opened since still shows replies that arrived since.
/// Keybase's read position is never used: opening a conversation moves it past
/// replies that, with the setting on, the person never saw.
pub fn thread_new_replies(
    replies: &[MessageRecord],
    stored_mark: Option<&MessageId>,
    tracking_started_ms: Option<i64>,
    me: &UserId,
) -> usize {
    if stored_mark.is_some() {
        return new_reply_count(replies, stored_mark, me);
    }
    let Some(started) = tracking_started_ms else {
        return 0;
    };
    replies
        .iter()
        .filter(|reply| !same_user(&reply.author_id, me))
        .filter(|reply| reply.timestamp_ms.is_some_and(|sent| sent > started))
        .count()
}

/// One thread the person is in, as read from this computer's cache.
#[derive(Clone, Debug)]
pub struct ThreadRead {
    pub conversation_id: ConversationId,
    pub root: MessageRecord,
    /// Replies that show as messages, oldest first.
    pub replies: Vec<MessageRecord>,
    pub new_replies: usize,
}

/// Everything one read of the Threads list found. `failed` counts threads that
/// were found but could not be read; they are never shown as "no threads".
#[derive(Clone, Debug, Default)]
pub struct ThreadsRead {
    pub threads: Vec<ThreadRead>,
    pub failed: usize,
}

/// Builds one thread from a cache read of its root and replies. `None` when
/// the root is missing, is itself a reply, or the person is not in the thread.
pub fn read_thread(
    conversation_id: &ConversationId,
    root_id: &MessageId,
    messages: Vec<MessageRecord>,
    stored_mark: Option<&MessageId>,
    tracking_started_ms: Option<i64>,
    me: &UserId,
) -> Option<ThreadRead> {
    let mut root = None;
    let mut replies = Vec::new();
    for message in messages {
        if &message.conversation_id != conversation_id {
            continue;
        }
        if &message.id == root_id {
            root = Some(message);
        } else if matches!(message.send_state, MessageSendState::Sent)
            && renders_as_message(&message)
        {
            replies.push(message);
        }
    }
    let root = root?;
    if root.reply_to.is_some() || !renders_as_message(&root) || replies.is_empty() {
        return None;
    }
    if !participates(&root, &replies, me) {
        return None;
    }
    replies.sort_by(|left, right| compare_message_ids(&left.id, &right.id));
    let new_replies = thread_new_replies(&replies, stored_mark, tracking_started_ms, me);
    Some(ThreadRead {
        conversation_id: conversation_id.clone(),
        root,
        replies,
        new_replies,
    })
}

/// The newest reply id among these, to store as the thread's mark.
pub fn newest_reply_id(replies: &[MessageRecord]) -> Option<&MessageId> {
    replies
        .iter()
        .map(|reply| &reply.id)
        .max_by(|left, right| compare_message_ids(left, right))
}

/// The mark to store after a thread was read: the newest message Keybase has
/// given a number to. Messages still sending, or that failed, never become the
/// mark, since their ids are local and would sort past every real reply.
pub fn seen_mark_after_load(messages: &[MessageRecord]) -> Option<&MessageId> {
    let sent: Vec<&MessageRecord> = messages
        .iter()
        .filter(|message| {
            matches!(message.send_state, MessageSendState::Sent)
                && message.id.0.parse::<u64>().is_ok()
        })
        .collect();
    sent.into_iter()
        .map(|message| &message.id)
        .max_by(|left, right| compare_message_ids(left, right))
}

/// A plain sent text message, for tests.
#[cfg(test)]
pub fn test_message(conversation_id: &str, id: &str, author: &str) -> MessageRecord {
    MessageRecord {
        id: MessageId::new(id),
        conversation_id: ConversationId::new(conversation_id),
        author_id: UserId::new(author),
        bot_username: None,
        reply_to: None,
        thread_root_id: Some(MessageId::new(id)),
        timestamp_ms: id
            .parse::<i64>()
            .ok()
            .map(|n| 1_765_000_000_000 + n * 60_000),
        event: None,
        link_previews: Vec::new(),
        permalink: String::new(),
        fragments: vec![MessageFragment::Text(format!("message {id}"))],
        source_text: None,
        attachments: Vec::new(),
        reactions: Vec::new(),
        thread_reply_count: 0,
        send_state: MessageSendState::Sent,
        edited: None,
    }
}

/// A sent reply to `parent` in thread `root`, for tests.
#[cfg(test)]
pub fn test_reply(
    conversation_id: &str,
    id: &str,
    author: &str,
    parent: &str,
    root: &str,
) -> MessageRecord {
    let mut reply = test_message(conversation_id, id, author);
    reply.reply_to = Some(MessageId::new(parent));
    reply.thread_root_id = Some(MessageId::new(root));
    reply
}

#[cfg(test)]
#[path = "thread_view_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "thread_view_refusal_tests.rs"]
mod refusal_tests;

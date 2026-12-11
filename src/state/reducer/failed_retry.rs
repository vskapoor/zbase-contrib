//! Slackbase: "Retry" on a message that did not send.
//!
//! The resend is worked out from the store's own copy of the failed message,
//! never from what a view last drew, so the copy that is removed is the one
//! that was resent. A failed message is removed only once its resend has
//! started; when it cannot start, it stays "Not sent" and the person is told
//! why in plain words.

use super::{
    AttachmentSource, DraftKey, MessageFragment, MessageId, MessageRecord, MessageSendState,
    UiState,
};

/// What the person sees on Retry of a failed thread reply whose thread is not open.
pub(crate) const OPEN_THREAD_TO_RETRY: &str = "Open its thread to send this again.";
/// What the person sees when a failed file cannot be sent again from where it was chosen.
pub(crate) const FILE_CANNOT_BE_RESENT: &str =
    "Couldn't send this file again. Attach it again to send it.";
/// What the person sees once Retry of a file first sent from a thread has
/// started (it may still fail, so "sending", not "sent").
pub(crate) const THREAD_FILE_SENT_TO_CONVERSATION: &str =
    "Sending again in the conversation. Keybase can't put files in a thread.";
/// What the person sees when a resend could not start for any other reason.
pub(crate) const RETRY_DID_NOT_START: &str = "Couldn't send this again. It's kept here, not sent.";

/// The resend of one failed message: as typed, to where it was sent.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum FailedResend {
    Text {
        key: DraftKey,
        text: String,
    },
    File {
        key: DraftKey,
        local_path: String,
        filename: String,
        caption: String,
    },
}

/// Why Retry does not resend a message now.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RetryRefusal {
    /// Not a failed message in the open conversation or thread; nothing to do.
    NotFailed,
    /// A failed text reply; its thread must be open to send it there.
    OpenThread,
    /// A failed message with a file that is not known by path.
    CannotResend,
    /// A failed message whose words can't be rebuilt exactly as typed.
    WordsUnknown,
}

impl RetryRefusal {
    /// What the person is told, if anything.
    pub(crate) fn words(&self) -> Option<&'static str> {
        match self {
            Self::NotFailed => None,
            Self::OpenThread => Some(OPEN_THREAD_TO_RETRY),
            Self::CannotResend => Some(FILE_CANNOT_BE_RESENT),
            Self::WordsUnknown => Some(RETRY_DID_NOT_START),
        }
    }
}

/// The failed message with this id, in the open conversation or its open thread.
fn failed_message<'a>(state: &'a UiState, message_id: &MessageId) -> Option<&'a MessageRecord> {
    let open = state.timeline.conversation_id.as_ref()?;
    state
        .timeline
        .messages
        .iter()
        .chain(&state.thread.replies)
        .find(|message| message.id == *message_id)
        .filter(|message| {
            message.send_state == MessageSendState::Failed && message.conversation_id == *open
        })
}

/// Whether the store still holds this message as not sent.
pub(crate) fn is_still_failed(state: &UiState, message_id: &MessageId) -> bool {
    failed_message(state, message_id).is_some()
}

/// What Retry would send for this message, or why it cannot.
pub(super) fn failed_message_retry(
    state: &UiState,
    message_id: &MessageId,
) -> Result<FailedResend, RetryRefusal> {
    let message = failed_message(state, message_id).ok_or(RetryRefusal::NotFailed)?;
    let conversation = DraftKey::Conversation(message.conversation_id.clone());
    let text = typed_text(message).ok_or(RetryRefusal::WordsUnknown)?;
    match message.attachments.first() {
        // A message with a file never falls back to posting its caption alone.
        // A file always goes to the conversation, even one first sent from a
        // thread: Keybase gives only text a reply target, so no file can be in
        // a thread (`handleReplyTo` in Keybase's go/chat/sender.go).
        Some(attachment) => match &attachment.source {
            Some(AttachmentSource::LocalPath(path)) if !path.trim().is_empty() => {
                Ok(FailedResend::File {
                    key: conversation,
                    local_path: path.clone(),
                    filename: attachment.name.clone(),
                    caption: text,
                })
            }
            _ => Err(RetryRefusal::CannotResend),
        },
        None if text.is_empty() => Err(RetryRefusal::WordsUnknown),
        None => {
            let key = match &message.thread_root_id {
                // A reply is resent only into its own thread while it is open:
                // the only place a reply can go. Keybase numbers messages per
                // conversation, so the conversation must match as well as the root.
                Some(root) if state.thread.root_message_id.as_ref() == Some(root) => {
                    DraftKey::Thread {
                        conversation_id: message.conversation_id.clone(),
                        root_id: root.clone(),
                    }
                }
                Some(_) => return Err(RetryRefusal::OpenThread),
                None => conversation,
            };
            Ok(FailedResend::Text { key, text })
        }
    }
}

/// Whether this failed message is a file first sent from a thread, which
/// Retry sends to the conversation instead (the person is told so).
pub(crate) fn is_failed_thread_file(state: &UiState, message_id: &MessageId) -> bool {
    failed_message(state, message_id)
        .is_some_and(|message| message.thread_root_id.is_some() && !message.attachments.is_empty())
}

/// The words exactly as typed (mentions, links and emoji survive). A message
/// without them is rebuilt from its pieces only when every piece is plain
/// words; otherwise `None`, so a mention or channel is never silently dropped.
fn typed_text(message: &MessageRecord) -> Option<String> {
    if let Some(text) = &message.source_text {
        return Some(text.trim().to_string());
    }
    let pieces = message
        .fragments
        .iter()
        .map(|fragment| match fragment {
            MessageFragment::Text(value)
            | MessageFragment::InlineCode(value)
            | MessageFragment::Code { text: value, .. }
            | MessageFragment::Quote(value) => Some(value.as_str()),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(pieces.join("\n").trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::{FILE_CANNOT_BE_RESENT, OPEN_THREAD_TO_RETRY, RetryRefusal};
    use crate::domain::ids::UserId;

    const CONV: &str = "kb_conv:made_up";

    fn conv() -> ConversationId {
        ConversationId::new(CONV)
    }

    /// A fresh state with the made-up channel on screen.
    fn state_in_channel() -> UiState {
        let mut state = UiState::default();
        reduce_ui_action(
            &mut state,
            UiAction::Navigate(Route::Channel {
                workspace_id: WorkspaceId::new("ws_made_up"),
                channel_id: ChannelId::new(CONV),
            }),
        );
        assert_eq!(state.timeline.conversation_id, Some(conv()));
        state
    }

    fn message(id: &str, root: Option<&str>, state: MessageSendState) -> MessageRecord {
        MessageRecord {
            bot_username: None,
            id: MessageId::new(id),
            conversation_id: conv(),
            author_id: UserId::new("alice_example"),
            reply_to: root.map(MessageId::new),
            thread_root_id: root.map(MessageId::new),
            timestamp_ms: Some(1_000),
            event: None,
            link_previews: Vec::new(),
            permalink: String::new(),
            fragments: vec![MessageFragment::Text("for Monday".into())],
            source_text: Some("@bob see :tada: https://example.test".into()),
            attachments: Vec::new(),
            reactions: Vec::new(),
            thread_reply_count: 0,
            send_state: state,
            edited: None,
        }
    }

    fn with_file(mut message: MessageRecord, path: Option<&str>) -> MessageRecord {
        message.attachments = vec![AttachmentSummary {
            name: "made-up plan.pdf".into(),
            source: path.map(|path| AttachmentSource::LocalPath(path.into())),
            ..AttachmentSummary::default()
        }];
        message
    }

    /// Puts a failed message where the store keeps it: the conversation, and
    /// for a reply also the thread while that thread is open.
    fn add(state: &mut UiState, message: MessageRecord) {
        if message.thread_root_id.is_some()
            && message.thread_root_id == state.thread.root_message_id
        {
            state.thread.replies.push(message.clone());
        }
        state.timeline.messages.push(message);
    }

    fn open_thread(state: &mut UiState, root: &str) {
        reduce_ui_action(
            state,
            UiAction::OpenThread {
                root_id: MessageId::new(root),
            },
        );
    }

    fn retry(state: &mut UiState, id: &str) -> ReducerOutput {
        reduce_ui_action(
            state,
            UiAction::RetryFailedMessage {
                message_id: MessageId::new(id),
            },
        )
    }

    fn held(state: &UiState, id: &str) -> usize {
        state
            .timeline
            .messages
            .iter()
            .chain(&state.thread.replies)
            .filter(|message| message.id.0 == id)
            .count()
    }

    fn pending(state: &UiState) -> Vec<&MessageRecord> {
        state
            .timeline
            .messages
            .iter()
            .filter(|message| message.send_state == MessageSendState::Pending)
            .collect()
    }

    fn assert_kept(state: &mut UiState, id: &str, refusal: RetryRefusal, context: &str) {
        let before = state.timeline.messages.len();
        let output = retry(state, id);
        assert!(output.effects.is_empty(), "{context}: {:?}", output.effects);
        assert!(
            held(state, id) >= 1,
            "{context}: the failed copy was dropped"
        );
        assert!(is_still_failed(state, &MessageId::new(id)), "{context}");
        assert_eq!(state.timeline.messages.len(), before, "{context}");
        assert_eq!(
            retry_refusal(state, &MessageId::new(id)),
            Some(refusal),
            "{context}"
        );
    }

    #[test]
    fn retry_of_failed_text_resends_it_as_typed_then_removes_the_failed_copy() {
        let mut state = state_in_channel();
        add(
            &mut state,
            message("local:7", None, MessageSendState::Failed),
        );
        // Something half-typed in the message box is not touched.
        let draft = DraftKey::Conversation(conv());
        reduce_ui_action(
            &mut state,
            UiAction::UpdateDraft {
                key: draft.clone(),
                text: "half typed".into(),
            },
        );
        let output = retry(&mut state, "local:7");
        let [
            Effect::Backend(BackendCommand::SendMessage {
                draft_key,
                conversation_id,
                text,
                reply_to,
                ..
            }),
        ] = output.effects.as_slice()
        else {
            panic!("one text send: {:?}", output.effects);
        };
        assert_eq!(draft_key, &draft);
        assert_eq!(conversation_id, &conv());
        assert_eq!(text, "@bob see :tada: https://example.test");
        assert_eq!(reply_to, &None);
        assert_eq!(held(&state, "local:7"), 0, "replaced by the resend");
        assert_eq!(pending(&state).len(), 1, "the resend shows as sending");
        assert_eq!(
            state.drafts.get(&draft).map(|d| d.text.as_str()),
            Some("half typed")
        );
        assert_eq!(
            retry_refusal(&state, &MessageId::new("local:7")),
            Some(RetryRefusal::NotFailed)
        );
    }

    #[test]
    fn retry_of_a_failed_file_resends_the_file_with_its_caption() {
        let mut state = state_in_channel();
        let path = "/Users/someone/Downloads/made-up plan.pdf";
        add(
            &mut state,
            with_file(
                message("local:7", None, MessageSendState::Failed),
                Some(path),
            ),
        );
        let output = retry(&mut state, "local:7");
        let [
            Effect::Backend(BackendCommand::SendAttachment {
                draft_key,
                local_path,
                filename,
                caption,
                ..
            }),
        ] = output.effects.as_slice()
        else {
            panic!("one file send: {:?}", output.effects);
        };
        assert_eq!(draft_key, &DraftKey::Conversation(conv()));
        assert_eq!(local_path, path);
        assert_eq!(filename, "made-up plan.pdf");
        assert_eq!(caption, "@bob see :tada: https://example.test");
        assert_eq!(held(&state, "local:7"), 0);
        assert_eq!(pending(&state).len(), 1);
    }

    #[test]
    fn retry_of_a_file_without_a_caption_still_resends_it() {
        let mut state = state_in_channel();
        let mut failed = with_file(
            message("local:7", None, MessageSendState::Failed),
            Some("/x/a.png"),
        );
        failed.source_text = None;
        failed.fragments.clear();
        add(&mut state, failed);
        let output = retry(&mut state, "local:7");
        assert!(matches!(
            output.effects.as_slice(),
            [Effect::Backend(BackendCommand::SendAttachment { caption, .. })] if caption.is_empty()
        ));
        assert_eq!(held(&state, "local:7"), 0);
    }

    #[test]
    fn retry_of_a_failed_text_reply_goes_back_into_its_open_thread() {
        let mut state = state_in_channel();
        open_thread(&mut state, "41");
        add(
            &mut state,
            message("42", Some("41"), MessageSendState::Sent),
        );
        add(
            &mut state,
            message("local:7", Some("41"), MessageSendState::Failed),
        );
        assert!(!is_failed_thread_file(&state, &MessageId::new("local:7")));
        let output = retry(&mut state, "local:7");
        let [
            Effect::Backend(BackendCommand::SendMessage {
                draft_key,
                reply_to,
                ..
            }),
        ] = output.effects.as_slice()
        else {
            panic!("one text send: {:?}", output.effects);
        };
        assert_eq!(
            draft_key,
            &DraftKey::Thread {
                conversation_id: conv(),
                root_id: MessageId::new("41"),
            }
        );
        // Keybase's newest reply, never the copy only this machine has.
        assert_eq!(reply_to, &Some(MessageId::new("42")));
        assert_eq!(held(&state, "local:7"), 0);
        assert_eq!(
            state
                .thread
                .replies
                .iter()
                .filter(|reply| reply.send_state == MessageSendState::Pending)
                .count(),
            1,
            "the resend shows in the thread"
        );
    }

    /// Keybase can't put a file in a thread, so a failed file first sent from a
    /// thread is resent to the conversation, whichever thread is open, and
    /// shows there, never in a thread.
    #[test]
    fn retry_of_a_failed_thread_file_goes_to_the_conversation() {
        for thread_now in [Some("41"), Some("99"), None] {
            let mut state = state_in_channel();
            open_thread(&mut state, "41");
            add(
                &mut state,
                with_file(
                    message("local:7", Some("41"), MessageSendState::Failed),
                    Some("/x/plan.pdf"),
                ),
            );
            match thread_now {
                Some(root) => open_thread(&mut state, root),
                None => {
                    reduce_ui_action(&mut state, UiAction::CloseRightPane);
                }
            }
            let context = format!("thread now {thread_now:?}");
            assert!(
                is_failed_thread_file(&state, &MessageId::new("local:7")),
                "{context}"
            );
            let output = retry(&mut state, "local:7");
            let [
                Effect::Backend(BackendCommand::SendAttachment {
                    draft_key,
                    conversation_id,
                    local_path,
                    ..
                }),
            ] = output.effects.as_slice()
            else {
                panic!("{context}: one file send: {:?}", output.effects);
            };
            assert_eq!(draft_key, &DraftKey::Conversation(conv()), "{context}");
            assert_eq!(conversation_id, &conv(), "{context}");
            assert_eq!(local_path, "/x/plan.pdf", "{context}");
            assert_eq!(held(&state, "local:7"), 0, "{context}");
            let sending = pending(&state);
            assert_eq!(sending.len(), 1, "{context}");
            assert_eq!(
                sending[0].thread_root_id, None,
                "{context}: not in a thread"
            );
            assert!(
                state
                    .thread
                    .replies
                    .iter()
                    .all(|reply| reply.send_state != MessageSendState::Pending),
                "{context}: nothing shows as sending in the thread"
            );
        }
    }

    /// The fault from the upload review: the failed copy went before the
    /// resend was known to start. A text reply whose thread is no longer the
    /// open one cannot be sent, so it must stay, "Not sent", with words.
    #[test]
    fn a_reply_that_cannot_be_resent_stays_not_sent() {
        for thread_now in [None, Some("99")] {
            let mut state = state_in_channel();
            open_thread(&mut state, "41");
            add(
                &mut state,
                message("local:7", Some("41"), MessageSendState::Failed),
            );
            match thread_now {
                Some(other) => open_thread(&mut state, other),
                None => {
                    reduce_ui_action(&mut state, UiAction::CloseRightPane);
                }
            }
            let context = format!("thread now {thread_now:?}");
            assert_kept(&mut state, "local:7", RetryRefusal::OpenThread, &context);
            assert_eq!(RetryRefusal::OpenThread.words(), Some(OPEN_THREAD_TO_RETRY));
        }
    }

    #[test]
    fn a_file_not_known_by_path_stays_and_never_goes_as_its_caption_alone() {
        for path in [None, Some("   ")] {
            let mut state = state_in_channel();
            add(
                &mut state,
                with_file(message("local:7", None, MessageSendState::Failed), path),
            );
            assert_kept(
                &mut state,
                "local:7",
                RetryRefusal::CannotResend,
                &format!("{path:?}"),
            );
        }
        assert_eq!(
            RetryRefusal::CannotResend.words(),
            Some(FILE_CANNOT_BE_RESENT)
        );
    }

    /// Without the words as typed, a message is rebuilt only from plain words;
    /// one with a mention stays rather than going out with the mention gone.
    #[test]
    fn a_message_whose_words_cannot_be_rebuilt_stays_not_sent() {
        let mut state = state_in_channel();
        let mut failed = message("local:7", None, MessageSendState::Failed);
        failed.source_text = None;
        failed.fragments = vec![
            MessageFragment::Mention(UserId::new("devon")),
            MessageFragment::Text(" see the checklist".into()),
        ];
        add(&mut state, failed);
        assert_kept(&mut state, "local:7", RetryRefusal::WordsUnknown, "mention");
        assert_eq!(
            RetryRefusal::WordsUnknown.words(),
            Some(super::RETRY_DID_NOT_START)
        );

        let mut state = state_in_channel();
        let mut plain = message("local:8", None, MessageSendState::Failed);
        plain.source_text = None;
        add(&mut state, plain);
        let output = retry(&mut state, "local:8");
        assert!(matches!(
            output.effects.as_slice(),
            [Effect::Backend(BackendCommand::SendMessage { text, .. })] if text == "for Monday"
        ));
    }

    #[test]
    fn only_a_failed_message_in_the_open_conversation_is_retried() {
        for send_state in [MessageSendState::Sent, MessageSendState::Pending] {
            let mut state = state_in_channel();
            add(&mut state, message("local:7", None, send_state.clone()));
            let output = retry(&mut state, "local:7");
            assert!(output.effects.is_empty(), "{send_state:?}");
            assert_eq!(held(&state, "local:7"), 1, "{send_state:?}");
            assert_eq!(
                retry_refusal(&state, &MessageId::new("local:7")),
                Some(RetryRefusal::NotFailed)
            );
            assert_eq!(RetryRefusal::NotFailed.words(), None, "nothing to tell");
        }
        // A failed message from another conversation is never sent here.
        let mut state = state_in_channel();
        let mut elsewhere = message("local:7", None, MessageSendState::Failed);
        elsewhere.conversation_id = ConversationId::new("kb_conv:other");
        add(&mut state, elsewhere);
        assert!(retry(&mut state, "local:7").effects.is_empty());
        assert_eq!(held(&state, "local:7"), 1);
    }
}

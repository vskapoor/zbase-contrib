// Refusal tests for G3 (Slack-like threads), written from the contract before
// the code existed. Contract lines: F1, F6, E2, E4.
//
// Included from `src/domain/thread_view.rs` as:
//   #[cfg(test)]
//   #[path = "thread_view_refusal_tests.rs"]
//   mod refusal_tests;
//
// The builder may add tests elsewhere but may not weaken or remove these.

#![allow(clippy::useless_vec)]

use super::*;
use crate::domain::{
    ids::{ConversationId, MessageId, UserId},
    message::{BroadcastKind, ChatEvent, MessageFragment, MessageRecord, MessageSendState},
};
use std::collections::HashSet;

const CONVERSATION: &str = "conv-garden";

fn id(value: &str) -> MessageId {
    MessageId::new(value)
}

fn user(name: &str) -> UserId {
    UserId::new(name)
}

/// An ordinary sent message that starts no thread and answers nothing.
fn message(message_id: &str, author: &str) -> MessageRecord {
    MessageRecord {
        id: id(message_id),
        conversation_id: ConversationId::new(CONVERSATION),
        author_id: user(author),
        bot_username: None,
        reply_to: None,
        thread_root_id: None,
        timestamp_ms: message_id.parse::<i64>().ok().map(|n| n * 1_000),
        event: None,
        link_previews: Vec::new(),
        permalink: format!("keybase://chat/{CONVERSATION}/{message_id}"),
        fragments: vec![MessageFragment::Text(format!("message {message_id}"))],
        source_text: None,
        attachments: Vec::new(),
        reactions: Vec::new(),
        thread_reply_count: 0,
        send_state: MessageSendState::Sent,
        edited: None,
    }
}

/// A sent reply answering the root directly.
fn reply(message_id: &str, author: &str, root: &str) -> MessageRecord {
    nested_reply(message_id, author, root, root)
}

/// A sent reply in `root`'s thread that answers `parent` (a reply to a reply
/// when `parent` differs from `root`).
fn nested_reply(message_id: &str, author: &str, root: &str, parent: &str) -> MessageRecord {
    let mut record = message(message_id, author);
    record.reply_to = Some(id(parent));
    record.thread_root_id = Some(id(root));
    record
}

fn with_state(mut record: MessageRecord, send_state: MessageSendState) -> MessageRecord {
    record.send_state = send_state;
    record
}

fn with_event(mut record: MessageRecord, event: ChatEvent) -> MessageRecord {
    record.event = Some(event);
    record.fragments = Vec::new();
    record
}

fn with_fragments(mut record: MessageRecord, fragments: Vec<MessageFragment>) -> MessageRecord {
    record.fragments = fragments;
    record
}

fn ids(values: &[&str]) -> HashSet<MessageId> {
    values.iter().map(|value| id(value)).collect()
}

// ---------------------------------------------------------------------------
// F1: a reply is never hidden from both the thread and the conversation.
// ---------------------------------------------------------------------------

#[test]
fn f1_setting_off_keeps_nothing_out() {
    let messages = vec![
        message("10", "maya"),
        reply("11", "theo", "10"),
        reply("12", "maya", "10"),
        nested_reply("13", "theo", "10", "11"),
        message("14", "theo"),
    ];
    assert!(replies_kept_out(&messages, false).is_empty());
}

#[test]
fn f1_setting_off_keeps_nothing_out_of_an_empty_conversation_either_way() {
    assert!(replies_kept_out(&[], false).is_empty());
    assert!(replies_kept_out(&[], true).is_empty());
}

#[test]
fn f1_sent_reply_with_its_root_loaded_is_the_only_thing_kept_out() {
    let messages = vec![
        message("10", "maya"),
        reply("11", "theo", "10"),
        message("12", "theo"),
        reply("13", "maya", "10"),
    ];
    assert_eq!(replies_kept_out(&messages, true), ids(&["11", "13"]));
}

#[test]
fn f1_pending_reply_is_never_kept_out() {
    let messages = vec![
        message("10", "maya"),
        with_state(reply("11", "theo", "10"), MessageSendState::Pending),
    ];
    assert!(replies_kept_out(&messages, true).is_empty());
}

#[test]
fn f1_failed_reply_is_never_kept_out() {
    let messages = vec![
        message("10", "maya"),
        with_state(reply("11", "theo", "10"), MessageSendState::Failed),
    ];
    assert!(replies_kept_out(&messages, true).is_empty());
}

#[test]
fn f1_pending_and_failed_replies_stay_while_sent_siblings_are_kept_out() {
    let messages = vec![
        message("10", "maya"),
        reply("11", "theo", "10"),
        with_state(reply("12", "theo", "10"), MessageSendState::Failed),
        with_state(reply("13", "maya", "10"), MessageSendState::Pending),
    ];
    assert_eq!(replies_kept_out(&messages, true), ids(&["11"]));
}

#[test]
fn f1_reply_whose_root_is_older_than_the_loaded_slice_is_never_kept_out() {
    // Root "5" was sent before the oldest loaded message.
    let messages = vec![
        message("10", "maya"),
        reply("11", "theo", "5"),
        reply("12", "maya", "5"),
    ];
    assert!(replies_kept_out(&messages, true).is_empty());
}

#[test]
fn f1_reply_in_a_slice_holding_only_replies_is_never_kept_out() {
    let messages = vec![reply("11", "theo", "5")];
    assert!(replies_kept_out(&messages, true).is_empty());
}

#[test]
fn f1_reply_to_a_root_shown_as_a_deleted_row_is_never_kept_out() {
    // The root's own row has become "message deleted".
    for target in [None, Some(id("10"))] {
        let messages = vec![
            with_event(
                message("10", "maya"),
                ChatEvent::MessageDeleted {
                    target_message_id: target,
                },
            ),
            reply("11", "theo", "10"),
        ];
        assert!(replies_kept_out(&messages, true).is_empty());
    }
}

#[test]
fn f1_reply_whose_root_a_later_deleted_row_points_at_is_never_kept_out() {
    // The root's row is still in the slice, but a deletion row names it.
    let messages = vec![
        message("10", "maya"),
        reply("11", "theo", "10"),
        with_event(
            message("12", "maya"),
            ChatEvent::MessageDeleted {
                target_message_id: Some(id("10")),
            },
        ),
    ];
    assert!(replies_kept_out(&messages, true).is_empty());
}

#[test]
fn f1_deleted_row_for_another_message_does_not_show_or_hide_anything_extra() {
    let messages = vec![
        message("10", "maya"),
        reply("11", "theo", "10"),
        message("12", "theo"),
        with_event(
            message("13", "theo"),
            ChatEvent::MessageDeleted {
                target_message_id: Some(id("12")),
            },
        ),
    ];
    let kept_out = replies_kept_out(&messages, true);
    assert!(!kept_out.contains(&id("12")));
    assert!(!kept_out.contains(&id("13")));
    assert!(!kept_out.contains(&id("10")));
}

#[test]
fn f1_reply_to_a_system_event_root_is_never_kept_out() {
    let events = vec![
        ChatEvent::MemberJoined,
        ChatEvent::MemberLeft,
        ChatEvent::AvatarChanged,
        ChatEvent::HistoryCleared,
        ChatEvent::ChannelRenamed {
            new_name: "orchard".into(),
        },
        ChatEvent::MessagePinned {
            target_message_id: Some(id("3")),
        },
        ChatEvent::Other {
            text: "something happened".into(),
        },
    ];
    for event in events {
        let messages = vec![
            with_event(message("10", "maya"), event.clone()),
            reply("11", "theo", "10"),
        ];
        assert!(
            replies_kept_out(&messages, true).is_empty(),
            "a reply under a {event:?} row would have no reply line to open"
        );
    }
}

#[test]
fn f1_nested_reply_is_kept_out_when_its_thread_root_is_loaded() {
    let messages = vec![
        message("10", "maya"),
        reply("11", "theo", "10"),
        nested_reply("12", "maya", "10", "11"),
        nested_reply("13", "theo", "10", "12"),
    ];
    assert_eq!(replies_kept_out(&messages, true), ids(&["11", "12", "13"]));
}

#[test]
fn f1_nested_reply_is_not_kept_out_when_its_thread_root_is_not_loaded() {
    // The reply it answers ("11") is loaded, but the thread's root ("5") is not.
    let messages = vec![
        message("10", "maya"),
        reply("11", "theo", "5"),
        nested_reply("12", "maya", "5", "11"),
    ];
    assert!(replies_kept_out(&messages, true).is_empty());
}

#[test]
fn f1_nested_reply_is_not_kept_out_when_only_its_parent_reply_is_missing_root() {
    // "12" answers "11"; "11" is itself absent and the root "5" is absent.
    let messages = vec![message("10", "maya"), nested_reply("12", "maya", "5", "11")];
    assert!(replies_kept_out(&messages, true).is_empty());
}

// F1 after the challenge (8 December 2026): a reply is kept out only when its
// root is a top-level message. A root that is itself a reply is not one.

/// A message that is named as a thread's root but itself answers `parent`.
fn reply_root(message_id: &str, author: &str, parent: &str) -> MessageRecord {
    let mut record = message(message_id, author);
    record.reply_to = Some(id(parent));
    record
}

#[test]
fn f1_reply_whose_root_is_itself_a_reply_is_never_kept_out() {
    // "20" answers "10" yet is named as the root of "21" and "22".
    let messages = vec![
        message("10", "maya"),
        reply_root("20", "theo", "10"),
        reply("21", "maya", "20"),
        nested_reply("22", "theo", "20", "21"),
    ];
    let kept_out = replies_kept_out(&messages, true);
    assert!(!kept_out.contains(&id("21")));
    assert!(!kept_out.contains(&id("22")));
}

#[test]
fn f1_reply_whose_reply_root_is_loaded_and_shown_is_never_kept_out() {
    // The reply-root "20" stays in the conversation itself (its own root "5"
    // is older than the slice), so it is loaded and shown, and still its
    // replies are not kept out.
    let messages = vec![
        nested_reply("20", "theo", "5", "5"),
        reply("21", "maya", "20"),
        reply("22", "theo", "20"),
    ];
    assert!(replies_kept_out(&messages, true).is_empty());
}

#[test]
fn f1_reply_whose_reply_root_answers_a_missing_message_is_never_kept_out() {
    // The reply-root carries only `reply_to` and what it answers is not loaded.
    let messages = vec![reply_root("20", "theo", "5"), reply("21", "maya", "20")];
    assert!(replies_kept_out(&messages, true).is_empty());
}

#[test]
fn f1_reply_whose_reply_root_is_kept_out_itself_is_never_kept_out() {
    // "20" is a sent reply in "10"'s thread and may be kept out; "21" names
    // "20" as its root, so "21" must stay in the conversation, or it would
    // sit under a row that is not shown.
    let messages = vec![
        message("10", "maya"),
        reply("20", "theo", "10"),
        reply("21", "maya", "20"),
    ];
    let kept_out = replies_kept_out(&messages, true);
    assert!(!kept_out.contains(&id("21")));
    assert!(!kept_out.contains(&id("10")));
}

#[test]
fn f1_reply_root_in_one_thread_does_not_change_a_top_level_thread_beside_it() {
    let messages = vec![
        message("10", "maya"),
        reply("11", "theo", "10"),
        reply_root("20", "theo", "5"),
        reply("21", "maya", "20"),
        message("30", "theo"),
        reply("31", "maya", "30"),
    ];
    assert_eq!(replies_kept_out(&messages, true), ids(&["11", "31"]));
}

#[test]
fn f1_a_root_is_never_kept_out() {
    let mut root = message("10", "maya");
    root.thread_reply_count = 2;
    let messages = vec![root, reply("11", "theo", "10"), reply("12", "maya", "10")];
    assert!(!replies_kept_out(&messages, true).contains(&id("10")));
}

#[test]
fn f1_a_message_that_answers_nothing_is_never_kept_out() {
    let messages = vec![message("10", "maya"), message("11", "theo")];
    assert!(replies_kept_out(&messages, true).is_empty());
}

#[test]
fn f1_a_message_naming_itself_as_its_thread_root_is_never_kept_out() {
    let mut own_root = message("10", "maya");
    own_root.thread_root_id = Some(id("10"));
    let mut own_root_and_parent = message("11", "theo");
    own_root_and_parent.thread_root_id = Some(id("11"));
    own_root_and_parent.reply_to = Some(id("11"));
    let messages = vec![own_root, own_root_and_parent];
    assert!(replies_kept_out(&messages, true).is_empty());
}

#[test]
fn f1_a_root_naming_itself_still_has_its_sent_replies_kept_out_but_not_itself() {
    let mut root = message("10", "maya");
    root.thread_root_id = Some(id("10"));
    let messages = vec![root, reply("11", "theo", "10")];
    assert_eq!(replies_kept_out(&messages, true), ids(&["11"]));
}

#[test]
fn f1_one_thread_missing_its_root_does_not_change_another_thread() {
    let messages = vec![
        reply("8", "theo", "5"),
        message("10", "maya"),
        reply("11", "theo", "10"),
        reply("12", "maya", "5"),
    ];
    assert_eq!(replies_kept_out(&messages, true), ids(&["11"]));
}

#[test]
fn f1_every_kept_out_id_is_a_sent_reply_with_a_live_ordinary_root_in_the_slice() {
    // A mixed conversation: whatever is kept out must satisfy every condition
    // of F1, and nothing outside the slice may be named.
    let messages = vec![
        reply("3", "theo", "1"),
        message("10", "maya"),
        reply("11", "theo", "10"),
        with_state(reply("12", "maya", "10"), MessageSendState::Pending),
        with_event(message("20", "maya"), ChatEvent::MemberJoined),
        reply("21", "theo", "20"),
        with_event(
            message("30", "theo"),
            ChatEvent::MessageDeleted {
                target_message_id: None,
            },
        ),
        reply("31", "maya", "30"),
        message("40", "theo"),
        nested_reply("41", "maya", "40", "40"),
        nested_reply("42", "theo", "40", "41"),
        with_state(
            nested_reply("43", "maya", "40", "42"),
            MessageSendState::Failed,
        ),
        message("50", "maya"),
    ];
    let kept_out = replies_kept_out(&messages, true);
    assert_eq!(kept_out, ids(&["11", "41", "42"]));

    for kept in &kept_out {
        let record = messages
            .iter()
            .find(|message| &message.id == kept)
            .expect("a kept-out id must belong to a loaded message");
        assert_eq!(record.send_state, MessageSendState::Sent);
        let root_id = record
            .thread_root_id
            .as_ref()
            .expect("a kept-out message must be a reply");
        assert_ne!(root_id, &record.id);
        let root = messages
            .iter()
            .find(|message| &message.id == root_id)
            .expect("a kept-out reply's root must be in the same slice");
        assert!(root.event.is_none());
        assert!(
            root.reply_to.is_none(),
            "a kept-out reply's root must be a top-level message"
        );
        assert!(!kept_out.contains(&root.id));
    }
}

// ---------------------------------------------------------------------------
// F6 / E4: new replies never include the person's own, and are never invented.
// ---------------------------------------------------------------------------

#[test]
fn f6_own_replies_never_count_as_new() {
    let replies = vec![
        reply("11", "maya", "10"),
        reply("12", "maya", "10"),
        reply("13", "maya", "10"),
    ];
    assert_eq!(new_reply_count(&replies, Some(&id("10")), &user("maya")), 0);
}

#[test]
fn f6_own_replies_never_count_whatever_the_case_of_the_username() {
    let replies = vec![
        reply("11", "Maya", "10"),
        reply("12", "MAYA", "10"),
        reply("13", "maya", "10"),
    ];
    assert_eq!(new_reply_count(&replies, Some(&id("10")), &user("maya")), 0);
    assert_eq!(new_reply_count(&replies, Some(&id("10")), &user("MaYa")), 0);
}

#[test]
fn f6_only_other_peoples_replies_after_the_mark_count() {
    let replies = vec![
        reply("11", "theo", "10"),
        reply("12", "maya", "10"),
        reply("13", "theo", "10"),
        reply("14", "Maya", "10"),
        reply("15", "theo", "10"),
    ];
    assert_eq!(new_reply_count(&replies, Some(&id("11")), &user("maya")), 2);
}

#[test]
fn e4_no_mark_counts_nothing_new() {
    let replies = vec![
        reply("11", "theo", "10"),
        reply("12", "theo", "10"),
        reply("13", "maya", "10"),
    ];
    assert_eq!(new_reply_count(&replies, None, &user("maya")), 0);
}

#[test]
fn e4_no_replies_counts_nothing_new() {
    assert_eq!(new_reply_count(&[], Some(&id("10")), &user("maya")), 0);
    assert_eq!(new_reply_count(&[], None, &user("maya")), 0);
}

#[test]
fn e4_replies_at_or_before_the_mark_are_not_new() {
    let replies = vec![
        reply("11", "theo", "10"),
        reply("12", "theo", "10"),
        reply("13", "theo", "10"),
    ];
    // Exactly at the last reply: nothing new.
    assert_eq!(new_reply_count(&replies, Some(&id("13")), &user("maya")), 0);
    // Past the last reply: nothing new.
    assert_eq!(new_reply_count(&replies, Some(&id("99")), &user("maya")), 0);
    // At the middle reply: only the one after it.
    assert_eq!(new_reply_count(&replies, Some(&id("12")), &user("maya")), 1);
    // Before every reply: all of them.
    assert_eq!(new_reply_count(&replies, Some(&id("10")), &user("maya")), 3);
}

#[test]
fn e4_message_ids_compare_as_numbers_not_text() {
    // As text "9" sorts after "10" and "100"; as numbers it comes first.
    let replies = vec![
        reply("9", "theo", "8"),
        reply("10", "theo", "8"),
        reply("100", "theo", "8"),
    ];
    assert_eq!(new_reply_count(&replies, Some(&id("9")), &user("maya")), 2);
    assert_eq!(new_reply_count(&replies, Some(&id("10")), &user("maya")), 1);
    assert_eq!(
        new_reply_count(&replies, Some(&id("100")), &user("maya")),
        0
    );

    // A mark of "10" must cover reply "9".
    let older = vec![reply("9", "theo", "8")];
    assert_eq!(new_reply_count(&older, Some(&id("10")), &user("maya")), 0);
}

#[test]
fn e4_count_does_not_depend_on_the_order_replies_arrive_in() {
    let replies = vec![
        reply("13", "theo", "10"),
        reply("11", "theo", "10"),
        reply("12", "maya", "10"),
    ];
    assert_eq!(new_reply_count(&replies, Some(&id("11")), &user("maya")), 1);
}

// E4 after the challenge (8 December 2026): Keybase's read position never
// decides what is new. The tests of `starting_seen_mark` that stood here were
// replaced by these tests of `thread_new_replies`.

/// A sent reply with an explicit send time (or none).
fn timed_reply(
    message_id: &str,
    author: &str,
    root: &str,
    timestamp_ms: Option<i64>,
) -> MessageRecord {
    let mut record = reply(message_id, author, root);
    record.timestamp_ms = timestamp_ms;
    record
}

const STARTED_MS: i64 = 1_000_000;

#[test]
fn e4_neither_a_mark_nor_a_start_time_counts_nothing_new() {
    let replies = vec![
        timed_reply("11", "theo", "10", Some(STARTED_MS + 5)),
        timed_reply("12", "theo", "10", Some(i64::MAX)),
        timed_reply("13", "theo", "10", None),
    ];
    assert_eq!(thread_new_replies(&replies, None, None, &user("maya")), 0);
    assert_eq!(thread_new_replies(&[], None, None, &user("maya")), 0);
}

#[test]
fn e4_no_mark_counts_only_other_peoples_replies_strictly_after_the_start_time() {
    let replies = vec![
        timed_reply("11", "theo", "10", Some(STARTED_MS - 1)),
        timed_reply("12", "theo", "10", Some(STARTED_MS)),
        timed_reply("13", "theo", "10", Some(STARTED_MS + 1)),
        timed_reply("14", "priya", "10", Some(STARTED_MS + 2)),
    ];
    assert_eq!(
        thread_new_replies(&replies, None, Some(STARTED_MS), &user("maya")),
        2
    );
}

#[test]
fn e4_no_mark_and_every_reply_sent_before_tracking_started_counts_nothing_new() {
    let replies = vec![
        timed_reply("11", "theo", "10", Some(0)),
        timed_reply("12", "theo", "10", Some(STARTED_MS - 1)),
        timed_reply("13", "priya", "10", Some(STARTED_MS)),
    ];
    assert_eq!(
        thread_new_replies(&replies, None, Some(STARTED_MS), &user("maya")),
        0
    );
}

#[test]
fn e4_no_mark_and_a_reply_with_no_time_is_not_new() {
    let replies = vec![
        timed_reply("11", "theo", "10", None),
        timed_reply("12", "priya", "10", None),
    ];
    assert_eq!(
        thread_new_replies(&replies, None, Some(STARTED_MS), &user("maya")),
        0
    );
    // Not even when tracking started at the beginning of time.
    assert_eq!(
        thread_new_replies(&replies, None, Some(0), &user("maya")),
        0
    );
    assert_eq!(
        thread_new_replies(&replies, None, Some(i64::MIN), &user("maya")),
        0
    );
}

#[test]
fn e4_no_mark_and_a_reply_with_no_time_does_not_hide_timed_ones_beside_it() {
    let replies = vec![
        timed_reply("11", "theo", "10", None),
        timed_reply("12", "theo", "10", Some(STARTED_MS + 1)),
    ];
    assert_eq!(
        thread_new_replies(&replies, None, Some(STARTED_MS), &user("maya")),
        1
    );
}

#[test]
fn f6_no_mark_own_replies_after_the_start_time_never_count() {
    let replies = vec![
        timed_reply("11", "maya", "10", Some(STARTED_MS + 1)),
        timed_reply("12", "Maya", "10", Some(STARTED_MS + 2)),
        timed_reply("13", "MAYA", "10", Some(STARTED_MS + 3)),
    ];
    assert_eq!(
        thread_new_replies(&replies, None, Some(STARTED_MS), &user("maya")),
        0
    );
    assert_eq!(
        thread_new_replies(&replies, None, Some(STARTED_MS), &user("mAyA")),
        0
    );
}

#[test]
fn f6_no_mark_own_replies_are_left_out_of_a_mixed_thread() {
    let replies = vec![
        timed_reply("11", "theo", "10", Some(STARTED_MS + 1)),
        timed_reply("12", "Maya", "10", Some(STARTED_MS + 2)),
        timed_reply("13", "theo", "10", Some(STARTED_MS + 3)),
    ];
    assert_eq!(
        thread_new_replies(&replies, None, Some(STARTED_MS), &user("maya")),
        2
    );
}

#[test]
fn f6_stored_mark_own_replies_never_count() {
    let replies = vec![
        timed_reply("11", "maya", "10", Some(STARTED_MS + 1)),
        timed_reply("12", "Maya", "10", Some(STARTED_MS + 2)),
        timed_reply("13", "theo", "10", Some(STARTED_MS + 3)),
    ];
    assert_eq!(
        thread_new_replies(&replies, Some(&id("10")), Some(STARTED_MS), &user("maya")),
        1
    );
    assert_eq!(
        thread_new_replies(&replies, Some(&id("10")), None, &user("MAYA")),
        1
    );
}

#[test]
fn e4_a_stored_mark_wins_over_the_start_time_when_replies_are_already_seen() {
    // Sent after tracking started, but the person has seen up to "13".
    let replies = vec![
        timed_reply("11", "theo", "10", Some(STARTED_MS + 1)),
        timed_reply("12", "theo", "10", Some(STARTED_MS + 2)),
        timed_reply("13", "theo", "10", Some(STARTED_MS + 3)),
    ];
    assert_eq!(
        thread_new_replies(&replies, Some(&id("13")), Some(STARTED_MS), &user("maya")),
        0
    );
    assert_eq!(
        thread_new_replies(&replies, Some(&id("12")), Some(STARTED_MS), &user("maya")),
        1
    );
}

#[test]
fn e4_a_stored_mark_wins_over_the_start_time_when_replies_predate_tracking() {
    // Sent before tracking started (or with no time), but after the mark:
    // the mark decides, so they are new.
    let replies = vec![
        timed_reply("11", "theo", "10", Some(STARTED_MS - 500)),
        timed_reply("12", "theo", "10", Some(STARTED_MS - 400)),
        timed_reply("13", "theo", "10", None),
    ];
    assert_eq!(
        thread_new_replies(&replies, Some(&id("11")), Some(STARTED_MS), &user("maya")),
        2
    );
}

#[test]
fn e4_with_a_stored_mark_the_count_is_the_same_as_new_reply_count() {
    let replies = vec![
        timed_reply("9", "theo", "8", Some(STARTED_MS - 10)),
        timed_reply("10", "maya", "8", Some(STARTED_MS + 10)),
        timed_reply("11", "theo", "8", None),
        timed_reply("100", "priya", "8", Some(STARTED_MS + 30)),
    ];
    let me = user("maya");
    for mark in ["8", "9", "10", "11", "99", "100", "101"] {
        let mark = id(mark);
        let expected = new_reply_count(&replies, Some(&mark), &me);
        for started in [None, Some(0), Some(STARTED_MS), Some(i64::MAX)] {
            assert_eq!(
                thread_new_replies(&replies, Some(&mark), started, &me),
                expected,
                "mark {mark:?}, tracking started {started:?}"
            );
        }
    }
}

#[test]
fn e4_with_a_stored_mark_ids_compare_as_numbers_not_text() {
    let replies = vec![
        timed_reply("9", "theo", "8", Some(STARTED_MS + 1)),
        timed_reply("10", "theo", "8", Some(STARTED_MS + 2)),
    ];
    assert_eq!(
        thread_new_replies(&replies, Some(&id("9")), Some(STARTED_MS), &user("maya")),
        1
    );
    assert_eq!(
        thread_new_replies(&replies, Some(&id("10")), Some(STARTED_MS), &user("maya")),
        0
    );
}

// ---------------------------------------------------------------------------
// E2: which threads a person is in.
// ---------------------------------------------------------------------------

#[test]
fn e2_author_of_the_root_participates() {
    let root = message("10", "maya");
    let replies = vec![reply("11", "theo", "10")];
    assert!(participates(&root, &replies, &user("maya")));
    assert!(participates(&root, &[], &user("maya")));
}

#[test]
fn e2_author_of_a_reply_participates() {
    let root = message("10", "theo");
    let replies = vec![
        reply("11", "theo", "10"),
        reply("12", "maya", "10"),
        reply("13", "theo", "10"),
    ];
    assert!(participates(&root, &replies, &user("maya")));
}

#[test]
fn e2_mentioned_in_the_root_participates() {
    let root = with_fragments(
        message("10", "theo"),
        vec![
            MessageFragment::Text("could ".into()),
            MessageFragment::Mention(user("maya")),
            MessageFragment::Text(" look at this?".into()),
        ],
    );
    let replies = vec![reply("11", "theo", "10")];
    assert!(participates(&root, &replies, &user("maya")));
}

#[test]
fn e2_mentioned_in_a_reply_participates() {
    let root = message("10", "theo");
    let replies = vec![
        reply("11", "theo", "10"),
        with_fragments(
            reply("12", "theo", "10"),
            vec![
                MessageFragment::Mention(user("maya")),
                MessageFragment::Text(" for when you are back".into()),
            ],
        ),
    ];
    assert!(participates(&root, &replies, &user("maya")));
}

#[test]
fn e2_only_a_channel_or_here_broadcast_does_not_participate() {
    for kind in [BroadcastKind::All, BroadcastKind::Here] {
        let root = with_fragments(
            message("10", "theo"),
            vec![
                MessageFragment::BroadcastMention(kind.clone()),
                MessageFragment::Text(" standup moved".into()),
            ],
        );
        let replies = vec![with_fragments(
            reply("11", "theo", "10"),
            vec![MessageFragment::BroadcastMention(kind.clone())],
        )];
        assert!(
            !participates(&root, &replies, &user("maya")),
            "a {kind:?} broadcast is not a mention of the person"
        );
    }
}

#[test]
fn e2_someone_elses_thread_does_not_participate() {
    let root = message("10", "theo");
    let replies = vec![reply("11", "theo", "10"), reply("12", "priya", "10")];
    assert!(!participates(&root, &replies, &user("maya")));
    assert!(!participates(&root, &[], &user("maya")));
}

#[test]
fn e2_a_mention_of_someone_else_does_not_participate() {
    let root = with_fragments(
        message("10", "theo"),
        vec![MessageFragment::Mention(user("priya"))],
    );
    let replies = vec![with_fragments(
        reply("11", "priya", "10"),
        vec![MessageFragment::Mention(user("theo"))],
    )];
    assert!(!participates(&root, &replies, &user("maya")));
}

#[test]
fn e2_the_persons_name_in_plain_text_or_a_channel_name_is_not_a_mention() {
    let root = with_fragments(
        message("10", "theo"),
        vec![
            MessageFragment::Text("maya said so, @maya".into()),
            MessageFragment::ChannelMention {
                name: "maya".into(),
            },
            MessageFragment::InlineCode("@maya".into()),
            MessageFragment::Quote("@maya".into()),
        ],
    );
    assert!(!participates(&root, &[], &user("maya")));
}

#[test]
fn e2_a_longer_or_shorter_username_is_a_different_person() {
    let root = message("10", "maya2");
    let replies = vec![
        reply("11", "may", "10"),
        with_fragments(
            reply("12", "theo", "10"),
            vec![MessageFragment::Mention(user("mayapark"))],
        ),
    ];
    assert!(!participates(&root, &replies, &user("maya")));
}

#[test]
fn e2_usernames_compare_without_regard_to_case() {
    // Root author.
    assert!(participates(&message("10", "Maya"), &[], &user("maya")));
    assert!(participates(&message("10", "maya"), &[], &user("MAYA")));

    // Reply author.
    let root = message("10", "theo");
    let replies = vec![reply("11", "MAYA", "10")];
    assert!(participates(&root, &replies, &user("maya")));

    // Mention in the root.
    let mentioned_root = with_fragments(
        message("10", "theo"),
        vec![MessageFragment::Mention(user("Maya"))],
    );
    assert!(participates(&mentioned_root, &[], &user("maya")));

    // Mention in a reply.
    let mentioning_replies = vec![with_fragments(
        reply("11", "theo", "10"),
        vec![MessageFragment::Mention(user("maya"))],
    )];
    assert!(participates(&root, &mentioning_replies, &user("MaYa")));
}

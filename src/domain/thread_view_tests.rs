use super::*;
use crate::models::threads_inbox::{ThreadsInboxItem, sort_threads};

#[test]
fn reply_root_prefers_thread_root_and_ignores_plain_messages() {
    let plain = test_message("c", "1", "maya");
    assert!(reply_root(&plain).is_none());
    let nested = test_reply("c", "3", "theo", "2", "1");
    assert_eq!(reply_root(&nested), Some(&MessageId::new("1")));
    let mut unresolved = test_reply("c", "4", "theo", "2", "1");
    unresolved.thread_root_id = None;
    assert_eq!(reply_root(&unresolved), Some(&MessageId::new("2")));
}

#[test]
fn kept_out_replies_leave_the_root_and_plain_messages_in_view() {
    let messages = vec![
        test_message("c", "1", "maya"),
        test_reply("c", "2", "theo", "1", "1"),
        test_message("c", "3", "jun"),
        test_reply("c", "4", "jun", "2", "1"),
    ];
    let kept = replies_kept_out(&messages, true);
    assert_eq!(
        kept,
        HashSet::from([MessageId::new("2"), MessageId::new("4")])
    );
}

#[test]
fn ids_compare_as_numbers() {
    assert!(compare_message_ids(&MessageId::new("9"), &MessageId::new("10")).is_lt());
    assert!(compare_message_ids(&MessageId::new("10"), &MessageId::new("10")).is_eq());
}

#[test]
fn threads_with_new_replies_come_first_then_latest_activity() {
    let mut old_new = ThreadsInboxItem::for_test("a", "5");
    old_new.new_replies = 1;
    old_new.replies = vec![test_reply("a", "6", "theo", "5", "5")];
    let mut recent_read = ThreadsInboxItem::for_test("b", "20");
    recent_read.replies = vec![test_reply("b", "30", "theo", "20", "20")];
    let mut recent_new = ThreadsInboxItem::for_test("c", "8");
    recent_new.new_replies = 2;
    recent_new.replies = vec![test_reply("c", "12", "theo", "8", "8")];
    let mut threads = vec![recent_read, old_new, recent_new];
    sort_threads(&mut threads);
    let order: Vec<&str> = threads.iter().map(|t| t.root_id().0.as_str()).collect();
    assert_eq!(order, ["8", "5", "20"]);
}

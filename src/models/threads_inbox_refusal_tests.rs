// Refusal tests for G3 (Slack-like threads), written from the contract before
// the code existed. Contract line: F2, a failed read is never shown as
// "no threads".
//
// Included from `src/models/threads_inbox.rs` as:
//   #[cfg(test)]
//   #[path = "threads_inbox_refusal_tests.rs"]
//   mod refusal_tests;
//
// The builder may add tests elsewhere but may not weaken or remove these.

use super::*;

fn item(root_id: &str) -> ThreadsInboxItem {
    ThreadsInboxItem::for_test("conv-garden", root_id)
}

/// The words on the failed line, with a typographic apostrophe read as a
/// plain one so the wording can use either.
fn plain(line: &str) -> String {
    line.replace('\u{2019}', "'")
}

#[test]
fn f2_failed_read_shows_could_not_load() {
    assert!(matches!(
        ThreadsInboxState::Failed.screen(),
        ThreadsScreen::CouldNotLoad
    ));
}

#[test]
fn f2_failed_read_is_never_no_threads_yet() {
    assert!(!matches!(
        ThreadsInboxState::Failed.screen(),
        ThreadsScreen::NoThreadsYet
    ));
}

#[test]
fn f2_failed_read_is_never_a_list_or_loading() {
    let screen = ThreadsInboxState::Failed.screen();
    assert!(!matches!(screen, ThreadsScreen::List { .. }));
    assert!(!matches!(screen, ThreadsScreen::Loading));
}

#[test]
fn f2_loading_shows_loading() {
    assert!(matches!(
        ThreadsInboxState::Loading.screen(),
        ThreadsScreen::Loading
    ));
}

#[test]
fn f2_loading_is_never_no_threads_yet() {
    assert!(!matches!(
        ThreadsInboxState::Loading.screen(),
        ThreadsScreen::NoThreadsYet
    ));
}

#[test]
fn f2_successful_read_with_no_threads_and_no_failures_is_no_threads_yet() {
    let state = ThreadsInboxState::Loaded {
        threads: vec![],
        failed: 0,
        more: false,
    };
    assert!(matches!(state.screen(), ThreadsScreen::NoThreadsYet));
}

#[test]
fn f2_successful_read_with_no_threads_shown_and_more_is_never_could_not_load() {
    // Nothing failed, so nothing may be reported as a failure.
    let state = ThreadsInboxState::Loaded {
        threads: vec![],
        failed: 0,
        more: true,
    };
    let screen = state.screen();
    assert!(!matches!(screen, ThreadsScreen::CouldNotLoad));
    assert!(!matches!(screen, ThreadsScreen::Loading));
    assert!(!matches!(
        screen,
        ThreadsScreen::List {
            failed_line: Some(_),
            ..
        }
    ));
}

#[test]
fn f2_no_threads_but_some_failed_is_never_no_threads_yet() {
    for failed in [1usize, 2, 50] {
        let state = ThreadsInboxState::Loaded {
            threads: vec![],
            failed,
            more: false,
        };
        assert!(
            !matches!(state.screen(), ThreadsScreen::NoThreadsYet),
            "{failed} threads failed to load, so \"No threads yet\" is unconfirmed"
        );
    }
}

#[test]
fn f2_no_threads_but_some_failed_shows_a_failure() {
    let state = ThreadsInboxState::Loaded {
        threads: vec![],
        failed: 2,
        more: false,
    };
    match state.screen() {
        ThreadsScreen::CouldNotLoad => {}
        ThreadsScreen::List {
            failed_line: Some(line),
            ..
        } => {
            assert!(
                plain(&line).contains("2 threads couldn't be loaded"),
                "the failed line must count the threads: {line}"
            );
        }
        _ => panic!("two failed threads must show as a failure, not as nothing or as loading"),
    }
}

#[test]
fn f2_one_failed_thread_among_loaded_ones_is_counted_in_a_line() {
    let state = ThreadsInboxState::Loaded {
        threads: vec![item("10"), item("20")],
        failed: 1,
        more: false,
    };
    match state.screen() {
        ThreadsScreen::List { failed_line, .. } => {
            let line = failed_line.expect("a thread that failed to load is never dropped silently");
            assert!(
                plain(&line).contains("1 thread couldn't be loaded"),
                "unexpected failed line: {line}"
            );
        }
        _ => panic!("loaded threads with one failure must show as a list"),
    }
}

#[test]
fn f2_several_failed_threads_among_loaded_ones_are_counted_in_a_line() {
    let state = ThreadsInboxState::Loaded {
        threads: vec![item("10")],
        failed: 3,
        more: false,
    };
    match state.screen() {
        ThreadsScreen::List { failed_line, .. } => {
            let line = failed_line.expect("threads that failed to load are never dropped silently");
            assert!(
                plain(&line).contains("3 threads couldn't be loaded"),
                "unexpected failed line: {line}"
            );
        }
        _ => panic!("loaded threads with failures must show as a list"),
    }
}

#[test]
fn f2_loaded_threads_are_never_no_threads_yet_or_could_not_load() {
    for failed in [0usize, 1] {
        let state = ThreadsInboxState::Loaded {
            threads: vec![item("10")],
            failed,
            more: false,
        };
        assert!(matches!(state.screen(), ThreadsScreen::List { .. }));
    }
}

#[test]
fn f2_loaded_threads_with_no_failures_show_no_failed_line() {
    let state = ThreadsInboxState::Loaded {
        threads: vec![item("10"), item("20")],
        failed: 0,
        more: false,
    };
    assert!(matches!(
        state.screen(),
        ThreadsScreen::List {
            failed_line: None,
            ..
        }
    ));
}

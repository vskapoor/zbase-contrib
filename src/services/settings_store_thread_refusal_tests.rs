// Refusal tests for G3 (Slack-like threads), written from the contract before
// the code existed. Contract line: F4, "Keep thread replies out of the
// conversation" is never on for anyone who has not turned it on.
//
// Included from `src/services/settings_store.rs` as:
//   #[cfg(test)]
//   #[path = "settings_store_thread_refusal_tests.rs"]
//   mod thread_refusal_tests;
//
// The builder may add tests elsewhere but may not weaken or remove these.

// Style only: these tests set one field at a time on purpose, for readability.
#![allow(clippy::field_reassign_with_default)]

use super::*;

const KEY: &str = "thread_replies_in_thread_only";

fn parsed_with_value(value: &str) -> bool {
    parse_settings(&format!("{KEY}={value}\n")).thread_replies_in_thread_only
}

#[test]
fn f4_default_is_off() {
    assert!(!SettingsModel::default().thread_replies_in_thread_only);
}

#[test]
fn f4_empty_file_is_off() {
    assert!(!parse_settings("").thread_replies_in_thread_only);
}

#[test]
fn f4_file_without_the_key_is_off() {
    assert!(!parse_settings("theme=dark\n").thread_replies_in_thread_only);
    assert!(
        !parse_settings(
            "theme=dark\ndensity=compact\nreduced_motion=true\nshow_right_pane=true\nshow_menu_bar_icon=true\nsidebar_unread_only=true\n"
        )
        .thread_replies_in_thread_only
    );
}

#[test]
fn f4_only_exactly_true_is_on() {
    assert!(parsed_with_value("true"));
}

#[test]
fn f4_any_other_value_is_off() {
    for value in [
        "TRUE",
        "True",
        "tRuE",
        " true",
        "true ",
        " true ",
        "\ttrue",
        "true\t",
        "1",
        "yes",
        "on",
        "y",
        "enabled",
        "",
        "false",
        "False",
        "0",
        "no",
        "off",
        "maybe",
        "truee",
        "true,true",
        "true=true",
        "\"true\"",
        "'true'",
    ] {
        assert!(
            !parsed_with_value(value),
            "{KEY}={value:?} must leave the setting off"
        );
    }
}

#[test]
fn f4_key_with_no_value_or_no_equals_sign_is_off() {
    assert!(!parse_settings(&format!("{KEY}=")).thread_replies_in_thread_only);
    assert!(!parse_settings(&format!("{KEY}=\n")).thread_replies_in_thread_only);
    assert!(!parse_settings(&format!("{KEY}\n")).thread_replies_in_thread_only);
    assert!(!parse_settings(&format!("{KEY} true\n")).thread_replies_in_thread_only);
    assert!(!parse_settings("true\n").thread_replies_in_thread_only);
}

#[test]
fn f4_key_given_twice_ending_with_false_is_off() {
    let raw = format!("{KEY}=true\n{KEY}=false\n");
    assert!(!parse_settings(&raw).thread_replies_in_thread_only);
    let with_others = format!("theme=dark\n{KEY}=true\ndensity=compact\n{KEY}=false\n");
    assert!(!parse_settings(&with_others).thread_replies_in_thread_only);
}

#[test]
fn f4_false_in_a_file_with_windows_line_endings_is_off() {
    let raw = format!("theme=dark\r\n{KEY}=false\r\ndensity=compact\r\n");
    assert!(!parse_settings(&raw).thread_replies_in_thread_only);
    let absent = "theme=dark\r\ndensity=compact\r\n";
    assert!(!parse_settings(absent).thread_replies_in_thread_only);
}

#[test]
fn f4_other_settings_being_on_never_turn_it_on() {
    let raw = "reduced_motion=true\nshow_right_pane=true\nshow_menu_bar_icon=true\nsidebar_unread_only=true\n";
    assert!(!parse_settings(raw).thread_replies_in_thread_only);
}

#[test]
fn f4_a_different_key_that_only_resembles_it_never_turns_it_on() {
    for key in [
        "thread_replies_in_thread_only_v2",
        "thread_replies_in_thread",
        "x_thread_replies_in_thread_only",
        "thread_replies_in_thread_only.workspace:maya",
        "dismissed_pinned.thread_replies_in_thread_only",
        "sidebar_mode.thread_replies_in_thread_only",
        "THREAD_REPLIES_IN_THREAD_ONLY",
        "Thread_Replies_In_Thread_Only",
        "# thread_replies_in_thread_only",
    ] {
        assert!(
            !parse_settings(&format!("{key}=true\n")).thread_replies_in_thread_only,
            "{key}=true must leave the setting off"
        );
    }
}

#[test]
fn f4_garbage_is_off() {
    for raw in [
        "\u{0}\u{1}\u{2}",
        "=====\n=true\n",
        "{\"thread_replies_in_thread_only\": true}",
        "thread_replies_in_thread_only: true\n",
        "[settings]\nthread_replies_in_thread_only = yes\n",
        "\n\n\n",
    ] {
        assert!(
            !parse_settings(raw).thread_replies_in_thread_only,
            "{raw:?} must leave the setting off"
        );
    }
}

#[test]
fn f4_saving_untouched_settings_never_writes_it_on() {
    let serialized = serialize_settings(&SettingsModel::default());
    assert!(!serialized.contains(&format!("{KEY}=true")));
    assert!(!parse_settings(&serialized).thread_replies_in_thread_only);
}

#[test]
fn f4_off_round_trips_as_off() {
    let mut settings = SettingsModel::default();
    settings.thread_replies_in_thread_only = false;
    // Other options being on must not leak into this one on the way through.
    settings.show_menu_bar_icon = true;
    settings.sidebar_unread_only = true;
    settings.reduced_motion = true;
    let parsed = parse_settings(&serialize_settings(&settings));
    assert!(!parsed.thread_replies_in_thread_only);
}

#[test]
fn f4_on_round_trips_as_on_and_back_to_off() {
    let mut settings = SettingsModel::default();
    settings.thread_replies_in_thread_only = true;
    let serialized = serialize_settings(&settings);
    assert!(serialized.contains(&format!("{KEY}=true\n")));
    let mut parsed = parse_settings(&serialized);
    assert!(parsed.thread_replies_in_thread_only);

    // Turning it off again must stick through a second save.
    parsed.thread_replies_in_thread_only = false;
    let reparsed = parse_settings(&serialize_settings(&parsed));
    assert!(!reparsed.thread_replies_in_thread_only);
}

#[test]
fn f4_settings_saved_before_the_option_existed_stay_off_after_a_save() {
    // An upgrade reads an old file and writes it back: still off.
    let old = parse_settings("theme=dark\ndensity=compact\nsidebar_unread_only=true\n");
    assert!(!old.thread_replies_in_thread_only);
    let rewritten = parse_settings(&serialize_settings(&old));
    assert!(!rewritten.thread_replies_in_thread_only);
}

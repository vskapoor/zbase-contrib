//! Slackbase "Save for later". Made-up conversations and messages only.
use super::{
    AppModels,
    saved_messages::{
        MAX_SAVED, SavedLookup, SavedMessage, SavedRowState, build_rows, is_savable, row_label,
    },
    settings_model::SettingsModel,
    timeline_model::TimelineModel,
};
use crate::{
    domain::{
        ids::{ConversationId, MessageId, UserId},
        message::{ChatMessagePreview, MessageSendState},
        thread_view::test_message,
    },
    services::settings_store::{parse_settings, serialize_settings},
};

const HARBOR: &str = "kb_conv:0a1b2c";
const LIGHTHOUSE: &str = "kb_conv:3d4e5f";

fn conv(id: &str) -> ConversationId {
    ConversationId::new(id)
}

fn msg(id: &str) -> MessageId {
    MessageId::new(id)
}

fn signed_in(user: &str) -> AppModels {
    let mut models = AppModels::empty_with_settings(SettingsModel::default());
    models.app.current_user_id = Some(UserId::new(user));
    models
}

fn saved_ids(models: &AppModels) -> Vec<(String, String)> {
    models
        .saved_messages()
        .iter()
        .map(|saved| (saved.conversation_id.0.clone(), saved.message_id.0.clone()))
        .collect()
}

fn pair(conversation: &str, message: &str) -> (String, String) {
    (conversation.to_string(), message.to_string())
}

#[test]
fn saving_lists_newest_saved_first_and_unsaving_removes_it() {
    let mut models = signed_in("alice");
    assert!(models.saved_messages().is_empty());
    assert!(models.set_saved(&conv(HARBOR), &msg("12"), true, 1_000));
    assert!(models.set_saved(&conv(LIGHTHOUSE), &msg("7"), true, 2_000));
    assert_eq!(
        saved_ids(&models),
        [pair(LIGHTHOUSE, "7"), pair(HARBOR, "12")]
    );
    assert!(models.is_saved(&conv(HARBOR), &msg("12")));
    // Saving twice changes nothing and keeps its place.
    assert!(!models.set_saved(&conv(HARBOR), &msg("12"), true, 3_000));
    assert_eq!(models.saved_messages()[1].saved_at_ms, 1_000);
    assert!(models.set_saved(&conv(HARBOR), &msg("12"), false, 4_000));
    assert!(!models.is_saved(&conv(HARBOR), &msg("12")));
    assert!(!models.set_saved(&conv(HARBOR), &msg("12"), false, 5_000));
    assert!(models.set_saved(&conv(LIGHTHOUSE), &msg("7"), false, 6_000));
    // Nothing saved leaves no entry behind.
    assert!(models.settings.saved_messages.is_empty());
}

#[test]
fn the_same_message_number_in_two_conversations_are_two_saves() {
    let mut models = signed_in("alice");
    models.set_saved(&conv(HARBOR), &msg("5"), true, 1);
    models.set_saved(&conv(LIGHTHOUSE), &msg("5"), true, 2);
    assert_eq!(models.saved_messages().len(), 2);
    models.set_saved(&conv(HARBOR), &msg("5"), false, 3);
    assert_eq!(saved_ids(&models), [pair(LIGHTHOUSE, "5")]);
}

#[test]
fn saves_belong_to_the_account_and_need_one() {
    let mut models = AppModels::empty_with_settings(SettingsModel::default());
    // No account known yet: nothing is saved, so nothing lands under a
    // workspace-only key and vanishes later.
    assert!(!models.set_saved(&conv(HARBOR), &msg("1"), true, 1));
    assert!(models.settings.saved_messages.is_empty());
    models.app.current_user_id = Some(UserId::new("Alice"));
    assert!(models.set_saved(&conv(HARBOR), &msg("1"), true, 1));
    models.app.current_user_id = Some(UserId::new("bob"));
    assert!(models.saved_messages().is_empty());
    assert!(!models.is_saved(&conv(HARBOR), &msg("1")));
    // Same account, any capitalization.
    models.app.current_user_id = Some(UserId::new("alice"));
    assert_eq!(saved_ids(&models), [pair(HARBOR, "1")]);
}

#[test]
fn only_references_are_stored_and_they_survive_a_relaunch() {
    let mut models = signed_in("alice");
    models.set_saved(&conv(HARBOR), &msg("12"), true, 1_000);
    models.set_saved(&conv(LIGHTHOUSE), &msg("7"), true, 2_000);
    let file = serialize_settings(&models.settings);
    let lines = file
        .lines()
        .filter(|line| line.starts_with("saved."))
        .collect::<Vec<_>>();
    // Conversation id, message id and when saved: no text, sender or name.
    let key = format!("{}:alice", models.app.active_workspace_id.0);
    assert_eq!(
        lines,
        [format!("saved.{key}={LIGHTHOUSE}/7/2000,{HARBOR}/12/1000")]
    );
    let mut relaunched = AppModels::empty_with_settings(parse_settings(&file));
    relaunched.app.current_user_id = Some(UserId::new("alice"));
    assert_eq!(relaunched.saved_messages(), models.saved_messages());
}

#[test]
fn a_damaged_settings_line_saves_nothing_the_person_did_not_save() {
    let settings = parse_settings(
        "saved.ws:alice=kb_conv:aa/3/30, kb_conv:bb/4/40 ,kb_conv:aa/3/31,\
         kb_conv:cc/x/1,kb_conv:cc/0/1,kb_conv:c c/5/1,kb_conv:dd/6,kb_conv:dd/6/1/9,/7/1,junk\n\
         saved.=kb_conv:ee/1/1\n\
         saved.ws:bob=nothing/here\n",
    );
    assert_eq!(settings.saved_messages.len(), 1);
    let alice = &settings.saved_messages["ws:alice"];
    // Well-formed entries only, newest saved first, a repeat dropped.
    assert_eq!(
        alice,
        &vec![
            SavedMessage {
                conversation_id: conv("kb_conv:bb"),
                message_id: msg("4"),
                saved_at_ms: 40,
            },
            SavedMessage {
                conversation_id: conv("kb_conv:aa"),
                message_id: msg("3"),
                saved_at_ms: 30,
            },
        ]
    );
}

#[test]
fn ids_the_settings_file_cannot_hold_are_refused() {
    assert!(is_savable(&conv(HARBOR), &msg("1")));
    for (conversation, message) in [
        ("", "1"),
        ("kb_conv:a,b", "1"),
        ("kb_conv:a=b", "1"),
        ("kb_conv:a/b", "1"),
        ("kb_conv:a b", "1"),
        ("kb_conv:aa", ""),
        ("kb_conv:aa", "0"),
        ("kb_conv:aa", "-3"),
        ("kb_conv:aa", "1a"),
        ("kb_conv:aa", "007"),
        ("kb_conv:aa", "18446744073709551615"),
        ("kb_conv:aa", "99999999999999999999"),
    ] {
        assert!(
            !is_savable(&conv(conversation), &msg(message)),
            "{conversation} {message}"
        );
        let mut models = signed_in("alice");
        assert!(!models.set_saved(&conv(conversation), &msg(message), true, 1));
    }
}

#[test]
fn saving_past_the_limit_drops_the_oldest_save() {
    let mut models = signed_in("alice");
    for n in 1..=MAX_SAVED + 1 {
        models.set_saved(&conv(HARBOR), &msg(&n.to_string()), true, n as i64);
    }
    assert_eq!(models.saved_messages().len(), MAX_SAVED);
    assert!(!models.is_saved(&conv(HARBOR), &msg("1")));
    assert!(models.is_saved(&conv(HARBOR), &msg(&(MAX_SAVED + 1).to_string())));
}

#[test]
fn a_deleted_message_drops_out_for_every_account_on_this_mac() {
    let mut models = signed_in("alice");
    models.set_saved(&conv(HARBOR), &msg("9"), true, 1);
    models.set_saved(&conv(HARBOR), &msg("10"), true, 2);
    models.app.current_user_id = Some(UserId::new("bob"));
    models.set_saved(&conv(HARBOR), &msg("9"), true, 3);
    assert!(models.forget_saved(&conv(HARBOR), &msg("9")));
    assert!(!models.forget_saved(&conv(HARBOR), &msg("9")));
    assert!(models.saved_messages().is_empty());
    models.app.current_user_id = Some(UserId::new("alice"));
    assert_eq!(saved_ids(&models), [pair(HARBOR, "10")]);
}

fn preview(author: &str, text: &str) -> ChatMessagePreview {
    ChatMessagePreview {
        author: author.into(),
        author_avatar: None,
        location: "#general".into(),
        excerpt: text.into(),
        timestamp_ms: Some(1_765_000_000_000),
    }
}

#[test]
fn the_saved_view_shows_unreadable_messages_as_unavailable_and_drops_deleted_ones() {
    let saved = ["1", "2", "3", "4"]
        .iter()
        .map(|id| SavedMessage {
            conversation_id: conv(HARBOR),
            message_id: msg(id),
            saved_at_ms: 0,
        })
        .collect::<Vec<_>>();
    let (rows, gone) = build_rows(&saved, |entry| match entry.message_id.0.as_str() {
        "1" => SavedLookup::Loaded(preview("Maya", "Ship notes")),
        "2" => SavedLookup::Unreadable,
        "3" => SavedLookup::Gone,
        _ => SavedLookup::Loading,
    });
    let states = rows
        .iter()
        .map(|row| (row.saved.message_id.0.as_str(), row.state.clone()))
        .collect::<Vec<_>>();
    assert_eq!(
        states,
        [
            (
                "1",
                SavedRowState::Loaded(Box::new(preview("Maya", "Ship notes")))
            ),
            ("2", SavedRowState::Unavailable),
            ("4", SavedRowState::Loading),
        ]
    );
    assert_eq!(gone, [saved[2].clone()]);
    assert_eq!(row_label(&rows[0]), "Maya in #general: Ship notes");
    assert_eq!(row_label(&rows[1]), "Saved message, unavailable");
    assert_eq!(row_label(&rows[2]), "Saved message, loading");
}

#[test]
fn every_saved_message_is_unavailable_rather_than_the_list_empty_when_nothing_reads() {
    let saved = vec![SavedMessage {
        conversation_id: conv(LIGHTHOUSE),
        message_id: msg("8"),
        saved_at_ms: 0,
    }];
    let (rows, gone) = build_rows(&saved, |_| SavedLookup::Unreadable);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].state, SavedRowState::Unavailable);
    assert!(gone.is_empty());
}

#[test]
fn the_more_menu_offers_saving_on_sent_messages_in_the_conversation_only() {
    let mut timeline = TimelineModel {
        current_user_id: Some(UserId::new("alice")),
        ..TimelineModel::default()
    };
    let message = test_message(HARBOR, "12", "maya");
    let facts = timeline.menu_facts(&message, false);
    assert!(facts.can_save && !facts.is_saved);
    // In the thread pane: not offered.
    assert!(!timeline.menu_facts(&message, true).can_save);
    // Not sent yet: not offered.
    let mut pending = message.clone();
    pending.send_state = MessageSendState::Pending;
    assert!(!timeline.menu_facts(&pending, false).can_save);
    // Saved: offered as "Remove from saved", in the thread pane too.
    timeline.saved_here.insert(msg("12"));
    assert!(timeline.menu_facts(&message, false).is_saved);
    assert!(timeline.menu_facts(&message, true).is_saved);
    // No account known: not offered.
    timeline.current_user_id = None;
    timeline.saved_here.clear();
    assert!(!timeline.menu_facts(&message, false).can_save);
}

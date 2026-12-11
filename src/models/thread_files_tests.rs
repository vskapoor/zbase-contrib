//! Slackbase: files chosen in a thread. Keybase gives only text a reply target,
//! so the send preview never sends them; "Send in conversation" moves them,
//! captions and all, to the conversation's preview, still unsent.
use super::*;
use crate::models::file_upload_model::MOVE_SETTLE;
use std::time::Duration;

const ON_SCREEN: &str = "kb_conv:made_up_a";

fn conversation() -> ConversationId {
    ConversationId::new(ON_SCREEN)
}

fn models_with_thread_draft() -> AppModels {
    let mut models = AppModels::empty_with_settings(SettingsModel::default());
    models.composer.conversation_id = conversation();
    models.open_thread(MessageId::new("root-1"));
    models.thread_draft_conversation = Some(conversation());
    models.thread_pane.reply_draft = "half typed reply".to_string();
    models
}

fn made_up_files() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/made/up/plan.pdf"),
        PathBuf::from("/made/up/photo.png"),
    ]
}

fn preview(models: &AppModels) -> &FileUploadLightboxModel {
    models
        .overlay
        .file_upload_lightbox
        .as_ref()
        .expect("the preview is open")
}

fn open_in_thread(models: &mut AppModels) {
    assert!(models.open_file_upload_lightbox(
        made_up_files(),
        UploadTarget::Thread,
        &conversation()
    ));
}

/// As if the move happened long enough ago for a deliberate Send.
fn let_the_move_settle(models: &mut AppModels) {
    let lightbox = models.overlay.file_upload_lightbox.as_mut().unwrap();
    lightbox.moved_at = lightbox
        .moved_at
        .map(|moved| moved - MOVE_SETTLE - Duration::from_millis(1));
}

#[test]
fn files_chosen_in_a_thread_are_never_sent_from_the_preview() {
    let mut models = models_with_thread_draft();
    open_in_thread(&mut models);
    assert!(models.file_upload_update_caption("for Monday".into()));
    assert!(!models.file_upload_send_current(), "Send is refused");
    assert!(!models.file_upload_send_all(), "Send All is refused");
    assert_eq!(preview(&models).target, UploadTarget::Thread);
    assert_eq!(preview(&models).candidates.len(), 2, "nothing dropped");
    assert_eq!(models.thread_pane.reply_draft, "half typed reply");
}

#[test]
fn send_in_conversation_moves_every_file_and_caption_unsent() {
    let mut models = models_with_thread_draft();
    open_in_thread(&mut models);
    assert!(models.file_upload_update_caption("for Monday".into()));
    assert!(models.file_upload_next());
    assert!(models.file_upload_update_caption("the photo".into()));

    assert!(models.file_upload_move_to_conversation(false));
    let moved = preview(&models);
    assert_eq!(
        moved.target,
        UploadTarget::Composer,
        "now the conversation's"
    );
    let captions: Vec<_> = moved
        .candidates
        .iter()
        .map(|c| c.caption.as_str())
        .collect();
    assert_eq!(captions, ["for Monday", "the photo"]);
    assert_eq!(moved.current_index, 1, "the person stays on the same file");
    assert_eq!(models.thread_pane.reply_draft, "half typed reply");
    assert!(
        !models.file_upload_move_to_conversation(false),
        "only once: it is already the conversation's"
    );
    let_the_move_settle(&mut models);
    // Only the person's own Send sends it, from the conversation.
    assert!(models.file_upload_send_all());
    assert!(models.overlay.file_upload_lightbox.is_none());
}

/// A double click on "Send in conversation", or Return held down, lands its
/// second press on Send: it must not send.
#[test]
fn a_second_press_right_after_the_move_sends_nothing() {
    let mut models = models_with_thread_draft();
    open_in_thread(&mut models);
    assert!(models.file_upload_move_to_conversation(false));
    assert!(!models.file_upload_send_all(), "Send All held back");
    assert!(!models.file_upload_send_current(), "Send held back");
    assert!(
        models.overlay.file_upload_lightbox.is_some(),
        "still open, unsent"
    );
    let_the_move_settle(&mut models);
    assert!(models.file_upload_send_current());
}

/// Return held down from the move never sends, however long it is held; the
/// next fresh Return, once let go, may.
#[test]
fn a_held_return_never_sends_moved_files() {
    let mut models = models_with_thread_draft();
    open_in_thread(&mut models);
    assert!(models.file_upload_move_to_conversation(true));
    let_the_move_settle(&mut models);
    assert!(
        !models.file_upload_return_may_send(),
        "still held, long after the move"
    );
    models.file_upload_note_return_released();
    assert!(models.file_upload_return_may_send(), "a fresh Return");

    // Moved by a click: the first Return after it may send (once settled).
    let mut models = models_with_thread_draft();
    open_in_thread(&mut models);
    assert!(models.file_upload_move_to_conversation(false));
    assert!(models.file_upload_return_may_send(), "Return not swallowed");

    // A preview of the conversation's own files is not held back.
    let mut models = models_with_thread_draft();
    assert!(models.open_file_upload_lightbox(
        made_up_files(),
        UploadTarget::Composer,
        &conversation()
    ));
    assert!(models.file_upload_return_may_send());
}

/// Files go only to the conversation they were chosen in.
#[test]
fn files_are_never_sent_to_another_conversation() {
    // Chosen in a thread of A; B is on screen by the time the preview opens.
    let mut models = models_with_thread_draft();
    let other = ConversationId::new("kb_conv:made_up_b");
    assert!(!models.open_file_upload_lightbox(made_up_files(), UploadTarget::Thread, &other));
    assert!(models.overlay.file_upload_lightbox.is_none());

    // Moved to A, then B came on screen with the preview still open (Back).
    open_in_thread(&mut models);
    assert!(models.file_upload_move_to_conversation(false));
    let_the_move_settle(&mut models);
    assert!(models.file_upload_update_caption("for Monday".into()));
    models.composer.conversation_id = other.clone();
    assert!(models.file_upload_conversation_changed());
    assert!(!models.file_upload_send_all(), "not sent to B");
    assert!(!models.file_upload_send_current(), "not sent to B");
    // Kept, caption and all, for when the person goes back to A.
    assert_eq!(preview(&models).candidates[0].caption, "for Monday");
    assert_eq!(models.thread_pane.reply_draft, "half typed reply");
    models.composer.conversation_id = conversation();
    assert!(!models.file_upload_conversation_changed());
    assert!(models.file_upload_send_all(), "sent from A");
}

#[test]
fn dismissing_discards_nothing_typed_in_the_thread() {
    let mut models = models_with_thread_draft();
    open_in_thread(&mut models);
    assert!(models.cancel_file_upload_lightbox());
    assert!(models.overlay.file_upload_lightbox.is_none());
    assert_eq!(models.thread_pane.reply_draft, "half typed reply");
}

#[test]
fn files_chosen_in_the_conversation_send_as_before() {
    let mut models = models_with_thread_draft();
    let open = |models: &mut AppModels| {
        assert!(models.open_file_upload_lightbox(
            made_up_files(),
            UploadTarget::Composer,
            &conversation()
        ));
    };
    open(&mut models);
    assert!(
        !models.file_upload_move_to_conversation(false),
        "nothing to move"
    );
    assert!(
        models.file_upload_send_current(),
        "no hold-back without a move"
    );
    open(&mut models);
    assert!(models.file_upload_send_all());
}

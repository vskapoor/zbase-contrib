//! G3 refusal tests for the Threads view and thread reply drafts (F3, E5, F5).
//!
//! Written from the frozen contract alone, before the behavior existed. The
//! builder may add tests but must not weaken or remove these; any change to
//! one is stated in the close-out with the reason.
//!
//! Keybase has no threads: a "thread" is a root message plus replies that point
//! at it, and message numbers are per conversation, so thread "10" in one
//! conversation is unrelated to thread "10" in another.

use super::*;
use crate::state::event::BackendEvent as Ev;
use crate::state::state::TimelineKey;

const CONV_A: &str = "kb_conv:aaaa";
const CONV_B: &str = "kb_conv:bbbb";
const WORKSPACE: &str = "ws_made_up";

fn conv(id: &str) -> ConversationId {
    ConversationId::new(id)
}

fn msg_id(id: &str) -> MessageId {
    MessageId::new(id)
}

fn workspace() -> WorkspaceId {
    WorkspaceId::new(WORKSPACE)
}

fn channel_route(id: &str) -> Route {
    Route::Channel {
        workspace_id: workspace(),
        channel_id: ChannelId::new(id),
    }
}

fn dm_route(id: &str) -> Route {
    Route::DirectMessage {
        workspace_id: workspace(),
        dm_id: DmId::new(id),
    }
}

fn threads_route() -> Route {
    Route::Threads {
        workspace_id: workspace(),
    }
}

fn thread_key(conversation: &str, root: &str) -> DraftKey {
    DraftKey::Thread {
        conversation_id: conv(conversation),
        root_id: msg_id(root),
    }
}

fn record(conversation: &str, id: &str, author: &str, root: Option<&str>) -> MessageRecord {
    MessageRecord {
        bot_username: None,
        id: msg_id(id),
        conversation_id: conv(conversation),
        author_id: UserId::new(author),
        reply_to: root.map(msg_id),
        thread_root_id: root.map(msg_id),
        timestamp_ms: Some(id.parse::<i64>().unwrap_or(1) * 1000),
        event: None,
        link_previews: Vec::new(),
        permalink: format!("kb://{conversation}/{id}"),
        fragments: vec![MessageFragment::Text(format!("text {id}"))],
        source_text: None,
        attachments: Vec::new(),
        reactions: Vec::new(),
        thread_reply_count: 0,
        send_state: MessageSendState::Sent,
        edited: None,
    }
}

/// A fresh state with conversation A ("kb_conv:aaaa", a channel) on screen.
fn state_in_a() -> UiState {
    let mut state = UiState::default();
    reduce_ui_action(&mut state, UiAction::Navigate(channel_route(CONV_A)));
    assert_eq!(state.timeline.conversation_id, Some(conv(CONV_A)));
    state
}

fn open_thread(state: &mut UiState, root: &str) -> ReducerOutput {
    reduce_ui_action(
        state,
        UiAction::OpenThread {
            root_id: msg_id(root),
        },
    )
}

fn type_draft(state: &mut UiState, key: DraftKey, text: &str) {
    reduce_ui_action(
        state,
        UiAction::UpdateDraft {
            key,
            text: text.to_string(),
        },
    );
}

fn send(state: &mut UiState, key: DraftKey) -> ReducerOutput {
    reduce_ui_action(state, UiAction::SendMessage { key })
}

fn send_attachment(state: &mut UiState, key: DraftKey) -> ReducerOutput {
    reduce_ui_action(
        state,
        UiAction::SendAttachment {
            key,
            local_path: "/made/up/path/photo.png".to_string(),
            filename: "photo.png".to_string(),
            caption: "a caption".to_string(),
        },
    )
}

/// Loads replies into the thread panel the way the backend answers LoadThread.
fn load_replies(state: &mut UiState, conversation: &str, root: &str, reply_ids: &[&str]) {
    let messages = reply_ids
        .iter()
        .map(|id| record(conversation, id, "theo", Some(root)))
        .collect();
    reduce_backend_event(
        state,
        Ev::MessagesPrepended {
            key: TimelineKey::Thread {
                conversation_id: conv(conversation),
                root_id: msg_id(root),
                requested_root_id: msg_id(root),
            },
            messages,
            cursor: None,
        },
    );
}

fn draft_text(state: &UiState, key: &DraftKey) -> Option<String> {
    state.drafts.get(key).map(|draft| draft.text.clone())
}

/// Every command that changes what Keybase or other people see.
fn is_keybase_write(command: &BackendCommand) -> bool {
    matches!(
        command,
        BackendCommand::SendMessage { .. }
            | BackendCommand::SendAttachment { .. }
            | BackendCommand::EditMessage { .. }
            | BackendCommand::DeleteMessage { .. }
            | BackendCommand::ReactToMessage { .. }
            | BackendCommand::PinMessage { .. }
            | BackendCommand::UnpinMessage { .. }
            | BackendCommand::MarkRead { .. }
            | BackendCommand::CreateConversation { .. }
            | BackendCommand::JoinChannel { .. }
            | BackendCommand::LeaveChannel { .. }
            | BackendCommand::SetConversationNotificationSettings { .. }
            | BackendCommand::FollowUser { .. }
            | BackendCommand::UnfollowUser { .. }
            | BackendCommand::StartCall { .. }
            | BackendCommand::LeaveCall { .. }
            | BackendCommand::Bots { .. }
    )
}

fn assert_no_keybase_write(output: &ReducerOutput, context: &str) {
    for effect in &output.effects {
        if let Effect::Backend(command) = effect {
            assert!(
                !is_keybase_write(command),
                "{context}: produced a Keybase write {command:?}"
            );
            assert!(
                !matches!(command, BackendCommand::LoadConversation { .. }),
                "{context}: produced LoadConversation {command:?}"
            );
        }
    }
}

/// Exactly one effect, and it is the local Threads read.
fn assert_only_threads_inbox_read(output: &ReducerOutput, context: &str) {
    assert_no_keybase_write(output, context);
    assert_eq!(
        output.effects.len(),
        1,
        "{context}: expected exactly one effect, got {:?}",
        output.effects
    );
    assert!(
        matches!(
            output.effects[0],
            Effect::Backend(BackendCommand::LoadThreadsInbox)
        ),
        "{context}: expected LoadThreadsInbox, got {:?}",
        output.effects[0]
    );
}

fn send_messages(output: &ReducerOutput) -> Vec<(ConversationId, Option<MessageId>, DraftKey)> {
    output
        .effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Backend(BackendCommand::SendMessage {
                conversation_id,
                reply_to,
                draft_key,
                ..
            }) => Some((conversation_id.clone(), reply_to.clone(), draft_key.clone())),
            _ => None,
        })
        .collect()
}

fn send_attachments(output: &ReducerOutput) -> Vec<(ConversationId, DraftKey)> {
    output
        .effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Backend(BackendCommand::SendAttachment {
                conversation_id,
                draft_key,
                ..
            }) => Some((conversation_id.clone(), draft_key.clone())),
            _ => None,
        })
        .collect()
}

/// A refused send: nothing that writes to Keybase, to any conversation.
fn assert_nothing_sent(output: &ReducerOutput, context: &str) {
    assert!(
        send_messages(output).is_empty(),
        "{context}: a SendMessage was produced: {:?}",
        output.effects
    );
    assert!(
        send_attachments(output).is_empty(),
        "{context}: a SendAttachment was produced: {:?}",
        output.effects
    );
    assert_no_keybase_write(output, context);
}

fn assert_thread_panel_closed(state: &UiState, context: &str) {
    assert!(!state.thread.open, "{context}: thread panel still open");
    assert_eq!(
        state.thread.root_message_id, None,
        "{context}: thread root still set"
    );
    assert_eq!(
        state.navigation.active_thread_root, None,
        "{context}: active thread root still set"
    );
    assert!(
        state.thread.reply_draft.is_empty(),
        "{context}: reply draft still shown: {:?}",
        state.thread.reply_draft
    );
}

// ---------------------------------------------------------------- F3

#[test]
fn f3_going_to_threads_only_reads() {
    let mut state = UiState::default();
    let output = reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    assert_only_threads_inbox_read(&output, "Navigate(Threads) from a fresh start");
}

#[test]
fn f3_going_to_threads_from_a_conversation_with_a_thread_open_only_reads() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    load_replies(&mut state, CONV_A, "10", &["11", "12"]);
    type_draft(&mut state, thread_key(CONV_A, "10"), "half a reply");
    type_draft(
        &mut state,
        DraftKey::Conversation(conv(CONV_A)),
        "half a message",
    );
    let output = reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    assert_only_threads_inbox_read(&output, "Navigate(Threads) from conversation A");
}

#[test]
fn f3_opening_the_threads_view_twice_reads_once_each_time_and_writes_nothing() {
    let mut state = state_in_a();
    let first = reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    assert_only_threads_inbox_read(&first, "first Navigate(Threads)");
    let second = reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    assert_only_threads_inbox_read(&second, "second Navigate(Threads)");
}

#[test]
fn f3_try_again_only_reads() {
    let mut state = state_in_a();
    reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    let output = reduce_ui_action(&mut state, UiAction::ReloadThreadsInbox);
    assert_only_threads_inbox_read(&output, "ReloadThreadsInbox");
}

#[test]
fn f3_try_again_after_a_failed_read_only_reads() {
    let mut state = UiState::default();
    reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    reduce_backend_event(
        &mut state,
        Ev::ThreadsInboxLoaded(Err("made-up read failure".to_string())),
    );
    let output = reduce_ui_action(&mut state, UiAction::ReloadThreadsInbox);
    assert_only_threads_inbox_read(&output, "ReloadThreadsInbox after a failure");
    let again = reduce_ui_action(&mut state, UiAction::ReloadThreadsInbox);
    assert_only_threads_inbox_read(&again, "second ReloadThreadsInbox");
}

#[test]
fn f3_going_to_threads_does_not_send_a_pending_thread_draft() {
    // A typed but unsent reply must not be sent by leaving for the Threads view.
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    type_draft(&mut state, thread_key(CONV_A, "10"), "do not send me");
    let output = reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    assert_nothing_sent(&output, "Navigate(Threads) with a typed reply");
    let retry = reduce_ui_action(&mut state, UiAction::ReloadThreadsInbox);
    assert_nothing_sent(&retry, "ReloadThreadsInbox with a typed reply");
}

#[test]
fn f3_opening_a_thread_only_loads_that_thread_in_the_conversation_on_screen() {
    let mut state = state_in_a();
    let output = open_thread(&mut state, "10");
    assert_no_keybase_write(&output, "OpenThread in A");
    assert_eq!(
        output.effects.len(),
        1,
        "OpenThread: expected exactly one effect, got {:?}",
        output.effects
    );
    match &output.effects[0] {
        Effect::Backend(BackendCommand::LoadThread {
            conversation_id,
            root_id,
        }) => {
            assert_eq!(conversation_id, &conv(CONV_A));
            assert_eq!(root_id, &msg_id("10"));
        }
        other => panic!("OpenThread: expected LoadThread, got {other:?}"),
    }
}

#[test]
fn f3_opening_the_same_root_number_in_another_conversation_loads_only_that_conversation() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    reduce_ui_action(&mut state, UiAction::Navigate(dm_route(CONV_B)));
    let output = open_thread(&mut state, "10");
    assert_no_keybase_write(&output, "OpenThread in B");
    assert_eq!(output.effects.len(), 1, "{:?}", output.effects);
    match &output.effects[0] {
        Effect::Backend(BackendCommand::LoadThread {
            conversation_id,
            root_id,
        }) => {
            assert_eq!(
                conversation_id,
                &conv(CONV_B),
                "loaded the wrong conversation"
            );
            assert_eq!(root_id, &msg_id("10"));
        }
        other => panic!("OpenThread in B: expected LoadThread, got {other:?}"),
    }
}

// ---------------------------------------------------------------- E5

#[test]
fn e5_going_to_threads_closes_the_thread_panel() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    load_replies(&mut state, CONV_A, "10", &["11"]);
    type_draft(&mut state, thread_key(CONV_A, "10"), "my unsent reply");
    assert!(state.thread.open);
    assert_eq!(state.thread.reply_draft, "my unsent reply");

    reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    assert_thread_panel_closed(&state, "after Navigate(Threads)");
}

#[test]
fn e5_going_to_threads_twice_leaves_the_panel_closed() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    type_draft(&mut state, thread_key(CONV_A, "10"), "my unsent reply");
    reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    assert_thread_panel_closed(&state, "after Navigate(Threads) twice");
    reduce_ui_action(&mut state, UiAction::ReloadThreadsInbox);
    assert_thread_panel_closed(&state, "after ReloadThreadsInbox");
}

#[test]
fn e5_reply_draft_survives_going_to_threads_and_comes_back() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "my unsent reply");

    reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    assert_eq!(
        draft_text(&state, &key).as_deref(),
        Some("my unsent reply"),
        "draft lost from state.drafts after Navigate(Threads)"
    );

    reduce_ui_action(&mut state, UiAction::Navigate(channel_route(CONV_A)));
    open_thread(&mut state, "10");
    assert_eq!(state.thread.reply_draft, "my unsent reply");
    assert_eq!(draft_text(&state, &key).as_deref(), Some("my unsent reply"));
}

#[test]
fn e5_typing_while_on_threads_view_with_no_thread_open_shows_nothing_in_the_panel() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    type_draft(&mut state, thread_key(CONV_A, "10"), "late keystroke");
    assert!(
        state.thread.reply_draft.is_empty(),
        "a closed panel showed a draft: {:?}",
        state.thread.reply_draft
    );
    assert_eq!(
        draft_text(&state, &thread_key(CONV_A, "10")).as_deref(),
        Some("late keystroke")
    );
}

// ---------------------------------------------------------------- F5: drafts

#[test]
fn f5_draft_never_shown_in_another_conversations_thread() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    type_draft(&mut state, thread_key(CONV_A, "10"), "for maya in A");

    reduce_ui_action(&mut state, UiAction::Navigate(dm_route(CONV_B)));
    open_thread(&mut state, "10");
    assert_eq!(
        state.thread.reply_draft, "",
        "A's thread 10 draft was shown in B's thread 10"
    );

    reduce_ui_action(&mut state, UiAction::Navigate(channel_route(CONV_A)));
    open_thread(&mut state, "10");
    assert_eq!(state.thread.reply_draft, "for maya in A");
}

#[test]
fn f5_same_root_number_keeps_two_separate_drafts() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    type_draft(&mut state, thread_key(CONV_A, "10"), "draft in A");

    reduce_ui_action(&mut state, UiAction::Navigate(dm_route(CONV_B)));
    open_thread(&mut state, "10");
    type_draft(&mut state, thread_key(CONV_B, "10"), "draft in B");
    assert_eq!(state.thread.reply_draft, "draft in B");

    assert_eq!(
        draft_text(&state, &thread_key(CONV_A, "10")).as_deref(),
        Some("draft in A")
    );
    assert_eq!(
        draft_text(&state, &thread_key(CONV_B, "10")).as_deref(),
        Some("draft in B")
    );

    reduce_ui_action(&mut state, UiAction::Navigate(channel_route(CONV_A)));
    open_thread(&mut state, "10");
    assert_eq!(state.thread.reply_draft, "draft in A");

    reduce_ui_action(&mut state, UiAction::Navigate(dm_route(CONV_B)));
    open_thread(&mut state, "10");
    assert_eq!(state.thread.reply_draft, "draft in B");
}

#[test]
fn f5_updating_a_draft_for_another_conversations_thread_does_not_change_the_panel() {
    let mut state = state_in_a();
    reduce_ui_action(&mut state, UiAction::Navigate(dm_route(CONV_B)));
    open_thread(&mut state, "10");
    type_draft(&mut state, thread_key(CONV_B, "10"), "B's own text");

    type_draft(&mut state, thread_key(CONV_A, "10"), "stray text for A");
    assert_eq!(
        state.thread.reply_draft, "B's own text",
        "an update for A's thread changed B's open panel"
    );
    assert_eq!(
        draft_text(&state, &thread_key(CONV_B, "10")).as_deref(),
        Some("B's own text")
    );
}

#[test]
fn f5_updating_a_draft_for_another_thread_in_the_same_conversation_does_not_change_the_panel() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    type_draft(&mut state, thread_key(CONV_A, "10"), "reply to 10");
    type_draft(&mut state, thread_key(CONV_A, "20"), "reply to 20");
    assert_eq!(state.thread.reply_draft, "reply to 10");
}

// ---------------------------------------------------------------- F5: sending

#[test]
fn f5_send_into_the_open_thread_replies_to_the_last_loaded_reply() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    load_replies(&mut state, CONV_A, "10", &["11", "12"]);
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "thanks theo");

    let output = send(&mut state, key.clone());
    let sends = send_messages(&output);
    assert_eq!(
        sends.len(),
        1,
        "expected exactly one SendMessage: {:?}",
        output.effects
    );
    let (conversation_id, reply_to, draft_key) = &sends[0];
    assert_eq!(conversation_id, &conv(CONV_A));
    assert_eq!(reply_to, &Some(msg_id("12")));
    assert_eq!(draft_key, &key);
    assert!(send_attachments(&output).is_empty());
}

#[test]
fn f5_send_into_the_open_thread_with_no_replies_loaded_replies_to_the_root() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "first reply");

    let output = send(&mut state, key);
    let sends = send_messages(&output);
    assert_eq!(
        sends.len(),
        1,
        "expected exactly one SendMessage: {:?}",
        output.effects
    );
    assert_eq!(sends[0].0, conv(CONV_A));
    assert_eq!(sends[0].1, Some(msg_id("10")));
}

#[test]
fn f5_send_refused_when_another_conversation_is_on_screen() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "meant for A");

    // B is on screen with its own thread "10" open: same number, other conversation.
    reduce_ui_action(&mut state, UiAction::Navigate(dm_route(CONV_B)));
    open_thread(&mut state, "10");
    load_replies(&mut state, CONV_B, "10", &["11"]);

    let output = send(&mut state, key.clone());
    assert_nothing_sent(&output, "A's thread draft sent while B is on screen");
    assert_eq!(draft_text(&state, &key).as_deref(), Some("meant for A"));
}

#[test]
fn f5_send_refused_right_after_navigating_away() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "meant for A");

    reduce_ui_action(&mut state, UiAction::Navigate(dm_route(CONV_B)));
    let output = send(&mut state, key.clone());
    assert_nothing_sent(&output, "send right after navigating to B");
    assert_eq!(draft_text(&state, &key).as_deref(), Some("meant for A"));
}

#[test]
fn f5_send_refused_after_going_to_threads() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "meant for A");

    reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    let output = send(&mut state, key.clone());
    assert_nothing_sent(&output, "send while on the Threads view");
    assert_eq!(draft_text(&state, &key).as_deref(), Some("meant for A"));
}

#[test]
fn f5_send_refused_when_another_thread_is_open() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "meant for thread 10");

    open_thread(&mut state, "20");
    let output = send(&mut state, key.clone());
    assert_nothing_sent(&output, "thread 10 draft sent while thread 20 is open");
    assert_eq!(
        draft_text(&state, &key).as_deref(),
        Some("meant for thread 10")
    );
}

#[test]
fn f5_send_refused_when_no_thread_is_open() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "meant for thread 10");

    reduce_ui_action(&mut state, UiAction::CloseRightPane);
    let output = send(&mut state, key.clone());
    assert_nothing_sent(&output, "thread draft sent with the panel closed");
    assert_eq!(
        draft_text(&state, &key).as_deref(),
        Some("meant for thread 10")
    );
}

#[test]
fn f5_send_refused_for_a_thread_never_opened() {
    // A draft key for a thread that was never opened in this session.
    let mut state = state_in_a();
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "restored from disk");
    let output = send(&mut state, key.clone());
    assert_nothing_sent(&output, "send for a thread never opened");
    assert_eq!(
        draft_text(&state, &key).as_deref(),
        Some("restored from disk")
    );
}

#[test]
fn f5_send_refused_for_another_conversations_key_with_the_same_root_open() {
    // B on screen, B's thread 10 open; a send with A's key for "10" must not
    // reach B (or A).
    let mut state = UiState::default();
    reduce_ui_action(&mut state, UiAction::Navigate(dm_route(CONV_B)));
    open_thread(&mut state, "10");
    let a_key = thread_key(CONV_A, "10");
    type_draft(&mut state, a_key.clone(), "A text");
    type_draft(&mut state, thread_key(CONV_B, "10"), "B text");

    let output = send(&mut state, a_key.clone());
    assert_nothing_sent(&output, "A's key while B's thread 10 is open");
    assert_eq!(draft_text(&state, &a_key).as_deref(), Some("A text"));
    assert_eq!(
        draft_text(&state, &thread_key(CONV_B, "10")).as_deref(),
        Some("B text"),
        "B's draft was touched by a refused send for A"
    );
}

#[test]
fn f5_after_returning_the_same_draft_sends_to_its_own_conversation() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "meant for A");

    reduce_ui_action(&mut state, UiAction::Navigate(dm_route(CONV_B)));
    open_thread(&mut state, "10");
    assert_nothing_sent(&send(&mut state, key.clone()), "while in B");

    reduce_ui_action(&mut state, UiAction::Navigate(channel_route(CONV_A)));
    open_thread(&mut state, "10");
    let output = send(&mut state, key.clone());
    let sends = send_messages(&output);
    assert_eq!(sends.len(), 1, "{:?}", output.effects);
    assert_eq!(sends[0].0, conv(CONV_A));
    assert_eq!(sends[0].1, Some(msg_id("10")));
}

#[test]
fn f5_empty_or_whitespace_thread_draft_sends_nothing() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");

    // No draft at all.
    assert_nothing_sent(&send(&mut state, key.clone()), "no draft");

    type_draft(&mut state, key.clone(), "");
    assert_nothing_sent(&send(&mut state, key.clone()), "empty draft");

    type_draft(&mut state, key.clone(), "   \n\t ");
    assert_nothing_sent(&send(&mut state, key.clone()), "whitespace draft");
}

#[test]
fn f5_conversation_draft_send_is_unchanged() {
    // Sanity: a non-thread draft still sends to its conversation, as a non-reply.
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = DraftKey::Conversation(conv(CONV_A));
    type_draft(&mut state, key.clone(), "hello channel");
    let output = send(&mut state, key);
    let sends = send_messages(&output);
    assert_eq!(sends.len(), 1, "{:?}", output.effects);
    assert_eq!(sends[0].0, conv(CONV_A));
    assert_eq!(sends[0].1, None);
}

// ---------------------------------------------------------------- F5: attachments

/// Keybase gives only text a reply target, so a file aimed at a thread would
/// land in the main conversation. Even into the open thread it is refused and
/// nothing shows as sending; the thread pane offers "Send in conversation".
#[test]
fn f5_attachment_into_the_open_thread_is_refused() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "half typed reply");
    let messages_before = state.timeline.messages.len();
    let replies_before = state.thread.replies.len();
    let output = send_attachment(&mut state, key.clone());
    assert_nothing_sent(&output, "a file aimed at the open thread");
    assert_eq!(state.timeline.messages.len(), messages_before);
    assert_eq!(state.thread.replies.len(), replies_before);
    assert_eq!(
        draft_text(&state, &key).as_deref(),
        Some("half typed reply")
    );
    // The same file from the conversation's own message box is sent.
    let from_conversation = send_attachment(&mut state, DraftKey::Conversation(conv(CONV_A)));
    assert_eq!(send_attachments(&from_conversation).len(), 1);
}

#[test]
fn f5_attachment_refused_when_another_conversation_is_on_screen() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    let key = thread_key(CONV_A, "10");
    type_draft(&mut state, key.clone(), "caption text");

    reduce_ui_action(&mut state, UiAction::Navigate(dm_route(CONV_B)));
    open_thread(&mut state, "10");
    let output = send_attachment(&mut state, key.clone());
    assert_nothing_sent(&output, "A's thread attachment while B is on screen");
    assert_eq!(draft_text(&state, &key).as_deref(), Some("caption text"));
}

#[test]
fn f5_attachment_refused_when_another_thread_is_open() {
    let mut state = state_in_a();
    open_thread(&mut state, "20");
    let output = send_attachment(&mut state, thread_key(CONV_A, "10"));
    assert_nothing_sent(&output, "thread 10 attachment while thread 20 is open");
}

#[test]
fn f5_attachment_refused_when_no_thread_is_open() {
    let mut state = state_in_a();
    open_thread(&mut state, "10");
    reduce_ui_action(&mut state, UiAction::CloseRightPane);
    let closed = send_attachment(&mut state, thread_key(CONV_A, "10"));
    assert_nothing_sent(&closed, "thread attachment with the panel closed");

    open_thread(&mut state, "10");
    reduce_ui_action(&mut state, UiAction::Navigate(threads_route()));
    let on_threads = send_attachment(&mut state, thread_key(CONV_A, "10"));
    assert_nothing_sent(&on_threads, "thread attachment while on the Threads view");
}

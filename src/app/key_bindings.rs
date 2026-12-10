//! Shared commands and explicit platform editing bindings.
use super::shortcuts::command_keys;
use crate::app::commands;
use crate::views::input::{
    Backspace, Copy, Cut, Delete, DeleteWordBackward, Down, End, Home, InsertNewline, Left,
    MoveToNextWordEnd, MoveToPreviousWordStart, Paste, Redo, Right, SelectAll, SelectDown,
    SelectEnd, SelectHome, SelectLeft, SelectRight, SelectToNextWordEnd, SelectToPreviousWordStart,
    SelectUp, Undo, Up,
};
#[cfg(target_os = "macos")]
use crate::views::input::{
    DeleteToBeginningOfLine, DeleteToEndOfLine, DeleteToEndOfParagraph, DeleteWordForward,
    MoveToBeginningOfLine, MoveToBeginningOfParagraph, MoveToEndOfLine, MoveToEndOfParagraph,
    SelectToBeginningOfLine, SelectToEndOfLine, ShowCharacterPalette,
};
use crate::views::pane_width::PANE_EDGE_KEY_CONTEXT;
use gpui_kit::{App, KeyBinding};

/// Where T opens a thread: the main window, with no text field anywhere in the
/// focus path (every text field carries one of these contexts).
pub(crate) const REPLY_IN_THREAD_CONTEXT: &str = "Workspace && !TextField && !MultilineTextField && !QuickSwitcherTextField && !FindInChatTextField && !LayoutControl";

pub fn install(cx: &mut App) {
    cx.bind_keys([
        command_binding("cmd-q", commands::QuitApp, Some("Workspace"), cx),
        command_binding("cmd-w", commands::CloseWindow, Some("SettingsWindow"), cx),
        command_binding("cmd-q", commands::QuitApp, Some("SettingsWindow"), cx),
        // macOS only: elsewhere `cmd-` becomes `ctrl-`, and ctrl-h is backspace.
        #[cfg(target_os = "macos")]
        command_binding("cmd-h", commands::HideApp, None, cx),
        #[cfg(target_os = "macos")]
        command_binding("alt-cmd-h", commands::HideOtherApps, None, cx),
        command_binding("cmd-w", commands::CloseWindow, Some("Workspace"), cx),
        command_binding("cmd-[", commands::NavigateBack, Some("Workspace"), cx),
        command_binding("cmd-]", commands::NavigateForward, Some("Workspace"), cx),
        command_binding("cmd-shift-a", commands::ShowActivity, Some("Workspace"), cx),
        command_binding("cmd-,", commands::OpenPreferences, Some("Workspace"), cx),
        command_binding(
            "alt-cmd-1",
            commands::SortSidebarByRecent,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "alt-cmd-2",
            commands::GroupSidebarByTeam,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "alt-cmd-3",
            commands::ToggleSidebarUnreadOnly,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "alt-cmd-s",
            commands::ToggleStarConversation,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "cmd-shift-\\",
            commands::ToggleThreadPane,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "cmd-shift-m",
            commands::ToggleMembersPane,
            Some("Workspace"),
            cx,
        ),
        // Installed once at launch; the handler does nothing while Catch me
        // up is off.
        command_binding("cmd-shift-u", commands::CatchMeUp, Some("Workspace"), cx),
        // The right-hand panel's focused edge: arrow keys resize the panel
        // only here, so arrow keys everywhere else keep their own actions.
        KeyBinding::new(
            "left",
            commands::WidenRightPane,
            Some(PANE_EDGE_KEY_CONTEXT),
        ),
        KeyBinding::new(
            "right",
            commands::NarrowRightPane,
            Some(PANE_EDGE_KEY_CONTEXT),
        ),
        KeyBinding::new(
            "shift-left",
            commands::WidenRightPaneMore,
            Some(PANE_EDGE_KEY_CONTEXT),
        ),
        KeyBinding::new(
            "shift-right",
            commands::NarrowRightPaneMore,
            Some(PANE_EDGE_KEY_CONTEXT),
        ),
        command_binding(
            "cmd-shift-d",
            commands::ToggleDetailsPane,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "cmd-shift-f",
            commands::OpenFilesPane,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "cmd-shift-s",
            commands::ToggleSplashScreen,
            Some("Workspace"),
            cx,
        ),
        command_binding("cmd-1", commands::ShowHome, Some("Workspace"), cx),
        command_binding(
            "cmd-2",
            commands::OpenQuickSwitcherRecent2,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "cmd-3",
            commands::OpenQuickSwitcherRecent3,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "cmd-4",
            commands::OpenQuickSwitcherRecent4,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "cmd-5",
            commands::OpenQuickSwitcherRecent5,
            Some("Workspace"),
            cx,
        ),
        command_binding("cmd-j", commands::OpenSearch, Some("Workspace"), cx),
        command_binding("cmd-f", commands::ToggleFindInChat, Some("Workspace"), cx),
        KeyBinding::new("enter", commands::ConfirmPrimary, Some("Workspace")),
        // G3 (E6): Slack's T opens the highlighted message's thread. Never while
        // a text field has focus, so typing "t" anywhere still types it.
        KeyBinding::new("t", commands::ReplyInThread, Some(REPLY_IN_THREAD_CONTEXT)),
        // Slackbase: the floating message bar by keyboard. Shift-Tab leaves the
        // composer for the messages (Up and Down move between them); Right and
        // Left step along the highlighted message's bar, Enter presses, Escape
        // lets go, and Tab goes back to the composer. Only with no text field
        // focused, so arrows and Tab keep their meaning while typing.
        KeyBinding::new(
            "shift-tab",
            commands::FocusMessages,
            Some("MultilineTextField"),
        ),
        KeyBinding::new(
            "tab",
            commands::FocusComposer,
            Some(REPLY_IN_THREAD_CONTEXT),
        ),
        KeyBinding::new(
            "right",
            commands::MessageBarNext,
            Some(REPLY_IN_THREAD_CONTEXT),
        ),
        KeyBinding::new(
            "left",
            commands::MessageBarPrevious,
            Some(REPLY_IN_THREAD_CONTEXT),
        ),
        KeyBinding::new(
            "tab",
            commands::AcceptAutocomplete,
            Some("MultilineTextField"),
        ),
        // Slackbase: the Slack-style layout's controls (Search, Recent,
        // compose, the conversation's tabs, member faces, Catch up). Their own
        // context outranks the window's, so these keys act on the control.
        KeyBinding::new(
            "tab",
            commands::LayoutNext,
            Some(crate::views::layout_controls::LAYOUT_CONTROL_CONTEXT),
        ),
        KeyBinding::new(
            "shift-tab",
            commands::LayoutPrevious,
            Some(crate::views::layout_controls::LAYOUT_CONTROL_CONTEXT),
        ),
        // From the messages, Shift-Tab comes in at the last control.
        KeyBinding::new(
            "shift-tab",
            commands::LayoutPrevious,
            Some(REPLY_IN_THREAD_CONTEXT),
        ),
        KeyBinding::new(
            "enter",
            commands::LayoutActivate,
            Some(crate::views::layout_controls::LAYOUT_CONTROL_CONTEXT),
        ),
        KeyBinding::new(
            "space",
            commands::LayoutActivate,
            Some(crate::views::layout_controls::LAYOUT_CONTROL_CONTEXT),
        ),
        KeyBinding::new(
            "up",
            commands::LayoutUp,
            Some(crate::views::layout_controls::LAYOUT_CONTROL_CONTEXT),
        ),
        KeyBinding::new(
            "down",
            commands::LayoutDown,
            Some(crate::views::layout_controls::LAYOUT_CONTROL_CONTEXT),
        ),
        KeyBinding::new(
            "escape",
            commands::LayoutEscape,
            Some(crate::views::layout_controls::LAYOUT_CONTROL_CONTEXT),
        ),
        KeyBinding::new("up", commands::SelectPrevious, Some("Workspace")),
        KeyBinding::new("down", commands::SelectNext, Some("Workspace")),
        KeyBinding::new("tab", commands::SelectNext, Some("QuickSwitcherTextField")),
        KeyBinding::new(
            "shift-tab",
            commands::SelectPrevious,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new("backspace", Backspace, Some("QuickSwitcherTextField")),
        KeyBinding::new("delete", Delete, Some("QuickSwitcherTextField")),
        KeyBinding::new("left", Left, Some("QuickSwitcherTextField")),
        KeyBinding::new("right", Right, Some("QuickSwitcherTextField")),
        KeyBinding::new("shift-left", SelectLeft, Some("QuickSwitcherTextField")),
        KeyBinding::new("shift-right", SelectRight, Some("QuickSwitcherTextField")),
        command_binding("cmd-a", SelectAll, Some("QuickSwitcherTextField"), cx),
        command_binding("cmd-v", Paste, Some("QuickSwitcherTextField"), cx),
        command_binding("cmd-c", Copy, Some("QuickSwitcherTextField"), cx),
        command_binding("cmd-x", Cut, Some("QuickSwitcherTextField"), cx),
        command_binding("cmd-z", Undo, Some("QuickSwitcherTextField"), cx),
        command_binding("cmd-shift-z", Redo, Some("QuickSwitcherTextField"), cx),
        KeyBinding::new("home", Home, Some("QuickSwitcherTextField")),
        KeyBinding::new("end", End, Some("QuickSwitcherTextField")),
        KeyBinding::new("shift-home", SelectHome, Some("QuickSwitcherTextField")),
        KeyBinding::new("shift-end", SelectEnd, Some("QuickSwitcherTextField")),
        KeyBinding::new("alt-up", commands::SelectSidebarPrevious, Some("Workspace")),
        KeyBinding::new("alt-down", commands::SelectSidebarNext, Some("Workspace")),
        // KB-S6: the next and previous unread conversation, as Slack's
        // Option-Shift-Down and Up. Workspace-wide, so they also work while
        // typing: no text field binds these keys.
        KeyBinding::new(
            "alt-shift-down",
            commands::JumpToNextUnread,
            Some("Workspace"),
        ),
        KeyBinding::new(
            "alt-shift-up",
            commands::JumpToPreviousUnread,
            Some("Workspace"),
        ),
        KeyBinding::new(
            "alt-enter",
            commands::ActivateSidebarSelection,
            Some("Workspace"),
        ),
        command_binding("cmd-n", commands::OpenNewChat, Some("Workspace"), cx),
        command_binding("cmd-enter", commands::StartNewChat, Some("Workspace"), cx),
        command_binding(
            "cmd-b",
            commands::FormatBold,
            Some("MultilineTextField"),
            cx,
        ),
        command_binding(
            "cmd-i",
            commands::FormatItalic,
            Some("MultilineTextField"),
            cx,
        ),
        command_binding(
            "cmd-e",
            commands::FormatCode,
            Some("MultilineTextField"),
            cx,
        ),
        command_binding(
            "cmd-k",
            commands::ToggleQuickSwitcher,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "cmd-shift-p",
            commands::ToggleCommandPalette,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "cmd-shift-i",
            commands::ToggleKeybaseInspector,
            Some("Workspace"),
            cx,
        ),
        command_binding(
            "cmd-shift-b",
            commands::ToggleBenchmarkCapture,
            Some("Workspace"),
            cx,
        ),
        KeyBinding::new("escape", commands::DismissOverlays, Some("Workspace")),
        KeyBinding::new(
            "enter",
            commands::FindNextMatch,
            Some("FindInChatTextField"),
        ),
        KeyBinding::new(
            "shift-enter",
            commands::FindPrevMatch,
            Some("FindInChatTextField"),
        ),
        KeyBinding::new(
            "escape",
            commands::CloseFindInChat,
            Some("FindInChatTextField"),
        ),
        KeyBinding::new("backspace", Backspace, Some("TextField")),
        KeyBinding::new("delete", Delete, Some("TextField")),
        KeyBinding::new("left", Left, Some("TextField")),
        KeyBinding::new("right", Right, Some("TextField")),
        KeyBinding::new("shift-left", SelectLeft, Some("TextField")),
        KeyBinding::new("shift-right", SelectRight, Some("TextField")),
        command_binding("cmd-a", SelectAll, Some("TextField"), cx),
        command_binding("cmd-v", Paste, Some("TextField"), cx),
        command_binding("cmd-c", Copy, Some("TextField"), cx),
        command_binding("cmd-x", Cut, Some("TextField"), cx),
        command_binding("cmd-z", Undo, Some("TextField"), cx),
        command_binding("cmd-shift-z", Redo, Some("TextField"), cx),
        KeyBinding::new("home", Home, Some("TextField")),
        KeyBinding::new("end", End, Some("TextField")),
        KeyBinding::new("shift-home", SelectHome, Some("TextField")),
        KeyBinding::new("shift-end", SelectEnd, Some("TextField")),
        KeyBinding::new("backspace", Backspace, Some("MultilineTextField")),
        KeyBinding::new("delete", Delete, Some("MultilineTextField")),
        KeyBinding::new("left", Left, Some("MultilineTextField")),
        KeyBinding::new("right", Right, Some("MultilineTextField")),
        KeyBinding::new("up", Up, Some("MultilineTextField")),
        KeyBinding::new("down", Down, Some("MultilineTextField")),
        KeyBinding::new("shift-left", SelectLeft, Some("MultilineTextField")),
        KeyBinding::new("shift-right", SelectRight, Some("MultilineTextField")),
        KeyBinding::new("shift-up", SelectUp, Some("MultilineTextField")),
        KeyBinding::new("shift-down", SelectDown, Some("MultilineTextField")),
        command_binding("cmd-a", SelectAll, Some("MultilineTextField"), cx),
        command_binding("cmd-v", Paste, Some("MultilineTextField"), cx),
        command_binding("cmd-c", Copy, Some("MultilineTextField"), cx),
        command_binding("cmd-x", Cut, Some("MultilineTextField"), cx),
        command_binding("cmd-z", Undo, Some("MultilineTextField"), cx),
        command_binding("cmd-shift-z", Redo, Some("MultilineTextField"), cx),
        KeyBinding::new("home", Home, Some("MultilineTextField")),
        KeyBinding::new("end", End, Some("MultilineTextField")),
        KeyBinding::new("shift-home", SelectHome, Some("MultilineTextField")),
        KeyBinding::new("shift-end", SelectEnd, Some("MultilineTextField")),
        KeyBinding::new("shift-enter", InsertNewline, Some("MultilineTextField")),
        KeyBinding::new("left", Left, Some("SelectableText")),
        KeyBinding::new("right", Right, Some("SelectableText")),
        KeyBinding::new("up", Up, Some("SelectableText")),
        KeyBinding::new("down", Down, Some("SelectableText")),
        KeyBinding::new("shift-left", SelectLeft, Some("SelectableText")),
        KeyBinding::new("shift-right", SelectRight, Some("SelectableText")),
        KeyBinding::new("shift-up", SelectUp, Some("SelectableText")),
        KeyBinding::new("shift-down", SelectDown, Some("SelectableText")),
        command_binding("cmd-a", SelectAll, Some("SelectableText"), cx),
        command_binding("cmd-c", Copy, Some("SelectableText"), cx),
        KeyBinding::new("home", Home, Some("SelectableText")),
        KeyBinding::new("end", End, Some("SelectableText")),
        KeyBinding::new("shift-home", SelectHome, Some("SelectableText")),
        KeyBinding::new("shift-end", SelectEnd, Some("SelectableText")),
    ]);
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new(
            "alt-backspace",
            DeleteWordBackward,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "cmd-backspace",
            DeleteToBeginningOfLine,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "cmd-delete",
            DeleteToEndOfLine,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new("ctrl-k", DeleteToEndOfLine, Some("QuickSwitcherTextField")),
        KeyBinding::new("ctrl-h", Backspace, Some("QuickSwitcherTextField")),
        KeyBinding::new("ctrl-b", Left, Some("QuickSwitcherTextField")),
        KeyBinding::new("ctrl-f", Right, Some("QuickSwitcherTextField")),
        KeyBinding::new(
            "alt-b",
            MoveToPreviousWordStart,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new("alt-f", MoveToNextWordEnd, Some("QuickSwitcherTextField")),
        KeyBinding::new(
            "alt-left",
            MoveToPreviousWordStart,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "alt-right",
            MoveToNextWordEnd,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "cmd-left",
            MoveToBeginningOfLine,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new("cmd-right", MoveToEndOfLine, Some("QuickSwitcherTextField")),
        KeyBinding::new(
            "alt-shift-left",
            SelectToPreviousWordStart,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "alt-shift-right",
            SelectToNextWordEnd,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "cmd-shift-left",
            SelectToBeginningOfLine,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "cmd-shift-right",
            SelectToEndOfLine,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new("ctrl-/", Undo, Some("QuickSwitcherTextField")),
        KeyBinding::new(
            "ctrl-a",
            MoveToBeginningOfLine,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new("ctrl-e", MoveToEndOfLine, Some("QuickSwitcherTextField")),
        KeyBinding::new("ctrl-d", Delete, Some("QuickSwitcherTextField")),
        KeyBinding::new(
            "ctrl-cmd-space",
            ShowCharacterPalette,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new("alt-backspace", DeleteWordBackward, Some("TextField")),
        KeyBinding::new("cmd-backspace", DeleteToBeginningOfLine, Some("TextField")),
        KeyBinding::new("cmd-delete", DeleteToEndOfLine, Some("TextField")),
        KeyBinding::new("ctrl-k", DeleteToEndOfLine, Some("TextField")),
        KeyBinding::new("ctrl-h", Backspace, Some("TextField")),
        KeyBinding::new("ctrl-b", Left, Some("TextField")),
        KeyBinding::new("ctrl-f", Right, Some("TextField")),
        KeyBinding::new("alt-b", MoveToPreviousWordStart, Some("TextField")),
        KeyBinding::new("alt-f", MoveToNextWordEnd, Some("TextField")),
        KeyBinding::new("alt-left", MoveToPreviousWordStart, Some("TextField")),
        KeyBinding::new("alt-right", MoveToNextWordEnd, Some("TextField")),
        KeyBinding::new("cmd-left", MoveToBeginningOfLine, Some("TextField")),
        KeyBinding::new("cmd-right", MoveToEndOfLine, Some("TextField")),
        KeyBinding::new(
            "alt-shift-left",
            SelectToPreviousWordStart,
            Some("TextField"),
        ),
        KeyBinding::new("alt-shift-right", SelectToNextWordEnd, Some("TextField")),
        KeyBinding::new("cmd-shift-left", SelectToBeginningOfLine, Some("TextField")),
        KeyBinding::new("cmd-shift-right", SelectToEndOfLine, Some("TextField")),
        KeyBinding::new("ctrl-/", Undo, Some("TextField")),
        KeyBinding::new("ctrl-a", MoveToBeginningOfLine, Some("TextField")),
        KeyBinding::new("ctrl-e", MoveToEndOfLine, Some("TextField")),
        KeyBinding::new("ctrl-d", Delete, Some("TextField")),
        KeyBinding::new("alt-delete", DeleteWordForward, Some("TextField")),
        KeyBinding::new("cmd-up", Home, Some("TextField")),
        KeyBinding::new("cmd-down", End, Some("TextField")),
        KeyBinding::new("cmd-shift-up", SelectHome, Some("TextField")),
        KeyBinding::new("cmd-shift-down", SelectEnd, Some("TextField")),
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, Some("TextField")),
        KeyBinding::new(
            "alt-backspace",
            DeleteWordBackward,
            Some("MultilineTextField"),
        ),
        KeyBinding::new(
            "cmd-backspace",
            DeleteToBeginningOfLine,
            Some("MultilineTextField"),
        ),
        KeyBinding::new("cmd-delete", DeleteToEndOfLine, Some("MultilineTextField")),
        KeyBinding::new("ctrl-k", DeleteToEndOfParagraph, Some("MultilineTextField")),
        KeyBinding::new("ctrl-h", Backspace, Some("MultilineTextField")),
        KeyBinding::new("ctrl-b", Left, Some("MultilineTextField")),
        KeyBinding::new("ctrl-f", Right, Some("MultilineTextField")),
        KeyBinding::new("alt-b", MoveToPreviousWordStart, Some("MultilineTextField")),
        KeyBinding::new("alt-f", MoveToNextWordEnd, Some("MultilineTextField")),
        KeyBinding::new(
            "alt-left",
            MoveToPreviousWordStart,
            Some("MultilineTextField"),
        ),
        KeyBinding::new("alt-right", MoveToNextWordEnd, Some("MultilineTextField")),
        KeyBinding::new(
            "cmd-left",
            MoveToBeginningOfLine,
            Some("MultilineTextField"),
        ),
        KeyBinding::new("cmd-right", MoveToEndOfLine, Some("MultilineTextField")),
        KeyBinding::new(
            "alt-shift-left",
            SelectToPreviousWordStart,
            Some("MultilineTextField"),
        ),
        KeyBinding::new(
            "alt-shift-right",
            SelectToNextWordEnd,
            Some("MultilineTextField"),
        ),
        KeyBinding::new(
            "cmd-shift-left",
            SelectToBeginningOfLine,
            Some("MultilineTextField"),
        ),
        KeyBinding::new(
            "cmd-shift-right",
            SelectToEndOfLine,
            Some("MultilineTextField"),
        ),
        KeyBinding::new("ctrl-/", Undo, Some("MultilineTextField")),
        KeyBinding::new(
            "ctrl-a",
            MoveToBeginningOfParagraph,
            Some("MultilineTextField"),
        ),
        KeyBinding::new("ctrl-e", MoveToEndOfParagraph, Some("MultilineTextField")),
        KeyBinding::new("ctrl-d", Delete, Some("MultilineTextField")),
        KeyBinding::new("alt-delete", DeleteWordForward, Some("MultilineTextField")),
        KeyBinding::new("cmd-up", Home, Some("MultilineTextField")),
        KeyBinding::new("cmd-down", End, Some("MultilineTextField")),
        KeyBinding::new("cmd-shift-up", SelectHome, Some("MultilineTextField")),
        KeyBinding::new("cmd-shift-down", SelectEnd, Some("MultilineTextField")),
        KeyBinding::new(
            "ctrl-cmd-space",
            ShowCharacterPalette,
            Some("MultilineTextField"),
        ),
    ]);
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new(
            "ctrl-backspace",
            DeleteWordBackward,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "ctrl-left",
            MoveToPreviousWordStart,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "ctrl-right",
            MoveToNextWordEnd,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "ctrl-shift-left",
            SelectToPreviousWordStart,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new(
            "ctrl-shift-right",
            SelectToNextWordEnd,
            Some("QuickSwitcherTextField"),
        ),
        KeyBinding::new("ctrl-backspace", DeleteWordBackward, Some("TextField")),
        KeyBinding::new("ctrl-left", MoveToPreviousWordStart, Some("TextField")),
        KeyBinding::new("ctrl-right", MoveToNextWordEnd, Some("TextField")),
        KeyBinding::new(
            "ctrl-shift-left",
            SelectToPreviousWordStart,
            Some("TextField"),
        ),
        KeyBinding::new("ctrl-shift-right", SelectToNextWordEnd, Some("TextField")),
        KeyBinding::new(
            "ctrl-backspace",
            DeleteWordBackward,
            Some("MultilineTextField"),
        ),
        KeyBinding::new(
            "ctrl-left",
            MoveToPreviousWordStart,
            Some("MultilineTextField"),
        ),
        KeyBinding::new("ctrl-right", MoveToNextWordEnd, Some("MultilineTextField")),
        KeyBinding::new(
            "ctrl-shift-left",
            SelectToPreviousWordStart,
            Some("MultilineTextField"),
        ),
        KeyBinding::new(
            "ctrl-shift-right",
            SelectToNextWordEnd,
            Some("MultilineTextField"),
        ),
    ]);
}

/// GPUI's dynamic loader owns parsed keystrokes and applies the platform mapper.
fn command_binding(
    keys: &str,
    action: impl gpui_kit::Action,
    context: Option<&str>,
    cx: &App,
) -> KeyBinding {
    let context = context.map(|context| {
        gpui_kit::KeyBindingContextPredicate::parse(context)
            .expect("valid built-in key context")
            .into()
    });
    KeyBinding::load(
        &command_keys(keys),
        Box::new(action),
        context,
        false,
        None,
        cx,
    )
    .expect("valid built-in command binding")
}

#[cfg(test)]
mod reply_in_thread_key_tests {
    use super::REPLY_IN_THREAD_CONTEXT;
    use gpui_kit::{KeyBindingContextPredicate, KeyContext};

    fn matches(stack: &[&str]) -> bool {
        let predicate =
            KeyBindingContextPredicate::parse(REPLY_IN_THREAD_CONTEXT).expect("valid context");
        let contexts: Vec<KeyContext> = stack
            .iter()
            .map(|name| KeyContext::try_from(*name).expect("valid key context"))
            .collect();
        // The question GPUI asks when a key is pressed: does the binding match
        // at any depth of the focus path?
        predicate.depth_of(&contexts).is_some()
    }

    #[test]
    fn t_opens_a_thread_from_the_main_window_and_from_selected_message_text() {
        assert!(matches(&["Workspace"]));
        assert!(matches(&["Workspace", "SelectableText"]));
    }

    #[test]
    fn t_is_never_taken_from_any_text_field() {
        // E6: typing "t" in the composer, a thread reply, search, find, the
        // quick switcher or any other field still types it.
        for field in [
            "TextField",
            "MultilineTextField",
            "QuickSwitcherTextField",
            "FindInChatTextField",
        ] {
            assert!(!matches(&["Workspace", field]), "{field}");
        }
    }

    #[test]
    fn t_does_nothing_outside_the_main_window() {
        assert!(!matches(&["SettingsWindow"]));
    }
}

#[cfg(test)]
mod message_bar_key_tests {
    use crate::app::commands::{
        FocusComposer, FocusMessages, MessageBarNext, MessageBarPrevious, NarrowRightPane,
        WidenRightPane,
    };
    use crate::views::pane_width::PANE_EDGE_KEY_CONTEXT;
    use gpui_kit::{Action, KeyContext, Keystroke, TestAppContext};

    /// Slackbase: the floating message bar by keyboard. Shift-Tab leaves the
    /// composer for the messages; Left, Right and Tab act on the messages only
    /// while no text field is focused, so typing keeps every key; the right
    /// panel's focused edge keeps its own arrows.
    #[gpui_kit::test]
    fn bar_keys_act_on_messages_and_never_inside_text_fields(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::install(cx);
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            let stack = |names: &[&str]| -> Vec<KeyContext> {
                names
                    .iter()
                    .map(|name| KeyContext::parse(name).unwrap())
                    .collect()
            };
            let resolve = |keys: &'static str, contexts: &[KeyContext]| {
                let (bindings, _) =
                    keymap.bindings_for_input(&[Keystroke::parse(keys).unwrap()], contexts);
                bindings
                    .first()
                    .map(|binding| binding.action().boxed_clone())
            };
            let is = |keys: &'static str, names: &[&str], action: &dyn Action| {
                resolve(keys, &stack(names)).is_some_and(|found| found.partial_eq(action))
            };

            // The messages (main window, no field focused).
            assert!(is("right", &["Workspace"], &MessageBarNext));
            assert!(is("left", &["Workspace"], &MessageBarPrevious));
            assert!(is("tab", &["Workspace"], &FocusComposer));
            // From the composer.
            assert!(is(
                "shift-tab",
                &["Workspace", "MultilineTextField"],
                &FocusMessages
            ));

            // Never while typing in any field.
            for field in [
                "TextField",
                "MultilineTextField",
                "QuickSwitcherTextField",
                "FindInChatTextField",
            ] {
                let names = ["Workspace", field];
                for (keys, action) in [
                    ("right", &MessageBarNext as &dyn Action),
                    ("left", &MessageBarPrevious),
                    ("tab", &FocusComposer),
                ] {
                    assert!(!is(keys, &names, action), "{field}: {keys}");
                }
            }
            // Selected message text keeps its own arrows.
            assert!(!is(
                "right",
                &["Workspace", "SelectableText"],
                &MessageBarNext
            ));
            // The right panel's focused edge keeps Left and Right.
            let edge = ["Workspace", PANE_EDGE_KEY_CONTEXT];
            assert!(is("left", &edge, &WidenRightPane));
            assert!(is("right", &edge, &NarrowRightPane));
            // Not in the Settings window.
            assert!(resolve("right", &stack(&["SettingsWindow"])).is_none());
        });
    }

    /// Slackbase (Slack-style layout): on Search, Recent, compose, the tabs,
    /// the faces and Catch up, Tab and Shift-Tab move between them, Return
    /// and Space press, the arrows work the Recent menu and Escape backs out.
    /// From the messages, Shift-Tab comes in at the last of them; the
    /// composer's Shift-Tab and every text field keep their keys.
    #[gpui_kit::test]
    fn layout_controls_take_tab_return_space_arrows_and_escape(cx: &mut TestAppContext) {
        use crate::app::commands::{
            LayoutActivate, LayoutDown, LayoutEscape, LayoutNext, LayoutPrevious, LayoutUp,
        };
        use crate::views::layout_controls::LAYOUT_CONTROL_CONTEXT;
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::install(cx);
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            let is = |keys: &'static str, names: &[&str], action: &dyn Action| {
                let contexts: Vec<KeyContext> = names
                    .iter()
                    .map(|name| KeyContext::parse(name).unwrap())
                    .collect();
                let (bindings, _) =
                    keymap.bindings_for_input(&[Keystroke::parse(keys).unwrap()], &contexts);
                bindings
                    .first()
                    .is_some_and(|binding| binding.action().partial_eq(action))
            };
            let control = ["Workspace", LAYOUT_CONTROL_CONTEXT];
            for (keys, action) in [
                ("tab", &LayoutNext as &dyn Action),
                ("shift-tab", &LayoutPrevious),
                ("enter", &LayoutActivate),
                ("space", &LayoutActivate),
                ("up", &LayoutUp),
                ("down", &LayoutDown),
                ("escape", &LayoutEscape),
            ] {
                assert!(is(keys, &control, action), "{keys}");
            }
            assert!(is("shift-tab", &["Workspace"], &LayoutPrevious));
            // The message keys never act from a layout control.
            for keys in ["t", "left", "right"] {
                let (bindings, _) = keymap.bindings_for_input(
                    &[Keystroke::parse(keys).unwrap()],
                    &control
                        .iter()
                        .map(|name| KeyContext::parse(name).unwrap())
                        .collect::<Vec<_>>(),
                );
                assert!(
                    bindings.first().is_none_or(|binding| {
                        !binding
                            .action()
                            .partial_eq(&crate::app::commands::ReplyInThread)
                            && !binding.action().partial_eq(&MessageBarNext)
                            && !binding.action().partial_eq(&MessageBarPrevious)
                    }),
                    "{keys}"
                );
            }
            assert!(is(
                "shift-tab",
                &["Workspace", "MultilineTextField"],
                &FocusMessages
            ));
            for field in [
                "TextField",
                "MultilineTextField",
                "QuickSwitcherTextField",
                "FindInChatTextField",
            ] {
                for keys in ["tab", "shift-tab"] {
                    assert!(
                        !is(keys, &["Workspace", field], &LayoutPrevious)
                            && !is(keys, &["Workspace", field], &LayoutNext),
                        "{field}: {keys}"
                    );
                }
            }
        });
    }
}

#[cfg(test)]
mod unread_jump_key_tests {
    use crate::app::commands::{JumpToNextUnread, JumpToPreviousUnread};
    use gpui_kit::{Action, KeyContext, Keystroke, TestAppContext};

    /// KB-S6: Option-Shift-Down and Up jump to the next and previous unread
    /// conversation anywhere in the main window, typing included; no other
    /// binding in the app uses those keys, and the arrows with fewer
    /// modifiers keep their own actions.
    #[gpui_kit::test]
    fn option_shift_arrows_jump_to_unread_everywhere_in_the_main_window(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::install(cx);
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            let stack = |names: &[&str]| -> Vec<KeyContext> {
                names
                    .iter()
                    .map(|name| KeyContext::parse(name).unwrap())
                    .collect()
            };
            let resolve = |keys: &'static str, contexts: &[KeyContext]| {
                let (bindings, _) =
                    keymap.bindings_for_input(&[Keystroke::parse(keys).unwrap()], contexts);
                bindings
                    .first()
                    .map(|binding| binding.action().boxed_clone())
            };
            let is_jump = |action: &dyn Action| {
                action.partial_eq(&JumpToNextUnread) || action.partial_eq(&JumpToPreviousUnread)
            };

            for focus in [
                &["Workspace"][..],
                &["Workspace", "TextField"],
                &["Workspace", "MultilineTextField"],
                &["Workspace", "SelectableText"],
                &["Workspace", "QuickSwitcherTextField"],
                &["Workspace", "FindInChatTextField"],
            ] {
                let contexts = stack(focus);
                assert!(
                    resolve("alt-shift-down", &contexts)
                        .is_some_and(|a| a.partial_eq(&JumpToNextUnread)),
                    "{focus:?}: alt-shift-down"
                );
                assert!(
                    resolve("alt-shift-up", &contexts)
                        .is_some_and(|a| a.partial_eq(&JumpToPreviousUnread)),
                    "{focus:?}: alt-shift-up"
                );
                // The plainer arrows never jump.
                for keys in ["up", "down", "alt-up", "alt-down", "shift-up", "shift-down"] {
                    if let Some(action) = resolve(keys, &contexts) {
                        assert!(!is_jump(action.as_ref()), "{focus:?}: {keys} jumps");
                    }
                }
            }

            // Not in the Settings window, and nothing else uses these keys.
            let settings = stack(&["SettingsWindow"]);
            assert!(resolve("alt-shift-down", &settings).is_none());
            assert!(resolve("alt-shift-up", &settings).is_none());
            let down = Keystroke::parse("alt-shift-down").unwrap();
            let up = Keystroke::parse("alt-shift-up").unwrap();
            let mut jumps = 0;
            for binding in keymap.bindings() {
                let keys = binding.keystrokes();
                if keys.len() == 1 && (down.should_match(&keys[0]) || up.should_match(&keys[0])) {
                    assert!(
                        is_jump(binding.action()),
                        "{} also bound to Option-Shift-arrow",
                        binding.action().name()
                    );
                    jumps += 1;
                }
            }
            assert_eq!(jumps, 2, "one binding each");
        });
    }
}

#[cfg(test)]
mod funnel_and_history_key_tests {
    use super::command_keys;
    use crate::app::commands::{NavigateBack, NavigateForward, ToggleSidebarUnreadOnly};
    use crate::views::layout_controls::LAYOUT_CONTROL_CONTEXT;
    use gpui_kit::{Action, KeyContext, Keystroke, TestAppContext};

    /// Slackbase (owner, 9 December 2026): with the top bar's Back and
    /// Forward buttons gone, ⌘[ and ⌘] still step through history, and ⌥⌘3
    /// still toggles Show Unread Only, from the window and from a focused
    /// layout control (the funnel included).
    #[gpui_kit::test]
    fn history_and_unread_only_keys_survive_the_button_changes(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::install(cx);
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            let is = |keys: &str, names: &[&str], action: &(dyn Action + 'static)| {
                let contexts: Vec<KeyContext> = names
                    .iter()
                    .map(|name| KeyContext::parse(name).unwrap())
                    .collect();
                // The parse ties the keys' lifetime to the closure's; a test
                // can keep these few strings for the whole run.
                let keys: &'static str = Box::leak(command_keys(keys).into_boxed_str());
                let keystroke = Keystroke::parse(keys).unwrap();
                let (bindings, _) = keymap.bindings_for_input(&[keystroke], &contexts);
                bindings
                    .first()
                    .is_some_and(|binding| binding.action().partial_eq(action))
            };
            for focus in [&["Workspace"][..], &["Workspace", LAYOUT_CONTROL_CONTEXT]] {
                assert!(is("cmd-[", focus, &NavigateBack), "{focus:?}");
                assert!(is("cmd-]", focus, &NavigateForward), "{focus:?}");
                assert!(
                    is("alt-cmd-3", focus, &ToggleSidebarUnreadOnly),
                    "{focus:?}"
                );
            }
        });
    }
}

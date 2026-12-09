use gpui_kit::{Action, actions};

actions!(
    zbase,
    [
        NavigateBack,
        NavigateForward,
        ShowHome,
        ShowActivity,
        OpenPreferences,
        CheckForUpdates,
        ShowAbout,
        SortSidebarByRecent,
        GroupSidebarByTeam,
        ToggleSidebarUnreadOnly,
        // KB-S2: star or unstar the open conversation (Option-Command-S).
        ToggleStarConversation,
        ToggleThreadPane,
        ToggleMembersPane,
        ToggleDetailsPane,
        CatchMeUp,
        OpenFilesPane,
        // Steps of the right-hand panel's focused edge (Left, Right, and with
        // Shift the larger steps); bound only in the edge's own key context.
        WidenRightPane,
        NarrowRightPane,
        WidenRightPaneMore,
        NarrowRightPaneMore,
        OpenSearchPane,
        OpenSearch,
        AcceptAutocomplete,
        ConfirmPrimary,
        ReplyInThread,
        OpenQuickSwitcherRecent2,
        OpenQuickSwitcherRecent3,
        OpenQuickSwitcherRecent4,
        OpenQuickSwitcherRecent5,
        SelectPrevious,
        SelectNext,
        SelectSidebarPrevious,
        SelectSidebarNext,
        ActivateSidebarSelection,
        // KB-S6: Option-Shift-Down and Up, as in Slack.
        JumpToNextUnread,
        JumpToPreviousUnread,
        ToggleQuickSwitcher,
        OpenNewChat,
        StartNewChat,
        FormatBold,
        FormatItalic,
        FormatCode,
        ToggleFindInChat,
        CloseFindInChat,
        FindNextMatch,
        FindPrevMatch,
        ToggleCommandPalette,
        ToggleKeybaseInspector,
        ToggleBenchmarkCapture,
        DismissOverlays,
        DismissHoverToolbar,
        // Slackbase: the floating message bar by keyboard. Shift-Tab from the
        // composer moves to the messages; Left and Right step along the bar of
        // the highlighted message; Tab goes back to the composer.
        FocusMessages,
        FocusComposer,
        MessageBarNext,
        MessageBarPrevious,
        // Slackbase: the Slack-style layout's controls by keyboard (Tab and
        // Shift-Tab between them, Return or Space to press, Up and Down in
        // the Recent menu, Escape to close it or leave).
        LayoutNext,
        LayoutPrevious,
        LayoutActivate,
        LayoutUp,
        LayoutDown,
        LayoutEscape,
        EditLastMessage,
        CancelEdit,
        ToggleSplashScreen,
        CloseWindow,
        QuitApp,
        HideApp,
        HideOtherApps,
        ShowAllApps,
    ]
);

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = zbase, no_json)]
pub struct OpenUrl {
    pub url: String,
}

//! Slackbase (Slack-style layout, owner 8 December 2026): the conversation's
//! Messages and Files tabs, and the keyboard for the layout's new controls
//! (Search, Recent, the unread funnel, compose, the tabs, Members and Catch
//! up).
use super::*;
use crate::views::conversation::ConversationTab;
use crate::views::layout_controls::{LayoutControl, step};

impl AppWindow {
    /// The tab the open conversation shows. Files holds only for the
    /// conversation it was picked in, so every other one opens on Messages.
    pub(crate) fn conversation_tab(&self) -> ConversationTab {
        match &self.files_tab_for {
            Some(conversation) if *conversation == self.models.timeline.conversation_id => {
                ConversationTab::Files
            }
            _ => ConversationTab::Messages,
        }
    }

    /// Back to the Messages tab, for anything that needs the messages in
    /// view: find, jumping to a message, the keyboard on the messages.
    pub(crate) fn show_messages_tab(&mut self) {
        self.files_tab_for = None;
    }

    pub(crate) fn set_conversation_tab(
        &mut self,
        tab: ConversationTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The find bar works on the messages; it closes when Files shows.
        if tab == ConversationTab::Files && self.models.find_in_chat.open {
            self.close_find_in_chat(window, cx);
        }
        let conversation = self.models.timeline.conversation_id.clone();
        self.files_tab_for = match tab {
            ConversationTab::Files => {
                self.files_panes.entry(conversation.clone()).or_default();
                Some(conversation)
            }
            ConversationTab::Messages => None,
        };
        self.refresh(cx);
    }

    /// The Files tab's list, only while that tab is showing.
    pub(crate) fn files_tab_body(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.conversation_tab() != ConversationTab::Files
            || !matches!(
                self.models.navigation.current,
                Route::Channel { .. } | Route::DirectMessage { .. }
            )
        {
            return None;
        }
        let pane = if matches!(self.models.navigation.right_pane, RightPaneMode::Hidden) {
            0.
        } else {
            self.models.thread_pane.width_px + SHELL_GAP_PX
        };
        let beside_list = f32::from(window.viewport_size().width)
            - self.models.sidebar.width_px
            - 2. * SHELL_GAP_PX;
        // In a narrow window the side panel floats over the conversation
        // rather than taking room beside it.
        let width = if beside_list - pane >= crate::views::MAIN_PANEL_MIN_WIDTH_PX {
            beside_list - pane
        } else {
            beside_list
        }
        .max(320.);
        Some(crate::views::right_pane::files::render_files_tab(
            &self.models.timeline,
            width,
            self.files_pane_state(&self.models.timeline.conversation_id),
            cx,
        ))
    }

    /// The layout controls showing now, in Tab order.
    fn shown_layout_controls(&self) -> Vec<LayoutControl> {
        let mut shown = vec![
            LayoutControl::Search,
            LayoutControl::ListView,
            LayoutControl::UnreadFilter,
            LayoutControl::Compose,
        ];
        if matches!(
            self.models.navigation.current,
            Route::Channel { .. } | Route::DirectMessage { .. }
        ) {
            shown.extend(crate::views::conversation::header_controls(
                &self.models.conversation.summary.kind,
                crate::catch_up::settings::catch_up_commands_available(
                    &self.models.settings.catch_up,
                ),
            ));
        }
        shown
    }

    fn move_layout_focus(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.layout_focus.focused(window);
        self.close_list_view_menu(cx);
        match step(from, &self.shown_layout_controls(), forward) {
            Some(control) => {
                window.focus(self.layout_focus.handle(control), cx);
                cx.notify();
            }
            // Past either end: back to the message box.
            None => {
                self.restore_chat_focus(window, cx);
                cx.notify();
            }
        }
    }

    pub(crate) fn layout_next_action(
        &mut self,
        _: &commands::LayoutNext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_layout_focus(true, window, cx);
    }

    pub(crate) fn layout_previous_action(
        &mut self,
        _: &commands::LayoutPrevious,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // From outside the controls, Shift-Tab comes in only from the
        // messages; other places (a panel's edge, a picker) keep their own.
        if self.layout_focus.focused(window).is_none() && !self.focus_handle.is_focused(window) {
            cx.propagate();
            return;
        }
        self.move_layout_focus(false, window, cx);
    }

    /// Return or Space: what a click on the focused control does.
    pub(crate) fn layout_activate_action(
        &mut self,
        _: &commands::LayoutActivate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(control) = self.layout_focus.focused(window) else {
            cx.propagate();
            return;
        };
        match control {
            LayoutControl::Search => {
                self.open_top_bar_search(window, cx);
                self.layout_return_focus = Some(control);
            }
            LayoutControl::ListView => {
                self.with_sidebar_view(cx, |view, cx| view.activate_list_view_menu(cx));
            }
            // The same toggle as the menu item and ⌥⌘3; the keyboard stays
            // on the funnel.
            LayoutControl::UnreadFilter => {
                self.set_sidebar_unread_only(!self.models.sidebar.unread_only, cx);
            }
            LayoutControl::Compose => {
                self.open_new_chat(window, cx);
                self.layout_return_focus = Some(control);
            }
            LayoutControl::MessagesTab => {
                self.set_conversation_tab(ConversationTab::Messages, window, cx);
            }
            LayoutControl::FilesTab => {
                self.set_conversation_tab(ConversationTab::Files, window, cx);
            }
            LayoutControl::Members => self.toggle_pane(RightPaneMode::Members, window, cx),
            LayoutControl::CatchUp => self.toggle_pane(RightPaneMode::CatchUp, window, cx),
        }
    }

    /// Escape closing Search or New message: the control that opened it from
    /// the keyboard, if that is what is closing. Taken either way.
    pub(crate) fn take_layout_return_focus(&mut self) -> Option<LayoutControl> {
        let overlay = &self.models.overlay;
        let (search_open, new_chat_open) = (overlay.quick_switcher_open, overlay.new_chat_open);
        self.layout_return_focus
            .take()
            .filter(|control| returns_focus_to(*control, search_open, new_chat_open))
    }

    /// Gives the keyboard back to a control, with its ring showing.
    pub(crate) fn focus_layout_control(
        &mut self,
        control: LayoutControl,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(self.layout_focus.handle(control), cx);
        self.push_layout_focus_to_sidebar(window, cx);
        self.refresh(cx);
    }

    /// Up and Down move through the Recent menu (opening it first). Down on
    /// Search opens its list. Elsewhere they keep their usual meaning.
    fn layout_arrow(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        match self.layout_focus.focused(window) {
            Some(LayoutControl::ListView) => {
                self.with_sidebar_view(cx, |view, cx| view.step_list_view_menu(step, cx));
            }
            Some(LayoutControl::Search) if step > 0 => {
                self.open_top_bar_search(window, cx);
                self.layout_return_focus = Some(LayoutControl::Search);
            }
            // On a control, the arrows do nothing else: they never switch
            // conversations from under it.
            Some(_) => {}
            None => cx.propagate(),
        }
    }

    pub(crate) fn layout_up_action(
        &mut self,
        _: &commands::LayoutUp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.layout_arrow(-1, window, cx);
    }

    pub(crate) fn layout_down_action(
        &mut self,
        _: &commands::LayoutDown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.layout_arrow(1, window, cx);
    }

    /// Escape closes the Recent menu if it is open, else returns to the
    /// message box.
    pub(crate) fn layout_escape_action(
        &mut self,
        _: &commands::LayoutEscape,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.close_list_view_menu(cx) {
            return;
        }
        self.restore_chat_focus(window, cx);
        cx.notify();
    }

    /// Closes the Recent menu; says whether it was open.
    fn close_list_view_menu(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(view) = self.sidebar_view.clone() else {
            return false;
        };
        view.update(cx, |view, cx| {
            let open = view.menu.is_some();
            view.open_menu(None, cx);
            open
        })
    }

    fn with_sidebar_view(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut CachedSidebarView, &mut Context<CachedSidebarView>),
    ) {
        if let Some(view) = self.sidebar_view.clone() {
            view.update(cx, f);
        }
    }

    /// Tells the cached list which of its controls the keyboard is on, so
    /// its focus rings repaint (it isn't redrawn with the window).
    pub(crate) fn push_layout_focus_to_sidebar(&mut self, window: &Window, cx: &mut Context<Self>) {
        let focused = self.layout_focus.focused(window).filter(|control| {
            matches!(
                control,
                LayoutControl::ListView | LayoutControl::UnreadFilter | LayoutControl::Compose
            )
        });
        self.with_sidebar_view(cx, |view, cx| view.set_focused(focused, cx));
    }
}

/// Whether Escape gives the keyboard back to `control`: only Search's list
/// returns to Search, and only New message returns to the compose button.
fn returns_focus_to(control: LayoutControl, search_open: bool, new_chat_open: bool) -> bool {
    match control {
        LayoutControl::Search => search_open,
        LayoutControl::Compose => new_chat_open,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::returns_focus_to;
    use crate::views::layout_controls::LayoutControl;

    #[test]
    fn escape_returns_the_keyboard_only_to_the_control_whose_dialog_closes() {
        assert!(returns_focus_to(LayoutControl::Search, true, false));
        assert!(returns_focus_to(LayoutControl::Compose, false, true));
        // Search was left (a result was opened) and New message is closing.
        assert!(!returns_focus_to(LayoutControl::Search, false, true));
        assert!(!returns_focus_to(LayoutControl::Compose, true, false));
        assert!(!returns_focus_to(LayoutControl::Search, false, false));
        for control in LayoutControl::ORDER {
            if !matches!(control, LayoutControl::Search | LayoutControl::Compose) {
                assert!(!returns_focus_to(control, true, true), "{control:?}");
            }
        }
    }
}

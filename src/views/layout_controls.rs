//! Slackbase (owner, 8 December 2026: "Proceed. With diligence!!"): the
//! controls the Slack-style layout adds (the Search field, the list's Recent
//! menu, unread funnel and compose button, the conversation's Messages and Files tabs, the
//! member faces and Catch up) and their place in the Tab order.
//!
//! Tab walks them in reading order and then goes on to the message box;
//! Shift-Tab walks back, and from the messages it comes in at the last one.
//! The app's other Tab steps (message box to messages and back) are unchanged.
use gpui_kit::{App, FocusHandle, InteractiveElement, MouseButton, Window};

/// Key context of every layout control; its bindings outrank the window's.
pub const LAYOUT_CONTROL_CONTEXT: &str = "LayoutControl";

/// A click leaves the keyboard where it was (the message box, usually), as
/// the buttons these controls replace did; only Tab moves it onto them.
/// The toolkit gives focus on mouse down unless a listener there (which runs
/// first) prevents it.
pub fn keep_focus_on_click<E: InteractiveElement>(element: E) -> E {
    element.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayoutControl {
    Search,
    /// "Recent" (or "Teams"): sorting, grouping and Show Unread Only.
    ListView,
    /// The funnel left of compose: Show Unread Only on or off in one click
    /// (owner, 9 December 2026: "filter funnel is my choice").
    UnreadFilter,
    Compose,
    MessagesTab,
    FilesTab,
    Members,
    CatchUp,
}

impl LayoutControl {
    /// Reading order: the top bar, the list's head, then the conversation's
    /// header (the faces and Catch up sit on the name's row, the tabs under
    /// it; the tabs come first so Tab reads the header as it is used).
    pub const ORDER: [Self; 8] = [
        Self::Search,
        Self::ListView,
        Self::UnreadFilter,
        Self::Compose,
        Self::MessagesTab,
        Self::FilesTab,
        Self::Members,
        Self::CatchUp,
    ];
}

/// One focus handle per control, made once for the window.
#[derive(Clone)]
pub struct LayoutFocus {
    search: FocusHandle,
    list_view: FocusHandle,
    unread_filter: FocusHandle,
    compose: FocusHandle,
    messages_tab: FocusHandle,
    files_tab: FocusHandle,
    members: FocusHandle,
    catch_up: FocusHandle,
}

impl LayoutFocus {
    pub fn new(cx: &mut App) -> Self {
        Self {
            search: cx.focus_handle(),
            list_view: cx.focus_handle(),
            unread_filter: cx.focus_handle(),
            compose: cx.focus_handle(),
            messages_tab: cx.focus_handle(),
            files_tab: cx.focus_handle(),
            members: cx.focus_handle(),
            catch_up: cx.focus_handle(),
        }
    }

    pub fn handle(&self, control: LayoutControl) -> &FocusHandle {
        match control {
            LayoutControl::Search => &self.search,
            LayoutControl::ListView => &self.list_view,
            LayoutControl::UnreadFilter => &self.unread_filter,
            LayoutControl::Compose => &self.compose,
            LayoutControl::MessagesTab => &self.messages_tab,
            LayoutControl::FilesTab => &self.files_tab,
            LayoutControl::Members => &self.members,
            LayoutControl::CatchUp => &self.catch_up,
        }
    }

    /// The control the keyboard is on, if it is on one.
    pub fn focused(&self, window: &Window) -> Option<LayoutControl> {
        LayoutControl::ORDER
            .into_iter()
            .find(|control| self.handle(*control).is_focused(window))
    }
}

/// Where Tab (`forward`) or Shift-Tab goes from `from`, among the controls
/// `shown` now (in [`LayoutControl::ORDER`]). `None`: past the last (or
/// before the first), where the keyboard leaves the controls for the
/// message box. From a control no longer shown, it starts over at the end
/// it is moving toward.
pub fn step(
    from: Option<LayoutControl>,
    shown: &[LayoutControl],
    forward: bool,
) -> Option<LayoutControl> {
    let position = from.and_then(|from| shown.iter().position(|control| *control == from));
    match (position, forward) {
        (Some(index), true) => shown.get(index + 1).copied(),
        (Some(index), false) => index
            .checked_sub(1)
            .and_then(|index| shown.get(index).copied()),
        (None, true) => shown.first().copied(),
        (None, false) => shown.last().copied(),
    }
}

#[cfg(test)]
mod tests {
    use super::{LayoutControl, step};
    use LayoutControl::*;

    #[test]
    fn tab_walks_the_controls_in_reading_order_then_leaves() {
        let shown = LayoutControl::ORDER;
        let mut at = Some(Search);
        let mut walked = vec![Search];
        while let Some(next) = step(at, &shown, true) {
            walked.push(next);
            at = Some(next);
        }
        assert_eq!(walked, LayoutControl::ORDER.to_vec());
        // Past Catch up the keyboard leaves for the message box.
        assert_eq!(step(Some(CatchUp), &shown, true), None);
    }

    #[test]
    fn shift_tab_comes_in_at_the_last_control_and_walks_back() {
        let shown = [
            Search,
            ListView,
            UnreadFilter,
            Compose,
            MessagesTab,
            FilesTab,
            Members,
        ];
        // From the messages (no control focused): the last one shown.
        assert_eq!(step(None, &shown, false), Some(Members));
        assert_eq!(step(Some(MessagesTab), &shown, false), Some(Compose));
        assert_eq!(step(Some(Compose), &shown, false), Some(UnreadFilter));
        assert_eq!(step(Some(UnreadFilter), &shown, false), Some(ListView));
        assert_eq!(step(Some(Search), &shown, false), None);
    }

    /// The funnel sits between Recent and compose on screen, and so in Tab
    /// order.
    #[test]
    fn the_funnel_comes_between_recent_and_compose() {
        let shown = LayoutControl::ORDER;
        assert_eq!(step(Some(ListView), &shown, true), Some(UnreadFilter));
        assert_eq!(step(Some(UnreadFilter), &shown, true), Some(Compose));
    }

    #[test]
    fn controls_not_shown_are_skipped() {
        // A direct message has no member faces; Catch up only while it is on.
        let shown = [
            Search,
            ListView,
            UnreadFilter,
            Compose,
            MessagesTab,
            FilesTab,
        ];
        assert_eq!(step(Some(FilesTab), &shown, true), None);
        // Outside a conversation only the top bar and the list's head show.
        let shown = [Search, ListView, UnreadFilter, Compose];
        assert_eq!(step(Some(Compose), &shown, true), None);
        // Focus left on a control that has since gone: start over.
        assert_eq!(step(Some(CatchUp), &shown, true), Some(Search));
        assert_eq!(step(Some(CatchUp), &shown, false), Some(Compose));
    }
}

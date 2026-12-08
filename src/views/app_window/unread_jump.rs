//! KB-S6: the unread jump keys. Option-Shift-Down and Up move to the next or
//! previous conversation with unread messages (as in Slack) and land on its
//! first unread message.
//!
//! Must never mark anything read just by passing over it. What is allowed: a
//! conversation reached this way may be marked read only after its messages
//! have been on screen, in the focused window, for [`READ_AFTER`] without a
//! break, while the person is still where the jump took them; and then only
//! by the usual rule (the newest message in view). Any other way of moving
//! ends the jump, and the usual rules apply again.
use super::{AppWindow, conversation_id_from_navigated_route};
use crate::{
    app::commands,
    domain::{ids::ConversationId, route::Route},
    models::{
        sidebar_model::UnreadJump,
        timeline_model::{TimelineRow, first_unread_landing},
    },
};
use gpui_kit::{Context, ListOffset, Window, px};
use std::time::{Duration, Instant};

/// How long a jumped-to conversation's messages must have been on screen, in
/// the focused window and without a break, before it can be marked read:
/// shorter stops are passing over it on the way somewhere else.
pub(super) const READ_AFTER: Duration = Duration::from_secs(2);
/// How long after its messages first show a jump still moves the timeline to
/// the first unread one; later, the person may already be reading, so it
/// stays put.
pub(super) const LAND_WITHIN: Duration = Duration::from_secs(3);

/// The conversation the last jump went to.
#[derive(Clone, Debug)]
pub(super) struct UnreadJumpLanding {
    route: Route,
    conversation_id: ConversationId,
    /// When its messages first showed; `None` while still loading.
    first_shown: Option<Instant>,
    /// Since when its messages have been on screen in the focused window
    /// without a break; `None` while not.
    seen_since: Option<Instant>,
    landed: bool,
}

impl UnreadJumpLanding {
    pub(super) fn new(route: Route, conversation_id: ConversationId) -> Self {
        Self {
            route,
            conversation_id,
            first_shown: None,
            seen_since: None,
            landed: false,
        }
    }

    /// Whether `current` is still where the jump went.
    pub(super) fn is_at(&self, current: &Route) -> bool {
        &self.route == current
    }

    /// Records what is on screen at `now`: the timeline of `open`, showing
    /// messages or not, in a window focused or not. Anything but this
    /// conversation's messages in the focused window breaks the seeing.
    pub(super) fn observe(
        &mut self,
        open: &ConversationId,
        has_messages: bool,
        focused: bool,
        now: Instant,
    ) {
        let here = &self.conversation_id == open && has_messages;
        if here {
            self.first_shown.get_or_insert(now);
        }
        if here && focused {
            self.seen_since.get_or_insert(now);
        } else {
            self.seen_since = None;
        }
    }

    /// Whether marking `open` read must wait at `now`.
    pub(super) fn holds_mark_read(&self, open: &ConversationId, now: Instant) -> bool {
        &self.conversation_id == open
            && self
                .seen_since
                .is_none_or(|since| now.saturating_duration_since(since) < READ_AFTER)
    }

    /// Whether the timeline of `open` should still be moved to its first
    /// unread message at `now`.
    pub(super) fn wants_landing(&self, open: &ConversationId, now: Instant) -> bool {
        !self.landed
            && &self.conversation_id == open
            && self
                .first_shown
                .is_none_or(|shown| now.saturating_duration_since(shown) < LAND_WITHIN)
    }
}

impl AppWindow {
    pub(super) fn jump_to_next_unread_action(
        &mut self,
        _: &commands::JumpToNextUnread,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.jump_to_unread(UnreadJump::Next, window, cx);
    }

    pub(super) fn jump_to_previous_unread_action(
        &mut self,
        _: &commands::JumpToPreviousUnread,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.jump_to_unread(UnreadJump::Previous, window, cx);
    }

    /// With no other unread conversation, nothing happens: no move, no message.
    pub(super) fn jump_to_unread(
        &mut self,
        jump: UnreadJump,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self.models.navigation.current.clone();
        let Some(route) = self.models.sidebar.unread_jump_target(&current, jump) else {
            return;
        };
        // Before navigating, so the hold is in place from the first moment;
        // navigating this way does not clear it, any other way does.
        self.unread_jump = conversation_id_from_navigated_route(&route)
            .map(|conversation_id| UnreadJumpLanding::new(route.clone(), conversation_id));
        self.models.sidebar.highlighted_route = Some(route.clone());
        self.navigate_to_marking_read(route.clone(), false, window, cx);
        self.reveal_sidebar_route(&route);
        // Cached rows may have landed during navigation, before it moved the
        // view to the newest message: land again, last, so the landing wins.
        if let Some(jump) = self.unread_jump.as_mut() {
            jump.landed = false;
        }
        if self.land_on_first_unread() {
            self.refresh(cx);
        }
    }

    /// Brings the last jump up to date with what is on screen, and ends it
    /// once the person has moved somewhere else.
    pub(super) fn observe_unread_jump(&mut self) {
        // The conversation counts as seen only in the focused window with
        // nothing covering it (quick switcher, command palette, image, the
        // New Chat dialog, any other dialog). Checked on every poll (about
        // five times a second), on focus changes and on model syncs, so a
        // break shorter than one poll can go unnoticed.
        let overlay = &self.models.overlay;
        let covered = self.timeline_interactions_blocked_by_overlay()
            || overlay.new_chat_open
            || overlay.active_modal.is_some();
        let seeing = self.window_is_focused && !covered;
        let Some(jump) = self.unread_jump.as_mut() else {
            return;
        };
        if !jump.is_at(&self.models.navigation.current) {
            self.unread_jump = None;
            return;
        }
        let has_messages = self
            .models
            .timeline
            .rows
            .iter()
            .any(|row| matches!(row, TimelineRow::Message(_)));
        jump.observe(
            &self.models.timeline.conversation_id,
            has_messages,
            seeing,
            Instant::now(),
        );
    }

    /// Moves the timeline to the first unread message of the conversation the
    /// last jump went to, once its rows show one. True when it moved.
    pub(super) fn land_on_first_unread(&mut self) -> bool {
        self.observe_unread_jump();
        let open = &self.models.timeline.conversation_id;
        if !self
            .unread_jump
            .as_ref()
            .is_some_and(|jump| jump.wants_landing(open, Instant::now()))
        {
            return false;
        }
        let Some((row_index, message_id)) = first_unread_landing(&self.models.timeline.rows) else {
            return false;
        };
        self.timeline_list_state.scroll_to(ListOffset {
            item_ix: row_index,
            offset_in_item: px(0.),
        });
        self.models.timeline.highlighted_message_id = Some(message_id);
        // Keep later loads from snapping back to the newest message.
        self.jump_to_message_active = true;
        if let Some(jump) = self.unread_jump.as_mut() {
            jump.landed = true;
        }
        true
    }

    /// Whether marking the open conversation read must wait, because the
    /// person only just jumped to it.
    pub(super) fn unread_jump_holds_mark_read(&mut self) -> bool {
        self.observe_unread_jump();
        self.unread_jump.as_ref().is_some_and(|jump| {
            jump.holds_mark_read(&self.models.timeline.conversation_id, Instant::now())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ids::{ChannelId, WorkspaceId};

    fn id(value: &str) -> ConversationId {
        ConversationId::new(value.to_string())
    }

    fn jump_to(value: &str) -> UnreadJumpLanding {
        let route = Route::Channel {
            workspace_id: WorkspaceId::new("ws"),
            channel_id: ChannelId::new(value),
        };
        UnreadJumpLanding::new(route, id(value))
    }

    #[test]
    fn nothing_is_read_while_the_conversation_is_still_loading() {
        let start = Instant::now();
        let mut jump = jump_to("alpha");
        assert!(jump.holds_mark_read(&id("alpha"), start));
        // However long the load takes, with nothing on screen.
        for later in [start + READ_AFTER, start + READ_AFTER * 10] {
            jump.observe(&id("alpha"), false, true, later);
            assert!(jump.holds_mark_read(&id("alpha"), later));
        }
        // Another conversation's rows start no clock.
        jump.observe(&id("beta"), true, true, start);
        assert!(jump.holds_mark_read(&id("alpha"), start + READ_AFTER * 10));
    }

    #[test]
    fn read_only_after_two_unbroken_focused_seconds_on_screen() {
        let start = Instant::now();
        let mut jump = jump_to("alpha");
        jump.observe(&id("alpha"), true, true, start);
        jump.observe(&id("alpha"), true, true, start + READ_AFTER / 2);
        assert!(jump.holds_mark_read(&id("alpha"), start + READ_AFTER / 2));
        assert!(!jump.holds_mark_read(&id("alpha"), start + READ_AFTER));
        // Any other conversation keeps the usual rule.
        assert!(!jump.holds_mark_read(&id("beta"), start));
    }

    #[test]
    fn switching_away_from_the_window_starts_the_clock_again() {
        let start = Instant::now();
        let mut jump = jump_to("alpha");
        jump.observe(&id("alpha"), true, true, start);
        // Away within the two seconds, back much later.
        jump.observe(&id("alpha"), true, false, start + READ_AFTER / 2);
        let back = start + READ_AFTER * 10;
        assert!(jump.holds_mark_read(&id("alpha"), back));
        jump.observe(&id("alpha"), true, true, back);
        assert!(jump.holds_mark_read(&id("alpha"), back));
        assert!(jump.holds_mark_read(&id("alpha"), back + READ_AFTER / 2));
        assert!(!jump.holds_mark_read(&id("alpha"), back + READ_AFTER));
    }

    #[test]
    fn the_jump_belongs_to_where_it_went() {
        let jump = jump_to("alpha");
        assert!(jump.is_at(&jump_to("alpha").route));
        assert!(!jump.is_at(&jump_to("beta").route));
    }

    #[test]
    fn a_jump_lands_once_and_only_on_its_own_conversation_while_fresh() {
        let start = Instant::now();
        let mut jump = jump_to("alpha");
        assert!(jump.wants_landing(&id("alpha"), start));
        assert!(!jump.wants_landing(&id("beta"), start));
        // A slow load still lands once its messages show.
        let shown = start + LAND_WITHIN * 10;
        assert!(jump.wants_landing(&id("alpha"), shown));
        jump.observe(&id("alpha"), true, true, shown);
        // Switching away does not restart the landing window.
        jump.observe(&id("alpha"), true, false, shown + LAND_WITHIN / 2);
        jump.observe(&id("alpha"), true, true, shown + LAND_WITHIN / 2);
        assert!(jump.wants_landing(&id("alpha"), shown + LAND_WITHIN / 2));
        assert!(!jump.wants_landing(&id("alpha"), shown + LAND_WITHIN));
        jump.landed = true;
        assert!(!jump.wants_landing(&id("alpha"), shown));
    }
}

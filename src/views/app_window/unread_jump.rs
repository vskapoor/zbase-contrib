//! KB-S6: the unread jump keys. Option-Shift-Down and Up move to the next or
//! previous conversation with unread messages (as in Slack) and land on its
//! first unread message. Must never mark anything read just by passing over
//! it: a conversation reached this way is marked read only once the person
//! stays on it, by the usual rule (window focused, the newest message in
//! view).
use super::{AppWindow, conversation_id_from_navigated_route};
use crate::{
    app::commands,
    domain::ids::ConversationId,
    models::{sidebar_model::UnreadJump, timeline_model::first_unread_landing},
};
use gpui_kit::{Context, ListOffset, Window, px};
use std::time::{Duration, Instant};

/// How long the messages of a conversation reached by a jump must have been
/// on screen before it can be marked read: shorter stops are passing over it
/// on the way somewhere else. Counted from when its messages first show, so a
/// slow load never counts as time spent reading.
pub(super) const READ_AFTER: Duration = Duration::from_secs(2);
/// How long after its messages first show a jump still moves the timeline to
/// the first unread one; later, the person may already be reading, so it
/// stays put.
pub(super) const LAND_WITHIN: Duration = Duration::from_secs(3);

/// The conversation the last jump went to.
#[derive(Clone, Debug)]
pub(super) struct UnreadJumpLanding {
    conversation_id: ConversationId,
    /// When its messages first showed; `None` while still loading.
    shown_at: Option<Instant>,
    landed: bool,
}

impl UnreadJumpLanding {
    pub(super) fn new(conversation_id: ConversationId) -> Self {
        Self {
            conversation_id,
            shown_at: None,
            landed: false,
        }
    }

    /// Notes that the timeline of `open` shows messages (`has_messages`) at
    /// `now`; only the first time for the conversation jumped to counts.
    pub(super) fn note_shown(&mut self, open: &ConversationId, has_messages: bool, now: Instant) {
        if self.shown_at.is_none() && has_messages && &self.conversation_id == open {
            self.shown_at = Some(now);
        }
    }

    /// Whether marking `open` read must wait at `now`: it is the conversation
    /// just jumped to, and its messages have not been on screen long enough
    /// (or are not there yet).
    pub(super) fn holds_mark_read(&self, open: &ConversationId, now: Instant) -> bool {
        &self.conversation_id == open
            && self
                .shown_at
                .is_none_or(|shown| now.saturating_duration_since(shown) < READ_AFTER)
    }

    /// Whether the timeline of `open` should still be moved to its first
    /// unread message at `now`.
    pub(super) fn wants_landing(&self, open: &ConversationId, now: Instant) -> bool {
        !self.landed
            && &self.conversation_id == open
            && self
                .shown_at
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
        self.unread_jump = conversation_id_from_navigated_route(&route).map(UnreadJumpLanding::new);
        self.models.sidebar.highlighted_route = Some(route.clone());
        self.navigate_to_marking_read(route.clone(), false, window, cx);
        self.reveal_sidebar_route(&route);
        // The rows may already be here (a conversation opened before).
        if self.land_on_first_unread() {
            self.refresh(cx);
        }
    }

    /// Moves the timeline to the first unread message of the conversation the
    /// last jump went to, once its rows show one. True when it moved.
    pub(super) fn land_on_first_unread(&mut self) -> bool {
        let now = Instant::now();
        let open = &self.models.timeline.conversation_id;
        let Some(jump) = self.unread_jump.as_mut() else {
            return false;
        };
        let has_messages = self
            .models
            .timeline
            .rows
            .iter()
            .any(|row| matches!(row, crate::models::timeline_model::TimelineRow::Message(_)));
        jump.note_shown(open, has_messages, now);
        if !jump.wants_landing(open, now) {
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
    pub(super) fn unread_jump_holds_mark_read(&self) -> bool {
        self.unread_jump.as_ref().is_some_and(|jump| {
            jump.holds_mark_read(&self.models.timeline.conversation_id, Instant::now())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: &str) -> ConversationId {
        ConversationId::new(value.to_string())
    }

    #[test]
    fn a_conversation_jumped_to_is_not_read_until_its_messages_have_been_seen_a_while() {
        let start = Instant::now();
        let mut jump = UnreadJumpLanding::new(id("alpha"));
        assert!(jump.holds_mark_read(&id("alpha"), start));
        // Still loading, however long: nothing on screen, nothing read.
        let shown = start + READ_AFTER * 10;
        assert!(jump.holds_mark_read(&id("alpha"), shown));
        // An empty timeline, or another conversation's rows, start no clock.
        jump.note_shown(&id("alpha"), false, shown);
        jump.note_shown(&id("beta"), true, shown);
        assert!(jump.holds_mark_read(&id("alpha"), shown + READ_AFTER * 10));
        // The clock starts when its messages first show, and only once.
        jump.note_shown(&id("alpha"), true, shown);
        jump.note_shown(&id("alpha"), true, shown + READ_AFTER);
        assert!(jump.holds_mark_read(&id("alpha"), shown + READ_AFTER / 2));
        assert!(!jump.holds_mark_read(&id("alpha"), shown + READ_AFTER));
        // Any other conversation keeps the usual rule.
        assert!(!jump.holds_mark_read(&id("beta"), start));
    }

    #[test]
    fn a_jump_lands_once_and_only_on_its_own_conversation_while_fresh() {
        let start = Instant::now();
        let mut jump = UnreadJumpLanding::new(id("alpha"));
        assert!(jump.wants_landing(&id("alpha"), start));
        assert!(!jump.wants_landing(&id("beta"), start));
        // A slow load still lands once its messages show.
        let shown = start + LAND_WITHIN * 10;
        assert!(jump.wants_landing(&id("alpha"), shown));
        jump.note_shown(&id("alpha"), true, shown);
        assert!(jump.wants_landing(&id("alpha"), shown + LAND_WITHIN / 2));
        assert!(!jump.wants_landing(&id("alpha"), shown + LAND_WITHIN));
        jump.landed = true;
        assert!(!jump.wants_landing(&id("alpha"), shown));
    }
}

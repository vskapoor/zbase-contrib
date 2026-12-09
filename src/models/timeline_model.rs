use crate::domain::{
    affinity::Affinity,
    ids::{ConversationId, MessageId, UserId},
    message::{EmojiSourceRef, MessageRecord},
    user::UserSummary,
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct InlineEmojiRender {
    pub alias: String,
    pub unicode: Option<String>,
    pub asset_path: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ReactionActorRender {
    pub user_id: String,
    pub display_name: String,
}

#[derive(Clone, Debug)]
pub struct MessageReactionRender {
    pub emoji: String,
    pub source_ref: Option<EmojiSourceRef>,
    pub count: usize,
    pub actors: Vec<ReactionActorRender>,
    pub reacted_by_me: bool,
}

#[derive(Clone, Debug)]
pub struct MessageRow {
    pub author: UserSummary,
    pub message: MessageRecord,
    pub show_header: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemEventIcon {
    Join,
    Leave,
    Add,
    Remove,
    Pin,
    Description,
    Settings,
    Info,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventSpan {
    Actor(String),
    Text(String),
    ChannelLink {
        channel_name: String,
        team_name: Option<String>,
        conv_id: Option<ConversationId>,
    },
    UserLink(UserId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemEventRow {
    pub icon: SystemEventIcon,
    pub spans: Vec<EventSpan>,
}

#[derive(Clone, Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "Message rows dominate the timeline; keep them inline without a per-row allocation."
)]
pub enum TimelineRow {
    DateDivider(String),
    UnreadDivider(String),
    SystemEvent(SystemEventRow),
    Message(MessageRow),
    LoadingIndicator(String),
}

#[derive(Clone, Debug, Default)]
pub struct TimelineModel {
    pub bot_user_ids: std::collections::HashSet<UserId>,
    pub conversation_id: ConversationId,
    pub current_user_id: Option<UserId>,
    pub rows: Vec<TimelineRow>,
    pub highlighted_message_id: Option<MessageId>,
    pub editing_message_id: Option<MessageId>,
    pub unread_marker: Option<MessageId>,
    pub affinity_index: HashMap<UserId, Affinity>,
    pub emoji_index: HashMap<String, InlineEmojiRender>,
    pub emoji_source_index: HashMap<String, InlineEmojiRender>,
    pub reaction_index: HashMap<MessageId, Vec<MessageReactionRender>>,
    /// Who replied to each thread root among the loaded rows; see [`thread_summaries`].
    pub thread_summaries: HashMap<MessageId, ThreadSummary>,
    pub pending_scroll_target: Option<MessageId>,
    pub older_cursor: Option<String>,
    pub newer_cursor: Option<String>,
    pub loading_older: bool,
    pub hovered_message_id: Option<MessageId>,
    pub hovered_message_is_thread: Option<bool>,
    /// Hovered message body's bounds in window coords.
    pub hovered_message_bounds: Option<gpui_kit::Bounds<f32>>,
    pub hovered_message_viewport_size: Option<gpui_kit::Size<f32>>,
    pub typing_text: Option<String>,
    pub quick_react_recent: Option<QuickReactRecent>,
    /// Upload progress of pending attachment messages.
    pub upload_progress: HashMap<MessageId, crate::state::state::UploadProgress>,
    /// Root of the thread open in the right pane; its row is marked while open.
    pub open_thread_root_id: Option<MessageId>,
    /// A thread root whose header is scrolled above the viewport while the rest
    /// of it still shows, so its reply summary names whose message it follows.
    pub clipped_thread_root_id: Option<MessageId>,
    /// Replies shown only in their thread ("Keep thread replies out of the
    /// conversation"); empty while the setting is off.
    pub kept_out_replies: HashSet<MessageId>,
    /// The kept-out replies themselves, so the thread panel can always show
    /// them even when its own read of the thread fails or comes back short.
    pub kept_out_messages: Vec<MessageRecord>,
    /// Slackbase: the floating bar button the keyboard is on, on the
    /// highlighted message (index into [`MessageBarButton::for_message`]).
    pub bar_focus: Option<usize>,
    /// Slackbase: the bar's "More actions" menu, while it is open.
    pub message_menu: Option<MessageMenu>,
    /// KB-S4: Keybase lets the current person pin in this conversation.
    pub can_pin: bool,
    /// KB-S4: the conversation's pinned message, whether or not its banner was dismissed.
    pub pinned_message_id: Option<MessageId>,
    /// KB-S4: Keybase's pin state for this conversation has been read, so
    /// `pinned_message_id` being empty really means nothing is pinned.
    pub pin_state_known: bool,
    /// Slackbase: the open conversation's messages the signed-in person
    /// saved for later; kept in step with the saved list by the window.
    pub saved_here: HashSet<MessageId>,
}

impl TimelineModel {
    /// What the More menu offers on one message.
    pub fn menu_facts(&self, message: &MessageRecord, is_thread: bool) -> MessageMenuFacts {
        let is_own = self
            .current_user_id
            .as_ref()
            .is_some_and(|me| me.0.eq_ignore_ascii_case(&message.author_id.0));
        let is_message = message.event.is_none();
        MessageMenuFacts {
            is_own,
            can_edit: is_own && !is_thread && is_message,
            can_pin: self.can_pin
                && is_message
                && message.send_state == crate::domain::message::MessageSendState::Sent,
            is_pinned: self.pinned_message_id.as_ref() == Some(&message.id),
            other_message_pinned: self
                .pinned_message_id
                .as_ref()
                .is_some_and(|pinned| pinned != &message.id),
            pin_state_known: self.pin_state_known,
            // Saving is offered on sent messages in the conversation itself,
            // once the account is known, so a save lands under the right one.
            can_save: !is_thread
                && is_message
                && self.current_user_id.is_some()
                && message.send_state == crate::domain::message::MessageSendState::Sent,
            is_saved: self.saved_here.contains(&message.id),
        }
    }
}

/// Slackbase: the buttons of the floating bar a hovered or keyboard-focused
/// message shows, in order: React, Reply in thread, More actions, as in the
/// approved layout. Copy link lives in More actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageBarButton {
    React,
    Reply,
    /// Save for later, or remove from saved: a bookmark, filled when saved.
    Save,
    More,
}

impl MessageBarButton {
    /// The bar, left to right; the keyboard steps through it in this order.
    /// The bar's width, its keyboard order and its tooltips follow this list.
    pub const ALL: [MessageBarButton; 4] = [Self::React, Self::Reply, Self::Save, Self::More];

    /// The buttons a message's bar shows: Save only where the More menu
    /// would offer "Save for later" or "Remove from saved".
    pub fn for_message(facts: MessageMenuFacts) -> Vec<MessageBarButton> {
        Self::ALL
            .into_iter()
            .filter(|button| *button != Self::Save || facts.can_save || facts.is_saved)
            .collect()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::React => "Add reaction",
            Self::Reply => "Reply in thread",
            Self::Save => "Save for later",
            Self::More => "More actions",
        }
    }

    /// The tooltip and screen-reader name for this message: the bookmark
    /// says "Remove from saved" on a saved one.
    pub fn label_for(self, facts: MessageMenuFacts) -> &'static str {
        match self {
            Self::Save if facts.is_saved => "Remove from saved",
            other => other.label(),
        }
    }
}

/// Slackbase: what the "More actions" menu offers on a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageMenuItem {
    /// Moved here from the bar in the Slack-style layout.
    CopyLink,
    CopyText,
    /// Slackbase: keep a reference to this message on this Mac, under Saved.
    Save,
    /// Slackbase: take this message out of Saved.
    Unsave,
    /// KB-S4: pin this message to the conversation's banner.
    Pin,
    /// KB-S4: this message is the pinned one; take it off the banner.
    Unpin,
    Edit,
    Delete,
    /// Confirms pinning over the message pinned now.
    ReplacePin,
    /// Confirms pinning while it is not yet known what is pinned now.
    ConfirmPin,
    /// Confirms deleting the message for everyone.
    ConfirmDelete,
    /// Backs out of a confirmation.
    Cancel,
}

/// What the "More actions" menu needs to know about one message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MessageMenuFacts {
    pub is_own: bool,
    /// Your own message outside the thread pane (edits happen in the main composer).
    pub can_edit: bool,
    /// Keybase lets this person pin here, and the message is a sent one.
    pub can_pin: bool,
    /// This message is the conversation's pinned message.
    pub is_pinned: bool,
    /// A different message is pinned now, so pinning this one replaces it.
    pub other_message_pinned: bool,
    /// What is pinned now has been read from Keybase. `false` (also when
    /// the message itself can't be found) makes Pin ask first.
    pub pin_state_known: bool,
    /// Slackbase: the message can be saved for later here.
    pub can_save: bool,
    /// Slackbase: the person saved this message for later.
    pub is_saved: bool,
}

impl MessageMenuItem {
    /// Copy link and Copy text always; "Remove from saved" on a saved
    /// message, "Save for later" where saving is offered; Pin or Unpin only
    /// where Keybase allows the person to pin; Edit and Delete on your own
    /// message.
    pub fn for_message(facts: MessageMenuFacts) -> Vec<MessageMenuItem> {
        let mut items = vec![Self::CopyLink, Self::CopyText];
        if facts.is_saved {
            items.push(Self::Unsave);
        } else if facts.can_save {
            items.push(Self::Save);
        }
        if facts.can_pin {
            items.push(if facts.is_pinned {
                Self::Unpin
            } else {
                Self::Pin
            });
        }
        if facts.can_edit {
            items.push(Self::Edit);
        }
        if facts.is_own {
            items.push(Self::Delete);
        }
        items
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::CopyLink => "Copy link to message",
            Self::CopyText => "Copy text",
            Self::Save => "Save for later",
            Self::Unsave => "Remove from saved",
            Self::Pin => "Pin to conversation",
            Self::Unpin => "Unpin",
            Self::Edit => "Edit message",
            Self::Delete => "Delete message",
            Self::ReplacePin => "Replace pinned message",
            Self::ConfirmPin => "Pin for everyone",
            Self::ConfirmDelete => "Delete for everyone",
            Self::Cancel => "Cancel",
        }
    }

    /// The confirmation step an item asks for before it acts, if any.
    pub fn confirmation(self, facts: MessageMenuFacts) -> Option<MenuConfirmation> {
        match self {
            Self::Pin if facts.other_message_pinned => Some(MenuConfirmation::ReplacePin),
            // Not yet known whether something is pinned: ask, since pinning
            // may replace it for everyone.
            Self::Pin if !facts.pin_state_known => Some(MenuConfirmation::PinUnsure),
            Self::Delete => Some(MenuConfirmation::Delete),
            _ => None,
        }
    }
}

/// Slackbase: a question the More menu asks before acting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuConfirmation {
    /// KB-S4: pinning replaces the pinned message for everyone.
    ReplacePin,
    /// KB-S4: what is pinned now isn't loaded yet; pinning may replace it.
    PinUnsure,
    Delete,
}

impl MenuConfirmation {
    pub fn question(self) -> &'static str {
        match self {
            Self::ReplacePin => "Replace the pinned message? Everyone here will see the new one.",
            Self::PinUnsure => {
                "Pin this message for everyone? It replaces any message pinned here now."
            }
            Self::Delete => "Delete this message for everyone?",
        }
    }

    /// Where the keyboard starts in the question: on Cancel, so pressing
    /// Enter twice never deletes or replaces anything.
    pub fn keyboard_start(self) -> usize {
        self.items()
            .iter()
            .position(|item| *item == MessageMenuItem::Cancel)
            .unwrap_or(0)
    }

    pub fn items(self) -> Vec<MessageMenuItem> {
        match self {
            Self::ReplacePin => vec![MessageMenuItem::ReplacePin, MessageMenuItem::Cancel],
            Self::PinUnsure => vec![MessageMenuItem::ConfirmPin, MessageMenuItem::Cancel],
            Self::Delete => vec![MessageMenuItem::ConfirmDelete, MessageMenuItem::Cancel],
        }
    }
}

/// Slackbase: the open "More actions" menu and the item the keyboard is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageMenu {
    /// The conversation the menu was opened in; its actions go there.
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    pub is_thread: bool,
    pub items: Vec<MessageMenuItem>,
    pub highlighted: Option<usize>,
    /// Set while the menu asks a question before acting.
    pub confirmation: Option<MenuConfirmation>,
}

impl MessageMenu {
    /// Whether the menu may act now: only in the conversation it opened in.
    pub fn acts_in(&self, active_conversation: Option<&ConversationId>) -> bool {
        active_conversation == Some(&self.conversation_id)
    }
}

impl TimelineModel {
    /// Another conversation is showing: a message's menu and keyboard bar
    /// belong to the conversation they were opened in, so both go.
    pub fn forget_message_menu(&mut self) {
        self.message_menu = None;
        self.bar_focus = None;
    }
}

/// Moves a keyboard position among `len` choices: from nothing, forward lands
/// on the first and back on the last; it stops at either end.
pub fn step_choice(current: Option<usize>, len: usize, forward: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match (current, forward) {
        (None, true) => 0,
        (None, false) => len - 1,
        (Some(index), true) => (index + 1).min(len - 1),
        (Some(index), false) => index.saturating_sub(1),
    })
}

/// After the rows are built with some replies kept out: each parent's reply
/// line counts at least the replies kept out of view, so every kept-out reply
/// stays reachable from its parent, and a "New messages" line with no message
/// after it (every new message went to a thread) is dropped.
pub fn settle_kept_out_replies(rows: &mut Vec<TimelineRow>, kept_out_rows: &[TimelineRow]) {
    if kept_out_rows.is_empty() {
        return;
    }
    let mut kept_per_root: HashMap<MessageId, u32> = HashMap::new();
    for row in kept_out_rows {
        if let TimelineRow::Message(row) = row
            && let Some(root) = crate::domain::thread_view::reply_root(&row.message)
        {
            *kept_per_root.entry(root.clone()).or_default() += 1;
        }
    }
    for row in rows.iter_mut() {
        if let TimelineRow::Message(row) = row
            && let Some(kept) = kept_per_root.get(&row.message.id)
        {
            row.message.thread_reply_count = row.message.thread_reply_count.max(*kept);
        }
    }
    if let Some(divider) = rows
        .iter()
        .position(|row| matches!(row, TimelineRow::UnreadDivider(_)))
        && !rows[divider + 1..]
            .iter()
            .any(|row| matches!(row, TimelineRow::Message(_)))
    {
        rows.remove(divider);
    }
}

/// KB-S6: where the unread jump keys land in a conversation: the "New
/// messages" line's row and the first unread message after it. `None` while
/// the rows show no unread message.
pub fn first_unread_landing(rows: &[TimelineRow]) -> Option<(usize, MessageId)> {
    let divider = rows
        .iter()
        .position(|row| matches!(row, TimelineRow::UnreadDivider(_)))?;
    rows[divider + 1..].iter().find_map(|row| match row {
        TimelineRow::Message(message) => Some((divider, message.message.id.clone())),
        _ => None,
    })
}

/// The loaded replies to one thread root: distinct repliers in the order they
/// first replied (at most [`ThreadSummary::MAX_REPLIERS`]) and the newest reply's time.
#[derive(Clone, Debug, Default)]
pub struct ThreadSummary {
    pub repliers: Vec<UserSummary>,
    pub last_reply_ms: Option<i64>,
}

impl ThreadSummary {
    pub const MAX_REPLIERS: usize = 3;
}

/// Thread summaries for every root that has loaded replies. Keybase shows
/// replies inline, so a root's replies are the rows whose thread root it is.
pub fn thread_summaries(rows: &[TimelineRow]) -> HashMap<MessageId, ThreadSummary> {
    thread_summaries_of(rows.iter())
}

/// [`thread_summaries`] over any rows, such as the shown rows followed by the
/// replies kept out of the conversation.
pub fn thread_summaries_of<'a>(
    rows: impl IntoIterator<Item = &'a TimelineRow>,
) -> HashMap<MessageId, ThreadSummary> {
    let mut summaries: HashMap<MessageId, ThreadSummary> = HashMap::new();
    for row in rows {
        let TimelineRow::Message(row) = row else {
            continue;
        };
        let Some(root_id) = row.message.thread_root_id.as_ref() else {
            continue;
        };
        if *root_id == row.message.id {
            continue;
        }
        let summary = summaries.entry(root_id.clone()).or_default();
        if let Some(timestamp_ms) = row.message.timestamp_ms {
            summary.last_reply_ms = Some(
                summary
                    .last_reply_ms
                    .map_or(timestamp_ms, |last| last.max(timestamp_ms)),
            );
        }
        let known = summary
            .repliers
            .iter()
            .any(|replier| replier.id.0.eq_ignore_ascii_case(&row.author.id.0));
        if !known && summary.repliers.len() < ThreadSummary::MAX_REPLIERS {
            summary.repliers.push(row.author.clone());
        }
    }
    summaries
}

#[derive(Clone, Debug)]
pub struct QuickReactRecent {
    pub alias: String,
    pub unicode: Option<String>,
    pub asset_path: Option<String>,
}

impl TimelineModel {
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }
}

/// Places day dividers while timeline rows are built oldest first: one before the
/// first message of each local calendar day.
pub struct DayDividers {
    today: chrono::NaiveDate,
    current: Option<chrono::NaiveDate>,
}

impl DayDividers {
    pub fn new(today: chrono::NaiveDate) -> Self {
        Self {
            today,
            current: None,
        }
    }

    /// Label of the divider to insert before a message sent at `timestamp_ms`, if
    /// it opens a new day. Messages without a timestamp never open one.
    pub fn before(&mut self, timestamp_ms: Option<i64>) -> Option<String> {
        let day = timestamp_ms.and_then(crate::util::formatting::local_day)?;
        if self.current == Some(day) {
            return None;
        }
        self.current = Some(day);
        Some(crate::util::formatting::day_divider_label(day, self.today))
    }
}

#[cfg(test)]
mod message_bar_tests {
    use super::{MessageBarButton, MessageMenuFacts, MessageMenuItem, step_choice};

    #[test]
    fn bar_is_react_reply_save_more_in_that_order() {
        use MessageBarButton::*;
        assert_eq!(MessageBarButton::ALL, [React, Reply, Save, More]);
        // Every button names what it does for its tooltip and screen readers.
        for button in MessageBarButton::ALL {
            assert!(!button.label().is_empty());
        }
        // The bookmark follows the More menu's rules: offered where saving
        // is, "Remove from saved" on a saved message, absent otherwise.
        let can_save = MessageMenuFacts {
            can_save: true,
            ..MessageMenuFacts::default()
        };
        assert_eq!(
            MessageBarButton::for_message(can_save),
            vec![React, Reply, Save, More]
        );
        assert_eq!(Save.label_for(can_save), "Save for later");
        let saved = MessageMenuFacts {
            is_saved: true,
            ..MessageMenuFacts::default()
        };
        assert_eq!(
            MessageBarButton::for_message(saved),
            vec![React, Reply, Save, More]
        );
        assert_eq!(Save.label_for(saved), "Remove from saved");
        assert_eq!(
            MessageBarButton::for_message(MessageMenuFacts::default()),
            vec![React, Reply, More]
        );
    }

    #[test]
    fn more_menu_offers_edit_and_delete_only_on_your_own_messages() {
        use MessageMenuItem::*;
        let facts = |is_own, can_edit| MessageMenuFacts {
            is_own,
            can_edit,
            ..MessageMenuFacts::default()
        };
        // Copy link moved from the bar: always first.
        assert_eq!(
            MessageMenuItem::for_message(facts(false, false)),
            vec![CopyLink, CopyText]
        );
        assert_eq!(CopyLink.label(), "Copy link to message");
        assert_eq!(
            MessageMenuItem::for_message(facts(true, true)),
            vec![CopyLink, CopyText, Edit, Delete]
        );
        // Your own message in the thread pane: edits happen in the main composer.
        assert_eq!(
            MessageMenuItem::for_message(facts(true, false)),
            vec![CopyLink, CopyText, Delete]
        );
    }

    #[test]
    fn more_menu_offers_pin_or_unpin_only_to_people_allowed_to_pin() {
        use MessageMenuItem::*;
        let facts = |can_pin, is_pinned| MessageMenuFacts {
            can_pin,
            is_pinned,
            ..MessageMenuFacts::default()
        };
        assert_eq!(
            MessageMenuItem::for_message(facts(true, false)),
            vec![CopyLink, CopyText, Pin]
        );
        assert_eq!(
            MessageMenuItem::for_message(facts(true, true)),
            vec![CopyLink, CopyText, Unpin]
        );
        // Refused by Keybase: neither choice is offered, pinned or not.
        assert_eq!(
            MessageMenuItem::for_message(facts(false, false)),
            vec![CopyLink, CopyText]
        );
        assert_eq!(
            MessageMenuItem::for_message(facts(false, true)),
            vec![CopyLink, CopyText]
        );
        assert_eq!(Pin.label(), "Pin to conversation");
        assert_eq!(Unpin.label(), "Unpin");
    }

    #[test]
    fn more_menu_offers_save_for_later_or_remove_from_saved() {
        use MessageMenuItem::*;
        let facts = |can_save, is_saved| MessageMenuFacts {
            can_save,
            is_saved,
            is_own: true,
            ..MessageMenuFacts::default()
        };
        assert_eq!(
            MessageMenuItem::for_message(facts(true, false)),
            vec![CopyLink, CopyText, Save, Delete]
        );
        assert_eq!(
            MessageMenuItem::for_message(facts(true, true)),
            vec![CopyLink, CopyText, Unsave, Delete]
        );
        // Not offered (a thread pane, an unsent message, no account yet), yet
        // a message saved already can still be removed.
        assert_eq!(
            MessageMenuItem::for_message(facts(false, false)),
            vec![CopyLink, CopyText, Delete]
        );
        assert_eq!(
            MessageMenuItem::for_message(facts(false, true)),
            vec![CopyLink, CopyText, Unsave, Delete]
        );
        assert_eq!(Save.label(), "Save for later");
        assert_eq!(Unsave.label(), "Remove from saved");
        // Saving and unsaving touch only this Mac: no question first.
        assert_eq!(Save.confirmation(facts(true, false)), None);
        assert_eq!(Unsave.confirmation(facts(true, true)), None);
    }

    #[test]
    fn replacing_a_pin_and_deleting_ask_first() {
        use super::MenuConfirmation;
        use MessageMenuItem::*;
        let nothing_pinned = MessageMenuFacts {
            can_pin: true,
            pin_state_known: true,
            ..MessageMenuFacts::default()
        };
        let other_pinned = MessageMenuFacts {
            other_message_pinned: true,
            ..nothing_pinned
        };
        // Pinning into an empty banner needs no question; over another pin it does.
        assert_eq!(Pin.confirmation(nothing_pinned), None);
        assert_eq!(
            Pin.confirmation(other_pinned),
            Some(MenuConfirmation::ReplacePin)
        );
        // Pin state not read yet, or the message's facts not found (the
        // defaults): pinning may replace something, so it asks.
        let unknown = MessageMenuFacts {
            pin_state_known: false,
            ..nothing_pinned
        };
        assert_eq!(Pin.confirmation(unknown), Some(MenuConfirmation::PinUnsure));
        assert_eq!(
            Pin.confirmation(MessageMenuFacts::default()),
            Some(MenuConfirmation::PinUnsure)
        );
        assert_eq!(
            MenuConfirmation::PinUnsure.items(),
            vec![ConfirmPin, Cancel]
        );
        assert_eq!(
            Delete.confirmation(nothing_pinned),
            Some(MenuConfirmation::Delete)
        );
        for item in [
            CopyLink,
            CopyText,
            Unpin,
            Edit,
            ReplacePin,
            ConfirmPin,
            ConfirmDelete,
            Cancel,
        ] {
            assert_eq!(item.confirmation(other_pinned), None, "{item:?}");
        }
        assert_eq!(
            MenuConfirmation::ReplacePin.items(),
            vec![ReplacePin, Cancel]
        );
        assert_eq!(
            MenuConfirmation::Delete.items(),
            vec![ConfirmDelete, Cancel]
        );
    }

    #[test]
    fn the_keyboard_starts_a_question_on_cancel_so_enter_twice_is_harmless() {
        use super::MenuConfirmation;
        for confirmation in [
            MenuConfirmation::Delete,
            MenuConfirmation::ReplacePin,
            MenuConfirmation::PinUnsure,
        ] {
            let start = confirmation.keyboard_start();
            assert_eq!(
                confirmation.items()[start],
                MessageMenuItem::Cancel,
                "{confirmation:?}"
            );
        }
    }

    #[test]
    fn a_menu_acts_only_in_the_conversation_it_opened_in() {
        use super::{ConversationId, MessageId, MessageMenu, TimelineModel};
        let menu = MessageMenu {
            conversation_id: ConversationId::new("team.general"),
            message_id: MessageId::new("42"),
            is_thread: false,
            items: vec![MessageMenuItem::ConfirmDelete, MessageMenuItem::Cancel],
            highlighted: Some(1),
            confirmation: Some(super::MenuConfirmation::Delete),
        };
        assert!(menu.acts_in(Some(&ConversationId::new("team.general"))));
        // Message 42 there is a different message: refused.
        assert!(!menu.acts_in(Some(&ConversationId::new("team.random"))));
        assert!(!menu.acts_in(None));

        let mut timeline = TimelineModel {
            message_menu: Some(menu),
            bar_focus: Some(3),
            ..TimelineModel::default()
        };
        timeline.forget_message_menu();
        assert_eq!(timeline.message_menu, None);
        assert_eq!(timeline.bar_focus, None);
    }

    #[test]
    fn keyboard_steps_land_on_an_end_and_stop_there() {
        assert_eq!(step_choice(None, 4, true), Some(0));
        assert_eq!(step_choice(None, 4, false), Some(3));
        assert_eq!(step_choice(Some(1), 4, true), Some(2));
        assert_eq!(step_choice(Some(3), 4, true), Some(3));
        assert_eq!(step_choice(Some(0), 4, false), Some(0));
        assert_eq!(step_choice(Some(2), 0, true), None);
    }
}

#[cfg(test)]
mod tests {
    use super::DayDividers;
    use chrono::{Local, NaiveDate, TimeZone};

    fn at(day: u32, hour: u32) -> Option<i64> {
        Local
            .from_local_datetime(
                &NaiveDate::from_ymd_opt(2026, 11, day)
                    .unwrap()
                    .and_hms_opt(hour, 0, 0)
                    .unwrap(),
            )
            .earliest()
            .map(|time| time.timestamp_millis())
    }

    #[test]
    fn one_divider_opens_each_local_day() {
        let mut dividers = DayDividers::new(NaiveDate::from_ymd_opt(2026, 11, 6).unwrap());
        let labels = [
            at(3, 9),
            at(3, 23),
            at(5, 0),
            None,
            at(5, 18),
            at(6, 7),
            at(6, 8),
        ]
        .into_iter()
        .map(|timestamp| dividers.before(timestamp))
        .collect::<Vec<_>>();
        assert_eq!(
            labels,
            [
                Some("Tuesday, Nov 3".to_string()),
                None,
                Some("Yesterday".to_string()),
                None,
                None,
                Some("Today".to_string()),
                None,
            ]
        );
    }
}

#[cfg(test)]
mod thread_summary_tests {
    use super::*;
    use crate::domain::{
        message::MessageSendState,
        presence::{Availability, Presence},
    };

    fn row(id: &str, author: &str, root: Option<&str>, timestamp_ms: i64) -> TimelineRow {
        TimelineRow::Message(MessageRow {
            author: UserSummary {
                id: UserId::new(author),
                display_name: author.to_string(),
                title: String::new(),
                avatar_asset: None,
                presence: Presence {
                    availability: Availability::Unknown,
                    status_text: None,
                },
                affinity: Affinity::None,
            },
            message: MessageRecord {
                bot_username: None,
                id: MessageId::new(id),
                conversation_id: ConversationId::new("c"),
                author_id: UserId::new(author),
                reply_to: root.map(MessageId::new),
                thread_root_id: root.map(MessageId::new),
                timestamp_ms: Some(timestamp_ms),
                event: None,
                link_previews: Vec::new(),
                permalink: String::new(),
                fragments: Vec::new(),
                source_text: None,
                attachments: Vec::new(),
                reactions: Vec::new(),
                thread_reply_count: 0,
                send_state: MessageSendState::Sent,
                edited: None,
            },
            show_header: true,
        })
    }

    #[test]
    fn collects_distinct_repliers_in_reply_order_and_the_latest_time() {
        let rows = vec![
            row("1", "alice", None, 100),
            row("2", "lena", Some("1"), 200),
            row("3", "Robin", Some("1"), 400),
            row("4", "LENA", Some("1"), 300),
            row("5", "sam", None, 500),
        ];
        let summaries = thread_summaries(&rows);
        assert_eq!(summaries.len(), 1);
        let summary = &summaries[&MessageId::new("1")];
        let names: Vec<_> = summary
            .repliers
            .iter()
            .map(|user| user.id.0.as_str())
            .collect();
        assert_eq!(names, ["lena", "Robin"]);
        assert_eq!(summary.last_reply_ms, Some(400));
    }

    #[test]
    fn caps_the_replier_faces() {
        let mut rows = vec![row("1", "alice", None, 0)];
        for (index, author) in ["a", "b", "c", "d"].into_iter().enumerate() {
            rows.push(row(&format!("r{index}"), author, Some("1"), index as i64));
        }
        let summary = &thread_summaries(&rows)[&MessageId::new("1")];
        assert_eq!(summary.repliers.len(), ThreadSummary::MAX_REPLIERS);
        assert_eq!(summary.last_reply_ms, Some(3));
    }

    fn reply_count(rows: &[TimelineRow], id: &str) -> u32 {
        rows.iter()
            .find_map(|row| match row {
                TimelineRow::Message(row) if row.message.id.0 == id => {
                    Some(row.message.thread_reply_count)
                }
                _ => None,
            })
            .expect("row present")
    }

    #[test]
    fn a_parent_whose_count_is_stale_still_shows_its_kept_out_replies() {
        let mut rows = vec![row("1", "maya", None, 100), row("5", "jun", None, 500)];
        let kept = vec![
            row("2", "theo", Some("1"), 200),
            row("3", "jun", Some("1"), 300),
        ];
        settle_kept_out_replies(&mut rows, &kept);
        assert_eq!(reply_count(&rows, "1"), 2);
        assert_eq!(reply_count(&rows, "5"), 0);
    }

    #[test]
    fn a_larger_stored_count_is_kept() {
        let mut rows = vec![row("1", "maya", None, 100)];
        if let TimelineRow::Message(root) = &mut rows[0] {
            root.message.thread_reply_count = 7;
        }
        settle_kept_out_replies(&mut rows, &[row("2", "theo", Some("1"), 200)]);
        assert_eq!(reply_count(&rows, "1"), 7);
    }

    #[test]
    fn a_new_messages_line_with_only_kept_out_replies_after_it_is_dropped() {
        let mut rows = vec![
            row("1", "maya", None, 100),
            TimelineRow::UnreadDivider("New messages".into()),
        ];
        settle_kept_out_replies(&mut rows, &[row("2", "theo", Some("1"), 200)]);
        assert!(
            !rows
                .iter()
                .any(|row| matches!(row, TimelineRow::UnreadDivider(_)))
        );
    }

    #[test]
    fn a_new_messages_line_before_a_shown_message_stays() {
        let mut rows = vec![
            row("1", "maya", None, 100),
            TimelineRow::UnreadDivider("New messages".into()),
            row("3", "jun", None, 300),
        ];
        settle_kept_out_replies(&mut rows, &[row("2", "theo", Some("1"), 200)]);
        assert!(matches!(rows[1], TimelineRow::UnreadDivider(_)));
    }

    #[test]
    fn the_jump_lands_on_the_new_messages_line_and_its_first_message() {
        let rows = vec![
            TimelineRow::DateDivider("Today".into()),
            row("1", "maya", None, 100),
            TimelineRow::UnreadDivider("New messages".into()),
            TimelineRow::DateDivider("Today".into()),
            row("3", "jun", None, 300),
            row("4", "theo", None, 400),
        ];
        assert_eq!(first_unread_landing(&rows), Some((2, MessageId::new("3"))));
    }

    #[test]
    fn with_no_new_messages_line_the_jump_has_nowhere_to_land() {
        let rows = vec![row("1", "maya", None, 100), row("2", "jun", None, 200)];
        assert_eq!(first_unread_landing(&rows), None);
        assert_eq!(first_unread_landing(&[]), None);
        // A line with no message after it is no landing either.
        let trailing = vec![
            row("1", "maya", None, 100),
            TimelineRow::UnreadDivider("New messages".into()),
        ];
        assert_eq!(first_unread_landing(&trailing), None);
    }

    #[test]
    fn with_nothing_kept_out_the_rows_are_untouched() {
        let mut rows = vec![
            row("1", "maya", None, 100),
            TimelineRow::UnreadDivider("New messages".into()),
        ];
        settle_kept_out_replies(&mut rows, &[]);
        assert_eq!(rows.len(), 2);
    }
}

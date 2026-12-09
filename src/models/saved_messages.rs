//! Slackbase: "Save for later". Which messages the person saved, and what the
//! Saved view shows for each.
//!
//! Only references are kept: the conversation id, the message id and when it
//! was saved, per account, in this Mac's settings file. No message text, no
//! sender, no name is stored; the Saved view reads each message from this
//! computer's copy or from Keybase when it is shown. Nothing here is sent to
//! Keybase or anywhere else.

use crate::domain::{
    ids::{ConversationId, MessageId},
    message::ChatMessagePreview,
};

/// A saved message, as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedMessage {
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    /// When the person saved it (ms since the epoch); orders the list.
    pub saved_at_ms: i64,
}

impl SavedMessage {
    pub fn is(&self, conversation_id: &ConversationId, message_id: &MessageId) -> bool {
        &self.conversation_id == conversation_id && &self.message_id == message_id
    }

    /// The settings file form, `<conversation>/<message>/<saved at>`.
    pub fn to_setting(&self) -> String {
        format!(
            "{}/{}/{}",
            self.conversation_id.0, self.message_id.0, self.saved_at_ms
        )
    }

    /// Reads [`Self::to_setting`]'s form; `None` for anything else, so a
    /// damaged entry is dropped rather than shown.
    pub fn from_setting(value: &str) -> Option<Self> {
        let mut parts = value.split('/');
        let conversation = parts.next()?;
        let message = parts.next()?;
        let saved_at_ms = parts.next()?.parse::<i64>().ok()?;
        if parts.next().is_some() || !is_storable_id(conversation) || !is_message_number(message) {
            return None;
        }
        Some(Self {
            conversation_id: ConversationId::new(conversation),
            message_id: MessageId::new(message),
            saved_at_ms,
        })
    }
}

/// A conversation id the settings file can hold without changing its meaning.
pub fn is_storable_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':' | '.'))
}

/// Keybase message ids are positive numbers.
pub fn is_message_number(id: &str) -> bool {
    id.chars().all(|ch| ch.is_ascii_digit())
        && !id.starts_with('0')
        && id.parse::<u64>().is_ok_and(|n| n > 0 && n < u64::MAX)
}

/// Whether a message can be saved: one whose ids the settings file can hold.
pub fn is_savable(conversation_id: &ConversationId, message_id: &MessageId) -> bool {
    is_storable_id(&conversation_id.0) && is_message_number(&message_id.0)
}

/// Saved messages kept at most per account; saving more drops the oldest.
pub const MAX_SAVED: usize = 500;

/// Adds or removes a saved message in `list` (newest saved first). Returns
/// whether anything changed.
pub fn set_saved(
    list: &mut Vec<SavedMessage>,
    conversation_id: &ConversationId,
    message_id: &MessageId,
    saved: bool,
    now_ms: i64,
) -> bool {
    let present = list
        .iter()
        .any(|entry| entry.is(conversation_id, message_id));
    match (saved, present) {
        (true, false) => {
            if !is_savable(conversation_id, message_id) {
                return false;
            }
            list.insert(
                0,
                SavedMessage {
                    conversation_id: conversation_id.clone(),
                    message_id: message_id.clone(),
                    saved_at_ms: now_ms,
                },
            );
            list.truncate(MAX_SAVED);
            true
        }
        (false, true) => {
            list.retain(|entry| !entry.is(conversation_id, message_id));
            true
        }
        _ => false,
    }
}

/// Newest saved first; ties by conversation and message for a stable order.
pub fn sort_saved(list: &mut [SavedMessage]) {
    list.sort_by(|left, right| {
        right
            .saved_at_ms
            .cmp(&left.saved_at_ms)
            .then_with(|| left.conversation_id.0.cmp(&right.conversation_id.0))
            .then_with(|| left.message_id.0.cmp(&right.message_id.0))
    });
}

/// What the Saved view shows for one saved message.
#[derive(Clone, Debug, PartialEq)]
pub enum SavedRowState {
    /// Being read from this computer or Keybase.
    Loading,
    /// Read: who sent it, when, where and its text, for the row.
    Loaded(Box<ChatMessagePreview>),
    /// Could not be read now. Shown as unavailable, never left out.
    Unavailable,
}

/// One row of the Saved view.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedRow {
    pub saved: SavedMessage,
    pub state: SavedRowState,
}

/// What reading one saved message produced so far.
#[derive(Clone, Debug, PartialEq)]
pub enum SavedLookup {
    /// Not answered yet.
    Loading,
    Loaded(ChatMessagePreview),
    /// Keybase answered: deleted, or no longer there.
    Gone,
    /// Could not be read now (no answer, or not routable to Keybase).
    Unreadable,
}

/// The Saved view's rows, in the saved order, and the saved messages that are
/// gone (to drop from the saved list). Nothing unreadable is ever left out.
pub fn build_rows(
    saved: &[SavedMessage],
    mut lookup: impl FnMut(&SavedMessage) -> SavedLookup,
) -> (Vec<SavedRow>, Vec<SavedMessage>) {
    let mut rows = Vec::with_capacity(saved.len());
    let mut gone = Vec::new();
    for entry in saved {
        let state = match lookup(entry) {
            SavedLookup::Loading => SavedRowState::Loading,
            SavedLookup::Loaded(preview) => SavedRowState::Loaded(Box::new(preview)),
            SavedLookup::Unreadable => SavedRowState::Unavailable,
            SavedLookup::Gone => {
                gone.push(entry.clone());
                continue;
            }
        };
        rows.push(SavedRow {
            saved: entry.clone(),
            state,
        });
    }
    (rows, gone)
}

/// Plain text a screen reader says for a row.
pub fn row_label(row: &SavedRow) -> String {
    match &row.state {
        SavedRowState::Loading => "Saved message, loading".to_string(),
        SavedRowState::Unavailable => "Saved message, unavailable".to_string(),
        SavedRowState::Loaded(preview) => {
            if preview.location.is_empty() {
                format!("{}: {}", preview.author, preview.excerpt)
            } else {
                format!(
                    "{} in {}: {}",
                    preview.author, preview.location, preview.excerpt
                )
            }
        }
    }
}

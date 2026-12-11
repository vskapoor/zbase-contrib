use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::domain::{attachment::AttachmentKind, ids::ConversationId};

#[derive(Clone, Debug)]
pub struct FileUploadCandidate {
    pub path: PathBuf,
    pub filename: String,
    pub kind: AttachmentKind,
    pub size_bytes: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub caption: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadTarget {
    Composer,
    Thread,
}

/// What the person sees on Send when another conversation is on screen than
/// the one the files were chosen in; the preview stays, nothing is sent.
pub const FILES_FOR_ANOTHER_CONVERSATION: &str =
    "Not sent: this was chosen in another conversation. Go back to it to send it.";
/// What the person sees when files were still being prepared as they moved to
/// another conversation or closed the thread.
pub const FILES_NOT_ATTACHED_MOVED_ON: &str =
    "Not attached: you moved to another conversation or thread. Attach the file again.";

/// How long Send is held back after "Send in conversation", so a double click
/// or a held Return that pressed the move never also sends.
pub const MOVE_SETTLE: Duration = Duration::from_millis(1200);

#[derive(Clone, Debug)]
pub struct FileUploadLightboxModel {
    pub candidates: Vec<FileUploadCandidate>,
    pub current_index: usize,
    pub target: UploadTarget,
    /// The conversation the files were chosen in; they are sent only there.
    pub conversation_id: ConversationId,
    /// When files chosen in a thread were moved to the conversation.
    pub moved_at: Option<Instant>,
    /// Whether Return was let go since the move: a Return held down from the
    /// move never also sends, however long it is held.
    pub return_released_since_move: bool,
}

impl FileUploadLightboxModel {
    pub fn current_candidate(&self) -> Option<&FileUploadCandidate> {
        self.candidates.get(self.current_index)
    }

    pub fn current_candidate_mut(&mut self) -> Option<&mut FileUploadCandidate> {
        self.candidates.get_mut(self.current_index)
    }

    /// Whether Send may act now: never for files chosen in a thread, and not
    /// until `MOVE_SETTLE` has passed since they were moved to the conversation.
    pub fn can_send_at(&self, now: Instant) -> bool {
        self.target == UploadTarget::Composer
            && self
                .moved_at
                .is_none_or(|moved| now.saturating_duration_since(moved) >= MOVE_SETTLE)
    }
}

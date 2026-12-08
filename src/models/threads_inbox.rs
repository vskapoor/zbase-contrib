//! The Threads view's data: every thread the person is in, as far as this
//! computer's cache knows, and whether reading it worked.

use crate::domain::{
    ids::{ConversationId, MessageId},
    message::MessageRecord,
    thread_view::{ThreadsRead, compare_message_ids},
};

/// Threads listed at most, newest activity first.
pub const MAX_THREADS: usize = 100;

pub const MORE_THREADS_LINE: &str = "Showing the 100 most recent threads.";

/// One thread the person is in.
#[derive(Clone, Debug)]
pub struct ThreadsInboxItem {
    pub conversation_id: ConversationId,
    pub root: MessageRecord,
    /// Every reply loaded from the cache, oldest first.
    pub replies: Vec<MessageRecord>,
    /// Replies by other people the person has not seen in this thread.
    pub new_replies: usize,
}

impl ThreadsInboxItem {
    pub fn root_id(&self) -> &MessageId {
        &self.root.id
    }

    /// When the newest message in the thread was sent, which orders the list.
    /// Message numbers are per conversation, so only times compare across
    /// conversations.
    pub fn last_activity_ms(&self) -> i64 {
        self.replies
            .iter()
            .chain(std::iter::once(&self.root))
            .filter_map(|message| message.timestamp_ms)
            .max()
            .unwrap_or(0)
    }

    #[cfg(test)]
    pub fn for_test(conversation_id: &str, root_id: &str) -> Self {
        let root = crate::domain::thread_view::test_message(conversation_id, root_id, "maya");
        Self {
            conversation_id: ConversationId::new(conversation_id),
            root,
            replies: Vec::new(),
            new_replies: 0,
        }
    }
}

/// Threads with new replies first; within each group the latest activity first.
pub fn sort_threads(threads: &mut [ThreadsInboxItem]) {
    threads.sort_by(|left, right| {
        (right.new_replies > 0)
            .cmp(&(left.new_replies > 0))
            .then_with(|| right.last_activity_ms().cmp(&left.last_activity_ms()))
            .then_with(|| left.conversation_id.0.cmp(&right.conversation_id.0))
            .then_with(|| compare_message_ids(right.root_id(), left.root_id()))
    });
}

/// What reading the threads produced. "None found" and "could not read" are
/// different states and never look alike.
#[derive(Clone, Debug, Default)]
pub enum ThreadsInboxState {
    #[default]
    Loading,
    Loaded {
        threads: Vec<ThreadsInboxItem>,
        /// Threads that were found but could not be read.
        failed: usize,
        /// More threads exist than [`MAX_THREADS`]; only the newest are listed.
        more: bool,
    },
    Failed,
}

/// What the Threads view shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadsScreen {
    Loading,
    List { failed_line: Option<String> },
    NoThreadsYet,
    CouldNotLoad,
}

pub fn failed_line(failed: usize) -> Option<String> {
    match failed {
        0 => None,
        1 => Some("1 thread couldn't be loaded".to_string()),
        n => Some(format!("{n} threads couldn't be loaded")),
    }
}

impl ThreadsInboxState {
    /// The state after a read: sorted, capped at [`MAX_THREADS`], or `Failed`
    /// when the read itself failed.
    pub fn from_read(read: Result<ThreadsRead, String>) -> Self {
        let Ok(read) = read else {
            return Self::Failed;
        };
        let mut threads: Vec<ThreadsInboxItem> = read
            .threads
            .into_iter()
            .map(|thread| ThreadsInboxItem {
                conversation_id: thread.conversation_id,
                root: thread.root,
                replies: thread.replies,
                new_replies: thread.new_replies,
            })
            .collect();
        sort_threads(&mut threads);
        let more = threads.len() > MAX_THREADS;
        threads.truncate(MAX_THREADS);
        Self::Loaded {
            threads,
            failed: read.failed,
            more,
        }
    }

    pub fn screen(&self) -> ThreadsScreen {
        match self {
            Self::Loading => ThreadsScreen::Loading,
            Self::Failed => ThreadsScreen::CouldNotLoad,
            Self::Loaded {
                threads, failed, ..
            } if threads.is_empty() && *failed == 0 => ThreadsScreen::NoThreadsYet,
            // Found threads but could read none of them: that is a failure.
            Self::Loaded { threads, .. } if threads.is_empty() => ThreadsScreen::CouldNotLoad,
            Self::Loaded { failed, .. } => ThreadsScreen::List {
                failed_line: failed_line(*failed),
            },
        }
    }

    pub fn threads(&self) -> &[ThreadsInboxItem] {
        match self {
            Self::Loaded { threads, .. } => threads,
            _ => &[],
        }
    }

    /// How many threads have new replies, for the Threads button. Unknown
    /// (loading or failed) counts as none, and the button then shows no number.
    pub fn threads_with_new_replies(&self) -> usize {
        self.threads()
            .iter()
            .filter(|thread| thread.new_replies > 0)
            .count()
    }
}

#[cfg(test)]
#[path = "threads_inbox_refusal_tests.rs"]
mod refusal_tests;

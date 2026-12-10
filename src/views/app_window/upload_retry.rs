//! Retry for a file that did not send: it is sent again from the file the person chose.
use super::*;
use crate::domain::{attachment::AttachmentSource, message::MessageRecord};

impl AppWindow {
    /// The resend for a failed message that carries a file, if it is one.
    /// Looks in the conversation and in the open thread's replies.
    pub(super) fn failed_attachment_retry(&self, message_id: &MessageId) -> Option<UiAction> {
        let thread = &self.models.thread_pane;
        let open_thread = thread
            .open
            .then_some(thread.root_message_id.as_ref())
            .flatten()
            .map(|root| (&self.models.timeline.conversation_id, root));
        self.shown_message(message_id)
            .and_then(|message| failed_attachment_retry_action(message, open_thread))
    }

    /// Why a message with a file cannot be resent now, if it carries one. Such a message is
    /// never retried as text: that would drop the file and post only its caption.
    pub(super) fn file_retry_refusal(&self, message_id: &MessageId) -> Option<FileRetryRefusal> {
        self.shown_message(message_id).and_then(file_retry_refusal)
    }

    fn shown_message(&self, message_id: &MessageId) -> Option<&MessageRecord> {
        self.models
            .timeline
            .rows
            .iter()
            .find_map(|row| match row {
                crate::models::timeline_model::TimelineRow::Message(message_row)
                    if message_row.message.id == *message_id =>
                {
                    Some(&message_row.message)
                }
                _ => None,
            })
            .or_else(|| {
                self.models
                    .thread_pane
                    .replies
                    .iter()
                    .find(|reply| reply.id == *message_id)
            })
    }
}

/// What the person sees on Retry of a failed file reply whose thread is not open.
pub(super) const OPEN_THREAD_TO_RETRY: &str = "Open its thread to send this file again.";
/// What the person sees when a failed file cannot be sent again from where it was chosen.
pub(super) const FILE_CANNOT_BE_RESENT: &str =
    "Couldn't send this file again. Attach it again to send it.";

/// Why Retry does not resend a message that carries a file.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum FileRetryRefusal {
    /// A failed reply with the person's own file; its thread must be open to send it.
    OpenThread,
    /// A failed message whose file is not known by path; it cannot be sent again.
    CannotResend,
    /// Not a failed message; nothing to do.
    NotFailed,
}

impl FileRetryRefusal {
    /// What the person is told, if anything.
    pub(super) fn words(&self) -> Option<&'static str> {
        match self {
            Self::OpenThread => Some(OPEN_THREAD_TO_RETRY),
            Self::CannotResend => Some(FILE_CANNOT_BE_RESENT),
            Self::NotFailed => None,
        }
    }
}

/// `None` for a message without a file, which the text retry handles.
fn file_retry_refusal(message: &MessageRecord) -> Option<FileRetryRefusal> {
    message.attachments.first()?;
    Some(if message.send_state != MessageSendState::Failed {
        FileRetryRefusal::NotFailed
    } else if carries_failed_local_file(message) {
        FileRetryRefusal::OpenThread
    } else {
        FileRetryRefusal::CannotResend
    })
}

fn carries_failed_local_file(message: &MessageRecord) -> bool {
    message.send_state == MessageSendState::Failed
        && matches!(
            message.attachments.first().and_then(|attachment| attachment.source.as_ref()),
            Some(AttachmentSource::LocalPath(path)) if !path.trim().is_empty()
        )
}

/// A failed message with a file is sent again from the same file, with the same caption and
/// in the same place: its conversation, or the thread it replied in. A thread reply is
/// resent only into that thread while it is open (`open_thread`: conversation and root),
/// which is the only place a reply can be sent; otherwise nothing happens and the failed
/// message stays, so it is never discarded without being sent again.
pub(super) fn failed_attachment_retry_action(
    message: &MessageRecord,
    open_thread: Option<(&ConversationId, &MessageId)>,
) -> Option<UiAction> {
    if message.send_state != MessageSendState::Failed {
        return None;
    }
    if let Some(root) = &message.thread_root_id
        && open_thread != Some((&message.conversation_id, root))
    {
        return None;
    }
    let attachment = message.attachments.first()?;
    let Some(AttachmentSource::LocalPath(local_path)) = &attachment.source else {
        return None;
    };
    if local_path.trim().is_empty() {
        return None;
    }
    // The caption exactly as typed; mentions, links and emoji survive. Older messages without
    // it fall back to their plain text.
    let caption = message.source_text.clone().unwrap_or_else(|| {
        message
            .fragments
            .iter()
            .filter_map(|fragment| match fragment {
                MessageFragment::Text(value)
                | MessageFragment::InlineCode(value)
                | MessageFragment::Code { text: value, .. }
                | MessageFragment::Quote(value) => Some(value.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    });
    let key = match &message.thread_root_id {
        Some(root) => DraftKey::Thread {
            conversation_id: message.conversation_id.clone(),
            root_id: root.clone(),
        },
        None => DraftKey::Conversation(message.conversation_id.clone()),
    };
    Some(UiAction::SendAttachment {
        key,
        local_path: local_path.clone(),
        filename: attachment.name.clone(),
        caption: caption.trim().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        attachment::AttachmentSummary,
        ids::{ConversationId, UserId},
    };

    fn failed_file_message(caption: &str) -> MessageRecord {
        MessageRecord {
            bot_username: None,
            id: MessageId::new("local:7"),
            conversation_id: ConversationId::new("kb_conv:abc"),
            author_id: UserId::new("alice_example"),
            reply_to: None,
            thread_root_id: None,
            timestamp_ms: None,
            event: None,
            link_previews: vec![],
            permalink: String::new(),
            fragments: if caption.is_empty() {
                vec![]
            } else {
                vec![MessageFragment::Text(caption.into())]
            },
            source_text: None,
            attachments: vec![AttachmentSummary {
                name: "made-up plan.pdf".into(),
                source: Some(AttachmentSource::LocalPath(
                    "/Users/someone/Downloads/made-up plan.pdf".into(),
                )),
                ..AttachmentSummary::default()
            }],
            reactions: vec![],
            thread_reply_count: 0,
            send_state: MessageSendState::Failed,
            edited: None,
        }
    }

    #[test]
    fn retry_sends_the_same_file_again_with_its_caption() {
        let message = failed_file_message("for Monday");
        let Some(UiAction::SendAttachment {
            key,
            local_path,
            filename,
            caption,
        }) = failed_attachment_retry_action(&message, None)
        else {
            panic!("a failed file gets a resend");
        };
        assert_eq!(
            key,
            DraftKey::Conversation(ConversationId::new("kb_conv:abc"))
        );
        assert_eq!(local_path, "/Users/someone/Downloads/made-up plan.pdf");
        assert_eq!(filename, "made-up plan.pdf");
        assert_eq!(caption, "for Monday");
    }

    #[test]
    fn retry_keeps_the_caption_exactly_as_typed() {
        let mut message = failed_file_message("hi");
        message.source_text = Some("@bob see :tada: https://example.test".into());
        assert!(matches!(
            failed_attachment_retry_action(&message, None),
            Some(UiAction::SendAttachment { caption, .. })
                if caption == "@bob see :tada: https://example.test"
        ));
    }

    #[test]
    fn retry_of_a_file_without_a_caption_still_resends_it() {
        // Before this, Retry on a file with no caption did nothing at all.
        assert!(failed_attachment_retry_action(&failed_file_message(""), None).is_some());
    }

    #[test]
    fn retry_of_a_thread_reply_stays_in_its_own_conversations_thread() {
        let mut message = failed_file_message("");
        message.thread_root_id = Some(MessageId::new("41"));
        let conversation = ConversationId::new("kb_conv:abc");
        let root = MessageId::new("41");
        let Some(UiAction::SendAttachment { key, .. }) =
            failed_attachment_retry_action(&message, Some((&conversation, &root)))
        else {
            panic!("a failed reply in the open thread is resent");
        };
        assert_eq!(
            key,
            DraftKey::Thread {
                conversation_id: ConversationId::new("kb_conv:abc"),
                root_id: MessageId::new("41"),
            }
        );
    }

    #[test]
    fn a_thread_reply_is_never_resent_into_another_conversations_thread() {
        // Keybase numbers messages per conversation: root 41 elsewhere is a different thread.
        let mut message = failed_file_message("");
        message.thread_root_id = Some(MessageId::new("41"));
        let elsewhere = ConversationId::new("kb_conv:other");
        let same_number = MessageId::new("41");
        assert!(
            failed_attachment_retry_action(&message, Some((&elsewhere, &same_number))).is_none()
        );
        let here = ConversationId::new("kb_conv:abc");
        let other_root = MessageId::new("42");
        assert!(failed_attachment_retry_action(&message, Some((&here, &other_root))).is_none());
    }

    #[test]
    fn a_thread_reply_waits_for_its_thread_to_be_open() {
        // With the thread closed nothing could send it, so it stays rather than vanishing,
        // and it is still known as a file so Retry never falls back to posting its caption.
        for caption in ["", "for Monday"] {
            let mut message = failed_file_message(caption);
            message.thread_root_id = Some(MessageId::new("41"));
            assert!(failed_attachment_retry_action(&message, None).is_none());
            assert!(carries_failed_local_file(&message), "{caption:?}");
        }
    }

    #[test]
    fn a_message_with_any_file_never_falls_back_to_sending_its_caption_alone() {
        let mut reply = failed_file_message("the caption");
        reply.thread_root_id = Some(MessageId::new("41"));
        assert_eq!(
            file_retry_refusal(&reply),
            Some(FileRetryRefusal::OpenThread)
        );
        for source in [
            Some(AttachmentSource::Url("https://example.test/x".into())),
            Some(AttachmentSource::LocalPath("   ".into())),
            None,
        ] {
            let mut message = failed_file_message("the caption");
            message.attachments[0].source = source.clone();
            assert!(failed_attachment_retry_action(&message, None).is_none());
            assert_eq!(
                file_retry_refusal(&message),
                Some(FileRetryRefusal::CannotResend),
                "{source:?}"
            );
            assert!(
                FileRetryRefusal::CannotResend.words().is_some(),
                "a give-up is shown"
            );
        }
        let mut sent = failed_file_message("x");
        sent.send_state = MessageSendState::Sent;
        assert_eq!(file_retry_refusal(&sent), Some(FileRetryRefusal::NotFailed));
        let mut text = failed_file_message("x");
        text.attachments.clear();
        assert_eq!(file_retry_refusal(&text), None, "left to the text retry");
    }

    #[test]
    fn only_failed_messages_with_the_persons_file_count_as_failed_files() {
        let mut sent = failed_file_message("x");
        sent.send_state = MessageSendState::Sent;
        assert!(!carries_failed_local_file(&sent));
        let mut text = failed_file_message("x");
        text.attachments.clear();
        assert!(!carries_failed_local_file(&text));
    }

    #[test]
    fn only_a_failed_message_with_a_local_file_is_resent() {
        let mut sent = failed_file_message("");
        sent.send_state = MessageSendState::Sent;
        assert!(failed_attachment_retry_action(&sent, None).is_none());
        let mut pending = failed_file_message("");
        pending.send_state = MessageSendState::Pending;
        assert!(failed_attachment_retry_action(&pending, None).is_none());
        let mut text_only = failed_file_message("hello");
        text_only.attachments.clear();
        assert!(failed_attachment_retry_action(&text_only, None).is_none());
        let mut remote = failed_file_message("");
        remote.attachments[0].source = Some(AttachmentSource::Url("https://example.test/x".into()));
        assert!(failed_attachment_retry_action(&remote, None).is_none());
    }
}

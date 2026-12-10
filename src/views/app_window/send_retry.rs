//! Retry on a message that did not send: what the person is told when it stays "Not sent".
use crate::domain::ids::MessageId;
use crate::state::{
    reducer::{RETRY_DID_NOT_START, is_still_failed, retry_refusal},
    state::UiState,
};

/// After a Retry: `None` when the resend started (the failed copy is gone),
/// otherwise the plain words for why the message is still "Not sent".
pub(super) fn retry_outcome_words(state: &UiState, message_id: &MessageId) -> Option<&'static str> {
    if !is_still_failed(state, message_id) {
        return None;
    }
    Some(
        retry_refusal(state, message_id)
            .and_then(|refusal| refusal.words())
            .unwrap_or(RETRY_DID_NOT_START),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        attachment::{AttachmentSource, AttachmentSummary},
        ids::{ConversationId, UserId},
        message::{MessageRecord, MessageSendState},
    };

    fn failed(conversation: &ConversationId, path: &str) -> MessageRecord {
        MessageRecord {
            bot_username: None,
            id: MessageId::new("local:7"),
            conversation_id: conversation.clone(),
            author_id: UserId::new("alice_example"),
            reply_to: None,
            thread_root_id: None,
            timestamp_ms: None,
            event: None,
            link_previews: vec![],
            permalink: String::new(),
            fragments: vec![],
            source_text: None,
            attachments: vec![AttachmentSummary {
                name: "made-up.pdf".into(),
                source: Some(AttachmentSource::LocalPath(path.into())),
                ..AttachmentSummary::default()
            }],
            reactions: vec![],
            thread_reply_count: 0,
            send_state: MessageSendState::Failed,
            edited: None,
        }
    }

    #[test]
    fn a_message_still_not_sent_after_retry_always_says_why() {
        let conversation = ConversationId::new("kb_conv:made_up");
        let mut state = UiState::default();
        state.timeline.conversation_id = Some(conversation.clone());
        let id = MessageId::new("local:7");
        assert_eq!(retry_outcome_words(&state, &id), None, "nothing failed");

        state.timeline.messages.push(failed(&conversation, "  "));
        assert_eq!(
            retry_outcome_words(&state, &id),
            Some(
                crate::state::reducer::RetryRefusal::CannotResend
                    .words()
                    .unwrap()
            )
        );
        // A message that Retry would send but that is still here (the send did
        // not start) is never left without words.
        state.timeline.messages[0] = failed(&conversation, "/x/made-up.pdf");
        assert_eq!(retry_outcome_words(&state, &id), Some(RETRY_DID_NOT_START));
    }
}

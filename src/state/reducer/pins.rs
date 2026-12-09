//! Slackbase (KB-S4): pinning a message to its conversation.
//!
//! Who may pin is Keybase's rule, mirrored from Keybase's own app: anyone in
//! a direct or group message, and in a team channel a writer or above.
//! Readers, bots and anyone whose role is not yet known are refused, so the
//! choice is offered only where Keybase would accept it.

use super::{BackendCommand, ConversationId, ConversationKind, Effect, MessageId, ReducerOutput};
use super::{UiState, current_user_id, next_op_id};

pub(crate) const PIN_REFUSED: &str = "You can't pin messages in this conversation.";
pub(crate) const PIN_FAILED: &str = "Couldn't pin that message. Try again.";
pub(crate) const UNPIN_FAILED: &str = "Couldn't unpin that message. Try again.";
pub(crate) const NO_LONGER_PINNED: &str = "That message is no longer the pinned one.";
pub(crate) const PINNED_BANNER_STALE: &str =
    "Pinned. The banner is catching up and may take a moment.";
pub(crate) const UNPINNED_BANNER_STALE: &str =
    "Unpinned. The banner is catching up and may take a moment.";
pub(crate) const ALREADY_PINNED: &str = "That message is already pinned.";

/// Whether the current person may pin or unpin in this conversation.
pub fn can_pin_in(state: &UiState, conversation_id: &ConversationId) -> bool {
    let kind = state
        .workspace
        .channels
        .iter()
        .chain(state.workspace.direct_messages.iter())
        .find(|summary| &summary.id == conversation_id)
        .map(|summary| summary.kind.clone());
    match kind {
        Some(ConversationKind::DirectMessage | ConversationKind::GroupDirectMessage) => true,
        Some(ConversationKind::Channel) => {
            let me = current_user_id(state);
            state
                .backend
                .conversation_team_ids
                .get(conversation_id)
                .and_then(|team_id| state.backend.team_roles.get(team_id))
                .and_then(|roles| {
                    roles.get(&me).or_else(|| {
                        roles
                            .iter()
                            .find(|(user_id, _)| user_id.0.eq_ignore_ascii_case(&me.0))
                            .map(|(_, role)| role)
                    })
                })
                .is_some_and(|role| role.can_pin_messages())
        }
        // Not a conversation the person is in (a preview, or not loaded yet).
        None => false,
    }
}

/// The conversation's pinned message, as last read from Keybase.
fn pinned_now<'a>(state: &'a UiState, conversation_id: &ConversationId) -> Option<&'a MessageId> {
    state
        .backend
        .conversation_pins
        .get(conversation_id)
        .and_then(|pinned| pinned.items.first())
        .and_then(|item| item.message_id())
}

pub(super) fn pin_message(
    state: &mut UiState,
    conversation_id: ConversationId,
    message_id: MessageId,
) -> ReducerOutput {
    if !can_pin_in(state, &conversation_id) {
        state.notifications.toasts.push(PIN_REFUSED.to_string());
        return ReducerOutput::default();
    }
    if pinned_now(state, &conversation_id) == Some(&message_id) {
        state.notifications.toasts.push(ALREADY_PINNED.to_string());
        return ReducerOutput::default();
    }
    ReducerOutput {
        effects: vec![Effect::Backend(BackendCommand::PinMessage {
            op_id: next_op_id(state, "pin"),
            conversation_id,
            message_id,
        })],
    }
}

/// The pin or unpin went through but the banner couldn't be re-read: say so,
/// and reload the conversation, which reads the banner again.
pub(super) fn refresh_failed(
    state: &mut UiState,
    conversation_id: ConversationId,
    unpinned: bool,
) -> ReducerOutput {
    state.notifications.toasts.push(
        if unpinned {
            UNPINNED_BANNER_STALE
        } else {
            PINNED_BANNER_STALE
        }
        .to_string(),
    );
    ReducerOutput {
        effects: vec![Effect::Backend(BackendCommand::LoadConversation {
            conversation_id,
        })],
    }
}

pub(super) fn unpin_message(
    state: &mut UiState,
    conversation_id: ConversationId,
    message_id: MessageId,
) -> ReducerOutput {
    if !can_pin_in(state, &conversation_id) {
        state.notifications.toasts.push(PIN_REFUSED.to_string());
        return ReducerOutput::default();
    }
    // Keybase unpins whatever is pinned now: refuse if that is no longer the
    // message the person chose.
    if pinned_now(state, &conversation_id) != Some(&message_id) {
        state
            .notifications
            .toasts
            .push(NO_LONGER_PINNED.to_string());
        return ReducerOutput::default();
    }
    ReducerOutput {
        effects: vec![Effect::Backend(BackendCommand::UnpinMessage {
            op_id: next_op_id(state, "unpin"),
            conversation_id,
        })],
    }
}

#[cfg(test)]
mod tests {
    use super::super::reduce;
    use super::*;
    use crate::domain::backend::{AccountId, BackendCapabilities, BackendId};
    use crate::domain::conversation::ConversationSummary;
    use crate::domain::ids::UserId;
    use crate::state::{
        UiAction,
        event::{AppEvent, BackendEvent, TeamRoleKind},
        state::{AccountState, ConnectionState},
    };
    use std::collections::HashMap;

    const ME: &str = "you_demo";

    fn summary(id: &str, kind: ConversationKind) -> ConversationSummary {
        ConversationSummary {
            id: ConversationId::new(id),
            title: id.to_string(),
            kind,
            topic: String::new(),
            group: None,
            unread_count: 0,
            mention_count: 0,
            muted: false,
            last_activity_ms: 0,
            last_message: None,
        }
    }

    /// A team channel where the current person holds `role` (or none), and a DM.
    fn state_with(role: Option<TeamRoleKind>) -> UiState {
        let mut state = UiState::default();
        let account = AccountId::new("account");
        state.backend.accounts.insert(
            account.clone(),
            AccountState {
                account_id: account,
                backend_id: BackendId::new("keybase"),
                display_name: ME.into(),
                avatar: None,
                connection_state: ConnectionState::Connected,
                capabilities: BackendCapabilities::keybase_defaults(),
            },
        );
        state
            .workspace
            .channels
            .push(summary("team.general", ConversationKind::Channel));
        state
            .workspace
            .direct_messages
            .push(summary("dm.sam", ConversationKind::DirectMessage));
        state
            .workspace
            .direct_messages
            .push(summary("gdm.sam-lee", ConversationKind::GroupDirectMessage));
        state
            .backend
            .conversation_team_ids
            .insert(ConversationId::new("team.general"), "team".to_string());
        let mut roles = HashMap::new();
        if let Some(role) = role {
            roles.insert(UserId::new(ME), role);
        }
        roles.insert(UserId::new("owner_demo"), TeamRoleKind::Owner);
        state.backend.team_roles.insert("team".to_string(), roles);
        for conversation in ["team.general", "dm.sam", "team.preview-only"] {
            set_pinned(&mut state, conversation, "42");
        }
        state
    }

    fn set_pinned(state: &mut UiState, conversation: &str, message: &str) {
        use crate::domain::pins::{PinnedItem, PinnedState, PinnedTarget};
        state.backend.conversation_pins.insert(
            ConversationId::new(conversation),
            PinnedState {
                items: vec![PinnedItem {
                    id: format!("pin-{message}"),
                    target: PinnedTarget::Message {
                        message_id: MessageId::new(message),
                    },
                    pinned_by: None,
                    pinned_at_ms: None,
                    preview: None,
                }],
            },
        );
    }

    fn pin(state: &mut UiState, conversation: &str) -> ReducerOutput {
        reduce(
            state,
            AppEvent::Ui(UiAction::PinMessage {
                conversation_id: ConversationId::new(conversation),
                // 42 is pinned in the fixture; this pins another message.
                message_id: MessageId::new("43"),
            }),
        )
    }

    #[test]
    fn pinning_the_message_already_pinned_sends_nothing_and_says_so() {
        let mut state = state_with(Some(TeamRoleKind::Member));
        let output = reduce(
            &mut state,
            AppEvent::Ui(UiAction::PinMessage {
                conversation_id: ConversationId::new("team.general"),
                message_id: MessageId::new("42"),
            }),
        );
        assert!(output.effects.is_empty());
        assert_eq!(state.notifications.toasts, vec![ALREADY_PINNED.to_string()]);
    }

    #[test]
    fn a_stale_banner_after_a_pin_is_said_and_reloaded() {
        let mut state = state_with(Some(TeamRoleKind::Member));
        for unpinned in [false, true] {
            let output = reduce(
                &mut state,
                AppEvent::Backend(BackendEvent::PinRefreshFailed {
                    conversation_id: ConversationId::new("team.general"),
                    unpinned,
                }),
            );
            assert!(matches!(
                output.effects.as_slice(),
                [Effect::Backend(BackendCommand::LoadConversation { conversation_id })]
                    if conversation_id.0 == "team.general"
            ));
        }
        assert_eq!(
            state.notifications.toasts,
            vec![
                PINNED_BANNER_STALE.to_string(),
                UNPINNED_BANNER_STALE.to_string()
            ]
        );
    }

    fn unpin(state: &mut UiState, conversation: &str) -> ReducerOutput {
        reduce(
            state,
            AppEvent::Ui(UiAction::UnpinMessage {
                conversation_id: ConversationId::new(conversation),
                message_id: MessageId::new("42"),
            }),
        )
    }

    #[test]
    fn unpin_is_refused_once_another_message_is_pinned() {
        let mut state = state_with(Some(TeamRoleKind::Admin));
        set_pinned(&mut state, "team.general", "77");
        assert!(unpin(&mut state, "team.general").effects.is_empty());
        state.backend.conversation_pins.clear();
        assert!(unpin(&mut state, "team.general").effects.is_empty());
        assert_eq!(
            state.notifications.toasts,
            vec![NO_LONGER_PINNED.to_string(), NO_LONGER_PINNED.to_string()]
        );
    }

    fn sends_pin(output: &ReducerOutput) -> bool {
        matches!(
            output.effects.as_slice(),
            [Effect::Backend(BackendCommand::PinMessage { message_id, .. })] if message_id.0 == "43"
        )
    }

    fn sends_unpin(output: &ReducerOutput) -> bool {
        matches!(
            output.effects.as_slice(),
            [Effect::Backend(BackendCommand::UnpinMessage { .. })]
        )
    }

    #[test]
    fn writers_admins_and_owners_may_pin_in_a_team() {
        for role in [
            TeamRoleKind::Member,
            TeamRoleKind::Admin,
            TeamRoleKind::Owner,
        ] {
            let mut state = state_with(Some(role));
            assert!(can_pin_in(&state, &ConversationId::new("team.general")));
            assert!(sends_pin(&pin(&mut state, "team.general")), "{role:?}");
            assert!(sends_unpin(&unpin(&mut state, "team.general")), "{role:?}");
            assert!(state.notifications.toasts.is_empty());
        }
    }

    #[test]
    fn anyone_in_a_direct_or_group_message_may_pin() {
        let mut state = state_with(None);
        assert!(sends_pin(&pin(&mut state, "dm.sam")));
        assert!(sends_pin(&pin(&mut state, "gdm.sam-lee")));
        assert!(sends_unpin(&unpin(&mut state, "dm.sam")));
    }

    #[test]
    fn readers_bots_and_unknown_roles_are_refused_and_told() {
        for role in [
            Some(TeamRoleKind::Reader),
            Some(TeamRoleKind::Bot),
            Some(TeamRoleKind::RestrictedBot),
            None,
        ] {
            let mut state = state_with(role);
            assert!(!can_pin_in(&state, &ConversationId::new("team.general")));
            assert!(
                pin(&mut state, "team.general").effects.is_empty(),
                "{role:?}"
            );
            assert!(
                unpin(&mut state, "team.general").effects.is_empty(),
                "{role:?}"
            );
            assert_eq!(
                state.notifications.toasts,
                vec![PIN_REFUSED.to_string(), PIN_REFUSED.to_string()]
            );
        }
    }

    #[test]
    fn a_conversation_the_person_is_not_in_is_refused() {
        let mut state = state_with(Some(TeamRoleKind::Owner));
        assert!(pin(&mut state, "team.preview-only").effects.is_empty());
        assert!(unpin(&mut state, "team.preview-only").effects.is_empty());
    }

    #[test]
    fn a_failed_pin_or_unpin_is_shown_never_silent() {
        let mut state = state_with(Some(TeamRoleKind::Member));
        let pin_op = next_op_id(&mut state, "pin");
        let unpin_op = next_op_id(&mut state, "unpin");
        reduce(
            &mut state,
            AppEvent::Backend(BackendEvent::CommandFailed {
                command: Box::new(BackendCommand::PinMessage {
                    op_id: pin_op,
                    conversation_id: ConversationId::new("team.general"),
                    message_id: MessageId::new("42"),
                }),
                error: "permission denied".into(),
            }),
        );
        reduce(
            &mut state,
            AppEvent::Backend(BackendEvent::CommandFailed {
                command: Box::new(BackendCommand::UnpinMessage {
                    op_id: unpin_op,
                    conversation_id: ConversationId::new("team.general"),
                }),
                error: "permission denied".into(),
            }),
        );
        assert_eq!(
            state.notifications.toasts,
            vec![PIN_FAILED.to_string(), UNPIN_FAILED.to_string()]
        );
    }
}

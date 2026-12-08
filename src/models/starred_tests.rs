//! KB-S2: starring conversations. Made-up conversations only.
use super::{
    AppModels,
    recent_sidebar::build_recent_rows,
    settings_model::{SettingsModel, SidebarMode},
    sidebar_model::{CONVERSATIONS_SECTION_ID, SidebarSection, UnreadJump},
};
use crate::{
    domain::{
        conversation::{
            ConversationGroup, ConversationKind, ConversationSummary, ConversationTeamType,
        },
        ids::{ConversationId, SidebarSectionId, UserId},
        route::Route,
    },
    services::settings_store::{parse_settings, serialize_settings},
};
use std::collections::HashMap;

fn channel(id: &str, team: &str, time: i64) -> ConversationSummary {
    ConversationSummary {
        id: ConversationId::new(id),
        title: id.into(),
        kind: ConversationKind::Channel,
        topic: String::new(),
        group: Some(ConversationGroup {
            id: team.into(),
            display_name: team.into(),
            team_type: ConversationTeamType::Complex,
        }),
        unread_count: 0,
        mention_count: 0,
        muted: false,
        last_activity_ms: time,
        last_message: None,
    }
}

fn direct(id: &str, time: i64) -> ConversationSummary {
    ConversationSummary {
        kind: ConversationKind::DirectMessage,
        group: None,
        ..channel(id, "unused", time)
    }
}

/// Signed in as "alice" with, newest first: dm_sam (50), ops (40),
/// design (30), general (20), dm_lee (10). Teams: lighthouse holds design
/// and general; harbor holds ops.
fn models() -> AppModels {
    let mut models = AppModels::empty_with_settings(SettingsModel::default());
    models.app.current_user_id = Some(UserId::new("alice"));
    models.restore_sidebar_mode();
    set_inbox(
        &mut models,
        vec![
            channel("general", "lighthouse", 20),
            channel("design", "lighthouse", 30),
            channel("ops", "harbor", 40),
        ],
        vec![direct("dm_sam", 50), direct("dm_lee", 10)],
    );
    models
}

/// Replaces the inbox, as a sync does: Recent's rows and Grouped's sections.
fn set_inbox(
    models: &mut AppModels,
    channels: Vec<ConversationSummary>,
    direct_messages: Vec<ConversationSummary>,
) {
    let rows = build_recent_rows(
        &channels,
        &direct_messages,
        &[],
        &models.app.active_workspace_id,
        &HashMap::new(),
        &HashMap::new(),
    );
    let section = |id: &str, team: Option<&str>| SidebarSection {
        id: SidebarSectionId::new(id),
        title: id.into(),
        rows: rows
            .iter()
            .filter(|recent| match team {
                Some(team) => {
                    recent.is_channel && recent.row.team.as_ref().is_some_and(|t| t.id == team)
                }
                None => !recent.is_channel,
            })
            .map(|recent| recent.row.clone())
            .collect(),
        collapsed: false,
    };
    let sections = vec![
        section(CONVERSATIONS_SECTION_ID, None),
        section("group_harbor", Some("harbor")),
        section("group_lighthouse", Some("lighthouse")),
    ]
    .into_iter()
    .filter(|section| !section.rows.is_empty())
    .collect();
    models.sidebar.sections = sections;
    models.sidebar.recent_rows = rows;
    models.workspace.channels = channels;
    models.workspace.direct_messages = direct_messages;
}

fn route(models: &AppModels, id: &str) -> Route {
    models
        .sidebar
        .recent_rows
        .iter()
        .map(|recent| recent.row.route.clone())
        .find(|route| route.conversation_key() == Some(id))
        .unwrap_or_else(|| panic!("{id} is not in the list"))
}

fn starred(models: &AppModels) -> Vec<String> {
    let current = &models.navigation.current;
    models
        .sidebar
        .visible_starred_rows(current)
        .map(|recent| recent.row.label.clone())
        .collect()
}

fn recent(models: &AppModels) -> Vec<String> {
    let current = &models.navigation.current;
    models
        .sidebar
        .visible_recent_rows(current)
        .map(|recent| recent.row.label.clone())
        .collect()
}

fn listed(models: &AppModels) -> Vec<String> {
    let current = &models.navigation.current;
    models
        .sidebar
        .listed_rows(current)
        .into_iter()
        .map(|row| row.label.clone())
        .collect()
}

#[test]
fn nothing_starred_means_no_starred_section_and_the_list_as_before() {
    let models = models();
    assert!(starred(&models).is_empty());
    assert_eq!(
        recent(&models),
        ["dm_sam", "ops", "design", "general", "dm_lee"]
    );
    assert_eq!(listed(&models), recent(&models));
}

#[test]
fn starring_moves_a_conversation_to_the_top_and_unstarring_puts_it_back() {
    let mut models = models();
    let general = route(&models, "general");
    assert_eq!(models.toggle_star(&general), Some(true));
    assert!(models.sidebar.is_starred(&general));
    assert_eq!(starred(&models), ["general"]);
    assert_eq!(recent(&models), ["dm_sam", "ops", "design", "dm_lee"]);
    assert_eq!(
        listed(&models),
        ["general", "dm_sam", "ops", "design", "dm_lee"]
    );

    assert_eq!(models.toggle_star(&general), Some(false));
    assert!(!models.sidebar.is_starred(&general));
    assert!(starred(&models).is_empty());
    assert_eq!(
        recent(&models),
        ["dm_sam", "ops", "design", "general", "dm_lee"]
    );
    // Nothing is left behind in the saved settings.
    assert!(models.settings.starred_conversations.is_empty());
}

#[test]
fn direct_messages_star_too_but_pages_never_do() {
    let mut models = models();
    let lee = route(&models, "dm_lee");
    assert_eq!(models.toggle_star(&lee), Some(true));
    assert_eq!(starred(&models), ["dm_lee"]);
    for page in [
        Route::Preferences,
        Route::Threads {
            workspace_id: models.app.active_workspace_id.clone(),
        },
        Route::WorkspaceHome {
            workspace_id: models.app.active_workspace_id.clone(),
        },
    ] {
        assert_eq!(models.toggle_star(&page), None);
        assert!(!models.set_starred(&page, true));
        assert!(!models.sidebar.is_starred(&page));
    }
    assert_eq!(starred(&models), ["dm_lee"]);
}

#[test]
fn starred_conversations_are_ordered_by_newest_activity_and_follow_it() {
    let mut models = models();
    // Starred in this order; listed newest first, not in starring order.
    for id in ["dm_lee", "general", "ops"] {
        let route = route(&models, id);
        models.toggle_star(&route);
    }
    assert_eq!(starred(&models), ["ops", "general", "dm_lee"]);

    // A new message in dm_lee moves it to the top of Starred.
    set_inbox(
        &mut models,
        vec![
            channel("general", "lighthouse", 20),
            channel("design", "lighthouse", 30),
            channel("ops", "harbor", 40),
        ],
        vec![direct("dm_sam", 50), direct("dm_lee", 60)],
    );
    assert_eq!(starred(&models), ["dm_lee", "ops", "general"]);

    // The same order in Grouped mode.
    models.set_sidebar_mode(SidebarMode::Grouped);
    assert_eq!(starred(&models), ["dm_lee", "ops", "general"]);
}

#[test]
fn grouped_mode_lists_starred_first_and_drops_a_team_whose_channels_are_all_starred() {
    let mut models = models();
    models.set_sidebar_mode(SidebarMode::Grouped);
    for id in ["ops", "design", "dm_sam"] {
        let route = route(&models, id);
        models.toggle_star(&route);
    }
    assert_eq!(starred(&models), ["dm_sam", "ops", "design"]);
    let current = models.navigation.current.clone();
    let listing = models.sidebar.grouped_listing(&current);
    let titles = listing
        .teams
        .iter()
        .map(|(section, rows)| {
            (
                section.title.as_str(),
                rows.iter()
                    .map(|row| row.label.as_str())
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Vec<_>>();
    // harbor's only channel is starred, so harbor's header goes too.
    assert_eq!(titles, [("group_lighthouse", vec!["general"])]);
    let (_, conversations) = listing.conversations.as_ref().unwrap();
    assert_eq!(
        conversations
            .iter()
            .map(|row| row.label.as_str())
            .collect::<Vec<_>>(),
        ["dm_lee"]
    );
    assert_eq!(
        listed(&models),
        ["dm_sam", "ops", "design", "dm_lee", "general"]
    );
    // Starring every direct message leaves out the Conversations pane.
    let lee = route(&models, "dm_lee");
    models.toggle_star(&lee);
    assert!(
        models
            .sidebar
            .grouped_listing(&current)
            .conversations
            .is_none()
    );
}

#[test]
fn keyboard_movement_and_unread_jumps_go_through_starred_first() {
    let mut models = models();
    let mut channels = vec![
        channel("general", "lighthouse", 20),
        channel("design", "lighthouse", 30),
        channel("ops", "harbor", 40),
    ];
    channels[0].unread_count = 2; // general: starred, unread
    channels[2].unread_count = 1; // ops: not starred, unread
    set_inbox(
        &mut models,
        channels,
        vec![direct("dm_sam", 50), direct("dm_lee", 10)],
    );
    let general = route(&models, "general");
    models.toggle_star(&general);
    assert_eq!(
        models.visible_sidebar_routes()[0],
        general,
        "Starred is the top of the list for keyboard movement"
    );
    let elsewhere = Route::Preferences;
    assert_eq!(
        models
            .sidebar
            .unread_jump_target(&elsewhere, UnreadJump::Next),
        Some(general.clone())
    );
    assert_eq!(
        models
            .sidebar
            .unread_jump_target(&general, UnreadJump::Next),
        Some(route(&models, "ops"))
    );
}

#[test]
fn unread_only_and_the_text_filter_apply_to_starred_and_can_hide_the_section() {
    let mut models = models();
    for id in ["general", "design"] {
        let route = route(&models, id);
        models.toggle_star(&route);
    }
    models.sidebar.filter = "desi".into();
    assert_eq!(starred(&models), ["design"]);
    models.sidebar.filter = "nothing-matches".into();
    assert!(starred(&models).is_empty(), "the section is not drawn");
    models.sidebar.filter.clear();

    // Both starred conversations are read: "Show unread only" hides them,
    // and with them the Starred section, unless one is open.
    models.set_sidebar_unread_only(true);
    assert!(starred(&models).is_empty());
    models.navigation.current = route(&models, "design");
    assert_eq!(starred(&models), ["design"]);
}

#[test]
fn a_starred_conversation_that_was_left_or_deleted_drops_out_of_starred() {
    let mut models = models();
    for id in ["general", "design"] {
        let route = route(&models, id);
        models.toggle_star(&route);
    }
    // design disappears from the inbox (left on another device, or deleted).
    set_inbox(
        &mut models,
        vec![
            channel("general", "lighthouse", 20),
            channel("ops", "harbor", 40),
        ],
        vec![direct("dm_sam", 50), direct("dm_lee", 10)],
    );
    assert_eq!(starred(&models), ["general"]);
    assert!(!listed(&models).contains(&"design".to_string()));

    // general goes too: nothing starred is left to list, so no section.
    set_inbox(
        &mut models,
        vec![channel("ops", "harbor", 40)],
        vec![direct("dm_sam", 50)],
    );
    assert!(starred(&models).is_empty());
    assert_eq!(recent(&models), ["dm_sam", "ops"]);
    models.set_sidebar_mode(SidebarMode::Grouped);
    assert!(starred(&models).is_empty());
}

#[test]
fn leaving_a_channel_here_unstars_it_so_rejoining_does_not_bring_it_back() {
    let mut models = models();
    let design = route(&models, "design");
    let lee = route(&models, "dm_lee");
    models.toggle_star(&design);
    models.toggle_star(&lee);
    assert!(models.unstar_conversation(&ConversationId::new("design")));
    assert!(!models.sidebar.is_starred(&design));
    assert_eq!(starred(&models), ["dm_lee"]);
    // Leaving one that was not starred changes nothing.
    assert!(!models.unstar_conversation(&ConversationId::new("ops")));
    assert_eq!(starred(&models), ["dm_lee"]);
    // Direct messages are matched too, and the account's entry goes once empty.
    assert!(models.unstar_conversation(&ConversationId::new("dm_lee")));
    assert!(starred(&models).is_empty());
    assert!(models.settings.starred_conversations.is_empty());
}

#[test]
fn stars_belong_to_the_account_and_survive_a_relaunch() {
    let mut models = models();
    let general = route(&models, "general");
    models.toggle_star(&general);

    // Another account on the same Mac sees none of alice's stars.
    models.app.current_user_id = Some(UserId::new("bob"));
    models.restore_sidebar_mode();
    assert!(starred(&models).is_empty());
    let ops = route(&models, "ops");
    models.toggle_star(&ops);
    assert_eq!(starred(&models), ["ops"]);

    // Back to alice (case does not matter): hers are back, bob's are not.
    models.app.current_user_id = Some(UserId::new("ALICE"));
    models.restore_sidebar_mode();
    assert_eq!(starred(&models), ["general"]);

    // Saved to this Mac's settings file and read back at the next launch.
    let saved = serialize_settings(&models.settings);
    let mut relaunched = AppModels::empty_with_settings(parse_settings(&saved));
    relaunched.app.current_user_id = Some(UserId::new("alice"));
    relaunched.restore_sidebar_mode();
    let inbox = (
        models.workspace.channels.clone(),
        models.workspace.direct_messages.clone(),
    );
    set_inbox(&mut relaunched, inbox.0, inbox.1);
    assert_eq!(starred(&relaunched), ["general"]);
}

#[test]
fn the_saved_key_matches_the_list_so_unstarring_by_id_finds_it() {
    let mut models = models();
    let general = route(&models, "general");
    let lee = route(&models, "dm_lee");
    models.toggle_star(&general);
    models.toggle_star(&lee);
    let saved = models.settings.starred_conversations["ws_primary:alice"]
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(saved, [general.label(), lee.label()]);
    assert_eq!(saved, ["channel:general", "dm:dm_lee"]);
}

#[test]
fn the_command_palette_offers_star_or_unstar_only_on_a_conversation() {
    let mut models = models();
    let general = route(&models, "general");
    models.navigation.current = general.clone();
    models.toggle_command_palette();
    assert_eq!(models.overlay.command_palette_starred, Some(false));
    models.toggle_command_palette();
    models.toggle_star(&general);
    models.toggle_command_palette();
    assert_eq!(models.overlay.command_palette_starred, Some(true));
    models.toggle_command_palette();
    models.navigation.current = Route::Preferences;
    models.toggle_command_palette();
    assert_eq!(models.overlay.command_palette_starred, None);
}

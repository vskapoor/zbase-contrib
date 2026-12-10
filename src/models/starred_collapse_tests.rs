//! Starred as one list under one header that opens and closes like the
//! list's other section headers (owner, 10 December 2026: "I just wanted it
//! to be a third group to Chats and Teams", then "proceed").
//! Made-up conversations only.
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
        ids::{ConversationId, SidebarSectionId, UserId, WorkspaceId},
        route::Route,
    },
    services::settings_store::{parse_settings, serialize_settings},
};
use std::collections::HashMap;

fn channel(id: &str, team: &str, time: i64, unread: u32) -> ConversationSummary {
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
        unread_count: unread,
        mention_count: 0,
        muted: false,
        last_activity_ms: time,
        last_message: None,
    }
}

fn direct(id: &str, time: i64, unread: u32) -> ConversationSummary {
    ConversationSummary {
        kind: ConversationKind::DirectMessage,
        group: None,
        ..channel(id, "unused", time, unread)
    }
}

/// Signed in as "alice". Newest first: dm_sam (60), ops (50, harbor),
/// design (40, lighthouse), dm_lee (30, unread), general (20, lighthouse,
/// unread), deploys (10, harbor). Sections as Group by Team builds them.
fn models() -> AppModels {
    let mut models = AppModels::empty_with_settings(SettingsModel::default());
    models.app.current_user_id = Some(UserId::new("alice"));
    models.restore_sidebar_mode();
    set_inbox(&mut models);
    models
}

fn set_inbox(models: &mut AppModels) {
    let channels = vec![
        channel("ops", "harbor", 50, 0),
        channel("design", "lighthouse", 40, 0),
        channel("general", "lighthouse", 20, 2),
        channel("deploys", "harbor", 10, 0),
    ];
    let direct_messages = vec![direct("dm_sam", 60, 0), direct("dm_lee", 30, 1)];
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
    models.sidebar.sections = vec![
        section(CONVERSATIONS_SECTION_ID, None),
        section("group_harbor", Some("harbor")),
        section("group_lighthouse", Some("lighthouse")),
    ];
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

/// alice has starred general, dm_sam, ops, design and dm_lee.
fn starred_models() -> AppModels {
    let mut models = models();
    for id in ["general", "dm_sam", "ops", "design", "dm_lee"] {
        let route = route(&models, id);
        assert!(models.set_starred(&route, true));
    }
    models
}

/// The Starred section as drawn: whether closed, and its rows by name.
/// `None` when the section is not drawn.
fn drawn(models: &AppModels) -> Option<(bool, Vec<String>)> {
    let rows = models
        .sidebar
        .starred_section_rows(&models.navigation.current)?
        .iter()
        .map(|recent| recent.row.label.clone())
        .collect();
    Some((models.sidebar.starred_collapsed, rows))
}

fn listed(models: &AppModels) -> Vec<String> {
    models
        .sidebar
        .listed_rows(&models.navigation.current)
        .into_iter()
        .map(|row| row.label.clone())
        .collect()
}

const ALL_STARRED: [&str; 5] = ["dm_sam", "ops", "design", "dm_lee", "general"];

#[test]
fn open_starred_is_one_list_newest_first_in_both_modes() {
    let mut models = starred_models();
    for mode in [SidebarMode::Recent, SidebarMode::Grouped] {
        models.set_sidebar_mode(mode);
        assert_eq!(
            drawn(&models),
            Some((false, ALL_STARRED.map(String::from).to_vec())),
            "{mode:?}"
        );
        assert_eq!(listed(&models)[..5], ALL_STARRED, "{mode:?}");
        assert_eq!(listed(&models)[5..], ["deploys"], "{mode:?}");
    }
}

#[test]
fn closed_starred_keeps_its_unread_rows_and_the_open_one_in_both_modes() {
    let mut models = starred_models();
    models.navigation.current = route(&models, "ops");
    models.toggle_starred();
    for mode in [SidebarMode::Recent, SidebarMode::Grouped] {
        models.set_sidebar_mode(mode);
        assert_eq!(
            drawn(&models),
            Some((true, vec!["ops".into(), "dm_lee".into(), "general".into()])),
            "{mode:?}"
        );
        // Keyboard movement walks only what is drawn; the rest is unchanged.
        assert_eq!(
            listed(&models)[..3],
            ["ops", "dm_lee", "general"],
            "{mode:?}"
        );
        assert_eq!(listed(&models)[3..], ["deploys"], "{mode:?}");
        // The unread jump still reaches unread starred conversations.
        assert_eq!(
            models
                .sidebar
                .unread_jump_target(&route(&models, "ops"), UnreadJump::Next),
            Some(route(&models, "dm_lee")),
            "{mode:?}"
        );
    }
    // Opened again: every starred row back.
    models.toggle_starred();
    assert_eq!(drawn(&models).unwrap().1, ALL_STARRED);
}

#[test]
fn closed_starred_with_nothing_unread_or_open_keeps_just_its_header() {
    let mut models = models();
    let design = route(&models, "design");
    models.set_starred(&design, true);
    models.toggle_starred();
    assert_eq!(drawn(&models), Some((true, vec![])));
    assert!(!listed(&models).contains(&"design".to_string()));
}

#[test]
fn nothing_starred_draws_no_section_open_or_closed() {
    let mut models = models();
    for mode in [SidebarMode::Recent, SidebarMode::Grouped] {
        models.set_sidebar_mode(mode);
        assert!(drawn(&models).is_none(), "{mode:?}");
        models.toggle_starred();
        assert!(drawn(&models).is_none(), "{mode:?}");
        models.toggle_starred();
    }
}

#[test]
fn unread_only_still_applies_to_starred_open_or_closed() {
    let mut models = starred_models();
    models.set_sidebar_unread_only(true);
    assert_eq!(
        drawn(&models),
        Some((false, vec!["dm_lee".into(), "general".into()]))
    );
    models.toggle_starred();
    assert_eq!(
        drawn(&models),
        Some((true, vec!["dm_lee".into(), "general".into()]))
    );
    assert_eq!(listed(&models), ["dm_lee", "general"]);
}

#[test]
fn a_search_in_recent_lists_starred_matches_even_when_starred_is_closed() {
    let mut models = starred_models();
    models.set_sidebar_mode(SidebarMode::Recent);
    models.toggle_starred();
    // "design" is read and not open: hidden while Starred is closed.
    assert!(!drawn(&models).unwrap().1.contains(&"design".to_string()));
    models.sidebar.filter = "desi".into();
    assert_eq!(drawn(&models), Some((true, vec!["design".into()])));
    assert_eq!(listed(&models), ["design"]);
    models.sidebar.filter.clear();
    assert!(!drawn(&models).unwrap().1.contains(&"design".to_string()));
}

#[test]
fn closed_starred_is_remembered_after_a_relaunch_and_kept_by_section_clicks() {
    let mut models = starred_models();
    models.toggle_starred();
    // Closing a team section below keeps Starred closed.
    models.toggle_sidebar_section(&SidebarSectionId::new("group_harbor"));
    models.record_collapsed_sections();
    let saved = serialize_settings(&models.settings);

    let mut relaunched = AppModels::empty_with_settings(parse_settings(&saved));
    relaunched.app.current_user_id = Some(UserId::new("alice"));
    relaunched.restore_sidebar_mode();
    set_inbox(&mut relaunched);
    relaunched.apply_saved_sidebar_order();
    assert!(drawn(&relaunched).unwrap().0, "Starred stays closed");
    assert!(relaunched.sidebar.sections[1].collapsed, "harbor too");
    // Starred's key never closes a section of the list below.
    assert!(!relaunched.sidebar.sections[0].collapsed);
    assert!(!relaunched.sidebar.sections[2].collapsed);
}

#[test]
fn another_workspace_keeps_its_own_open_and_closed_state() {
    let mut models = starred_models();
    models.toggle_starred();
    models.app.active_workspace_id = WorkspaceId::new("ws_other");
    models.restore_sidebar_mode();
    assert!(!models.sidebar.starred_collapsed);
}

#[test]
fn a_starred_click_never_rewrites_the_saved_closed_sections() {
    let mut models = starred_models();
    let workspace = models.app.active_workspace_id.0.clone();
    // Saved earlier: harbor closed. The list's sections aren't loaded yet.
    models
        .settings
        .sidebar_collapsed_sections
        .insert(workspace.clone(), ["group_harbor".to_string()].into());
    models.sidebar.sections.clear();
    let before = models.settings.sidebar_collapsed_sections.clone();
    models.toggle_starred();
    assert_eq!(models.settings.sidebar_collapsed_sections, before);
    assert!(models.settings.starred_collapsed.contains(&workspace));
    models.toggle_starred();
    assert_eq!(models.settings.sidebar_collapsed_sections, before);
    assert!(models.settings.starred_collapsed.is_empty());
}

#[test]
fn reopening_every_team_section_is_remembered_with_starred_open_or_closed() {
    for starred_closed in [false, true] {
        let mut models = starred_models();
        if starred_closed {
            models.toggle_starred();
        }
        // harbor is read, so it starts closed; the person opens it.
        models.sidebar.sections[1].collapsed = true;
        models.toggle_sidebar_section(&SidebarSectionId::new("group_harbor"));
        models.record_collapsed_sections();
        // The list is rebuilt with harbor at its default (closed) again.
        models.sidebar.sections[1].collapsed = true;
        models.apply_saved_sidebar_order();
        assert!(
            !models.sidebar.sections[1].collapsed,
            "Starred closed: {starred_closed}"
        );
    }
}

#[test]
fn a_starred_click_leaves_the_team_sections_opening_by_their_own_default() {
    let mut models = starred_models();
    // As built: harbor read (closed), lighthouse unread (open); nothing saved.
    models.sidebar.sections[1].collapsed = true;
    models.toggle_starred();
    // lighthouse is read now: its default closes it, the Starred click
    // having saved nothing about it.
    models.sidebar.sections[2].collapsed = true;
    models.apply_saved_sidebar_order();
    assert!(models.sidebar.sections[1].collapsed);
    assert!(models.sidebar.sections[2].collapsed);
    // Once a team header is clicked, the saved state applies as before.
    models.toggle_sidebar_section(&SidebarSectionId::new("group_harbor"));
    models.record_collapsed_sections();
    models.apply_saved_sidebar_order();
    assert!(!models.sidebar.sections[1].collapsed);
    assert!(models.sidebar.sections[2].collapsed);
}

#[test]
fn starred_keys_an_earlier_test_build_saved_neither_close_nor_freeze_sections() {
    let workspace = starred_models().app.active_workspace_id.0;
    let open = |file: &str| {
        let mut models = AppModels::empty_with_settings(parse_settings(file));
        models.app.current_user_id = Some(UserId::new("alice"));
        models.restore_sidebar_mode();
        set_inbox(&mut models);
        // As built: harbor read (closed), the rest open.
        models.sidebar.sections[1].collapsed = true;
        models.apply_saved_sidebar_order();
        models
    };
    // Only Starred's keys: Starred stays closed, the sections keep their
    // own default, and the file no longer holds them once saved.
    let models = open(&format!(
        "sidebar_collapsed.{workspace}=starred,starred:dms,starred:group_harbor\n"
    ));
    assert!(models.sidebar.starred_collapsed);
    let closed = models
        .sidebar
        .sections
        .iter()
        .map(|section| section.collapsed)
        .collect::<Vec<_>>();
    assert_eq!(closed, [false, true, false]);
    let saved = serialize_settings(&models.settings);
    assert!(!saved.contains("starred:"), "{saved}");
    assert!(!saved.contains("sidebar_collapsed."), "{saved}");
    assert!(saved.contains(&format!("starred_collapsed.{workspace}=true\n")));
    // With a section key too: that saved state applies, Starred's keys
    // close nothing.
    let models = open(&format!(
        "sidebar_collapsed.{workspace}=starred:group_harbor,group_lighthouse\n"
    ));
    assert!(!models.sidebar.starred_collapsed);
    let closed = models
        .sidebar
        .sections
        .iter()
        .map(|section| section.collapsed)
        .collect::<Vec<_>>();
    assert_eq!(closed, [false, false, true]);
}

#[test]
fn starred_closed_setting_reads_only_what_it_wrote() {
    let parsed = parse_settings(
        "starred_collapsed.ws:alice=true\n\
         starred_collapsed.ws:bob=false\n\
         starred_collapsed.ws:carol=yes\n\
         starred_collapsed.=true\n",
    );
    assert_eq!(
        parsed.starred_collapsed,
        ["ws:alice".to_string()].into_iter().collect()
    );
    assert_eq!(
        parse_settings(&serialize_settings(&parsed)).starred_collapsed,
        parsed.starred_collapsed
    );
}

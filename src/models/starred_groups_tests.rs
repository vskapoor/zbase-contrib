//! Starred, grouped like the rest of the list: Chats, then each team, each
//! group opening and closing (owner, 10 December 2026: "proceed").
//! Made-up conversations only.
use super::{
    AppModels,
    recent_sidebar::build_recent_rows,
    settings_model::{SettingsModel, SidebarMode},
    sidebar_model::{CONVERSATIONS_SECTION_ID, SidebarSection, UnreadJump},
    starred_listing::{STARRED_COLLAPSE_KEY, StarredItem, starred_group_collapse_key},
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
/// unread), deploys (10, harbor). Sections as Group by Team builds them:
/// Conversations, then harbor, then lighthouse.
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
    let section = |id: &str, title: &str, team: Option<&str>| SidebarSection {
        id: SidebarSectionId::new(id),
        title: title.into(),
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
        section(CONVERSATIONS_SECTION_ID, "Conversations", None),
        section("group_harbor", "harbor", Some("harbor")),
        section("group_lighthouse", "lighthouse", Some("lighthouse")),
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

fn star(models: &mut AppModels, ids: &[&str]) {
    for id in ids {
        let route = route(models, id);
        assert!(models.set_starred(&route, true));
    }
}

/// The Starred section as drawn: group headers as "[title]" (with "▸" when
/// closed) and rows by name, a team's rows marked "(no team)". `None` when
/// the section is not drawn.
fn drawn(models: &AppModels) -> Option<(bool, Vec<String>)> {
    let current = &models.navigation.current;
    let listing = models.sidebar.starred_listing(current)?;
    let items = listing
        .items
        .iter()
        .map(|item| match item {
            StarredItem::Group {
                title, collapsed, ..
            } => format!("[{title}]{}", if *collapsed { "▸" } else { "" }),
            StarredItem::Row { recent, in_team } => format!(
                "{}{}",
                recent.row.label,
                if *in_team { " (no team)" } else { "" }
            ),
        })
        .collect();
    Some((listing.collapsed, items))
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

fn mixed() -> AppModels {
    let mut models = models();
    star(
        &mut models,
        &["general", "dm_sam", "ops", "design", "dm_lee"],
    );
    models
}

#[test]
fn chats_then_each_team_in_group_by_teams_order_in_both_modes() {
    let mut models = mixed();
    for mode in [SidebarMode::Recent, SidebarMode::Grouped] {
        models.set_sidebar_mode(mode);
        assert_eq!(
            drawn(&models),
            Some((
                false,
                vec![
                    "[Chats]".into(),
                    "dm_sam".into(),
                    "dm_lee".into(),
                    "[harbor]".into(),
                    "ops (no team)".into(),
                    "[lighthouse]".into(),
                    "design (no team)".into(),
                    "general (no team)".into(),
                ]
            )),
            "{mode:?}"
        );
        // Keyboard movement follows the rows as drawn, then the rest.
        let listed = listed(&models);
        assert_eq!(
            listed[..5],
            ["dm_sam", "dm_lee", "ops", "design", "general"],
            "{mode:?}"
        );
        assert_eq!(listed[5..], ["deploys"], "{mode:?}");
    }
}

#[test]
fn group_order_follows_the_saved_order_of_team_sections() {
    let mut models = mixed();
    models.sidebar.sections.swap(1, 2);
    let (_, items) = drawn(&models).unwrap();
    let headers = items
        .iter()
        .filter(|item| item.starts_with('['))
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(headers, ["[Chats]", "[lighthouse]", "[harbor]"]);
}

#[test]
fn one_team_only_has_no_chats_group() {
    let mut models = models();
    star(&mut models, &["ops"]);
    assert_eq!(
        drawn(&models),
        Some((false, vec!["[harbor]".into(), "ops (no team)".into()]))
    );
}

#[test]
fn nothing_starred_draws_no_section_in_either_mode() {
    let mut models = models();
    for mode in [SidebarMode::Recent, SidebarMode::Grouped] {
        models.set_sidebar_mode(mode);
        assert!(drawn(&models).is_none(), "{mode:?}");
        // Even with Starred closed.
        models.toggle_starred_group(STARRED_COLLAPSE_KEY);
        assert!(drawn(&models).is_none(), "{mode:?}");
        models.toggle_starred_group(STARRED_COLLAPSE_KEY);
    }
}

#[test]
fn closed_starred_keeps_its_unread_rows_and_the_open_one() {
    let mut models = mixed();
    models.navigation.current = route(&models, "ops");
    models.toggle_starred_group(STARRED_COLLAPSE_KEY);
    // One list, newest first, team names kept (no group headers to say it).
    assert_eq!(
        drawn(&models),
        Some((true, vec!["ops".into(), "dm_lee".into(), "general".into()]))
    );
    assert_eq!(listed(&models)[..3], ["ops", "dm_lee", "general"]);
    // The unread jump still reaches unread starred conversations.
    assert_eq!(
        models
            .sidebar
            .unread_jump_target(&route(&models, "ops"), UnreadJump::Next),
        Some(route(&models, "dm_lee"))
    );
    // Opened again: every group back as it was.
    models.toggle_starred_group(STARRED_COLLAPSE_KEY);
    assert_eq!(drawn(&models).unwrap().1.len(), 8);
}

#[test]
fn a_closed_group_keeps_its_unread_rows_and_the_open_one() {
    let mut models = mixed();
    models.toggle_starred_group(&starred_group_collapse_key("group_lighthouse"));
    assert_eq!(
        drawn(&models).unwrap().1[5..],
        ["[lighthouse]▸", "general (no team)"]
    );
    // design is open: listed too.
    models.navigation.current = route(&models, "design");
    assert_eq!(
        drawn(&models).unwrap().1[5..],
        ["[lighthouse]▸", "design (no team)", "general (no team)"]
    );
    // A closed group with nothing unread or open keeps just its header.
    models.navigation.current = Route::Preferences;
    models.toggle_starred_group(&starred_group_collapse_key("group_harbor"));
    assert_eq!(
        drawn(&models).unwrap().1[3..5],
        ["[harbor]▸", "[lighthouse]▸"]
    );
    assert!(!listed(&models).contains(&"ops".to_string()));
    // Closing Chats keeps dm_lee (unread), not dm_sam.
    models.toggle_starred_group(&starred_group_collapse_key(CONVERSATIONS_SECTION_ID));
    assert_eq!(drawn(&models).unwrap().1[..2], ["[Chats]▸", "dm_lee"]);
}

#[test]
fn unread_only_lists_unread_starred_rows_and_drops_emptied_groups() {
    let mut models = mixed();
    for mode in [SidebarMode::Recent, SidebarMode::Grouped] {
        models.set_sidebar_mode(mode);
        models.set_sidebar_unread_only(true);
        assert_eq!(
            drawn(&models),
            Some((
                false,
                vec![
                    "[Chats]".into(),
                    "dm_lee".into(),
                    "[lighthouse]".into(),
                    "general (no team)".into(),
                ]
            )),
            "{mode:?}"
        );
        assert_eq!(listed(&models), ["dm_lee", "general"], "{mode:?}");
        models.set_sidebar_unread_only(false);
    }
}

#[test]
fn open_and_closed_is_remembered_after_a_relaunch_and_kept_by_section_toggles() {
    let mut models = mixed();
    models.toggle_starred_group(&starred_group_collapse_key("group_harbor"));
    models.toggle_starred_group(STARRED_COLLAPSE_KEY);
    // Closing a team section below Starred keeps Starred's own state.
    let harbor = SidebarSectionId::new("group_harbor");
    models.toggle_sidebar_section(&harbor);
    models.record_collapsed_sections();
    let saved = serialize_settings(&models.settings);

    let mut relaunched = AppModels::empty_with_settings(parse_settings(&saved));
    relaunched.app.current_user_id = Some(UserId::new("alice"));
    relaunched.restore_sidebar_mode();
    set_inbox(&mut relaunched);
    relaunched.apply_saved_sidebar_order();
    assert!(drawn(&relaunched).unwrap().0, "Starred stays closed");
    assert!(relaunched.sidebar.sections[1].collapsed, "harbor too");
    relaunched.toggle_starred_group(STARRED_COLLAPSE_KEY);
    assert!(
        drawn(&relaunched)
            .unwrap()
            .1
            .contains(&"[harbor]▸".to_string())
    );
    // Starred's keys never close a section of the list below.
    assert!(!relaunched.sidebar.sections[0].collapsed && !relaunched.sidebar.sections[2].collapsed);
}

#[test]
fn another_workspace_keeps_its_own_open_and_closed_state() {
    let mut models = mixed();
    models.toggle_starred_group(STARRED_COLLAPSE_KEY);
    models.app.active_workspace_id = crate::domain::ids::WorkspaceId::new("ws_other");
    models.restore_sidebar_mode();
    assert!(models.sidebar.starred_collapsed.is_empty());
}

#[test]
fn only_starred_keys_can_be_toggled_as_starred_groups() {
    let mut models = mixed();
    models.toggle_starred_group("group_harbor");
    models.toggle_starred_group("starredx");
    assert!(models.sidebar.starred_collapsed.is_empty());
    assert!(models.settings.sidebar_collapsed_sections.is_empty());
}

#[test]
fn a_starred_toggle_never_rewrites_the_saved_closed_sections() {
    let mut models = mixed();
    let workspace = models.app.active_workspace_id.0.clone();
    // Saved earlier: harbor closed. The list's sections aren't loaded yet.
    models
        .settings
        .sidebar_collapsed_sections
        .insert(workspace.clone(), ["group_harbor".to_string()].into());
    models.sidebar.sections.clear();
    models.toggle_starred_group(STARRED_COLLAPSE_KEY);
    assert_eq!(
        models.settings.sidebar_collapsed_sections[&workspace],
        ["group_harbor".to_string(), "starred".to_string()].into()
    );
    models.toggle_starred_group(STARRED_COLLAPSE_KEY);
    assert_eq!(
        models.settings.sidebar_collapsed_sections[&workspace],
        ["group_harbor".to_string()].into()
    );
}

#[test]
fn a_starred_click_leaves_the_team_sections_opening_by_their_own_default() {
    let mut models = mixed();
    // As built: harbor read (closed), lighthouse unread (open); nothing saved.
    models.sidebar.sections[1].collapsed = true;
    models.toggle_starred_group(STARRED_COLLAPSE_KEY);
    // lighthouse is read now: the default closes it, the Starred click
    // having saved nothing about it.
    models.sidebar.sections[2].collapsed = true;
    models.apply_saved_sidebar_order();
    assert!(models.sidebar.sections[1].collapsed && models.sidebar.sections[2].collapsed);
    // Once a team header is clicked, the saved state applies as before.
    let harbor = SidebarSectionId::new("group_harbor");
    models.toggle_sidebar_section(&harbor);
    models.record_collapsed_sections();
    models.apply_saved_sidebar_order();
    assert!(!models.sidebar.sections[1].collapsed && models.sidebar.sections[2].collapsed);
}

#[test]
fn a_starred_conversation_no_section_holds_yet_is_listed_under_chats() {
    let mut models = mixed();
    // The sections lag the inbox for a moment: ops is held by none.
    models.sidebar.sections[1].rows.clear();
    let (_, items) = drawn(&models).unwrap();
    assert_eq!(items[..4], ["[Chats]", "dm_sam", "ops", "dm_lee"]);
    assert!(!items.contains(&"[harbor]".to_string()));
}

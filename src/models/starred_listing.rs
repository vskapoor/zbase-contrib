//! The Starred section, grouped like the rest of the list: Chats, then each
//! team, each group opening and closing (owner, 10 December 2026: "proceed").
use super::{
    recent_sidebar::RecentSidebarRow,
    sidebar_model::{CONVERSATIONS_SECTION_ID, SidebarModel, SidebarSection},
};
use crate::domain::route::Route;

/// The Starred section's own collapse key, saved beside the closed sections.
pub const STARRED_COLLAPSE_KEY: &str = "starred";

/// The label of the group inside Starred holding direct and group chats.
pub const STARRED_CHATS_TITLE: &str = "Chats";

/// The collapse key of the group inside Starred holding conversations from
/// `section` (the Chats group uses the Conversations section's id).
pub fn starred_group_collapse_key(section: &str) -> String {
    format!("{STARRED_COLLAPSE_KEY}:{section}")
}

/// Whether `key` (from the saved closed sections) belongs to Starred.
pub fn is_starred_collapse_key(key: &str) -> bool {
    key == STARRED_COLLAPSE_KEY
        || key
            .strip_prefix(STARRED_COLLAPSE_KEY)
            .is_some_and(|rest| rest.starts_with(':'))
}

/// One entry under the Starred header, in screen order.
#[derive(Clone, Debug)]
pub enum StarredItem<'a> {
    /// A group's header: Chats, or a team.
    Group {
        key: String,
        title: String,
        collapsed: bool,
    },
    /// `in_team`: inside a team's group, so the team is not named.
    Row {
        recent: &'a RecentSidebarRow,
        in_team: bool,
    },
}

/// What the Starred section lists while a conversation is open.
#[derive(Debug)]
pub struct StarredListing<'a> {
    pub collapsed: bool,
    /// Under the header: closed, its unread rows and the open one; open,
    /// each group's header and listed rows.
    pub items: Vec<StarredItem<'a>>,
}

impl<'a> StarredListing<'a> {
    /// The conversation rows listed, top to bottom.
    pub fn rows(&self) -> impl Iterator<Item = &'a RecentSidebarRow> + '_ {
        self.items.iter().filter_map(|item| match item {
            StarredItem::Row { recent, .. } => Some(*recent),
            StarredItem::Group { .. } => None,
        })
    }
}

/// See [`SidebarModel::starred_listing`].
pub(super) fn starred_listing<'a>(
    sidebar: &'a SidebarModel,
    current: &'a Route,
) -> Option<StarredListing<'a>> {
    let starred = sidebar.visible_starred_rows(current).collect::<Vec<_>>();
    if starred.is_empty() {
        return None;
    }
    let row = |recent: &'a RecentSidebarRow, in_team| StarredItem::Row { recent, in_team };
    if sidebar.starred_collapsed.contains(STARRED_COLLAPSE_KEY) {
        return Some(StarredListing {
            collapsed: true,
            items: starred
                .into_iter()
                .filter(|recent| recent.row.stays_listed_when_closed(current))
                .map(|recent| row(recent, false))
                .collect(),
        });
    }
    let holds = |section: &SidebarSection, recent: &RecentSidebarRow| {
        section
            .rows
            .iter()
            .any(|held| held.route == recent.row.route)
    };
    let teams = sidebar
        .sections
        .iter()
        .filter(|section| !section.is_conversations())
        .collect::<Vec<_>>();
    // Chats holds what Group by Team lists among Conversations, and anything
    // starred no section holds yet, so a star is never hidden.
    let chats = (
        starred_group_collapse_key(CONVERSATIONS_SECTION_ID),
        STARRED_CHATS_TITLE.to_string(),
        false,
        starred
            .iter()
            .copied()
            .filter(|recent| !teams.iter().any(|section| holds(section, recent)))
            .collect::<Vec<_>>(),
    );
    let team_groups = teams.iter().map(|section| {
        (
            starred_group_collapse_key(&section.id.0),
            section.title.clone(),
            true,
            starred
                .iter()
                .copied()
                .filter(|recent| holds(section, recent))
                .collect::<Vec<_>>(),
        )
    });
    let mut items = Vec::new();
    for (key, title, in_team, rows) in std::iter::once(chats).chain(team_groups) {
        if rows.is_empty() {
            continue;
        }
        let collapsed = sidebar.starred_collapsed.contains(&key);
        items.push(StarredItem::Group {
            key,
            title,
            collapsed,
        });
        items.extend(
            rows.into_iter()
                .filter(|recent| !collapsed || recent.row.stays_listed_when_closed(current))
                .map(|recent| row(recent, in_team)),
        );
    }
    Some(StarredListing {
        collapsed: false,
        items,
    })
}

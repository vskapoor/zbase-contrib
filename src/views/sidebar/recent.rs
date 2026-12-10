use super::{
    CompactRow, ROW_AVATAR_SIZE_PX, RowActivity, RowColors, RowLook, Sidebar, SidebarHost,
    SidebarRowHost,
    preview_row::{PREVIEW_AVATAR_PX, PreviewRow, title_segments},
    team_asset, team_logo_link,
};
use crate::views::typography;
use crate::{
    domain::route::Route,
    models::{
        recent_sidebar::{RecentSidebarRow, ambiguous_channel_labels},
        sidebar_model::{SidebarAvatar, SidebarModel},
        sidebar_preview::PreviewLive,
    },
    views::avatar::Avatar,
};
use gpui_kit::{
    AnyElement, Context, IntoElement, Styled, UniformListScrollHandle, px, uniform_list,
};
use std::collections::{HashMap, HashSet};

pub(super) fn render<H: SidebarHost>(
    sidebar: &SidebarModel,
    avatars: &HashMap<String, SidebarAvatar>,
    current: &Route,
    hovered: Option<&str>,
    scroll: &UniformListScrollHandle,
    reduced_motion: bool,
    cx: &mut Context<H>,
) -> AnyElement {
    let filter = sidebar.filter.trim().to_lowercase();
    let rows = sidebar
        .visible_recent_rows(current)
        .cloned()
        .collect::<Vec<_>>();
    // KB-S2: names are told apart across Starred and Recent together.
    let ambiguous = sidebar.ambiguous_labels(current);
    let theme = crate::views::current_theme();
    let text_size = typography::sidebar_text_size();
    let window_active = crate::views::window_is_active();
    let avatars = avatars.clone();
    let current = current.clone();
    let hovered = hovered.map(str::to_owned);
    let highlighted = sidebar.highlighted_route.clone();
    let look = RowLook::new(sidebar.style, sidebar.width_px);
    let live = sidebar.live_previews.clone();
    let owner = cx.entity().downgrade();
    if rows.is_empty() {
        // KB-S2: the Starred section above already lists something.
        if sidebar.visible_starred_rows(&current).next().is_some() {
            return gpui_kit::div().flex_1().into_any_element();
        }
        return super::list_caption(if !filter.is_empty() {
            "No matching conversations"
        } else if sidebar.unread_only {
            super::NO_UNREAD_CAPTION
        } else {
            "No conversations yet"
        });
    }
    let list = uniform_list("sidebar-recent-list", rows.len(), move |range, _, app| {
        owner
            .update(app, |_, cx| {
                typography::with_sidebar_size(text_size, || {
                    crate::views::with_theme(theme, || {
                        crate::views::with_window_active(window_active, || {
                            rows[range]
                                .iter()
                                .map(|recent| {
                                    render_row(
                                        recent,
                                        &ambiguous,
                                        &avatars,
                                        RowState {
                                            look,
                                            current: &current,
                                            hovered: hovered.as_deref(),
                                            highlighted: highlighted.as_ref(),
                                            live: &live,
                                            on_band: false,
                                        },
                                        cx,
                                    )
                                })
                                .collect::<Vec<_>>()
                        })
                    })
                })
            })
            .unwrap_or_default()
    })
    .track_scroll(scroll)
    .flex_1()
    .min_h(px(0.))
    .pr(px(super::SCROLLBAR_GUTTER_PX));
    super::scroll_viewport("sidebar-recent-bounce", scroll, list, reduced_motion)
}

/// Found by tests through `debug_bounds`: the band behind Starred.
pub(super) const STARRED_BAND_SELECTOR: &str = "sidebar-starred-band";
/// Corner radius of the band behind Starred.
const STARRED_BAND_RADIUS_PX: f32 = 9.;
/// The band's header and rows sit this far in from its edges: enough for
/// their 6 px corners to stay inside its 9 px ones.
const STARRED_BAND_INSET_PX: f32 = 2.;
/// Space under the last row inside the band, so it doesn't end flush.
const STARRED_BAND_BOTTOM_PX: f32 = 4.;

/// KB-S2: the Starred section at the top of the list, in both layouts: its
/// header and the starred conversations still listed, newest activity first.
/// `None` when nothing starred is listed, so the section is not drawn.
/// Its header opens and closes on click like the list's section headers;
/// closed, it still lists unread rows and the open one. Grows with its rows
/// up to two fifths of the list, then scrolls. Slackbase draws the whole
/// section, header and rows, on one rounded warm band (owner, 10 December
/// 2026: "Medium and go"), so it stands apart from Chats and the teams.
pub(super) fn render_starred<H: SidebarHost>(
    sidebar: &SidebarModel,
    avatars: &HashMap<String, SidebarAvatar>,
    current: &Route,
    hovered: Option<&str>,
    scroll: &gpui_kit::ScrollHandle,
    cx: &mut Context<H>,
) -> Option<AnyElement> {
    use gpui_kit::{
        InteractiveElement, ParentElement, SharedString, StatefulInteractiveElement, relative,
    };
    let rows = sidebar.starred_section_rows(current)?;
    let ambiguous = sidebar.ambiguous_labels(current);
    let look = RowLook::new(sidebar.style, sidebar.width_px);
    let highlighted = sidebar.highlighted_route.as_ref();
    let elements = rows
        .iter()
        .map(|recent| {
            render_row(
                recent,
                &ambiguous,
                avatars,
                RowState {
                    look,
                    current,
                    hovered,
                    highlighted,
                    live: &sidebar.live_previews,
                    on_band: true,
                },
                cx,
            )
        })
        .collect::<Vec<_>>();
    let header = super::header_bar(
        SharedString::from("sidebar-starred-header"),
        "Starred".to_string(),
        sidebar.starred_collapsed,
    )
    .on_click(cx.listener(|this, _, _, cx| this.sidebar_toggle_starred(cx)));
    // The band ends where the rows below end (short of the scrollbar
    // gutter), and holds its header and rows a little in from its edges, so
    // their rounded hover and open fills stay inside its rounder corners.
    let band = gpui_kit::div()
        .debug_selector(|| STARRED_BAND_SELECTOR.into())
        .min_h(px(0.))
        .flex_shrink(1.)
        .flex()
        .flex_col()
        .mr(px(super::SCROLLBAR_GUTTER_PX))
        .p(px(STARRED_BAND_INSET_PX))
        .pb(px(STARRED_BAND_BOTTOM_PX))
        .rounded(px(STARRED_BAND_RADIUS_PX))
        .bg(gpui_kit::rgb(crate::views::starred_band_bg()))
        .child(header.flex_shrink_0())
        .child(
            gpui_kit::div()
                .id("sidebar-starred-list")
                .min_h(px(0.))
                .flex_shrink(1.)
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .children(elements),
        );
    Some(
        gpui_kit::div()
            .flex_shrink_0()
            .max_h(relative(0.4))
            .flex()
            .flex_col()
            .pt(px(super::FIRST_SECTION_GAP_PX))
            .child(band)
            .into_any_element(),
    )
}

/// Rows in the Previews style, for the menu bar panel. None reads as the open
/// conversation: Settings is never one.
pub(super) fn previews<H: SidebarRowHost>(
    rows: &[RecentSidebarRow],
    avatars: &HashMap<String, SidebarAvatar>,
    live: &HashMap<String, PreviewLive>,
    hovered: Option<&str>,
    cx: &mut Context<H>,
) -> Vec<AnyElement> {
    let ambiguous = ambiguous_channel_labels(rows);
    let current = Route::Preferences;
    rows.iter()
        .map(|recent| {
            let state = RowState {
                look: RowLook::Previews {
                    compact_time: false,
                },
                current: &current,
                hovered,
                highlighted: None,
                live,
                on_band: false,
            };
            render_row(recent, &ambiguous, avatars, state, cx)
        })
        .collect()
}

/// What decides a row's look besides the row itself.
struct RowState<'a> {
    look: RowLook,
    current: &'a Route,
    hovered: Option<&'a str>,
    /// Keyboard highlight, drawn like hover.
    highlighted: Option<&'a Route>,
    live: &'a HashMap<String, PreviewLive>,
    /// The row sits on Starred's warm band.
    on_band: bool,
}

fn render_row<H: SidebarRowHost>(
    recent: &RecentSidebarRow,
    ambiguous: &HashSet<String>,
    avatars: &HashMap<String, SidebarAvatar>,
    state: RowState<'_>,
    cx: &mut Context<H>,
) -> AnyElement {
    let RowState {
        look,
        current,
        hovered,
        highlighted,
        live,
        on_band,
    } = state;
    let row = &recent.row;
    let selected = &row.route == current;
    let activity = RowActivity::of(row);
    let route_key = row.route.label();
    let row_id = format!("sidebar-recent-{route_key}");
    let is_hovered = hovered == Some(row_id.as_str()) || highlighted == Some(&row.route);
    let colors = RowColors::new(selected, is_hovered, &activity)
        .on_starred_band(on_band, selected)
        .with_keyboard_focus(highlighted == Some(&row.route) && crate::views::window_is_active());
    // The grey team name after the title. In the compact looks, with no team
    // mark in front, every team channel names its team; otherwise only to
    // tell same-named channels apart.
    let team_label = if matches!(look, RowLook::Compact | RowLook::Channel)
        && recent.is_channel
        && !recent.secondary.is_empty()
    {
        Some(recent.secondary.clone())
    } else {
        recent.team_label(ambiguous).map(str::to_owned)
    };
    let emphasized = activity.is_unread() && !selected;
    match look {
        RowLook::Previews { compact_time } => {
            // A channel shows its team's logo; a simple team keeps its mark.
            let lead = match &row.team {
                Some(team) => Avatar::render_team(
                    &team.display_name,
                    team_asset(avatars, &team.id),
                    PREVIEW_AVATAR_PX,
                ),
                None => {
                    Sidebar::leading_element(row, &route_key, avatars, &colors, PREVIEW_AVATAR_PX)
                }
            };
            let lead = team_logo_link(lead, row, &row_id, cx);
            PreviewRow {
                row,
                id: row_id,
                title: title_segments(row.label.clone(), team_label, &colors, emphasized),
                lead,
                colors: &colors,
                selected,
                live: row.route.conversation_key().and_then(|key| live.get(key)),
                compact_time,
            }
            .render(cx)
        }
        RowLook::Compact | RowLook::Channel => {
            // Look review, finding 4: a quiet "#" in the row's own color
            // leads a team channel, not its team's colored mark; the team is
            // the grey suffix. The "#" still opens the team's details.
            let label = row.label.clone();
            let leading = match &row.team {
                Some(_) if recent.is_channel => super::channel_hash(&colors, ROW_AVATAR_SIZE_PX),
                _ => {
                    Sidebar::leading_element(row, &route_key, avatars, &colors, ROW_AVATAR_SIZE_PX)
                }
            };
            let leading = team_logo_link(leading, row, &row_id, cx);
            CompactRow {
                id: row_id,
                row,
                title: title_segments(label, team_label, &colors, emphasized),
                leading,
                colors: &colors,
                selected,
                height: look.row_px(),
            }
            .render(cx)
        }
    }
}

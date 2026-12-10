use crate::views::typography;
mod grouped;
mod preview_row;
mod recent;
mod team_group;

use preview_row::{PREVIEW_AVATAR_PX, PREVIEW_ROW_HEIGHT_PX, PreviewRow, title_segments};

use crate::{
    domain::{ids::SidebarSectionId, route::Route},
    models::{
        app_model::Connectivity,
        settings_model::{SidebarMode, SidebarStyle},
        sidebar_model::{SidebarAvatar, SidebarModel, SidebarRow, team_avatar_key},
    },
    views::{
        PREVIEWS_SIDEBAR_WIDTH_PX,
        avatar::Avatar,
        chevron_right_icon, icon_asset, is_dark_theme,
        layout_controls::{
            LAYOUT_CONTROL_CONTEXT, LayoutControl, LayoutFocus, keep_focus_on_click,
        },
        popup_menu::{PopupMenuEntry, popup_menu, popup_menu_highlighted},
        sidebar_card_shadow, subtle_surface, success_soft, text_primary, text_secondary, tint,
        tooltip::shortcut_label,
        truncated_line::{Segment, TruncatedLine},
        warning,
    },
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Anchor, AnyElement, ClickEvent, Context, DragMoveEvent, FontWeight, Hsla, InteractiveElement,
    IntoElement, ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, UniformListScrollHandle, Window, anchored, deferred, div, point, px, rgb, svg,
};
use std::{cell::Cell, collections::HashMap, rc::Rc};

#[derive(Clone)]
struct DraggedSection(SidebarSectionId);

struct DragPreview {
    title: String,
}

impl Render for DragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_1p5()
            .rounded_md()
            .bg(subtle_surface())
            .text_size(typography::caption())
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(text_secondary()))
            .child(self.title.clone())
    }
}

use crate::views::tooltip::TextTooltip as SidebarTooltip;

// Slackbase (owner, 8 December 2026): larger rows, avatars and list text.
pub(super) const ROW_AVATAR_SIZE_PX: f32 = 24.;
pub(super) const ROW_TEXT_SIZE_PX: f32 = 14.;
pub(super) const ROW_INSET_PX: f32 = 8.;
pub(super) const ROW_GAP_PX: f32 = 2.;
const COMPACT_ROW_HEIGHT_PX: f32 = 36.;
const CHANNEL_ROW_HEIGHT_PX: f32 = 30.;
const LEAD_GAP_PX: f32 = 8.;
pub(super) const SIDEBAR_PADDING_PX: f32 = 8.;
/// Slackbase: the compose button's pencil on a square (Phosphor's
/// "note pencil").
pub const COMPOSE_ICON: &str = "assets/icons/note-pencil.svg";
/// The Unread/All toggle: Phosphor's funnel, outline while off; its fill twin
/// (through `selected_icon`) while on.
pub const FUNNEL_ICON: &str = "assets/icons/funnel.svg";

/// The funnel's tooltip: what a click will do.
fn unread_filter_tooltip(unread_only: bool) -> &'static str {
    if unread_only {
        "Show all conversations"
    } else {
        "Show unread only"
    }
}
const FIRST_SECTION_GAP_PX: f32 = 8.;
const SECTION_HEADER_PX: f32 = 24.;
const HEADER_ICON_PX: f32 = 12.;
const SCROLLBAR_GUTTER_PX: f32 = 8.;
const SCROLLBAR_PX: f32 = 8.;
/// The scrollbar sits this far in from the sidebar's right edge, straddling the
/// sidebar's padding and the list's empty gutter.
const SCROLLBAR_EDGE_INSET_PX: f32 = 4.;

/// A menu that pops up from the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarMenu {
    Order,
    /// Your profile and Settings, from your name in the footer.
    Identity,
}

/// Row style, with what the Previews style needs to know about its width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowLook {
    Compact,
    /// `compact_time`: the sidebar is narrower than Previews' preferred width,
    /// so times shorten ("10:30", "Thu") before names truncate.
    Previews {
        compact_time: bool,
    },
    /// A team's channel in Grouped mode: a compact row, set closer.
    Channel,
}

impl RowLook {
    fn new(style: SidebarStyle, width_px: f32) -> Self {
        match style {
            SidebarStyle::Compact => Self::Compact,
            SidebarStyle::Previews => Self::Previews {
                compact_time: width_px < PREVIEWS_SIDEBAR_WIDTH_PX - 8.,
            },
        }
    }

    pub fn row_px(self) -> f32 {
        typography::sidebar_px(match self {
            Self::Compact => COMPACT_ROW_HEIGHT_PX,
            Self::Previews { .. } => PREVIEW_ROW_HEIGHT_PX,
            Self::Channel => CHANNEL_ROW_HEIGHT_PX,
        })
    }
}

/// Text and fill colors of one sidebar row, from its selection and hover state.
pub(super) struct RowColors {
    pub primary: Hsla,
    pub secondary: Hsla,
    pub background: Option<Hsla>,
    /// What the row sits on: rings around avatars and presence dots use it.
    pub surface: Hsla,
    /// The selected row is a card with a soft shadow. Unused by the Native Mac
    /// look, whose selection is a solid fill; kept for hosts that raise rows.
    pub raised: bool,
    /// The row the arrow keys are on: it carries the focus ring, not only
    /// the hover wash, so keyboard focus can be seen (look review, finding 5).
    pub keyboard: bool,
    /// The selected row, drawn in the accent fill while the window is key.
    pub selected: bool,
}

impl RowColors {
    /// Unread conversations stand out by weight (bold, in the primary color);
    /// read and muted ones keep the full secondary color, which reads at 4.5:1
    /// on the list (look review, finding 1). Muted rows carry a muted mark
    /// instead of fading. The selected row is a solid accent fill with white
    /// text while the window is key, and neutral grey behind other windows
    /// (finding 2).
    pub fn new(selected: bool, hovered: bool, activity: &RowActivity) -> Self {
        if selected {
            let background: Hsla = rgb(crate::views::sidebar_selected_bg()).into();
            return Self {
                primary: rgb(crate::views::sidebar_selected_fg()).into(),
                secondary: crate::views::sidebar_selected_secondary(),
                background: Some(background),
                surface: background,
                raised: false,
                keyboard: false,
                selected: crate::views::window_is_active(),
            };
        }
        let background = hovered.then(crate::views::sidebar_hover_fill);
        let primary = if hovered || activity.is_unread() {
            rgb(text_primary()).into()
        } else {
            rgb(crate::views::list_secondary_ink()).into()
        };
        Self {
            primary,
            secondary: rgb(crate::views::list_secondary_ink()).into(),
            background,
            surface: crate::views::sidebar_surface(),
            raised: false,
            keyboard: false,
            selected: false,
        }
    }

    /// Marks the row the arrow keys are on.
    pub fn with_keyboard_focus(mut self, focused: bool) -> Self {
        self.keyboard = focused;
        self
    }

    /// The keyboard ring for this row: the accent ring, or the selected row's
    /// text color on the selected row, whose fill is the accent itself.
    pub fn focus_ring(&self) -> Vec<gpui_kit::BoxShadow> {
        let mut ring = crate::views::focus_ring_inset();
        if self.selected {
            ring.color = rgb(crate::views::sidebar_selected_fg()).into();
        }
        vec![ring]
    }
}

/// Unread state of a row. Mentions earn an "@" badge, every unread message in a
/// direct conversation a count; other unread activity is the bold name alone.
/// Muted conversations keep only their mentions.
pub(super) struct RowActivity {
    badge: u32,
    mention: bool,
    muted: bool,
    is_unread: bool,
    /// The badge asks for attention (red); otherwise it is a neutral count,
    /// as on the Threads row.
    attention: bool,
}

impl RowActivity {
    pub fn of(row: &SidebarRow) -> Self {
        let direct = matches!(row.route, Route::DirectMessage { .. });
        Self {
            badge: if direct {
                row.unread_count.max(row.mention_count)
            } else {
                row.mention_count
            },
            mention: !direct,
            muted: row.muted,
            is_unread: row.is_unread(),
            attention: true,
        }
    }

    pub fn is_unread(&self) -> bool {
        self.is_unread
    }

    /// Whether the row is muted, so it carries the muted mark.
    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// Trailing badge. The selected row shows none: it is being read.
    ///
    /// Look review, finding 3: one attention red, only for what needs you (a
    /// mention, keeping its "@" so it does not rely on color, or a direct
    /// message's count). Other unread channel activity is carried by the bold
    /// name alone, with no dot.
    pub fn indicator(&self, selected: bool) -> Option<AnyElement> {
        if selected || self.badge == 0 {
            return None;
        }
        // Mentions of you and unread direct messages stay the one red (what
        // needs you); every other count is an ember pill (Slackbase's bolder
        // accent). White reads at 4.5:1 on both.
        let fill = if self.attention {
            crate::views::attention_bg()
        } else {
            crate::views::accent_strong()
        };
        Some(
            div()
                .flex_shrink_0()
                .h(typography::font_px(18.))
                .min_w(typography::font_px(18.))
                .px(px(6.))
                .rounded_full()
                .bg(rgb(fill))
                .flex()
                .items_center()
                .justify_center()
                .text_size(typography::font_px(12.))
                .line_height(typography::font_px(18.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xffffff))
                .child(badge_label(self.badge, self.mention))
                .into_any_element(),
        )
    }
}

/// The "#" that leads a team channel's row, in the row's text color.
pub(super) fn channel_hash(colors: &RowColors, size: f32) -> AnyElement {
    div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(icon_asset(
            "assets/icons/hash.svg",
            17.,
            hsla_to_rgb(colors.surface.blend(colors.secondary)),
        ))
        .into_any_element()
}

/// The muted mark after a muted conversation's name: a bell with a slash, in
/// the row's secondary color, so muted reads as a state rather than as faded
/// text.
pub(super) fn muted_mark(color: Hsla) -> AnyElement {
    div()
        .id("sidebar-muted-mark")
        .flex_shrink_0()
        .flex()
        .items_center()
        .child(
            svg()
                .path("assets/icons/bell-off.svg")
                .size(px(13.))
                .flex_shrink_0()
                .text_color(color),
        )
        .tooltip(SidebarTooltip::single_line("Muted".into()))
        .into_any_element()
}

/// Badge text: "@" for one mention, "@3" for more; a plain count otherwise.
fn badge_label(count: u32, mention: bool) -> String {
    let count = if count > 99 {
        "99+".to_string()
    } else {
        count.to_string()
    };
    match (mention, count.as_str()) {
        (true, "1") => "@".to_string(),
        (true, _) => format!("@{count}"),
        (false, _) => count,
    }
}

/// One line in the Compact style: a 20px mark, the name, and its badge.
/// Shared by Recent and grouped rows.
pub(super) struct CompactRow<'a> {
    pub id: String,
    pub row: &'a SidebarRow,
    pub title: Vec<Segment>,
    pub leading: AnyElement,
    pub colors: &'a RowColors,
    pub selected: bool,
    pub height: f32,
}

impl CompactRow<'_> {
    pub fn render<H: SidebarRowHost>(self, cx: &mut Context<H>) -> AnyElement {
        let Self {
            id,
            row,
            title,
            leading,
            colors,
            selected,
            height,
        } = self;
        let activity = RowActivity::of(row);
        let hover_id = id.clone();
        let route = row.route.clone();
        div()
            .id(SharedString::from(id))
            .relative()
            .h(px(height))
            .w_full()
            .flex_shrink_0()
            .px(px(ROW_INSET_PX))
            .flex()
            .items_center()
            .gap(px(LEAD_GAP_PX))
            .rounded(px(6.))
            .cursor_pointer()
            .when_some(colors.background, |row, background| row.bg(background))
            .when(colors.raised, |row| row.shadow(sidebar_card_shadow()))
            .when(colors.keyboard, |row| row.shadow(colors.focus_ring()))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.sidebar_set_row_hovered(hover_id.clone(), *hovered, cx);
            }))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.sidebar_hide_hover_tooltip(cx);
                this.sidebar_navigate_to(route.clone(), window, cx);
            }))
            .child(
                div()
                    .w(px(ROW_AVATAR_SIZE_PX))
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .child(leading),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(typography::font_px(ROW_TEXT_SIZE_PX))
                    .child(TruncatedLine::new(title)),
            )
            .when(activity.is_muted(), |row| {
                row.child(muted_mark(colors.secondary))
            })
            .when_some(activity.indicator(selected), |row, indicator| {
                row.child(indicator)
            })
            .into_any_element()
    }
}

/// Element and hover id of the Threads row.
pub const THREADS_ROW_ID: &str = "sidebar-threads";

/// Element and hover id of the Saved row.
pub const SAVED_ROW_ID: &str = "sidebar-saved";

/// G3: what the Threads row at the top of the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThreadsRowState {
    /// Threads with replies the person has not seen, from a successful read.
    pub with_new_replies: usize,
    /// The last read failed: the row shows a warning mark, never a bare row
    /// that reads as "nothing new" (F2).
    pub failed: bool,
}

/// What the list's head reflects about the window: which sidebar menu is
/// open, which of its controls the keyboard is on, and the item highlighted
/// in its Recent menu; and what the Threads row shows. (Back, Forward,
/// Search and the update button moved to the window's top bar.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SidebarChrome {
    pub reduced_motion: bool,
    pub menu: Option<SidebarMenu>,
    pub threads: ThreadsRowState,
    pub focused: Option<LayoutControl>,
    pub menu_highlighted: Option<usize>,
}

/// The Recent menu's choices, in order; keyboard highlights index into it.
pub const LIST_VIEW_MENU_LEN: usize = 3;

#[derive(Default)]
pub struct Sidebar;

/// Conversation rows as the Previews style draws them, for the menu bar panel.
pub fn preview_rows<H: SidebarRowHost>(
    rows: &[crate::models::recent_sidebar::RecentSidebarRow],
    avatars: &HashMap<String, SidebarAvatar>,
    live: &HashMap<String, crate::models::sidebar_preview::PreviewLive>,
    hovered: Option<&str>,
    cx: &mut Context<H>,
) -> Vec<AnyElement> {
    recent::previews(rows, avatars, live, hovered, cx)
}

/// Height of one Previews row at the current sidebar text size.
pub fn preview_row_height_px() -> f32 {
    typography::sidebar_px(preview_row::PREVIEW_ROW_HEIGHT_PX)
}

/// What a conversation row asks of whoever shows it: the sidebar, or the menu
/// bar panel.
pub trait SidebarRowHost: Sized + 'static {
    fn sidebar_hide_hover_tooltip(&mut self, cx: &mut Context<Self>);
    fn sidebar_navigate_to(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>);
    /// Marks `row_id` hovered, or unhovered. Leaving a row clears the hover only
    /// if it is still that row's: moving down, the next row's enter arrives first.
    fn sidebar_set_row_hovered(&mut self, row_id: String, hovered: bool, cx: &mut Context<Self>);
    /// A channel row's team logo was clicked: show its team's details.
    fn sidebar_open_conversation_team(&mut self, route: Route, cx: &mut Context<Self>);
}

pub trait SidebarHost: SidebarRowHost {
    fn sidebar_open_team_details(
        &mut self,
        team: crate::domain::conversation::ConversationGroup,
        cx: &mut Context<Self>,
    );
    fn sidebar_show_updates(&mut self, window: &mut Window, cx: &mut Context<Self>);
    fn sidebar_set_mode(&mut self, mode: SidebarMode, cx: &mut Context<Self>);
    /// Turns "Show unread only" on or off.
    fn sidebar_set_unread_only(&mut self, unread_only: bool, cx: &mut Context<Self>);
    fn sidebar_toggle_quick_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>);
    fn sidebar_open_new_chat(&mut self, window: &mut Window, cx: &mut Context<Self>);
    fn sidebar_open_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>);
    /// G3: opens the Threads view.
    fn sidebar_open_threads(&mut self, window: &mut Window, cx: &mut Context<Self>);
    /// Slackbase: opens the Saved view.
    fn sidebar_open_saved(&mut self, window: &mut Window, cx: &mut Context<Self>);
    /// Opens the signed-in user's own profile.
    fn sidebar_open_own_profile(&mut self, window: &mut Window, cx: &mut Context<Self>);
    /// Opens `menu`, or closes it when it is already open.
    fn sidebar_toggle_menu(
        &mut self,
        menu: SidebarMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    );
    /// Closes any open sidebar menu; `dismissed` when a press outside closed it.
    fn sidebar_close_menu(&mut self, dismissed: bool, cx: &mut Context<Self>);
    fn sidebar_show_hover_tooltip(
        &mut self,
        text: String,
        anchor_x: f32,
        anchor_y: f32,
        cx: &mut Context<Self>,
    );
    fn sidebar_toggle_section(&mut self, section_id: SidebarSectionId, cx: &mut Context<Self>);
    /// Persists the share of Grouped mode's list the conversations take;
    /// `None` sizes them automatically. Does nothing when it is unchanged.
    fn sidebar_save_conversations_share(&mut self, share: Option<f32>, cx: &mut Context<Self>);
    fn sidebar_reorder_section(
        &mut self,
        dragged_id: SidebarSectionId,
        target_id: SidebarSectionId,
        cx: &mut Context<Self>,
    );
    fn sidebar_navigate_history(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    );
    fn sidebar_hovered_row(&self) -> Option<&str>;
}

/// What every grouped row needs besides the row itself.
#[derive(Clone, Copy)]
pub(super) struct RowContext<'a> {
    pub avatars: &'a HashMap<String, SidebarAvatar>,
    pub current_route: &'a Route,
    pub hovered_row: Option<&'a str>,
    pub look: RowLook,
    pub live: &'a HashMap<String, crate::models::sidebar_preview::PreviewLive>,
}

/// The sidebar's scroll positions and Grouped split. Clones share them, so
/// every view that renders the sidebar keeps the same ones.
#[derive(Clone)]
pub struct SidebarHandles {
    pub conversations: ScrollHandle,
    pub teams: ScrollHandle,
    pub recent: UniformListScrollHandle,
    /// KB-S2: the Starred section, once it has more rows than room.
    pub starred: ScrollHandle,
    split: Rc<GroupedSplit>,
}

impl SidebarHandles {
    /// `share`: the saved splitter position; `None` sizes the conversations
    /// automatically.
    pub fn new(share: Option<f32>) -> Self {
        Self {
            conversations: ScrollHandle::new(),
            teams: ScrollHandle::new(),
            recent: UniformListScrollHandle::new(),
            starred: ScrollHandle::new(),
            split: Rc::new(GroupedSplit {
                height: Cell::new(None),
                share: Cell::new(share),
            }),
        }
    }
}

/// How Grouped mode's list divides between Conversations and teams.
struct GroupedSplit {
    /// The list's height at its last layout.
    height: Cell<Option<f32>>,
    /// Where the splitter sits, as a share of the list; live while it is
    /// dragged. `None` sizes the conversations automatically.
    share: Cell<Option<f32>>,
}

/// Keep toolbar/footer chrome outside the elastic viewport in both sidebar modes,
/// with a scrollbar near the sidebar's right edge that shows on hover and can be dragged.
pub(super) fn scroll_viewport<H: gpui_kit::base::ScrollbarHandle + Clone>(
    id: impl Into<SharedString>,
    handle: &H,
    content: impl IntoElement,
    reduced_motion: bool,
) -> AnyElement {
    let id = id.into();
    let thumb = |thumb: gpui_kit::base::ScrollbarThumbStyle| {
        thumb
            .width(px(SCROLLBAR_PX))
            .inset(px(0.))
            .radius(px(SCROLLBAR_PX / 2.))
    };
    div()
        .relative()
        .flex_1()
        .min_h(px(0.))
        .flex()
        .flex_col()
        // Reach into the sidebar's right padding for the scrollbar, without
        // widening the list.
        .mr(px(SCROLLBAR_EDGE_INSET_PX - SIDEBAR_PADDING_PX))
        .pr(px(SIDEBAR_PADDING_PX - SCROLLBAR_EDGE_INSET_PX))
        .overflow_hidden()
        .child(
            gpui_kit::base::ScrollBounce::new(id.clone(), handle, content)
                .enabled(gpui_kit::base::ScrollBounce::enabled_by_default() && !reduced_motion),
        )
        .child(
            div().absolute().inset_0().child(
                gpui_kit::base::Scrollbar::vertical(handle)
                    .id(SharedString::from(format!("{id}-scrollbar")))
                    .mode(gpui_kit::base::ScrollbarMode::Hover)
                    .viewport_from_layout()
                    .styles(|styles| {
                        styles
                            .track(|track| track.width(px(SCROLLBAR_PX)))
                            .thumb(thumb)
                            .thumb_hover(thumb)
                            .thumb_active(thumb)
                    }),
            ),
        )
        .into_any_element()
}

impl Sidebar {
    #[expect(
        clippy::too_many_arguments,
        reason = "Keep the explicit inputs of this existing view API."
    )]
    pub fn render<H: SidebarHost>(
        &self,
        sidebar: &SidebarModel,
        connectivity: &Connectivity,
        current_user_display_name: &str,
        current_user_avatar_asset: Option<&str>,
        conversation_avatars: &HashMap<String, SidebarAvatar>,
        current_route: &Route,
        hovered_row: Option<&str>,
        handles: &SidebarHandles,
        chrome: SidebarChrome,
        layout_focus: &LayoutFocus,
        cx: &mut Context<H>,
    ) -> AnyElement {
        let look = RowLook::new(sidebar.style, sidebar.width_px);
        let context = RowContext {
            avatars: conversation_avatars,
            current_route,
            hovered_row,
            look,
            live: &sidebar.live_previews,
        };
        div()
            .w(px(sidebar.width_px))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .px(px(SIDEBAR_PADDING_PX))
            // No fill: the main window paints the list's tint behind the
            // whole window, see-through to the desktop where it may be.
            .overflow_hidden()
            .text_color(rgb(text_primary()))
            .child(Self::render_list_head(
                sidebar.mode,
                sidebar.unread_only,
                chrome,
                layout_focus,
                cx,
            ))
            // G3 (E1): Threads sits at the top of the list, above "Recent",
            // in both layouts, as in Slack.
            .child(Self::render_threads_row(
                chrome.threads,
                matches!(current_route, Route::Threads { .. }),
                hovered_row == Some(THREADS_ROW_ID),
                look,
                cx,
            ))
            // Slackbase: Saved sits beside Threads, as "Later" does in Slack.
            .child(Self::render_saved_row(
                matches!(current_route, Route::Saved { .. }),
                hovered_row == Some(SAVED_ROW_ID),
                cx,
            ))
            // KB-S2: Starred sits at the top of the list, under Threads, in
            // both layouts, as in Slack; it is not drawn while nothing
            // starred is listed.
            .children(recent::render_starred(
                sidebar,
                conversation_avatars,
                current_route,
                hovered_row,
                &handles.starred,
                cx,
            ))
            .when(sidebar.mode == SidebarMode::Recent, |root| {
                // No "Recent" label over an empty list while Starred lists
                // every conversation shown.
                let recent_label = sidebar.visible_recent_rows(current_route).next().is_some()
                    || sidebar.visible_starred_rows(current_route).next().is_none();
                root.when(recent_label, |root| root.child(section_header("Recent")))
                    .child(recent::render(
                        sidebar,
                        conversation_avatars,
                        current_route,
                        hovered_row,
                        &handles.recent,
                        chrome.reduced_motion,
                        cx,
                    ))
            })
            .when(sidebar.mode == SidebarMode::Grouped, |root| {
                root.child(grouped::render(
                    sidebar,
                    &context,
                    handles,
                    chrome.reduced_motion,
                    cx,
                ))
            })
            .child(Self::render_profile_footer(
                connectivity,
                current_user_display_name,
                current_user_avatar_asset,
                chrome.menu == Some(SidebarMenu::Identity),
                cx,
            ))
            .into_any_element()
    }

    /// G3 (E1, F2): the Threads row. A count of threads with new replies from a
    /// successful read; after a failed read, a warning mark instead.
    fn render_threads_row<H: SidebarHost>(
        state: ThreadsRowState,
        selected: bool,
        hovered: bool,
        _look: RowLook,
        cx: &mut Context<H>,
    ) -> AnyElement {
        let count = u32::try_from(state.with_new_replies).unwrap_or(u32::MAX);
        let activity = RowActivity {
            badge: count,
            mention: false,
            muted: false,
            is_unread: count > 0,
            attention: false,
        };
        let colors = RowColors::new(selected, hovered, &activity);
        let emphasized = !selected && activity.is_unread();
        let label = if state.failed {
            "Threads, couldn't load threads".to_string()
        } else if count > 0 {
            format!("Threads, {count} with new replies")
        } else {
            "Threads".to_string()
        };
        div()
            .id(THREADS_ROW_ID)
            .relative()
            .mt(px(FIRST_SECTION_GAP_PX))
            .h(px(RowLook::Compact.row_px()))
            .w_full()
            .flex_shrink_0()
            .px(px(ROW_INSET_PX))
            .flex()
            .items_center()
            .gap(px(LEAD_GAP_PX))
            .rounded(px(6.))
            .cursor_pointer()
            .when_some(colors.background, |row, background| row.bg(background))
            .when(colors.raised, |row| row.shadow(sidebar_card_shadow()))
            .tooltip(crate::views::tooltip::TextTooltip::single_line(label))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.sidebar_set_row_hovered(THREADS_ROW_ID.to_string(), *hovered, cx);
            }))
            .on_click(cx.listener(|this, _, window, cx| {
                this.sidebar_hide_hover_tooltip(cx);
                this.sidebar_open_threads(window, cx);
            }))
            .child(
                div()
                    .w(px(ROW_AVATAR_SIZE_PX))
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .child(icon_asset(
                        if selected {
                            crate::views::selected_icon(crate::views::threads::THREAD_ICON)
                        } else {
                            crate::views::threads::THREAD_ICON
                        },
                        16.,
                        hsla_to_rgb(colors.surface.blend(colors.secondary)),
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(typography::font_px(ROW_TEXT_SIZE_PX))
                    .child(TruncatedLine::new(title_segments(
                        "Threads".to_string(),
                        None,
                        &colors,
                        emphasized,
                    ))),
            )
            .when(state.failed, |row| {
                row.child(div().flex_shrink_0().child(icon_asset(
                    "assets/icons/alert-triangle.svg",
                    14.,
                    warning(),
                )))
            })
            .when(!state.failed, |row| {
                row.when_some(activity.indicator(selected), |row, indicator| {
                    row.child(indicator)
                })
            })
            .into_any_element()
    }

    /// Slackbase: the Saved row, under Threads. No count: saved messages are
    /// a list to come back to, not something new.
    fn render_saved_row<H: SidebarHost>(
        selected: bool,
        hovered: bool,
        cx: &mut Context<H>,
    ) -> AnyElement {
        let activity = RowActivity {
            badge: 0,
            mention: false,
            muted: false,
            is_unread: false,
            attention: false,
        };
        let colors = RowColors::new(selected, hovered, &activity);
        let icon = crate::views::saved::SAVED_ICON;
        div()
            .id(SAVED_ROW_ID)
            .relative()
            .h(px(RowLook::Compact.row_px()))
            .w_full()
            .flex_shrink_0()
            .px(px(ROW_INSET_PX))
            .flex()
            .items_center()
            .gap(px(LEAD_GAP_PX))
            .rounded(px(6.))
            .cursor_pointer()
            .when_some(colors.background, |row, background| row.bg(background))
            .when(colors.raised, |row| row.shadow(sidebar_card_shadow()))
            .tooltip(crate::views::tooltip::TextTooltip::single_line(
                "Saved messages".to_string(),
            ))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.sidebar_set_row_hovered(SAVED_ROW_ID.to_string(), *hovered, cx);
            }))
            .on_click(cx.listener(|this, _, window, cx| {
                this.sidebar_hide_hover_tooltip(cx);
                this.sidebar_open_saved(window, cx);
            }))
            .child(
                div()
                    .w(px(ROW_AVATAR_SIZE_PX))
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .child(icon_asset(
                        if selected {
                            crate::views::selected_icon(icon)
                        } else {
                            icon
                        },
                        16.,
                        hsla_to_rgb(colors.surface.blend(colors.secondary)),
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(typography::font_px(ROW_TEXT_SIZE_PX))
                    .child(TruncatedLine::new(title_segments(
                        crate::views::saved::SAVED_TITLE.to_string(),
                        None,
                        &colors,
                        false,
                    ))),
            )
            .into_any_element()
    }

    /// Slackbase (Slack-style layout): the list's head. "Recent" (or
    /// "Teams") opens the menu that sorts, groups and shows unread only; the
    /// compose button (⌘N) starts a new message. Both take Tab focus.
    fn render_list_head<H: SidebarHost>(
        mode: SidebarMode,
        unread_only: bool,
        chrome: SidebarChrome,
        layout_focus: &LayoutFocus,
        cx: &mut Context<H>,
    ) -> AnyElement {
        let menu_open = chrome.menu == Some(SidebarMenu::Order);
        let label = match mode {
            SidebarMode::Recent => "Recent",
            SidebarMode::Grouped => "Teams",
        };
        // Lit while its menu is open. The funnel beside compose now shows
        // when Show Unread Only is on, so this button no longer lights for it.
        let lit = menu_open;
        let ember = crate::views::window_is_active();
        let lit_fill: Hsla = if ember {
            rgb(crate::views::accent_soft()).into()
        } else {
            tint(text_primary(), 0.06)
        };
        let label_color = if lit && ember {
            crate::views::link()
        } else {
            text_primary()
        };
        let view_focused = chrome.focused == Some(LayoutControl::ListView);
        let compose_focused = chrome.focused == Some(LayoutControl::Compose);
        let funnel_focused = chrome.focused == Some(LayoutControl::UnreadFilter);
        let tooltip = if unread_only {
            "Sort, group, or show unread only (showing unread only)"
        } else {
            "Sort, group, or show unread only"
        };
        let view_button = div()
            .id("sidebar-list-view")
            .debug_selector(|| "sidebar-list-view".into())
            .track_focus(layout_focus.handle(LayoutControl::ListView))
            .key_context(LAYOUT_CONTROL_CONTEXT)
            .map(keep_focus_on_click)
            .h(px(30.))
            .px(px(ROW_INSET_PX))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded(px(7.))
            .cursor_pointer()
            .when(lit, |button| button.bg(lit_fill))
            .when(!lit, |button| {
                button.hover(|style| style.bg(tint(text_primary(), 0.07)))
            })
            .when(view_focused, |button| {
                button.shadow(vec![crate::views::focus_ring()])
            })
            .when(!menu_open, |button| {
                button.tooltip(SidebarTooltip::single_line(tooltip.to_string()))
            })
            .on_click(cx.listener(|this, _, window, cx| {
                this.sidebar_hide_hover_tooltip(cx);
                this.sidebar_toggle_menu(SidebarMenu::Order, window, cx);
            }))
            // In the narrowest list the label shortens ("Rec…") rather than
            // running under the funnel; the chevron always shows whole.
            .min_w(px(0.))
            .child(
                div()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(typography::font_px(16.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(label_color))
                    .child(label),
            )
            .child(div().flex_shrink_0().flex().child(icon_asset(
                "assets/icons/chevron-down.svg",
                14.,
                if lit && ember {
                    crate::views::link()
                } else {
                    text_secondary()
                },
            )));
        let compose_button = div()
            .id("sidebar-compose")
            .track_focus(layout_focus.handle(LayoutControl::Compose))
            .key_context(LAYOUT_CONTROL_CONTEXT)
            .map(keep_focus_on_click)
            .w(px(32.))
            .h(px(30.))
            .flex_shrink_0()
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .bg(crate::views::content_surface())
            .border_1()
            .border_color(rgb(crate::views::field_border()))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(crate::views::sidebar_hover_bg())))
            .when(compose_focused, |button| {
                button.shadow(vec![crate::views::focus_ring()])
            })
            .tooltip(SidebarTooltip::with_shortcut(
                "New message".to_string(),
                shortcut_label("⌘N"),
            ))
            .on_click(cx.listener(|this, _, window, cx| {
                this.sidebar_hide_hover_tooltip(cx);
                this.sidebar_open_new_chat(window, cx);
            }))
            .child(icon_asset(COMPOSE_ICON, 16., text_primary()));
        // Owner, 9 December 2026: one click between unread and all, a filter
        // funnel the compose button's size and shape. Off: outline on the
        // bordered surface. On: filled, lit like the menu button's lit state.
        let funnel_button = div()
            .id("sidebar-unread-filter")
            .debug_selector(|| "sidebar-unread-filter".into())
            .track_focus(layout_focus.handle(LayoutControl::UnreadFilter))
            .key_context(LAYOUT_CONTROL_CONTEXT)
            .map(keep_focus_on_click)
            .role(gpui_kit::Role::Button)
            .aria_label("Show unread only")
            .aria_toggled(if unread_only {
                gpui_kit::Toggled::True
            } else {
                gpui_kit::Toggled::False
            })
            .aria_keyshortcuts(if cfg!(target_os = "macos") {
                "Alt+Meta+3"
            } else {
                "Control+Alt+3"
            })
            .w(px(32.))
            .h(px(30.))
            .flex_shrink_0()
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .cursor_pointer()
            .when(unread_only, |button| {
                // The border takes the fill's color, so the size never shifts.
                button.bg(lit_fill).border_color(lit_fill)
            })
            .when(!unread_only, |button| {
                button
                    .bg(crate::views::content_surface())
                    .border_color(rgb(crate::views::field_border()))
                    .hover(|style| style.bg(rgb(crate::views::sidebar_hover_bg())))
            })
            .when(funnel_focused, |button| {
                button.shadow(vec![crate::views::focus_ring()])
            })
            .tooltip(SidebarTooltip::with_shortcut(
                unread_filter_tooltip(unread_only).to_string(),
                shortcut_label("⌥⌘3"),
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.sidebar_hide_hover_tooltip(cx);
                this.sidebar_set_unread_only(!unread_only, cx);
            }))
            .child(icon_asset(
                if unread_only {
                    crate::views::selected_icon(FUNNEL_ICON)
                } else {
                    FUNNEL_ICON
                },
                16.,
                if unread_only && ember {
                    crate::views::link()
                } else {
                    text_primary()
                },
            ));
        div()
            .flex_shrink_0()
            .pt(px(2.))
            .pb(px(2.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .child(
                div()
                    .relative()
                    .min_w(px(0.))
                    .child(view_button)
                    .when(menu_open, |head| {
                        head.child(Self::order_menu(
                            mode,
                            unread_only,
                            chrome.menu_highlighted,
                            cx,
                        ))
                    }),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(funnel_button)
                    .child(compose_button),
            )
            .into_any_element()
    }

    fn order_menu<H: SidebarHost>(
        mode: SidebarMode,
        unread_only: bool,
        highlighted: Option<usize>,
        cx: &mut Context<H>,
    ) -> AnyElement {
        let mut entries = [
            (SidebarMode::Recent, "Sort by Recent", "⌥⌘1"),
            (SidebarMode::Grouped, "Group by Team", "⌥⌘2"),
        ]
        .into_iter()
        .map(|(target, label, keys)| {
            PopupMenuEntry::choice(
                label,
                mode == target,
                cx.listener(move |this: &mut H, _: &ClickEvent, _, cx| {
                    this.sidebar_close_menu(false, cx);
                    this.sidebar_set_mode(target, cx);
                }),
            )
            .shortcut(shortcut_label(keys))
        })
        .collect::<Vec<_>>();
        entries.push(PopupMenuEntry::Separator);
        entries.push(
            PopupMenuEntry::choice(
                crate::app::bootstrap::SHOW_UNREAD_ONLY_ITEM,
                unread_only,
                cx.listener(move |this: &mut H, _: &ClickEvent, _, cx| {
                    this.sidebar_close_menu(false, cx);
                    this.sidebar_set_unread_only(!unread_only, cx);
                }),
            )
            .shortcut(shortcut_label("⌥⌘3")),
        );
        deferred(
            anchored()
                .anchor(Anchor::TopLeft)
                .offset(point(px(0.), px(4.)))
                .child(popup_menu_highlighted(
                    "sidebar-order-menu",
                    220.,
                    entries,
                    highlighted,
                    cx.listener(|this, _, _, cx| this.sidebar_close_menu(true, cx)),
                )),
        )
        .into_any_element()
    }

    fn render_profile_footer<H: SidebarHost>(
        connectivity: &Connectivity,
        current_user_display_name: &str,
        current_user_avatar_asset: Option<&str>,
        menu_open: bool,
        cx: &mut Context<H>,
    ) -> AnyElement {
        // Connected needs no mark: a green dot beside your own name would read as
        // presence. Offline is neutral grey (red means Do not disturb or an
        // error); connecting is amber.
        let connection_status = match connectivity {
            Connectivity::Online => None,
            Connectivity::Reconnecting => {
                Some(("Connecting…", warning(), "Connecting to Keybase…"))
            }
            Connectivity::Offline => Some((
                "Offline",
                crate::views::list_secondary_ink(),
                "Keybase can't be reached · retrying automatically",
            )),
        };
        let entries = vec![
            PopupMenuEntry::item(
                "View Profile",
                cx.listener(|this: &mut H, _: &ClickEvent, window, cx| {
                    this.sidebar_close_menu(false, cx);
                    this.sidebar_open_own_profile(window, cx);
                }),
            ),
            PopupMenuEntry::Separator,
            PopupMenuEntry::item(
                "Settings…",
                cx.listener(|this: &mut H, _: &ClickEvent, window, cx| {
                    this.sidebar_close_menu(false, cx);
                    this.sidebar_open_preferences(window, cx);
                }),
            )
            .shortcut(shortcut_label("⌘,")),
        ];
        div()
            .flex_shrink_0()
            // Out to the sidebar's edges, so the divider spans its full width.
            .mx(px(-SIDEBAR_PADDING_PX))
            .px_2()
            .py(px(6.))
            .border_t_1()
            .border_color(rgb(crate::views::border()))
            .flex()
            .items_center()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w(px(0.))
                    // Before the button, so the menu's anchor is the button's top edge.
                    .when(menu_open, |identity| {
                        identity.child(deferred(
                            anchored()
                                .anchor(Anchor::BottomLeft)
                                .offset(point(px(0.), px(-4.)))
                                .child(popup_menu(
                                    "sidebar-identity-menu",
                                    200.,
                                    entries,
                                    cx.listener(|this, _, _, cx| this.sidebar_close_menu(true, cx)),
                                )),
                        ))
                    })
                    .child(
                        div()
                            .id(SharedString::from("sidebar-profile"))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.sidebar_hide_hover_tooltip(cx);
                                this.sidebar_toggle_menu(SidebarMenu::Identity, window, cx);
                            }))
                            .cursor_pointer()
                            // The whole row opens the menu, not just the name.
                            .w_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .rounded_md()
                            .px(px(6.))
                            .py_1()
                            .when(menu_open, |identity| identity.bg(subtle_surface()))
                            .hover(|s| s.bg(subtle_surface()))
                            .child(Avatar::render(
                                current_user_display_name,
                                current_user_avatar_asset,
                                24.,
                                success_soft(),
                                if is_dark_theme() {
                                    0xffffff
                                } else {
                                    crate::views::affinity_positive()
                                },
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(typography::caption())
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(current_user_display_name.to_string()),
                                    )
                                    .when_some(
                                        connection_status,
                                        |name, (status, tint, tooltip)| {
                                            name.child(
                                                div()
                                                    .id("sidebar-connection-status")
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(4.))
                                                    .text_size(typography::font_px(11.))
                                                    .line_height(typography::font_px(14.))
                                                    .text_color(rgb(
                                                        crate::views::list_secondary_ink(),
                                                    ))
                                                    .tooltip(SidebarTooltip::single_line(
                                                        tooltip.to_string(),
                                                    ))
                                                    .child(icon_asset(
                                                        "assets/icons/cloud-off.svg",
                                                        12.,
                                                        tint,
                                                    ))
                                                    .child(status),
                                            )
                                        },
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn auto_scroll_during_drag(
        event: &DragMoveEvent<DraggedSection>,
        scroll_handle: &ScrollHandle,
    ) {
        let edge_zone = px(40.);
        let max_speed = px(8.);

        let mouse_y = event.event.position.y;
        let top = event.bounds.top();
        let bottom = event.bounds.bottom();

        let delta = if mouse_y < top + edge_zone {
            let proximity = (top + edge_zone - mouse_y) / edge_zone;
            max_speed * proximity.clamp(0.0, 1.0)
        } else if mouse_y > bottom - edge_zone {
            let proximity = (mouse_y - (bottom - edge_zone)) / edge_zone;
            -(max_speed * proximity.clamp(0.0, 1.0))
        } else {
            return;
        };

        let mut offset = scroll_handle.offset();
        let max = scroll_handle.max_offset();
        offset.y = (offset.y + delta).clamp(-max.y, px(0.));
        scroll_handle.set_offset(offset);
    }

    /// A row in a team or the Conversations section, in the chosen style.
    fn render_row<H: SidebarHost>(
        section_id: &SidebarSectionId,
        row: &SidebarRow,
        context: &RowContext<'_>,
        cx: &mut Context<H>,
    ) -> AnyElement {
        let selected = &row.route == context.current_route;
        let activity = RowActivity::of(row);
        let route_label = row.route.label();
        let row_id = format!("sidebar-{}-{route_label}", section_id.0);
        let colors = RowColors::new(
            selected,
            context.hovered_row == Some(row_id.as_str()),
            &activity,
        );
        let emphasized = !selected && activity.is_unread();
        match context.look {
            RowLook::Previews { compact_time } => {
                let lead = Self::leading_element(
                    row,
                    &route_label,
                    context.avatars,
                    &colors,
                    PREVIEW_AVATAR_PX,
                );
                PreviewRow {
                    row,
                    id: row_id,
                    title: title_segments(row.label.clone(), None, &colors, emphasized),
                    lead,
                    colors: &colors,
                    selected,
                    live: row
                        .route
                        .conversation_key()
                        .and_then(|key| context.live.get(key)),
                    compact_time,
                }
                .render(cx)
            }
            RowLook::Compact | RowLook::Channel => CompactRow {
                height: context.look.row_px(),
                title: title_segments(row.label.clone(), None, &colors, emphasized),
                leading: {
                    let lead = Self::leading_element(
                        row,
                        &route_label,
                        context.avatars,
                        &colors,
                        ROW_AVATAR_SIZE_PX,
                    );
                    if row.team.is_none() {
                        team_logo_link(lead, row, &row_id, cx)
                    } else {
                        lead
                    }
                },
                id: row_id,
                row,
                colors: &colors,
                selected,
            }
            .render(cx),
        }
    }

    /// Avatar or glyph in front of a row label: the team mark for a simple team,
    /// `#` for a channel listed under its team, and faces with presence for DMs.
    fn leading_element(
        row: &SidebarRow,
        route_label: &str,
        conversation_avatars: &HashMap<String, SidebarAvatar>,
        colors: &RowColors,
        size: f32,
    ) -> AnyElement {
        match &row.route {
            Route::Channel { .. } if row.team.is_none() => {
                let asset = match conversation_avatars.get(route_label) {
                    Some(SidebarAvatar::Team(asset)) => Some(asset.as_str()),
                    _ => None,
                };
                Avatar::render_team(&row.label, asset, size)
            }
            Route::Channel { .. } => div()
                .size(px(size))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(icon_asset(
                    "assets/icons/hash.svg",
                    if size >= PREVIEW_AVATAR_PX { 18. } else { 16. },
                    hsla_to_rgb(colors.surface.blend(colors.secondary)),
                ))
                .into_any_element(),
            Route::DirectMessage { .. } => Avatar::render_sidebar_participants_on(
                conversation_avatars
                    .get(route_label)
                    .map(SidebarAvatar::participants)
                    .unwrap_or_default(),
                &row.label,
                size,
                colors.surface,
            ),
            _ => div()
                .w(px(size))
                .flex()
                .items_center()
                .justify_center()
                .child(chevron_right_icon(crate::views::list_secondary_ink()))
                .into_any_element(),
        }
    }
}

/// Keep logo actions separate from the surrounding conversation row.
fn team_logo_link<H: SidebarRowHost>(
    logo: AnyElement,
    row: &SidebarRow,
    id: &str,
    cx: &mut Context<H>,
) -> AnyElement {
    if !matches!(row.route, Route::Channel { .. }) {
        return logo;
    }
    let route = row.route.clone();
    div()
        .id(SharedString::from(format!("{id}-team-details")))
        .cursor_pointer()
        .tooltip(SidebarTooltip::single_line("Team details".into()))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.sidebar_open_conversation_team(route.clone(), cx);
        }))
        .child(logo)
        .into_any_element()
}

/// A header's disclosure chevron, at its right edge. Shown while collapsed;
/// revealed by hovering `group` while expanded.
pub(super) fn disclosure(collapsed: bool, group: SharedString) -> AnyElement {
    svg()
        .path(if collapsed {
            "assets/icons/chevron-right.svg"
        } else {
            "assets/icons/chevron-down.svg"
        })
        .size(px(HEADER_ICON_PX))
        .flex_shrink_0()
        .text_color(rgb(crate::views::list_secondary_ink()))
        .when(!collapsed, |chevron| chevron.opacity(0.6))
        .group_hover(group, |style| {
            style.opacity(1.).text_color(rgb(text_primary()))
        })
        .into_any_element()
}

/// What an empty list says while "Show unread only" is on, in either layout.
pub(super) const NO_UNREAD_CAPTION: &str = "No unread conversations";

/// The note an empty conversation list shows in its place.
pub(super) fn list_caption(text: &'static str) -> AnyElement {
    div()
        .flex_1()
        .px_2()
        .py_2()
        .text_size(typography::caption())
        .text_color(rgb(crate::views::list_secondary_ink()))
        .child(text)
        .into_any_element()
}

/// A list section's label ("Starred", "Recent") with the gap above it.
pub(super) fn section_header(title: &'static str) -> AnyElement {
    div()
        .flex_shrink_0()
        .pt(px(FIRST_SECTION_GAP_PX))
        .h(px(
            FIRST_SECTION_GAP_PX + typography::sidebar_px(SECTION_HEADER_PX)
        ))
        .flex()
        .items_center()
        .child(section_label(title))
        .into_any_element()
}

fn section_label(title: &'static str) -> AnyElement {
    div()
        .pl(px(ROW_INSET_PX))
        .text_size(typography::caption())
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(crate::views::list_secondary_ink()))
        .child(title)
        .into_any_element()
}

/// The image of a team, if it has one.
pub(super) fn team_asset<'a>(
    avatars: &'a HashMap<String, SidebarAvatar>,
    team_id: &str,
) -> Option<&'a str> {
    match avatars.get(&team_avatar_key(team_id)) {
        Some(SidebarAvatar::Team(asset)) => Some(asset.as_str()),
        _ => None,
    }
}

/// Icon helpers take packed RGB; sidebar row colors are resolved as `Hsla`.
fn hsla_to_rgb(color: Hsla) -> u32 {
    let rgba = color.to_rgb();
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u32;
    (channel(rgba.r) << 16) | (channel(rgba.g) << 8) | channel(rgba.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compose_icon_is_bundled() {
        use crate::app::assets::KbuiAssets;
        use gpui_kit::AssetSource;
        assert!(matches!(KbuiAssets.load(COMPOSE_ICON), Ok(Some(_))));
    }

    #[test]
    fn the_funnel_icons_are_bundled_and_its_tooltip_says_what_a_click_does() {
        use crate::app::assets::KbuiAssets;
        use gpui_kit::AssetSource;
        assert!(matches!(KbuiAssets.load(FUNNEL_ICON), Ok(Some(_))));
        let filled = crate::views::selected_icon(FUNNEL_ICON);
        assert_eq!(filled, "assets/icons/funnel-fill.svg");
        assert!(matches!(KbuiAssets.load(filled), Ok(Some(_))));
        assert_eq!(unread_filter_tooltip(false), "Show unread only");
        assert_eq!(unread_filter_tooltip(true), "Show all conversations");
    }

    #[test]
    fn mention_badges_read_differently_from_unread_counts() {
        assert_eq!(badge_label(1, true), "@");
        assert_eq!(badge_label(3, true), "@3");
        assert_eq!(badge_label(3, false), "3");
        assert_eq!(badge_label(120, false), "99+");
        assert_eq!(badge_label(120, true), "@99+");
    }

    #[test]
    fn muted_rows_keep_mentions_but_not_plain_unread() {
        let mut row = SidebarRow {
            label: "random".into(),
            team: None,
            unread_count: 4,
            mention_count: 0,
            route: Route::Channel {
                workspace_id: crate::domain::ids::WorkspaceId::new("ws"),
                channel_id: crate::domain::ids::ChannelId::new("c"),
            },
            preview: None,
            muted: true,
        };
        assert!(!RowActivity::of(&row).is_unread());
        row.mention_count = 1;
        assert!(RowActivity::of(&row).is_unread());
        row.muted = false;
        row.mention_count = 0;
        assert!(RowActivity::of(&row).is_unread());
    }
}

/// The Unread/All funnel (owner, 9 December 2026), clicked in a real window:
/// a click flips Show Unread Only through the same host call as the Recent
/// menu's "Show Unread Only" item (and, in the app, ⌥⌘3), so all three agree.
#[cfg(test)]
mod funnel_click_tests {
    use super::*;
    use gpui_kit::{TestAppContext, VisualTestContext};

    struct FunnelHost {
        width: f32,
        unread_only: bool,
        menu: Option<SidebarMenu>,
        focus: LayoutFocus,
        calls: Vec<bool>,
    }

    impl Render for FunnelHost {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let chrome = SidebarChrome {
                menu: self.menu,
                ..SidebarChrome::default()
            };
            div()
                .w(px(self.width))
                .h(px(400.))
                .child(Sidebar::render_list_head(
                    SidebarMode::Recent,
                    self.unread_only,
                    chrome,
                    &self.focus,
                    cx,
                ))
        }
    }

    impl SidebarRowHost for FunnelHost {
        fn sidebar_hide_hover_tooltip(&mut self, _: &mut Context<Self>) {}
        fn sidebar_navigate_to(&mut self, _: Route, _: &mut Window, _: &mut Context<Self>) {}
        fn sidebar_set_row_hovered(&mut self, _: String, _: bool, _: &mut Context<Self>) {}
        fn sidebar_open_conversation_team(&mut self, _: Route, _: &mut Context<Self>) {}
    }

    impl SidebarHost for FunnelHost {
        fn sidebar_open_team_details(
            &mut self,
            _: crate::domain::conversation::ConversationGroup,
            _: &mut Context<Self>,
        ) {
        }
        fn sidebar_show_updates(&mut self, _: &mut Window, _: &mut Context<Self>) {}
        fn sidebar_set_mode(&mut self, _: SidebarMode, _: &mut Context<Self>) {}
        fn sidebar_set_unread_only(&mut self, unread_only: bool, cx: &mut Context<Self>) {
            self.calls.push(unread_only);
            self.unread_only = unread_only;
            cx.notify();
        }
        fn sidebar_toggle_quick_switcher(&mut self, _: &mut Window, _: &mut Context<Self>) {}
        fn sidebar_open_new_chat(&mut self, _: &mut Window, _: &mut Context<Self>) {}
        fn sidebar_open_preferences(&mut self, _: &mut Window, _: &mut Context<Self>) {}
        fn sidebar_open_threads(&mut self, _: &mut Window, _: &mut Context<Self>) {}
        fn sidebar_open_saved(&mut self, _: &mut Window, _: &mut Context<Self>) {}
        fn sidebar_open_own_profile(&mut self, _: &mut Window, _: &mut Context<Self>) {}
        fn sidebar_toggle_menu(
            &mut self,
            menu: SidebarMenu,
            _: &mut Window,
            cx: &mut Context<Self>,
        ) {
            self.menu = (self.menu != Some(menu)).then_some(menu);
            cx.notify();
        }
        fn sidebar_close_menu(&mut self, _: bool, cx: &mut Context<Self>) {
            self.menu = None;
            cx.notify();
        }
        fn sidebar_show_hover_tooltip(&mut self, _: String, _: f32, _: f32, _: &mut Context<Self>) {
        }
        fn sidebar_toggle_section(&mut self, _: SidebarSectionId, _: &mut Context<Self>) {}
        fn sidebar_save_conversations_share(&mut self, _: Option<f32>, _: &mut Context<Self>) {}
        fn sidebar_reorder_section(
            &mut self,
            _: SidebarSectionId,
            _: SidebarSectionId,
            _: &mut Context<Self>,
        ) {
        }
        fn sidebar_navigate_history(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) {}
        fn sidebar_hovered_row(&self) -> Option<&str> {
            None
        }
    }

    fn fixture(
        cx: &mut TestAppContext,
        unread_only: bool,
    ) -> (gpui_kit::Entity<FunnelHost>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let (host, cx) = cx.add_window_view(|_, cx| FunnelHost {
            width: 280.,
            unread_only,
            menu: None,
            focus: LayoutFocus::new(cx),
            calls: Vec::new(),
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        (host, cx)
    }

    fn click(cx: &mut VisualTestContext, selector: &'static str) {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        let bounds = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is not on screen"));
        cx.simulate_click(bounds.center(), Default::default());
    }

    #[gpui_kit::test]
    fn each_click_on_the_funnel_flips_unread_only(cx: &mut TestAppContext) {
        let (host, cx) = fixture(cx, false);
        click(cx, "sidebar-unread-filter");
        cx.update(|_, cx| assert!(host.read(cx).unread_only));
        click(cx, "sidebar-unread-filter");
        cx.update(|_, cx| assert!(!host.read(cx).unread_only));
        click(cx, "sidebar-unread-filter");
        cx.update(|_, cx| {
            let host = host.read(cx);
            assert!(host.unread_only);
            assert_eq!(host.calls, vec![true, false, true]);
            // The funnel never opens the Recent menu.
            assert_eq!(host.menu, None);
        });
    }

    /// Turned on from the Recent menu, the funnel shows it on: its next click
    /// turns it off, and the menu item then turns it on again. Every change
    /// goes through the one host call.
    #[gpui_kit::test]
    fn the_funnel_and_the_menu_item_work_the_same_setting(cx: &mut TestAppContext) {
        let (host, cx) = fixture(cx, false);
        // The menu: Sort by Recent, Group by Team, a separator, then Show
        // Unread Only at entry 3.
        host.update(cx, |host, cx| {
            host.menu = Some(SidebarMenu::Order);
            cx.notify();
        });
        click(cx, "sidebar-order-menu-item-3");
        cx.update(|_, cx| {
            assert!(host.read(cx).unread_only);
            assert_eq!(host.read(cx).menu, None);
        });
        click(cx, "sidebar-unread-filter");
        cx.update(|_, cx| assert!(!host.read(cx).unread_only));
        host.update(cx, |host, cx| {
            host.menu = Some(SidebarMenu::Order);
            cx.notify();
        });
        click(cx, "sidebar-order-menu-item-3");
        cx.update(|_, cx| {
            assert!(host.read(cx).unread_only);
            assert_eq!(host.read(cx).calls, vec![true, false, true]);
        });
    }

    /// Started with unread-only already on (as saved), a click turns it off.
    #[gpui_kit::test]
    fn a_saved_unread_only_is_turned_off_by_one_click(cx: &mut TestAppContext) {
        let (host, cx) = fixture(cx, true);
        click(cx, "sidebar-unread-filter");
        cx.update(|_, cx| assert_eq!(host.read(cx).calls, vec![false]));
    }

    /// The funnel is the compose button's size and sits just left of it.
    #[gpui_kit::test]
    fn the_funnel_matches_compose_and_sits_left_of_it(cx: &mut TestAppContext) {
        let (_host, cx) = fixture(cx, false);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        let funnel = cx.debug_bounds("sidebar-unread-filter").unwrap();
        assert_eq!(funnel.size.width, px(32.));
        assert_eq!(funnel.size.height, px(30.));
        // The head is 280 wide: compose takes its last 32, then a 6 gap.
        assert_eq!(funnel.right(), px(280. - 32. - 6.));
    }

    /// In the narrowest list (a 160 sidebar less its padding), "Recent"
    /// shortens rather than running under the funnel, which keeps its full
    /// size; at a roomy width nothing shortens.
    #[gpui_kit::test]
    fn recent_never_runs_under_the_funnel(cx: &mut TestAppContext) {
        let (host, cx) = fixture(cx, true);
        for width in [160. - 2. * SIDEBAR_PADDING_PX, 280.] {
            host.update(cx, |host, cx| {
                host.width = width;
                cx.notify();
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
            let view = cx.debug_bounds("sidebar-list-view").unwrap();
            let funnel = cx.debug_bounds("sidebar-unread-filter").unwrap();
            assert!(
                view.right() <= funnel.left(),
                "{width}: {view:?} {funnel:?}"
            );
            assert_eq!(funnel.size.width, px(32.), "{width}");
            assert_eq!(funnel.right(), px(width - 32. - 6.), "{width}");
        }
    }
}

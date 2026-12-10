//! Sidebar rows in the Previews style: a 32px lead beside two lines, the
//! conversation and its time on top, the newest message (or what is happening
//! now: typing, a draft, a failed send) and the unread badge below. Selection,
//! hover and unread use the compact rows' `RowColors` and `RowActivity`, so
//! both styles read alike.
use super::{RowActivity, RowColors, SidebarRowHost};
use crate::views::typography;
use crate::{
    domain::route::Route,
    models::{sidebar_model::SidebarRow, sidebar_preview::PreviewLive},
    util::formatting::{sidebar_time_label, sidebar_time_label_compact},
    views::truncated_line::{Segment, TruncatedLine},
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, px, rgb, svg,
};

/// Two text lines of 18 and 16px, 1px apart, centered beside the 32px lead.
// Slackbase: one step larger, like the compact rows.
pub(super) const PREVIEW_ROW_HEIGHT_PX: f32 = 60.;
pub(super) const PREVIEW_AVATAR_PX: f32 = 36.;
const TITLE_TEXT_PX: f32 = 14.;
const TITLE_LINE_PX: f32 = 19.;
const PREVIEW_TEXT_PX: f32 = 13.;
const PREVIEW_LINE_PX: f32 = 17.;
const TIME_TEXT_PX: f32 = 11.;

pub(super) struct PreviewRow<'a> {
    pub row: &'a SidebarRow,
    /// Element id; also the hover key handed to the host.
    pub id: String,
    /// The title: name first, then anything that may truncate before it.
    pub title: Vec<Segment>,
    /// 32px avatar or mark, already rendered on the row's surface.
    pub lead: AnyElement,
    pub colors: &'a RowColors,
    pub selected: bool,
    /// Shown instead of the newest message.
    pub live: Option<&'a PreviewLive>,
    /// Short times ("10:30", "Thu") for a sidebar narrower than Previews prefer.
    pub compact_time: bool,
}

impl PreviewRow<'_> {
    pub fn render<H: SidebarRowHost>(self, cx: &mut Context<H>) -> AnyElement {
        let Self {
            row,
            id,
            title,
            lead,
            colors,
            selected,
            live,
            compact_time,
        } = self;
        let activity = RowActivity::of(row);
        let unread = activity.is_unread() && !selected;
        let time = row
            .preview
            .as_ref()
            .and_then(|preview| preview.timestamp_ms)
            .and_then(if compact_time {
                sidebar_time_label_compact
            } else {
                sidebar_time_label
            });
        let (preview_line, italic) = preview_line(row, live, colors, unread, selected);
        let hover_id = id.clone();
        let route: Route = row.route.clone();
        div()
            .id(SharedString::from(id))
            .h(px(typography::sidebar_px(PREVIEW_ROW_HEIGHT_PX)))
            .w_full()
            .flex_shrink_0()
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(px(8.))
            .cursor_pointer()
            .when_some(colors.background, |row, background| row.bg(background))
            .when(colors.raised, |row| {
                row.shadow(crate::views::sidebar_card_shadow())
            })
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
                    .size(px(PREVIEW_AVATAR_PX))
                    .flex_shrink_0()
                    .child(lead),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .h(px(typography::sidebar_px(TITLE_LINE_PX)))
                            .flex()
                            .items_center()
                            // Tight, so the time gives way before the name does.
                            .gap(px(4.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(typography::font_px(TITLE_TEXT_PX))
                                    .line_height(typography::font_px(TITLE_LINE_PX))
                                    .child(TruncatedLine::new(title)),
                            )
                            .when(activity.is_muted(), |line| {
                                line.child(super::muted_mark(colors.secondary))
                            })
                            .when_some(time, |line, time| {
                                line.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_size(typography::font_px(TIME_TEXT_PX))
                                        .line_height(typography::font_px(TITLE_LINE_PX))
                                        .text_color(colors.secondary)
                                        .child(time),
                                )
                            }),
                    )
                    .child(
                        div()
                            .h(px(typography::sidebar_px(PREVIEW_LINE_PX)))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .flex()
                                    .items_center()
                                    .gap(px(3.))
                                    .text_size(typography::font_px(PREVIEW_TEXT_PX))
                                    .line_height(typography::font_px(PREVIEW_LINE_PX))
                                    .when(italic, |line| line.italic())
                                    .when(matches!(live, Some(PreviewLive::NotSent)), |line| {
                                        if selected {
                                            line.child(not_sent_chip(colors.primary))
                                        } else {
                                            line.child(
                                                svg()
                                                    .path(NOT_SENT_ICON)
                                                    .size(px(12.))
                                                    .flex_shrink_0()
                                                    .text_color(colors.danger),
                                            )
                                        }
                                    })
                                    .child(div().flex_1().min_w(px(0.)).children(preview_line)),
                            )
                            .when_some(activity.indicator(selected), |line, indicator| {
                                line.child(indicator)
                            }),
                    ),
            )
            .into_any_element()
    }
}

const NOT_SENT_ICON: &str = "assets/icons/alert-triangle.svg";
/// Found by tests through `debug_bounds`.
pub(super) const NOT_SENT_CHIP_SELECTOR: &str = "sidebar-not-sent-chip";

/// "Not sent" on the open row. No red reads on its orange fill (or the
/// grey one behind other windows), so the failure is a small red chip with
/// white words and the warning mark: AA on any fill, still plainly an error.
/// Its outline is the row's own text colour (`outline`), so the chip stands
/// apart even where its red is close to the row's fill.
fn not_sent_chip(outline: Hsla) -> AnyElement {
    let (ink, fill) = crate::views::not_sent_chip_colors();
    div()
        .debug_selector(|| NOT_SENT_CHIP_SELECTOR.into())
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(3.))
        .px(px(5.))
        .rounded(px(4.))
        .border_1()
        .border_color(outline)
        // Words 2px shorter than the line, inside a 1px outline: the chip is
        // the line's height (within half a pixel at the smallest text size).
        .line_height(typography::font_px(PREVIEW_LINE_PX - 2.))
        .bg(rgb(fill))
        .text_color(rgb(ink))
        .font_weight(FontWeight::SEMIBOLD)
        .child(
            svg()
                .path(NOT_SENT_ICON)
                .size(px(11.))
                .flex_shrink_0()
                .text_color(rgb(ink)),
        )
        .child("Not sent")
        .into_any_element()
}

/// The second line and whether it is set in italics (typing). Live states
/// replace the newest message; on the open row "Not sent" is a chip instead.
fn preview_line(
    row: &SidebarRow,
    live: Option<&PreviewLive>,
    colors: &RowColors,
    unread: bool,
    selected: bool,
) -> (Option<TruncatedLine>, bool) {
    let segment = |text: String, color: Hsla, weight: FontWeight| Segment {
        text,
        color,
        weight,
    };
    match live {
        Some(PreviewLive::Typing(text)) => (
            Some(TruncatedLine::new(vec![segment(
                text.clone(),
                colors.secondary,
                FontWeight::NORMAL,
            )])),
            true,
        ),
        Some(PreviewLive::Draft(text)) => (
            Some(TruncatedLine::new(vec![
                segment("Draft: ".to_string(), colors.draft, FontWeight::MEDIUM),
                segment(text.clone(), colors.secondary, FontWeight::NORMAL),
            ])),
            false,
        ),
        Some(PreviewLive::NotSent) if selected => (None, false),
        Some(PreviewLive::NotSent) => (
            Some(TruncatedLine::new(vec![segment(
                "Not sent".to_string(),
                colors.danger,
                FontWeight::MEDIUM,
            )])),
            false,
        ),
        None => {
            // Unread messages read in full contrast, like the title above them.
            let body_color = if unread {
                colors.primary
            } else {
                colors.secondary
            };
            let line = row.preview.as_ref().map(|preview| {
                TruncatedLine::new(
                    preview
                        .prefix
                        .iter()
                        .map(|prefix| segment(prefix.clone(), body_color, FontWeight::MEDIUM))
                        .chain(std::iter::once(segment(
                            preview.text.clone(),
                            body_color,
                            FontWeight::NORMAL,
                        )))
                        .collect(),
                )
            });
            (line, false)
        }
    }
}

/// Title segments: the name, semibold while unread, then a
/// secondary suffix (the team of an ambiguous channel) that truncates first.
pub(super) fn title_segments(
    label: String,
    suffix: Option<String>,
    colors: &RowColors,
    emphasized: bool,
) -> Vec<Segment> {
    std::iter::once(Segment {
        text: label,
        color: colors.primary,
        weight: if emphasized {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        },
    })
    .chain(suffix.map(|suffix| Segment {
        text: format!("  {suffix}"),
        color: colors.secondary,
        weight: FontWeight::NORMAL,
    }))
    .collect()
}

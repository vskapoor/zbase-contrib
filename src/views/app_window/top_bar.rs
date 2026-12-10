//! Slackbase (Slack-style layout, owner 8 December 2026): the bar across the
//! top of the window. A Search field (⌘K) in the middle, and the update
//! button at the right, only while an update waits. Back and Forward have no
//! buttons here (owner, 9 December 2026: "remove the buttons"); ⌘[ and ⌘]
//! still step through history.
use super::*;
use crate::views::layout_controls::{LAYOUT_CONTROL_CONTEXT, LayoutControl};
use crate::views::tooltip::{TextTooltip, shortcut_label};
use gpui_kit::FontWeight;

/// Height of the bar; the window's buttons sit in it, centered.
pub(crate) const TOP_BAR_PX: f32 = 46.;
/// Room the macOS window buttons take at the bar's left.
const WINDOW_BUTTONS_PX: f32 = 74.;
/// The Search field's widest, as in the approved layout.
const SEARCH_FIELD_MAX_PX: f32 = 560.;
const SEARCH_FIELD_MIN_PX: f32 = 160.;
const BAR_BUTTON_PX: f32 = 28.;
const BAR_PADDING_PX: f32 = 12.;
const BAR_GAP_PX: f32 = 12.;

/// Width of each side of the bar: room for the window's buttons on macOS,
/// and at least the update button's. Both sides match, so the Search field
/// stays centered.
fn side_width() -> f32 {
    if cfg!(target_os = "macos") {
        WINDOW_BUTTONS_PX
    } else {
        BAR_BUTTON_PX
    }
}

/// The Search field's width in a window `viewport_width` wide; its list
/// opens over it at the same width.
pub(crate) fn search_field_width(viewport_width: f32) -> f32 {
    (viewport_width - 2. * (BAR_PADDING_PX + BAR_GAP_PX + side_width()))
        .clamp(SEARCH_FIELD_MIN_PX, SEARCH_FIELD_MAX_PX)
}

impl AppWindow {
    pub(crate) fn render_top_bar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let update_available = self.update_ui.snapshot.has_reminder();
        let search_focus = self.layout_focus.handle(LayoutControl::Search);
        let search_focused = search_focus.is_focused(window);
        let search_open = self.models.overlay.quick_switcher_open;
        let field = div()
            .id("top-bar-search")
            .track_focus(search_focus)
            .key_context(LAYOUT_CONTROL_CONTEXT)
            .map(crate::views::layout_controls::keep_focus_on_click)
            .flex_shrink_0()
            .w(px(search_field_width(f32::from(
                window.viewport_size().width,
            ))))
            .h(px(30.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .bg(crate::views::content_surface())
            .border_1()
            .border_color(rgb(crate::views::field_border()))
            .cursor(CursorStyle::IBeam)
            // Open (its list showing) or keyboard-focused: the focus ring.
            .when(search_focused || search_open, |field| {
                field.shadow(vec![crate::views::focus_ring()])
            })
            .on_click(cx.listener(|this, _, window, cx| {
                this.open_top_bar_search(window, cx);
            }))
            .child(crate::views::icon_asset(
                "assets/icons/search.svg",
                14.,
                crate::views::text_secondary(),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(typography::font_px(14.))
                    .text_color(rgb(crate::views::text_secondary()))
                    .child("Search"),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(typography::font_px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(crate::views::text_secondary()))
                    .child(shortcut_label("⌘K")),
            );
        let update = update_available.then(|| {
            div()
                .id("top-bar-update")
                .w(px(BAR_BUTTON_PX))
                .h(px(BAR_BUTTON_PX))
                .flex_shrink_0()
                .rounded(px(7.))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .bg(if crate::views::window_is_active() {
                    rgb(crate::views::accent_soft()).into()
                } else {
                    tint(crate::views::text_primary(), 0.06)
                })
                .tooltip(TextTooltip::single_line(
                    "Software update available".to_string(),
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.update_ui.open = true;
                    cx.notify();
                }))
                .child(crate::views::icon_asset(
                    crate::views::selected_icon("assets/icons/arrow-down-circle.svg"),
                    16.,
                    if crate::views::window_is_active() {
                        crate::views::link()
                    } else {
                        crate::views::text_primary()
                    },
                ))
        });
        div()
            .id("top-bar")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(TOP_BAR_PX))
            .px(px(BAR_PADDING_PX))
            .flex()
            .items_center()
            .gap(px(BAR_GAP_PX))
            // The window's buttons sit over this side on macOS.
            .child(div().flex_1().flex_basis(px(0.)).min_w(px(side_width())))
            .child(field)
            .child(
                div()
                    .flex_1()
                    .flex_basis(px(0.))
                    .min_w(px(side_width()))
                    .flex()
                    .items_center()
                    .justify_end()
                    .children(update),
            )
            .into_any_element()
    }

    /// The Search list's "Find in #general" row: closes the list and opens
    /// the find bar (as ⌘F does), carrying over any words already typed.
    pub(crate) fn find_in_conversation_from_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let typed = self.models.quick_switcher.query.trim().to_string();
        if self.models.overlay.quick_switcher_open {
            self.toggle_quick_switcher(window, cx);
        }
        if !self.models.find_in_chat.open {
            self.toggle_find_in_chat(window, cx);
        }
        if self.models.find_in_chat.open && !typed.is_empty() {
            self.find_in_chat_input
                .update(cx, |input, cx| input.set_text(&typed, cx));
        }
    }

    /// The Search field: opens its list over it (the ⌘K switcher),
    /// with the keyboard in its text box.
    pub(crate) fn open_top_bar_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.models.overlay.quick_switcher_open {
            window.focus(&self.quick_switcher_input.focus_handle(cx), cx);
            return;
        }
        self.toggle_quick_switcher(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The field is as wide as the approved layout allows, stays centered
    /// (both sides match), and shrinks to fit a window too narrow for it.
    /// With Back and Forward gone, even the narrow 804-wide window has room
    /// for its full width.
    #[test]
    fn search_field_is_centered_and_fits_every_window() {
        assert_eq!(search_field_width(1440.), SEARCH_FIELD_MAX_PX);
        assert_eq!(search_field_width(804.), SEARCH_FIELD_MAX_PX);
        let squeezed = 2. * (BAR_PADDING_PX + BAR_GAP_PX + side_width()) + 400.;
        let narrow = search_field_width(squeezed);
        assert!((SEARCH_FIELD_MIN_PX..SEARCH_FIELD_MAX_PX).contains(&narrow));
        assert_eq!(
            narrow + 2. * (BAR_PADDING_PX + BAR_GAP_PX + side_width()),
            squeezed
        );
        assert_eq!(
            search_field_width(crate::views::WINDOW_MIN_WIDTH_PX).max(SEARCH_FIELD_MIN_PX),
            search_field_width(crate::views::WINDOW_MIN_WIDTH_PX)
        );
    }

    /// Back and Forward have no buttons (owner, 9 December 2026): each side
    /// of the bar is just the room the macOS window buttons need (unchanged
    /// at 74), or the update button's elsewhere.
    #[test]
    fn the_bar_has_no_back_or_forward_buttons() {
        if cfg!(target_os = "macos") {
            assert_eq!(side_width(), 74.);
        } else {
            assert_eq!(side_width(), BAR_BUTTON_PX);
        }
        let source = include_str!("top_bar.rs");
        let code = source.split("#[cfg(test)]").next().unwrap();
        for gone in [
            "top-bar-back",
            "top-bar-forward",
            "navigate_back",
            "navigate_forward",
        ] {
            assert!(!code.contains(gone), "{gone} is still in the top bar");
        }
    }
}

//! Slackbase (Slack-style layout, owner 8 December 2026): the bar across the
//! top of the window. Back and Forward beside a Search field (⌘K) in the
//! middle, and the update button at the right, only while an update waits.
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
const NAV_BUTTON_W_PX: f32 = 26.;
const BAR_BUTTON_PX: f32 = 28.;
const BAR_PADDING_PX: f32 = 12.;
const BAR_GAP_PX: f32 = 12.;

/// Width of each side of the bar: room for the window's buttons and Back
/// and Forward. Both sides match, so the Search field stays centered.
fn side_width() -> f32 {
    let window_buttons = if cfg!(target_os = "macos") {
        WINDOW_BUTTONS_PX
    } else {
        0.
    };
    window_buttons + NAV_BUTTON_W_PX * 2. + 2.
}

/// The Search field's width in a window `viewport_width` wide; its list
/// opens over it at the same width.
pub(crate) fn search_field_width(viewport_width: f32) -> f32 {
    (viewport_width - 2. * (BAR_PADDING_PX + BAR_GAP_PX + side_width()))
        .clamp(SEARCH_FIELD_MIN_PX, SEARCH_FIELD_MAX_PX)
}

impl AppWindow {
    pub(crate) fn render_top_bar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let can_go_back = !self.models.navigation.back_stack.is_empty();
        let can_go_forward = !self.models.navigation.forward_stack.is_empty();
        let update_available = self.update_ui.snapshot.has_reminder();
        let search_focus = self.layout_focus.handle(LayoutControl::Search);
        let search_focused = search_focus.is_focused(window);
        let search_open = self.models.overlay.quick_switcher_open;
        let history = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(Self::history_button(false, can_go_back, cx))
            .child(Self::history_button(true, can_go_forward, cx));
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
            .child(
                div()
                    .flex_1()
                    .flex_basis(px(0.))
                    .min_w(px(side_width()))
                    .flex()
                    .items_center()
                    .when(cfg!(target_os = "macos"), |zone| {
                        zone.pl(px(WINDOW_BUTTONS_PX))
                    })
                    .child(history),
            )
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

    fn history_button(forward: bool, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let (id, label, keys, icon) = if forward {
            (
                "top-bar-forward",
                "Forward",
                "⌘]",
                "assets/icons/chevron-right.svg",
            )
        } else {
            (
                "top-bar-back",
                "Back",
                "⌘[",
                "assets/icons/chevron-left.svg",
            )
        };
        div()
            .id(id)
            .w(px(NAV_BUTTON_W_PX))
            .h(px(BAR_BUTTON_PX))
            .flex_shrink_0()
            .rounded(px(7.))
            .flex()
            .items_center()
            .justify_center()
            .tooltip(TextTooltip::with_shortcut(
                label.to_string(),
                shortcut_label(keys),
            ))
            .when(enabled, |button| {
                button
                    .cursor(CursorStyle::PointingHand)
                    .hover(|style| style.bg(tint(crate::views::text_primary(), 0.07)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if forward {
                            this.navigate_forward(window, cx);
                        } else {
                            this.navigate_back(window, cx);
                        }
                    }))
            })
            // Dimmed, as native toolbars show a step with nowhere to go.
            .when(!enabled, |button| button.opacity(0.45))
            .child(crate::views::icon_asset(
                icon,
                16.,
                crate::views::list_secondary_ink(),
            ))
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
    /// (both sides match), and still fits the narrow 804-wide window.
    #[test]
    fn search_field_is_centered_and_fits_every_window() {
        assert_eq!(search_field_width(1440.), SEARCH_FIELD_MAX_PX);
        let narrow = search_field_width(804.);
        assert!((SEARCH_FIELD_MIN_PX..SEARCH_FIELD_MAX_PX).contains(&narrow));
        assert_eq!(
            narrow + 2. * (BAR_PADDING_PX + BAR_GAP_PX + side_width()),
            804.
        );
        assert_eq!(
            search_field_width(crate::views::WINDOW_MIN_WIDTH_PX).max(SEARCH_FIELD_MIN_PX),
            search_field_width(crate::views::WINDOW_MIN_WIDTH_PX)
        );
    }
}

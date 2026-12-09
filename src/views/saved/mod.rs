//! Slackbase: the Saved view. Messages the person saved for later, newest
//! saved first: who sent each, where, when and its text, read from this
//! computer or Keybase when shown. Clicking one opens it in its conversation.
//! A message that can't be read now says so; it is never left out.

use crate::{
    models::{
        AppModels,
        saved_messages::{SavedRow, SavedRowState, row_label},
    },
    views::{
        app_window::AppWindow, border, chat_message_preview::render_chat_message_preview,
        empty_state, page_header, panel_surface, secondary_button, text_primary, text_secondary,
        tint, typography,
    },
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, CursorStyle, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

pub const SAVED_TITLE: &str = "Saved";
pub const SAVED_SUBTITLE: &str = "Messages you saved for later · kept on this Mac only";
pub const SAVED_ICON: &str = "assets/icons/bookmark.svg";
pub const NO_SAVED_TITLE: &str = "No saved messages";
pub const NO_SAVED_BODY: &str = "Choose Save for later from a message's More menu to keep it here.";
pub const LOADING_ROW: &str = "Loading message…";
pub const LOADING_SAVED: &str = "Loading saved messages…";
pub const UNAVAILABLE_ROW: &str = "This message couldn't be loaded right now.";

#[derive(Default)]
pub struct SavedView;

impl SavedView {
    pub fn render(&self, models: &AppModels, cx: &mut Context<AppWindow>) -> AnyElement {
        let rows = &models.saved_rows;
        // "Try again" also frees a row whose answer never came.
        let any_unavailable = rows.iter().any(|row| {
            matches!(
                row.state,
                SavedRowState::Unavailable | SavedRowState::Loading
            )
        });
        let body: AnyElement = if models.app.current_user_id.is_none() {
            // The account isn't known yet: its saves can't be read, which is
            // not the same as having none.
            div()
                .py(px(32.))
                .flex()
                .justify_center()
                .text_size(typography::label())
                .text_color(rgb(text_secondary()))
                .child(LOADING_SAVED)
                .into_any_element()
        } else if rows.is_empty() {
            empty_state(SAVED_ICON, NO_SAVED_TITLE, Some(NO_SAVED_BODY.to_string()))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .children(
                    rows.iter()
                        .enumerate()
                        .map(|(index, row)| Self::render_row(index, row, models, cx)),
                )
                .into_any_element()
        };
        let try_again = any_unavailable.then(|| {
            secondary_button("saved-try-again", "Try again")
                .on_click(cx.listener(|this, _, _, cx| this.retry_saved_messages(cx)))
                .into_any_element()
        });

        div()
            .flex_1()
            .h_full()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(page_header(SAVED_TITLE, None, try_again))
            .child(
                div()
                    .px(px(24.))
                    .pt(px(8.))
                    .text_size(typography::caption())
                    .text_color(rgb(text_secondary()))
                    .child(SAVED_SUBTITLE),
            )
            .child(
                div()
                    .id("saved-view-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .scrollbar_width(px(8.))
                    .px(px(24.))
                    .py(px(16.))
                    .child(body),
            )
            .into_any_element()
    }

    fn render_row(
        index: usize,
        row: &SavedRow,
        models: &AppModels,
        cx: &mut Context<AppWindow>,
    ) -> AnyElement {
        let conversation_id = row.saved.conversation_id.clone();
        let message_id = row.saved.message_id.clone();
        let content: AnyElement = match &row.state {
            SavedRowState::Loaded(preview) => render_chat_message_preview(
                preview,
                SharedString::from(format!("saved-row-{index}-preview")),
            )
            .into_any_element(),
            SavedRowState::Loading => Self::line(None, LOADING_ROW),
            SavedRowState::Unavailable => Self::line(
                models.conversation_location_label(&row.saved.conversation_id),
                UNAVAILABLE_ROW,
            ),
        };
        // An unavailable one still opens its conversation, where it may load.
        let open = !matches!(row.state, SavedRowState::Loading);
        let remove = {
            let conversation_id = conversation_id.clone();
            let message_id = message_id.clone();
            secondary_button(
                SharedString::from(format!("saved-remove-{index}")),
                "Remove",
            )
            .tooltip(crate::views::tooltip::TextTooltip::single_line(
                "Remove from saved".to_string(),
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.set_message_saved(&conversation_id, &message_id, false, cx);
            }))
        };

        div()
            .id(SharedString::from(format!("saved-row-{index}")))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(border()))
            .bg(panel_surface())
            .p(px(14.))
            .flex()
            .items_start()
            .gap(px(12.))
            .tooltip(crate::views::tooltip::TextTooltip::single_line(row_label(
                row,
            )))
            .when(open, |card| {
                card.cursor(CursorStyle::PointingHand)
                    .hover(|style| style.bg(tint(text_primary(), 0.04)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_saved_message(
                            conversation_id.clone(),
                            message_id.clone(),
                            window,
                            cx,
                        );
                    }))
            })
            .child(div().flex_1().min_w(px(0.)).child(content))
            .child(div().flex_shrink_0().child(remove))
            .into_any_element()
    }

    /// A row's text when the message itself isn't shown: where it was, if
    /// known, and what happened.
    fn line(location: Option<String>, text: &'static str) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .when_some(location, |line, location| {
                line.child(
                    div()
                        .text_size(typography::label())
                        .text_color(rgb(text_primary()))
                        .child(location),
                )
            })
            .child(
                div()
                    .text_size(typography::label())
                    .text_color(rgb(text_secondary()))
                    .child(text),
            )
            .into_any_element()
    }
}

//! G3: the Threads view. Every thread the person is in, as Slack lists them:
//! one card per thread with its conversation, the first message, the last two
//! replies and a reply box that opens the thread. Reading only; nothing here
//! sends anything.

use crate::{
    domain::message::{ChatMessagePreview, MessageRecord},
    models::{
        AppModels,
        threads_inbox::{MORE_THREADS_LINE, ThreadsInboxItem, ThreadsScreen},
    },
    views::{
        accent, app_window::AppWindow, border, chat_message_preview::render_chat_message_preview,
        empty_state, field_bg, field_border, page_header, panel_surface, primary_button,
        secondary_button, text_primary, text_secondary, tint, typography,
    },
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, CursorStyle, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, px, rgb,
};

pub const THREADS_TITLE: &str = "Threads";
pub const THREADS_SUBTITLE: &str =
    "Threads you started, replied to, or were mentioned in · new replies first";
pub const COVERAGE_LINE: &str = "Covers conversations Zbase has loaded on this computer.";
pub const LOADING_LINE: &str = "Loading threads…";
pub const NO_THREADS_TITLE: &str = "No threads yet";
pub const NO_THREADS_BODY: &str =
    "Threads you start, reply to, or are mentioned in will show up here.";
pub const COULD_NOT_LOAD_TITLE: &str = "Couldn't load threads";
pub const COULD_NOT_LOAD_BODY: &str = "Zbase couldn't read your threads on this computer. Nothing is missing from your conversations.";
pub const THREAD_ICON: &str = "assets/icons/thread.svg";

/// Replies shown under the first message on each card, newest last.
const REPLIES_SHOWN: usize = 2;

#[derive(Default)]
pub struct ThreadsView;

impl ThreadsView {
    pub fn render(&self, models: &AppModels, cx: &mut Context<AppWindow>) -> AnyElement {
        let state = &models.threads_inbox;
        let body: AnyElement =
            match state.screen() {
                ThreadsScreen::Loading => div()
                    .py(px(32.))
                    .flex()
                    .justify_center()
                    .text_size(typography::label())
                    .text_color(rgb(text_secondary()))
                    .child(LOADING_LINE)
                    .into_any_element(),
                ThreadsScreen::CouldNotLoad => empty_state(
                    THREAD_ICON,
                    COULD_NOT_LOAD_TITLE,
                    Some(COULD_NOT_LOAD_BODY.to_string()),
                )
                .child(div().mt(px(12.)).child(
                    primary_button("threads-try-again", "Try again").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.retry_threads_inbox(cx);
                        },
                    )),
                ))
                .into_any_element(),
                // E3: say what the list covers here too, where an empty list
                // could otherwise read as "you are in no threads anywhere".
                ThreadsScreen::NoThreadsYet => div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(empty_state(
                        THREAD_ICON,
                        NO_THREADS_TITLE,
                        Some(NO_THREADS_BODY.to_string()),
                    ))
                    .child(
                        div()
                            .flex()
                            .justify_center()
                            .child(Self::note(COVERAGE_LINE)),
                    )
                    .into_any_element(),
                ThreadsScreen::List { failed_line } => {
                    let more = matches!(
                        state,
                        crate::models::threads_inbox::ThreadsInboxState::Loaded { more: true, .. }
                    );
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .children(
                            state.threads().iter().enumerate().map(|(index, thread)| {
                                Self::render_card(index, thread, models, cx)
                            }),
                        )
                        .when_some(failed_line, |list, line| list.child(Self::note(line)))
                        .when(more, |list| list.child(Self::note(MORE_THREADS_LINE)))
                        .child(Self::note(COVERAGE_LINE))
                        .into_any_element()
                }
            };

        div()
            .flex_1()
            .h_full()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(page_header(THREADS_TITLE, None, None))
            .child(
                div()
                    .px(px(24.))
                    .pt(px(8.))
                    .text_size(typography::caption())
                    .text_color(rgb(text_secondary()))
                    .child(THREADS_SUBTITLE),
            )
            .child(
                div()
                    .id("threads-view-scroll")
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

    fn note(text: impl Into<SharedString>) -> AnyElement {
        div()
            .text_size(typography::caption())
            .text_color(rgb(text_secondary()))
            .child(text.into())
            .into_any_element()
    }

    fn render_card(
        index: usize,
        thread: &ThreadsInboxItem,
        models: &AppModels,
        cx: &mut Context<AppWindow>,
    ) -> AnyElement {
        let conversation_name = models
            .conversation_location_label(&thread.conversation_id)
            .unwrap_or_else(|| thread.conversation_id.0.clone());
        let shown_from = thread.replies.len().saturating_sub(REPLIES_SHOWN);
        let hidden = shown_from;
        let new_replies = thread.new_replies;

        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_w(px(0.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(typography::label())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(text_primary()))
                    .child(conversation_name.clone()),
            )
            .when(new_replies > 0, |row| {
                row.child(
                    div()
                        .flex_shrink_0()
                        .px(px(8.))
                        .rounded_full()
                        .bg(rgb(accent()))
                        .text_size(typography::caption())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xffffff))
                        .child(format!("{new_replies} new")),
                )
            })
            .child(
                secondary_button(SharedString::from(format!("threads-open-{index}")), "Open")
                    .on_click(open_listener(thread, cx)),
            );

        div()
            .id(SharedString::from(format!("threads-card-{index}")))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(if new_replies > 0 { accent() } else { border() }))
            .bg(panel_surface())
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(header)
            .child(render_chat_message_preview(
                &preview(&thread.root, models),
                SharedString::from(format!("threads-card-{index}-root")),
            ))
            .when(hidden > 0, |card| {
                card.child(
                    div()
                        .id(SharedString::from(format!("threads-more-{index}")))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(typography::label())
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(accent()))
                        .hover(|style| style.underline())
                        .on_click(open_listener(thread, cx))
                        .child(format!(
                            "Show {hidden} more {}",
                            if hidden == 1 { "reply" } else { "replies" }
                        )),
                )
            })
            .children(thread.replies[shown_from..].iter().enumerate().map(
                |(reply_index, reply)| {
                    div()
                        .pl(px(12.))
                        .child(render_chat_message_preview(
                            &preview(reply, models),
                            SharedString::from(format!("threads-card-{index}-reply-{reply_index}")),
                        ))
                        .into_any_element()
                },
            ))
            .child(
                div()
                    .id(SharedString::from(format!("threads-reply-{index}")))
                    .min_h(typography::font_px(32.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(field_border()))
                    .bg(rgb(field_bg()))
                    .cursor(CursorStyle::IBeam)
                    .hover(|style| style.bg(tint(text_primary(), 0.04)))
                    .text_size(typography::label())
                    .text_color(rgb(text_secondary()))
                    .on_click(open_listener(thread, cx))
                    .child("Reply…"),
            )
            .into_any_element()
    }
}

/// Click handler that opens this card's thread in its conversation (E5).
fn open_listener(
    thread: &ThreadsInboxItem,
    cx: &mut Context<AppWindow>,
) -> impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static {
    let conversation_id = thread.conversation_id.clone();
    let root_id = thread.root_id().clone();
    cx.listener(
        move |this: &mut AppWindow, _: &gpui_kit::ClickEvent, window, cx| {
            this.open_thread_from_threads(conversation_id.clone(), root_id.clone(), window, cx);
        },
    )
}

/// A message as the card shows it: who wrote it, when, and its text. The card
/// already names the conversation, so the preview does not repeat it.
fn preview(message: &MessageRecord, models: &AppModels) -> ChatMessagePreview {
    let display_name = models
        .quick_switcher_profile_names
        .get(&message.author_id.0.to_ascii_lowercase())
        .map(String::as_str)
        .unwrap_or("");
    ChatMessagePreview {
        author: crate::domain::user::shown_name(&message.author_id.0, display_name).to_string(),
        author_avatar: None,
        location: String::new(),
        excerpt: crate::views::timeline::message_excerpt(message, 280),
        timestamp_ms: message.timestamp_ms,
    }
}

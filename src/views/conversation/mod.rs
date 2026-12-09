use crate::views::typography;
use crate::{
    domain::{
        conversation::ConversationKind,
        pins::{PinnedItem, PinnedTarget},
    },
    models::{
        app_model::Connectivity, composer_model::ComposerModel,
        conversation_model::ConversationModel, find_in_chat_model::FindInChatModel,
        navigation_model::RightPaneMode, settings_model::SettingsModel,
        timeline_model::TimelineModel,
    },
    views::{
        accent, accent_soft,
        app_window::AppWindow,
        avatar::{Avatar, default_avatar_background, presence_label},
        chevron_down_icon, close_icon,
        composer::ComposerPanel,
        content_surface, glass_surface_dark, icon_asset,
        input::TextField,
        is_dark_theme,
        layout_controls::{
            LAYOUT_CONTROL_CONTEXT, LayoutControl, LayoutFocus, keep_focus_on_click,
        },
        pin_icon, search_icon, shell_border, subtle_surface, text_primary, text_secondary,
        timeline::TimelineList,
        tint,
        tooltip::{TextTooltip, shortcut_label},
    },
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Animation, AnimationExt, AnyElement, Context, CursorStyle, Entity, ExternalPaths, FontWeight,
    InteractiveElement, IntoElement, ListState, ParentElement, StatefulInteractiveElement, Styled,
    div, px, rgb,
};
use std::time::Duration;

#[derive(Default)]
pub struct ConversationView;

#[derive(Default)]
pub struct ConversationHeader;

impl ConversationView {
    #[expect(
        clippy::too_many_arguments,
        reason = "Keep the explicit inputs of this existing view API."
    )]
    pub fn render(
        &self,
        conversation: &ConversationModel,
        timeline: &TimelineModel,
        find_in_chat: &FindInChatModel,
        find_in_chat_input: &Entity<TextField>,
        composer: &ComposerModel,
        composer_input: &Entity<TextField>,
        composer_state: crate::views::composer::ComposerFieldState,
        right_pane: &RightPaneMode,
        timeline_list_state: &ListState,
        unseen_message_count: usize,
        show_jump_to_bottom: bool,
        settings: &SettingsModel,
        connectivity: &Connectivity,
        back_to_threads: bool,
        starred: Option<bool>,
        // Slackbase (Slack-style layout): the tab showing, the files list
        // for the Files tab, and the layout controls the keyboard can be on.
        tab: ConversationTab,
        files_body: Option<AnyElement>,
        focused: Option<LayoutControl>,
        layout_focus: &LayoutFocus,
        cx: &mut Context<AppWindow>,
    ) -> AnyElement {
        let reduced_motion = settings.reduced_motion;
        let files_body = files_body.filter(|_| tab == ConversationTab::Files);
        // Who is typing is unknown while disconnected; don't show stale news.
        let typing_label = timeline
            .typing_text
            .as_ref()
            .filter(|label| *connectivity == Connectivity::Online && !label.trim().is_empty());
        let show_jump = files_body.is_none() && (show_jump_to_bottom || unseen_message_count > 0);
        let jump_label = if unseen_message_count > 0 {
            format!(
                "{} new message{}",
                unseen_message_count,
                if unseen_message_count == 1 { "" } else { "s" }
            )
        } else {
            "Jump to latest".to_string()
        };
        let jump_pill = div()
            .id("conversation-jump-latest")
            .on_click(cx.listener(AppWindow::scroll_timeline_to_bottom))
            .on_mouse_move(cx.listener(|this, _, _, cx| {
                this.clear_hovered_message(cx);
                cx.stop_propagation();
            }))
            .rounded_full()
            .bg(glass_surface_dark().opacity(0.92))
            .border_1()
            .border_color(shell_border())
            .px_3()
            .py_1p5()
            .flex()
            .items_center()
            .gap_2()
            .text_size(typography::caption())
            .text_color(rgb(text_primary()))
            .hover(|s| s.bg(glass_surface_dark().opacity(0.98)))
            .child(chevron_down_icon(text_primary()))
            .child(jump_label);
        div()
            .id("conversation-view")
            .flex_1()
            .h_full()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_click(cx.listener(|this, _, window, cx| {
                if !this.any_text_selected(cx) {
                    this.restore_chat_focus(window, cx);
                }
            }))
            .drag_over::<ExternalPaths>(|style, _, _, _| {
                style
                    .bg(if is_dark_theme() {
                        tint(crate::views::main_bg(), 0.72)
                    } else {
                        tint(0xe8eef5, 0.70)
                    })
                    .border_2()
                    .border_color(rgb(accent()))
            })
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                let file_paths = paths.paths().to_vec();
                if !file_paths.is_empty() {
                    this.open_composer_file_upload_with_paths(file_paths, cx);
                }
            }))
            .child(ConversationHeader.render(
                conversation,
                right_pane,
                crate::catch_up::settings::catch_up_commands_available(&settings.catch_up),
                back_to_threads,
                starred,
                tab,
                focused,
                layout_focus,
                cx,
            ))
            .when_some(connection_banner(connectivity, cx), |container, banner| {
                container.child(banner)
            })
            .when_some(conversation.pinned_message.as_ref(), |container, pinned| {
                container.child(Self::render_pinned_banner(pinned, timeline.can_pin, cx))
            })
            .when(find_in_chat.open, |container| {
                container.child(Self::render_find_bar(find_in_chat, find_in_chat_input, cx))
            })
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .relative()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .map(|body| match files_body {
                        Some(files) => body.child(files),
                        None => body.child(TimelineList.render(
                            timeline,
                            timeline_list_state,
                            reduced_motion,
                            cx,
                        )),
                    })
                    .when(show_jump, |container| {
                        container.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom(px(8.))
                                .flex()
                                .justify_center()
                                .child(jump_pill),
                        )
                    }),
            )
            .when(conversation.can_post, |container| {
                container.child(ComposerPanel.render(
                    composer,
                    composer_input,
                    composer_state,
                    typing_label.map(|label| typing_indicator(label.clone(), reduced_motion)),
                    cx,
                ))
            })
            .when(!conversation.can_post, |container| {
                container.child(Self::render_join_bar(conversation, cx))
            })
            .into_any_element()
    }

    fn render_join_bar(
        conversation: &ConversationModel,
        cx: &mut Context<AppWindow>,
    ) -> AnyElement {
        let channel_label = conversation.summary.title.trim();
        let join_label = if channel_label.is_empty() {
            "Join Channel".to_string()
        } else {
            format!("Join #{channel_label}")
        };
        div()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(shell_border())
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(typography::body())
                    .text_color(rgb(text_secondary()))
                    .child("Join to send messages."),
            )
            .child(
                div()
                    .id("conversation-join-button")
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(accent()))
                    .text_size(typography::body())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(accent_soft())))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.join_current_channel(window, cx);
                    }))
                    .child(join_label),
            )
            .into_any_element()
    }

    fn render_find_bar(
        find_in_chat: &FindInChatModel,
        find_in_chat_input: &Entity<TextField>,
        cx: &mut Context<AppWindow>,
    ) -> AnyElement {
        let result_count = find_in_chat.results.len();
        let can_navigate = result_count > 0;
        let status = if find_in_chat.query.trim().is_empty() {
            "Type to search this conversation".to_string()
        } else if find_in_chat.loading {
            "Searching…".to_string()
        } else if result_count == 0 {
            "0 results".to_string()
        } else if let Some(selected) = find_in_chat.selected_index {
            format!("{} of {}", selected.saturating_add(1), result_count)
        } else {
            format!(
                "{} result{}",
                result_count,
                if result_count == 1 { "" } else { "s" }
            )
        };

        div()
            .id("conversation-find-bar")
            .px_3()
            .py_1p5()
            .flex()
            .items_center()
            .gap_2()
            .bg(rgb(accent_soft()))
            .child(search_icon(accent()))
            .child(
                div()
                    .id("conversation-find-input")
                    .flex_1()
                    .min_w(px(0.))
                    .on_click(cx.listener(AppWindow::focus_find_in_chat_input))
                    .child(find_in_chat_input.clone()),
            )
            .child(
                div()
                    .text_size(typography::caption())
                    .text_color(rgb(text_secondary()))
                    .child(status),
            )
            .children(
                [
                    (
                        "conversation-find-previous",
                        "Previous match",
                        "Shift+Enter",
                        "assets/icons/chevron-up.svg",
                        true,
                    ),
                    (
                        "conversation-find-next",
                        "Next match",
                        "Enter",
                        "assets/icons/chevron-down.svg",
                        false,
                    ),
                ]
                .into_iter()
                .map(|(id, label, shortcut, icon, previous)| {
                    div()
                        .id(id)
                        .w(px(22.))
                        .h(px(22.))
                        .flex_shrink_0()
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .opacity(if can_navigate { 1. } else { 0.35 })
                        .tooltip(TextTooltip::with_shortcut(label.into(), shortcut.into()))
                        .when(can_navigate, |button| {
                            button
                                .cursor(CursorStyle::PointingHand)
                                .hover(|style| style.bg(subtle_surface()))
                                .on_click(cx.listener(move |_, _, window, cx| {
                                    cx.stop_propagation();
                                    if previous {
                                        window.dispatch_action(
                                            Box::new(crate::app::commands::FindPrevMatch),
                                            cx,
                                        );
                                    } else {
                                        window.dispatch_action(
                                            Box::new(crate::app::commands::FindNextMatch),
                                            cx,
                                        );
                                    }
                                }))
                        })
                        .child(icon_asset(icon, 14., text_secondary()))
                }),
            )
            .child(
                div()
                    .id("conversation-find-close")
                    .w(px(22.))
                    .h(px(22.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(subtle_surface()))
                    .on_click(cx.listener(AppWindow::close_find_in_chat_click))
                    .child(close_icon(text_secondary())),
            )
            .into_any_element()
    }

    fn render_pinned_banner(
        pinned: &PinnedItem,
        can_unpin: bool,
        cx: &mut Context<AppWindow>,
    ) -> AnyElement {
        let preview_text = pinned
            .preview
            .as_ref()
            .and_then(|preview| preview.text.as_deref())
            .map(compact_pinned_preview_text)
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| "Pinned message".to_string());
        let is_message_pin = matches!(&pinned.target, PinnedTarget::Message { .. });
        div()
            .id("conversation-pinned-banner")
            .px_3()
            .py_1p5()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .bg(rgb(accent_soft()))
            .child(
                div()
                    .id("conversation-pinned-banner-open")
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap_2()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .on_click(cx.listener(AppWindow::jump_to_pinned_message))
                    .child(pin_icon(accent()))
                    .child(
                        div()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .text_size(typography::caption())
                            .text_color(rgb(text_secondary()))
                            .child(preview_text),
                    )
                    .when(!is_message_pin, |d| {
                        d.text_color(rgb(text_secondary()))
                            .child(div().text_size(typography::caption()).child("Unavailable"))
                    }),
            )
            // KB-S4: Unpin takes it off the banner for everyone; only offered
            // to people Keybase allows to pin. Dismiss (×) only hides it for you.
            .when(can_unpin, |banner| {
                banner.child(
                    div()
                        .id("conversation-pinned-banner-unpin")
                        .flex_none()
                        .px_2()
                        .py_0p5()
                        .rounded_full()
                        .text_size(typography::caption())
                        .text_color(rgb(text_primary()))
                        .hover(|s| s.bg(subtle_surface()))
                        .tooltip(TextTooltip::single_line("Unpin for everyone".to_string()))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.unpin_from_banner(cx);
                        }))
                        .child("Unpin"),
                )
            })
            .child(
                div()
                    .id("conversation-pinned-banner-dismiss")
                    .w(px(22.))
                    .h(px(22.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(subtle_surface()))
                    .on_click(cx.listener(AppWindow::dismiss_pinned_banner))
                    .child(close_icon(text_secondary())),
            )
            .into_any_element()
    }
}

pub(crate) const STAR_ICON: &str = "assets/icons/star.svg";
pub(crate) const STAR_FILLED_ICON: &str = "assets/icons/star-filled.svg";

/// KB-S2: the header star's icon, color and tooltip for `starred`.
fn star_look(starred: bool) -> (&'static str, u32, &'static str) {
    if starred {
        (STAR_FILLED_ICON, accent(), "Unstar conversation")
    } else {
        (STAR_ICON, text_secondary(), "Star conversation")
    }
}

fn compact_pinned_preview_text(raw: &str) -> String {
    let mut lines = raw.lines().map(str::trim).filter(|line| !line.is_empty());
    let mut preview_lines = Vec::new();
    for line in lines.by_ref().take(2) {
        preview_lines.push(line.to_string());
    }
    if preview_lines.is_empty() {
        return String::new();
    }
    let mut preview = preview_lines.join("\n");
    const MAX_CHARS: usize = 180;
    if preview.chars().count() > MAX_CHARS {
        preview = preview.chars().take(MAX_CHARS).collect::<String>();
        preview.push('…');
        return preview;
    }
    if lines.next().is_some() {
        preview.push('…');
    }
    preview
}

/// Slackbase: the conversation's name in the header, larger and bold.
const HEADER_TITLE_PX: f32 = 21.;
/// Side of the team or person mark beside the name.
const HEADER_MARK_PX: f32 = 40.;
/// Slackbase (Slack-style layout): the member faces' size, and how many show.
const FACE_PX: f32 = 22.;
const FACES_SHOWN: usize = 3;

/// Slackbase (Slack-style layout, owner 8 December 2026): the conversation's
/// view, picked by the tabs under its name. Every newly opened conversation
/// starts on Messages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConversationTab {
    #[default]
    Messages,
    Files,
}

/// One trailing header action. Members draws as stacked faces with the
/// count; Catch up as a labelled button.
struct HeaderAction {
    control: LayoutControl,
    label: &'static str,
    shortcut: &'static str,
    count: Option<u32>,
    active: bool,
    pane: RightPaneMode,
}

/// Slackbase (Slack-style layout): the header keeps Members (not in a 1:1)
/// and Catch up (only while "Summarize what I missed" is on). Find moved to
/// the top bar's Search, Files to the tabs, and details to the name.
fn header_actions(
    kind: &ConversationKind,
    member_count: u32,
    right_pane: &RightPaneMode,
    catch_up_available: bool,
) -> Vec<HeaderAction> {
    let mut actions = Vec::new();
    if !matches!(kind, ConversationKind::DirectMessage) {
        actions.push(HeaderAction {
            control: LayoutControl::Members,
            label: "Members",
            shortcut: "⇧⌘M",
            count: (member_count > 0).then_some(member_count),
            active: *right_pane == RightPaneMode::Members,
            pane: RightPaneMode::Members,
        });
    }
    if catch_up_available {
        actions.push(HeaderAction {
            control: LayoutControl::CatchUp,
            label: "Catch me up",
            shortcut: "⇧⌘U",
            count: None,
            active: *right_pane == RightPaneMode::CatchUp,
            pane: RightPaneMode::CatchUp,
        });
    }
    actions
}

/// What the conversation's name opens, and its tooltip: the details pane,
/// in every kind of conversation (the ⓘ button it replaces is gone).
fn title_opens(kind: &ConversationKind) -> (&'static str, RightPaneMode) {
    match kind {
        ConversationKind::Channel => ("Channel details", RightPaneMode::Details),
        _ => ("Conversation details", RightPaneMode::Details),
    }
}

/// The layout controls the conversation's header shows, in Tab order.
pub(crate) fn header_controls(
    kind: &ConversationKind,
    catch_up_available: bool,
) -> Vec<LayoutControl> {
    let mut controls = vec![LayoutControl::MessagesTab, LayoutControl::FilesTab];
    controls.extend(
        header_actions(kind, 0, &RightPaneMode::Hidden, catch_up_available)
            .into_iter()
            .map(|action| action.control),
    );
    controls.sort_by_key(|control| {
        LayoutControl::ORDER
            .iter()
            .position(|order| order == control)
    });
    controls
}

/// The faces on the Members button: a few members with their pictures, from
/// the channel's member list, or the people in a group conversation.
fn member_faces(conversation: &ConversationModel) -> Vec<(String, Option<String>)> {
    let from_details = conversation.details.as_ref().map(|details| {
        let source = if details.member_preview.is_empty() {
            &details.members
        } else {
            &details.member_preview
        };
        source
            .iter()
            .filter(|member| !member.is_bot)
            .take(FACES_SHOWN)
            .map(|member| (member.shown_name().to_string(), member.avatar_asset.clone()))
            .collect::<Vec<_>>()
    });
    match from_details {
        Some(faces) if !faces.is_empty() => faces,
        _ => conversation
            .participant_avatars
            .iter()
            .take(FACES_SHOWN)
            .map(|person| (person.display_name.clone(), person.asset.clone()))
            .collect(),
    }
}

impl ConversationHeader {
    #[expect(
        clippy::too_many_arguments,
        reason = "Keep the explicit inputs of this existing view API."
    )]
    pub fn render(
        &self,
        conversation: &ConversationModel,
        right_pane: &RightPaneMode,
        catch_up_available: bool,
        back_to_threads: bool,
        // KB-S2: `Some(starred)` draws the star; `None` (a channel only
        // previewed) leaves it out.
        starred: Option<bool>,
        tab: ConversationTab,
        focused: Option<LayoutControl>,
        layout_focus: &LayoutFocus,
        cx: &mut Context<AppWindow>,
    ) -> AnyElement {
        let kind = &conversation.summary.kind;
        let is_channel = matches!(kind, ConversationKind::Channel);
        let is_dm = matches!(kind, ConversationKind::DirectMessage);
        let title = if is_channel {
            conversation
                .summary
                .simple_team_label()
                .unwrap_or_else(|| format!("#{}", conversation.summary.title))
        } else {
            conversation.summary.title.clone()
        };
        let title_text = div()
            .flex()
            .items_center()
            .gap(px(3.))
            .min_w(px(0.))
            .px(px(4.))
            .ml(px(-4.))
            .rounded(px(7.))
            .child(
                div()
                    .text_size(typography::font_px(HEADER_TITLE_PX))
                    .line_height(typography::font_px(26.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(text_primary()))
                    .min_w(px(0.))
                    .truncate()
                    .child(title),
            )
            .when(is_channel || is_dm, |row| {
                row.child(chevron_down_icon(text_secondary()))
            });
        // The name opens the details (⇧⌘D) in every kind of conversation; a
        // 1:1's picture opens the person's profile. The empty space beside it
        // stays free for window dragging.
        let (title_tooltip, title_pane) = title_opens(kind);
        let title_content = title_text
            .id("conversation-header-title")
            .cursor(CursorStyle::PointingHand)
            .hover(|style| style.bg(tint(text_primary(), 0.07)))
            .tooltip(TextTooltip::with_shortcut(
                title_tooltip.to_string(),
                shortcut_label("⇧⌘D"),
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_pane(title_pane.clone(), window, cx);
            }))
            .into_any_element();
        // Slackbase (Slack-style layout): the topic as grey text on the
        // name's line (a 1:1 shows the person's presence there instead).
        let topic = Self::topic_line(conversation);
        let title_row = div()
            .flex_1()
            .flex()
            .items_center()
            .gap_3()
            .min_w(px(0.))
            // G3 (E5): back to the Threads view the person came from.
            .when(back_to_threads, |row| {
                row.child(
                    crate::views::secondary_button("conversation-back-to-threads", "‹ Threads")
                        .tooltip(TextTooltip::single_line("Back to Threads".to_string()))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_threads_view(window, cx);
                        })),
                )
            })
            .child(Self::conversation_badge(conversation, cx))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .min_w(px(0.))
                    .child(div().min_w(px(0.)).child(title_content))
                    // KB-S2: the star sits right after the name, as in Slack.
                    .when_some(starred, |row, starred| {
                        row.child(Self::star_button(starred, cx))
                    })
                    .when_some(topic, |row, topic| {
                        row.child(
                            div()
                                .flex_1()
                                .min_w(px(40.))
                                .ml(px(6.))
                                .text_size(typography::font_px(13.))
                                .text_color(rgb(text_secondary()))
                                .truncate()
                                .child(topic),
                        )
                    }),
            );

        let member_count = conversation
            .details
            .as_ref()
            .map(|details| details.member_count)
            .filter(|count| *count > 0)
            .unwrap_or(conversation.member_count);
        let actions = header_actions(kind, member_count, right_pane, catch_up_available);
        let faces = member_faces(conversation);

        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(
                // Slackbase: a tall header with no rule under it; the rule
                // runs under the tabs.
                div()
                    .px(px(20.))
                    .pt(px(12.))
                    .pb(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(title_row)
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(6.))
                            .children(actions.into_iter().map(|action| {
                                let focused = focused == Some(action.control);
                                Self::render_action(action, &faces, focused, layout_focus, cx)
                            })),
                    ),
            )
            .child(Self::render_tabs(tab, focused, layout_focus, cx))
            .into_any_element()
    }

    /// The grey text on the name's line: a channel's topic; a 1:1's presence
    /// and status. A group conversation shows its count on the faces instead.
    fn topic_line(conversation: &ConversationModel) -> Option<String> {
        match conversation.summary.kind {
            ConversationKind::Channel => {
                let topic = conversation.summary.topic.trim();
                (!topic.is_empty()).then(|| topic.to_string())
            }
            ConversationKind::DirectMessage => {
                let presence = conversation
                    .participant_avatars
                    .first()
                    .and_then(|participant| participant.presence.as_ref())?;
                let label = presence_label(&presence.availability)?;
                Some(
                    match presence
                        .status_text
                        .as_deref()
                        .map(str::trim)
                        .filter(|status| !status.is_empty())
                    {
                        Some(status) => format!("{label} · {status}"),
                        None => label.to_string(),
                    },
                )
            }
            ConversationKind::GroupDirectMessage => None,
        }
    }

    /// Slackbase (Slack-style layout): Messages and Files under the name.
    fn render_tabs(
        tab: ConversationTab,
        focused: Option<LayoutControl>,
        layout_focus: &LayoutFocus,
        cx: &mut Context<AppWindow>,
    ) -> AnyElement {
        let tab_button = |id: &'static str,
                          this_tab: ConversationTab,
                          control: LayoutControl,
                          label: &'static str,
                          icon: Option<&'static str>,
                          cx: &mut Context<AppWindow>| {
            let selected = tab == this_tab;
            div()
                .id(id)
                .track_focus(layout_focus.handle(control))
                .key_context(LAYOUT_CONTROL_CONTEXT)
                .map(keep_focus_on_click)
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(8.))
                .pt(px(6.))
                .pb(px(6.))
                .mb(px(-1.))
                .border_b_2()
                .border_color(if selected {
                    rgb(accent()).into()
                } else {
                    gpui_kit::transparent_black()
                })
                .rounded_t(px(6.))
                .text_size(typography::font_px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if selected {
                    text_primary()
                } else {
                    text_secondary()
                }))
                .cursor(CursorStyle::PointingHand)
                .hover(|style| {
                    style
                        .bg(tint(text_primary(), 0.07))
                        .text_color(rgb(text_primary()))
                })
                .when(focused == Some(control), |button| {
                    button.shadow(vec![crate::views::focus_ring()])
                })
                .when(this_tab == ConversationTab::Files, |button| {
                    button.tooltip(TextTooltip::with_shortcut(
                        "Files".to_string(),
                        shortcut_label("⇧⌘F"),
                    ))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_conversation_tab(this_tab, window, cx);
                }))
                .when_some(icon, |button, icon| {
                    button.child(icon_asset(
                        icon,
                        14.,
                        if selected {
                            text_primary()
                        } else {
                            text_secondary()
                        },
                    ))
                })
                .child(label)
        };
        div()
            .flex_shrink_0()
            .flex()
            .items_end()
            .gap(px(2.))
            .pl(px(18.))
            .pr(px(16.))
            .border_b_1()
            .border_color(shell_border())
            .child(tab_button(
                "conversation-tab-messages",
                ConversationTab::Messages,
                LayoutControl::MessagesTab,
                "Messages",
                None,
                cx,
            ))
            .child(tab_button(
                "conversation-tab-files",
                ConversationTab::Files,
                LayoutControl::FilesTab,
                "Files",
                Some("assets/icons/files.svg"),
                cx,
            ))
            .into_any_element()
    }

    /// KB-S2: the header's star. Filled in the accent while starred; an
    /// outline otherwise. Clicking it stars or unstars the conversation on
    /// this Mac only.
    fn star_button(starred: bool, cx: &mut Context<AppWindow>) -> AnyElement {
        let (icon, color, label) = star_look(starred);
        div()
            .id("conversation-header-star")
            .w(px(24.))
            .h(px(24.))
            .flex_shrink_0()
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .hover(|style| style.bg(tint(text_primary(), 0.07)))
            .tooltip(TextTooltip::with_shortcut(
                label.to_string(),
                shortcut_label("⌥⌘S"),
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_star_current(cx);
            }))
            .child(icon_asset(icon, 16., color))
            .into_any_element()
    }

    fn render_action(
        action: HeaderAction,
        faces: &[(String, Option<String>)],
        focused: bool,
        layout_focus: &LayoutFocus,
        cx: &mut Context<AppWindow>,
    ) -> AnyElement {
        let HeaderAction {
            control,
            label,
            shortcut,
            count,
            active,
            pane,
        } = action;
        // An open pane's button is ember on a soft ember fill while the
        // window is key (4.5:1 or better in both themes), grey otherwise.
        let ember = active && crate::views::window_is_active();
        let ink = if ember {
            crate::views::link()
        } else {
            text_primary()
        };
        let is_catch_up = control == LayoutControl::CatchUp;
        let id = if is_catch_up {
            "conversation-header-catch-up"
        } else {
            "conversation-header-members"
        };
        let button = div()
            .id(id)
            .track_focus(layout_focus.handle(control))
            .key_context(LAYOUT_CONTROL_CONTEXT)
            .map(keep_focus_on_click)
            .h(px(30.))
            .flex_shrink_0()
            .rounded(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor(CursorStyle::PointingHand)
            .text_size(typography::font_px(if is_catch_up { 13.5 } else { 13. }))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(ink))
            .when(ember, |button| button.bg(rgb(crate::views::accent_soft())))
            .when(active && !ember, |button| {
                button.bg(tint(text_primary(), 0.05))
            })
            .when(!active, |button| {
                button.hover(|style| style.bg(tint(text_primary(), 0.07)))
            })
            .when(focused, |button| {
                button.shadow(vec![crate::views::focus_ring()])
            })
            .tooltip(TextTooltip::with_shortcut(
                label.to_string(),
                shortcut_label(shortcut),
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_pane(pane.clone(), window, cx);
            }));
        if is_catch_up {
            return button
                .px(px(10.))
                .border_1()
                .border_color(rgb(crate::views::field_border()))
                .child(icon_asset(
                    if active {
                        crate::views::selected_icon("assets/icons/catch-up.svg")
                    } else {
                        "assets/icons/catch-up.svg"
                    },
                    14.,
                    accent(),
                ))
                .child("Catch up")
                .into_any_element();
        }
        // Members: stacked faces (or the members icon when none are known
        // yet), then the count.
        let ring = content_surface();
        button
            .pl(px(4.))
            .pr(px(8.))
            .map(|button| {
                if faces.is_empty() {
                    button.child(icon_asset("assets/icons/members.svg", 16., ink))
                } else {
                    button.child(div().flex().items_center().children(
                        faces.iter().enumerate().map(|(index, (name, asset))| {
                            div()
                                .rounded(px(8.))
                                .border_2()
                                .border_color(ring)
                                .when(index > 0, |face| face.ml(px(-8.)))
                                .child(Avatar::render(
                                    name,
                                    asset.as_deref(),
                                    FACE_PX,
                                    default_avatar_background(name),
                                    text_primary(),
                                ))
                        }),
                    ))
                }
            })
            .when_some(count, |button, count| button.child(count.to_string()))
            .into_any_element()
    }

    fn conversation_badge(
        conversation: &ConversationModel,
        cx: &mut Context<AppWindow>,
    ) -> AnyElement {
        match conversation.summary.kind {
            ConversationKind::Channel => {
                let team_name = conversation
                    .summary
                    .group
                    .as_ref()
                    .map(|group| group.display_name.as_str())
                    .unwrap_or(conversation.summary.title.as_str());
                let badge = Avatar::render_team(
                    team_name,
                    conversation.avatar_asset.as_deref(),
                    HEADER_MARK_PX,
                );
                if let Some(team) = conversation.summary.group.clone() {
                    div()
                        .id("chat-header-team-details")
                        .cursor(CursorStyle::PointingHand)
                        .tooltip(TextTooltip::single_line("Team details".into()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.open_team_details(team.clone(), cx);
                        }))
                        .child(badge)
                        .into_any_element()
                } else {
                    badge
                }
            }
            ConversationKind::DirectMessage => {
                // Slackbase (Slack-style layout): with ⓘ gone, a 1:1's name
                // opens the details like a channel's; the person's picture
                // opens their profile.
                div()
                    .id("chat-header-profile")
                    .cursor(CursorStyle::PointingHand)
                    .tooltip(TextTooltip::single_line("View profile".into()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.open_dm_header_profile(cx);
                    }))
                    .child(Avatar::render_participants_on(
                        &conversation.participant_avatars,
                        &conversation.summary.title,
                        HEADER_MARK_PX,
                        content_surface(),
                    ))
                    .into_any_element()
            }
            ConversationKind::GroupDirectMessage => Avatar::render_participants_on(
                &conversation.participant_avatars,
                &conversation.summary.title,
                HEADER_MARK_PX,
                content_surface(),
            ),
        }
    }
}

/// "Lena Fischer is typing…" with three pulsing dots (static when reduced
/// motion is on), in the row the composer reserves under its field.
fn typing_indicator(label: String, reduced_motion: bool) -> AnyElement {
    let dots = (0..3).map(|index| {
        let dot = div().size(px(4.)).rounded_full().bg(rgb(text_secondary()));
        if reduced_motion {
            dot.opacity(0.7).into_any_element()
        } else {
            dot.with_animation(
                ("typing-dot", index),
                Animation::new(Duration::from_millis(1200)).repeat(),
                move |dot, delta| dot.opacity(typing_dot_opacity(delta, index)),
            )
            .into_any_element()
        }
    });
    div()
        .min_w(px(0.))
        .flex()
        .items_center()
        .gap_2()
        .child(div().flex_shrink_0().flex().gap(px(3.)).children(dots))
        .child(
            div()
                .min_w(px(0.))
                .text_size(typography::caption())
                .text_color(rgb(text_secondary()))
                .truncate()
                .child(label),
        )
        .into_any_element()
}

/// Opacity of typing dot `index` at animation progress `delta` (0..1): each dot
/// brightens in turn, a fifth of a cycle apart, then rests.
fn typing_dot_opacity(delta: f32, index: usize) -> f32 {
    let phase = (delta - index as f32 * 0.2).rem_euclid(1.0);
    let pulse = if phase < 0.4 {
        (phase / 0.4 * std::f32::consts::PI).sin()
    } else {
        0.
    };
    0.35 + 0.65 * pulse
}

/// Strip under the header while Keybase is unreachable: what happened and what it
/// means for sending, as a warning (amber), not an error. Nothing while connected.
/// Once automatic reconnects stop, it offers to reconnect.
fn connection_banner(
    connectivity: &Connectivity,
    cx: &mut Context<AppWindow>,
) -> Option<AnyElement> {
    let notice = connectivity.send_notice()?;
    let icon = match connectivity {
        Connectivity::Offline => "assets/icons/cloud-off.svg",
        _ => "assets/icons/info.svg",
    };
    let foreground = crate::views::warning_banner_fg();
    Some(
        div()
            .id("conversation-connection-banner")
            .flex_shrink_0()
            .min_h(px(36.))
            .px(px(16.))
            .py(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(rgb(crate::views::warning_banner_bg()))
            .border_b_1()
            .border_color(shell_border())
            .text_size(typography::label())
            .line_height(typography::font_px(18.))
            .text_color(rgb(foreground))
            .child(icon_asset(icon, 14., foreground))
            .child(
                div()
                    .flex_shrink_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(notice.banner_title),
            )
            .child(div().flex_1().min_w(px(0.)).child(notice.banner_detail))
            .when_some(notice.reconnect_label, |banner, label| {
                banner.child(
                    div()
                        .id("conversation-connection-reconnect")
                        .flex_shrink_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor(CursorStyle::PointingHand)
                        .hover(|style| style.underline())
                        .on_click(cx.listener(|this, _, _, cx| this.reconnect_accounts(cx)))
                        .child(label),
                )
            })
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::{ConversationKind, RightPaneMode, header_actions, typing_dot_opacity};

    /// KB-S2: the header star says what a click will do, is filled in the
    /// accent only while starred, and stands out from the header (3:1, the
    /// AA level for an icon) in both themes.
    #[test]
    fn header_star_reads_as_starred_or_not_in_both_themes() {
        use crate::app::theme::ThemeVariant;
        use crate::views::{accent, main_bg, text_secondary, with_theme};
        let luminance = |color: u32| {
            let channel = |shift: u32| {
                let value = ((color >> shift) & 255) as f64 / 255.;
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
        };
        let contrast = |a: u32, b: u32| {
            let (a, b) = (luminance(a), luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for theme in [ThemeVariant::Light, ThemeVariant::Dark] {
            with_theme(theme, || {
                let (icon, color, label) = super::star_look(true);
                assert_eq!(
                    (icon, color, label),
                    (super::STAR_FILLED_ICON, accent(), "Unstar conversation")
                );
                assert!(contrast(color, main_bg()) >= 3.0, "{theme:?} starred");
                let (icon, color, label) = super::star_look(false);
                assert_eq!(
                    (icon, color, label),
                    (super::STAR_ICON, text_secondary(), "Star conversation")
                );
                assert!(contrast(color, main_bg()) >= 3.0, "{theme:?} not starred");
            });
        }
    }
    /// Slackbase (Slack-style layout): the header keeps only Members (with
    /// its faces and count, not in a 1:1) and Catch up; Find, Files and
    /// details moved to Search, the tabs and the name.
    #[test]
    fn header_keeps_members_and_catch_up_only() {
        for kind in [
            ConversationKind::DirectMessage,
            ConversationKind::GroupDirectMessage,
            ConversationKind::Channel,
        ] {
            let actions = header_actions(&kind, 7, &RightPaneMode::Hidden, true);
            let panes: Vec<_> = actions.iter().map(|action| action.pane.clone()).collect();
            if matches!(kind, ConversationKind::DirectMessage) {
                assert_eq!(panes, vec![RightPaneMode::CatchUp], "{kind:?}");
            } else {
                assert_eq!(
                    panes,
                    vec![RightPaneMode::Members, RightPaneMode::CatchUp],
                    "{kind:?}"
                );
                assert_eq!(actions[0].count, Some(7));
                assert_eq!(actions[0].shortcut, "⇧⌘M");
            }
        }
    }

    /// With the ⓘ button gone, the name opens the details (and so the bots)
    /// in every kind of conversation, by mouse as well as ⇧⌘D.
    #[test]
    fn details_and_bots_remain_reachable_in_every_conversation_kind() {
        for kind in [
            ConversationKind::DirectMessage,
            ConversationKind::GroupDirectMessage,
            ConversationKind::Channel,
        ] {
            assert_eq!(
                super::title_opens(&kind).1,
                RightPaneMode::Details,
                "{kind:?}"
            );
        }
    }

    /// The header's Tab stops run tabs, Members, Catch up: the order the
    /// window's Tab follows.
    #[test]
    fn header_controls_follow_the_layout_order() {
        use crate::views::layout_controls::LayoutControl;
        assert_eq!(
            super::header_controls(&ConversationKind::Channel, true),
            vec![
                LayoutControl::MessagesTab,
                LayoutControl::FilesTab,
                LayoutControl::Members,
                LayoutControl::CatchUp,
            ]
        );
        assert_eq!(
            super::header_controls(&ConversationKind::DirectMessage, false),
            vec![LayoutControl::MessagesTab, LayoutControl::FilesTab]
        );
    }

    /// The Catch me up control exists only while the feature is on,
    /// in every kind of conversation, and shows pressed while its pane is open.
    #[test]
    fn catch_up_control_only_while_on() {
        for kind in [
            ConversationKind::DirectMessage,
            ConversationKind::GroupDirectMessage,
            ConversationKind::Channel,
        ] {
            let off = header_actions(&kind, 2, &RightPaneMode::Hidden, false);
            assert!(
                !off.iter()
                    .any(|action| action.pane == RightPaneMode::CatchUp),
                "{kind:?}"
            );
            let on = header_actions(&kind, 2, &RightPaneMode::CatchUp, true);
            let control = on
                .iter()
                .find(|action| action.pane == RightPaneMode::CatchUp)
                .expect("the control shows while on");
            assert_eq!(control.label, "Catch me up");
            assert_eq!(control.shortcut, "⇧⌘U");
            assert!(control.active);
        }
    }

    #[test]
    fn typing_dots_pulse_in_turn_within_their_range() {
        for step in 0..=100 {
            let delta = step as f32 / 100.;
            for index in 0..3 {
                let opacity = typing_dot_opacity(delta, index);
                assert!(
                    (0.35..=1.0).contains(&opacity),
                    "{delta} {index}: {opacity}"
                );
            }
        }
        // Each dot peaks a fifth of a cycle after the previous one.
        assert!((typing_dot_opacity(0.2, 0) - 1.0).abs() < 1e-4);
        assert!((typing_dot_opacity(0.4, 1) - 1.0).abs() < 1e-4);
        assert!((typing_dot_opacity(0.6, 2) - 1.0).abs() < 1e-4);
        assert!((typing_dot_opacity(0.6, 0) - 0.35).abs() < 1e-4);
    }
}

//! Slackbase's warm band behind Starred (owner, 10 December 2026: "Medium
//! and go"), drawn in a real window: it holds the header and the rows still
//! listed, stays while Starred is closed, and is not drawn without stars.
//! Made-up conversations only.

use super::*;
use crate::{
    domain::{
        conversation::{
            ConversationGroup, ConversationKind, ConversationSummary, ConversationTeamType,
        },
        ids::{ConversationId, UserId},
    },
    models::{AppModels, recent_sidebar::build_recent_rows, settings_model::SettingsModel},
};
use gpui_kit::{Bounds, Pixels, TestAppContext, VisualTestContext};
use std::collections::HashMap;

fn channel(id: &str, time: i64, unread: u32) -> ConversationSummary {
    ConversationSummary {
        id: ConversationId::new(id),
        title: id.into(),
        kind: ConversationKind::Channel,
        topic: String::new(),
        group: Some(ConversationGroup {
            id: "harbor".into(),
            display_name: "harbor".into(),
            team_type: ConversationTeamType::Complex,
        }),
        unread_count: unread,
        mention_count: 0,
        muted: false,
        last_activity_ms: time,
        last_message: None,
    }
}

/// Signed in as "alice": ops (read), general (unread), deploys (read).
fn models() -> AppModels {
    let mut models = AppModels::empty_with_settings(SettingsModel::default());
    models.app.current_user_id = Some(UserId::new("alice"));
    models.restore_sidebar_mode();
    let channels = vec![
        channel("ops", 30, 0),
        channel("general", 20, 2),
        channel("deploys", 10, 0),
    ];
    models.sidebar.recent_rows = build_recent_rows(
        &channels,
        &[],
        &[],
        &models.app.active_workspace_id,
        &HashMap::new(),
        &HashMap::new(),
    );
    models.workspace.channels = channels;
    models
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

struct BandHost {
    models: AppModels,
    scroll: gpui_kit::ScrollHandle,
}

impl Render for BandHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.models.navigation.current.clone();
        let starred = recent::render_starred(
            &self.models.sidebar,
            &HashMap::new(),
            &current,
            None,
            &self.scroll,
            cx,
        );
        div()
            .w(px(280.))
            .h(px(600.))
            .flex()
            .flex_col()
            .children(starred)
    }
}

impl SidebarRowHost for BandHost {
    fn sidebar_hide_hover_tooltip(&mut self, _: &mut Context<Self>) {}
    fn sidebar_navigate_to(&mut self, _: Route, _: &mut Window, _: &mut Context<Self>) {}
    fn sidebar_set_row_hovered(&mut self, _: String, _: bool, _: &mut Context<Self>) {}
    fn sidebar_open_conversation_team(&mut self, _: Route, _: &mut Context<Self>) {}
}

impl SidebarHost for BandHost {
    fn sidebar_open_team_details(
        &mut self,
        _: crate::domain::conversation::ConversationGroup,
        _: &mut Context<Self>,
    ) {
    }
    fn sidebar_show_updates(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn sidebar_set_mode(&mut self, _: SidebarMode, _: &mut Context<Self>) {}
    fn sidebar_set_unread_only(&mut self, _: bool, _: &mut Context<Self>) {}
    fn sidebar_toggle_quick_switcher(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn sidebar_open_new_chat(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn sidebar_open_preferences(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn sidebar_open_threads(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn sidebar_open_saved(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn sidebar_open_own_profile(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn sidebar_toggle_menu(&mut self, _: SidebarMenu, _: &mut Window, _: &mut Context<Self>) {}
    fn sidebar_close_menu(&mut self, _: bool, _: &mut Context<Self>) {}
    fn sidebar_show_hover_tooltip(&mut self, _: String, _: f32, _: f32, _: &mut Context<Self>) {}
    fn sidebar_toggle_section(&mut self, _: SidebarSectionId, _: &mut Context<Self>) {}
    fn sidebar_toggle_starred(&mut self, cx: &mut Context<Self>) {
        self.models.toggle_starred();
        cx.notify();
    }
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

fn chip(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    cx.debug_bounds(preview_row::NOT_SENT_CHIP_SELECTOR)
}

/// A failed send on the open row shows "Not sent" as the red chip (white
/// words read on any fill); on any other row it stays red words, and with
/// no failed send there is no chip.
#[gpui_kit::test]
fn a_failed_send_on_the_open_row_is_a_chip(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (host, cx) = cx.add_window_view(|_, _| BandHost {
        models: models(),
        scroll: gpui_kit::ScrollHandle::new(),
    });
    host.update(cx, |host, cx| {
        host.models.sidebar.style = SidebarStyle::Previews;
        host.models.sidebar.width_px = 320.;
        for id in ["ops", "general"] {
            let route = route(&host.models, id);
            host.models.set_starred(&route, true);
        }
        host.models.navigation.current = route(&host.models, "ops");
        cx.notify();
    });
    assert!(chip(cx).is_none(), "nothing failed");

    host.update(cx, |host, cx| {
        host.models.sidebar.live_previews.insert(
            "ops".into(),
            crate::models::sidebar_preview::PreviewLive::NotSent,
        );
        cx.notify();
    });
    let shown = chip(cx).expect("failed send on the open row");
    assert!(
        // The preview line is 17px at the default text size, as in tests.
        shown.size.height <= gpui_kit::px(17.),
        "the chip fits its line: {:?}",
        shown.size.height
    );

    host.update(cx, |host, cx| {
        host.models.navigation.current = route(&host.models, "general");
        cx.notify();
    });
    assert!(chip(cx).is_none(), "the failed row is no longer open");
}

fn band(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    cx.debug_bounds(recent::STARRED_BAND_SELECTOR)
}

#[gpui_kit::test]
fn the_band_holds_starred_open_or_closed_and_needs_a_star(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (host, cx) = cx.add_window_view(|_, _| BandHost {
        models: models(),
        scroll: gpui_kit::ScrollHandle::new(),
    });

    // Nothing starred: no Starred section, so no band.
    assert!(band(cx).is_none());

    // ops (read) and general (unread) starred: one band behind the header
    // and both rows; deploys, not starred, is not on it.
    host.update(cx, |host, cx| {
        for id in ["ops", "general"] {
            let route = route(&host.models, id);
            host.models.set_starred(&route, true);
        }
        cx.notify();
    });
    let open = band(cx).expect("band with stars");
    // It ends where the rows below end, short of the scrollbar gutter.
    assert_eq!(
        open.size.width,
        px(280. - SCROLLBAR_GUTTER_PX),
        "the band spans the list"
    );

    // Closed: the band stays, behind the header and the unread row kept.
    host.update(cx, |host, cx| host.sidebar_toggle_starred(cx));
    let closed = band(cx).expect("band while closed");
    assert!(closed.size.height < open.size.height);

    // Closed with nothing unread or open: the header alone, still banded.
    host.update(cx, |host, cx| {
        let general = route(&host.models, "general");
        host.models.set_starred(&general, false);
        cx.notify();
    });
    let header_only = band(cx).expect("band behind the header alone");
    assert!(header_only.size.height < closed.size.height);
    // The header is on the band too: the band is at least its height.
    assert!(header_only.size.height >= px(typography::sidebar_px(SECTION_HEADER_PX)));
    // One row's height apart each step: the rows sit inside the band.
    assert_eq!(
        open.size.height - closed.size.height,
        closed.size.height - header_only.size.height
    );
}

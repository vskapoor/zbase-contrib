//! The Unread/All funnel (owner, 9 December 2026), clicked in a real window:
//! a click flips Show Unread Only through the same host call as the Recent
//! menu's "Show Unread Only" item (and, in the app, ⌥⌘3), so all three agree.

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
    fn sidebar_toggle_menu(&mut self, menu: SidebarMenu, _: &mut Window, cx: &mut Context<Self>) {
        self.menu = (self.menu != Some(menu)).then_some(menu);
        cx.notify();
    }
    fn sidebar_close_menu(&mut self, _: bool, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
    }
    fn sidebar_show_hover_tooltip(&mut self, _: String, _: f32, _: f32, _: &mut Context<Self>) {}
    fn sidebar_toggle_section(&mut self, _: SidebarSectionId, _: &mut Context<Self>) {}
    fn sidebar_toggle_starred_group(&mut self, _: String, _: &mut Context<Self>) {}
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

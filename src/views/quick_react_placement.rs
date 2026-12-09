//! Shared geometry for the message toolbar in the timeline and thread replies.
//! Slackbase: a small floating bar at the hovered message's top right, as in
//! Slack: on the author line's empty right end, or straddling the top edge of
//! a follow-up message. It never depends on where the pointer is.
use gpui_kit::{Bounds, Point, Size, point, size};

pub(super) const BUTTON_SIZE: f32 = 28.0;
/// Padding inside the bar around its buttons, and the gap between buttons.
const BAR_PADDING: f32 = 3.0;
const BAR_GAP: f32 = 2.0;
/// Where the window's top chrome ends; the strip stays below it.
/// Slackbase: the conversation header is 72px tall.
const TOP_INSET: f32 = 74.0;
/// Room kept for the composer at the bottom of the window, so a tall message
/// whose bottom is scrolled out of view still shows its strip.
const BOTTOM_INSET: f32 = 96.0;
/// The row's horizontal padding: the message column ends this far from its edge.
const ROW_PADDING: f32 = 16.0;
/// How far the strip stays in from the row's right edge.
const RIGHT_INSET: f32 = 12.0;
/// Gap between the strip and the body when it sits on the author line.
const HEADER_GAP: f32 = 2.0;

/// The bar's outer size for `buttons` buttons, its 1px border included.
pub(super) fn toolbar_size(buttons: usize) -> Size<f32> {
    let gaps = buttons.saturating_sub(1);
    size(
        buttons as f32 * BUTTON_SIZE + gaps as f32 * BAR_GAP + 2.0 * BAR_PADDING + 2.0,
        BUTTON_SIZE + 2.0 * BAR_PADDING + 2.0,
    )
}

/// Padding and gap the bar's own layout uses, so its drawn size matches
/// [`toolbar_size`].
pub(super) const fn bar_padding() -> f32 {
    BAR_PADDING
}

pub(super) const fn bar_gap() -> f32 {
    BAR_GAP
}

/// The hovered message body's window bounds and the window size.
#[derive(Clone, Copy)]
pub(super) struct HoverGeometry {
    pub container: Bounds<f32>,
    pub viewport: Size<f32>,
    /// The message opens with its author line, above the body.
    pub has_header: bool,
}

impl HoverGeometry {
    /// The strip's position relative to the message body, or `None` when the
    /// window is too small to show it whole.
    pub fn local_placement(self, toolbar: Size<f32>) -> Option<Point<f32>> {
        let origin = self.container.origin;
        let row_right =
            (origin.x + self.container.size.width + ROW_PADDING).min(self.viewport.width - 8.);
        // A narrow thread column lets the strip reach past its avatar gutter.
        let x = (row_right - RIGHT_INSET - toolbar.width).max(8.);
        let lowest = self.viewport.height - BOTTOM_INSET - toolbar.height;
        // A NaN size (no layout yet) would make the clamp below panic.
        if x + toolbar.width > row_right || lowest.is_nan() || lowest < TOP_INSET {
            return None;
        }
        let y = if self.has_header {
            // On the author line's empty right end.
            origin.y - toolbar.height - HEADER_GAP
        } else {
            origin.y - toolbar.height / 2.
        };
        // A message whose top is scrolled away keeps its bar in view.
        Some(point(x - origin.x, y.clamp(TOP_INSET, lowest) - origin.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geometry(top: f32, height: f32) -> HoverGeometry {
        HoverGeometry {
            container: Bounds::new(point(300., top), size(800., height)),
            viewport: size(1440., 920.),
            has_header: true,
        }
    }

    #[test]
    fn a_window_with_no_size_yet_shows_no_bar_instead_of_crashing() {
        let message = HoverGeometry {
            viewport: size(1440., f32::NAN),
            ..geometry(200., 22.)
        };
        assert_eq!(message.local_placement(toolbar_size(4)), None);
    }

    #[test]
    fn bar_fits_its_four_buttons_exactly() {
        let bar = toolbar_size(4);
        assert_eq!(
            bar.width,
            4. * BUTTON_SIZE + 3. * bar_gap() + 2. * bar_padding() + 2.
        );
        assert_eq!(bar.height, BUTTON_SIZE + 2. * bar_padding() + 2.);
    }

    #[test]
    fn bar_sits_at_the_top_right_of_every_message() {
        let toolbar = toolbar_size(4);
        for (top, height) in [(200., 22.), (420., 140.), (700., 44.)] {
            let message = geometry(top, height);
            let local = message.local_placement(toolbar).expect("room to show");
            assert_eq!(local.x + toolbar.width, 800. + ROW_PADDING - RIGHT_INSET);
            // On the author line, above the body.
            assert_eq!(local.y, -toolbar.height - HEADER_GAP);
            let follow_up = HoverGeometry {
                has_header: false,
                ..message
            };
            // Straddling the top edge of a follow-up.
            assert_eq!(
                follow_up.local_placement(toolbar).unwrap().y,
                -toolbar.height / 2.
            );
        }
    }

    #[test]
    fn strip_stays_between_the_window_chrome_and_the_composer() {
        let toolbar = toolbar_size(4);
        let scrolled_off = geometry(-400., 300.);
        let global = scrolled_off.container.origin + scrolled_off.local_placement(toolbar).unwrap();
        assert_eq!(global.y, TOP_INSET);
        let below = geometry(900., 40.);
        let global = below.container.origin + below.local_placement(toolbar).unwrap();
        assert_eq!(global.y + toolbar.height, 920. - BOTTOM_INSET);
    }

    #[test]
    fn narrow_thread_column_keeps_the_strip_right_aligned_in_the_window() {
        let toolbar = toolbar_size(4);
        let thread = HoverGeometry {
            container: Bounds::new(point(1160., 300.), size(244., 60.)),
            ..geometry(0., 0.)
        };
        let global = thread.container.origin + thread.local_placement(toolbar).unwrap();
        assert_eq!(
            global.x + toolbar.width,
            1160. + 244. + ROW_PADDING - RIGHT_INSET
        );
        let cramped = HoverGeometry {
            container: Bounds::new(point(20., 300.), size(80., 60.)),
            viewport: size(200., 920.),
            ..thread
        };
        assert!(cramped.local_placement(toolbar).is_none());
    }
}

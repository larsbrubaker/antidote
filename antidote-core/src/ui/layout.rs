//! Where things sit on the canvas, for both ways of holding the screen.
//!
//! Antidote is drawn on one of two canvases. The wide one is 1280×720 with a
//! rail on each side of the dish. The upright one is 720 wide and at least
//! [`theme::UPRIGHT_MIN_H`] tall, with a bar above the dish and a bar below.
//! Nobody picks by hand: [`canvas_fit`] takes whichever canvas shows the dish
//! bigger in the window at hand, so a phone held tall gets the upright one and
//! a monitor gets the wide one.
//!
//! Widgets ask a [`CanvasLayout`] where the dish is instead of assuming rails.

use agg_gui::{Point, Rect};

use crate::consts::{VIRTUAL_HEIGHT, VIRTUAL_WIDTH};
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    /// 1280×720, rails left and right of the dish.
    Wide,
    /// 720 wide and taller than that, bars above and below the dish.
    Upright,
}

/// The canvas as one widget sees it: its size and which of the two it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasLayout {
    pub orientation: Orientation,
    pub w: f64,
    pub h: f64,
}

impl CanvasLayout {
    /// Read the layout off a canvas-sized widget's bounds. Every child of the
    /// overlay stack has the canvas's own size, and only the upright canvas
    /// is taller than it is wide.
    pub fn of(bounds: Rect) -> Self {
        let orientation = if bounds.width < bounds.height {
            Orientation::Upright
        } else {
            Orientation::Wide
        };
        Self {
            orientation,
            w: bounds.width,
            h: bounds.height,
        }
    }

    pub fn is_upright(&self) -> bool {
        self.orientation == Orientation::Upright
    }

    /// The dish panel in widget-local Y-up units: everything that is not a
    /// rail or a bar.
    pub fn dish(&self) -> Rect {
        match self.orientation {
            Orientation::Wide => Rect::new(
                theme::RAIL_W,
                0.0,
                (self.w - 2.0 * theme::RAIL_W).max(0.0),
                self.h,
            ),
            Orientation::Upright => Rect::new(
                0.0,
                theme::UPRIGHT_BOTTOM_BAR,
                self.w,
                (self.h - theme::UPRIGHT_TOP_BAR - theme::UPRIGHT_BOTTOM_BAR).max(0.0),
            ),
        }
    }

    /// The part of the dish a level may be drawn in: the dish less the inset
    /// that keeps the arena line off the rails.
    pub fn arena_slot(&self) -> Rect {
        inset(self.dish(), theme::ARENA_INSET)
    }

    /// The size, in game units, the next level should be played at. A level
    /// keeps the size it started with; this is only read when one begins.
    pub fn field_size(&self) -> (f32, f32) {
        match self.orientation {
            Orientation::Wide => (VIRTUAL_WIDTH, VIRTUAL_HEIGHT),
            Orientation::Upright => {
                let slot = self.arena_slot();
                let h = slot
                    .height
                    .clamp(theme::UPRIGHT_FIELD_MIN_H, theme::UPRIGHT_FIELD_MAX_H);
                (
                    (theme::UPRIGHT_W - 2.0 * theme::ARENA_INSET) as f32,
                    h as f32,
                )
            }
        }
    }

    pub fn in_dish(&self, p: Point) -> bool {
        self.dish().contains(p)
    }
}

/// `r` shrunk by `by` on every side, never below zero size.
pub fn inset(r: Rect, by: f64) -> Rect {
    Rect::new(
        r.x + by,
        r.y + by,
        (r.width - 2.0 * by).max(0.0),
        (r.height - 2.0 * by).max(0.0),
    )
}

/// A panel of `w`×`h` centred in `within`.
pub fn centered_in(within: Rect, w: f64, h: f64) -> Rect {
    Rect::new(
        within.x + (within.width - w) * 0.5,
        within.y + (within.height - h) * 0.5,
        w,
        h,
    )
}

/// Which canvas suits a view of `view_w`×`view_h` (any unit — only the shape
/// matters) and how many view units one canvas unit covers.
pub fn canvas_fit(view_w: f64, view_h: f64) -> (Orientation, f64) {
    let wide = (view_w / theme::APP_W).min(view_h / theme::APP_H);
    let upright = (view_w / theme::UPRIGHT_W).min(view_h / theme::UPRIGHT_MIN_H);
    if upright > wide {
        (Orientation::Upright, upright)
    } else {
        (Orientation::Wide, wide)
    }
}

/// Where the canvas sits in a view of `avail_w`×`avail_h` canvas units: the
/// wide canvas centred, or the upright one centred across and filling the
/// height.
pub fn canvas_rect(avail_w: f64, avail_h: f64) -> Rect {
    match canvas_fit(avail_w, avail_h).0 {
        Orientation::Wide => Rect::new(
            (avail_w - theme::APP_W) * 0.5,
            (avail_h - theme::APP_H) * 0.5,
            theme::APP_W,
            theme::APP_H,
        ),
        Orientation::Upright => {
            let h = avail_h.max(theme::UPRIGHT_MIN_H);
            Rect::new(
                (avail_w - theme::UPRIGHT_W) * 0.5,
                (avail_h - h) * 0.5,
                theme::UPRIGHT_W,
                h,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_monitor_gets_the_wide_canvas() {
        let (o, fit) = canvas_fit(1920.0, 1080.0);
        assert_eq!(o, Orientation::Wide);
        assert!((fit - 1.5).abs() < 1e-9);
        assert_eq!(canvas_fit(1000.0, 1000.0).0, Orientation::Wide);
    }

    #[test]
    fn a_phone_held_tall_gets_the_upright_canvas() {
        let (o, fit) = canvas_fit(390.0, 844.0);
        assert_eq!(o, Orientation::Upright);
        // The width is what limits it, so the canvas spans the screen.
        assert!((fit - 390.0 / theme::UPRIGHT_W).abs() < 1e-9);
        // A squat tablet is limited by height instead and letterboxes.
        let (o, fit) = canvas_fit(768.0, 1024.0);
        assert_eq!(o, Orientation::Upright);
        assert!((fit - 1024.0 / theme::UPRIGHT_MIN_H).abs() < 1e-9);
    }

    /// A phone is the same size in the hand both ways, so one game unit
    /// should cover about the same glass either way round.
    #[test]
    fn a_unit_is_about_the_same_size_both_ways_on_a_phone() {
        let (_, tall) = canvas_fit(390.0, 844.0);
        let (_, sideways) = canvas_fit(844.0, 390.0);
        assert!((tall - sideways).abs() < 0.01, "{tall} vs {sideways}");
    }

    #[test]
    fn the_wide_dish_sits_between_the_rails() {
        let l = CanvasLayout::of(Rect::new(0.0, 0.0, theme::APP_W, theme::APP_H));
        assert_eq!(l.orientation, Orientation::Wide);
        assert_eq!(l.dish(), Rect::new(120.0, 0.0, 1040.0, 720.0));
        assert_eq!(l.field_size(), (VIRTUAL_WIDTH, VIRTUAL_HEIGHT));
    }

    #[test]
    fn the_upright_dish_sits_between_the_bars_and_its_field_is_bounded() {
        let l = CanvasLayout::of(Rect::new(0.0, 0.0, theme::UPRIGHT_W, theme::UPRIGHT_MIN_H));
        assert_eq!(l.orientation, Orientation::Upright);
        assert_eq!(l.field_size(), (696.0, 1016.0));
        // A very tall window stops stretching the level.
        let tall = CanvasLayout::of(Rect::new(0.0, 0.0, theme::UPRIGHT_W, 3000.0));
        assert_eq!(tall.field_size(), (696.0, 1216.0));
        assert!(tall.dish().height > 1216.0);
    }

    #[test]
    fn the_canvas_is_centred_in_the_view() {
        assert_eq!(
            canvas_rect(1600.0, 720.0),
            Rect::new(160.0, 0.0, 1280.0, 720.0)
        );
        let r = canvas_rect(720.0, 1558.0);
        assert_eq!(r, Rect::new(0.0, 0.0, 720.0, 1558.0));
    }
}

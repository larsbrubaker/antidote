//! `CanvasRoot` — hosts the design canvas, wide or upright.
//!
//! Antidote is authored on one of two canvases (see [`crate::ui::layout`]):
//! 1280×720 with rails, or 720 wide and tall with bars. Either is scaled
//! uniformly to the window. Two pieces cooperate:
//!
//! - Platform shells call [`fixed_canvas_ux_scale`] on every resize and pass
//!   the result to `agg_gui::ux_scale::set_ux_scale`. That makes the
//!   framework's logical viewport exactly fit the better-suited canvas along
//!   one axis, so every widget lays out, paints, and hit-tests in design
//!   units with no per-widget scaling code.
//! - `CanvasRoot` gives its single child (the app's `OverlayStack`) the
//!   canvas's rect and paints the residual letterbox bars in the canvas
//!   background color, so off-canvas slivers never show stale pixels.
//!
//! Hit-testing outside the canvas falls to `CanvasRoot` itself, which
//! ignores events.

use agg_gui::geometry::Size;
use agg_gui::{Color, DrawCtx, Event, EventResult, Rect, Widget};

use crate::theme::INK_900;
use crate::ui::layout::{canvas_fit, canvas_rect};

/// UX-scale value that makes the logical viewport letterbox-fit whichever
/// canvas suits the window's shape. `phys_w`/`phys_h` are physical pixels (what the shell's window /
/// canvas reports). Returns a value for `agg_gui::ux_scale::set_ux_scale`.
pub fn fixed_canvas_ux_scale(phys_w: f64, phys_h: f64) -> f64 {
    let (_, fit) = canvas_fit(phys_w, phys_h);
    // Guard startup races where the viewport briefly reports zero.
    let fit = if fit.is_finite() && fit > 0.0 {
        fit
    } else {
        1.0
    };
    fit / agg_gui::device_scale::device_scale().max(1e-6)
}

pub struct CanvasRoot {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
}

impl CanvasRoot {
    /// `canvas` is the canvas-sized widget tree (the app's overlay stack).
    pub fn new(canvas: Box<dyn Widget>) -> Self {
        Self {
            bounds: Rect::default(),
            children: vec![canvas],
        }
    }
}

impl Widget for CanvasRoot {
    fn type_name(&self) -> &'static str {
        "CanvasRoot"
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut Vec<Box<dyn Widget>> {
        &mut self.children
    }

    fn layout(&mut self, available: Size) -> Size {
        // With the shell driving ux_scale, `available` equals the canvas
        // size along one axis and exceeds it along the other; the canvas is
        // centered in the slack. Any drift (first frame, tests laying out at
        // arbitrary sizes) still yields a centered canvas.
        let rect = canvas_rect(available.width, available.height);
        if let Some(canvas) = self.children.first_mut() {
            canvas.set_bounds(rect);
            canvas.layout(Size::new(rect.width, rect.height));
        }
        available
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        // Letterbox bars around the canvas.
        ctx.set_fill_color(Color::rgba(INK_900.r, INK_900.g, INK_900.b, 1.0));
        ctx.begin_path();
        ctx.rect(0.0, 0.0, self.bounds.width, self.bounds.height);
        ctx.fill();
    }

    fn on_event(&mut self, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn needs_draw(&self) -> bool {
        self.children.iter().any(|c| c.needs_draw())
    }
}

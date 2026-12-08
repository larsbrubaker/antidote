//! `GameWidget` — the dish and the level played in it. Reads + mutates the
//! shared [`GameModel`](crate::ui::game_model::GameModel) each frame; never
//! owns the world directly.
//!
//! The level's field (its size in game units) is fitted into the dish's
//! arena slot. On the wide canvas that fit is exactly 1:1. A level keeps the
//! field it started with, so if the window turns mid-level the same field is
//! simply shown smaller in the new dish until the next level starts at the
//! new shape — nothing in play is ever moved or thrown away by a resize.

use agg_gui::geometry::Size;
use agg_gui::{DrawCtx, Event, EventResult, MouseButton, Point, Rect, Widget};
use web_time::Instant;

use crate::game::state::Phase;
use crate::game::update;
use crate::render::scene::{self, CURE_RING_RADIUS};
use crate::theme::{self, Fonts};
use crate::ui::game_model::SharedModel;
use crate::ui::layout::{CanvasLayout, Orientation};
use crate::ui::paint_util::fill_text_centered;
use crate::ui::petri_kit::{paint_text_pill, PillStyle};
use agg_gui::timestep::FIXED_DT;

pub struct GameWidget {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    model: SharedModel,
    fonts: Fonts,
    /// The canvas shape at the previous layout pass, to notice a turn.
    last_orientation: Option<Orientation>,
}

impl GameWidget {
    pub fn new(model: SharedModel, fonts: Fonts) -> Self {
        Self {
            bounds: Rect::new(0.0, 0.0, theme::APP_W, theme::APP_H),
            children: Vec::new(),
            model,
            fonts,
            last_orientation: None,
        }
    }

    fn letterbox(&self) -> Letterbox {
        field_letterbox(self.bounds, self.model.borrow().physics.field())
    }

    /// Map an event point (widget-local Y-up pixels) to JS-style logical
    /// coordinates (0..field width, 0..field height, Y-down).
    fn event_to_logical(&self, p: Point) -> Option<(f32, f32)> {
        self.letterbox().to_field(p)
    }
}

/// Where a level's field sits in a canvas-sized widget: `scale` canvas units
/// per game unit, and the field's bottom-left corner.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Letterbox {
    pub scale: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub game_w: f32,
    pub game_h: f32,
}

impl Letterbox {
    /// The field's rect in widget Y-up units.
    pub fn rect(&self) -> Rect {
        Rect::new(
            self.offset_x as f64,
            self.offset_y as f64,
            self.game_w as f64,
            self.game_h as f64,
        )
    }

    /// A point in the field (game units, Y down) → widget Y-up units.
    pub fn to_widget(self, x: f32, y: f32) -> (f64, f64) {
        (
            (self.offset_x + x * self.scale) as f64,
            (self.offset_y + self.game_h - y * self.scale) as f64,
        )
    }

    /// A widget point → the field (game units, Y down); `None` outside it.
    pub fn to_field(self, p: Point) -> Option<(f32, f32)> {
        if self.scale <= 0.0 {
            return None;
        }
        let x = (p.x as f32 - self.offset_x) / self.scale;
        let y = (self.game_h - (p.y as f32 - self.offset_y)) / self.scale;
        let (w, h) = (self.game_w / self.scale, self.game_h / self.scale);
        ((0.0..=w).contains(&x) && (0.0..=h).contains(&y)).then_some((x, y))
    }
}

/// Fit a field of `field` game units into the arena slot of a canvas-sized
/// widget with these `bounds`, as large as it goes and centred.
pub(crate) fn field_letterbox(bounds: Rect, field: (f32, f32)) -> Letterbox {
    let slot = CanvasLayout::of(bounds).arena_slot();
    let (field_w, field_h) = field;
    let (slot_w, slot_h) = (slot.width as f32, slot.height as f32);
    let scale = if field_w > 0.0 && field_h > 0.0 {
        (slot_w / field_w).min(slot_h / field_h)
    } else {
        0.0
    };
    let game_w = field_w * scale;
    let game_h = field_h * scale;
    Letterbox {
        scale,
        offset_x: slot.x as f32 + (slot_w - game_w) * 0.5,
        offset_y: slot.y as f32 + (slot_h - game_h) * 0.5,
        game_w,
        game_h,
    }
}

impl Widget for GameWidget {
    fn type_name(&self) -> &'static str {
        "GameWidget"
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
        let layout = CanvasLayout::of(Rect::new(0.0, 0.0, available.width, available.height));
        let mut model = self.model.borrow_mut();
        // The next level starts at the shape the dish has now.
        model.physics.next_field = layout.field_size();
        // A turn mid-level shrinks the field under the player's finger, so
        // stop the clock and let them pick it back up.
        if self
            .last_orientation
            .is_some_and(|o| o != layout.orientation)
            && model.world.phase == Phase::Playing
        {
            model.world.phase = Phase::Paused;
        }
        self.last_orientation = Some(layout.orientation);
        available
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let mut model = self.model.borrow_mut();
        let now = Instant::now();
        let elapsed = match model.last_paint {
            Some(prev) => (now - prev).as_secs_f32(),
            None => FIXED_DT,
        };
        model.last_paint = Some(now);

        // Fixed-step updates, best-score persistence and the once-per-entry
        // phase work (resume snapshot, finished-game record + report) all
        // live on the model so they run the same with or without a canvas.
        model.advance_frame(elapsed);

        let lb = field_letterbox(self.bounds, model.physics.field());
        let time_seconds = model.epoch.elapsed().as_secs_f32();

        // Dish panel + arena boundary paint in widget Y-up coordinates —
        // the dish extends past the live arena to meet the rails.
        scene::paint_dish_panel(ctx, CanvasLayout::of(self.bounds).dish());
        scene::paint_arena_stroke(ctx, lb.rect());

        ctx.save();
        // Map JS Y-down logical (0..W, 0..H) → widget Y-up letterboxed pixels.
        ctx.translate(lb.offset_x as f64, (lb.offset_y + lb.game_h) as f64);
        ctx.scale(lb.scale as f64, -(lb.scale as f64));

        // Entity draw order matches the JS `render(ctx, state)` function,
        // with the cure rings added over the viruses they belong to.
        let world = &model.world;
        for b in &world.solid_bubbles {
            scene::paint_bubble(ctx, b);
        }
        for d in &world.dead_viruses {
            scene::paint_dead_virus(ctx, d);
        }
        for d in &world.dying_viruses {
            scene::paint_dying_virus(ctx, d, time_seconds);
        }
        if let Some(g) = &world.growing {
            scene::paint_growing_bubble(ctx, g, time_seconds);
        }
        for v in &world.viruses {
            scene::paint_virus(ctx, v, time_seconds);
            if let Some(progress) = v.cure_progress() {
                scene::paint_cure_ring(
                    ctx,
                    v.x as f64,
                    v.y as f64,
                    CURE_RING_RADIUS,
                    progress as f64,
                );
            }
        }
        for p in &world.pop_animations {
            scene::paint_pop_animation(ctx, p);
        }

        ctx.restore();

        // Words are upright, so they are drawn after the flip is undone:
        // the seconds left on each cure, and the points off each one done.
        let text_scale = (lb.scale as f64).clamp(0.6, 1.0);
        for v in &world.viruses {
            if v.cure_progress().is_none() {
                continue;
            }
            let (x, y) = lb.to_widget(v.x, v.y);
            paint_text_pill(
                ctx,
                &self.fonts,
                &format!("{:.1}s", v.cure_seconds_left()),
                x,
                y + (CURE_RING_RADIUS + 20.0) * lb.scale as f64,
                PillStyle {
                    font_size: 17.0 * text_scale,
                    text: theme::LIME_500,
                    border: theme::LIME_500.with_alpha(0.55),
                },
            );
        }
        for pop in &world.score_pops {
            let t = pop.progress.clamp(0.0, 1.0);
            let rise = 1.0 - (1.0 - t).powi(2);
            let alpha = if t > 0.6 { (1.0 - t) / 0.4 } else { 1.0 };
            let (x, y) = lb.to_widget(pop.x, pop.y);
            ctx.set_font(self.fonts.extrabold_italic.clone());
            ctx.set_font_size(26.0 * text_scale);
            ctx.set_fill_color(theme::LIME_500.with_alpha(alpha));
            fill_text_centered(
                ctx,
                &format!("+{}", pop.amount),
                x,
                y + (34.0 + 36.0 * rise as f64) * lb.scale as f64,
                0.0,
            );
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if let Some((x, y)) = self.event_to_logical(*pos) {
                    let mut model = self.model.borrow_mut();
                    let m = &mut *model;
                    update::on_pointer_down(&mut m.world, &mut m.physics, x, y);
                    return EventResult::Consumed;
                }
            }
            Event::MouseMove { pos } => {
                if let Some((x, y)) = self.event_to_logical(*pos) {
                    let mut model = self.model.borrow_mut();
                    update::on_pointer_move(&mut model.world, x, y);
                }
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } => {
                let mut model = self.model.borrow_mut();
                let m = &mut *model;
                update::on_pointer_up(&mut m.world, &mut m.physics);
                return EventResult::Consumed;
            }
            _ => {}
        }
        EventResult::Ignored
    }

    fn needs_draw(&self) -> bool {
        // Continuous animation — always request a redraw.
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consts::{VIRTUAL_HEIGHT, VIRTUAL_WIDTH};

    /// On the wide canvas the level is drawn 1:1 inside the arena line.
    #[test]
    fn the_wide_field_is_drawn_one_to_one() {
        let lb = field_letterbox(
            Rect::new(0.0, 0.0, theme::APP_W, theme::APP_H),
            (VIRTUAL_WIDTH, VIRTUAL_HEIGHT),
        );
        assert!((lb.scale - 1.0).abs() < 1e-6);
        assert_eq!(lb.rect(), Rect::new(132.0, 12.0, 1016.0, 696.0));
        // Top-left of the field is the top-left of the arena.
        assert_eq!(lb.to_widget(0.0, 0.0), (132.0, 708.0));
        assert_eq!(lb.to_field(Point::new(132.0, 708.0)), Some((0.0, 0.0)));
        assert_eq!(lb.to_field(Point::new(60.0, 300.0)), None);
    }

    /// A wide level shown after the window turned upright is fitted into
    /// the upright dish, smaller but whole, and points still map both ways.
    #[test]
    fn a_wide_field_fits_whole_in_the_upright_dish() {
        let bounds = Rect::new(0.0, 0.0, theme::UPRIGHT_W, theme::UPRIGHT_MIN_H);
        let lb = field_letterbox(bounds, (VIRTUAL_WIDTH, VIRTUAL_HEIGHT));
        assert!(lb.scale < 1.0 && lb.scale > 0.6);
        let slot = CanvasLayout::of(bounds).arena_slot();
        let r = lb.rect();
        assert!(r.x >= slot.x - 1e-3 && r.right() <= slot.right() + 1e-3);
        assert!(r.y >= slot.y - 1e-3 && r.top() <= slot.top() + 1e-3);
        let (wx, wy) = lb.to_widget(500.0, 300.0);
        let (fx, fy) = lb.to_field(Point::new(wx, wy)).expect("inside the field");
        assert!((fx - 500.0).abs() < 0.01 && (fy - 300.0).abs() < 0.01);
    }
}

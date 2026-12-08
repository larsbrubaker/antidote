//! `HudWidget` — the level's read-outs and controls around the dish.
//!
//! On the wide canvas they stand in two 120-unit rails:
//!
//! - **Left rail**: pause button, LEVEL number, LIVES pips, the ANTIDOTE
//!   tube with its % read-out.
//! - **Right rail**: fullscreen + sound buttons, SCORE, BEST (gold), and at
//!   the foot the count of viruses still TO CURE.
//!
//! On the upright canvas the same things lie along a bar above the dish and
//! a bar below it; [`crate::ui::hud_upright`] paints those.
//!
//! The buttons are painted + hit-tested here rather than using
//! `agg_gui::widgets::Button` — they're icon buttons with hard shadows and
//! active states the stock button theme doesn't model. Only the rails (or
//! bars) claim pointer events; the dish between them falls through to the
//! game canvas underneath.

use agg_gui::geometry::Size;
use agg_gui::{Color, DrawCtx, Event, EventResult, MouseButton, Point, Rect, Widget};

use crate::game::state::Phase;
use crate::theme::{self, Fonts};
use crate::ui::dish_art::paint_virus_mark;
use crate::ui::game_model::SharedModel;
use crate::ui::hud_parts::{
    paint_icon_button, paint_lives_pips, paint_meter, spend_label, ButtonState, MeterAxis,
};
use crate::ui::hud_upright;
use crate::ui::icons::Icon;
use crate::ui::layout::CanvasLayout;
use crate::ui::paint_util::{
    fill_text_centered, fill_text_tracked, fmt_thousands, measure_tracked,
};
use crate::ui::petri_kit::{paint_text_pill, PillStyle};

/// Vertical positions (screen-space, top-down) of the rail blocks,
/// converted to Y-up at paint time. All values in design units.
const PAD_TOP: f64 = 24.0;
const BTN: f64 = theme::RAIL_BUTTON;
const BTN_GAP: f64 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RailButton {
    Pause,
    Fullscreen,
    Mute,
}

/// What the HUD shows this frame, read from the model in one borrow.
#[derive(Clone, Copy, Debug)]
pub struct HudState {
    pub level: u32,
    pub lives: u8,
    pub score: u64,
    pub best: u64,
    /// Antidote left, 0..1.
    pub antidote: f32,
    /// Antidote the bubble being grown has used so far, 0..1.
    pub spend: f32,
    pub to_cure: usize,
    pub paused: bool,
    pub muted: bool,
}

pub struct HudWidget {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    model: SharedModel,
    fonts: Fonts,
    hovered: Option<RailButton>,
    pressed: Option<RailButton>,
}

impl HudWidget {
    pub fn new(model: SharedModel, fonts: Fonts) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            model,
            fonts,
            hovered: None,
            pressed: None,
        }
    }

    fn layout_now(&self) -> CanvasLayout {
        CanvasLayout::of(self.bounds)
    }

    fn right_rail_x(&self) -> f64 {
        self.bounds.width - theme::RAIL_W
    }

    /// Button rects in local Y-up coordinates; `None` for a button this
    /// layout has no room for (the upright bars carry only pause — sound and
    /// fullscreen are on the title screen).
    fn button_rect(&self, b: RailButton) -> Option<Rect> {
        if self.layout_now().is_upright() {
            return (b == RailButton::Pause).then(|| hud_upright::pause_rect(self.bounds));
        }
        let h = self.bounds.height;
        let y_top = |screen_y: f64| h - screen_y - BTN;
        let right_x = self.right_rail_x() + (theme::RAIL_W - BTN) * 0.5;
        Some(match b {
            RailButton::Pause => Rect::new((theme::RAIL_W - BTN) * 0.5, y_top(PAD_TOP), BTN, BTN),
            RailButton::Fullscreen => Rect::new(right_x, y_top(PAD_TOP), BTN, BTN),
            RailButton::Mute => Rect::new(right_x, y_top(PAD_TOP + BTN + BTN_GAP), BTN, BTN),
        })
    }

    fn button_at(&self, p: Point) -> Option<RailButton> {
        [RailButton::Pause, RailButton::Fullscreen, RailButton::Mute]
            .into_iter()
            .find(|b| self.button_rect(*b).is_some_and(|r| r.contains(p)))
    }

    fn button_state(&self, b: RailButton, active: bool) -> ButtonState {
        ButtonState {
            hovered: self.hovered == Some(b),
            pressed: self.pressed == Some(b),
            active,
        }
    }

    fn activate(&mut self, b: RailButton) {
        let mut m = self.model.borrow_mut();
        match b {
            RailButton::Pause => match m.world.phase {
                Phase::Playing => m.world.phase = Phase::Paused,
                Phase::Paused => m.world.phase = Phase::Playing,
                _ => {}
            },
            RailButton::Fullscreen => m.pending_fullscreen_toggle = true,
            RailButton::Mute => m.toggle_muted(),
        }
    }

    fn state(&self) -> HudState {
        let m = self.model.borrow();
        HudState {
            level: m.world.level,
            lives: m.world.lives,
            score: m.world.total_score,
            best: m.settings.best_score.max(m.world.total_score),
            antidote: m.world.antidote.clamp(0.0, 1.0),
            // Only while the clock runs: under a panel's scrim the read-out
            // would be half covered, and nothing is being spent.
            spend: if m.world.phase == Phase::Playing {
                m.world.growing_spend()
            } else {
                0.0
            },
            to_cure: m.world.viruses_left(),
            paused: m.world.phase == Phase::Paused,
            muted: m.settings.muted,
        }
    }
}

impl Widget for HudWidget {
    fn type_name(&self) -> &'static str {
        "HudWidget"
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
        available
    }

    /// Only the rails or bars claim the pointer; the dish falls through.
    fn hit_test(&self, local_pos: Point) -> bool {
        Rect::new(0.0, 0.0, self.bounds.width, self.bounds.height).contains(local_pos)
            && !self.layout_now().in_dish(local_pos)
    }

    fn is_visible(&self) -> bool {
        let phase = self.model.borrow().world.phase;
        matches!(
            phase,
            Phase::Playing
                | Phase::Paused
                | Phase::LevelComplete
                | Phase::LifeLost
                | Phase::GameOver
        )
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let s = self.state();
        if self.layout_now().is_upright() {
            let pause = self.button_state(RailButton::Pause, s.paused);
            hud_upright::paint(ctx, &self.fonts, self.bounds, &s, pause);
            return;
        }
        let h = self.bounds.height;
        let right_x = self.right_rail_x();

        // Rail panels + inner-edge hairlines framing the playfield.
        ctx.set_fill_color(theme::INK_700);
        ctx.begin_path();
        ctx.rect(0.0, 0.0, theme::RAIL_W, h);
        ctx.rect(right_x, 0.0, theme::RAIL_W, h);
        ctx.fill();
        ctx.set_stroke_color(theme::HAIRLINE);
        ctx.set_line_width(1.0);
        ctx.begin_path();
        ctx.move_to(theme::RAIL_W - 0.5, 0.0);
        ctx.line_to(theme::RAIL_W - 0.5, h);
        ctx.move_to(right_x + 0.5, 0.0);
        ctx.line_to(right_x + 0.5, h);
        ctx.stroke();

        // --- Buttons -----------------------------------------------------
        for (b, icon, active) in [
            (RailButton::Pause, Icon::Pause, s.paused),
            (RailButton::Fullscreen, Icon::Fullscreen, false),
            (
                RailButton::Mute,
                if s.muted { Icon::SoundOff } else { Icon::Sound },
                s.muted,
            ),
        ] {
            if let Some(r) = self.button_rect(b) {
                paint_icon_button(ctx, r, icon, self.button_state(b, active));
            }
        }

        // --- Left rail blocks (screen-space y, converted per call) -------
        let cx_l = theme::RAIL_W * 0.5;
        self.label(ctx, "LEVEL", cx_l, PAD_TOP + BTN + 22.0, theme::TEXT_LABEL);
        self.big_number(ctx, &s.level.to_string(), cx_l, PAD_TOP + BTN + 64.0, 40.0);

        self.label(ctx, "LIVES", cx_l, PAD_TOP + BTN + 100.0, theme::TEXT_LABEL);
        paint_lives_pips(ctx, cx_l, h - (PAD_TOP + BTN + 122.0), s.lives, 18.0);

        // Antidote block fills the remaining rail height.
        let meter_color = theme::meter_color(s.antidote);
        let meter_label_y = PAD_TOP + BTN + 156.0;
        ctx.set_font(self.fonts.bold.clone());
        ctx.set_font_size(13.0);
        ctx.set_fill_color(meter_color);
        fill_text_centered(ctx, "ANTIDOTE", cx_l, h - meter_label_y, 2.0);

        let pct_baseline_screen = h - 24.0; // 24 up from the bottom edge
        let meter_top_screen = meter_label_y + 14.0;
        let meter_bottom_screen = pct_baseline_screen - 26.0;
        let meter_h = (meter_bottom_screen - meter_top_screen).max(0.0);
        let meter = Rect::new(cx_l - 15.0, h - meter_bottom_screen, 30.0, meter_h);
        paint_meter(ctx, meter, s.antidote, s.spend, MeterAxis::Up);

        ctx.set_font(self.fonts.extrabold.clone());
        ctx.set_font_size(18.0);
        ctx.set_fill_color(meter_color);
        let pct = format!("{}%", (s.antidote * 100.0).round() as u32);
        fill_text_centered(ctx, &pct, cx_l, h - pct_baseline_screen, 0.0);

        // What the bubble being grown has cost, beside the tube at the
        // level it has drained to.
        if let Some(text) = spend_label(s.spend) {
            let y = (meter.y + meter.height * s.antidote as f64)
                .clamp(meter.y + 14.0, meter.y + meter.height - 14.0);
            paint_text_pill(
                ctx,
                &self.fonts,
                &text,
                meter.x + meter.width + 34.0,
                y,
                PillStyle {
                    font_size: 15.0,
                    text: theme::TEXT_HI,
                    border: Color::white().with_alpha(0.35),
                },
            );
        }

        // --- Right rail blocks -------------------------------------------
        let cx_r = right_x + theme::RAIL_W * 0.5;
        let score_label_y = PAD_TOP + 2.0 * BTN + BTN_GAP + 30.0;
        self.label(ctx, "SCORE", cx_r, score_label_y, theme::TEXT_LABEL);
        self.big_number(
            ctx,
            &fmt_thousands(s.score),
            cx_r,
            score_label_y + 34.0,
            30.0,
        );

        let best_label_y = score_label_y + 70.0;
        self.label(ctx, "BEST", cx_r, best_label_y, theme::TEXT_LABEL);
        ctx.set_fill_color(theme::GOLD_400);
        self.number(ctx, &fmt_thousands(s.best), cx_r, best_label_y + 26.0, 20.0);

        // Viruses still loose, at the foot of the rail.
        self.label(ctx, "TO CURE", cx_r, h - 66.0, theme::TEXT_LABEL);
        let count = s.to_cure.to_string();
        ctx.set_font(self.fonts.extrabold.clone());
        ctx.set_font_size(30.0);
        let count_w = measure_tracked(ctx, &count, 0.0);
        let mark_d = 18.0;
        let group_w = mark_d + 10.0 + count_w;
        let x0 = cx_r - group_w * 0.5;
        paint_virus_mark(ctx, x0 + mark_d * 0.5, 28.0 + 11.0, mark_d);
        ctx.set_font(self.fonts.extrabold.clone());
        ctx.set_font_size(30.0);
        ctx.set_fill_color(theme::TEXT_HI);
        fill_text_tracked(ctx, &count, x0 + mark_d + 10.0, 28.0, 0.0);
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::MouseMove { pos } => {
                let over = self.button_at(*pos);
                if over != self.hovered {
                    self.hovered = over;
                }
                EventResult::Ignored
            }
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(b) = self.button_at(*pos) {
                    self.pressed = Some(b);
                    return EventResult::Consumed;
                }
                // Swallow rail clicks so they never reach the playfield.
                EventResult::Consumed
            }
            Event::MouseUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                let was = self.pressed.take();
                if let (Some(down), Some(up)) = (was, self.button_at(*pos)) {
                    if down == up {
                        self.activate(up);
                    }
                }
                EventResult::Consumed
            }
            _ => EventResult::Ignored,
        }
    }

    fn needs_draw(&self) -> bool {
        // Live HUD numbers — keep redrawing while visible.
        true
    }
}

impl HudWidget {
    /// Uppercase tracked label centered on `cx`, `screen_y` from the top.
    fn label(&self, ctx: &mut dyn DrawCtx, text: &str, cx: f64, screen_y: f64, color: Color) {
        ctx.set_font(self.fonts.bold.clone());
        ctx.set_font_size(theme::FS_LABEL);
        ctx.set_fill_color(color);
        fill_text_centered(ctx, text, cx, self.bounds.height - screen_y, 2.5);
    }

    /// Big extrabold number centered on `cx`, shrinking to fit the rail.
    fn big_number(&self, ctx: &mut dyn DrawCtx, text: &str, cx: f64, screen_y: f64, size: f64) {
        ctx.set_fill_color(theme::TEXT_HI);
        self.number(ctx, text, cx, screen_y, size);
    }

    fn number(&self, ctx: &mut dyn DrawCtx, text: &str, cx: f64, screen_y: f64, size: f64) {
        ctx.set_font(self.fonts.extrabold.clone());
        let max_w = theme::RAIL_W - 12.0;
        let mut size = size;
        ctx.set_font_size(size);
        let w = measure_tracked(ctx, text, 0.0);
        if w > max_w {
            size *= max_w / w;
            ctx.set_font_size(size);
        }
        fill_text_centered(ctx, text, cx, self.bounds.height - screen_y, 0.0);
    }
}

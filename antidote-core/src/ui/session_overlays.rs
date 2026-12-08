//! Petri Pop pause / level-cleared / game-over overlays.
//!
//! Each is a panel centred on the dish over a scrim that covers the dish
//! only: the rails (or, upright, the bars) stay lit and live, so the score
//! and the pause button never disappear behind a menu. They share the
//! custom-painted look and button kit in [`crate::ui::petri_kit`].
//!
//! Coordinates: widget-local Y-up. The panels are laid out from their top
//! edge down, as the mockups are; [`Column`] does the conversion.

use agg_gui::geometry::Size;
use agg_gui::{DrawCtx, Event, EventResult, Point, Rect, Widget};

use crate::game::state::Phase;
use crate::game::update;
use crate::theme::{self, Fonts};
use crate::ui::game_model::SharedModel;
use crate::ui::icons::Icon;
use crate::ui::layout::{centered_in, CanvasLayout};
use crate::ui::paint_util::{
    fill_text_centered, fill_text_right, fill_text_tracked, fmt_thousands,
};
use crate::ui::petri_kit::{
    paint_caps, paint_card, paint_heading, paint_panel, paint_pill, paint_scrim, swallow_mouse,
    ButtonKind, ButtonSet, KitButton,
};

/// Space between a panel's edge and its contents.
const PAD: f64 = 36.0;

/// A panel measured from its top edge down, the way the mockups give it.
#[derive(Clone, Copy)]
struct Column {
    panel: Rect,
}

impl Column {
    /// A `w`×`h` panel centred on the dish of a canvas with these `bounds`.
    fn on_dish(bounds: Rect, w: f64, h: f64) -> Self {
        Self {
            panel: centered_in(CanvasLayout::of(bounds).dish(), w, h),
        }
    }
    fn cx(&self) -> f64 {
        self.panel.x + self.panel.width * 0.5
    }
    /// Widget Y for a point `from_top` below the panel's top edge.
    fn y(&self, from_top: f64) -> f64 {
        self.panel.y + self.panel.height - from_top
    }
    /// A full-width row `h` tall whose top is `from_top` below the panel's.
    fn row(&self, from_top: f64, h: f64) -> Rect {
        Rect::new(
            self.panel.x + PAD,
            self.y(from_top + h),
            self.panel.width - 2.0 * PAD,
            h,
        )
    }
}

fn in_dish(bounds: Rect, p: Point) -> bool {
    CanvasLayout::of(bounds).in_dish(p)
}

fn scrim_dish(ctx: &mut dyn DrawCtx, bounds: Rect, alpha: f32) {
    paint_scrim(ctx, CanvasLayout::of(bounds).dish(), alpha);
}

/// Small rectangles of confetti scattered round the dish's centre. Offsets
/// are given for the wide dish and spread to fit whichever dish is showing.
fn paint_confetti(ctx: &mut dyn DrawCtx, bounds: Rect, time: f32, bits: &[Confetto]) {
    let dish = CanvasLayout::of(bounds).dish();
    let (cx, cy) = (dish.x + dish.width * 0.5, dish.y + dish.height * 0.5);
    let (kx, ky) = (
        dish.width / theme::PLAYFIELD_W,
        dish.height / theme::PLAYFIELD_H,
    );
    for (i, c) in bits.iter().enumerate() {
        let sway = (time * 1.6 + i as f32 * 1.9).sin() as f64;
        ctx.save();
        ctx.translate(cx + c.dx * kx, cy - c.dy_down * ky + sway * 4.0);
        ctx.rotate((c.turn_deg + sway * 14.0).to_radians());
        ctx.set_fill_color(c.color);
        ctx.begin_path();
        ctx.rounded_rect(-c.w * 0.5, -c.h * 0.5, c.w, c.h, 2.0);
        ctx.fill();
        ctx.restore();
    }
}

/// One piece of confetti: where it sits from the dish's centre (on the wide
/// dish, y down), its size, its tilt and its color.
struct Confetto {
    dx: f64,
    dy_down: f64,
    w: f64,
    h: f64,
    turn_deg: f64,
    color: agg_gui::Color,
}

const fn bit(
    dx: f64,
    dy_down: f64,
    w: f64,
    h: f64,
    turn_deg: f64,
    color: agg_gui::Color,
) -> Confetto {
    Confetto {
        dx,
        dy_down,
        w,
        h,
        turn_deg,
        color,
    }
}

// ─── Pause ──────────────────────────────────────────────────────────────────

pub struct PauseOverlay {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    model: SharedModel,
    fonts: Fonts,
    buttons: ButtonSet,
}

impl PauseOverlay {
    pub fn new(model: SharedModel, fonts: Fonts) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            model,
            fonts,
            buttons: ButtonSet::default(),
        }
    }
}

const PAUSE_W: f64 = 440.0;
const PAUSE_H: f64 = 452.0;

impl Widget for PauseOverlay {
    fn type_name(&self) -> &'static str {
        "PauseOverlay"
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
    fn is_visible(&self) -> bool {
        self.model.borrow().world.phase == Phase::Paused
    }
    /// The rails stay live while paused — only the dish is claimed.
    fn hit_test(&self, p: Point) -> bool {
        in_dish(self.bounds, p)
    }
    fn layout(&mut self, available: Size) -> Size {
        let col = Column::on_dish(
            Rect::new(0.0, 0.0, available.width, available.height),
            PAUSE_W,
            PAUSE_H,
        );
        self.buttons.clear();
        self.buttons.push(KitButton::new(
            "resume",
            col.row(146.0, 72.0),
            "RESUME",
            ButtonKind::Primary,
            26.0,
            Some(Icon::Play),
        ));
        self.buttons.push(KitButton::new(
            "restart",
            col.row(238.0, 60.0),
            "RESTART LEVEL",
            ButtonKind::Secondary,
            20.0,
            Some(Icon::Retry),
        ));
        self.buttons.push(KitButton::new(
            "menu",
            col.row(318.0, 60.0),
            "BACK TO MENU",
            ButtonKind::Secondary,
            20.0,
            Some(Icon::Back),
        ));
        available
    }
    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        scrim_dish(ctx, self.bounds, 0.78);
        let col = Column::on_dish(self.bounds, PAUSE_W, PAUSE_H);
        paint_panel(ctx, col.panel);
        paint_heading(
            ctx,
            &self.fonts,
            "PAUSED",
            col.cx(),
            col.y(80.0),
            theme::TEXT_HI,
        );
        let (level, left) = {
            let w = &self.model.borrow().world;
            (w.level, w.viruses_left())
        };
        paint_caps(
            ctx,
            &self.fonts,
            &format!("LEVEL {level} \u{b7} {left} TO CURE"),
            col.cx(),
            col.y(122.0),
            theme::TEXT_MID,
        );
        self.buttons.paint(ctx, &self.fonts);
        ctx.set_font(self.fonts.medium.clone());
        ctx.set_font_size(theme::FS_CAPTION);
        ctx.set_fill_color(theme::TEXT_MID);
        fill_text_centered(ctx, "Esc or P resumes", col.cx(), col.y(412.0), 0.0);
    }
    fn on_event(&mut self, event: &Event) -> EventResult {
        if let Some(id) = self.buttons.on_event(event) {
            match id {
                "resume" => self.model.borrow_mut().world.phase = Phase::Playing,
                "restart" => {
                    let mut m = self.model.borrow_mut();
                    let m = &mut *m;
                    update::restart_level(&mut m.world, &mut m.physics);
                }
                "menu" => self.model.borrow_mut().reset_world(),
                _ => {}
            }
            return EventResult::Consumed;
        }
        swallow_mouse(event)
    }
    fn needs_draw(&self) -> bool {
        self.is_visible()
    }
}

// ─── Level cleared ─────────────────────────────────────────────────────────

pub struct LevelCompleteOverlay {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    model: SharedModel,
    fonts: Fonts,
    buttons: ButtonSet,
}

const LC_W: f64 = 520.0;
const LC_H: f64 = 516.0;

const LEVEL_CLEARED_CONFETTI: [Confetto; 6] = [
    bit(-330.0, -180.0, 12.0, 16.0, 24.0, theme::LIME_500),
    bit(310.0, -210.0, 10.0, 14.0, -30.0, theme::GOLD_400),
    bit(380.0, 180.0, 12.0, 16.0, 40.0, theme::CORAL_500),
    bit(400.0, -30.0, 11.0, 15.0, -18.0, theme::LIME_500),
    bit(-360.0, 160.0, 9.0, 9.0, 0.0, theme::VIOLET_400),
    bit(-400.0, -20.0, 8.0, 12.0, 50.0, theme::TEXT_HI),
];

impl LevelCompleteOverlay {
    pub fn new(model: SharedModel, fonts: Fonts) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            model,
            fonts,
            buttons: ButtonSet::default(),
        }
    }

    /// One line of the score card: a tracked label on the left, a number on
    /// the right, both on `baseline`.
    fn score_row(
        &self,
        ctx: &mut dyn DrawCtx,
        card: Rect,
        baseline: f64,
        label: &str,
        value: (&str, f64, agg_gui::Color),
    ) {
        ctx.set_font(self.fonts.bold.clone());
        ctx.set_font_size(theme::FS_LABEL);
        ctx.set_fill_color(theme::TEXT_LABEL);
        fill_text_tracked(ctx, label, card.x + 22.0, baseline, 2.5);
        let (text, size, color) = value;
        ctx.set_font(self.fonts.extrabold.clone());
        ctx.set_font_size(size);
        ctx.set_fill_color(color);
        fill_text_right(ctx, text, card.x + card.width - 22.0, baseline, 0.0);
    }
}

impl Widget for LevelCompleteOverlay {
    fn type_name(&self) -> &'static str {
        "LevelCompleteOverlay"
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
    fn is_visible(&self) -> bool {
        self.model.borrow().world.phase == Phase::LevelComplete
    }
    fn hit_test(&self, p: Point) -> bool {
        in_dish(self.bounds, p)
    }
    fn layout(&mut self, available: Size) -> Size {
        let col = Column::on_dish(
            Rect::new(0.0, 0.0, available.width, available.height),
            LC_W,
            LC_H,
        );
        self.buttons.clear();
        self.buttons.push(KitButton::new(
            "next",
            col.row(332.0, 72.0),
            "NEXT LEVEL",
            ButtonKind::Primary,
            26.0,
            Some(Icon::Play),
        ));
        self.buttons.push(KitButton::new(
            "menu",
            col.row(424.0, 56.0),
            "BACK TO MENU",
            ButtonKind::Secondary,
            18.0,
            Some(Icon::Back),
        ));
        available
    }
    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        scrim_dish(ctx, self.bounds, 0.78);
        let (level, level_score, total, antidote, time) = {
            let m = self.model.borrow();
            (
                m.world.level,
                m.world.current_level_score(),
                m.world.total_score,
                m.world.antidote.clamp(0.0, 1.0),
                m.epoch.elapsed().as_secs_f32(),
            )
        };
        paint_confetti(ctx, self.bounds, time, &LEVEL_CLEARED_CONFETTI);

        let col = Column::on_dish(self.bounds, LC_W, LC_H);
        paint_panel(ctx, col.panel);
        paint_caps(
            ctx,
            &self.fonts,
            &format!("LEVEL {level}"),
            col.cx(),
            col.y(50.0),
            theme::TEXT_MID,
        );
        paint_heading(
            ctx,
            &self.fonts,
            "DISH CLEARED",
            col.cx(),
            col.y(118.0),
            theme::LIME_500,
        );

        // The score card. Only what the game really awards is shown as
        // points; the antidote left is a read-out, not a bonus.
        let card = col.row(146.0, 166.0);
        paint_card(ctx, card);
        self.score_row(
            ctx,
            card,
            col.y(187.0),
            "VIRUSES CURED",
            (
                &format!("+{}", fmt_thousands(level_score)),
                24.0,
                theme::TEXT_HI,
            ),
        );
        self.score_row(
            ctx,
            card,
            col.y(226.0),
            "ANTIDOTE LEFT",
            (
                &format!("{}%", (antidote * 100.0).round() as u32),
                24.0,
                theme::LIME_500,
            ),
        );
        ctx.set_stroke_color(theme::HAIRLINE);
        ctx.set_line_width(1.0);
        ctx.begin_path();
        ctx.move_to(card.x + 22.0, col.y(242.0));
        ctx.line_to(card.x + card.width - 22.0, col.y(242.0));
        ctx.stroke();
        self.score_row(
            ctx,
            card,
            col.y(286.0),
            "TOTAL",
            (&fmt_thousands(total), 34.0, theme::TEXT_HI),
        );

        self.buttons.paint(ctx, &self.fonts);
    }
    fn on_event(&mut self, event: &Event) -> EventResult {
        if let Some(id) = self.buttons.on_event(event) {
            match id {
                "next" => {
                    let mut m = self.model.borrow_mut();
                    let m = &mut *m;
                    update::advance_to_next_level(&mut m.world, &mut m.physics);
                }
                "menu" => self.model.borrow_mut().reset_world(),
                _ => {}
            }
            return EventResult::Consumed;
        }
        swallow_mouse(event)
    }
    fn needs_draw(&self) -> bool {
        self.is_visible()
    }
}

// ─── Game over ─────────────────────────────────────────────────────────────

pub struct GameOverOverlay {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    model: SharedModel,
    fonts: Fonts,
    buttons: ButtonSet,
}

const GO_W: f64 = 520.0;
/// Panel height without the NEW BEST pill; the pill and its gap add
/// [`GO_PILL`].
const GO_H: f64 = 434.0;
const GO_PILL: f64 = 50.0;

const NEW_BEST_CONFETTI: [Confetto; 8] = [
    bit(-340.0, -240.0, 10.0, 18.0, 20.0, theme::GOLD_400),
    bit(-270.0, 60.0, 8.0, 14.0, -30.0, theme::LIME_500),
    bit(-380.0, 200.0, 12.0, 8.0, 12.0, theme::GOLD_400),
    bit(340.0, -220.0, 10.0, 16.0, 40.0, theme::LIME_500),
    bit(380.0, 20.0, 8.0, 14.0, -15.0, theme::GOLD_400),
    bit(300.0, 230.0, 12.0, 8.0, 25.0, theme::TEXT_HI),
    bit(-190.0, -270.0, 8.0, 8.0, 0.0, theme::TEXT_HI),
    bit(240.0, -290.0, 8.0, 12.0, 60.0, theme::GOLD_400),
];

impl GameOverOverlay {
    pub fn new(model: SharedModel, fonts: Fonts) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            model,
            fonts,
            buttons: ButtonSet::default(),
        }
    }

    fn is_new_best(&self) -> bool {
        let m = self.model.borrow();
        m.world.total_score > 0 && m.world.total_score > m.session_start_best
    }

    /// The panel, and how far its contents are pushed down by the pill.
    fn column(&self, bounds: Rect) -> (Column, f64) {
        let shift = if self.is_new_best() { GO_PILL } else { 0.0 };
        (Column::on_dish(bounds, GO_W, GO_H + shift), shift)
    }
}

impl Widget for GameOverOverlay {
    fn type_name(&self) -> &'static str {
        "GameOverOverlay"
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
    fn is_visible(&self) -> bool {
        self.model.borrow().world.phase == Phase::GameOver
    }
    fn hit_test(&self, p: Point) -> bool {
        in_dish(self.bounds, p)
    }
    fn layout(&mut self, available: Size) -> Size {
        let new_best = self.is_new_best();
        let (col, shift) = self.column(Rect::new(0.0, 0.0, available.width, available.height));
        self.buttons.clear();
        self.buttons.push(KitButton::new(
            "again",
            col.row(250.0 + shift, 72.0),
            "PLAY AGAIN",
            if new_best {
                ButtonKind::Gold
            } else {
                ButtonKind::Primary
            },
            26.0,
            Some(Icon::Retry),
        ));
        self.buttons.push(KitButton::new(
            "menu",
            col.row(342.0 + shift, 56.0),
            "BACK TO MENU",
            ButtonKind::Secondary,
            18.0,
            Some(Icon::Back),
        ));
        available
    }
    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        scrim_dish(ctx, self.bounds, 0.82);
        let new_best = self.is_new_best();
        let (score, prev_best, best, level, time) = {
            let m = self.model.borrow();
            (
                m.world.total_score,
                m.session_start_best,
                m.settings.best_score,
                m.world.level,
                m.epoch.elapsed().as_secs_f32(),
            )
        };
        if new_best {
            paint_confetti(ctx, self.bounds, time, &NEW_BEST_CONFETTI);
        }

        let (col, shift) = self.column(self.bounds);
        paint_panel(ctx, col.panel);
        let cx = col.cx();

        if new_best {
            ctx.set_font(self.fonts.extrabold.clone());
            ctx.set_font_size(theme::FS_CAPTION);
            let text = "NEW BEST";
            let w = crate::ui::paint_util::measure_tracked(ctx, text, 2.5) + 32.0;
            paint_pill(
                ctx,
                Rect::new(cx - w * 0.5, col.y(66.0), w, 30.0),
                theme::GOLD_400.with_alpha(0.14),
                theme::GOLD_400.with_alpha(0.6),
            );
            ctx.set_fill_color(theme::GOLD_400);
            fill_text_centered(ctx, text, cx, col.y(56.5), 2.5);
        }

        paint_heading(
            ctx,
            &self.fonts,
            "GAME OVER",
            cx,
            col.y(80.0 + shift),
            theme::TEXT_HI,
        );

        ctx.set_font(self.fonts.extrabold.clone());
        ctx.set_font_size(if new_best { 84.0 } else { 72.0 });
        ctx.set_fill_color(if new_best {
            theme::GOLD_400
        } else {
            theme::TEXT_HI
        });
        fill_text_centered(ctx, &fmt_thousands(score), cx, col.y(180.0 + shift), 0.0);

        let mut line = format!("REACHED LEVEL {level}");
        if new_best && prev_best > 0 {
            line.push_str(&format!(" \u{b7} BEAT {}", fmt_thousands(prev_best)));
        } else if !new_best && best > 0 {
            line.push_str(&format!(" \u{b7} BEST {}", fmt_thousands(best)));
        }
        paint_caps(
            ctx,
            &self.fonts,
            &line,
            cx,
            col.y(226.0 + shift),
            theme::TEXT_MID,
        );

        self.buttons.paint(ctx, &self.fonts);
    }
    fn on_event(&mut self, event: &Event) -> EventResult {
        if let Some(id) = self.buttons.on_event(event) {
            match id {
                "again" => {
                    let mut m = self.model.borrow_mut();
                    if m.is_mobile {
                        m.pending_enter_fullscreen = true;
                    }
                    m.session_start_best = m.settings.best_score;
                    let m = &mut *m;
                    update::start_new_game(&mut m.world, &mut m.physics);
                }
                "menu" => self.model.borrow_mut().reset_world(),
                _ => {}
            }
            return EventResult::Consumed;
        }
        swallow_mouse(event)
    }
    fn needs_draw(&self) -> bool {
        self.is_visible()
    }
}

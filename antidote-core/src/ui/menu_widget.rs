//! The title screen.
//!
//! The whole canvas is one dish with a few viruses idling in it. Over it:
//! the logo, one big PLAY, a pill with the player's best and the furthest
//! level they have reached, and a row of three plain buttons — how to play,
//! saves, fullscreen. Sound sits in the corner. There is no menu bar: every
//! action on this screen is a button you can see.
//!
//! On the upright canvas the same things stack down the middle.
//!
//! Buttons are immediate-mode [`ButtonSet`]s (see [`crate::ui::petri_kit`]);
//! clicks map to model mutations here.
//!
//! Coordinates: widget-local Y-up. Design-space "y from top" values from
//! the mockups convert as `y_up = height - y_top`.

use agg_gui::geometry::Size;
use agg_gui::{DrawCtx, Event, EventResult, Rect, Widget};

use crate::game::state::Phase;
use crate::theme::{self, Fonts};
use crate::ui::dish_art::{paint_logo, paint_menu_dish};
use crate::ui::game_model::{MenuView, SharedModel};
use crate::ui::icons::Icon;
use crate::ui::layout::CanvasLayout;
use crate::ui::paint_util::{
    fill_text_centered, fill_text_tracked, fmt_thousands, measure_tracked,
};
use crate::ui::petri_kit::{paint_pill, swallow_mouse, ButtonKind, ButtonSet, KitButton};

/// Where the title screen's parts go on one of the two canvases. Every `y`
/// is measured down from the canvas top.
struct TitlePlan {
    logo_size: f64,
    logo_baseline: f64,
    tagline_baseline: f64,
    /// PLAY: top edge, width, height, font size.
    play: (f64, f64, f64, f64),
    /// RESUME, shown only with a saved session: top edge and height.
    resume: (f64, f64),
    /// Top edge of the best / reached pill, without and with RESUME above.
    pill_top: (f64, f64),
    /// The three plain buttons: `(id, label, icon, rect)` in Y-up units.
    row: [(&'static str, &'static str, Icon, Rect); 3],
    sound: Rect,
}

fn plan(layout: CanvasLayout) -> TitlePlan {
    let (w, h) = (layout.w, layout.h);
    let cx = w * 0.5;
    if layout.is_upright() {
        // Sits a little above the middle; a taller phone moves it down.
        let s = (h - theme::UPRIGHT_MIN_H) * 0.3;
        let stacked = |top: f64| Rect::new(cx - 210.0, h - (top + s) - 68.0, 420.0, 68.0);
        TitlePlan {
            logo_size: 104.0,
            logo_baseline: 300.0 + s,
            tagline_baseline: 350.0 + s,
            play: (430.0 + s, 420.0, 96.0, 36.0),
            resume: (548.0 + s, 64.0),
            pill_top: (556.0 + s, 638.0 + s),
            row: [
                ("help", "HOW TO PLAY", Icon::Help, stacked(770.0)),
                ("saves", "SAVES", Icon::Import, stacked(856.0)),
                ("fullscreen", "FULLSCREEN", Icon::Fullscreen, stacked(942.0)),
            ],
            sound: Rect::new(w - 28.0 - 72.0, 28.0, 72.0, 72.0),
        }
    } else {
        // Three buttons in a row, centred, 56 tall at 64 from the bottom.
        let widths = [244.0, 164.0, 236.0];
        let gap = 16.0;
        let total: f64 = widths.iter().sum::<f64>() + 2.0 * gap;
        let x0 = cx - total * 0.5;
        let in_row = |i: usize| {
            let x = x0 + widths[..i].iter().sum::<f64>() + gap * i as f64;
            Rect::new(x, 64.0, widths[i], 56.0)
        };
        TitlePlan {
            logo_size: 120.0,
            logo_baseline: 221.0,
            tagline_baseline: 269.0,
            play: (330.0, 340.0, 84.0, 32.0),
            resume: (434.0, 56.0),
            pill_top: (436.0, 510.0),
            row: [
                ("help", "HOW TO PLAY", Icon::Help, in_row(0)),
                ("saves", "SAVES", Icon::Import, in_row(1)),
                ("fullscreen", "FULLSCREEN", Icon::Fullscreen, in_row(2)),
            ],
            sound: Rect::new(w - 32.0 - 56.0, 28.0, 56.0, 56.0),
        }
    }
}

pub struct MainMenuOverlay {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    model: SharedModel,
    fonts: Fonts,
    buttons: ButtonSet,
}

impl MainMenuOverlay {
    pub fn new(model: SharedModel, fonts: Fonts) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            model,
            fonts,
            buttons: ButtonSet::default(),
        }
    }

    /// The level a RESUME button would go back to, if a session worth
    /// resuming is saved.
    fn resume_level(&self) -> Option<u32> {
        self.model
            .borrow()
            .settings
            .saved_session
            .as_ref()
            .filter(|s| s.level > 1 || s.total_score > 0)
            .map(|s| s.level)
    }

    fn rebuild_buttons(&mut self, layout: CanvasLayout) {
        let p = plan(layout);
        let (h, cx) = (layout.h, layout.w * 0.5);
        let muted = self.model.borrow().settings.muted;
        self.buttons.clear();
        let (top, w, height, fs) = p.play;
        self.buttons.push(KitButton::new(
            "play",
            Rect::new(cx - w * 0.5, h - top - height, w, height),
            "PLAY",
            ButtonKind::Primary,
            fs,
            Some(Icon::Play),
        ));
        if let Some(level) = self.resume_level() {
            let (top, height) = p.resume;
            self.buttons.push(KitButton::new(
                "resume",
                Rect::new(cx - w * 0.5, h - top - height, w, height),
                &format!("RESUME \u{b7} LEVEL {level}"),
                ButtonKind::Secondary,
                19.0,
                None,
            ));
        }
        let row_fs = if layout.is_upright() { 20.0 } else { 18.0 };
        for (id, label, icon, rect) in p.row {
            self.buttons.push(KitButton::new(
                id,
                rect,
                label,
                ButtonKind::Secondary,
                row_fs,
                Some(icon),
            ));
        }
        self.buttons.push(KitButton::new(
            "sound",
            p.sound,
            "",
            ButtonKind::Secondary,
            row_fs,
            Some(if muted { Icon::SoundOff } else { Icon::Sound }),
        ));
    }

    /// "BEST 48,200 | REACHED LEVEL 7" in a pill centred on `cx`, its top
    /// edge `top` below the canvas top. Draws nothing for a player who has
    /// not played yet.
    fn paint_record_pill(&self, ctx: &mut dyn DrawCtx, cx: f64, top: f64) {
        let (best, reached) = {
            let m = self.model.borrow();
            (m.settings.best_score, m.settings.reached_level())
        };
        // (label, value, value color), left to right.
        let mut parts: Vec<(&str, String, agg_gui::Color)> = Vec::new();
        if best > 0 {
            parts.push(("BEST", fmt_thousands(best), theme::GOLD_400));
        }
        if reached > 0 {
            parts.push(("REACHED", format!("LEVEL {reached}"), theme::TEXT_HI));
        }
        if parts.is_empty() {
            return;
        }
        const GAP: f64 = 14.0;
        const PAD: f64 = 18.0;
        const H: f64 = 42.0;
        let fonts = &self.fonts;
        let mut widths = Vec::with_capacity(parts.len());
        for (label, value, _) in &parts {
            ctx.set_font(fonts.bold.clone());
            ctx.set_font_size(theme::FS_LABEL);
            let lw = measure_tracked(ctx, label, 2.5);
            ctx.set_font(fonts.extrabold.clone());
            ctx.set_font_size(theme::FS_BEST);
            let vw = measure_tracked(ctx, value, 0.0);
            widths.push((lw, vw));
        }
        let content: f64 = widths.iter().map(|(lw, vw)| lw + GAP + vw).sum::<f64>()
            + (parts.len() - 1) as f64 * (2.0 * GAP + 1.0);
        let h = self.bounds.height;
        let pill = Rect::new(
            cx - content * 0.5 - PAD,
            h - top - H,
            content + 2.0 * PAD,
            H,
        );
        paint_pill(ctx, pill, theme::INK_700.with_alpha(0.9), theme::HAIRLINE);

        let mid = pill.y + H * 0.5;
        let mut x = pill.x + PAD;
        for (i, ((label, value, color), (lw, vw))) in parts.iter().zip(&widths).enumerate() {
            if i > 0 {
                x += GAP;
                ctx.set_stroke_color(theme::HAIRLINE);
                ctx.set_line_width(1.0);
                ctx.begin_path();
                ctx.move_to(x + 0.5, mid - 9.0);
                ctx.line_to(x + 0.5, mid + 9.0);
                ctx.stroke();
                x += 1.0 + GAP;
            }
            ctx.set_font(fonts.bold.clone());
            ctx.set_font_size(theme::FS_LABEL);
            ctx.set_fill_color(theme::TEXT_LABEL);
            fill_text_tracked(ctx, label, x, mid - theme::FS_LABEL * 0.36, 2.5);
            x += lw + GAP;
            ctx.set_font(fonts.extrabold.clone());
            ctx.set_font_size(theme::FS_BEST);
            ctx.set_fill_color(*color);
            fill_text_tracked(ctx, value, x, mid - theme::FS_BEST * 0.36, 0.0);
            x += vw;
        }
    }
}

impl Widget for MainMenuOverlay {
    fn type_name(&self) -> &'static str {
        "MainMenuOverlay"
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
        let m = self.model.borrow();
        m.world.phase == Phase::Start && m.menu_view == MenuView::Main
    }
    fn layout(&mut self, available: Size) -> Size {
        // Rects depend only on the canvas shape and whether a session is
        // saved, so rebuilding each pass is cheap and always current.
        self.rebuild_buttons(CanvasLayout::of(Rect::new(
            0.0,
            0.0,
            available.width,
            available.height,
        )));
        available
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let layout = CanvasLayout::of(self.bounds);
        let (w, h) = (layout.w, layout.h);
        let time = self.model.borrow().epoch.elapsed().as_secs_f32();
        paint_menu_dish(ctx, &self.fonts, layout, time, true);

        let p = plan(layout);
        let cx = w * 0.5;
        paint_logo(ctx, &self.fonts, cx, h - p.logo_baseline, p.logo_size, time);
        ctx.set_font(self.fonts.extrabold.clone());
        ctx.set_font_size(20.0);
        ctx.set_fill_color(theme::LIME_500);
        fill_text_centered(
            ctx,
            "TRAP \u{2019}EM \u{b7} CURE \u{2019}EM",
            cx,
            h - p.tagline_baseline,
            6.0,
        );

        let pill_top = if self.resume_level().is_some() {
            p.pill_top.1
        } else {
            p.pill_top.0
        };
        self.paint_record_pill(ctx, cx, pill_top);

        // Footer caption: beside the sound button on the wide canvas, under
        // the buttons on the upright one.
        ctx.set_font(self.fonts.medium.clone());
        ctx.set_font_size(14.0);
        ctx.set_fill_color(theme::TEXT_MID);
        let caption = "v2.0 \u{b7} saves stay on this device";
        if layout.is_upright() {
            fill_text_tracked(ctx, caption, 36.0, 58.0, 0.0);
        } else {
            fill_text_tracked(ctx, caption, 36.0, 34.0, 0.0);
        }

        self.buttons.paint(ctx, &self.fonts);
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if let Some(id) = self.buttons.on_event(event) {
            let mut m = self.model.borrow_mut();
            match id {
                "play" => m.start_new_run(),
                "resume" => {
                    m.resume_saved_session();
                }
                "help" => m.menu_view = MenuView::Help,
                "saves" => m.menu_view = MenuView::Saves,
                "fullscreen" => m.pending_fullscreen_toggle = true,
                "sound" => m.toggle_muted(),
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

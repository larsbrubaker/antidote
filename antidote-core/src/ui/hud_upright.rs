//! The HUD on the upright canvas: a bar above the dish with pause, level,
//! lives and score, and a bar below it with the antidote meter and the count
//! of viruses still to cure. Everything is sized for a thumb on a phone held
//! tall — the same read-outs as the rails, laid along instead of down.
//!
//! [`crate::ui::hud_widget::HudWidget`] owns the state and the pause
//! button's hit-testing; this module only knows where things go.

use agg_gui::{Color, DrawCtx, Rect};

use crate::theme::{self, Fonts};
use crate::ui::dish_art::paint_virus_mark;
use crate::ui::hud_parts::{
    paint_icon_button, paint_lives_pips, paint_meter, spend_label, ButtonState, MeterAxis,
};
use crate::ui::hud_widget::HudState;
use crate::ui::icons::Icon;
use crate::ui::paint_util::{fill_text_right, fill_text_tracked, fmt_thousands, measure_tracked};
use crate::ui::petri_kit::{paint_text_pill, PillStyle};

const TOP: f64 = theme::UPRIGHT_TOP_BAR;
const BOTTOM: f64 = theme::UPRIGHT_BOTTOM_BAR;
/// Space between the canvas edge and the first thing in a bar.
const PAD_X: f64 = 26.0;
const PAUSE: f64 = 96.0;
const FS_LABEL: f64 = 20.0;
const LS_LABEL: f64 = 3.6;
const FS_NUMBER: f64 = 48.0;

/// The pause button's rect in the top bar (widget-local Y-up).
pub fn pause_rect(bounds: Rect) -> Rect {
    Rect::new(PAD_X, bounds.height - (TOP + PAUSE) * 0.5, PAUSE, PAUSE)
}

fn label(ctx: &mut dyn DrawCtx, fonts: &Fonts, text: &str, x: f64, y: f64, color: Color) {
    ctx.set_font(fonts.bold.clone());
    ctx.set_font_size(FS_LABEL);
    ctx.set_fill_color(color);
    fill_text_tracked(ctx, text, x, y, LS_LABEL);
}

fn label_width(ctx: &mut dyn DrawCtx, fonts: &Fonts, text: &str) -> f64 {
    ctx.set_font(fonts.bold.clone());
    ctx.set_font_size(FS_LABEL);
    measure_tracked(ctx, text, LS_LABEL)
}

pub fn paint(ctx: &mut dyn DrawCtx, fonts: &Fonts, bounds: Rect, s: &HudState, pause: ButtonState) {
    let (w, h) = (bounds.width, bounds.height);

    // Bars + the hairlines where they meet the dish.
    ctx.set_fill_color(theme::INK_700);
    ctx.begin_path();
    ctx.rect(0.0, h - TOP, w, TOP);
    ctx.rect(0.0, 0.0, w, BOTTOM);
    ctx.fill();
    ctx.set_stroke_color(theme::HAIRLINE);
    ctx.set_line_width(1.0);
    ctx.begin_path();
    ctx.move_to(0.0, h - TOP + 0.5);
    ctx.line_to(w, h - TOP + 0.5);
    ctx.move_to(0.0, BOTTOM - 0.5);
    ctx.line_to(w, BOTTOM - 0.5);
    ctx.stroke();

    // --- Top bar: y measured down from the canvas top ----------------------
    let top = |from_top: f64| h - from_top;
    paint_icon_button(ctx, pause_rect(bounds), Icon::Pause, pause);

    let label_y = top(60.0);
    let number_y = top(110.0);
    let mut x = PAD_X + PAUSE + 26.0;
    label(ctx, fonts, "LEVEL", x, label_y, theme::TEXT_LABEL);
    ctx.set_font(fonts.extrabold.clone());
    ctx.set_font_size(FS_NUMBER);
    ctx.set_fill_color(theme::TEXT_HI);
    let level = s.level.to_string();
    let level_w = measure_tracked(ctx, &level, 0.0);
    fill_text_tracked(ctx, &level, x, number_y, 0.0);

    x += label_width(ctx, fonts, "LEVEL").max(level_w) + 30.0;
    label(ctx, fonts, "LIVES", x, label_y, theme::TEXT_LABEL);
    let pip_d = 26.0;
    let pips_w = 3.0 * pip_d + 2.0 * pip_d * 0.44;
    paint_lives_pips(ctx, x + pips_w * 0.5, top(92.0), s.lives, pip_d);

    let right = w - PAD_X;
    ctx.set_font(fonts.bold.clone());
    ctx.set_font_size(FS_LABEL);
    ctx.set_fill_color(theme::TEXT_LABEL);
    fill_text_right(ctx, "SCORE", right, label_y, LS_LABEL);
    ctx.set_font(fonts.extrabold.clone());
    ctx.set_font_size(FS_NUMBER);
    ctx.set_fill_color(theme::TEXT_HI);
    fill_text_right(ctx, &fmt_thousands(s.score), right, number_y, 0.0);

    // --- Bottom bar: y measured up from the canvas bottom ------------------
    // Right: viruses still loose.
    let count = s.to_cure.to_string();
    ctx.set_font(fonts.extrabold.clone());
    ctx.set_font_size(FS_NUMBER);
    let count_w = measure_tracked(ctx, &count, 0.0);
    let cure_label_w = label_width(ctx, fonts, "TO CURE");
    let mark_d = 28.0;
    let block_w = cure_label_w.max(mark_d + 12.0 + count_w);
    let block_x = right - block_w;
    label(
        ctx,
        fonts,
        "TO CURE",
        block_x + (block_w - cure_label_w) * 0.5,
        112.0,
        theme::TEXT_LABEL,
    );
    let row_x = block_x + (block_w - (mark_d + 12.0 + count_w)) * 0.5;
    paint_virus_mark(ctx, row_x + mark_d * 0.5, 56.0 + 17.0, mark_d);
    ctx.set_font(fonts.extrabold.clone());
    ctx.set_font_size(FS_NUMBER);
    ctx.set_fill_color(theme::TEXT_HI);
    fill_text_tracked(ctx, &count, row_x + mark_d + 12.0, 56.0, 0.0);

    // Left: the antidote bar, its label and % above it.
    let meter_color = theme::meter_color(s.antidote);
    let meter = Rect::new(PAD_X + 4.0, 52.0, block_x - 30.0 - (PAD_X + 4.0), 40.0);
    label(ctx, fonts, "ANTIDOTE", meter.x, 112.0, meter_color);
    ctx.set_font(fonts.extrabold.clone());
    ctx.set_font_size(30.0);
    ctx.set_fill_color(meter_color);
    let pct = format!("{}%", (s.antidote * 100.0).round() as u32);
    fill_text_right(ctx, &pct, meter.x + meter.width, 109.0, 0.0);
    paint_meter(ctx, meter, s.antidote, s.spend, MeterAxis::Right);

    // What the bubble being grown has cost, under the bar where it has
    // drained to.
    if let Some(text) = spend_label(s.spend) {
        let x = (meter.x + meter.width * s.antidote as f64)
            .clamp(meter.x + 44.0, meter.x + meter.width - 44.0);
        paint_text_pill(
            ctx,
            fonts,
            &text,
            x,
            meter.y - 24.0,
            PillStyle {
                font_size: 22.0,
                text: theme::TEXT_HI,
                border: Color::white().with_alpha(0.35),
            },
        );
    }
}

//! Shared immediate-mode painting helpers for the Petri Pop widgets.
//!
//! These wrap `DrawCtx` for the design language's recurring elements: hard
//! shadows (a solid offset rounded rect — never a blur), tracked uppercase
//! labels, and thousands-separated numbers. Letter-spacing is applied here
//! by advancing per character rather than through
//! `font_settings::set_interval`, which is global and bumps the typography
//! epoch (invalidating every cached Label backbuffer) each time it changes.

use std::sync::Arc;

use agg_gui::text::Font;
use agg_gui::{Color, DrawCtx, Rect};

/// `12450` → `"12,450"`.
pub fn fmt_thousands(n: u64) -> String {
    let digits = n.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, c) in digits.chars().enumerate() {
        if i != 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Width of `text` at the current font/size with `tracking` px added
/// between characters.
pub fn measure_tracked(ctx: &mut dyn DrawCtx, text: &str, tracking: f64) -> f64 {
    let base = ctx.measure_text(text).map(|m| m.width).unwrap_or(0.0);
    let gaps = text.chars().count().saturating_sub(1) as f64;
    base + gaps * tracking
}

/// Draw `text` left-aligned at `(x, baseline_y)` with `tracking` px between
/// characters. Zero tracking falls through to a single `fill_text` call.
pub fn fill_text_tracked(ctx: &mut dyn DrawCtx, text: &str, x: f64, y: f64, tracking: f64) {
    if tracking.abs() < 1e-6 {
        ctx.fill_text(text, x, y);
        return;
    }
    let mut pen_x = x;
    let mut buf = [0u8; 4];
    for c in text.chars() {
        let s = c.encode_utf8(&mut buf);
        ctx.fill_text(s, pen_x, y);
        let advance = ctx.measure_text(s).map(|m| m.width).unwrap_or(0.0);
        pen_x += advance + tracking;
    }
}

/// Draw `text` centered on `cx` at `baseline_y` with tracking.
pub fn fill_text_centered(ctx: &mut dyn DrawCtx, text: &str, cx: f64, y: f64, tracking: f64) {
    let w = measure_tracked(ctx, text, tracking);
    fill_text_tracked(ctx, text, cx - w * 0.5, y, tracking);
}

/// Draw `text` right-aligned so it ends at `right_x`.
pub fn fill_text_right(ctx: &mut dyn DrawCtx, text: &str, right_x: f64, y: f64, tracking: f64) {
    let w = measure_tracked(ctx, text, tracking);
    fill_text_tracked(ctx, text, right_x - w, y, tracking);
}

/// One stretch of a wrapped paragraph in a single face and color.
pub struct Run<'a> {
    pub text: &'a str,
    pub font: Arc<Font>,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
}

/// Where a wrapped paragraph goes: `x` is its left edge (or, centred, the
/// middle of each line), `top_baseline` its first line's baseline (Y-up, so
/// later lines are lower).
#[derive(Clone, Copy)]
pub struct TextBox {
    pub x: f64,
    pub top_baseline: f64,
    pub max_w: f64,
    pub font_size: f64,
    pub line_h: f64,
    pub align: Align,
}

/// Draw `runs` as one paragraph wrapped at word breaks to `bx.max_w`. A
/// change of run never forces a break. Returns the last line's baseline.
pub fn fill_wrapped(ctx: &mut dyn DrawCtx, runs: &[Run], bx: TextBox) -> f64 {
    // A word, the run it belongs to, its width with and without the space
    // that follows it.
    struct Word<'a> {
        run: usize,
        text: &'a str,
        w: f64,
        w_trimmed: f64,
    }
    fn flush(ctx: &mut dyn DrawCtx, runs: &[Run], line: &[Word], bx: &TextBox, baseline: f64) {
        let Some(last) = line.last() else {
            return;
        };
        let width: f64 = line.iter().map(|w| w.w).sum::<f64>() - (last.w - last.w_trimmed);
        let mut pen = match bx.align {
            Align::Left => bx.x,
            Align::Center => bx.x - width * 0.5,
        };
        for word in line {
            let run = &runs[word.run];
            ctx.set_font(run.font.clone());
            ctx.set_font_size(bx.font_size);
            ctx.set_fill_color(run.color);
            ctx.fill_text(word.text, pen, baseline);
            pen += word.w;
        }
    }

    let mut baseline = bx.top_baseline;
    let mut line: Vec<Word> = Vec::new();
    let mut line_w = 0.0;
    for (i, run) in runs.iter().enumerate() {
        ctx.set_font(run.font.clone());
        ctx.set_font_size(bx.font_size);
        for text in run.text.split_inclusive(' ') {
            let w = ctx.measure_text(text).map(|m| m.width).unwrap_or(0.0);
            let w_trimmed = ctx
                .measure_text(text.trim_end())
                .map(|m| m.width)
                .unwrap_or(0.0);
            if line_w + w_trimmed > bx.max_w && !line.is_empty() {
                flush(ctx, runs, &line, &bx, baseline);
                line.clear();
                line_w = 0.0;
                baseline -= bx.line_h;
                // `flush` changed the font; put this run's back for measuring.
                ctx.set_font(run.font.clone());
                ctx.set_font_size(bx.font_size);
            }
            line.push(Word {
                run: i,
                text,
                w,
                w_trimmed,
            });
            line_w += w;
        }
    }
    flush(ctx, runs, &line, &bx, baseline);
    baseline
}

/// A raised surface in the design language: solid hard-shadow rect offset
/// `drop` px straight down (Y-up: below means lower y), then the fill on
/// top, then an optional 1px border stroke.
pub fn raised_rect(
    ctx: &mut dyn DrawCtx,
    r: Rect,
    radius: f64,
    drop: f64,
    fill: Color,
    shadow: Color,
    border: Option<Color>,
) {
    if drop > 0.0 {
        ctx.set_fill_color(shadow);
        ctx.begin_path();
        ctx.rounded_rect(r.x, r.y - drop, r.width, r.height, radius);
        ctx.fill();
    }
    ctx.set_fill_color(fill);
    ctx.begin_path();
    ctx.rounded_rect(r.x, r.y, r.width, r.height, radius);
    ctx.fill();
    if let Some(b) = border {
        ctx.set_stroke_color(b);
        ctx.set_line_width(1.0);
        ctx.begin_path();
        ctx.rounded_rect(r.x + 0.5, r.y + 0.5, r.width - 1.0, r.height - 1.0, radius);
        ctx.stroke();
    }
}

#[cfg(test)]
mod tests {
    use super::fmt_thousands;

    #[test]
    fn thousands_grouping() {
        assert_eq!(fmt_thousands(0), "0");
        assert_eq!(fmt_thousands(999), "999");
        assert_eq!(fmt_thousands(1000), "1,000");
        assert_eq!(fmt_thousands(12450), "12,450");
        assert_eq!(fmt_thousands(1234567), "1,234,567");
    }
}

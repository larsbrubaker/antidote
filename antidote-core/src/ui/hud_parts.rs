//! The pieces both HUD layouts are built from: the square icon button, the
//! lives pips, and the antidote meter with its "this bubble has cost you"
//! segment. [`crate::ui::hud_widget`] arranges them down two rails;
//! [`crate::ui::hud_upright`] arranges them along two bars.

use agg_gui::{Color, DrawCtx, Rect};

use crate::theme;
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::paint_util::raised_rect;

/// How a HUD button looks this frame.
#[derive(Clone, Copy, Default)]
pub struct ButtonState {
    pub hovered: bool,
    pub pressed: bool,
    /// Lime border: the thing the button toggles is on (paused, muted).
    pub active: bool,
}

/// A square raised button with one icon — pause, fullscreen, sound.
pub fn paint_icon_button(ctx: &mut dyn DrawCtx, rect: Rect, icon: Icon, state: ButtonState) {
    let mut r = rect;
    let mut drop = theme::SHADOW_DROP;
    let mut fill = theme::INK_600;
    if state.pressed {
        r.y -= theme::SHADOW_DROP - 1.0; // sink into the shadow
        drop = 1.0;
    } else if state.hovered {
        fill = Color::from_rgb8(48, 37, 80);
    }
    let border = if state.active {
        theme::LIME_500.with_alpha(0.9)
    } else {
        theme::HAIRLINE
    };
    raised_rect(
        ctx,
        r,
        theme::RADIUS_BUTTON * (r.width / theme::RAIL_BUTTON).clamp(1.0, 1.5),
        drop,
        fill,
        theme::EDGE_950,
        Some(border),
    );
    paint_icon(
        ctx,
        icon,
        r.x + r.width * 0.5,
        r.y + r.height * 0.5,
        r.width * 0.5,
        theme::TEXT_HI,
    );
}

/// A row of life pips centred on `(cx, cy)`: filled lime for a life in hand,
/// a hollow ring for one lost.
pub fn paint_lives_pips(ctx: &mut dyn DrawCtx, cx: f64, cy: f64, lives: u8, pip_d: f64) {
    let gap = pip_d * 0.44;
    let total = crate::consts::BASE_LIVES as f64;
    let span = total * pip_d + (total - 1.0) * gap;
    for i in 0..crate::consts::BASE_LIVES {
        let x = cx - span * 0.5 + i as f64 * (pip_d + gap) + pip_d * 0.5;
        ctx.begin_path();
        if i < lives {
            ctx.circle(x, cy, pip_d * 0.5);
            ctx.set_fill_color(theme::LIME_500);
            ctx.fill();
        } else {
            ctx.circle(x, cy, pip_d * 0.5 - 1.0);
            ctx.set_stroke_color(theme::TEXT_LABEL.with_alpha(0.8));
            ctx.set_line_width(2.0);
            ctx.stroke();
        }
    }
}

/// Which way a meter fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeterAxis {
    /// Bottom to top — the rail's tube.
    Up,
    /// Left to right — the upright layout's bar.
    Right,
}

/// The antidote meter: an ink pill that fills in the threshold color, with
/// quarter marks. `t` is the antidote left (0..1). `spend` is what the bubble
/// being grown has used so far: it shows as a striped pale segment just past
/// the fill, so the player sees the cost of holding on.
pub fn paint_meter(ctx: &mut dyn DrawCtx, r: Rect, t: f32, spend: f32, axis: MeterAxis) {
    let across = match axis {
        MeterAxis::Up => r.width,
        MeterAxis::Right => r.height,
    };
    let along = match axis {
        MeterAxis::Up => r.height,
        MeterAxis::Right => r.width,
    };
    let radius = across * 0.5;

    ctx.set_fill_color(theme::INK_600);
    ctx.begin_path();
    ctx.rounded_rect(r.x, r.y, r.width, r.height, radius);
    ctx.fill();
    ctx.set_stroke_color(theme::HAIRLINE);
    ctx.set_line_width(2.0);
    ctx.begin_path();
    ctx.rounded_rect(
        r.x + 1.0,
        r.y + 1.0,
        r.width - 2.0,
        r.height - 2.0,
        radius - 1.0,
    );
    ctx.stroke();

    // A pill from the meter's start, `len` long, inside the 2-unit border.
    let pill = |ctx: &mut dyn DrawCtx, len: f64| {
        let len = (len - 4.0).max(2.0);
        ctx.begin_path();
        match axis {
            MeterAxis::Up => {
                ctx.rounded_rect(r.x + 2.0, r.y + 2.0, across - 4.0, len, radius - 2.0)
            }
            MeterAxis::Right => {
                ctx.rounded_rect(r.x + 2.0, r.y + 2.0, len, across - 4.0, radius - 2.0)
            }
        }
        ctx.fill();
    };

    let t = t.clamp(0.0, 1.0) as f64;
    let before = (t + spend.max(0.0) as f64).min(1.0);
    if before - t > 0.004 {
        // What the meter read when this bubble was started, pale…
        ctx.set_fill_color(Color::white().with_alpha(0.16));
        pill(ctx, along * before);
        // …striped where it has since been spent. The stripes stop short of
        // the pill's round end, where a square clip would spill past it.
        let from = along * t;
        let to = (along * before).min(along - radius);
        if to - from > 1.0 {
            ctx.save();
            match axis {
                MeterAxis::Up => ctx.clip_rect(r.x + 2.0, r.y + from, across - 4.0, to - from),
                MeterAxis::Right => ctx.clip_rect(r.x + from, r.y + 2.0, to - from, across - 4.0),
            }
            ctx.set_stroke_color(Color::white().with_alpha(0.5));
            ctx.set_line_width(3.0);
            ctx.begin_path();
            let mut d = from - across;
            while d < to + across {
                match axis {
                    MeterAxis::Up => {
                        ctx.move_to(r.x, r.y + d);
                        ctx.line_to(r.x + across, r.y + d + across);
                    }
                    MeterAxis::Right => {
                        ctx.move_to(r.x + d, r.y);
                        ctx.line_to(r.x + d + across, r.y + across);
                    }
                }
                d += 9.0;
            }
            ctx.stroke();
            ctx.restore();
        }
    }

    if along * t > 1.0 {
        ctx.set_fill_color(theme::meter_color(t as f32));
        pill(ctx, along * t);
    }

    ctx.set_stroke_color(theme::INK_900.with_alpha(0.5));
    ctx.set_line_width(1.0);
    ctx.begin_path();
    for q in [0.25, 0.5, 0.75] {
        match axis {
            MeterAxis::Up => {
                let y = r.y + along * q;
                ctx.move_to(r.x + 2.0, y);
                ctx.line_to(r.x + across - 2.0, y);
            }
            MeterAxis::Right => {
                let x = r.x + along * q;
                ctx.move_to(x, r.y + 2.0);
                ctx.line_to(x, r.y + across - 2.0);
            }
        }
    }
    ctx.stroke();
}

/// "−8%": what the growing bubble has cost, as the meter's pill reads it.
/// `None` until it has cost a whole percent.
pub fn spend_label(spend: f32) -> Option<String> {
    let pct = (spend * 100.0).round() as u32;
    (pct >= 1).then(|| format!("\u{2212}{pct}%"))
}

#[cfg(test)]
mod tests {
    use super::spend_label;

    #[test]
    fn spend_shows_from_one_percent() {
        assert_eq!(spend_label(0.0), None);
        assert_eq!(spend_label(0.004), None);
        assert_eq!(spend_label(0.006).as_deref(), Some("\u{2212}1%"));
        assert_eq!(spend_label(0.084).as_deref(), Some("\u{2212}8%"));
    }
}

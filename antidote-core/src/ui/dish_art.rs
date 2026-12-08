//! The dishes the menus are drawn over, the logo, and the three small
//! pictures in "how to play".
//!
//! Everything here is made of the game's own parts — the same virus, bubble
//! and cure ring [`crate::render::scene`] draws in a level — so what a menu
//! shows is what the dish will look like. A virus is never drawn inside a
//! bubble: the game cannot put one there, and a picture that did would teach
//! the wrong thing. A trapped virus is one hemmed in, with its ring round it.

use agg_gui::{DrawCtx, Rect};

use crate::consts::VIRUS_RADIUS;
use crate::render::scene::{self, BubbleLook, CURE_RING_RADIUS};
use crate::theme::{self, Fonts};
use crate::ui::layout::{inset, CanvasLayout};
use crate::ui::paint_util::{fill_text_tracked, measure_tracked};
use crate::ui::petri_kit::{paint_text_pill, PillStyle};

/// Run `f` in a frame centred on `(cx, cy)` whose Y points down and whose
/// unit is `scale` canvas units — the frame the scene's entity painters
/// expect.
fn in_scene_frame(
    ctx: &mut dyn DrawCtx,
    cx: f64,
    cy: f64,
    scale: f64,
    f: impl FnOnce(&mut dyn DrawCtx),
) {
    ctx.save();
    ctx.translate(cx, cy);
    ctx.scale(scale, -scale);
    f(ctx);
    ctx.restore();
}

/// A live virus whose body is `diameter` across, centred on `(cx, cy)`.
pub fn paint_virus(ctx: &mut dyn DrawCtx, cx: f64, cy: f64, diameter: f64, phase: f32, time: f32) {
    let scale = diameter / (2.0 * VIRUS_RADIUS as f64);
    in_scene_frame(ctx, cx, cy, scale, |c| {
        scene::paint_virus_at(c, 0.0, 0.0, phase, time, true)
    });
}

/// A bubble `diameter` across, centred on `(cx, cy)`.
pub fn paint_bubble(ctx: &mut dyn DrawCtx, cx: f64, cy: f64, diameter: f64, look: BubbleLook) {
    in_scene_frame(ctx, cx, cy, 1.0, |c| {
        scene::paint_bubble_at(c, 0.0, 0.0, diameter * 0.5, look)
    });
}

/// A growing bubble with its dashed ring and pointer ring.
fn paint_growing(ctx: &mut dyn DrawCtx, cx: f64, cy: f64, diameter: f64, time: f32) {
    in_scene_frame(ctx, cx, cy, 1.0, |c| {
        scene::paint_bubble_at(c, 0.0, 0.0, diameter * 0.5, BubbleLook::GROWING);
        scene::paint_growing_marks(c, 0.0, 0.0, diameter * 0.5, time as f64);
    });
}

/// A boxed-in virus: the virus, its cure ring part-way round, and the pill
/// with the seconds left, above the ring.
fn paint_trapped_virus(
    ctx: &mut dyn DrawCtx,
    fonts: &Fonts,
    center: (f64, f64),
    diameter: f64,
    time: f32,
    pill: Option<(&str, (f64, f64))>,
) {
    let (cx, cy) = center;
    let scale = diameter / (2.0 * VIRUS_RADIUS as f64);
    in_scene_frame(ctx, cx, cy, scale, |c| {
        scene::paint_virus_at(c, 0.0, 0.0, 1.3, time, false);
    });
    let ring = CURE_RING_RADIUS * scale;
    in_scene_frame(ctx, cx, cy, 1.0, |c| {
        scene::paint_cure_ring(c, 0.0, 0.0, ring, 0.6)
    });
    if let Some((text, (px, py))) = pill {
        paint_text_pill(
            ctx,
            fonts,
            text,
            px,
            py,
            PillStyle {
                font_size: 17.0,
                text: theme::LIME_500,
                border: theme::LIME_500.with_alpha(0.55),
            },
        );
    }
}

/// The dish behind a menu: the whole canvas as one dish with its arena line,
/// a few viruses idling about and a quiet bubble. With `trapped`, one virus
/// is hemmed in against the wall by a bubble, its cure ring running — the
/// title screen's one-glance summary of the game.
pub fn paint_menu_dish(
    ctx: &mut dyn DrawCtx,
    fonts: &Fonts,
    layout: CanvasLayout,
    time: f32,
    trapped: bool,
) {
    let (w, h) = (layout.w, layout.h);
    let full = Rect::new(0.0, 0.0, w, h);
    scene::paint_dish_panel(ctx, full);
    scene::paint_arena_stroke(ctx, inset(full, theme::ARENA_INSET));

    // (x, y from the top, body diameter) of the idling viruses, the quiet
    // bubble's centre, and where the trapped group sits.
    let (viruses, quiet, group) = if layout.is_upright() {
        // The title's buttons move down on a taller phone (see the title
        // screen's plan); the virus beside them and the bubble under them
        // follow, so both stay clear of the buttons.
        let shift = (h - theme::UPRIGHT_MIN_H) * 0.3;
        (
            [
                (84.0, 700.0 + shift, 58.0),
                (600.0, h * 0.09, 44.0),
                (612.0, h * 0.90, 36.0),
            ],
            (604.0, 1098.0 + shift),
            (215.0, h * 0.86),
        )
    } else {
        (
            [
                (170.0, 560.0, 58.0),
                (1120.0, 170.0, 44.0),
                (1010.0, 610.0, 36.0),
            ],
            (1090.0, 440.0),
            (215.0, 310.0),
        )
    };
    for (i, (x, y_top, d)) in viruses.into_iter().enumerate() {
        // Each idles on its own slow loop so the screen is never frozen.
        let k = i as f32 * 2.1;
        let dx = ((time * 0.45 + k).sin() * 12.0) as f64;
        let dy = ((time * 0.35 + k * 1.7).cos() * 9.0) as f64;
        paint_virus(ctx, x + dx, h - y_top + dy, d, k, time);
    }
    paint_bubble(ctx, quiet.0, h - quiet.1, 120.0, BubbleLook::FAINT);

    if trapped {
        let (bx, by_top) = group;
        let by = h - by_top;
        paint_bubble(ctx, bx, by, 150.0, BubbleLook::SET);
        // Between that bubble and the wall, with nowhere to go.
        let vx = theme::ARENA_INSET + 54.0;
        let scale = 40.0 / (2.0 * VIRUS_RADIUS as f64);
        let pill_y = by + CURE_RING_RADIUS * scale + 24.0;
        paint_trapped_virus(
            ctx,
            fonts,
            (vx, by),
            40.0,
            time,
            Some(("1.2s", (vx + 6.0, pill_y))),
        );
    }
}

/// The ANTIDOTE wordmark with the bubble-and-virus O, centred on `cx` with
/// its text baseline at `baseline`. `size` is the font size.
pub fn paint_logo(
    ctx: &mut dyn DrawCtx,
    fonts: &Fonts,
    cx: f64,
    baseline: f64,
    size: f64,
    time: f32,
) {
    ctx.set_font(fonts.extrabold_italic.clone());
    ctx.set_font_size(size);
    ctx.set_fill_color(theme::TEXT_HI);
    let ls = theme::LS_LOGO * size;
    let (left, right) = ("ANTID", "TE");
    let left_w = measure_tracked(ctx, left, ls);
    let right_w = measure_tracked(ctx, right, ls);
    let o_d = size * 0.8;
    let o_pad = size * 0.06;
    let total = left_w + o_pad + o_d + o_pad + right_w;
    let x0 = cx - total * 0.5;
    fill_text_tracked(ctx, left, x0, baseline, ls);
    fill_text_tracked(ctx, right, x0 + left_w + o_pad * 2.0 + o_d, baseline, ls);

    // The O: a bubble ring with the mascot looking out of it. This is a
    // letter, not a picture of play.
    let o_cx = x0 + left_w + o_pad + o_d * 0.5;
    let o_cy = baseline + size * 0.34;
    let rim = (size * 0.052).max(3.0);
    in_scene_frame(ctx, o_cx, o_cy, 1.0, |c| {
        scene::paint_bubble_at(
            c,
            0.0,
            0.0,
            o_d * 0.5,
            BubbleLook {
                rim: theme::LIME_500,
                rim_w: rim,
                ..BubbleLook::SET
            },
        );
    });
    let scale = o_d * 0.34 / (2.0 * VIRUS_RADIUS as f64);
    in_scene_frame(ctx, o_cx, o_cy, scale, |c| {
        scene::paint_virus_at(c, 0.0, 0.0, 0.0, time, false);
    });
}

/// The 18-unit virus mark beside the "to cure" count: body and spikes only.
pub fn paint_virus_mark(ctx: &mut dyn DrawCtx, cx: f64, cy: f64, diameter: f64) {
    let r = diameter * 0.5;
    ctx.set_fill_color(theme::CORAL_500);
    for i in 0..8 {
        let a = (i as f64 + 0.5) * std::f64::consts::FRAC_PI_4;
        ctx.begin_path();
        ctx.circle(
            cx + a.cos() * r * 1.04,
            cy + a.sin() * r * 1.04,
            diameter * 0.11,
        );
        ctx.fill();
    }
    ctx.set_fill_radial_gradient(agg_gui::draw_ctx::RadialGradientPaint::centered(
        cx - r * 0.3,
        cy + r * 0.36,
        r * 1.35,
        &[
            (0.0, theme::CORAL_300),
            (0.45, theme::CORAL_500),
            (0.95, theme::CORAL_800),
        ],
    ));
    ctx.begin_path();
    ctx.circle(cx, cy, r);
    ctx.fill();
}

// ---- "how to play" pictures ----

/// Which of the three steps a picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HowToStep {
    /// Hold to blow a bubble.
    Grow,
    /// Box a virus in for three seconds.
    Trap,
    /// A virus touching a growing bubble costs a life.
    Guard,
}

/// One step's picture: a small dish filling `r`, with the step acted out in
/// its middle.
pub fn paint_how_to_picture(
    ctx: &mut dyn DrawCtx,
    fonts: &Fonts,
    r: Rect,
    step: HowToStep,
    time: f32,
) {
    const RADIUS: f64 = 14.0;
    ctx.save();
    ctx.clip_rect(r.x, r.y, r.width, r.height);
    scene::paint_dish_panel(ctx, r);
    // Offsets are from the picture's centre, x right and y up.
    let (cx, cy) = (r.x + r.width * 0.5, r.y + r.height * 0.5);
    match step {
        HowToStep::Grow => {
            // The bubble swells and starts over, so "hold" reads as growth.
            let grow = (time * 0.5).fract() as f64;
            paint_growing(ctx, cx - 8.0, cy - 3.0, 56.0 + 44.0 * grow, time);
            paint_virus(ctx, cx + 92.0, cy + 31.0, 26.0, 0.7, time);
        }
        HowToStep::Trap => {
            paint_bubble(ctx, cx - 82.0, cy + 4.0, 80.0, BubbleLook::SET);
            paint_bubble(ctx, cx + 80.0, cy - 6.0, 72.0, BubbleLook::SET);
            paint_bubble(ctx, cx - 4.0, cy + 88.0, 76.0, BubbleLook::SET);
            paint_bubble(ctx, cx + 4.0, cy - 72.0, 76.0, BubbleLook::SET);
            paint_trapped_virus(
                ctx,
                fonts,
                (cx, cy + 6.0),
                28.0,
                time,
                Some(("0.9s", (cx + 110.0, cy + 50.0))),
            );
        }
        HowToStep::Guard => {
            paint_bubble(ctx, cx - 26.0, cy - 7.0, 96.0, BubbleLook::BURST);
            paint_virus(ctx, cx + 33.0, cy + 19.0, 30.0, 2.2, time);
            // The life it costs: two kept, one struck out.
            for i in 0..3 {
                let px = cx + 66.0 + i as f64 * 22.0;
                let py = cy - 19.0;
                ctx.begin_path();
                ctx.circle(px, py, 8.0);
                if i < 2 {
                    ctx.set_fill_color(theme::LIME_500);
                    ctx.fill();
                } else {
                    ctx.set_stroke_color(theme::CORAL_500);
                    ctx.set_line_width(2.0);
                    ctx.stroke();
                }
            }
        }
    }
    mask_corners(ctx, r, RADIUS);
    ctx.restore();
    ctx.set_stroke_color(theme::HAIRLINE);
    ctx.set_line_width(1.0);
    ctx.begin_path();
    ctx.rounded_rect(r.x + 0.5, r.y + 0.5, r.width - 1.0, r.height - 1.0, RADIUS);
    ctx.stroke();
}

/// Round a picture's square corners by painting the panel's ink over what
/// lies outside a `radius` arc in each.
fn mask_corners(ctx: &mut dyn DrawCtx, r: Rect, radius: f64) {
    ctx.set_fill_color(theme::INK_700);
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        // The corner point, and the centre of the arc that replaces it.
        let kx = if sx < 0.0 { r.x } else { r.x + r.width };
        let ky = if sy < 0.0 { r.y } else { r.y + r.height };
        let (ox, oy) = (kx - sx * radius, ky - sy * radius);
        ctx.begin_path();
        ctx.move_to(kx, ky);
        for i in 0..=8 {
            let a = std::f64::consts::FRAC_PI_2 * i as f64 / 8.0;
            ctx.line_to(ox + sx * radius * a.sin(), oy + sy * radius * a.cos());
        }
        ctx.close_path();
        ctx.fill();
    }
}

//! Immediate-mode UI kit for the Petri Pop overlays.
//!
//! The menus are custom-painted panels, not stock agg-gui widgets: buttons
//! are rounded rects with solid hard-shadow edges, labels are tracked
//! uppercase with an optional line icon, and text renders through the
//! immediate path so it rasterizes at the physical pixel grid. Overlays own
//! a [`ButtonSet`], rebuild its rects during `layout`, paint it during
//! `paint`, and translate clicks back into model mutations via the button
//! ids returned from [`ButtonSet::on_event`].

use agg_gui::{Color, DrawCtx, Event, EventResult, MouseButton, Point, Rect};

use crate::theme::{self, Fonts};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::paint_util::{fill_text_centered, fill_text_tracked, measure_tracked, raised_rect};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Lime fill, ink text — the one action we want pressed.
    Primary,
    /// Gold fill, ink text — the primary action on a celebration screen.
    Gold,
    /// Ink fill, hairline border — alternate actions.
    Secondary,
}

pub struct KitButton {
    pub id: &'static str,
    /// Local Y-up rect.
    pub rect: Rect,
    /// Empty for an icon-only button, or for a card whose owner paints its
    /// own contents over the button.
    pub label: String,
    pub kind: ButtonKind,
    pub font_size: f64,
    /// Drawn before the label, the two centred together.
    pub icon: Option<Icon>,
}

impl KitButton {
    pub fn new(
        id: &'static str,
        rect: Rect,
        label: &str,
        kind: ButtonKind,
        font_size: f64,
        icon: Option<Icon>,
    ) -> Self {
        Self {
            id,
            rect,
            label: label.to_owned(),
            kind,
            font_size,
            icon,
        }
    }
}

/// A group of immediate-mode buttons with shared hover/press tracking.
///
/// Hover/press are keyed by button **id**, never by index into `buttons`:
/// overlays rebuild the list from scratch inside `layout()`, which the
/// platform shells run on *every frame*. Ids survive that rebuild; indices
/// do not.
#[derive(Default)]
pub struct ButtonSet {
    pub buttons: Vec<KitButton>,
    hovered: Option<&'static str>,
    pressed: Option<&'static str>,
}

impl ButtonSet {
    /// Drop the button list, **keeping** hover/press state.
    ///
    /// A click is `MouseDown` … `MouseUp`, and a real one lasts 50-150 ms —
    /// always spanning at least one 60 Hz frame. Because `layout()` calls
    /// this every frame, resetting `pressed` here would discard the press
    /// before `MouseUp` arrived, and no button would ever fire. Synthetic
    /// clicks that dispatch down+up inside a single frame still worked,
    /// which is what made this so easy to miss.
    pub fn clear(&mut self) {
        self.buttons.clear();
    }

    pub fn push(&mut self, b: KitButton) {
        self.buttons.push(b);
    }

    /// The rect of the button with this id, if it is in the set.
    pub fn rect_of(&self, id: &str) -> Option<Rect> {
        self.buttons.iter().find(|b| b.id == id).map(|b| b.rect)
    }

    fn id_at(&self, p: Point) -> Option<&'static str> {
        self.buttons
            .iter()
            .find(|b| b.rect.contains(p))
            .map(|b| b.id)
    }

    /// Feed a widget-local event. Returns the id of a button that was
    /// clicked (press + release on the same button), if any.
    pub fn on_event(&mut self, event: &Event) -> Option<&'static str> {
        match event {
            Event::MouseMove { pos } => {
                self.hovered = self.id_at(*pos);
                None
            }
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                self.pressed = self.id_at(*pos);
                None
            }
            Event::MouseUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                let was = self.pressed.take();
                let up = self.id_at(*pos);
                match (was, up) {
                    (Some(a), Some(b)) if a == b => Some(a),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub fn paint(&self, ctx: &mut dyn DrawCtx, fonts: &Fonts) {
        for b in &self.buttons {
            paint_kit_button(
                ctx,
                fonts,
                b,
                self.hovered == Some(b.id),
                self.pressed == Some(b.id),
            );
        }
    }
}

/// A consumed-mouse / bubbled-keys event policy shared by every overlay:
/// menus swallow pointer input so the playfield underneath doesn't react,
/// while keyboard events bubble to the global key handler.
pub fn swallow_mouse(event: &Event) -> EventResult {
    match event {
        Event::MouseMove { .. }
        | Event::MouseDown { .. }
        | Event::MouseUp { .. }
        | Event::MouseWheel { .. } => EventResult::Consumed,
        _ => EventResult::Ignored,
    }
}

/// A filled button's three fills (rest, hover, pressed) and its hard edge.
struct Fills {
    rest: Color,
    hover: Color,
    press: Color,
    edge: Color,
}

fn paint_kit_button(ctx: &mut dyn DrawCtx, fonts: &Fonts, b: &KitButton, hover: bool, press: bool) {
    let mut r = b.rect;
    let (ink, tracking) = match b.kind {
        ButtonKind::Primary | ButtonKind::Gold => {
            let f = if b.kind == ButtonKind::Gold {
                Fills {
                    rest: theme::GOLD_400,
                    hover: theme::GOLD_300,
                    press: theme::GOLD_500,
                    edge: theme::GOLD_700,
                }
            } else {
                Fills {
                    rest: theme::LIME_500,
                    hover: theme::LIME_400,
                    press: theme::LIME_600,
                    edge: theme::LIME_700,
                }
            };
            let mut drop = theme::SHADOW_DROP_LG;
            let mut fill = f.rest;
            if press {
                r.y -= theme::SHADOW_DROP_LG - 2.0;
                drop = 2.0;
                fill = f.press;
            } else if hover {
                r.y += 1.0;
                drop += 1.0;
                fill = f.hover;
            }
            raised_rect(ctx, r, theme::RADIUS_BUTTON, drop, fill, f.edge, None);
            (theme::INK_900, 2.0)
        }
        ButtonKind::Secondary => {
            let mut drop = theme::SHADOW_DROP;
            let mut fill = theme::INK_600;
            if press {
                r.y -= theme::SHADOW_DROP - 1.0;
                drop = 1.0;
            } else if hover {
                fill = Color::from_rgb8(48, 37, 80);
            }
            raised_rect(
                ctx,
                r,
                theme::RADIUS_BUTTON,
                drop,
                fill,
                theme::EDGE_950,
                Some(theme::HAIRLINE),
            );
            (theme::TEXT_HI, 2.0)
        }
    };

    // Icon and label sit side by side, centred together.
    let cy = r.y + r.height * 0.5;
    ctx.set_font(fonts.extrabold.clone());
    ctx.set_font_size(b.font_size);
    let label_w = if b.label.is_empty() {
        0.0
    } else {
        measure_tracked(ctx, &b.label, tracking)
    };
    let icon_size = if b.label.is_empty() {
        (r.height * 0.46).min(30.0)
    } else {
        b.font_size * 1.05
    };
    let gap = if b.icon.is_some() && label_w > 0.0 {
        10.0
    } else {
        0.0
    };
    let icon_w = if b.icon.is_some() { icon_size } else { 0.0 };
    let mut x = r.x + (r.width - (icon_w + gap + label_w)) * 0.5;
    if let Some(icon) = b.icon {
        paint_icon(ctx, icon, x + icon_size * 0.5, cy, icon_size, ink);
        x += icon_w + gap;
    }
    if label_w > 0.0 {
        ctx.set_font(fonts.extrabold.clone());
        ctx.set_font_size(b.font_size);
        ctx.set_fill_color(ink);
        fill_text_tracked(ctx, &b.label, x, cy - b.font_size * 0.36, tracking);
    }
}

/// Overlay panel: ink-700 rounded rect, hairline border, deep hard shadow.
pub fn paint_panel(ctx: &mut dyn DrawCtx, r: Rect) {
    paint_panel_bordered(ctx, r, theme::HAIRLINE);
}

/// [`paint_panel`] with its border in another color (the gold of a new best).
pub fn paint_panel_bordered(ctx: &mut dyn DrawCtx, r: Rect, border: Color) {
    raised_rect(
        ctx,
        r,
        theme::RADIUS_PANEL,
        8.0,
        theme::INK_700,
        theme::EDGE_950,
        Some(border),
    );
}

/// A sunken card inside a panel: the dish's ink with a hairline border.
/// Holds a score breakdown or a save summary.
pub fn paint_card(ctx: &mut dyn DrawCtx, r: Rect) {
    raised_rect(
        ctx,
        r,
        theme::RADIUS_BUTTON,
        0.0,
        theme::INK_800,
        theme::EDGE_950,
        Some(theme::HAIRLINE),
    );
}

/// A flat scrim over `r` — the dish, with the rails or bars left live, or
/// the whole canvas behind a menu's panel. `alpha` is the design scrim
/// strength (0.72 menus / 0.78 standard / 0.82 game over).
pub fn paint_scrim(ctx: &mut dyn DrawCtx, r: Rect, alpha: f32) {
    ctx.set_fill_color(Color::from_rgb8(10, 7, 20).with_alpha(alpha));
    ctx.begin_path();
    ctx.rect(r.x, r.y, r.width, r.height);
    ctx.fill();
}

/// A pill: fully rounded rect with a 1-unit border.
pub fn paint_pill(ctx: &mut dyn DrawCtx, r: Rect, fill: Color, border: Color) {
    let radius = r.height * 0.5;
    ctx.set_fill_color(fill);
    ctx.begin_path();
    ctx.rounded_rect(r.x, r.y, r.width, r.height, radius);
    ctx.fill();
    ctx.set_stroke_color(border);
    ctx.set_line_width(1.0);
    ctx.begin_path();
    ctx.rounded_rect(
        r.x + 0.5,
        r.y + 0.5,
        r.width - 1.0,
        r.height - 1.0,
        radius - 0.5,
    );
    ctx.stroke();
}

/// How a [`paint_text_pill`] is drawn.
#[derive(Clone, Copy)]
pub struct PillStyle {
    pub font_size: f64,
    pub text: Color,
    pub border: Color,
}

/// A small pill holding one short piece of text, centred on `(cx, cy)`:
/// the seconds left on a cure, the antidote a bubble has cost.
pub fn paint_text_pill(
    ctx: &mut dyn DrawCtx,
    fonts: &Fonts,
    text: &str,
    cx: f64,
    cy: f64,
    style: PillStyle,
) {
    let fs = style.font_size;
    ctx.set_font(fonts.extrabold.clone());
    ctx.set_font_size(fs);
    let w = measure_tracked(ctx, text, 0.5) + fs * 1.5;
    let h = fs * 1.55;
    paint_pill(
        ctx,
        Rect::new(cx - w * 0.5, cy - h * 0.5, w, h),
        theme::INK_600,
        style.border,
    );
    ctx.set_font(fonts.extrabold.clone());
    ctx.set_font_size(fs);
    ctx.set_fill_color(style.text);
    fill_text_centered(ctx, text, cx, cy - fs * 0.36, 0.5);
}

/// An overlay's title: heavy italic, centred on `cx`.
pub fn paint_heading(
    ctx: &mut dyn DrawCtx,
    fonts: &Fonts,
    text: &str,
    cx: f64,
    baseline: f64,
    color: Color,
) {
    ctx.set_font(fonts.extrabold_italic.clone());
    ctx.set_font_size(theme::FS_OVERLAY_TITLE);
    ctx.set_fill_color(color);
    fill_text_centered(ctx, text, cx, baseline, -0.5);
}

/// A small tracked uppercase line centred on `cx` — the line under a title.
pub fn paint_caps(
    ctx: &mut dyn DrawCtx,
    fonts: &Fonts,
    text: &str,
    cx: f64,
    baseline: f64,
    color: Color,
) {
    ctx.set_font(fonts.bold.clone());
    ctx.set_font_size(theme::FS_CAPTION);
    ctx.set_fill_color(color);
    fill_text_centered(ctx, text, cx, baseline, 2.5);
}

#[cfg(test)]
mod tests {
    use super::*;
    use agg_gui::Modifiers;

    /// Rebuild the set the way every overlay's `layout()` does.
    fn rebuild(set: &mut ButtonSet) {
        set.clear();
        set.push(KitButton {
            id: "resume",
            rect: Rect::new(100.0, 100.0, 200.0, 60.0),
            label: "RESUME".into(),
            kind: ButtonKind::Primary,
            font_size: 24.0,
            icon: None,
        });
    }

    fn down(set: &mut ButtonSet, x: f64, y: f64) -> Option<&'static str> {
        set.on_event(&Event::MouseDown {
            pos: Point::new(x, y),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        })
    }

    fn up(set: &mut ButtonSet, x: f64, y: f64) -> Option<&'static str> {
        set.on_event(&Event::MouseUp {
            pos: Point::new(x, y),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        })
    }

    /// A click that spans a frame boundary must still fire. `layout()` runs
    /// every frame and rebuilds the button list; a human click is 50-150 ms,
    /// so `MouseUp` always lands after at least one rebuild.
    #[test]
    fn click_survives_layout_rebuild_between_press_and_release() {
        let mut set = ButtonSet::default();
        rebuild(&mut set);
        assert_eq!(down(&mut set, 150.0, 130.0), None);

        // …several frames render while the button is held down…
        rebuild(&mut set);
        rebuild(&mut set);

        assert_eq!(up(&mut set, 150.0, 130.0), Some("resume"));
    }

    /// The sub-frame case that masked the bug: no rebuild between down/up.
    #[test]
    fn click_without_rebuild_still_fires() {
        let mut set = ButtonSet::default();
        rebuild(&mut set);
        down(&mut set, 150.0, 130.0);
        assert_eq!(up(&mut set, 150.0, 130.0), Some("resume"));
    }

    /// Press inside, release outside — must not fire, rebuild or not.
    #[test]
    fn release_outside_does_not_fire() {
        let mut set = ButtonSet::default();
        rebuild(&mut set);
        down(&mut set, 150.0, 130.0);
        rebuild(&mut set);
        assert_eq!(up(&mut set, 10.0, 10.0), None);
    }

    /// Release without a press (press was consumed elsewhere) must not fire.
    #[test]
    fn release_without_press_does_not_fire() {
        let mut set = ButtonSet::default();
        rebuild(&mut set);
        assert_eq!(up(&mut set, 150.0, 130.0), None);
    }
}

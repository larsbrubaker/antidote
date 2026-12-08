//! `HelpOverlay` — the "HOW TO PLAY" panel, reached from the title screen.
//!
//! Three steps, each a small picture of the dish with a numbered heading and
//! one sentence: hold to blow a bubble, box a virus in for three seconds,
//! guard the bubble while it grows. Then the one rule that ties them
//! together (bubbles cost antidote; cure them all to move on), BACK and PLAY,
//! and a link to the source. On the wide canvas the steps sit side by side;
//! on the upright one they stack, picture left and words right.

use agg_gui::geometry::Size;
use agg_gui::{DrawCtx, Event, EventResult, Rect, Widget};

use crate::game::state::Phase;
use crate::theme::{self, Fonts};
use crate::ui::dish_art::{paint_how_to_picture, paint_menu_dish, HowToStep};
use crate::ui::game_model::{MenuView, SharedModel};
use crate::ui::icons::Icon;
use crate::ui::layout::{centered_in, CanvasLayout};
use crate::ui::paint_util::{
    fill_text_centered, fill_text_tracked, fill_wrapped, measure_tracked, Align, Run, TextBox,
};
use crate::ui::petri_kit::{
    paint_heading, paint_panel, paint_scrim, swallow_mouse, ButtonKind, ButtonSet, KitButton,
};

const REPO_URL: &str = "github.com/larsbrubaker/antidote";

/// The three steps: picture, heading, sentence.
const STEPS: [(HowToStep, &str, &str); 3] = [
    (
        HowToStep::Grow,
        "Hold to blow a bubble",
        "Press and hold anywhere in the dish. The longer you hold, the bigger it grows.",
    ),
    (
        HowToStep::Trap,
        "Trap a virus for 3 seconds",
        "Let go and the bubble sets. A virus that stays boxed in for 3 seconds is cured.",
    ),
    (
        HowToStep::Guard,
        "Guard it while it grows",
        "A virus that touches a bubble you are still growing costs you a life.",
    ),
];

/// One step's place in the panel. Every `y` is measured down from the
/// panel's top edge; every `x` from its left.
#[derive(Clone, Copy)]
struct StepPlan {
    /// The picture: left, top, width, height.
    picture: (f64, f64, f64, f64),
    /// The words that go with it: left, top, width.
    words: (f64, f64, f64),
}

/// Where the panel's parts go on one of the two canvases, measured the same
/// way as a [`StepPlan`].
struct HelpPlan {
    panel: Rect,
    heading_baseline: f64,
    steps: [StepPlan; 3],
    /// The rule under the steps: first baseline and wrap width.
    rule: (f64, f64),
    buttons_top: f64,
    source_baseline: f64,
}

fn plan(layout: CanvasLayout) -> HelpPlan {
    let full = Rect::new(0.0, 0.0, layout.w, layout.h);
    if layout.is_upright() {
        const W: f64 = 656.0;
        const PAD: f64 = 28.0;
        // Wide enough to show a whole step: the scenes reach 140 either
        // side of the picture's middle.
        const PIC_W: f64 = 296.0;
        const PIC_H: f64 = 132.0;
        let step = |i: usize| {
            let top = 100.0 + i as f64 * (PIC_H + 20.0);
            let words_x = PAD + PIC_W + 18.0;
            StepPlan {
                picture: (PAD, top, PIC_W, PIC_H),
                words: (words_x, top + 4.0, W - PAD - words_x),
            }
        };
        HelpPlan {
            panel: centered_in(full, W, 730.0),
            heading_baseline: 72.0,
            steps: [step(0), step(1), step(2)],
            rule: (574.0, 500.0),
            buttons_top: 620.0,
            source_baseline: 706.0,
        }
    } else {
        const W: f64 = 1040.0;
        const PAD: f64 = 32.0;
        const GAP: f64 = 24.0;
        let card_w = (W - 2.0 * PAD - 2.0 * GAP) / 3.0;
        let step = |i: usize| {
            let x = PAD + i as f64 * (card_w + GAP);
            StepPlan {
                picture: (x, 104.0, card_w, 150.0),
                words: (x, 266.0, card_w),
            }
        };
        HelpPlan {
            panel: centered_in(full, W, 548.0),
            heading_baseline: 76.0,
            steps: [step(0), step(1), step(2)],
            rule: (416.0, W - 2.0 * PAD),
            buttons_top: 440.0,
            source_baseline: 526.0,
        }
    }
}

pub struct HelpOverlay {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    model: SharedModel,
    fonts: Fonts,
    buttons: ButtonSet,
    /// Hit rect of the SOURCE repo link, in widget-local Y-up coords.
    /// Updated each paint, which is where the link is measured.
    link_rect: Rect,
    link_hover: bool,
}

impl HelpOverlay {
    pub fn new(model: SharedModel, fonts: Fonts) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            model,
            fonts,
            buttons: ButtonSet::default(),
            link_rect: Rect::default(),
            link_hover: false,
        }
    }

    /// One step's words: a numbered lime disc, the heading beside it, and
    /// the sentence wrapped underneath. `(x, top)` is the block's top-left
    /// in widget units, `top` being a Y-up coordinate.
    fn paint_step_words(
        &self,
        ctx: &mut dyn DrawCtx,
        number: usize,
        (heading, sentence): (&str, &str),
        (x, top, width): (f64, f64, f64),
    ) {
        let disc_cy = top - 15.0;
        ctx.set_fill_color(theme::LIME_500);
        ctx.begin_path();
        ctx.circle(x + 15.0, disc_cy, 15.0);
        ctx.fill();
        ctx.set_font(self.fonts.extrabold.clone());
        ctx.set_font_size(17.0);
        ctx.set_fill_color(theme::INK_900);
        fill_text_centered(ctx, &number.to_string(), x + 15.0, disc_cy - 6.0, 0.0);

        // The heading shrinks a little rather than run past its column.
        let room = width - 40.0;
        let mut size = 21.0;
        ctx.set_font(self.fonts.extrabold.clone());
        ctx.set_font_size(size);
        let w = measure_tracked(ctx, heading, 0.0);
        if w > room {
            size *= room / w;
            ctx.set_font_size(size);
        }
        ctx.set_fill_color(theme::TEXT_HI);
        fill_text_tracked(ctx, heading, x + 40.0, disc_cy - size * 0.36, 0.0);

        fill_wrapped(
            ctx,
            &[Run {
                text: sentence,
                font: self.fonts.medium.clone(),
                color: theme::TEXT_MID,
            }],
            TextBox {
                x,
                top_baseline: top - 59.0,
                max_w: width,
                font_size: 17.0,
                line_h: 24.0,
                align: Align::Left,
            },
        );
    }
}

impl Widget for HelpOverlay {
    fn type_name(&self) -> &'static str {
        "HelpOverlay"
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
        m.world.phase == Phase::Start && m.menu_view == MenuView::Help
    }
    fn layout(&mut self, available: Size) -> Size {
        let p = plan(CanvasLayout::of(Rect::new(
            0.0,
            0.0,
            available.width,
            available.height,
        )));
        let cx = p.panel.x + p.panel.width * 0.5;
        let y = p.panel.y + p.panel.height - p.buttons_top - 60.0;
        // BACK 200 wide, PLAY 260 wide, 16 apart, centred as a pair.
        self.buttons.clear();
        self.buttons.push(KitButton::new(
            "back",
            Rect::new(cx - 238.0, y, 200.0, 60.0),
            "BACK",
            ButtonKind::Secondary,
            20.0,
            Some(Icon::Back),
        ));
        self.buttons.push(KitButton::new(
            "play",
            Rect::new(cx - 22.0, y, 260.0, 60.0),
            "PLAY",
            ButtonKind::Primary,
            22.0,
            Some(Icon::Play),
        ));
        available
    }
    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let layout = CanvasLayout::of(self.bounds);
        let time = self.model.borrow().epoch.elapsed().as_secs_f32();
        paint_menu_dish(ctx, &self.fonts, layout, time, false);
        paint_scrim(ctx, Rect::new(0.0, 0.0, layout.w, layout.h), 0.72);

        let p = plan(layout);
        let panel = p.panel;
        paint_panel(ctx, panel);
        let cx = panel.x + panel.width * 0.5;
        // Panel-top-down → widget Y-up.
        let y = |from_top: f64| panel.y + panel.height - from_top;

        paint_heading(
            ctx,
            &self.fonts,
            "HOW TO PLAY",
            cx,
            y(p.heading_baseline),
            theme::TEXT_HI,
        );

        for (i, ((step, heading, sentence), place)) in STEPS.iter().zip(p.steps).enumerate() {
            let (px, ptop, pw, ph) = place.picture;
            paint_how_to_picture(
                ctx,
                &self.fonts,
                Rect::new(panel.x + px, y(ptop + ph), pw, ph),
                *step,
                time,
            );
            let (wx, wtop, ww) = place.words;
            self.paint_step_words(ctx, i + 1, (heading, sentence), (panel.x + wx, y(wtop), ww));
        }

        let (rule_baseline, rule_w) = p.rule;
        let body = |text| Run {
            text,
            font: self.fonts.medium.clone(),
            color: theme::TEXT_MID,
        };
        fill_wrapped(
            ctx,
            &[
                body("Every bubble spends "),
                Run {
                    text: "antidote",
                    font: self.fonts.bold.clone(),
                    color: theme::LIME_500,
                },
                body(". Cure every virus in the dish to reach the next level."),
            ],
            TextBox {
                x: cx,
                top_baseline: y(rule_baseline),
                max_w: rule_w,
                font_size: 17.0,
                line_h: 24.0,
                align: Align::Center,
            },
        );

        self.buttons.paint(ctx, &self.fonts);

        // SOURCE + repo link, centred as a pair. The link is hot: brighter
        // and underlined on hover, and a click opens it.
        let src_baseline = y(p.source_baseline);
        ctx.set_font(self.fonts.bold.clone());
        ctx.set_font_size(13.0);
        let label_w = measure_tracked(ctx, "SOURCE", 2.5);
        ctx.set_font(self.fonts.semibold.clone());
        ctx.set_font_size(16.0);
        let link_w = ctx.measure_text(REPO_URL).map(|m| m.width).unwrap_or(0.0);
        let x0 = cx - (label_w + 14.0 + link_w) * 0.5;
        ctx.set_font(self.fonts.bold.clone());
        ctx.set_font_size(13.0);
        ctx.set_fill_color(theme::TEXT_LABEL);
        fill_text_tracked(ctx, "SOURCE", x0, src_baseline, 2.5);

        let link_x = x0 + label_w + 14.0;
        // Hit rect wraps the text line: baseline - descender up to cap height.
        self.link_rect = Rect::new(link_x, src_baseline - 6.0, link_w, 24.0);
        let link_color = if self.link_hover {
            theme::LIME_400
        } else {
            theme::LIME_500
        };
        ctx.set_font(self.fonts.semibold.clone());
        ctx.set_font_size(16.0);
        ctx.set_fill_color(link_color);
        fill_text_tracked(ctx, REPO_URL, link_x, src_baseline, 0.0);
        if self.link_hover {
            ctx.set_stroke_color(link_color);
            ctx.set_line_width(1.5);
            ctx.begin_path();
            ctx.move_to(link_x, src_baseline - 4.0);
            ctx.line_to(link_x + link_w, src_baseline - 4.0);
            ctx.stroke();
        }
    }
    fn on_event(&mut self, event: &Event) -> EventResult {
        if let Some(id) = self.buttons.on_event(event) {
            let mut m = self.model.borrow_mut();
            m.menu_view = MenuView::Main;
            if id == "play" {
                m.start_new_run();
            }
            return EventResult::Consumed;
        }
        match event {
            Event::MouseMove { pos } => {
                self.link_hover = self.link_rect.contains(*pos);
            }
            Event::MouseUp {
                pos,
                button: agg_gui::MouseButton::Left,
                ..
            } if self.link_rect.contains(*pos) => {
                self.model.borrow_mut().pending_open_url = Some(format!("https://{REPO_URL}"));
                return EventResult::Consumed;
            }
            _ => {}
        }
        swallow_mouse(event)
    }
    fn needs_draw(&self) -> bool {
        self.is_visible()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agg_gui::geometry::Size;
    use agg_gui::{Framebuffer, GfxCtx, Modifiers, MouseButton, Point};

    fn painted(model: &SharedModel, w: f64, h: f64) -> HelpOverlay {
        let mut overlay = HelpOverlay::new(model.clone(), Fonts::load());
        overlay.set_bounds(Rect::new(0.0, 0.0, w, h));
        overlay.layout(Size::new(w, h));
        let mut fb = Framebuffer::new(w as u32, h as u32);
        let mut ctx = GfxCtx::new(&mut fb);
        overlay.paint(&mut ctx);
        overlay
    }

    fn click(overlay: &mut HelpOverlay, p: Point) -> EventResult {
        overlay.on_event(&Event::MouseMove { pos: p });
        overlay.on_event(&Event::MouseDown {
            pos: p,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        });
        overlay.on_event(&Event::MouseUp {
            pos: p,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        })
    }

    /// Full click-through: lay out + paint (which measures the link and sets
    /// its hit rect), then release the mouse on the link. The model must end
    /// up with `pending_open_url` set to the https repo URL — that's the
    /// contract the platform shells' drains rely on.
    #[test]
    fn clicking_source_link_requests_url_open() {
        let model = crate::ui::game_model::shared();
        let mut overlay = painted(&model, theme::APP_W, theme::APP_H);
        assert!(
            overlay.link_rect.width > 0.0,
            "paint must measure the link and set its hit rect"
        );

        let p = Point::new(
            overlay.link_rect.x + overlay.link_rect.width * 0.5,
            overlay.link_rect.y + overlay.link_rect.height * 0.5,
        );
        overlay.on_event(&Event::MouseMove { pos: p });
        assert!(overlay.link_hover, "hover must arm on the link");
        let result = overlay.on_event(&Event::MouseUp {
            pos: p,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        });
        assert_eq!(result, EventResult::Consumed);
        assert_eq!(
            model.borrow().pending_open_url.as_deref(),
            Some("https://github.com/larsbrubaker/antidote")
        );
    }

    /// A release outside the link must not request an open.
    #[test]
    fn release_off_link_does_not_open() {
        let model = crate::ui::game_model::shared();
        let mut overlay = painted(&model, theme::APP_W, theme::APP_H);
        overlay.on_event(&Event::MouseUp {
            pos: Point::new(10.0, 10.0),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        });
        assert_eq!(model.borrow().pending_open_url, None);
    }

    /// PLAY on the help panel starts a run straight away, on both canvases,
    /// and leaves the menu on its title screen for when the run ends.
    #[test]
    fn play_starts_a_run_from_the_help_panel() {
        for (w, h) in [
            (theme::APP_W, theme::APP_H),
            (theme::UPRIGHT_W, theme::UPRIGHT_MIN_H),
        ] {
            let model = crate::ui::game_model::shared();
            model.borrow_mut().menu_view = MenuView::Help;
            let mut overlay = painted(&model, w, h);
            let r = overlay.buttons.rect_of("play").expect("a PLAY button");
            assert!(r.x >= 0.0 && r.right() <= w, "PLAY is on the canvas");
            assert_eq!(click(&mut overlay, r.center()), EventResult::Consumed);
            let m = model.borrow();
            assert_eq!(m.world.phase, Phase::Playing);
            assert_eq!(m.menu_view, MenuView::Main);
        }
    }

    /// BACK returns to the title screen without starting anything.
    #[test]
    fn back_returns_to_the_title_screen() {
        let model = crate::ui::game_model::shared();
        model.borrow_mut().menu_view = MenuView::Help;
        let mut overlay = painted(&model, theme::APP_W, theme::APP_H);
        let r = overlay.buttons.rect_of("back").expect("a BACK button");
        click(&mut overlay, r.center());
        let m = model.borrow();
        assert_eq!(m.world.phase, Phase::Start);
        assert_eq!(m.menu_view, MenuView::Main);
    }
}

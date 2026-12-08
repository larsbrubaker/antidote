//! `SavesOverlay` — the "SAVES" panel, reached from the title screen.
//!
//! A summary card says what is saved (best score, furthest level) and where
//! it lives (this device, nowhere else). Two rows ask the platform shell to
//! do the file work:
//!
//! - **EXPORT SAVE** sets `model.pending_export`. The shell drains the flag,
//!   calls `model.export_settings_json()`, and offers the result as a file.
//! - **IMPORT SAVE** sets `model.pending_import`. The shell drains the flag,
//!   opens a file picker, and feeds the chosen JSON to
//!   `model.apply_settings_json`.

use agg_gui::geometry::Size;
use agg_gui::{DrawCtx, Event, EventResult, Rect, Widget};

use crate::game::state::Phase;
use crate::theme::{self, Fonts};
use crate::ui::dish_art::paint_menu_dish;
use crate::ui::game_model::{MenuView, SharedModel};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::layout::{centered_in, CanvasLayout};
use crate::ui::paint_util::{fill_text_right, fill_text_tracked, fmt_thousands, measure_tracked};
use crate::ui::petri_kit::{
    paint_card, paint_heading, paint_panel, paint_scrim, swallow_mouse, ButtonKind, ButtonSet,
    KitButton,
};

const PANEL_W: f64 = 600.0;
const PANEL_H: f64 = 508.0;
const PAD: f64 = 36.0;
/// Tops of the panel's parts, measured down from the panel's top edge.
const CARD_TOP: f64 = 108.0;
const CARD_H: f64 = 84.0;
const ROW_TOP: [f64; 2] = [212.0, 312.0];
const ROW_H: f64 = 80.0;
const BACK_TOP: f64 = 412.0;

/// The two rows: button id, icon, heading, sentence.
const ROWS: [(&str, Icon, &str, &str); 2] = [
    (
        "export",
        Icon::Export,
        "EXPORT SAVE",
        "Copy your progress to a file",
    ),
    (
        "import",
        Icon::Import,
        "IMPORT SAVE",
        "Load progress from a file. It replaces what is here.",
    ),
];

fn panel_rect(w: f64, h: f64) -> Rect {
    centered_in(Rect::new(0.0, 0.0, w, h), PANEL_W, PANEL_H)
}

pub struct SavesOverlay {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    model: SharedModel,
    fonts: Fonts,
    buttons: ButtonSet,
}

impl SavesOverlay {
    pub fn new(model: SharedModel, fonts: Fonts) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            model,
            fonts,
            buttons: ButtonSet::default(),
        }
    }

    /// A small tracked label over a big value; returns the pair's width.
    fn paint_stat(
        &self,
        ctx: &mut dyn DrawCtx,
        (label, value): (&str, &str),
        (x, card_top): (f64, f64),
        color: agg_gui::Color,
    ) -> f64 {
        ctx.set_font(self.fonts.bold.clone());
        ctx.set_font_size(theme::FS_CAPTION);
        ctx.set_fill_color(theme::TEXT_LABEL);
        let label_w = measure_tracked(ctx, label, 2.5);
        fill_text_tracked(ctx, label, x, card_top - 29.0, 2.5);
        ctx.set_font(self.fonts.extrabold.clone());
        ctx.set_font_size(28.0);
        ctx.set_fill_color(color);
        let value_w = measure_tracked(ctx, value, 0.0);
        fill_text_tracked(ctx, value, x, card_top - 62.0, 0.0);
        label_w.max(value_w)
    }
}

impl Widget for SavesOverlay {
    fn type_name(&self) -> &'static str {
        "SavesOverlay"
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
        m.world.phase == Phase::Start && m.menu_view == MenuView::Saves
    }
    fn layout(&mut self, available: Size) -> Size {
        let panel = panel_rect(available.width, available.height);
        let top = panel.y + PANEL_H;
        self.buttons.clear();
        // The rows are big blank secondary buttons; `paint` draws each
        // one's icon and words over it.
        for ((id, ..), row_top) in ROWS.iter().zip(ROW_TOP) {
            self.buttons.push(KitButton::new(
                id,
                Rect::new(
                    panel.x + PAD,
                    top - row_top - ROW_H,
                    PANEL_W - 2.0 * PAD,
                    ROW_H,
                ),
                "",
                ButtonKind::Secondary,
                22.0,
                None,
            ));
        }
        self.buttons.push(KitButton::new(
            "back",
            Rect::new(
                panel.x + (PANEL_W - 200.0) * 0.5,
                top - BACK_TOP - 60.0,
                200.0,
                60.0,
            ),
            "BACK",
            ButtonKind::Secondary,
            20.0,
            Some(Icon::Back),
        ));
        available
    }
    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let layout = CanvasLayout::of(self.bounds);
        let (time, best, reached) = {
            let m = self.model.borrow();
            (
                m.epoch.elapsed().as_secs_f32(),
                m.settings.best_score,
                m.settings.reached_level(),
            )
        };
        paint_menu_dish(ctx, &self.fonts, layout, time, false);
        paint_scrim(ctx, Rect::new(0.0, 0.0, layout.w, layout.h), 0.72);

        let panel = panel_rect(layout.w, layout.h);
        paint_panel(ctx, panel);
        let top = panel.y + PANEL_H;
        paint_heading(
            ctx,
            &self.fonts,
            "SAVES",
            panel.x + PANEL_W * 0.5,
            top - 78.0,
            theme::TEXT_HI,
        );

        // What is saved, and where it lives.
        let card = Rect::new(
            panel.x + PAD,
            top - CARD_TOP - CARD_H,
            PANEL_W - 2.0 * PAD,
            CARD_H,
        );
        paint_card(ctx, card);
        let card_top = card.y + CARD_H;
        let x = card.x + 22.0;
        let best_w = self.paint_stat(
            ctx,
            ("BEST", &fmt_thousands(best)),
            (x, card_top),
            theme::GOLD_500,
        );
        let reached = if reached == 0 {
            "\u{2014}".to_string()
        } else {
            format!("LEVEL {reached}")
        };
        self.paint_stat(
            ctx,
            ("REACHED", &reached),
            (x + best_w + 28.0, card_top),
            theme::TEXT_HI,
        );
        ctx.set_font(self.fonts.medium.clone());
        ctx.set_font_size(15.0);
        ctx.set_fill_color(theme::TEXT_MID);
        let right = card.x + card.width - 22.0;
        fill_text_right(ctx, "kept on this device only", right, card_top - 38.0, 0.0);
        fill_text_right(ctx, "no account, no cloud", right, card_top - 57.0, 0.0);

        self.buttons.paint(ctx, &self.fonts);

        for (id, icon, heading, sentence) in ROWS {
            let Some(r) = self.buttons.rect_of(id) else {
                continue;
            };
            let icon_cx = r.x + 20.0 + 24.0;
            let cy = r.y + r.height * 0.5;
            ctx.set_stroke_color(theme::LIME_500);
            ctx.set_line_width(2.0);
            ctx.begin_path();
            ctx.circle(icon_cx, cy, 23.0);
            ctx.stroke();
            paint_icon(ctx, icon, icon_cx, cy, 24.0, theme::LIME_500);

            let text_x = r.x + 86.0;
            ctx.set_font(self.fonts.extrabold.clone());
            ctx.set_font_size(22.0);
            ctx.set_fill_color(theme::TEXT_HI);
            fill_text_tracked(ctx, heading, text_x, cy + 4.0, 1.5);
            ctx.set_font(self.fonts.medium.clone());
            ctx.set_font_size(16.0);
            ctx.set_fill_color(theme::TEXT_MID);
            fill_text_tracked(ctx, sentence, text_x, cy - 19.0, 0.0);
        }
    }
    fn on_event(&mut self, event: &Event) -> EventResult {
        if let Some(id) = self.buttons.on_event(event) {
            let mut m = self.model.borrow_mut();
            match id {
                "export" => m.pending_export = true,
                "import" => m.pending_import = true,
                "back" => m.menu_view = MenuView::Main,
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

#[cfg(test)]
mod tests {
    use super::*;
    use agg_gui::{Framebuffer, GfxCtx, Modifiers, MouseButton};

    fn painted(model: &SharedModel, w: f64, h: f64) -> SavesOverlay {
        let mut overlay = SavesOverlay::new(model.clone(), Fonts::load());
        overlay.set_bounds(Rect::new(0.0, 0.0, w, h));
        overlay.layout(Size::new(w, h));
        let mut fb = Framebuffer::new(w as u32, h as u32);
        let mut ctx = GfxCtx::new(&mut fb);
        overlay.paint(&mut ctx);
        overlay
    }

    fn click(overlay: &mut SavesOverlay, id: &str) {
        let p = overlay.buttons.rect_of(id).expect("button").center();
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
        });
    }

    /// The rows only raise a flag; the platform shell does the file work.
    /// Both canvases must fit the panel and reach every button.
    #[test]
    fn rows_ask_the_shell_and_back_closes() {
        for (w, h) in [
            (theme::APP_W, theme::APP_H),
            (theme::UPRIGHT_W, theme::UPRIGHT_MIN_H),
        ] {
            let model = crate::ui::game_model::shared();
            model.borrow_mut().menu_view = MenuView::Saves;
            let mut overlay = painted(&model, w, h);
            let panel = panel_rect(w, h);
            assert!(panel.x >= 0.0 && panel.y >= 0.0, "panel fits {w}x{h}");

            click(&mut overlay, "export");
            assert!(model.borrow().pending_export);
            assert!(!model.borrow().pending_import);
            click(&mut overlay, "import");
            assert!(model.borrow().pending_import);
            assert_eq!(model.borrow().menu_view, MenuView::Saves);
            click(&mut overlay, "back");
            assert_eq!(model.borrow().menu_view, MenuView::Main);
        }
    }
}

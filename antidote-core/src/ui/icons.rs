//! The line icons on buttons, rails and bars.
//!
//! Each icon is drawn on a 24-unit grid (the grid the mockups' icons use,
//! Y down) and painted at any size with round caps and joins. Drawing them
//! here keeps every button's icon the same weight as its label and means no
//! icon font ships with the game.

use agg_gui::{Color, DrawCtx, LineCap, LineJoin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Back,
    Retry,
    Help,
    /// Arrow into a tray: load a save from a file.
    Import,
    /// Arrow out of a tray: copy the save to a file.
    Export,
    Fullscreen,
    Sound,
    SoundOff,
}

/// Maps the 24-unit icon grid (Y down) onto the canvas (Y up) around a centre.
struct Grid<'a> {
    ctx: &'a mut dyn DrawCtx,
    cx: f64,
    cy: f64,
    k: f64,
}

impl Grid<'_> {
    fn x(&self, gx: f64) -> f64 {
        self.cx + (gx - 12.0) * self.k
    }
    fn y(&self, gy: f64) -> f64 {
        self.cy - (gy - 12.0) * self.k
    }

    fn line(&mut self, pts: &[(f64, f64)]) {
        self.ctx.begin_path();
        for (i, (gx, gy)) in pts.iter().enumerate() {
            let (x, y) = (self.x(*gx), self.y(*gy));
            if i == 0 {
                self.ctx.move_to(x, y);
            } else {
                self.ctx.line_to(x, y);
            }
        }
        self.ctx.stroke();
    }

    /// Part of a circle around grid point `(ox, oy)`, from `from` to `to`
    /// degrees. Angles are the grid's own: 0 points right and they grow
    /// clockwise on screen, as in the SVG the icons were drawn in.
    fn arc(&mut self, ox: f64, oy: f64, r: f64, from: f64, to: f64) {
        let steps = (((to - from).abs() / 12.0).ceil() as usize).max(2);
        let pts: Vec<(f64, f64)> = (0..=steps)
            .map(|i| {
                let a = (from + (to - from) * i as f64 / steps as f64).to_radians();
                (ox + r * a.cos(), oy + r * a.sin())
            })
            .collect();
        self.line(&pts);
    }

    fn filled(&mut self, pts: &[(f64, f64)]) {
        self.ctx.begin_path();
        for (i, (gx, gy)) in pts.iter().enumerate() {
            let (x, y) = (self.x(*gx), self.y(*gy));
            if i == 0 {
                self.ctx.move_to(x, y);
            } else {
                self.ctx.line_to(x, y);
            }
        }
        self.ctx.close_path();
        self.ctx.fill_and_stroke();
    }
}

/// Paint `icon` centred on `(cx, cy)` in a box `size` units square.
pub fn paint_icon(ctx: &mut dyn DrawCtx, icon: Icon, cx: f64, cy: f64, size: f64, color: Color) {
    let k = size / 24.0;
    ctx.save();
    ctx.set_stroke_color(color);
    ctx.set_fill_color(color);
    ctx.set_line_width((2.2 * k).max(1.5));
    ctx.set_line_cap(LineCap::Round);
    ctx.set_line_join(LineJoin::Round);
    let mut g = Grid { ctx, cx, cy, k };
    match icon {
        Icon::Play => g.filled(&[(8.5, 6.0), (8.5, 18.0), (18.5, 12.0)]),
        Icon::Pause => {
            g.ctx.set_line_width((3.6 * k).max(2.0));
            g.line(&[(8.5, 6.5), (8.5, 17.5)]);
            g.line(&[(15.5, 6.5), (15.5, 17.5)]);
        }
        Icon::Back => {
            g.line(&[(19.0, 12.0), (5.0, 12.0)]);
            g.line(&[(11.0, 6.0), (5.0, 12.0), (11.0, 18.0)]);
        }
        Icon::Retry => {
            // Round the long way from the left point to the upper left,
            // leaving the gap the arrowhead points across.
            g.arc(12.0, 12.0, 8.0, 180.0, -132.5);
            g.line(&[(4.0, 4.0), (4.0, 9.0), (9.0, 9.0)]);
        }
        Icon::Help => {
            g.arc(12.0, 12.0, 9.0, 0.0, 360.0);
            g.arc(12.0, 9.5, 2.5, 180.0, 423.4);
            g.line(&[(13.1, 11.7), (12.3, 12.4), (12.0, 13.5)]);
            g.line(&[(12.0, 17.0), (12.01, 17.0)]);
        }
        Icon::Import => {
            g.line(&[(12.0, 4.0), (12.0, 15.0)]);
            g.line(&[(7.5, 10.5), (12.0, 15.0), (16.5, 10.5)]);
            g.line(&[(5.0, 19.5), (19.0, 19.5)]);
        }
        Icon::Export => {
            g.line(&[(12.0, 15.0), (12.0, 4.0)]);
            g.line(&[(8.0, 8.0), (12.0, 4.0), (16.0, 8.0)]);
            g.line(&[(5.0, 13.0), (5.0, 19.5), (19.0, 19.5), (19.0, 13.0)]);
        }
        Icon::Fullscreen => {
            g.line(&[(4.0, 9.0), (4.0, 4.0), (9.0, 4.0)]);
            g.line(&[(20.0, 9.0), (20.0, 4.0), (15.0, 4.0)]);
            g.line(&[(4.0, 15.0), (4.0, 20.0), (9.0, 20.0)]);
            g.line(&[(20.0, 15.0), (20.0, 20.0), (15.0, 20.0)]);
        }
        Icon::Sound | Icon::SoundOff => {
            g.filled(&[
                (4.0, 10.0),
                (4.0, 14.0),
                (7.0, 14.0),
                (11.0, 17.5),
                (11.0, 6.5),
                (7.0, 10.0),
            ]);
            if icon == Icon::Sound {
                g.arc(12.6, 12.0, 3.5, -45.6, 45.6);
                g.arc(12.6, 12.0, 7.0, -45.6, 45.6);
            } else {
                g.line(&[(15.0, 9.5), (20.0, 14.5)]);
                g.line(&[(20.0, 9.5), (15.0, 14.5)]);
            }
        }
    }
    g.ctx.restore();
}

//! Paint every screen of the game to a picture, without a window.
//!
//! `cargo run -p antidote-core --example screens -- <out-dir>` writes one
//! raw RGBA file per screen and canvas shape, named
//! `<screen>-<width>x<height>.rgba` (rows top-down). It is a way to look at
//! the title, the dish in play and each panel on both canvases after a
//! change to how they are drawn; nothing in the game uses it.

use std::path::Path;

use agg_gui::geometry::Size;
use agg_gui::{App, Framebuffer, GfxCtx};

use antidote_core::game::level::init_level;
use antidote_core::game::state::{Phase, ScorePop};
use antidote_core::game::update::{on_pointer_down, on_pointer_up, tick};
use antidote_core::theme;
use antidote_core::ui::build_antidote_app;
use antidote_core::ui::game_model::{GameModel, MenuView, SharedModel};

const DT: f32 = 1.0 / 60.0;

/// Hold the pointer at `(x, y)` for `frames` ticks, growing a bubble.
fn hold(m: &mut GameModel, x: f32, y: f32, frames: usize) {
    on_pointer_down(&mut m.world, &mut m.physics, x, y);
    for _ in 0..frames {
        tick(&mut m.world, &mut m.physics, DT);
    }
}

/// A level three in mid-play: a couple of set bubbles, a virus two thirds
/// of the way to cured, and a bubble still growing under the pointer.
fn in_play(m: &mut GameModel) {
    m.world.level = 3;
    m.world.total_score = 12_450;
    m.world.lives = 2;
    m.settings.best_score = 48_200;
    m.settings.best_level = 7;
    m.session_start_best = 48_200;
    init_level(&mut m.world, &mut m.physics);
    m.world.phase = Phase::Playing;
    let (w, h) = m.physics.field();
    for (fx, fy, frames) in [(0.22, 0.3, 50), (0.75, 0.25, 35)] {
        hold(m, w * fx, h * fy, frames);
        on_pointer_up(&mut m.world, &mut m.physics);
        if m.world.phase != Phase::Playing {
            m.world.phase = Phase::Playing;
        }
    }
    hold(m, w * 0.55, h * 0.68, 28);
    m.world.phase = Phase::Playing;
    if let Some(v) = m.world.viruses.first_mut() {
        v.stuck_time = 1.8;
        (v.last_unstuck_x, v.last_unstuck_y) = (v.x, v.y);
    }
    m.world.score_pops.push(ScorePop {
        x: w * 0.4,
        y: h * 0.45,
        amount: 100,
        progress: 0.3,
    });
}

fn shoot(dir: &Path, name: &str, (w, h): (f64, f64), set_up: impl Fn(&SharedModel)) {
    let (mut app, model): (App, SharedModel) = build_antidote_app();
    // Lay out once first so the dish's shape is known to the level set-up.
    app.layout(Size::new(w, h));
    set_up(&model);
    app.layout(Size::new(w, h));
    let mut fb = Framebuffer::new(w as u32, h as u32);
    {
        let mut ctx = GfxCtx::new(&mut fb);
        app.paint(&mut ctx);
    }
    let path = dir.join(format!("{name}-{}x{}.rgba", w as u32, h as u32));
    std::fs::write(&path, fb.pixels_flipped()).expect("write the picture");
    println!("{}", path.display());
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage: screens <out-dir>");
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("make the out dir");

    let shapes = [
        ("wide", (theme::APP_W, theme::APP_H)),
        ("upright", (theme::UPRIGHT_W, 1560.0)),
    ];
    for (shape, size) in shapes {
        let name = |screen: &str| format!("{screen}-{shape}");
        shoot(dir, &name("1-title"), size, |m| {
            let mut m = m.borrow_mut();
            m.settings.best_score = 48_200;
            m.settings.best_level = 7;
        });
        shoot(dir, &name("2-play"), size, |m| in_play(&mut m.borrow_mut()));
        shoot(dir, &name("3-help"), size, |m| {
            m.borrow_mut().menu_view = MenuView::Help;
        });
        shoot(dir, &name("4-paused"), size, |m| {
            let mut m = m.borrow_mut();
            in_play(&mut m);
            m.world.phase = Phase::Paused;
        });
        shoot(dir, &name("5-cleared"), size, |m| {
            let mut m = m.borrow_mut();
            in_play(&mut m);
            m.world.total_score += 400;
            m.world.phase = Phase::LevelComplete;
        });
        shoot(dir, &name("6-over-best"), size, |m| {
            let mut m = m.borrow_mut();
            in_play(&mut m);
            m.world.total_score = 52_900;
            m.world.lives = 0;
            m.world.phase = Phase::GameOver;
        });
        shoot(dir, &name("6-over"), size, |m| {
            let mut m = m.borrow_mut();
            in_play(&mut m);
            m.world.lives = 0;
            m.world.phase = Phase::GameOver;
        });
        shoot(dir, &name("7-saves"), size, |m| {
            let mut m = m.borrow_mut();
            m.settings.best_score = 48_200;
            m.settings.best_level = 7;
            m.menu_view = MenuView::Saves;
        });
    }
}

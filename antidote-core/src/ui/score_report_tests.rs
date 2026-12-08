//! A finished game is announced to the platform's [`ScoreReporter`] exactly
//! once, with its final score; a game still in progress never is.
//!
//! These drive [`GameModel::advance_frame`], the same call `GameWidget::paint`
//! makes each frame, so they cover the one place the report is made.

use std::sync::{Arc, Mutex};

use agg_gui::timestep::FIXED_DT;

use crate::game::state::Phase;
use crate::game::update::{self, LIFE_LOST_DURATION};
use crate::platform::{in_memory_settings_store, ScoreReporter};
use crate::ui::game_model::GameModel;

/// Remembers every score it is told, in order.
#[derive(Default)]
struct RecordingReporter {
    scores: Mutex<Vec<u64>>,
}

impl RecordingReporter {
    fn scores(&self) -> Vec<u64> {
        self.scores.lock().expect("scores mutex").clone()
    }
}

impl ScoreReporter for RecordingReporter {
    fn game_ended(&self, score: u64) {
        self.scores.lock().expect("scores mutex").push(score);
    }
}

fn model_with_reporter() -> (GameModel, Arc<RecordingReporter>) {
    let reporter = Arc::new(RecordingReporter::default());
    let model = GameModel::with_services(in_memory_settings_store(), reporter.clone());
    (model, reporter)
}

fn start_game(model: &mut GameModel) {
    update::start_new_game(&mut model.world, &mut model.physics);
    model.advance_frame(FIXED_DT);
    assert_eq!(model.world.phase, Phase::Playing);
}

fn run_frames(model: &mut GameModel, frames: usize) {
    for _ in 0..frames {
        model.advance_frame(FIXED_DT);
    }
}

/// Frames that comfortably outlast the life-lost hold.
fn life_lost_frames() -> usize {
    (LIFE_LOST_DURATION / FIXED_DT) as usize + 10
}

/// Lose the last life with `score` on the board and let the life-lost hold
/// run out, which is where the game decides it is over.
fn lose_last_life(model: &mut GameModel, score: u64) {
    model.world.total_score = score;
    model.world.lives = 0;
    model.world.phase = Phase::LifeLost;
    model.world.phase_elapsed = 0.0;
    run_frames(model, life_lost_frames());
    assert_eq!(model.world.phase, Phase::GameOver);
}

#[test]
fn a_game_that_ends_reports_its_final_score_exactly_once() {
    let (mut model, reporter) = model_with_reporter();
    start_game(&mut model);

    lose_last_life(&mut model, 300);
    assert_eq!(reporter.scores(), vec![300]);
    // The number reported is the one the local best-score record keeps.
    assert_eq!(model.settings.best_score, 300);

    // Sitting on the game-over screen for five seconds reports nothing more.
    run_frames(&mut model, 300);
    assert_eq!(reporter.scores(), vec![300]);
}

#[test]
fn the_report_is_made_in_the_frame_the_game_is_decided() {
    let (mut model, reporter) = model_with_reporter();
    start_game(&mut model);
    model.world.total_score = 700;
    model.world.lives = 0;
    model.world.phase = Phase::LifeLost;
    model.world.phase_elapsed = 0.0;

    // Step until the life-lost hold runs out. Before that frame nothing has
    // been reported; by the end of it the score has been.
    let mut frames = 0;
    while model.world.phase != Phase::GameOver {
        assert!(reporter.scores().is_empty(), "reported before game over");
        model.advance_frame(FIXED_DT);
        frames += 1;
        assert!(frames <= life_lost_frames(), "game never ended");
    }
    assert_eq!(reporter.scores(), vec![700]);
}

#[test]
fn a_game_in_progress_reports_nothing() {
    let (mut model, reporter) = model_with_reporter();
    start_game(&mut model);

    // Playing, with points on the board.
    model.world.total_score = 100;
    run_frames(&mut model, 30);
    assert_eq!(model.world.phase, Phase::Playing);

    // Paused and resumed.
    model.world.phase = Phase::Paused;
    run_frames(&mut model, 30);
    model.world.phase = Phase::Playing;
    run_frames(&mut model, 5);

    // A life lost with lives remaining restarts the level.
    model.world.lives = 2;
    model.world.phase = Phase::LifeLost;
    model.world.phase_elapsed = 0.0;
    run_frames(&mut model, life_lost_frames());
    assert_eq!(model.world.phase, Phase::Playing);

    // A completed level is not the end of the game: every virus cured, the
    // level-complete screen up, then on to the next level.
    model.world.total_score = 200;
    model.world.viruses.clear();
    model.world.dying_viruses.clear();
    run_frames(&mut model, 5);
    assert_eq!(model.world.phase, Phase::LevelComplete);
    run_frames(&mut model, 120);
    update::advance_to_next_level(&mut model.world, &mut model.physics);
    run_frames(&mut model, 30);
    assert_eq!(model.world.phase, Phase::Playing);
    assert_eq!(model.world.level, 2);

    assert!(
        reporter.scores().is_empty(),
        "reported {:?} for a game still in progress",
        reporter.scores()
    );
}

#[test]
fn a_second_game_reports_again() {
    let (mut model, reporter) = model_with_reporter();
    start_game(&mut model);
    lose_last_life(&mut model, 500);
    run_frames(&mut model, 60);

    // "Play again" from the game-over screen. A lower score than the first
    // game's is still that game's final score, and is reported.
    start_game(&mut model);
    assert_eq!(reporter.scores(), vec![500]);
    lose_last_life(&mut model, 200);
    run_frames(&mut model, 60);

    assert_eq!(reporter.scores(), vec![500, 200]);
    assert_eq!(model.settings.best_score, 500);
}

#[test]
fn a_score_of_zero_is_reported() {
    let (mut model, reporter) = model_with_reporter();
    start_game(&mut model);
    lose_last_life(&mut model, 0);
    run_frames(&mut model, 60);

    assert_eq!(reporter.scores(), vec![0]);
    // The local recent-scores list still leaves zero-score runs out.
    assert!(model.settings.recent_scores.is_empty());
}

#[test]
fn without_a_reporter_a_finished_game_is_still_recorded_locally() {
    // `GameModel::new` is what native and the plain builder use.
    let mut model = GameModel::new(in_memory_settings_store());
    start_game(&mut model);
    lose_last_life(&mut model, 400);

    assert_eq!(model.settings.best_score, 400);
    assert_eq!(model.settings.recent_scores.len(), 1);
    assert_eq!(model.settings.recent_scores[0].score, 400);
    assert!(model.settings.saved_session.is_none());
}

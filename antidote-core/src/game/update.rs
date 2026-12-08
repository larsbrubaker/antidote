//! The per-frame tick and what follows from it: viruses boxed in long enough
//! are cured, a virus touching the growing bubble costs a life, levels end
//! and begin. The bubble under the pointer has its own module,
//! [`crate::game::bubble_growth`]; its pointer handlers are re-exported here
//! so callers have one place to drive the game from. Mirrors the gameplay
//! surface of `gfg/public/games/antidote/antidote.js`.

use crate::consts::{
    BUBBLE_FLOAT_SPEED, DEAD_VIRUS_SINK_SPEED, VIRUS_RADIUS, VIRUS_TRAP_DISTANCE, VIRUS_TRAP_TIME,
};
use crate::game::bubble_growth::grow_bubble;
pub use crate::game::bubble_growth::{on_pointer_down, on_pointer_move, on_pointer_up};
use crate::game::level::{init_level, virus_speed_for_level};
use crate::game::physics::PhysicsWorld;
use crate::game::state::{DeadVirus, DyingVirus, Phase, PopAnimation, ScorePop, World};

/// Pop animation runs from `progress = 0` to `1` over this many seconds.
pub const POP_ANIMATION_DURATION: f32 = 0.3;
/// Dying virus death_progress runs from 0 to 1 over this many seconds.
pub const DYING_VIRUS_DURATION: f32 = 0.8;
/// The JS reference holds the life-lost state for this long before resuming.
pub const LIFE_LOST_DURATION: f32 = 1.2;
/// Points for curing one virus.
pub const CURE_SCORE: u32 = 100;
/// The points float up from a cured virus for this long.
pub const SCORE_POP_DURATION: f32 = 0.9;

/// One simulation tick. Called from `GameWidget::paint` once per frame
/// (or from a dedicated game-tick path if/when one is split out).
pub fn tick(world: &mut World, physics: &mut PhysicsWorld, dt: f32) {
    // The JS reference advances pop rings regardless of game state so a bubble
    // popped by life loss or level completion can finish animating under overlays.
    advance_pop_animations(world, dt);
    advance_score_pops(world, dt);

    if world.phase == Phase::LifeLost {
        advance_life_lost(world, physics, dt);
        return;
    }

    if world.phase != Phase::Playing {
        return;
    }

    grow_bubble(world, physics, dt);

    // JS-faithful constant force (`BUBBLE_FLOAT_SPEED * 2`) with an
    // additional upward-speed cap of `BUBBLE_FLOAT_SPEED * 1.5` so small
    // bubbles don't rocket up at ~240 px/s. Both ingredients matter:
    // constant force keeps the cluster jittery enough for viruses to
    // escape, the cap keeps the small bubbles from feeling unhinged.
    physics.apply_bubble_float(world, BUBBLE_FLOAT_SPEED * 2.0, BUBBLE_FLOAT_SPEED * 1.5);
    physics.apply_dead_virus_gravity(world, DEAD_VIRUS_SINK_SPEED);

    physics.step(dt);
    // Hard guarantee the user explicitly asked for: no body ever crosses the
    // window frame. Box2D's contact solver handles body↔body resting contact
    // natively (the old rapier port needed a manual Gauss-Seidel separation
    // pass here); the playfield clamp stays as a cheap safety net for
    // extreme-impulse frames where the integrator briefly resolves outside
    // a wall.
    physics.clamp_to_playfield(world);
    physics.sync_to_world(world);

    let target_speed = virus_speed_for_level(world.level);
    physics.maintain_virus_speeds(world, target_speed);

    check_virus_growing_bubble_collision(world, physics);
    if world.phase != Phase::Playing {
        return;
    }

    update_trap_timers(world, physics, dt);
    advance_dying_viruses(world, physics, dt);
    check_level_complete(world);
}

/// Per-frame trap-timer update. If a virus stays within `VIRUS_TRAP_DISTANCE`
/// of its `last_unstuck` reference for `VIRUS_TRAP_TIME` seconds, transition
/// it into the dying-virus list (with its physics body destroyed).
fn update_trap_timers(world: &mut World, physics: &mut PhysicsWorld, dt: f32) {
    let mut to_remove: Vec<usize> = Vec::new();
    let total_alive = world.viruses.len();
    for (i, v) in world.viruses.iter_mut().enumerate() {
        let dx = v.x - v.last_unstuck_x;
        let dy = v.y - v.last_unstuck_y;
        let moved = (dx * dx + dy * dy).sqrt();
        if moved >= VIRUS_TRAP_DISTANCE {
            v.last_unstuck_x = v.x;
            v.last_unstuck_y = v.y;
            v.stuck_time = 0.0;
        } else {
            v.stuck_time += dt;
            if v.stuck_time >= VIRUS_TRAP_TIME {
                to_remove.push(i);
            }
        }
    }
    for &i in to_remove.iter().rev() {
        let v = world.viruses[i];
        if let Some(h) = v.body {
            physics.destroy_body(h);
        }
        world.dying_viruses.push(DyingVirus {
            x: v.x,
            y: v.y,
            radius: VIRUS_RADIUS,
            phase: v.phase,
            death_progress: 0.0,
            is_last_virus: total_alive == 1 && world.dying_viruses.is_empty(),
        });
        world.viruses.swap_remove(i);
        world.total_score += CURE_SCORE as u64;
        world.score_pops.push(ScorePop {
            x: v.x,
            y: v.y,
            amount: CURE_SCORE,
            progress: 0.0,
        });
    }
}

/// Advance dying-virus death_progress. Completed ones become dead viruses
/// (with sink-prone physics body) plus a pop animation.
fn advance_dying_viruses(world: &mut World, physics: &mut PhysicsWorld, dt: f32) {
    let mut to_remove: Vec<usize> = Vec::new();
    for (i, dv) in world.dying_viruses.iter_mut().enumerate() {
        dv.death_progress += dt / DYING_VIRUS_DURATION;
        if dv.death_progress >= 1.0 {
            to_remove.push(i);
            let mut dead = DeadVirus {
                x: dv.x,
                y: dv.y,
                radius: VIRUS_RADIUS + 2.0,
                vy: DEAD_VIRUS_SINK_SPEED,
                body: None,
            };
            physics.spawn_dead_virus_body(&mut dead);
            world.dead_viruses.push(dead);
            world.pop_animations.push(PopAnimation {
                x: dv.x,
                y: dv.y,
                radius: dv.radius,
                progress: 0.0,
            });
        }
    }
    for &i in to_remove.iter().rev() {
        world.dying_viruses.swap_remove(i);
    }
}

/// Advance pop_animations; remove when progress >= 1.
fn advance_pop_animations(world: &mut World, dt: f32) {
    world.pop_animations.retain_mut(|p| {
        p.progress += dt / POP_ANIMATION_DURATION;
        p.progress < 1.0
    });
}

/// Advance score_pops; remove when progress >= 1.
fn advance_score_pops(world: &mut World, dt: f32) {
    world.score_pops.retain_mut(|p| {
        p.progress += dt / SCORE_POP_DURATION;
        p.progress < 1.0
    });
}

/// Detect and react to a moving virus touching the growing bubble. Mirrors the
/// virus<->growing-bubble check at the top of `updateViruses` in antidote.js:
/// pop the bubble, lose a life.
fn check_virus_growing_bubble_collision(world: &mut World, physics: &mut PhysicsWorld) {
    let Some(g) = world.growing.as_ref() else {
        return;
    };
    // Bubble sliding out of overlap is immune.
    if !g.initial_overlaps.is_empty() {
        return;
    }
    let g_x = g.x;
    let g_y = g.y;
    let g_r = g.radius;
    let hit = world.viruses.iter().any(|v| {
        let dx = v.x - g_x;
        let dy = v.y - g_y;
        (dx * dx + dy * dy).sqrt() <= VIRUS_RADIUS + g_r
    });
    if hit {
        // Pop the bubble (no solidify) and lose a life.
        let mut death_xy = (g_x, g_y);
        if let Some(g) = world.growing.take() {
            if let Some(h) = g.body {
                physics.destroy_body(h);
            }
            death_xy = (g.x, g.y);
            world.pop_animations.push(PopAnimation {
                x: g.x,
                y: g.y,
                radius: g.radius.max(1.0),
                progress: 0.0,
            });
        }
        if world.lives > 0 {
            world.lives -= 1;
        }
        world.phase = Phase::LifeLost;
        world.phase_elapsed = 0.0;
        world.last_life_lost_at = Some(death_xy);
    }
}

fn advance_life_lost(world: &mut World, physics: &mut PhysicsWorld, dt: f32) {
    world.phase_elapsed += dt;
    if world.phase_elapsed < LIFE_LOST_DURATION {
        return;
    }

    world.phase_elapsed = 0.0;
    if world.lives == 0 {
        world.phase = Phase::GameOver;
    } else {
        init_level(world, physics);
    }
}

/// Promote to LevelComplete once all viruses (alive and dying) are gone.
fn check_level_complete(world: &mut World) {
    if world.viruses.is_empty() && world.dying_viruses.is_empty() {
        world.phase = Phase::LevelComplete;
    }
}

/// Public entry from menus: advance to next level.
pub fn advance_to_next_level(world: &mut World, physics: &mut PhysicsWorld) {
    world.level = world.level.saturating_add(1);
    init_level(world, physics);
}

/// Public entry from the pause menu: play the current level again from its
/// start. The points earned in it so far are handed back, so restarting is
/// never a way to keep a cure and refill the antidote; lives are kept.
pub fn restart_level(world: &mut World, physics: &mut PhysicsWorld) {
    world.total_score = world.level_start_score;
    init_level(world, physics);
}

/// Public entry: start a new game from level 1.
pub fn start_new_game(world: &mut World, physics: &mut PhysicsWorld) {
    *world = World::new();
    init_level(world, physics);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consts::{VIRTUAL_HEIGHT, VIRTUAL_WIDTH};
    use crate::game::level::init_level as level_init;
    use crate::game::state::Bubble;

    #[test]
    fn level_complete_when_all_viruses_die() {
        let mut world = World::new();
        let mut physics = PhysicsWorld::new(VIRTUAL_WIDTH, VIRTUAL_HEIGHT);
        world.level = 1;
        level_init(&mut world, &mut physics);
        assert_eq!(world.viruses.len(), 1);
        // Manually transition the only virus into dying then dead.
        world.dying_viruses.push(DyingVirus {
            x: 100.0,
            y: 100.0,
            radius: VIRUS_RADIUS,
            phase: 0.0,
            death_progress: 0.99,
            is_last_virus: true,
        });
        let v = world.viruses.pop().unwrap();
        if let Some(h) = v.body {
            physics.destroy_body(h);
        }
        // Tick once to advance death_progress past 1.
        tick(&mut world, &mut physics, DYING_VIRUS_DURATION);
        assert_eq!(world.phase, Phase::LevelComplete);
    }

    #[test]
    fn pop_animations_advance_while_not_playing() {
        let mut world = World::new();
        let mut physics = PhysicsWorld::new(VIRTUAL_WIDTH, VIRTUAL_HEIGHT);
        world.phase = Phase::LifeLost;
        world.pop_animations.push(PopAnimation {
            x: 100.0,
            y: 100.0,
            radius: 12.0,
            progress: 0.0,
        });

        tick(&mut world, &mut physics, POP_ANIMATION_DURATION * 0.5);
        assert_eq!(world.pop_animations.len(), 1);
        assert!(world.pop_animations[0].progress > 0.49);

        tick(&mut world, &mut physics, POP_ANIMATION_DURATION * 0.6);
        assert!(world.pop_animations.is_empty());
        assert_eq!(world.phase, Phase::LifeLost);
    }

    #[test]
    fn life_lost_restarts_level_after_transition() {
        let mut world = World::new();
        let mut physics = PhysicsWorld::new(VIRTUAL_WIDTH, VIRTUAL_HEIGHT);
        world.phase = Phase::LifeLost;
        world.lives = 2;
        world.phase_elapsed = LIFE_LOST_DURATION - 0.01;
        world.solid_bubbles.push(Bubble {
            x: 200.0,
            y: 200.0,
            radius: 20.0,
            vx: 0.0,
            vy: 0.0,
            body: None,
        });

        tick(&mut world, &mut physics, 0.02);

        assert_eq!(world.phase, Phase::Playing);
        assert_eq!(world.lives, 2);
        assert_eq!(world.level, 1);
        assert!(world.solid_bubbles.is_empty());
        assert_eq!(world.phase_elapsed, 0.0);
    }

    #[test]
    fn final_life_lost_transitions_to_game_over_after_delay() {
        let mut world = World::new();
        let mut physics = PhysicsWorld::new(VIRTUAL_WIDTH, VIRTUAL_HEIGHT);
        world.phase = Phase::LifeLost;
        world.lives = 0;

        tick(&mut world, &mut physics, LIFE_LOST_DURATION);

        assert_eq!(world.phase, Phase::GameOver);
        assert_eq!(world.phase_elapsed, 0.0);
    }

    /// Restarting a level hands back what it earned, refills the antidote
    /// and keeps the lives — a fresh go at the same level, nothing banked.
    #[test]
    fn restart_level_hands_back_the_levels_points() {
        let mut world = World::new();
        let mut physics = PhysicsWorld::new(VIRTUAL_WIDTH, VIRTUAL_HEIGHT);
        world.level = 4;
        world.total_score = 900;
        level_init(&mut world, &mut physics);
        world.lives = 2;
        world.total_score += 300;
        world.antidote = 0.25;
        world.viruses.truncate(1);

        restart_level(&mut world, &mut physics);

        assert_eq!(world.level, 4);
        assert_eq!(world.total_score, 900);
        assert_eq!(world.lives, 2);
        assert_eq!(world.phase, Phase::Playing);
        assert!(world.antidote > 0.99, "antidote refilled");
        assert_eq!(
            world.viruses.len() as u32,
            crate::game::level::virus_count_for_level(4),
            "every virus is back"
        );
    }

    /// A virus held still for the trap time is cured: it scores, and a
    /// "+100" rises from where it was and is gone within a second.
    #[test]
    fn a_cure_scores_and_pops_its_points() {
        let mut world = World::new();
        let mut physics = PhysicsWorld::new(VIRTUAL_WIDTH, VIRTUAL_HEIGHT);
        level_init(&mut world, &mut physics);
        let before = world.total_score;
        let (x, y) = {
            let v = &mut world.viruses[0];
            v.stuck_time = crate::consts::VIRUS_TRAP_TIME;
            (v.last_unstuck_x, v.last_unstuck_y) = (v.x, v.y);
            (v.x, v.y)
        };

        tick(&mut world, &mut physics, 1.0 / 60.0);

        assert_eq!(world.total_score, before + CURE_SCORE as u64);
        assert_eq!(world.score_pops.len(), 1);
        let pop = world.score_pops[0];
        assert_eq!(pop.amount, CURE_SCORE);
        assert!((pop.x - x).abs() < 20.0 && (pop.y - y).abs() < 20.0);

        for _ in 0..60 {
            advance_score_pops(&mut world, 1.0 / 60.0);
        }
        assert!(world.score_pops.is_empty(), "the pop has faded away");
    }
}

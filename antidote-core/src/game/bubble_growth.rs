//! The life of the bubble under the player's pointer: it starts where they
//! press, grows while they hold (spending antidote, pushed about by what it
//! touches), and sets when they let go. Mirrors the growing-bubble code of
//! `gfg/public/games/antidote/antidote.js`.

use crate::consts::{
    min_antidote_cost, ANTIDOTE_DRAIN_RATE, BUBBLE_FLOAT_SPEED, BUBBLE_GROW_RATE, MIN_VALID_RADIUS,
    SLIDE_OUT_SPEED, VIRUS_RADIUS,
};
use crate::game::physics::PhysicsWorld;
use crate::game::state::{Bubble, DeadVirus, GrowingBubble, InitialOverlap, Phase, World};

pub fn on_pointer_down(world: &mut World, physics: &mut PhysicsWorld, x: f32, y: f32) {
    if world.phase != Phase::Playing {
        return;
    }
    world.pointer_down = true;
    world.pointer_x = x;
    world.pointer_y = y;

    if !is_valid_bubble_start(world, x, y) {
        return;
    }

    let initial_overlaps = compute_initial_overlaps(world, x, y, MIN_VALID_RADIUS);
    let mut g = GrowingBubble {
        x,
        y,
        radius: 0.0,
        growing: true,
        frozen: false,
        initial_overlaps,
        body: None,
    };
    physics.spawn_growing_bubble_body(&mut g);
    world.growing = Some(g);
    world.growing_start_antidote = world.antidote;
    world.slide_out_charged = false;
}

pub fn on_pointer_move(world: &mut World, x: f32, y: f32) {
    world.pointer_x = x;
    world.pointer_y = y;
}

pub fn on_pointer_up(world: &mut World, physics: &mut PhysicsWorld) {
    world.pointer_down = false;
    solidify_bubble(world, physics);
}

// ---- helpers ----

fn is_valid_bubble_start(world: &World, x: f32, y: f32) -> bool {
    for v in &world.viruses {
        let dx = x - v.x;
        let dy = y - v.y;
        if (dx * dx + dy * dy).sqrt() < VIRUS_RADIUS + 20.0 {
            return false;
        }
    }
    true
}

fn compute_initial_overlaps(world: &World, x: f32, y: f32, radius: f32) -> Vec<InitialOverlap> {
    let mut overlaps = Vec::new();
    for (i, b) in world.solid_bubbles.iter().enumerate() {
        let dx = x - b.x;
        let dy = y - b.y;
        if (dx * dx + dy * dy).sqrt() < b.radius + radius {
            overlaps.push(InitialOverlap::Bubble(i));
        }
    }
    for (i, d) in world.dead_viruses.iter().enumerate() {
        let dx = x - d.x;
        let dy = y - d.y;
        if (dx * dx + dy * dy).sqrt() < d.radius + radius {
            overlaps.push(InitialOverlap::DeadVirus(i));
        }
    }
    overlaps
}

/// Port of `growBubble(dt)` in antidote.js. Combines slide-out, wall pinning,
/// solid-bubble / dead-virus collision-solidification, and antidote drain.
pub(super) fn grow_bubble(world: &mut World, physics: &mut PhysicsWorld, dt: f32) {
    let Some(g) = world.growing.as_mut() else {
        return;
    };
    if !g.growing {
        return;
    }

    let had_overlaps = !g.initial_overlaps.is_empty();
    let (field_w, field_h) = physics.field();

    if had_overlaps && !world.slide_out_charged {
        world.antidote = (world.antidote - min_antidote_cost()).max(0.0);
        world.slide_out_charged = true;
    }

    if !had_overlaps && world.pointer_down && !g.frozen {
        if let Some((cx, cy)) = constrain_bubble_position(
            world.pointer_x,
            world.pointer_y,
            g.radius,
            (field_w, field_h),
            &world.solid_bubbles,
            &world.dead_viruses,
        ) {
            g.x = cx;
            g.y = cy;
            if let Some(h) = g.body {
                physics.set_body_position(h, cx, cy);
            }
        }
    }

    if had_overlaps {
        // Slide out gradually.
        g.radius = MIN_VALID_RADIUS;
        let mut still_overlapping = false;
        for overlap in g.initial_overlaps.clone() {
            let (ox, oy, or_) = match overlap {
                InitialOverlap::Bubble(i) => {
                    let b = &world.solid_bubbles[i];
                    (b.x, b.y, b.radius)
                }
                InitialOverlap::DeadVirus(i) => {
                    let d = &world.dead_viruses[i];
                    (d.x, d.y, d.radius)
                }
            };
            let dx = g.x - ox;
            let dy = g.y - oy;
            let dist = (dx * dx + dy * dy).sqrt();
            let min_dist = g.radius + or_;
            if dist < min_dist {
                still_overlapping = true;
                if dist > 0.01 {
                    let nx = dx / dist;
                    let ny = dy / dist;
                    g.x += nx * SLIDE_OUT_SPEED * dt;
                    g.y += ny * SLIDE_OUT_SPEED * dt;
                } else {
                    g.x += SLIDE_OUT_SPEED * dt;
                }
            }
        }
        if !still_overlapping {
            solidify_bubble(world, physics);
        }
        return;
    }

    // Normal growth, capped at the playfield's shorter axis. The moment the
    // bubble would span top-to-bottom (or left-to-right on a hypothetical
    // narrower playfield) we freeze it — bigger than the playfield is
    // unplayable and looks broken. Pin radius first, then position, so the
    // wall checks below don't run with an oversized radius.
    let max_radius = 0.5 * field_w.min(field_h);
    g.radius += BUBBLE_GROW_RATE * dt;
    if g.radius >= max_radius {
        g.radius = max_radius;
        g.growing = false;
        g.frozen = true;
    }

    // Pin to walls (don't freeze on these). Use per-side checks rather than
    // `f32::clamp(g.radius, W - g.radius)`: with a square playfield the clamp
    // would hit its `min > max` failure mode the instant the bubble reaches
    // the cap above, and rust panics. This shape mirrors
    // antidote-core.js:222-233.
    if g.x - g.radius < 0.0 {
        g.x = g.radius;
    }
    if g.x + g.radius > field_w {
        g.x = field_w - g.radius;
    }
    if g.y - g.radius < 0.0 {
        g.y = g.radius;
    }
    if g.y + g.radius > field_h {
        g.y = field_h - g.radius;
    }

    // Resize the physics shape only when the radius has moved meaningfully —
    // tearing down + recreating a shape every frame is expensive. 0.5 px
    // is well below the visual difference but still tracks the bubble's
    // collision behaviour with viruses correctly.
    if let Some(h) = g.body {
        let last = world.last_grown_collider_radius;
        if (g.radius - last).abs() >= 0.5 {
            physics.resize_growing_bubble_collider(h, g.radius);
            world.last_grown_collider_radius = g.radius;
        }
    }

    // Collision-solidify with solid bubbles.
    let g_x = g.x;
    let g_y = g.y;
    let g_r = g.radius;
    let mut solidify_now = false;
    for b in &world.solid_bubbles {
        let dx = g_x - b.x;
        let dy = g_y - b.y;
        let dist = (dx * dx + dy * dy).sqrt();
        let min_dist = g_r + b.radius;
        if dist < min_dist {
            solidify_now = true;
            break;
        }
    }
    if !solidify_now {
        for d in &world.dead_viruses {
            let dx = g_x - d.x;
            let dy = g_y - d.y;
            let dist = (dx * dx + dy * dy).sqrt();
            let min_dist = g_r + d.radius;
            if dist < min_dist {
                solidify_now = true;
                break;
            }
        }
    }
    if solidify_now {
        solidify_bubble(world, physics);
        return;
    }

    // Antidote drain.
    let drain = (ANTIDOTE_DRAIN_RATE / world.total_antidote_time) * dt;
    world.antidote = (world.antidote - drain).max(0.0);
    if world.antidote <= 0.0 {
        if let Some(g) = world.growing.as_mut() {
            g.growing = false;
            g.frozen = true;
        }
    }
}

/// Constrain a desired position to the playfield bounds (`field` is its
/// width and height) and away from solid bubbles / dead viruses. Returns
/// `None` if no valid position exists. Mirrors `getConstrainedBubblePosition`
/// in antidote-core.js.
fn constrain_bubble_position(
    target_x: f32,
    target_y: f32,
    radius: f32,
    field: (f32, f32),
    solid_bubbles: &[Bubble],
    dead_viruses: &[DeadVirus],
) -> Option<(f32, f32)> {
    let (field_w, field_h) = field;
    // Bubble doesn't fit on either axis — no valid position.
    if radius * 2.0 > field_w || radius * 2.0 > field_h {
        return None;
    }
    let x = target_x.clamp(radius, field_w - radius);
    let y = target_y.clamp(radius, field_h - radius);
    for b in solid_bubbles {
        let dx = x - b.x;
        let dy = y - b.y;
        if (dx * dx + dy * dy).sqrt() < radius + b.radius {
            return None;
        }
    }
    for d in dead_viruses {
        let dx = x - d.x;
        let dy = y - d.y;
        if (dx * dx + dy * dy).sqrt() < radius + d.radius {
            return None;
        }
    }
    Some((x, y))
}

/// Convert the current growing bubble into a solid bubble. Mirrors
/// `solidifyBubble` in the JS reference: instant clicks are bumped up to
/// `MIN_VALID_RADIUS`, not discarded, and pay the minimum antidote cost.
fn solidify_bubble(world: &mut World, physics: &mut PhysicsWorld) {
    let Some(g) = world.growing.take() else {
        return;
    };

    // Destroy the growing-bubble physics body — we'll create a fresh solid one.
    if let Some(h) = g.body {
        physics.destroy_body(h);
    }

    if g.radius < MIN_VALID_RADIUS {
        world.antidote = (world.antidote - min_antidote_cost()).max(0.0);
    }

    let mut bubble = Bubble {
        x: g.x,
        y: g.y,
        radius: g.radius.max(MIN_VALID_RADIUS),
        vx: 0.0,
        vy: -BUBBLE_FLOAT_SPEED,
        body: None,
    };
    physics.spawn_bubble_body(&mut bubble);
    world.solid_bubbles.push(bubble);
    world.slide_out_charged = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consts::{VIRTUAL_HEIGHT, VIRTUAL_WIDTH};
    use crate::game::level::init_level as level_init;
    use crate::game::update::tick;

    #[test]
    fn solidify_instant_click_creates_minimum_bubble() {
        let mut world = World::new();
        let mut physics = PhysicsWorld::new(VIRTUAL_WIDTH, VIRTUAL_HEIGHT);
        on_pointer_down(&mut world, &mut physics, 100.0, 100.0);
        // Phase isn't Playing yet — nothing should happen.
        assert!(world.growing.is_none());
        world.phase = Phase::Playing;
        on_pointer_down(&mut world, &mut physics, 100.0, 100.0);
        // Growing bubble exists but radius=0; the JS reference bumps it up to
        // the minimum valid radius and charges the minimum antidote cost.
        assert!(world.growing.is_some());
        on_pointer_up(&mut world, &mut physics);
        assert!(world.growing.is_none());
        assert_eq!(world.solid_bubbles.len(), 1);
        assert_eq!(world.solid_bubbles[0].radius, MIN_VALID_RADIUS);
        assert!(world.pop_animations.is_empty());
        assert_eq!(world.antidote, 1.0 - min_antidote_cost());
    }

    #[test]
    fn solidify_creates_bubble_after_growth() {
        let mut world = World::new();
        let mut physics = PhysicsWorld::new(VIRTUAL_WIDTH, VIRTUAL_HEIGHT);
        // Real level so check_level_complete doesn't fire on tick 1.
        level_init(&mut world, &mut physics);
        // Push viruses out of the way of the bubble we're about to grow.
        // The world struct fields alone aren't enough — sync_to_world rewrites
        // them from the physics body every tick, so we have to move the body
        // too AND zero its velocity so it doesn't drift back into the bubble.
        for v in world.viruses.iter_mut() {
            v.x = 50.0;
            v.y = 50.0;
            v.vx = 0.0;
            v.vy = 0.0;
            v.last_unstuck_x = 50.0;
            v.last_unstuck_y = 50.0;
            if let Some(handle) = v.body {
                physics.set_body_position(handle, 50.0, 50.0);
                physics.zero_body_velocity(handle);
            }
        }
        on_pointer_down(&mut world, &mut physics, 600.0, 400.0);
        // Grow for 0.25 s — radius becomes 20 px (BUBBLE_GROW_RATE * 0.25).
        for _ in 0..15 {
            tick(&mut world, &mut physics, 1.0 / 60.0);
        }
        // Ensure we're still mid-grow (bubble didn't pop).
        assert!(world.growing.is_some(), "growing bubble was lost mid-grow");
        on_pointer_up(&mut world, &mut physics);
        assert!(world.growing.is_none());
        assert_eq!(world.solid_bubbles.len(), 1);
        assert!(world.solid_bubbles[0].radius >= MIN_VALID_RADIUS);
    }

    /// The growing bubble must freeze the instant it spans the playfield's
    /// shorter axis (2*radius == VIRTUAL_HEIGHT).
    /// Growing past that looks broken — the bubble is bigger than the box
    /// containing it. Also a regression guard for the old `f32::clamp(min,
    /// max)` panic when `min > max`: with the cap in place that branch is
    /// never reached.
    #[test]
    fn growing_bubble_freezes_at_playfield_height() {
        let mut world = World::new();
        let mut physics = PhysicsWorld::new(VIRTUAL_WIDTH, VIRTUAL_HEIGHT);
        level_init(&mut world, &mut physics);
        // Keep every virus in the far corner, but hop between two spots more
        // than VIRUS_TRAP_DISTANCE apart: a virus that sits still for
        // VIRUS_TRAP_TIME is trap-killed by the anti-stuck rule, the level
        // completes, and growth freezes below the cap this test is about.
        let park_viruses = |world: &mut World, physics: &mut PhysicsWorld, hop: bool| {
            let x = if hop { 130.0 } else { 60.0 };
            for v in world.viruses.iter_mut() {
                v.x = x;
                v.y = 60.0;
                v.vx = 0.0;
                v.vy = 0.0;
                if let Some(handle) = v.body {
                    physics.set_body_position(handle, x, 60.0);
                    physics.zero_body_velocity(handle);
                }
            }
        };
        park_viruses(&mut world, &mut physics, false);
        let cap = 0.5 * VIRTUAL_WIDTH.min(VIRTUAL_HEIGHT);
        // Make the antidote budget effectively unlimited so the bubble hits
        // the geometric cap (the subject of this test) instead of freezing
        // early when the meter empties — on the redesigned 1016×696 field
        // the level-1 budget runs out below the cap radius.
        world.total_antidote_time = 1e6;
        on_pointer_down(&mut world, &mut physics, 400.0, 300.0);

        // 20 simulated seconds is far more than the ~4.4 s the bubble needs
        // at 80 px/s to reach the 348-radius cap.
        for i in 0..1200 {
            park_viruses(&mut world, &mut physics, (i / 30) % 2 == 0);
            tick(&mut world, &mut physics, 1.0 / 60.0);
            if let Some(g) = world.growing.as_ref() {
                assert!(
                    g.radius <= cap + 1e-3,
                    "radius {} exceeded cap {}",
                    g.radius,
                    cap
                );
            }
        }

        let g = world.growing.as_ref().expect("bubble should still exist");
        assert_eq!(g.radius, cap, "bubble must sit exactly at the cap");
        assert!(!g.growing, "bubble must be frozen at the cap");
        assert!(g.frozen, "bubble's `frozen` flag must be set at the cap");
        assert_ne!(world.phase, Phase::GameOver);
    }
}

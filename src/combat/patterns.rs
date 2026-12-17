//! Enemy bullet patterns, turned into bullet spawns.
//!
//! Patterns are pure data so a level file can describe them. [`emit`] converts
//! one pattern into the bullets to spawn this tick; the enemy systems in
//! [`crate::enemies`] call it with an increasing shot index.

use std::f32::consts::TAU;

use bevy::prelude::*;
use serde::Deserialize;

use super::{BulletKind, BulletSpawn, Faction};

/// Collision radius of an enemy bullet.
pub const ENEMY_BULLET_RADIUS: f32 = 0.25;
/// Damage dealt by one enemy bullet.
pub const ENEMY_BULLET_DAMAGE: i32 = 1;

/// Distance between a [`Pattern::Curtain`] opening and the target's height.
pub const CURTAIN_OFFSET: f32 = 2.6;
/// Speed each comet tail shot loses to the one ahead of it, as a share.
pub const COMET_FALL: f32 = 0.055;
/// Radius of a shatter cluster before it splits.
pub const SHATTER_CLUSTER: f32 = 0.28;

/// Bearing from the target of an eclipse's opening. It swings a little
/// from volley to volley, away from the shooter, and always faces into
/// the field.
fn eclipse_gap(origin: Vec2, target: Vec2, radius: f32, shot_index: u32) -> f32 {
    let away = (target - origin).to_angle();
    let swing = [0., 0.9, -0.9][shot_index as usize % 3];
    let inside = |a: f32| {
        let exit = target + Vec2::from_angle(a) * radius;
        exit.x.abs() < crate::core::PLAY_HALF_W - 1. && exit.y.abs() < crate::core::PLAY_HALF_H - 1.
    };
    [away + swing, away, away - swing, away + 1.6, away - 1.6]
        .into_iter()
        .find(|a| inside(*a))
        .unwrap_or_else(|| (-target).to_angle())
}

/// A data-driven enemy bullet pattern.
#[derive(Deserialize, Clone, Debug)]
pub enum Pattern {
    /// Beads along the aim line hang still as a warning, then all snap
    /// forward along it.
    Lance { beads: u32, speed: f32, length: f32 },
    /// A spinning circle of shots that travels towards the target as one body.
    Halo { count: u32, radius: f32, speed: f32, spin: f32 },
    /// A full-height sheet with a travelling wave and one opening, which
    /// alternates above and below the target.
    Curtain { rows: u32, gap: f32, speed: f32, amp: f32 },
    /// A fan thrown away from the target, pulled back towards the point the
    /// target held at the throw.
    Slingshot { count: u32, speed: f32 },
    /// A fan bowed out by up to `bow` radians either side of the aim line.
    /// Every shot turns back so the fan closes on the target's position at
    /// the throw, then flies straight on.
    Infall { count: u32, speed: f32, bow: f32 },
    /// A head shot at the target and `tail` slower shots behind it on the
    /// same line, peeling off to alternate sides into a widening V.
    Comet { tail: u32, speed: f32, spread: f32 },
    /// A cluster flying at the target. Once past it the shards split into
    /// two sheaves, turned 0.5 rad to `0.5 + spread_deg` off the travel.
    Shatter { shards: u32, speed: f32, spread_deg: f32 },
    /// A ring of `count` slots around the target that hangs, then closes
    /// in through the centre. `gap` adjacent slots stay empty, on the side
    /// facing into the field.
    Eclipse { count: u32, radius: f32, speed: f32, gap: u32 },
    /// Five shots in a straight fan centred on the target.
    Sickle { speed: f32 },
    SeedRain { speed: f32 },
    /// Alternate straight and tracking torpedoes from the bow.
    Torpedo { speed: f32, seeker_speed: f32 },
    /// One seeker and one fast vertical rocket. Swap tubes on each salvo.
    BreachPair { speed: f32, vertical_speed: f32 },
    /// Pairs launched from opposite sides, crossing on the aim line.
    Scissors { pairs: u32, speed: f32, span: f32 },
    /// Two interleaved fans. The second arrives after the first has passed.
    EchoFan { rays: u32, speed: f32, step_deg: f32 },
    /// `count` bullets centred on the direction to the target, spread across
    /// `spread_deg`. A single shot goes exactly at the target.
    Aimed {
        count: u32,
        spread_deg: f32,
        speed: f32,
    },
    /// `count` bullets evenly spaced around a full circle, rotated by
    /// `rotation_deg`.
    Ring {
        count: u32,
        speed: f32,
        rotation_deg: f32,
    },
    /// `arms` bullets evenly spaced, with the first arm rotated by
    /// `step_deg * shot_index` so consecutive shots form a spiral.
    Spiral {
        arms: u32,
        step_deg: f32,
        speed: f32,
    },
    /// A vertical row of `rows` bullets spaced `gap` apart and centred on the
    /// origin, moving left. `hole_at` leaves one index out.
    Wall {
        rows: u32,
        gap: f32,
        speed: f32,
        hole_at: Option<u32>,
    },
}

impl Pattern {
    /// The base speed of the pattern's shots (before the bullet kind's multiplier).
    pub fn speed(&self) -> f32 {
        match self {
            Pattern::Lance { speed, .. }
            | Pattern::Halo { speed, .. }
            | Pattern::Curtain { speed, .. }
            | Pattern::Slingshot { speed, .. }
            | Pattern::Infall { speed, .. }
            | Pattern::Comet { speed, .. }
            | Pattern::Shatter { speed, .. }
            | Pattern::Eclipse { speed, .. }
            | Pattern::Sickle { speed }
            | Pattern::SeedRain { speed }
            | Pattern::Torpedo { speed, .. }
            | Pattern::BreachPair { speed, .. }
            | Pattern::Scissors { speed, .. }
            | Pattern::EchoFan { speed, .. }
            | Pattern::Aimed { speed, .. }
            | Pattern::Ring { speed, .. }
            | Pattern::Spiral { speed, .. }
            | Pattern::Wall { speed, .. } => *speed,
        }
    }
}

fn shot(pos: Vec2, vel: Vec2) -> BulletSpawn {
    BulletSpawn {
        pos,
        vel,
        radius: ENEMY_BULLET_RADIUS,
        damage: ENEMY_BULLET_DAMAGE,
        faction: Faction::Enemy,
        kind: BulletKind::Orb,
    }
}

/// Builds the bullets for one shot of `p`.
///
/// Directional patterns use `target` and successive volleys use `shot_index`.
/// Enemy bullets default to [`ENEMY_BULLET_RADIUS`],
/// [`ENEMY_BULLET_DAMAGE`] and [`Faction::Enemy`].
pub fn emit(p: &Pattern, origin: Vec2, target: Vec2, shot_index: u32) -> Vec<BulletSpawn> {
    match p {
        Pattern::Lance { beads, speed, length } => {
            let axis = (target - origin).normalize_or(Vec2::NEG_X);
            let last = beads.saturating_sub(1).max(1) as f32;
            (0..*beads)
                .map(|i| shot(origin + axis * (*length * i as f32 / last), axis * *speed))
                .collect()
        }
        Pattern::Halo { count, radius, speed, .. } => {
            let axis = (target - origin).normalize_or(Vec2::NEG_X);
            let turn = shot_index as f32 * 0.37;
            (0..*count)
                .map(|i| {
                    let a = turn + TAU * i as f32 / (*count).max(1) as f32;
                    shot(origin + Vec2::from_angle(a) * *radius, axis * *speed)
                })
                .collect()
        }
        Pattern::Curtain { rows, gap, speed, .. } => {
            let side = if shot_index.is_multiple_of(2) { 1. } else { -1. };
            let opening = (target.y + side * CURTAIN_OFFSET).clamp(-7.4, 7.4);
            let centre = (*rows as f32 - 1.) * 0.5;
            let mut rows: Vec<f32> = (0..*rows).map(|i| (i as f32 - centre) * *gap).collect();
            // Leave out the two rows that straddle the opening.
            rows.sort_by(|a, b| (a - opening).abs().total_cmp(&(b - opening).abs()));
            rows.into_iter()
                .skip(2)
                .map(|y| shot(Vec2::new(origin.x, y), Vec2::new(-*speed, 0.)))
                .collect()
        }
        Pattern::Slingshot { count, speed } => {
            let away = (origin - target).normalize_or(Vec2::X);
            let centre = (*count as f32 - 1.) * 0.5;
            (0..*count)
                .map(|i| shot(origin, Vec2::from_angle((i as f32 - centre) * 0.42).rotate(away) * *speed))
                .collect()
        }
        Pattern::Infall { count, speed, bow } => {
            let axis = (target - origin).normalize_or(Vec2::NEG_X);
            let last = count.saturating_sub(1).max(1) as f32;
            (0..*count)
                .map(|i| {
                    let bend = if *count == 1 { 0. } else { *bow * (2. * i as f32 / last - 1.) };
                    shot(origin, Vec2::from_angle(bend).rotate(axis) * *speed)
                })
                .collect()
        }
        Pattern::Comet { tail, speed, .. } => {
            let axis = (target - origin).normalize_or(Vec2::NEG_X);
            (0..=*tail).map(|k| shot(origin, axis * *speed * (1. - COMET_FALL * k as f32))).collect()
        }
        Pattern::Shatter { shards, speed, .. } => {
            let axis = (target - origin).normalize_or(Vec2::NEG_X);
            (0..*shards)
                .map(|i| {
                    let place = Vec2::from_angle(TAU * i as f32 / (*shards).max(1) as f32) * SHATTER_CLUSTER;
                    shot(origin + place, axis * *speed)
                })
                .collect()
        }
        Pattern::Eclipse { count, radius, speed, gap } => {
            let open = eclipse_gap(origin, target, *radius, shot_index);
            let n = (*count).max(1);
            (0..n)
                .filter(|&i| i.min(n - i) * 2 >= *gap)
                .map(|i| {
                    let at = target + Vec2::from_angle(open + TAU * i as f32 / n as f32) * *radius;
                    shot(at, (target - at).normalize_or(Vec2::NEG_X) * *speed)
                })
                .collect()
        }
        Pattern::Sickle { speed } => {
            let axis = (target - origin).normalize_or(Vec2::NEG_X);
            (-2..=2).map(|i| shot(origin, Vec2::from_angle(i as f32 * 0.23).rotate(axis) * *speed)).collect()
        }
        Pattern::SeedRain { speed } => {
            let sign = if target.x < origin.x { -1. } else { 1. };
            (0..6).map(|i| {
                let k = i as f32;
                shot(origin, Vec2::new(sign * (*speed + k * 1.75), 8.6 + (k * 1.6).sin()))
            }).collect()
        }
        Pattern::Torpedo { speed, seeker_speed } => {
            let bow = origin - Vec2::X * 1.85;
            let tracking = !shot_index.is_multiple_of(2);
            let mut torpedo = shot(bow, Vec2::NEG_X * if tracking { *seeker_speed } else { *speed });
            if tracking {
                torpedo.kind = BulletKind::Drill;
            }
            vec![torpedo]
        }
        Pattern::BreachPair { speed, vertical_speed } => {
            let side = if shot_index.is_multiple_of(2) { -1. } else { 1. };
            let deck = origin + Vec2::Y * 0.42;
            let offset = Vec2::X * (side * 0.72);
            let seeker = shot(deck + offset, Vec2::new(side * 0.32, 0.95) * *speed);
            let mut vertical = shot(deck - offset, Vec2::Y * *vertical_speed);
            vertical.kind = BulletKind::Shell;
            vec![seeker, vertical]
        }
        Pattern::Scissors { pairs, speed, span } => {
            let axis = (target - origin).normalize_or(Vec2::NEG_X);
            let mut shots = Vec::new();
            for rank in 1..=*pairs {
                let offset = axis.perp() * (*span * rank as f32 / *pairs as f32);
                for side in [-1., 1.] {
                    let start = origin + offset * side;
                    let vel = (axis * 5. - offset * side).normalize() * *speed;
                    shots.push(shot(start, vel));
                }
            }
            shots
        }
        Pattern::EchoFan { rays, speed, step_deg } => {
            let aim = (target - origin).to_angle();
            let step = step_deg.to_radians();
            let sign = if shot_index.is_multiple_of(2) { 1. } else { -1. };
            let mut shots = Vec::new();
            for i in 0..*rays {
                let angle = aim + (i as f32 - (*rays as f32 - 1.) * 0.5) * step;
                shots.push(shot(origin, Vec2::from_angle(angle) * *speed));
                shots.push(shot(origin, Vec2::from_angle(angle + sign * step * 0.5) * (*speed * 0.66)));
            }
            shots
        }
        Pattern::Aimed {
            count,
            spread_deg,
            speed,
        } => {
            let count = *count;
            if count == 0 {
                return Vec::new();
            }

            let base = (target - origin).to_angle();
            let spread = spread_deg.to_radians();
            (0..count)
                .map(|i| {
                    let offset = if count == 1 {
                        0.0
                    } else {
                        (i as f32 / (count - 1) as f32 - 0.5) * spread
                    };
                    let angle = base + offset;
                    shot(origin, Vec2::from_angle(angle) * *speed)
                })
                .collect()
        }
        Pattern::Ring {
            count,
            speed,
            rotation_deg,
        } => {
            if *count == 0 {
                return Vec::new();
            }

            let rotation = rotation_deg.to_radians();
            (0..*count)
                .map(|i| {
                    let angle = rotation + TAU * i as f32 / *count as f32;
                    shot(origin, Vec2::from_angle(angle) * *speed)
                })
                .collect()
        }
        Pattern::Spiral {
            arms,
            step_deg,
            speed,
        } => {
            if *arms == 0 {
                return Vec::new();
            }

            let base = step_deg.to_radians() * shot_index as f32;
            (0..*arms)
                .map(|i| {
                    let angle = base + TAU * i as f32 / *arms as f32;
                    shot(origin, Vec2::from_angle(angle) * *speed)
                })
                .collect()
        }
        Pattern::Wall {
            rows,
            gap,
            speed,
            hole_at,
        } => {
            if *rows == 0 {
                return Vec::new();
            }

            let centre = (*rows - 1) as f32 / 2.0;
            (0..*rows)
                .filter(|i| Some(*i) != *hole_at)
                .map(|i| {
                    let y = origin.y + (i as f32 - centre) * *gap;
                    shot(Vec2::new(origin.x, y), Vec2::new(-*speed, 0.0))
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scissors_cross_and_echoes_arrive_in_two_beats() {
        let cross = Pattern::Scissors { pairs: 2, span: 1.25, speed: 12. };
        let shots = emit(&cross, Vec2::ZERO, Vec2::NEG_X, 0);
        assert_eq!(shots.len(), 4);
        for shot in shots {
            let at_crossing = shot.pos + shot.vel * (-5. / shot.vel.x);
            assert!(at_crossing.y.abs() < 1e-5);
        }
        let echo = Pattern::EchoFan { rays: 3, speed: 12., step_deg: 20. };
        let shots = emit(&echo, Vec2::ZERO, Vec2::NEG_X, 0);
        assert_eq!(shots.len(), 6);
        for pair in shots.as_chunks::<2>().0 {
            assert!(pair[0].vel.length() > pair[1].vel.length());
            assert!((pair[0].vel.angle_to(pair[1].vel).to_degrees() - 10.).abs() < 1e-4);
        }
    }

    #[test]
    fn aimed_center_points_at_target() {
        let bullets = emit(
            &Pattern::Aimed {
                count: 1,
                spread_deg: 0.0,
                speed: 5.0,
            },
            Vec2::ZERO,
            Vec2::new(-1.0, 0.0),
            0,
        );
        assert_eq!(bullets.len(), 1);
        assert!((bullets[0].vel - Vec2::new(-5.0, 0.0)).length() < 1e-4);
    }

    #[test]
    fn ring_evenly_spaced() {
        let bullets = emit(
            &Pattern::Ring {
                count: 8,
                speed: 1.0,
                rotation_deg: 0.0,
            },
            Vec2::ZERO,
            Vec2::ZERO,
            0,
        );
        assert_eq!(bullets.len(), 8);
        let between = bullets[0].vel.angle_to(bullets[1].vel).to_degrees();
        assert!((between - 45.0).abs() < 1e-3, "got {between}");
    }

    #[test]
    fn spiral_rotates_per_shot() {
        let pattern = Pattern::Spiral {
            arms: 3,
            step_deg: 15.0,
            speed: 1.0,
        };
        let first = emit(&pattern, Vec2::ZERO, Vec2::ZERO, 0);
        let second = emit(&pattern, Vec2::ZERO, Vec2::ZERO, 1);
        assert_eq!(first.len(), 3);
        assert_eq!(second.len(), 3);
        let rotated = first[0].vel.angle_to(second[0].vel).to_degrees();
        assert!((rotated - 15.0).abs() < 1e-3, "got {rotated}");
    }

    #[test]
    fn wall_has_hole() {
        let bullets = emit(
            &Pattern::Wall {
                rows: 9,
                gap: 2.0,
                speed: 4.0,
                hole_at: Some(4),
            },
            Vec2::new(16.0, 0.0),
            Vec2::ZERO,
            0,
        );
        assert_eq!(bullets.len(), 8);
        assert!(bullets.iter().all(|shot| shot.vel == Vec2::new(-4.0, 0.0)));
        assert!(bullets.iter().all(|shot| shot.pos.y.abs() > 1e-4));
    }
}

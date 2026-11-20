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

/// A data-driven enemy bullet pattern.
#[derive(Deserialize, Clone, Debug)]
pub enum Pattern {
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
/// `target` is only used by [`Pattern::Aimed`]; `shot_index` only by
/// [`Pattern::Spiral`]. Enemy bullets always use [`ENEMY_BULLET_RADIUS`],
/// [`ENEMY_BULLET_DAMAGE`] and [`Faction::Enemy`].
pub fn emit(p: &Pattern, origin: Vec2, target: Vec2, shot_index: u32) -> Vec<BulletSpawn> {
    match p {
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

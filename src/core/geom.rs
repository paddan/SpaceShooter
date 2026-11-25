//! Pure collision geometry helpers for the gameplay plane.

use bevy::prelude::Vec2;

use super::{PLAY_HALF_H, PLAY_HALF_W};

/// Returns true when two circles touch or overlap.
pub fn circles_overlap(a: Vec2, ra: f32, b: Vec2, rb: f32) -> bool {
    let radius = ra + rb;
    a.distance_squared(b) <= radius * radius
}

/// Returns true when a circle moving from `p0` to `p1` hits a static circle.
///
/// The moving circle is treated as a segment of radius `r_moving`, which catches
/// fast bullets that would otherwise tunnel through a target in a single tick.
pub fn swept_hit(p0: Vec2, p1: Vec2, r_moving: f32, center: Vec2, r: f32) -> bool {
    let delta = p1 - p0;
    let len_sq = delta.length_squared();
    let t = if len_sq <= f32::EPSILON {
        0.0
    } else {
        ((center - p0).dot(delta) / len_sq).clamp(0.0, 1.0)
    };
    let closest = p0 + delta * t;
    circles_overlap(closest, r_moving, center, r)
}

/// Fraction of the sweep at which the two circles first touch.
pub fn swept_contact(p0: Vec2, p1: Vec2, r_moving: f32, center: Vec2, r: f32) -> Option<f32> {
    let offset = p0 - center;
    let radius = r_moving + r;
    let c = offset.length_squared() - radius * radius;
    if c <= 0.0 {
        return Some(0.0);
    }

    let delta = p1 - p0;
    let a = delta.length_squared();
    let b = offset.dot(delta);
    let discriminant = b * b - a * c;
    if a == 0.0 || b >= 0.0 || discriminant < 0.0 {
        return None;
    }
    let entry = c / (-b + discriminant.sqrt());
    (entry <= 1.0).then_some(entry)
}

/// Returns true when `p` is inside the playfield, expanded by `margin`.
pub fn in_playfield(p: Vec2, margin: f32) -> bool {
    p.x.abs() <= PLAY_HALF_W + margin && p.y.abs() <= PLAY_HALF_H + margin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circles_overlap_touching() {
        assert!(circles_overlap(Vec2::ZERO, 1.0, Vec2::new(2.0, 0.0), 1.0));
    }

    #[test]
    fn circles_apart() {
        assert!(!circles_overlap(Vec2::ZERO, 1.0, Vec2::new(2.01, 0.0), 1.0));
    }

    #[test]
    fn swept_hit_catches_tunneling() {
        // The bullet jumps from x=-2 to x=2 in one tick; a circle of r=0.15 sits at the origin.
        assert!(swept_hit(
            Vec2::new(-2.0, 0.0),
            Vec2::new(2.0, 0.0),
            0.1,
            Vec2::ZERO,
            0.15
        ));
        assert!(!swept_hit(
            Vec2::new(-2.0, 1.0),
            Vec2::new(2.0, 1.0),
            0.1,
            Vec2::ZERO,
            0.15
        ));
    }

    #[test]
    fn in_playfield_margin_expands_bounds() {
        assert!(!in_playfield(Vec2::new(16.5, 0.0), 0.0));
        assert!(in_playfield(Vec2::new(16.5, 0.0), 1.0));
        assert!(in_playfield(Vec2::new(0.0, -9.0), 0.0));
        assert!(!in_playfield(Vec2::new(0.0, -10.0), 0.5));
    }
}

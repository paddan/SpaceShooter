//! Shared core types and math for the game.

pub mod camera_fit;
pub mod geom;

use bevy::prelude::*;
use bevy::time::Fixed;

/// Half the width of the visible playfield, in world units.
pub const PLAY_HALF_W: f32 = 16.0;
/// Half the height of the visible playfield, in world units.
pub const PLAY_HALF_H: f32 = 9.0;
/// Gameplay logic runs at a fixed 120 Hz.
pub const FIXED_HZ: f64 = 120.0;
/// Longest frame delta fed to the virtual clock, in seconds.
pub const MAX_FRAME_DELTA_SECS: f32 = 0.05;

/// Ordered phases of the fixed gameplay step.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameSet {
    Input,
    Movement,
    Spawn,
    Collision,
    Resolve,
    Cleanup,
}

/// Position of an entity in the 2D gameplay plane, plus last tick's position.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct PlanePos {
    pub curr: Vec2,
    pub prev: Vec2,
}

impl PlanePos {
    pub fn new(p: Vec2) -> Self {
        Self { curr: p, prev: p }
    }

    /// Teleports the position, keeping the previous position for interpolation.
    pub fn set(&mut self, p: Vec2) {
        self.prev = self.curr;
        self.curr = p;
    }
}

/// Depth offset from the gameplay plane (0.0 = in the plane).
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Depth(pub f32);

/// Marker for entities that live in the gameplay plane and can shoot, be hit or collide.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct InPlane;

/// Circle collider in the gameplay plane.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Collider {
    pub radius: f32,
}

/// Renders fixed-timestep positions smoothly by interpolating between ticks.
pub fn interpolate_transforms(
    time: Res<Time<Fixed>>,
    mut query: Query<(&PlanePos, &Depth, &mut Transform)>,
) {
    let fraction = time.overstep_fraction();
    for (pos, depth, mut transform) in &mut query {
        transform.translation = pos.prev.lerp(pos.curr, fraction).extend(depth.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plane_pos_set_shifts_prev() {
        let mut p = PlanePos::new(Vec2::X);
        p.set(Vec2::Y);
        assert_eq!((p.prev, p.curr), (Vec2::X, Vec2::Y));
    }

    #[test]
    fn plane_pos_new_starts_at_rest() {
        let p = PlanePos::new(Vec2::new(3.0, -4.0));
        assert_eq!(p.prev, p.curr);
    }
}

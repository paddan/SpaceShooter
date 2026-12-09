//! The war elephant's trunk laser.
//!
//! Every `interval` seconds the elephant raises its trunk at the ship and
//! tracks it with a thin red sight line, which locks for the last
//! [`SNIPE_LOCK`] of the aim. Then a wide laser burns along the locked line
//! for `beam` seconds, sweeping `sweep_deg` across it, and the trunk sinks
//! back. The trunk's pose follows the aim, so the beam always leaves from
//! its tip.

use std::f32::consts::PI;

use bevy::prelude::*;
use serde::Deserialize;

use crate::hunters::{SIGHT_LENGTH, SNIPE_LOCK};
use crate::render::laser::{LaserAim, SightPhase};

/// One phase's trunk laser: a shot every `interval` seconds, aimed for
/// `aim`, burning for `beam` while it sweeps `sweep_deg` across the aim.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct TrunkLaserDef {
    pub interval: f32,
    pub aim: f32,
    pub beam: f32,
    #[serde(default)]
    pub sweep_deg: f32,
}

/// The trunk's root relative to the elephant's centre, in the plane
/// (mirrors `TRUNK_ROOT` in `art/blender/build_war_elephant.py`).
pub const TRUNK_ROOT: Vec2 = Vec2::new(-2.55, 0.55);
/// The trunk at rest, from root to tip (`TRUNK_TIP - TRUNK_ROOT`).
pub const TRUNK_REST: Vec2 = Vec2::new(-0.55, -2.05);
/// How far the trunk can swing from rest: up towards the sky and back.
const TRUNK_SWING: (f32, f32) = (-2.7, 0.4);
/// How quickly the trunk follows its aim.
const TRUNK_TURN: f32 = 9.0;
/// Half the width of the trunk laser, for hitting the ship.
pub const TRUNK_BEAM_HALF_WIDTH: f32 = 0.38;

/// Where the trunk laser is in its cycle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrunkState {
    /// Trunk down, `left` seconds before the next aim.
    Resting { left: f32 },
    /// Tracking `target` until the last [`SNIPE_LOCK`], then locked.
    Aiming { since: f32, target: Vec2 },
    /// Burning along `dir`; `hit` once it has hurt the ship.
    Firing { since: f32, dir: Vec2, hit: bool },
}

/// The trunk laser's state, on the boss.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrunkLaser {
    pub state: TrunkState,
    /// The trunk's swing from rest, in radians (counter-clockwise).
    pub angle: f32,
}

impl Default for TrunkLaser {
    fn default() -> Self {
        Self {
            state: TrunkState::Resting { left: 2.5 },
            angle: 0.0,
        }
    }
}

/// The swing that points the trunk from its root at `target`, within reach.
pub fn trunk_swing(root: Vec2, target: Vec2) -> f32 {
    let wanted = (target - (root + TRUNK_ROOT)).to_angle();
    let mut delta = wanted - TRUNK_REST.to_angle();
    while delta > PI {
        delta -= 2.0 * PI;
    }
    while delta < -PI {
        delta += 2.0 * PI;
    }
    delta.clamp(TRUNK_SWING.0, TRUNK_SWING.1)
}

impl TrunkLaser {
    /// The trunk tip, where the beam leaves from, for a boss at `root`.
    pub fn muzzle(&self, root: Vec2) -> Vec2 {
        root + TRUNK_ROOT + Vec2::from_angle(self.angle).rotate(TRUNK_REST)
    }

    /// The beam's start, direction and look while aiming or firing.
    pub fn beam(&self, root: Vec2, def: Option<&TrunkLaserDef>) -> Option<(Vec2, Vec2, SightPhase)> {
        let from = self.muzzle(root);
        match self.state {
            TrunkState::Resting { .. } => None,
            TrunkState::Aiming { since, target } => {
                let locked = def.is_some_and(|def| since >= def.aim - SNIPE_LOCK);
                let phase = if locked { SightPhase::Locked } else { SightPhase::Tracking };
                Some((from, (target - from).normalize_or(Vec2::NEG_X), phase))
            }
            TrunkState::Firing { since, dir, .. } => {
                let sweep = def.map_or(0.0, |def| def.sweep_deg.to_radians() * (since / def.beam.max(1e-3) - 0.5));
                Some((from, Vec2::from_angle(sweep).rotate(dir), SightPhase::Firing))
            }
        }
    }

    /// Steps the cycle by `dt` for a boss at `root`. With no `def`, or when
    /// the boss cannot shoot (`ready` false), the trunk rests. Returns true
    /// as the beam starts.
    pub fn step(&mut self, dt: f32, def: Option<&TrunkLaserDef>, ready: bool, root: Vec2, ship: Option<Vec2>) -> bool {
        let Some(def) = def.filter(|_| ready) else {
            if !matches!(self.state, TrunkState::Resting { .. }) {
                self.state = TrunkState::Resting { left: def.map_or(2.0, |d| d.interval * 0.5) };
            }
            self.ease(0.0, dt);
            return false;
        };
        let mut started = false;
        self.state = match self.state {
            TrunkState::Resting { left } if left - dt <= 0.0 => TrunkState::Aiming {
                since: 0.0,
                target: ship.unwrap_or(root + Vec2::new(-12.0, 2.0)),
            },
            TrunkState::Resting { left } => TrunkState::Resting { left: left - dt },
            TrunkState::Aiming { since, target } => {
                let since = since + dt;
                if since >= def.aim {
                    started = true;
                    let from = self.muzzle(root);
                    TrunkState::Firing { since: 0.0, dir: (target - from).normalize_or(Vec2::NEG_X), hit: false }
                } else if since < def.aim - SNIPE_LOCK {
                    TrunkState::Aiming { since, target: ship.unwrap_or(target) }
                } else {
                    TrunkState::Aiming { since, target }
                }
            }
            TrunkState::Firing { since, .. } if since + dt >= def.beam => TrunkState::Resting { left: def.interval },
            TrunkState::Firing { since, dir, hit } => TrunkState::Firing { since: since + dt, dir, hit },
        };
        let wanted = match self.state {
            TrunkState::Resting { .. } => 0.0,
            TrunkState::Aiming { target, .. } => trunk_swing(root, target),
            // Held where it locked: the beam leaves from a still trunk.
            TrunkState::Firing { .. } => self.angle,
        };
        self.ease(wanted, dt);
        started
    }

    fn ease(&mut self, wanted: f32, dt: f32) {
        self.angle += (wanted - self.angle) * (1.0 - (-TRUNK_TURN * dt).exp());
    }
}

/// The laser drawn from the trunk tip, under the boss.
#[derive(Component, Debug, Clone, Copy)]
pub struct TrunkBeam(pub Entity);

/// What the trunk laser of a boss at `root` should show, relative to it.
pub fn trunk_aim(beam: Option<(Vec2, Vec2, SightPhase)>, root: Vec2) -> Option<LaserAim> {
    beam.map(|(from, dir, phase)| LaserAim {
        from: from - root,
        dir,
        phase,
        half_width: TRUNK_BEAM_HALF_WIDTH,
        length: SIGHT_LENGTH,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEF: TrunkLaserDef = TrunkLaserDef { interval: 2.0, aim: 1.0, beam: 0.5, sweep_deg: 30.0 };

    #[test]
    fn the_rest_pose_matches_the_model() {
        let laser = TrunkLaser::default();
        let tip = laser.muzzle(Vec2::ZERO);
        assert!(tip.distance(Vec2::new(-3.1, -1.5)) < 1e-4, "{tip}");
    }

    #[test]
    fn the_trunk_swings_up_to_aim_and_the_tip_points_at_the_ship() {
        let root = Vec2::new(8.0, -2.8);
        let ship = Vec2::new(-6.0, 3.0);
        let swing = trunk_swing(root, ship);
        assert!(swing < -1.0, "raised: {swing}");
        let laser = TrunkLaser { angle: swing, ..default() };
        let along = (laser.muzzle(root) - (root + TRUNK_ROOT)).normalize();
        assert!(along.dot((ship - (root + TRUNK_ROOT)).normalize()) > 0.999);
    }

    #[test]
    fn the_laser_rests_aims_locks_fires_and_sweeps() {
        let root = Vec2::new(8.0, -2.8);
        let mut laser = TrunkLaser { state: TrunkState::Resting { left: 0.2 }, angle: 0.0 };
        let mut ship = Vec2::new(-6.0, 0.0);
        let mut phases = Vec::new();
        let mut starts = 0;
        let mut fired = Vec::new();
        for _ in 0..240 {
            starts += usize::from(laser.step(1.0 / 60.0, Some(&DEF), true, root, Some(ship)));
            if let Some((_, dir, phase)) = laser.beam(root, Some(&DEF)) {
                if phases.last() != Some(&phase) {
                    phases.push(phase);
                }
                if phase == SightPhase::Firing {
                    fired.push(dir);
                }
            }
            ship.y += 0.02;
        }
        assert_eq!(&phases[..3], &[SightPhase::Tracking, SightPhase::Locked, SightPhase::Firing]);
        assert!(starts >= 1);
        let turned = fired.first().unwrap().angle_to(*fired.last().unwrap()).abs();
        assert!(turned > 0.3, "sweeps: {turned}");
    }

    #[test]
    fn the_trunk_rests_when_the_boss_cannot_shoot() {
        let root = Vec2::new(8.0, -2.8);
        let mut laser = TrunkLaser { state: TrunkState::Aiming { since: 0.5, target: Vec2::ZERO }, angle: -1.5 };
        for _ in 0..120 {
            assert!(!laser.step(1.0 / 60.0, Some(&DEF), false, root, Some(Vec2::ZERO)));
        }
        assert!(matches!(laser.state, TrunkState::Resting { .. }));
        assert!(laser.angle.abs() < 0.01);
        assert!(laser.beam(root, Some(&DEF)).is_none());
    }
}

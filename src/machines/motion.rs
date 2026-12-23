//! How the pieces of a machine move. Every pose is a function of time, so
//! nothing drifts, and everything stops when the game is paused.

use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motion {
    Still,
    /// Exhaust that shivers along x.
    Flame,
    /// Turns around z, in radians per second.
    Spin(f32),
    /// Spins like `Spin` while its plane sways up to `tilt` radians.
    Gyro { rate: f32, tilt: f32 },
    /// Turns around y, in radians per second.
    Turn(f32),
    /// Rocks around z.
    Swing { amp: f32, rate: f32 },
    /// Looks from side to side around y.
    Scan { amp: f32, rate: f32 },
    /// Kicks back along x and creeps forward again.
    Recoil { travel: f32, period: f32 },
    /// Travels back and forth.
    Shuttle { travel: Vec3, rate: f32 },
    /// Moves on along x and starts over after `length`. `at` is where on the
    /// belt the piece begins, from 0 to 1.
    Belt { length: f32, speed: f32, at: f32 },
    /// Slams down and lifts slowly.
    Press { drop: f32, period: f32, at: f32 },
}

/// A piece on the move, with the pose it rests in.
#[derive(Component)]
pub struct Moving {
    pub motion: Motion,
    pub rest: Transform,
    /// Keeps equal machines out of step.
    pub seed: f32,
}

pub fn pose(motion: Motion, rest: Transform, seed: f32, t: f32) -> Transform {
    let mut at = rest;
    match motion {
        Motion::Still => {}
        Motion::Flame => {
            let shiver = 0.86 + 0.09 * (t * 61. + seed * 5.).sin() + 0.09 * (t * 37. + seed * 3.).sin();
            at.scale *= Vec3::new(shiver, 0.94 + 0.06 * (t * 47. + seed).sin(), 1.);
        }
        Motion::Gyro { rate, tilt } => {
            let sway = t * 1.4 + seed;
            at.rotation *= Quat::from_rotation_y(tilt * sway.sin())
                * Quat::from_rotation_x(tilt * (sway * 0.8).cos())
                * Quat::from_rotation_z((t * rate + seed) % std::f32::consts::TAU);
        }
        Motion::Spin(rate) => at.rotation *= Quat::from_rotation_z((t * rate + seed) % std::f32::consts::TAU),
        Motion::Turn(rate) => at.rotation *= Quat::from_rotation_y((t * rate + seed) % std::f32::consts::TAU),
        Motion::Swing { amp, rate } => at.rotation *= Quat::from_rotation_z(amp * (t * rate + seed).sin()),
        Motion::Scan { amp, rate } => at.rotation *= Quat::from_rotation_y(amp * (t * rate + seed).sin()),
        Motion::Recoil { travel, period } => {
            let k = ((t + seed) / period).fract();
            at.translation.x += travel * (1. - k).powi(3) * (k * 12.).min(1.);
        }
        Motion::Shuttle { travel, rate } => {
            // Eases in and out, and rests a moment at each end.
            let k = ((t * rate + seed).sin() * 1.35).clamp(-1., 1.);
            at.translation += travel * k;
        }
        Motion::Belt { length, speed, at: start } => {
            at.translation.x += length * ((start + t * speed / length).rem_euclid(1.) - 0.5);
        }
        Motion::Press { drop, period, at: start } => {
            let k = (t / period + start).fract();
            let down = if k < 0.12 { (k / 0.12).powi(2) } else { (1. - (k - 0.12) / 0.6).max(0.) };
            at.translation.y -= drop * down;
        }
    }
    at
}

pub fn animate(time: Res<Time>, mut moving: Query<(&Moving, &ViewVisibility, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (piece, seen, mut transform) in &mut moving {
        if seen.get() {
            *transform = pose(piece.motion, piece.rest, piece.seed, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Motion; 11] = [
        Motion::Still,
        Motion::Flame,
        Motion::Spin(2.),
        Motion::Gyro { rate: 3., tilt: 0.5 },
        Motion::Turn(-1.),
        Motion::Swing { amp: 0.2, rate: 1. },
        Motion::Scan { amp: 0.6, rate: 0.4 },
        Motion::Recoil { travel: 0.1, period: 1.3 },
        Motion::Shuttle { travel: Vec3::X, rate: 0.5 },
        Motion::Belt { length: 10., speed: 1., at: 0.3 },
        Motion::Press { drop: 1., period: 2., at: 0. },
    ];

    #[test]
    fn poses_depend_on_time_alone_and_stay_bounded() {
        let rest = Transform::from_xyz(1., 2., 3.);
        for motion in ALL {
            for i in 0..2000 {
                let t = i as f32 * 0.37;
                let a = pose(motion, rest, 0.4, t);
                assert_eq!(a, pose(motion, rest, 0.4, t));
                assert!(a.is_finite(), "{motion:?} at {t}");
                assert!(a.translation.distance(rest.translation) <= 5.01, "{motion:?} wanders off");
                assert!(a.scale.min_element() > 0.5 && a.scale.max_element() < 1.5);
            }
        }
    }

    #[test]
    fn a_press_only_moves_down_from_its_rest() {
        let press = Motion::Press { drop: 1., period: 2., at: 0. };
        let depths: Vec<f32> =
            (0..500).map(|i| pose(press, Transform::IDENTITY, 0., i as f32 * 0.01).translation.y).collect();
        assert!(depths.iter().all(|y| (-1.001..=0.).contains(y)));
        assert!(depths.iter().any(|y| *y < -0.9), "it never comes down");
    }
}

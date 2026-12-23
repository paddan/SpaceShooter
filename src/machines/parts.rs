//! What the landscapes are built of: the colours of the planet and pieces that
//! turn up everywhere on it.
//!
//! Colour carries meaning. Pale stone is the lost civilisation, black walls
//! with cold white and cyan lines belong to the AI, and green is poison. Red
//! is left to the enemies.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::hull::{Hull, Tone, blink, glow, paint};
use super::landscape::chance;

pub const SANDSTONE: Tone = paint(0.62, 0.54, 0.43);
pub const SHADE: Tone = paint(0.40, 0.35, 0.29);
pub const WALL: Tone = paint(0.085, 0.095, 0.110);
pub const PANEL: Tone = paint(0.170, 0.185, 0.205);
pub const CYAN: Tone = glow(0.18, 2.5, 3.3);
pub const WHITE: Tone = glow(3.2, 3.9, 4.5);
pub const POISON: Tone = glow(0.22, 1.0, 0.16);

/// A worn column from the ground up, with a base and drums.
pub fn column(h: &mut Hull, height: f32, r: f32) {
    h.plate([0., 0.12, 0.], [r * 1.5, 0.14, r * 1.5], 0.03, SHADE);
    let drums = (height / 0.8).ceil();
    for i in 0..drums as usize {
        let (a, b) = (0.26 + i as f32 / drums * height, 0.24 + (i + 1) as f32 / drums * height);
        h.tube([0., a, 0.], [0., b - 0.03, 0.], r * (1. - 0.03 * i as f32), r * (0.97 - 0.03 * i as f32), 12, SANDSTONE);
    }
}

/// A colossal raised hand with six fingers, carved bone by bone.
pub fn hand(h: &mut Hull) {
    let wrist = Vec2::new(0., -0.6);
    h.tube([0., -3., 0.], wrist.extend(0.), 1.05, 0.92, 14, SANDSTONE);
    for i in 0..6 {
        let k = i as f32 - 2.5;
        let thumb = i == 0 || i == 5;
        // The outer two are thumbs, one on each side.
        let knuckle = if thumb { Vec2::new(k * 0.72, 1.5) } else { Vec2::new(k * 0.66, 3.3 - 0.16 * k * k) };
        let start = wrist + Vec2::new(k * 0.26, 0.);
        let depth = 0.16 - 0.05 * k * k;
        h.tube(start.extend(0.), knuckle.extend(depth), 0.5, 0.4, 12, SANDSTONE);
        let mut a = (knuckle - start).to_angle() - if thumb { k * 0.1 } else { 0. };
        let mut from = knuckle.extend(depth);
        for j in 0..3 {
            // Two fingertips broke off long ago.
            if j == 2 && (i == 1 || i == 4) {
                break;
            }
            let length = [1.75, 1.3, 1.0][j] * if thumb { 0.72 } else { 1. - 0.05 * k.abs() };
            // The fingers close a little, towards the light they reach for.
            let bend = 0.25 + 0.3 * j as f32;
            let step = (Vec2::from_angle(a) * length * bend.cos()).extend(length * bend.sin());
            let r = [0.34, 0.29, 0.24][j];
            h.tube(from - step * 0.05, from + step, r, r * 0.84, 12, SANDSTONE);
            h.tube(from - step.normalize() * 0.12, from + step.normalize() * 0.14, r * 1.07, r * 1.07, 12, SANDSTONE);
            from += step;
            a += 0.06 * k.signum();
        }
    }
}

/// A robed figure about nine units tall, hands folded. Wind and war took the
/// head of some.
pub fn guardian(h: &mut Hull, whole: bool) {
    // Folds of the robe, deepest at the hem.
    for i in 0..9 {
        let a = PI * (i as f32 + 0.5) / 9.;
        let (c, s) = (a.cos(), a.sin());
        h.tube([c * 1.35, -0.2, s * 1.05], [c * 0.82, 5.8, s * 0.6], 0.36, 0.22, 10, SANDSTONE);
    }
    h.prism(&[(-1.3, -0.2), (-0.92, 5.4), (0.92, 5.4), (1.3, -0.2)], 0.6, 0.1, 0.14, SANDSTONE);
    // Mantle over the shoulders.
    h.prism(&[(-1.02, 4.4), (-1.42, 5.7), (-0.78, 6.7), (0.78, 6.7), (1.42, 5.7), (1.02, 4.4), (0., 3.7)], 0.98, 0.34, 0.5, SANDSTONE);
    for s in [-1., 1.] {
        h.tube([s * 1.22, 5.5, 0.35], [s * 0.86, 4., 1.02], 0.3, 0.25, 10, SANDSTONE);
        h.tube([s * 0.86, 4., 1.02], [s * 0.08, 4.35, 1.3], 0.24, 0.15, 10, SANDSTONE);
    }
    if whole {
        h.tube([0., 6.5, 0.], [0., 7.2, 0.05], 0.36, 0.32, 10, SANDSTONE);
        h.prism(&[(-0.44, 7.), (-0.66, 7.9), (-0.52, 8.8), (0., 9.4), (0.52, 8.8), (0.66, 7.9), (0.44, 7.)], 0.6, 0.2, 0.34, SANDSTONE);
        // A hood with nothing left inside it.
        h.prism(&[(-0.25, 7.25), (-0.36, 7.9), (0., 8.75), (0.36, 7.9), (0.25, 7.25)], 0.64, 0.05, 0.05, paint(0.05, 0.045, 0.04));
    } else {
        h.tube([0., 6.5, 0.], [0.1, 6.95, 0.05], 0.36, 0.2, 7, SHADE);
    }
}

/// A cable strung through points at depth `z`, sagging between them.
pub fn cable(h: &mut Hull, points: &[(f32, f32)], z: f32, r: f32) {
    for pair in points.windows(2) {
        let [a, b] = [pair[0], pair[1]].map(|(x, y)| Vec3::new(x, y, z));
        let sag = a.distance(b) * 0.13;
        let at = |i: usize| {
            let t = i as f32 / 6.;
            a.lerp(b, t) - Vec3::Y * sag * 4. * t * (1. - t)
        };
        for i in 0..6 {
            h.tube(at(i), at(i + 1), r, r, 6, WALL);
        }
    }
}

/// Status lights in columns and rows from `at`. Many are dark and some blink.
pub fn lights(h: &mut Hull, at: (f32, f32), count: (usize, usize), step: (f32, f32), z: f32, salt: u32, tone: Tone) {
    // Fine rows that read as rack upon rack rather than as windows.
    let rise = step.1 / 3.;
    for i in 0..count.0 {
        // Whole racks idle together.
        let busy = 0.25 + 0.6 * chance(i as i64, salt + 2);
        for j in 0..count.1 * 3 {
            let slot = (i * 197 + j) as i64;
            let r = chance(slot, salt);
            if r > busy {
                continue;
            }
            let light = if r < 0.07 { blink(tone, r * 14.) } else { tone };
            let dim = 0.12 + 0.6 * chance(slot, salt + 1).powi(3);
            let light = [light[0] * dim, light[1] * dim, light[2] * dim, light[3]];
            let wide = step.0 * (0.12 + 0.28 * chance(slot, salt + 3));
            h.lamp([at.0 + i as f32 * step.0 - step.0 * 0.4 + wide, at.1 + j as f32 * rise, z], (wide, rise * 0.13), light);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_light_is_left_to_the_enemies() {
        for light in [CYAN, WHITE, POISON] {
            assert!(light[0] < light[1], "{light:?} could be taken for a sensor");
        }
    }
}

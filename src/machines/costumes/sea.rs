//! Open Sea and The Undertow: the fleet nobody steers, the drowned city and
//! the two minds under the water.

use super::*;
use crate::machines::hull::{Tone, blink, paint};
use crate::machines::landscape::chance;
use crate::machines::parts::{CYAN, PANEL, SANDSTONE, SHADE, WALL, WHITE, column, lights};

/// A link of the serpent's body, about one unit across, with its tail end
/// towards +x.
pub fn link(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        body(h, &[(-1.0, 0.36), (-0.66, 0.82), (0.5, 0.74), (0.96, 0.3), (0.7, 0.), (0.96, -0.3), (0.5, -0.74), (-0.66, -0.82), (-1.0, -0.36), (-0.72, 0.)], 0.62, BLACK);
        h.prism(&[(-0.4, 0.66), (0.24, 1.36), (0.7, 1.42), (0.46, 0.6)], 0.12, 0.05, 0.07, SLATE);
        h.prism(&[(-0.4, -0.66), (0.16, -1.1), (0.52, -1.12), (0.46, -0.6)], 0.12, 0.05, 0.07, SLATE);
        slit(h, (-0.5, 0.36), (0.5, 0.34), 0.6, 0.036, RED);
        slit(h, (-0.5, -0.36), (0.5, -0.34), 0.6, 0.036, RED);
    });
}

/// Half of the Leviathan's hull. The lower half is this one turned over.
pub fn leviathan_shell(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-3.3, -0.2), (-2.5, 0.62), (-1., 1.36), (1.2, 1.44), (2.6, 0.72), (3., -0.2), (2.2, -0.86), (1.2, -0.52), (0., -0.7), (-1.2, -0.52), (-2.3, -0.8)], 0.5, 0.2, 0.32, BLACK);
        for i in 0..5 {
            let x = -2. + i as f32 * 0.92;
            let top = 1.04 - (x - 0.1).abs() * 0.24;
            h.with(Transform::from_xyz(0., 0., 0.44), |h| {
                h.prism(&[(x - 0.36, 0.), (x - 0.2, top), (x + 0.3, top), (x + 0.38, 0.)], 0.13, 0.06, 0.09, SLATE);
            });
            slit(h, (x + 0.02, 0.16), (x + 0.04, top - 0.2), 0.575, 0.03, RED);
        }
        // What it closes on you with.
        for i in 0..7 {
            let x = -2.1 + i as f32 * 0.68;
            h.prism(&[(x - 0.16, -0.5), (x + 0.16, -0.5), (x + 0.04, -1.02)], 0.18, 0.03, 0.07, STEEL);
        }
        slit(h, (-2.9, -0.18), (2.6, -0.18), 0.5, 0.034, RED);
    });
}

pub fn leviathan_heart(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -0.7], [0., 0., 0.5], 1.7, 1.42, 10, BLACK);
        h.with(Transform::from_xyz(0., 0., 0.52), |h| {
            h.ring(1.2, 0.05, 0.03, 0., TAU, RED);
            h.ring(0.84, 0.13, 0.05, 0., TAU, HOT);
        });
        around(h, 5, |h, _| {
            h.plate([1.02, 0., 0.56], [0.3, 0.08, 0.06], 0.02, SLATE);
        });
        h.tube([0., 0., 0.4], [0., 0., 0.92], 0.5, 0.3, 10, SLATE);
        h.plate([0., 0., 0.94], [0.22, 0.22, 0.03], 0., HOT);
    });
}

/// One of the seven limbs that trail behind it, 4.3 units along +x.
pub fn limb(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        for i in 0..6 {
            let k = i as f32;
            let (x, y, w) = (k * 0.74, 0.3 * (k * 0.95).sin(), 0.46 - 0.058 * k);
            h.with(Transform::from_xyz(x, y, 0.).with_rotation(Quat::from_rotation_z(0.28 * (k * 0.95).cos())), |h| {
                h.prism(&[(-0.42, 0.), (-0.26, w), (0.34, w * 0.8), (0.5, 0.), (0.34, -w * 0.8), (-0.26, -w)], w * 0.8, w * 0.26, w * 0.4, if i % 2 == 0 { BLACK } else { SLATE });
                slit(h, (-0.2, 0.), (0.28, 0.), w * 0.81, 0.028, RED);
            });
        }
        h.prism(&[(4., 0.1), (4.2, 0.3), (5., -0.16), (4.3, -0.16)], 0.08, 0.03, 0.05, STEEL);
    });
}

/// Where the sea is about to rise: a mark that grows as it comes.
pub fn surge(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        for (x, top) in [(0.1, 0.44), (0.7, 0.9), (1.3, 0.44)] {
            h.prism(&[(x - 0.05, 0.), (x, top), (x + 0.05, 0.)], 0.03, 0., 0., HOT);
        }
        h.plate([0.7, 0., 0.], [0.86, 0.02, 0.03], 0., RED);
    });
}

/// A destroyer that has patrolled since the last order it was given.
pub fn warship(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.prism(&[(-6.4, 0.5), (-4.6, -1.2), (4.8, -1.2), (5.6, 0.36), (-3., 0.24)], 1.1, 0.2, 0.3, WALL);
        h.prism(&[(-1.6, 0.3), (-0.8, 2.2), (0.6, 2.8), (1.4, 2.6), (2.4, 0.3)], 0.8, 0.14, 0.2, PANEL);
        h.prism(&[(0.2, 2.6), (0.5, 4.6), (0.8, 4.6), (1.1, 2.5)], 0.24, 0.04, 0.06, WALL);
        h.prism(&[(3., 0.3), (3.2, 1.2), (4.6, 1.2), (4.9, 0.3)], 0.7, 0.1, 0.16, PANEL);
        h.prism(&[(-3.7, 0.3), (-3.4, 0.86), (-2.5, 0.86), (-2.2, 0.3)], 0.5, 0.08, 0.12, PANEL);
        h.tube([-3.4, 0.62, 0.], [-5., 0.9, 0.], 0.09, 0.07, 8, WALL);
        h.lamp([0., -0.2, 1.11], (4., 0.03), WHITE.map(|c| c * 0.6));
        h.lamp([0.2, 1.6, 0.81], (0.7, 0.05), CYAN);
        h.lamp([0.65, 4.5, 0.25], (0.07, 0.07), blink(WHITE, 0.4));
    });
}

/// A tide gauge the size of a tower: 6 units of it above the water.
pub fn beacon(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.tube([0., -1.4, 0.], [0., 0.5, 0.], 2., 1.6, 12, WALL);
        h.prism(&[(-0.8, 0.4), (-0.3, 5.4), (0.3, 5.4), (0.8, 0.4)], 0.5, 0.1, 0.16, PANEL);
        h.prism(&[(-1.5, 5.), (-1.2, 5.6), (1.2, 5.6), (1.5, 5.)], 1., 0.1, 0.16, WALL);
        h.lamp([0., 2.7, 0.51], (0.04, 1.8), CYAN);
        h.lamp([0., 5.3, 1.01], (0.9, 0.06), WHITE);
    });
    p.add(Stuff::Beam, |h| {
        h.beam(Vec3::new(0., 5.8, 0.), Vec3::new(-7., 7.4, 0.), 0.12, 1.4, [0.5, 0.66, 0.78, 1.], 0.4, 0.);
    });
}

const SLIME: Tone = paint(0.13, 0.20, 0.17);

/// Things on the pavement of the drowned city. They are squeezed to between
/// 0.4 and 0.8 of this height.
pub fn garden_a(p: &mut Piece) {
    // A server rack somebody lowered between the columns.
    p.add(Stuff::Rock, |h| {
        for (x, top) in [(-2.3, 5.2), (2.1, 3.4)] {
            h.with(Transform::from_xyz(x, -0.2, 0.2).with_scale(Vec3::new(1., 1.4, 1.)), |h| column(h, top / 1.4, 0.36));
        }
        h.plate([0., -0.3, 0.], [3.2, 0.5, 1.8], 0.1, SHADE);
    });
    p.add(Stuff::Works, |h| {
        for i in 0..4 {
            let x = i as f32 * 0.66 - 0.98;
            h.plate([x, 1.7, 0.], [0.27, 1.7, 0.6], 0.05, WALL);
            lights(h, (x - 0.16, 0.5), (3, 9), (0.16, 0.3), 0.605, 1000 + i as u32, CYAN);
        }
    });
}

pub fn garden_b(p: &mut Piece) {
    // Weed has found the heat exchangers.
    p.add(Stuff::Works, |h| {
        h.prism(&[(-2.5, -0.6), (-2.3, 1.), (2.3, 1.), (2.5, -0.6)], 1.1, 0.14, 0.2, WALL);
        for i in 0..6 {
            h.plate([i as f32 * 0.74 - 1.85, 1.5, 0.], [0.07, 0.9, 0.9], 0.02, PANEL);
        }
        h.lamp([0., 0.3, 1.11], (2., 0.05), CYAN);
    });
    for i in 0..7 {
        let x = i as f32 * 0.86 - 2.6 + 0.4 * chance(i, 1010);
        let tall = 2.6 + 2.6 * chance(i, 1011);
        p.moving(Stuff::Rock, [x, -0.2, 1.3 - 0.3 * (i % 3) as f32], Motion::Swing { amp: 0.11, rate: 0.7 + 0.2 * chance(i, 1012) }, |h| {
            h.prism(&[(-0.09, 0.), (-0.2, tall * 0.4), (0.02, tall), (0.12, tall * 0.5), (0.09, 0.)], 0.03, 0.02, 0.02, SLIME);
        });
    }
}

pub fn garden_c(p: &mut Piece) {
    // A façade, and the main that was laid through its doorway.
    p.add(Stuff::Stone, |h| {
        h.plate([-1.9, 1.7, 0.], [0.6, 2., 0.6], 0.08, SANDSTONE);
        h.plate([1.7, 1.2, 0.], [0.6, 1.5, 0.6], 0.08, SANDSTONE);
        h.plate([-0.5, 3.9, 0.], [2.1, 0.34, 0.66], 0.08, SHADE);
        h.plate([2.9, 0.1, 0.7], [0.6, 0.42, 0.5], 0.1, SHADE);
    });
    p.add(Stuff::Works, |h| {
        h.tube([-3., 0.6, 0.9], [3., 0.6, 0.9], 0.42, 0.42, 14, PANEL);
        for x in [-2.2, 0., 2.2] {
            h.tube([x - 0.14, 0.6, 0.9], [x + 0.14, 0.6, 0.9], 0.54, 0.54, 14, WALL);
        }
        h.lamp([1.1, 0.6, 1.33], (0.7, 0.05), CYAN);
    });
}

/// Towers of the drowned city, half a unit wide for each unit of height they
/// are stretched to.
fn drowned(p: &mut Piece, kind: usize) {
    p.add(Stuff::Stone, |h| match kind {
        0 => {
            h.prism(&[(-1.7, -0.6), (-1.6, 4.6), (-0.6, 5.), (0.1, 4.3), (0.8, 4.5), (1.5, 3.4), (1.7, -0.6)], 1.2, 0.1, 0.14, SHADE);
        }
        1 => {
            h.plate([-1., 1.8, 0.], [0.9, 2.4, 1.], 0.08, SANDSTONE);
            h.plate([1.2, 1.1, 0.2], [0.8, 1.7, 0.9], 0.08, SHADE);
        }
        _ => {
            h.tube([0., -0.6, 0.], [0., 3.6, 0.], 1.5, 1.2, 12, SHADE);
            h.tube([0., 3.6, 0.], [0., 4.6, 0.], 1.4, 0.2, 12, SANDSTONE);
        }
    });
    p.add(Stuff::Works, |h| {
        lights(h, (-1.2, 0.4), (6, 12), (0.42, 0.3), [1.21, 1.11, 1.51][kind], 1020 + kind as u32, CYAN.map(|c| c * 0.8));
        h.prism(&[(1.5, -0.6), (1.6, 2.6), (2., 2.8), (2.1, -0.6)], 0.8, 0.08, 0.12, WALL);
        h.lamp([1.8, 1.2, 0.81], (0.05, 0.9), WHITE);
    });
}

pub fn drowned_a(p: &mut Piece) {
    drowned(p, 0);
}

pub fn drowned_b(p: &mut Piece) {
    drowned(p, 1);
}

pub fn drowned_c(p: &mut Piece) {
    drowned(p, 2);
}

/// Warm water rising from the servers.
pub fn bubbles(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        for i in 0..7 {
            let r = 0.025 + 0.05 * chance(i, 1030);
            let at = Vec3::new(chance(i, 1031) - 0.5, i as f32 * 0.4 - 1.2, 0.4 * chance(i, 1032));
            h.with(Transform::from_translation(at), |h| {
                h.ring(r, 0.012, 0.012, 0., TAU, paint(0.42, 0.62, 0.66));
            });
        }
    });
}

pub fn shoal(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        for i in 0..34 {
            let at = Vec3::new(9. * (chance(i, 1040) - 0.5), 3.4 * (chance(i, 1041) - 0.5) * (0.4 + chance(i, 1042)), 3. * chance(i, 1043));
            h.with(Transform::from_translation(at), |h| {
                h.prism(&[(-0.4, 0.), (-0.12, 0.1), (0.24, 0.03), (0.44, 0.12), (0.4, 0.), (0.44, -0.12), (0.24, -0.03), (-0.12, -0.1)], 0.05, 0.03, 0.04, paint(0.24, 0.34, 0.37));
            });
        }
    });
}

/// The Archivist's drum: every life it was told to remember, on edge.
pub fn archive(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -0.5], [0., 0., 0.1], 3.1, 2.9, 24, BLACK);
        h.ring(3.3, 0.22, 0.44, 0., TAU, SLATE);
        h.with(Transform::from_xyz(0., 0., 0.45), |h| {
            h.ring(3.3, 0.03, 0.02, 0., TAU, RED);
        });
        around(h, 32, |h, i| {
            let long = chance(i as i64, 1050);
            h.plate([2.36 + 0.2 * long, 0., 0.3], [0.5 - 0.16 * long, 0.05, 0.3], 0.02, if i % 4 == 0 { STEEL } else { SLATE });
            if i % 4 == 2 {
                h.plate([2.36, 0., 0.61], [0.3, 0.018, 0.02], 0., RED);
            }
        });
        around(h, 8, |h, _| {
            h.prism(&[(3.4, -0.3), (3.86, -0.1), (4.1, 0.36), (3.4, 0.3)], 0.24, 0.08, 0.12, BLACK);
        });
        h.with(Transform::from_xyz(0., 0., 0.1), |h| {
            h.ring(1.62, 0.08, 0.12, 0., TAU, STEEL);
        });
    });
}

/// Its lens, 1.4 across, seen only while the lids are open.
pub fn pearl(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -0.5], [0., 0., 0.4], 1.4, 1.2, 14, BLACK);
        h.with(Transform::from_xyz(0., 0., 0.42), |h| {
            h.ring(1.02, 0.05, 0.03, 0., TAU, RED);
            h.ring(0.62, 0.2, 0.05, 0., TAU, HOT);
        });
        h.tube([0., 0., 0.4], [0., 0., 0.7], 0.3, 0.16, 8, BLACK);
    });
}

/// One lid over the lens. The lower one is this one turned over.
pub fn lid(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-1.72, -0.06), (-1.5, 0.7), (-0.7, 1.46), (0.7, 1.46), (1.5, 0.7), (1.72, -0.06)], 0.32, 0.2, 0.26, BLACK);
        for k in [-1., 0., 1.] {
            h.with(Transform::from_xyz(k * 0.86, 0., 0.3), |h| {
                h.prism(&[(-0.34, 0.1), (-0.2, 1. - 0.24 * k * k), (0.2, 1. - 0.24 * k * k), (0.34, 0.1)], 0.09, 0.05, 0.07, SLATE);
            });
        }
        slit(h, (-1.5, 0.), (1.5, 0.), 0.32, 0.034, RED);
    });
}

/// One of its seven readers, reaching 4.9 units along −x.
pub fn reader(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        for i in 0..6 {
            let k = i as f32;
            let (x, y, w) = (-k * 0.82, 0.34 * (k * 0.95).sin(), 0.36 - 0.044 * k);
            h.with(Transform::from_xyz(x, y, 0.).with_rotation(Quat::from_rotation_z(-0.3 * (k * 0.95).cos())), |h| {
                h.prism(&[(0.46, 0.), (0.3, w), (-0.36, w * 0.8), (-0.5, 0.), (-0.36, -w * 0.8), (0.3, -w)], w * 0.8, w * 0.26, w * 0.4, if i % 2 == 0 { BLACK } else { SLATE });
                slit(h, (-0.26, 0.), (0.2, 0.), w * 0.81, 0.024, RED);
            });
        }
        for s in [-1., 1.] {
            h.prism(&[(-4.4, 0.), (-4.6, s * 0.24), (-5.2, s * 0.06)], 0.07, 0.02, 0.04, STEEL);
        }
        h.plate([-4.5, 0., 0.], [0.08, 0.08, 0.1], 0.02, HOT);
    });
}

/// A point on the path it has read from you.
pub fn mark(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.with(Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)), |h| {
            h.plate(Vec3::ZERO, [0.06, 0.06, 0.03], 0., HOT);
        });
    });
}

/// You, as it remembers you. Touching it hurts.
pub fn echo(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        around(h, 6, |h, _| {
            h.ring(0.68, 0.022, 0.03, 0.1, 0.8, HOT);
        });
        h.prism(&[(0.52, 0.), (-0.1, 0.1), (-0.44, 0.36), (-0.28, 0.), (-0.44, -0.36), (-0.1, -0.1)], 0.05, 0.02, 0.03, RED);
    });
}

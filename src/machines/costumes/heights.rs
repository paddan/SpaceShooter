//! Crown of Ash, Escape Velocity and Moon Attack: the works in the crater,
//! the lock on the sky and the mind inside the moon.

use super::*;
use crate::machines::hull::{Hull, Tone, glow, paint};
use crate::machines::landscape::chance;
use crate::machines::parts::{CYAN, PANEL, SANDSTONE, SHADE, WALL, WHITE};

const BASALT: Tone = paint(0.095, 0.082, 0.082);
const DUST: Tone = paint(0.30, 0.30, 0.32);

/// A stand of basalt, shrunk to a third up close and stretched far off.
fn basalt(h: &mut Hull, salt: u32) {
    for i in 0..7 {
        let x = i as f32 * 0.8 - 2.4 + 0.3 * chance(i, salt);
        let top = (1.5 + 3.6 * chance(i, salt + 1)) * (1. - 0.09 * (i as f32 - 3.).abs());
        let z = 0.9 * (chance(i, salt + 2) - 0.5);
        h.with(Transform::from_xyz(x, 0., z), |h| {
            h.tube([0., -0.8, 0.], [0., top, 0.], 0.52, 0.46, 6, BASALT);
            h.tube([0., top, 0.], [0., top + 0.16, 0.], 0.46, 0.3, 6, BASALT);
        });
    }
}

pub fn pillar_a(p: &mut Piece) {
    p.add(Stuff::Rock, |h| basalt(h, 1600));
    p.add(Stuff::Works, |h| {
        h.tube([-3.4, 0.5, 1.2], [3.4, 0.5, 1.2], 0.22, 0.22, 10, PANEL);
        h.prism(&[(1.3, -0.8), (1.4, 4.4), (2., 4.8), (2.2, -0.8)], 0.7, 0.1, 0.14, WALL);
        h.lamp([1.76, 2.4, 0.71], (0.05, 1.5), WHITE);
    });
}

pub fn pillar_b(p: &mut Piece) {
    p.add(Stuff::Rock, |h| {
        basalt(h, 1610);
        h.with(Transform::from_xyz(-1.6, 0.6, 1.1).with_rotation(Quat::from_rotation_z(-0.24)), |h| {
            h.plate([0., 1.2, 0.], [0.4, 1.8, 0.4], 0.06, SANDSTONE);
            h.plate([0.3, 3.2, 0.], [1., 0.2, 0.5], 0.05, SHADE);
        });
    });
}

pub fn ember(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.plate(Vec3::ZERO, [0.035, 0.05, 0.03], 0., glow(2.2, 0.62, 0.12));
    });
}

/// One die of the forge, 4.1 wide, its face at y 0 and its rams below.
pub fn press(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-2.05, -0.08), (-1.96, 0.), (1.96, 0.), (2.05, -0.08), (2.05, -1.5), (1.7, -1.9), (-1.7, -1.9), (-2.05, -1.5)], 0.86, 0.06, 0.1, BLACK);
        h.plate([0., -0.03, 0.5], [2.02, 0.05, 0.46], 0.01, HOT);
        for x in [-1.2, 0., 1.2] {
            h.with(Transform::from_xyz(x, 0., 0.86), |h| {
                h.prism(&[(-0.44, -1.6), (-0.34, -0.34), (0.34, -0.34), (0.44, -1.6)], 0.1, 0.05, 0.08, SLATE);
            });
            h.tube([x, -14., 0.], [x, -1.7, 0.], 0.36, 0.36, 12, STEEL);
            h.tube([x, -14., 0.], [x, -5.4, 0.], 0.5, 0.5, 12, BLACK);
            h.plate([x, -3.6, 0.37], [0.03, 1.5, 0.02], 0., RED);
        }
        h.plate([0., -1.74, 0.88], [1.6, 0.025, 0.02], 0., RED);
    });
}

/// Where the fire comes up, or the dies will meet.
pub fn vent_mark(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.plate(Vec3::ZERO, [1.7, 0.022, 0.03], 0., RED);
        for s in [-1., 1.] {
            h.plate([s * 1.78, 0., 0.], [0.05, 0.26, 0.04], 0.01, HOT);
        }
    });
}

pub fn smith_heart(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -0.6], [0., 0., 0.3], 1.45, 1.3, 12, BLACK);
        around(h, 6, |h, _| {
            h.with(Transform::from_xyz(0., 0., 0.31), |h| {
                h.prism(&[(0.5, -0.24), (1.2, -0.44), (1.2, 0.2), (0.62, 0.22)], 0.09, 0.05, 0.07, SLATE);
            });
        });
        h.with(Transform::from_xyz(0., 0., 0.34), |h| {
            h.ring(1.24, 0.03, 0.03, 0., TAU, RED);
            h.ring(0.36, 0.14, 0.16, 0., TAU, HOT);
        });
        h.plate([0., 0., 0.4], [0.12, 0.12, 0.16], 0.02, HOT);
    });
}

/// One of the sixteen hammers in the Worldsmith's ring, y 1.1 to 4.5.
pub fn hammer(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-0.24, 1.1), (-0.3, 2.9), (0.3, 2.9), (0.24, 1.1)], 0.34, 0.06, 0.1, SLATE);
        h.prism(&[(-0.66, 2.7), (-0.84, 3.4), (-0.6, 4.1), (0., 4.6), (0.6, 4.1), (0.84, 3.4), (0.66, 2.7)], 0.56, 0.14, 0.2, BLACK);
        slit(h, (-0.4, 3.), (-0.3, 3.9), 0.56, 0.03, RED);
        slit(h, (0.4, 3.), (0.3, 3.9), 0.56, 0.03, RED);
        slit(h, (0., 1.3), (0., 2.6), 0.345, 0.034, HOT);
    });
}

/// The upper half of the hood over its heart. The lower one is turned over.
pub fn smith_jaw(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-1.94, -0.04), (-1.8, 0.9), (-0.9, 1.9), (0.9, 1.9), (1.8, 0.9), (1.94, -0.04)], 0.62, 0.22, 0.32, BLACK);
        for x in [-1., 0., 1.] {
            h.with(Transform::from_xyz(x, 0., 0.6), |h| {
                h.prism(&[(-0.38, 0.14), (-0.28, 1.3 - 0.3 * x * x), (0.28, 1.3 - 0.3 * x * x), (0.38, 0.14)], 0.1, 0.06, 0.08, SLATE);
            });
        }
        slit(h, (-1.7, 0.02), (1.7, 0.02), 0.62, 0.036, RED);
    });
}

pub fn streak(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.plate(Vec3::ZERO, [0.008, 1.1, 0.008], 0., glow(0.36, 0.52, 0.66));
    });
}

/// Dead satellites, a unit or two across.
pub fn scrap_a(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.tube([-0.4, 0., 0.], [0.4, 0., 0.], 0.3, 0.3, 10, WALL);
        h.with(Transform::from_xyz(1.2, 0.1, 0.).with_rotation(Quat::from_rotation_z(0.2)), |h| {
            h.plate(Vec3::ZERO, [0.7, 0.34, 0.02], 0., PANEL);
        });
        h.with(Transform::from_xyz(-0.9, -0.1, 0.).with_rotation(Quat::from_rotation_x(0.8)), |h| {
            h.plate(Vec3::ZERO, [0.4, 0.34, 0.02], 0., PANEL);
        });
        h.lamp([0., 0.1, 0.31], (0.12, 0.02), CYAN);
    });
}

pub fn scrap_b(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        for y in [-0.3, 0.3] {
            h.tube([-1.4, y, 0.], [1.3, y, 0.], 0.05, 0.05, 6, PANEL);
        }
        for k in 0..6 {
            let x = k as f32 * 0.5 - 1.3;
            h.tube([x, -0.3, 0.], [x + 0.3, 0.3, 0.], 0.035, 0.035, 5, WALL);
        }
        h.prism(&[(0.9, -0.6), (1.1, 0.5), (1.7, 0.3), (1.5, -0.5)], 0.2, 0.05, 0.08, WALL);
    });
}

pub fn scrap_c(p: &mut Piece) {
    p.add(Stuff::Rock, |h| {
        h.prism(&[(-1.1, -0.4), (-0.7, 0.6), (0.2, 0.8), (1., 0.2), (0.7, -0.6), (-0.3, -0.7)], 0.1, 0.06, 0.05, SHADE);
        h.plate([0.1, 0.1, 0.16], [0.5, 0.06, 0.03], 0., SANDSTONE);
    });
}

pub fn orrery_core(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -0.5], [0., 0., 0.4], 1.25, 1.05, 14, BLACK);
        h.with(Transform::from_xyz(0., 0., 0.42), |h| {
            h.ring(0.9, 0.04, 0.03, 0., TAU, RED);
            h.ring(0.48, 0.16, 0.05, 0., TAU, HOT);
        });
        around(h, 4, |h, _| {
            h.plate([0.72, 0., 0.44], [0.1, 0.03, 0.03], 0., HOT);
        });
    });
}

/// One of six shutters over the core, y 0.2 to 1.6.
pub fn shutter(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.with(Transform::from_xyz(0., 0., 0.7), |h| {
            h.prism(&[(-0.14, 0.04), (-0.84, 1.24), (-0.5, 1.6), (0.5, 1.6), (0.84, 1.24), (0.14, 0.04)], 0.14, 0.07, 0.1, SLATE);
            slit(h, (-0.5, 1.3), (0.5, 1.3), 0.145, 0.026, RED);
            slit(h, (0., 0.4), (0., 1.04), 0.145, 0.026, RED);
        });
    });
}

/// A track around the core, with the carriages' power rail lit.
fn track(p: &mut Piece, r: f32) {
    p.add(Stuff::Unit, |h| {
        let count = (r * 4.) as usize;
        around(h, count, |h, _| {
            h.ring(r, 0.075, 0.1, 0.02, TAU / count as f32 - 0.05, SLATE);
        });
        h.with(Transform::from_xyz(0., 0., 0.105), |h| {
            h.ring(r, 0.016, 0.015, 0., TAU, RED);
        });
    });
}

pub fn track_a(p: &mut Piece) {
    track(p, 2.);
}

pub fn track_b(p: &mut Piece) {
    track(p, 3.1);
}

pub fn track_c(p: &mut Piece) {
    track(p, 4.2);
}

/// A gun carriage on the track, 0.42 across, +x outwards.
pub fn carriage(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-0.34, -0.3), (-0.1, -0.5), (0.3, -0.34), (0.56, 0.), (0.3, 0.34), (-0.1, 0.5), (-0.34, 0.3)], 0.24, 0.08, 0.12, BLACK);
        slit(h, (-0.08, -0.26), (-0.08, 0.26), 0.245, 0.034, HOT);
        slit(h, (0.1, 0.), (0.46, 0.), 0.245, 0.026, RED);
    });
}

/// The line it is about to fire along, 40 units of +x.
pub fn sight(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.plate([20.8, 0., 0.], [19.2, 0.014, 0.014], 0., RED);
        for j in 0..8 {
            h.plate([1.8 + j as f32 * 2.6, 0., 0.], [0.16, 0.034, 0.02], 0., HOT);
        }
    });
}

/// What is left of the Orrery, still turning.
pub fn wreck_a(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        for k in 0..5 {
            h.ring(3.1, 0.12, 0.14, 0.3 + k as f32 * 0.31, 0.27, SLATE);
        }
        h.with(Transform::from_xyz(0., 3.1, 0.), |h| {
            h.prism(&[(-0.5, -0.4), (-0.2, 0.5), (0.5, 0.3), (0.4, -0.4)], 0.24, 0.08, 0.12, BLACK);
        });
    });
}

pub fn wreck_b(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -0.5], [0., 0., 0.4], 1.25, 1.05, 14, BLACK);
        h.with(Transform::from_xyz(0., 0., 0.42), |h| {
            h.ring(0.9, 0.05, 0.03, 0.4, 3.6, STEEL);
        });
        h.prism(&[(0.4, 0.2), (0.9, 1.6), (1.6, 1.4), (1.2, 0.2)], 0.14, 0.07, 0.1, SLATE);
    });
}

/// A crag of the moon, about a unit across.
fn crag(h: &mut Hull, salt: u32) {
    for i in 0..3 {
        let at = Vec3::new(0.7 * (chance(i, salt) - 0.5), 0.7 * (chance(i, salt + 1) - 0.5), 0.5 * (chance(i, salt + 2) - 0.5));
        let turn = Quat::from_euler(EulerRot::XYZ, 2. * chance(i, salt + 3), 2. * chance(i, salt + 4), 3. * chance(i, salt + 5));
        let r = 0.72 - 0.14 * i as f32;
        h.with(Transform::from_translation(at).with_rotation(turn), |h| {
            h.tube([0., -r, 0.], [0., -0.1, 0.], r * 0.4, r, 7, DUST);
            h.tube([0., -0.1, 0.], [0., r * 0.8, 0.], r, r * 0.34, 7, DUST);
        });
    }
}

pub fn moon_rock(p: &mut Piece) {
    p.add(Stuff::Rock, |h| crag(h, 1700));
}

/// A piece of the moon after the break, with some of the machine in it.
pub fn crust(p: &mut Piece) {
    p.add(Stuff::Rock, |h| crag(h, 1710));
    p.add(Stuff::Works, |h| {
        h.prism(&[(-0.6, -0.3), (-0.4, 0.4), (0.4, 0.5), (0.6, -0.2)], 0.62, 0.05, 0.08, WALL);
        h.tube([0.3, -0.2, 0.3], [1.2, -0.4, 0.4], 0.06, 0.05, 6, PANEL);
        h.plate([0., 0.1, 0.63], [0.3, 0.03, 0.02], 0., glow(2., 0.5, 0.1));
    });
}

/// A gun out of its silo: +y points away from the moon.
pub fn silo(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-1.3, -0.7), (-1.15, -0.2), (1.15, -0.2), (1.3, -0.7)], 0.9, 0.12, 0.2, SLATE);
        h.prism(&[(-0.95, -0.24), (-0.8, 0.46), (-0.36, 0.86), (0.36, 0.86), (0.8, 0.46), (0.95, -0.24)], 0.72, 0.18, 0.26, BLACK);
        slit(h, (-0.7, 0.06), (0.7, 0.06), 0.72, 0.034, RED);
        slit(h, (-0.24, 0.52), (0.24, 0.52), 0.72, 0.05, HOT);
        slit(h, (-1.1, -0.42), (1.1, -0.42), 0.9, 0.022, RED);
    });
}

/// Its twin barrels, muzzles 1.9 out along −x.
pub fn silo_guns(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        for s in [-1., 1.] {
            h.with(Transform::from_xyz(0.1, s * 0.22, 0.3), |h| railgun(h, 1.9, 0.1));
        }
        h.plate([0., 0., 0.3], [0.34, 0.4, 0.24], 0.08, SLATE);
    });
}

/// One of eight blades that shut over the core, y 0 to 2.2.
pub fn blade(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.with(Transform::from_xyz(0., 0., 0.3).with_rotation(Quat::from_rotation_z(0.2)), |h| {
            h.prism(&[(-0.06, 0.02), (-0.86, 1.6), (-0.6, 2.14), (0.5, 2.2), (0.72, 1.5), (0.4, 0.6)], 0.1, 0.05, 0.08, BLACK);
            slit(h, (0.1, 0.4), (0.44, 1.7), 0.105, 0.028, RED);
            slit(h, (-0.6, 1.8), (0.36, 1.9), 0.105, 0.022, RED);
        });
    });
}

pub fn iris_rim(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        around(h, 16, |h, i| {
            h.ring(2.24, 0.24, 0.3, 0.02, TAU / 16. - 0.05, if i % 4 == 0 { STEEL } else { SLATE });
        });
        h.with(Transform::from_xyz(0., 0., 0.31), |h| {
            h.ring(2.05, 0.03, 0.03, 0., TAU, RED);
        });
        around(h, 8, |h, _| {
            h.prism(&[(2.4, -0.2), (2.76, -0.09), (2.76, 0.09), (2.4, 0.2)], 0.2, 0.05, 0.08, BLACK);
        });
    });
}

/// The mind itself. It has been awake for eleven thousand years.
pub fn moon_core(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -1.2], [0., 0., -0.3], 1.8, 1.7, 18, BLACK);
        for (r, w) in [(1.46, 0.05), (1.1, 0.07), (0.72, 0.09)] {
            h.with(Transform::from_xyz(0., 0., -0.24), |h| {
                h.ring(r, w, 0.06, 0., TAU, if r > 1. { RED } else { HOT });
            });
        }
        around(h, 12, |h, i| {
            h.plate([1.28, 0., -0.26], [if i % 2 == 0 { 0.34 } else { 0.2 }, 0.022, 0.05], 0., RED);
        });
        h.tube([0., 0., -0.3], [0., 0., 0.3], 0.5, 0.36, 8, SLATE);
        h.plate([0., 0., 0.32], [0.2, 0.2, 0.04], 0.02, HOT);
    });
}

/// A rail driver on a pole of the moon, y 0 to 3.2.
pub fn driver(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-1.1, -0.5), (-0.8, 0.4), (0.8, 0.4), (1.1, -0.5)], 0.7, 0.14, 0.2, BLACK);
        for s in [-1., 1.] {
            h.prism(&[(s * 0.24, 0.3), (s * 0.2, 3.24), (s * 0.44, 3.1), (s * 0.6, 0.3)], 0.2, 0.05, 0.08, SLATE);
            slit(h, (s * 0.4, 0.6), (s * 0.32, 2.9), 0.205, 0.022, RED);
        }
        for j in 0..5 {
            h.plate([0., 0.7 + j as f32 * 0.54, 0.], [0.22, 0.03, 0.06], 0., HOT);
        }
    });
}

pub fn shock(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.ring(1., 0.006, 0.004, 0., TAU, WHITE);
    });
}

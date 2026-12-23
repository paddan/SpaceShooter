//! What Nightfall and Veyra share: the arks, the towers, the rings and the
//! two minds that watch over them.

use super::*;
use crate::machines::parts::{CYAN, PANEL, SANDSTONE, SHADE, WALL, WHITE, lights};

/// The rooms of each kind of house: middle and half size.
const HOUSES: [&[([f32; 3], [f32; 3])]; 3] = [
    &[
        ([-1.35, 1.05, 0.], [0.95, 0.62, 1.1]),
        ([0.35, 1.3, -0.1], [0.8, 0.88, 1.]),
        ([1.7, 0.85, 0.1], [0.62, 0.42, 1.05]),
        ([0.35, 2.4, -0.2], [0.46, 0.24, 0.66]),
    ],
    &[
        ([-0.1, 0.95, 0.], [1.9, 0.52, 1.15]),
        ([-1.1, 1.84, -0.1], [0.7, 0.4, 0.9]),
        ([0.9, 1.74, 0.], [0.84, 0.3, 0.96]),
    ],
    &[
        ([-1.5, 1.4, 0.], [0.66, 1., 1.]),
        ([-0.1, 0.9, 0.1], [0.78, 0.5, 1.12]),
        ([1.4, 1.2, -0.1], [0.72, 0.78, 1.]),
        ([1.4, 2.2, -0.2], [0.42, 0.24, 0.62]),
    ],
];

const DARK: crate::machines::hull::Tone = crate::machines::hull::paint(0.02, 0.022, 0.026);

/// Every window of a house: where it is, and whether anything shines in it.
fn windows(kind: usize) -> impl Iterator<Item = (Vec3, bool)> {
    HOUSES[kind].iter().enumerate().flat_map(move |(room, &(at, half))| {
        let across = (half[0] / 0.24) as usize;
        let up = ((half[1] / 0.3) as usize).max(1);
        (0..across * up).map(move |i| {
            let x = at[0] + ((i % across) as f32 - (across - 1) as f32 * 0.5) * 0.44;
            let y = at[1] + ((i / across) as f32 - (up - 1) as f32 * 0.5) * 0.52;
            let lit = crate::machines::landscape::chance((kind * 37 + room * 11 + i) as i64, 900) > 0.66;
            (Vec3::new(x, y, at[2] + half[2]), lit)
        })
    })
}

/// A home, still furnished, on the machine that carries it away.
fn house(p: &mut Piece, kind: usize) {
    p.add(Stuff::Stone, |h| {
        for (i, &(at, half)) in HOUSES[kind].iter().enumerate() {
            h.plate(at, half, 0.06, if i % 2 == 0 { SANDSTONE } else { SHADE });
            h.plate([at[0], at[1] + half[1] + 0.04, at[2]], [half[0] + 0.07, 0.045, half[2] + 0.07], 0.02, SHADE);
        }
        for (at, _) in windows(kind) {
            h.plate(at, [0.13, 0.17, 0.012], 0., DARK);
        }
    });
    p.add(Stuff::Works, |h| {
        h.prism(&[(-2.95, -0.08), (-2.4, -0.62), (2.4, -0.62), (2.95, -0.08), (2.6, 0.44), (-2.6, 0.44)], 1.5, 0.16, 0.24, WALL);
        h.lamp([0., -0.12, 1.505], (2.45, 0.02), CYAN);
        // The launch bays.
        for x in [-1.48, 0., 1.48] {
            h.plate([x, 0.17, 1.47], [0.42, 0.2, 0.05], 0.02, DARK);
            h.prism(&[(x - 0.56, 0.4), (x - 0.42, 0.48), (x + 0.42, 0.48), (x + 0.56, 0.4)], 1.54, 0.01, 0.02, PANEL);
        }
        // Clamps hold the walls together on the way up.
        for x in [-2.52, 2.52] {
            h.prism(&[(x - 0.16, 0.2), (x - 0.1, 1.5), (x + 0.1, 1.5), (x + 0.16, 0.2)], 0.7, 0.04, 0.06, PANEL);
        }
    });
}

pub fn house_a(p: &mut Piece) {
    house(p, 0);
}

pub fn house_b(p: &mut Piece) {
    house(p, 1);
}

pub fn house_c(p: &mut Piece) {
    house(p, 2);
}

fn lit(p: &mut Piece, kind: usize) {
    p.add(Stuff::Works, |h| {
        for (at, _) in windows(kind).filter(|(_, lit)| *lit) {
            h.lamp(at + Vec3::Z * 0.02, (0.1, 0.14), WHITE.map(|c| c * 0.3));
        }
    });
}

pub fn windows_a(p: &mut Piece) {
    lit(p, 0);
}

pub fn windows_b(p: &mut Piece) {
    lit(p, 1);
}

pub fn windows_c(p: &mut Piece) {
    lit(p, 2);
}

/// The field that lifts a house, and the light under it.
pub fn lift(p: &mut Piece) {
    p.add(Stuff::Beam, |h| {
        for (x, w) in [(-1.9, 0.5), (0., 0.8), (1.9, 0.5)] {
            h.beam(Vec3::new(x, -1.9, 1.5), Vec3::new(x * 1.2, 1.9, 1.5), w, w * 1.3, [0.10, 0.55, 0.75, 1.], 0.26, 0.);
        }
    });
    p.add(Stuff::Works, |h| {
        for (y, r) in [(-1.72, 2.9), (-1.5, 2.6)] {
            h.plate([0., y, 0.], [r, 0.018, 0.9], 0., CYAN);
        }
    });
}

/// One of the jets under a house, 3 units long at rest.
pub fn jet(p: &mut Piece) {
    p.add(Stuff::Beam, |h| {
        h.beam(Vec3::new(0., -0.5, 0.4), Vec3::new(0., -3.2, 0.4), 0.16, 0.44, [0.14, 0.75, 1.05, 1.], 0.55, 0.);
        h.beam(Vec3::new(0., -0.5, 0.42), Vec3::new(0., -1.9, 0.42), 0.09, 0.1, [0.6, 1.5, 1.9, 1.], 0.7, 0.);
    });
}

/// What a house leaves behind.
pub fn pad(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.prism(&[(-3.3, -0.26), (-3., 0.1), (3., 0.1), (3.3, -0.26)], 2., 0.2, 0.2, WALL);
        for x in [-2.4, -0.8, 0.8, 2.4] {
            h.plate([x, 0.12, 0.], [0.5, 0.03, 1.5], 0., DARK);
            h.lamp([x, -0.1, 2.], (0.5, 0.02), CYAN);
        }
        for x in [-3., 3.] {
            h.prism(&[(x - 0.2, 0.), (x - 0.08, 1.1), (x + 0.08, 1.1), (x + 0.2, 0.)], 0.2, 0.04, 0.06, PANEL);
            h.lamp([x, 1., 0.21], (0.04, 0.04), crate::machines::hull::blink(WHITE, x * 0.1));
        }
    });
}

/// 48 units of server towers, seen from far away.
pub fn skyline(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        let r = |i: usize, k: u32| crate::machines::landscape::chance(i as i64, 910 + k);
        for i in 0..25 {
            let x = (i as f32 + 0.4 * r(i, 0)) * 48. / 25. - 23.8;
            let tall = r(i, 1).powi(3);
            let (w, top) = (0.55 + 0.4 * r(i, 2), 2.4 + 1.4 * r(i, 3) + 6.2 * tall);
            let z = 1.6 * (r(i, 4) - 0.5);
            h.with(Transform::from_xyz(x, 0., z), |h| {
                let slope = if i % 2 == 0 { w * 0.7 } else { -w * 0.7 };
                h.prism(&[(-w, -1.), (-w, top - slope.max(0.)), (w, top + slope.min(0.)), (w, -1.)], 0.7, 0.05, 0.08, if i % 3 == 0 { PANEL } else { WALL });
                let rows = (top / 0.55) as usize;
                lights(h, (-w * 0.7, 0.7), (3, rows.max(2) - 1), (w * 0.7, 0.5), 0.705, 930 + i as u32, CYAN);
                if tall > 0.4 {
                    h.lamp([w * 0.86, top * 0.55, 0.71], (0.02, top * 0.34), WHITE);
                }
            });
        }
    });
}

/// 8 units of the rail that ties the sockets together.
pub fn quay(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.prism(&[(-4., -0.3), (-4., 0.05), (4., 0.05), (4., -0.3)], 0.3, 0.05, 0.07, WALL);
        h.lamp([0., -0.08, 0.301], (4., 0.014), CYAN);
        for x in [-2.7, 0., 2.7] {
            h.prism(&[(x - 0.4, -0.3), (x - 0.26, 0.17), (x + 0.26, 0.17), (x + 0.4, -0.3)], 0.36, 0.06, 0.08, PANEL);
        }
    });
}

/// One car of a train that has kept its timetable for a thousand years.
pub fn carriage(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.prism(&[(-2.76, -0.5), (-2.6, 0.62), (2.6, 0.62), (2.76, -0.5), (2.4, -0.86), (-2.4, -0.86)], 0.86, 0.2, 0.3, PANEL);
        h.plate([0., 0.18, 0.86], [2.4, 0.2, 0.012], 0., DARK);
        // Every seat is lit and every seat is empty.
        for i in 0..9 {
            let x = i as f32 * 0.56 - 2.24;
            h.lamp([x, 0.18, 0.88], (0.2, 0.13), WHITE.map(|c| c * if i % 4 == 1 { 0.05 } else { 0.32 }));
        }
        h.lamp([0., -0.36, 0.865], (2.4, 0.02), CYAN);
        h.plate([2.8, -0.1, 0.], [0.12, 0.2, 0.3], 0.03, WALL);
        h.plate([0., -0.98, 0.], [2., 0.08, 0.4], 0.03, WALL);
    });
}

/// The dock in the sky, one unit across the radius. It is drawn 7 to 20 times
/// larger.
pub fn ring(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.ring(1., 0.034, 0.03, 0., TAU, WALL);
        h.ring(0.945, 0.004, 0.012, 0., TAU, CYAN.map(|c| c * 0.7));
        h.ring(1.052, 0.008, 0.014, 0., TAU, PANEL);
        around(h, 36, |h, i| {
            let long = i % 3 == 0;
            h.plate([1., 0., 0.024], [if long { 0.05 } else { 0.04 }, 0.022, 0.014], 0.004, PANEL);
            if long {
                h.prism(&[(1.04, -0.016), (1.13, -0.006), (1.13, 0.006), (1.04, 0.016)], 0.014, 0.003, 0.004, WALL);
                h.lamp([1.126, 0., 0.016], (0.005, 0.005), crate::machines::hull::blink(WHITE, i as f32 * 0.07));
            }
            if i % 4 != 1 {
                h.lamp([1., 0.05, 0.032], (0.014, 0.012), CYAN.map(|c| c * 0.45));
            }
        });
        // Cranes reach in for the next house.
        around(h, 9, |h, i| {
            let reach = 0.80 - 0.06 * (i % 3) as f32;
            h.prism(&[(0.96, -0.014), (reach, -0.004), (reach, 0.004), (0.96, 0.014)], 0.01, 0.002, 0.003, PANEL);
        });
    });
}

/// A tower in the middle of the city. The tallest stand 1.6 times this.
pub fn spire(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.prism(&[(-1.9, -5.), (-1.7, 4.2), (-1.2, 7.4), (-0.5, 10.6), (0.2, 11.4), (0.2, 6.8), (1.5, 6.2), (1.9, -5.)], 1.3, 0.16, 0.24, WALL);
        h.prism(&[(0.5, -5.), (0.6, 7.6), (1.1, 8.6), (1.4, 8.2), (1.7, -5.)], 1.5, 0.1, 0.16, PANEL);
        h.lamp([-0.22, 8.6, 1.305], (0.022, 2.), CYAN);
        lights(h, (-1.36, 0.3), (5, 14), (0.36, 0.42), 1.305, 960, CYAN);
        h.lamp([1.04, 3.4, 1.505], (0.02, 3.6), WHITE);
        for y in [1.6, 4.6] {
            h.plate([0., y, 0.], [2.05, 0.1, 1.45], 0.04, PANEL);
        }
        h.lamp([0.1, 11.1, 0.7], (0.05, 0.05), crate::machines::hull::blink(WHITE, 0.3));
    });
}

/// One layer of the Watcher's armour: plates around `r`, with gaps between.
fn shell(p: &mut Piece, layer: usize) {
    let r = 2.28 + 0.91 * layer as f32;
    let count = 6 + 2 * layer;
    p.add(Stuff::Unit, |h| {
        let span = TAU / count as f32;
        if layer == 0 {
            // The body the aperture opens in.
            h.tube([0., 0., -0.7], [0., 0., -0.34], 2.1, 1.96, 16, BLACK);
            around(h, 8, |h, _| {
                h.with(Transform::from_xyz(0., 0., -0.3), |h| fin(h, &[(0.5, -0.34), (1.7, -0.5), (1.82, 0.1), (0.62, 0.2)], SLATE));
            });
        }
        around(h, count, |h, i| {
            h.ring(r, 0.36, 0.3, 0.04, span - 0.1, if (i + layer).is_multiple_of(2) { BLACK } else { SLATE });
            h.with(Transform::from_xyz(0., 0., 0.31), |h| {
                h.ring(r + 0.12, 0.022, 0.014, 0.16, span - 0.34, RED);
            });
            // A blade over every joint.
            h.prism(&[(r - 0.3, -0.12), (r + 0.3, -0.2), (r + 0.78, 0.14), (r + 0.34, 0.16), (r - 0.3, 0.1)], 0.36, 0.06, 0.1, STEEL);
        });
    });
}

pub fn shell_a(p: &mut Piece) {
    shell(p, 0);
}

pub fn shell_b(p: &mut Piece) {
    shell(p, 1);
}

pub fn shell_c(p: &mut Piece) {
    shell(p, 2);
}

/// The Watcher's aperture. Closed it is squeezed to a tenth of its height,
/// which leaves one burning line.
pub fn eye(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -0.5], [0., 0., 0.2], 2.2, 2.05, 10, BLACK);
        h.ring(1.72, 0.1, 0.34, 0., TAU, SLATE);
        h.with(Transform::from_xyz(0., 0., 0.3), |h| {
            h.ring(1.5, 0.035, 0.03, 0., TAU, RED);
            h.ring(1.06, 0.06, 0.03, 0., TAU, RED);
        });
        around(h, 12, |h, _| {
            h.with(Transform::from_xyz(0., 0., 0.24), |h| fin(h, &[(0.62, -0.08), (1.44, -0.16), (1.44, 0.06), (0.62, 0.05)], SLATE));
        });
        h.tube([0., 0., 0.1], [0., 0., 0.42], 0.6, 0.44, 10, BLACK);
        h.with(Transform::from_xyz(0., 0., 0.44), |h| {
            h.plate(Vec3::ZERO, [1.3, 0.07, 0.03], 0., HOT);
            h.plate(Vec3::ZERO, [0.26, 0.26, 0.03], 0., HOT);
        });
    });
}

/// A line that warns of an attack, two units long.
pub fn cue(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.plate(Vec3::ZERO, [0.03, 1., 0.03], 0., HOT);
        h.mirrored(|h| {
            h.plate([0., 0.98, 0.], [0.1, 0.025, 0.03], 0., HOT);
        });
    });
}

/// Half a circle, for an attack that closes around you.
pub fn cue_arc(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.ring(1., 0.03, 0.03, 0., std::f32::consts::PI, HOT);
        for x in [-1., 1.] {
            h.plate([x, 0., 0.], [0.12, 0.025, 0.03], 0., HOT);
        }
    });
}

/// The Pulse, turning behind its blades.
pub fn heart(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -0.6], [0., 0., 0.2], 1.36, 1.2, 9, BLACK);
        around(h, 3, |h, _| {
            h.ring(1.16, 0.16, 0.36, 0.1, 1.7, SLATE);
            h.with(Transform::from_xyz(0., 0., 0.38), |h| {
                h.ring(1.16, 0.03, 0.02, 0.24, 1.4, RED);
            });
            h.with(Transform::from_xyz(0., 0., 0.34), |h| {
                h.prism(&[(0.16, -0.12), (0.84, -0.26), (0.9, 0.1), (0.2, 0.14)], 0.08, 0.03, 0.05, HOT);
            });
        });
        h.tube([0., 0., 0.2], [0., 0., 0.56], 0.34, 0.2, 9, BLACK);
    });
}

/// One of the eight blades that close over it.
pub fn blade(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-0.14, -0.1), (-0.62, 1.1), (-0.5, 2.2), (0.06, 3.2), (0.52, 1.9), (0.6, 0.9), (0.18, -0.1)], 0.34, 0.16, 0.24, BLACK);
        h.with(Transform::from_xyz(0., 0., 0.3), |h| {
            h.prism(&[(-0.2, 0.5), (-0.32, 1.3), (0.02, 2.5), (0.26, 1.4), (0.2, 0.5)], 0.1, 0.06, 0.08, SLATE);
        });
        slit(h, (0., 0.7), (0.02, 2.2), 0.41, 0.032, RED);
    });
}

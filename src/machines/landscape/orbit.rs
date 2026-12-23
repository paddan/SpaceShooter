//! Escape Velocity: elevators, yards and dead satellites between the air and
//! the dark.

use super::*;

pub const ROWS: [Row; 3] = [
    Row {
        z: (-17., -24.),
        spacing: 44.,
        parallax: 0.8,
        order: &["array", "relay", "aerostat", "relic", "relay", "array", "aerostat"],
        scale: (0.8, 1.05),
        base: Base::Height(-8.5, 7.),
        turn: 0.4,
    },
    Row {
        z: (-38., -52.),
        spacing: 74.,
        parallax: 0.6,
        order: &["elevator", "yard", "elevator", "broken_ring"],
        scale: (0.95, 1.2),
        base: Base::Height(-3., 3.),
        turn: 0.3,
    },
    Row {
        z: (-84., -104.),
        spacing: 96.,
        parallax: 0.3,
        order: &["yard", "elevator", "broken_ring", "aerostat"],
        scale: (1.1, 1.5),
        base: Base::Height(-10., 12.),
        turn: 0.3,
    },
];

/// One leaf of a solar array, `w` by `t` half units, around the origin.
fn panel(h: &mut Hull, w: f32, t: f32) {
    h.plate(Vec3::ZERO, [w, t, 0.05], 0.01, PANEL);
    for k in 1..(w * 2.) as usize {
        let x = k as f32 - w;
        h.plate([x, 0., 0.055], [0.02, t * 0.96, 0.006], 0., WALL);
    }
    h.plate([0., 0., 0.055], [w * 0.98, 0.02, 0.006], 0., WALL);
}

pub fn piece(name: &str) -> Option<Piece> {
    let mut p = Piece::default();
    match name {
        "array" => {
            p.add(Works, |h| {
                h.tube([-0.9, 0., 0.], [0.9, 0., 0.], 0.7, 0.7, 12, WALL);
                h.tube([0., 0., 0.4], [0., 0., 1.4], 0.1, 0.5, 10, PANEL);
                h.lamp([0., 0.3, 0.72], (0.5, 0.03), CYAN);
                h.plate([0., 1.2, 0.], [0.08, 0.6, 0.08], 0.02, WALL);
                h.plate([0., 1.9, 0.], [0.07, 0.07, 0.07], 0.01, blink(WHITE, 0.3));
            });
            for s in [-1., 1.] {
                p.moving(Works, [s * 4.7, 0., 0.], Motion::Turn(0.05 * s), |h| {
                    panel(h, 3.4, 1.4);
                    h.tube([-s * 3.8, 0., 0.], [s * 3.4, 0., 0.], 0.06, 0.06, 6, WALL);
                });
            }
        }
        "relay" => {
            p.add(Works, |h| {
                h.prism(&[(-1., -0.8), (-0.8, 0.8), (0.8, 0.8), (1., -0.8)], 0.7, 0.1, 0.16, WALL);
                h.lamp([0., 0.3, 0.71], (0.6, 0.03), CYAN);
                for k in 0..5 {
                    h.plate([1.3 + k as f32 * 0.8, 0., 0.], [0.36, 0.06, 0.06], 0.01, PANEL);
                }
                h.plate([5.2, 0., 0.], [0.2, 0.3, 0.3], 0.04, WALL);
                h.lamp([5.2, 0., 0.31], (0.05, 0.05), blink(WHITE, 0.7));
            });
            p.moving(Works, [-0.4, 0.9, 0.], Motion::Scan { amp: 0.7, rate: 0.2 }, |h| {
                h.tube([0., 0., 0.], [0., 0.5, 0.], 0.1, 0.1, 6, PANEL);
                h.tube([0.2, 0.7, 0.], [-0.5, 1.1, 0.4], 0.3, 1.5, 16, PANEL);
                h.tube([-0.3, 1., 0.3], [-1.2, 1.5, 0.8], 0.05, 0.03, 6, WALL);
            });
        }
        "aerostat" => {
            // A server platform that hangs from its own hydrogen.
            p.moving(Works, [0.; 3], Motion::Shuttle { travel: Vec3::Y * 0.5, rate: 0.07 }, |h| {
                h.prism(&[(-7., 2.6), (-5.4, 4.2), (4., 4.4), (6.8, 3.), (7.6, 2.6), (4., 1.6), (-5., 1.6)], 1.9, 0.5, 0.8, WALL);
                h.lamp([0., 2.7, 1.91], (5., 0.03), CYAN);
                for x in [-3.4, 0., 3.4] {
                    h.tube([x, 1.7, 0.], [x * 0.7, -0.4, 0.], 0.06, 0.06, 6, PANEL);
                }
                h.prism(&[(-3.6, -0.4), (-3.2, -2.4), (3.2, -2.4), (3.6, -0.4)], 1.1, 0.14, 0.2, PANEL);
                lights(h, (-2.7, -2.), (10, 3), (0.56, 0.5), 1.11, 1400, CYAN);
                h.prism(&[(5.4, 3.4), (6.6, 5.8), (7.8, 5.8), (7.2, 3.)], 0.12, 0.04, 0.06, PANEL);
            });
        }
        "relic" => {
            // The first thing they ever put up here. It still listens.
            p.moving(Rock, [0.; 3], Motion::Turn(0.12), |h| {
                h.tube([0., -1.2, 0.], [0., 1.2, 0.], 0.9, 0.9, 10, SANDSTONE);
                h.tube([0., 1.2, 0.], [0., 1.9, 0.], 0.9, 0.3, 10, SHADE);
                h.tube([0., -1.9, 0.], [0., -1.2, 0.], 0.4, 0.9, 10, SHADE);
                for a in [0.5, 1.5, 2.5, 3.5] {
                    let d = Vec2::from_angle(a * std::f32::consts::FRAC_PI_2);
                    h.tube([d.x * 0.8, 0., d.y * 0.8], [d.x * 3.6, -2.6, d.y * 3.6], 0.05, 0.03, 5, SHADE);
                }
            });
        }
        "elevator" => {
            p.add(Works, |h| {
                for x in [-0.7, 0.7] {
                    h.tube([x, -70., 0.], [x, 90., 0.], 0.2, 0.2, 8, PANEL);
                }
                for k in 0..24 {
                    let y = k as f32 * 6. - 60.;
                    h.plate([0., y, 0.], [1., 0.12, 0.3], 0.03, WALL);
                }
                h.prism(&[(-5., 1.), (-4., -1.2), (4., -1.2), (5., 1.), (3., 2.2), (-3., 2.2)], 2.4, 0.3, 0.5, WALL);
                h.lamp([0., 0.4, 2.41], (4., 0.05), CYAN);
                lights(h, (-2.8, -0.8), (9, 2), (0.66, 0.5), 2.41, 1410, WHITE);
            });
            for (x, y, rate) in [(-1.5, 18., 0.08), (1.5, -16., 0.06)] {
                p.moving(Works, [x, y, 0.], Motion::Shuttle { travel: Vec3::Y * 13., rate }, |h| {
                    h.plate(Vec3::ZERO, [0.6, 1.5, 0.8], 0.14, PANEL);
                    h.lamp([0., 0.6, 0.81], (0.36, 0.05), WHITE);
                    h.lamp([0., -0.6, 0.81], (0.05, 0.5), CYAN);
                });
            }
        }
        "yard" => {
            // A hull on the slip. Arms go over it, never quite finished.
            p.add(Works, |h| {
                for y in [-5., 5.] {
                    h.plate([0., y, 0.], [11., 0.3, 1.], 0.06, WALL);
                    h.lamp([0., y, 1.01], (10., 0.04), CYAN);
                }
                for k in 0..6 {
                    let x = k as f32 * 4.4 - 11.;
                    h.plate([x, 0., -1.4], [0.24, 5.2, 0.3], 0.04, PANEL);
                }
                h.prism(&[(-9., 0.), (-6., 1.6), (3., 2.2), (4., 0.), (3., -2.), (-6., -1.4)], 1.4, 0.4, 0.6, PANEL);
                for k in 0..5 {
                    let x = 4.6 + k as f32 * 1.1;
                    let r = 2. - 0.12 * k as f32;
                    h.plate([x, r, 0.], [0.1, 0.1, 1.2], 0.02, PANEL);
                    h.plate([x, -r, 0.], [0.1, 0.1, 1.2], 0.02, PANEL);
                    h.plate([x, 0., 1.1], [0.1, r, 0.1], 0.02, PANEL);
                }
                h.lamp([-2., 0.3, 1.41], (3., 0.04), WHITE);
            });
            for (y, x, rate) in [(4.6, -2., 0.13), (-4.6, 3., 0.1)] {
                p.moving(Works, [x, y, 0.6], Motion::Shuttle { travel: Vec3::X * 5., rate }, |h| {
                    let s = -y.signum();
                    h.plate(Vec3::ZERO, [0.8, 0.4, 0.6], 0.08, PANEL);
                    h.tube([0., 0., 0.], [0.8, s * 1.4, 0.6], 0.14, 0.12, 6, WALL);
                    h.tube([0.8, s * 1.4, 0.6], [0.1, s * 2.5, 1.], 0.12, 0.08, 6, WALL);
                    h.plate([0.1, s * 2.6, 1.], [0.08, 0.08, 0.08], 0., blink(WHITE, 0.5));
                });
            }
        }
        "broken_ring" => {
            // They lived here once, a few thousand of them.
            p.moving(Rock, [0.; 3], Motion::Spin(0.02), |h| {
                for (from, len) in [(0.2, 1.9), (2.5, 1.1), (4., 1.7)] {
                    h.ring(9., 0.9, 1.4, from, len, SHADE);
                    h.with(Transform::from_xyz(0., 0., 1.41), |h| {
                        h.ring(9., 0.4, 0.06, from + 0.06, len - 0.12, SANDSTONE);
                    });
                }
                for a in [0.9, 3., 4.8] {
                    let d = Vec2::from_angle(a);
                    h.tube([d.x * 1.4, d.y * 1.4, 0.], [d.x * 8.4, d.y * 8.4, 0.], 0.3, 0.3, 8, SHADE);
                }
                h.tube([0., 0., -1.6], [0., 0., 1.6], 1.7, 1.5, 14, SANDSTONE);
            });
        }
        _ => return desert::piece(name),
    }
    Some(p)
}

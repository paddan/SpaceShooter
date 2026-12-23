//! Nightfall: a suburb without anybody in it. The assembly lines still turn
//! out houses, and the houses still leave on time.

use super::*;

pub const ROWS: [Row; 4] = [
    Row {
        z: (-10.5, -13.5),
        spacing: 10.,
        order: &["lamps", "loader", "carousel", "gate_post", "lamps", "modules", "lamps", "loader", "wreck", "modules"],
        scale: (0.9, 1.1),
        ..GROUND
    },
    Row {
        z: (-25., -30.),
        spacing: 19.,
        order: &["line", "stack", "pylon", "crane", "line", "monument", "stack", "pylon"],
        scale: (0.95, 1.15),
        ..GROUND
    },
    Row {
        z: (-52., -60.),
        spacing: 30.,
        order: &["hive", "launcher", "hive", "assembly", "launcher"],
        scale: (0.95, 1.2),
        ..GROUND
    },
    Row {
        z: (-88., -104.),
        spacing: 40.,
        parallax: 0.5,
        order: &["needle", "bastion", "towers", "bastion"],
        scale: (0.9, 1.15),
        ..GROUND
    },
];

pub fn piece(name: &str) -> Option<Piece> {
    let mut p = Piece::default();
    match name {
        "lamps" => {
            // The street is lit every night, for nobody.
            p.add(Works, |h| {
                for x in [-2.6, 2.6] {
                    h.prism(&[(x - 0.2, -1.2), (x - 0.07, 3.8), (x + 0.07, 3.8), (x + 0.2, -1.2)], 0.12, 0.03, 0.04, PANEL);
                    h.prism(&[(x - 0.1, 3.7), (x + 1., 3.9), (x + 1.1, 4.02), (x - 0.1, 3.95)], 0.16, 0.03, 0.04, WALL);
                    h.plate([x + 0.66, 3.84, 0.], [0.32, 0.02, 0.12], 0., WHITE);
                }
            });
            p.add(Beam, |h| {
                for x in [-1.94, 3.26] {
                    h.beam(Vec3::new(x, 3.8, 0.1), Vec3::new(x, -0.6, 0.1), 0.24, 1.7, [0.42, 0.56, 0.68, 1.], 0.32, 0.02);
                }
            });
        }
        "carousel" => {
            // Someone's children waited here. It has not been told to stop.
            p.add(Rock, |h| {
                h.tube([0., -1., 0.], [0., 0.3, 0.], 3., 2.8, 16, SHADE);
                h.tube([0., 0.3, 0.], [0., 4.2, 0.], 0.3, 0.24, 10, SANDSTONE);
            });
            p.moving(Rock, [0., 0.3, 0.], Motion::Turn(0.5), |h| {
                h.tube([0., 3.7, 0.], [0., 4.7, 0.], 2.9, 0.3, 10, SANDSTONE);
                for i in 0..6 {
                    // One seat is gone.
                    if i == 4 {
                        continue;
                    }
                    let d = Vec2::from_angle(i as f32 * TAU / 6.) * 2.2;
                    h.tube([d.x, 3.8, d.y], [d.x, 1.1, d.y], 0.05, 0.05, 6, SHADE);
                    h.plate([d.x, 0.9, d.y], [0.42, 0.2, 0.42], 0.08, SANDSTONE);
                }
            });
        }
        "gate_post" => {
            p.add(Stone, |h| {
                for (x, top) in [(-2.4, 3.6), (2.4, 2.2)] {
                    h.plate([x, top * 0.5 - 0.6, 0.], [0.62, top * 0.5 + 0.6, 0.6], 0.08, SANDSTONE);
                    h.plate([x, top + 0.1, 0.], [0.8, 0.12, 0.78], 0.04, SHADE);
                }
                h.plate([0.4, -0.3, 0.5], [1.1, 0.24, 0.5], 0.08, SHADE);
            });
            p.add(Works, |h| {
                cable(h, &[(-4.6, -0.3), (-2.4, 2.6), (0.4, 0.5), (3., 1.9), (5., -0.2)], 0.7, 0.07);
            });
        }
        "loader" => {
            p.moving(Works, [0.; 3], Motion::Shuttle { travel: Vec3::X * 2.6, rate: 0.35 }, |h| {
                h.prism(&[(-1.8, 0.), (-1.6, 0.8), (0.8, 0.9), (1.6, 0.3), (1.7, 0.)], 0.9, 0.16, 0.24, PANEL);
                h.lamp([0.2, 0.44, 0.91], (0.8, 0.02), WHITE);
                h.prism(&[(-1.5, 0.8), (-1.4, 3.), (-1.1, 3.), (-0.9, 0.8)], 0.5, 0.05, 0.08, WALL);
                h.plate([0.3, 1.7, 0.], [1.2, 0.6, 0.7], 0.05, SANDSTONE);
                h.plate([-0.2, 1.05, 0.], [1.7, 0.06, 0.5], 0.02, WALL);
                for x in [-1.1, 1.1] {
                    h.tube([x, -0.1, 0.5], [x, -0.1, 0.95], 0.4, 0.4, 12, WALL);
                }
            });
        }
        "modules" => {
            // Rooms, waiting for the rest of the house.
            p.add(Stone, |h| {
                for (x, y, z) in [(-2.3, 0.3, 0.), (0.3, 0.3, 0.2), (-1., 1.8, 0.), (2.8, 0.3, -0.2)] {
                    h.plate([x, y, z], [1.1, 0.66, 1.], 0.06, if x > 0. { SHADE } else { SANDSTONE });
                    h.plate([x, y, z + 1.], [0.5, 0.36, 0.012], 0., paint(0.02, 0.022, 0.026));
                }
            });
            p.add(Works, |h| {
                h.plate([0.2, -0.6, 0.], [4.4, 0.26, 1.4], 0.08, WALL);
                h.lamp([0.2, -0.6, 1.405], (3.9, 0.018), CYAN);
            });
        }
        "line" => {
            // The assembly line: rooms go in at one end, homes come out.
            p.add(Works, |h| {
                h.prism(&[(-9., -1.4), (-9., 0.6), (9., 0.6), (9., -1.4)], 1.6, 0.1, 0.16, WALL);
                h.lamp([0., 0.16, 1.61], (8.6, 0.022), CYAN);
                for x in [-6.4, 0., 6.4] {
                    h.prism(&[(x - 0.9, -1.4), (x - 0.6, 7.), (x + 0.6, 7.), (x + 0.9, -1.4)], 0.5, 0.1, 0.16, PANEL);
                    h.lamp([x, 4., 0.51], (0.03, 2.), CYAN);
                }
                h.prism(&[(-9.4, 6.6), (-9., 7.7), (9., 7.7), (9.4, 6.6)], 2., 0.2, 0.3, WALL);
                h.lamp([0., 7.1, 2.01], (6., 0.03), WHITE);
            });
            for i in 0..4 {
                p.moving(Stone, [0., 1.3, 0.9], Motion::Belt { length: 18., speed: 0.8, at: i as f32 * 0.25 }, |h| {
                    h.plate([0., 0., 0.], [1.2, 0.62, 0.6], 0.06, SANDSTONE);
                    h.plate([0., 0.72, 0.], [1.3, 0.05, 0.68], 0.02, SHADE);
                    h.plate([0., 0., 0.6], [0.5, 0.32, 0.012], 0., paint(0.02, 0.022, 0.026));
                });
            }
            for (x, at) in [(-3.2, 0.), (3.2, 0.5)] {
                p.moving(Works, [x, 5.6, 1.], Motion::Press { drop: 2.6, period: 5.6, at }, |h| {
                    h.tube([0., 0., 0.], [0., 2., 0.], 0.18, 0.18, 8, PANEL);
                    h.plate([0., -0.2, 0.], [0.9, 0.24, 0.6], 0.06, WALL);
                    h.lamp([0., -0.2, 0.61], (0.5, 0.03), WHITE);
                });
            }
        }
        "stack" => {
            // Homes nobody was left to order.
            p.add(Stone, |h| {
                for i in 0..13 {
                    let (row, col) = (i / 4, i % 4);
                    let x = col as f32 * 3.1 - 4.6 + 0.4 * (chance(i, 700) - 0.5);
                    h.plate([x, row as f32 * 1.7 + 0.2, 0.6 * (chance(i, 701) - 0.5)], [1.34, 0.78, 1.3], 0.06, if chance(i, 702) > 0.5 { SANDSTONE } else { SHADE });
                    h.plate([x, row as f32 * 1.7 + 0.3, 1.62], [0.5, 0.3, 0.02], 0., paint(0.02, 0.022, 0.026));
                }
            });
            p.add(Works, |h| {
                for x in [-6.4, 6.4] {
                    h.prism(&[(x - 0.4, -1.4), (x - 0.24, 9.2), (x + 0.24, 9.2), (x + 0.4, -1.4)], 0.5, 0.08, 0.12, WALL);
                }
                h.prism(&[(-7.4, 9.), (-7., 9.9), (7., 9.9), (7.4, 9.)], 0.7, 0.1, 0.16, PANEL);
                h.lamp([0., 9.45, 0.71], (5.4, 0.025), CYAN);
            });
            p.moving(Works, [0., 9., 0.], Motion::Shuttle { travel: Vec3::X * 4.4, rate: 0.22 }, |h| {
                h.plate([0., -0.2, 0.], [0.9, 0.3, 0.8], 0.06, WALL);
                h.tube([0., -0.4, 0.], [0., -2.1, 0.], 0.06, 0.06, 6, PANEL);
                h.lamp([0., -0.2, 0.81], (0.4, 0.05), blink(WHITE, 0.3));
            });
        }
        "pylon" => {
            p.add(Works, |h| {
                h.prism(&[(-1.2, -1.4), (-0.24, 6.), (-0.14, 14.), (0.14, 14.), (0.24, 6.), (1.2, -1.4)], 0.3, 0.06, 0.1, WALL);
                for (y, w) in [(8., 3.4), (10.6, 2.6), (13., 1.8)] {
                    h.prism(&[(-w, y), (-w * 0.9, y + 0.24), (w * 0.9, y + 0.24), (w, y)], 0.16, 0.03, 0.05, PANEL);
                    for x in [-w * 0.92, w * 0.92] {
                        h.tube([x, y, 0.], [x, y - 0.7, 0.], 0.07, 0.05, 6, PANEL);
                    }
                }
                cable(h, &[(-10., 5.6), (-3.1, 7.3), (3.1, 7.3), (10., 5.6)], 0.2, 0.035);
                cable(h, &[(-10., 8.4), (-2.4, 9.9), (2.4, 9.9), (10., 8.4)], 0.2, 0.035);
                h.lamp([0., 13.9, 0.31], (0.07, 0.07), blink(WHITE, 0.1));
            });
        }
        "monument" => {
            p.add(Rock, |h| {
                h.plate([0., -0.6, 0.], [4., 1.2, 2.], 0.12, SHADE);
                h.with(Transform::from_xyz(0., 2.4, 0.).with_scale(Vec3::splat(0.86)), |h| guardian(h, true));
            });
        }
        "hive" => {
            // A block for ten thousand. A few of the lights still work.
            p.add(Works, |h| {
                for (x, top, w) in [(-8., 13., 3.6), (-0.6, 19., 3.4), (7.4, 15., 3.8)] {
                    h.prism(&[(x - w, -3.), (x - w, top - 1.4), (x - w + 1.4, top), (x + w, top), (x + w, -3.)], 2.6, 0.2, 0.3, if x < 0. { WALL } else { PANEL });
                    lights(h, (x - w + 0.7, 0.6), (7, (top / 1.2) as usize - 1), ((w * 2. - 1.4) / 6., 1.15), 2.61, (720. + x) as u32, WHITE.map(|c| c * 0.42));
                    for k in 1..4 {
                        h.plate([x, top * k as f32 / 4., 0.], [w + 0.24, 0.14, 2.8], 0.04, WALL);
                    }
                }
                h.lamp([-0.6, 19.4, 0.], (2.6, 0.05), CYAN);
            });
        }
        "launcher" => {
            // The gantry the arks climbed. It is always ready.
            p.add(Works, |h| {
                for x in [-3.4, 3.4] {
                    h.prism(&[(x - 1.2, -3.), (x - 0.5, 20.), (x + 0.5, 20.), (x + 1.2, -3.)], 1., 0.2, 0.3, WALL);
                    h.lamp([x, 9., 1.01], (0.04, 8.4), CYAN);
                }
                for k in 0..5 {
                    let y = 2.6 + k as f32 * 3.8;
                    h.prism(&[(-4.4, y), (-4., y + 0.7), (4., y + 0.7), (4.4, y)], 0.8, 0.1, 0.16, PANEL);
                }
                h.prism(&[(-10., -3.), (-7., 1.8), (7., 1.8), (10., -3.)], 3.4, 0.5, 0.8, WALL);
            });
            p.moving(Works, [0., 3., 1.2], Motion::Shuttle { travel: Vec3::Y * 7., rate: 0.14 }, |h| {
                h.plate([0., 5., 0.], [1.7, 0.4, 0.8], 0.08, PANEL);
                h.lamp([0., 5., 0.81], (1.2, 0.08), WHITE);
            });
            p.stacks.push((Vec3::new(8., 1.6, 1.), 15.));
        }
        _ => return desert::piece(name),
    }
    Some(p)
}

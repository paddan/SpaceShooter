//! Savanna: the fields that fed the old world, still watered with what killed
//! it. Nobody told the pumps, the greenhouses and the harvesters to stop.

use super::*;

pub const ROWS: [Row; 4] = [
    Row {
        z: (-6.5, -10.),
        spacing: 9.,
        order: &["pump", "marker", "drill", "pump", "sprayer", "marker", "wreck", "drill", "sprayer", "marker"],
        scale: (0.9, 1.15),
        ..GROUND
    },
    Row {
        z: (-16., -25.),
        spacing: 15.,
        order: &["vats", "turbine", "farmhouse", "harvester", "greenhouse", "turbine", "gate", "vats", "harvester", "farmhouse", "greenhouse"],
        scale: (0.95, 1.25),
        ..GROUND
    },
    Row {
        z: (-36., -47.),
        spacing: 26.,
        order: &["greenhouses", "silos", "refinery", "mast", "silos", "greenhouses", "mast", "refinery"],
        scale: (0.95, 1.2),
        ..GROUND
    },
    Row {
        z: (-84., -104.),
        spacing: 34.,
        parallax: 0.5,
        order: &["needle", "cloud_mill", "bastion", "cloud_mill", "ziggurat", "towers"],
        scale: (0.9, 1.25),
        ..GROUND
    },
];

pub fn piece(name: &str) -> Option<Piece> {
    let mut p = Piece::default();
    match name {
        "pump" => {
            p.add(Works, |h| {
                h.prism(&[(-1.6, -1.2), (-1.3, 1.6), (-0.7, 2.3), (0.6, 2.3), (1.1, 1.5), (1.6, -1.2)], 0.8, 0.18, 0.28, WALL);
                h.tube([1.9, -1., 0.1], [1.9, 3.1, 0.1], 0.56, 0.56, 16, PANEL);
                // The level glass shows what is in it.
                h.lamp([1.9, 1.2, 0.68], (0.07, 1.3), POISON);
                h.lamp([-0.2, 1.5, 0.81], (0.6, 0.02), CYAN);
                h.prism(&[(-4.6, -0.2), (-4.4, 0.24), (4.6, 0.24), (4.8, -0.2)], 0.26, 0.08, 0.1, PANEL);
            });
        }
        "marker" => {
            // Field stones the makers carved, one hand on each.
            p.add(Rock, |h| {
                h.prism(&[(-0.9, -1.4), (-0.74, 2.7), (-0.2, 3.5), (0.5, 3.2), (0.8, 2.4), (0.94, -1.4)], 0.42, 0.1, 0.14, SANDSTONE);
                for i in 0..6 {
                    let d = Vec2::from_angle(0.42 + i as f32 * 0.46);
                    h.tube((Vec2::new(0., 1.7) + d * 0.18).extend(0.44), (Vec2::new(0., 1.7) + d * 0.56).extend(0.44), 0.05, 0.036, 6, SHADE);
                }
                h.plate([1.7, -0.1, 0.4], [0.5, 0.4, 0.36], 0.08, SHADE);
            });
        }
        "drill" => {
            p.add(Works, |h| {
                for x in [-1.4, 1.4] {
                    h.prism(&[(x - 0.3, -1.2), (x * 0.24 - 0.1, 5.2), (x * 0.24 + 0.1, 5.2), (x + 0.3, -1.2)], 0.24, 0.05, 0.08, WALL);
                }
                h.plate([0., 5.3, 0.], [0.7, 0.22, 0.4], 0.06, PANEL);
                h.lamp([0., 5.3, 0.41], (0.4, 0.02), blink(WHITE, 0.4));
            });
            p.moving(Works, [0., 3.4, 0.], Motion::Press { drop: 1.9, period: 4.2, at: 0. }, |h| {
                h.tube([0., -2.6, 0.], [0., 1.6, 0.], 0.13, 0.13, 10, PANEL);
                h.plate([0., 0., 0.], [0.5, 0.3, 0.3], 0.07, WALL);
            });
        }
        "sprayer" => {
            // An arm that walks round its field and never misses a night.
            p.add(Works, |h| {
                for x in [-5.6, 0., 5.6] {
                    h.prism(&[(x - 0.8, -1.4), (x - 0.12, 2.9), (x + 0.12, 2.9), (x + 0.8, -1.4)], 0.18, 0.05, 0.07, WALL);
                }
                h.prism(&[(-7., 2.8), (-6.6, 3.2), (6.6, 3.2), (7., 2.8)], 0.2, 0.05, 0.08, PANEL);
                h.lamp([0., 3., 0.21], (6., 0.012), CYAN);
                for i in 0..9 {
                    let x = -5.8 + i as f32 * 1.45;
                    h.tube([x, 2.8, 0.], [x, 2.2, 0.], 0.03, 0.05, 6, WALL);
                }
            });
            p.add(Beam, |h| {
                for i in 0..9 {
                    let x = -5.8 + i as f32 * 1.45;
                    h.beam(Vec3::new(x, 2.2, 0.05), Vec3::new(x + 0.16, -0.7, 0.05), 0.06, 0.62, [0.14, 0.30, 0.09, 1.], 0.34, 0.);
                }
            });
        }
        "vats" => {
            p.add(Works, |h| {
                h.prism(&[(-7., -1.4), (-6.6, 0.7), (6.6, 0.7), (7., -1.4)], 1.8, 0.2, 0.3, WALL);
                h.lamp([0., 0.2, 1.81], (6., 0.016), CYAN);
                for i in 0..5 {
                    let x = -5. + i as f32 * 2.5;
                    h.tube([x, 0.6, 0.3], [x, 4.9, 0.3], 0.95, 0.95, 18, PANEL);
                    h.tube([x, 4.9, 0.3], [x, 5.5, 0.3], 0.95, 0.4, 18, WALL);
                    // One in five has run dry.
                    if i != 3 {
                        h.lamp([x, 2.6 - 0.2 * i as f32, 1.27], (0.2, 1.4 - 0.2 * i as f32), POISON);
                    }
                }
                h.prism(&[(-6., 5.4), (-5.8, 5.8), (5.8, 5.8), (6., 5.4)], 0.3, 0.08, 0.1, WALL);
            });
        }
        "turbine" => {
            p.add(Works, |h| {
                h.prism(&[(-0.6, -1.4), (-0.2, 12.4), (0.2, 12.4), (0.6, -1.4)], 0.3, 0.08, 0.12, PANEL);
                h.plate([0., 12.7, 0.1], [0.42, 0.34, 0.8], 0.1, WALL);
                h.lamp([0., 12.95, 0.91], (0.06, 0.05), blink(WHITE, 0.2));
            });
            p.moving(Works, [0., 12.7, 1.], Motion::Spin(-0.85), |h| {
                for i in 0..3 {
                    h.with(Transform::from_rotation(Quat::from_rotation_z(i as f32 * TAU / 3.)), |h| {
                        h.prism(&[(-0.2, 0.3), (-0.34, 1.8), (0.02, 6.4), (0.12, 6.4), (0.24, 0.3)], 0.07, 0.03, 0.04, PANEL);
                    });
                }
                h.tube([0., 0., -0.2], [0., 0., 0.2], 0.4, 0.26, 12, WALL);
            });
        }
        "farmhouse" => {
            // Someone's home. A cable runs in through the door.
            p.add(Stone, |h| {
                h.prism(&[(-3.6, -1.2), (-3.4, 2.5), (-2.4, 3.6), (-1.3, 3.3), (-1., 2.), (0.2, 1.7), (0.6, 2.9), (2.4, 2.5), (2.9, 1.1), (3.3, -1.2)], 1.6, 0.14, 0.18, SANDSTONE);
                for x in [-2.5, 1.5] {
                    h.plate([x, 1., 1.6], [0.46, 0.62, 0.06], 0.02, paint(0.03, 0.028, 0.026));
                }
                h.plate([-0.4, 0.3, 1.62], [0.6, 1.1, 0.06], 0.02, paint(0.03, 0.028, 0.026));
                h.plate([4.2, -0.2, 0.9], [0.8, 0.6, 0.7], 0.1, SHADE);
            });
            p.add(Works, |h| {
                cable(h, &[(-6., -0.6), (-3.2, -0.1), (-0.5, 0.7)], 1.75, 0.09);
                h.prism(&[(1.9, 1.), (2.1, 5.6), (2.5, 6.2), (2.8, 5.4), (3., 1.)], 0.5, 0.1, 0.16, WALL);
                h.lamp([2.45, 3.6, 0.51], (0.02, 1.3), CYAN);
            });
        }
        "harvester" => {
            // Harvests, turns, harvests. The hopper has been full for ages.
            p.moving(Works, [0.; 3], Motion::Shuttle { travel: Vec3::X * 2.4, rate: 0.16 }, |h| {
                h.prism(&[(-3.4, 0.2), (-2.8, 1.9), (-0.8, 2.9), (2.8, 3.), (3.4, 1.8), (3.2, 0.2)], 1.5, 0.3, 0.46, WALL);
                h.prism(&[(-0.4, 2.8), (0., 4.2), (2.4, 4.4), (2.8, 2.9)], 1.2, 0.2, 0.3, PANEL);
                h.lamp([-0.4, 1.7, 1.51], (1.9, 0.02), WHITE);
                h.lamp([-3., 1., 1.4], (0.12, 0.05), WHITE);
                for x in [-2., 0.4, 2.4] {
                    h.tube([x, 0., 0.9], [x, 0., 1.7], 0.95, 0.95, 18, WALL);
                    h.tube([x, 0., 1.7], [x, 0., 1.76], 0.5, 0.44, 12, PANEL);
                }
                h.prism(&[(-5.2, -0.5), (-4.6, 0.7), (-3.2, 0.9), (-3.2, -0.2)], 2.2, 0.1, 0.16, PANEL);
            });
        }
        "greenhouse" | "greenhouses" => {
            // Grow light behind ribbed glass. What grows is not for eating.
            let far = name == "greenhouses";
            let (n, w) = if far { (3, 3.9) } else { (1, 5.6) };
            for k in 0..n {
                let x = (k as f32 - (n - 1) as f32 * 0.5) * 8.4;
                p.add(Works, |h| {
                    h.with(Transform::from_xyz(x, 0., -(k as f32) * 1.6), |h| {
                        h.plate([0., -0.7, 0.], [w + 0.3, 1.1, 2.6], 0.12, WALL);
                        let arch: Vec<(f32, f32)> = (0..=8)
                            .map(|i| {
                                let a = PI * (1. - i as f32 / 8.);
                                (a.cos() * w, 0.3 + a.sin() * w * 0.62)
                            })
                            .collect();
                        h.prism(&arch, 2.3, 0.05, 0.08, paint(0.045, 0.075, 0.062));
                        for pair in arch.windows(2) {
                            h.tube([pair[0].0, pair[0].1, 2.4], [pair[1].0, pair[1].1, 2.4], 0.1, 0.1, 6, PANEL);
                        }
                        for i in 1..6 {
                            let u = i as f32 / 3. - 1.;
                            let top = 0.3 + (1. - u * u).max(0.).sqrt() * w * 0.62;
                            h.tube([u * w, 0.3, 2.42], [u * w, top, 2.42], 0.05, 0.05, 5, PANEL);
                        }
                        for (y, span) in [(0.62, 0.92), (1.3, 0.84), (1.98, 0.7)] {
                            h.lamp([0., y, 2.34], (w * span, 0.05), glow(0.62, 1.15, 0.66));
                        }
                    });
                });
            }
        }
        "silos" => {
            p.add(Works, |h| {
                for (i, x) in [-8.4, -4.2, 0., 4.2, 8.4].into_iter().enumerate() {
                    let top = [9.5, 11.5, 11.5, 9., 11.5][i];
                    h.tube([x, -2., 0.], [x, top, 0.], 1.85, 1.85, 24, if i % 2 == 0 { PANEL } else { WALL });
                    h.tube([x, top, 0.], [x, top + 1.3, 0.], 1.85, 0.3, 24, WALL);
                    h.lamp([x, top - 2., 1.86], (0.05, 1.4), if i == 3 { POISON } else { CYAN });
                }
                h.prism(&[(-9.6, 13.), (-9.3, 13.6), (9.3, 13.6), (9.6, 13.)], 0.5, 0.1, 0.14, WALL);
                h.prism(&[(9.2, -2.), (9.6, 15.), (10.8, 15.), (11.4, -2.)], 0.9, 0.16, 0.24, WALL);
                lights(h, (9.9, 1.), (2, 12), (0.4, 0.9), 0.91, 510, CYAN);
            });
        }
        "refinery" => {
            p.add(Works, |h| {
                h.prism(&[(-10., -2.), (-9.4, 3.2), (-5., 4.2), (9., 4.2), (10., -2.)], 3., 0.5, 0.8, WALL);
                for (x, top, r) in [(-7., 13., 0.9), (-4.2, 16.5, 1.1), (-1.2, 12., 0.8)] {
                    h.tube([x, 3., 0.], [x, top, 0.], r, r * 0.9, 18, PANEL);
                    for k in 1..4 {
                        let y = 3. + (top - 3.) * k as f32 / 4.;
                        h.tube([x, y, 0.], [x, y + 0.22, 0.], r * 1.35, r * 1.35, 18, WALL);
                    }
                    h.lamp([x, top - 0.5, r], (0.2, 0.05), blink(WHITE, x * 0.17));
                }
                for (x, r) in [(3.4, 2.5), (8., 2.2)] {
                    h.tube([x, 3.4, 0.], [x, 5.6, 0.], r * 0.98, r, 24, PANEL);
                    h.tube([x, 5.6, 0.], [x, 7., 0.], r, r * 0.36, 24, WALL);
                    h.lamp([x, 5., r + 0.02], (0.06, 0.8), POISON);
                }
                lights(h, (-8.8, 0.), (30, 3), (0.6, 0.6), 3.01, 540, CYAN);
            });
            for (x, top) in [(-7., 13.), (-4.2, 16.5)] {
                p.stacks.push((Vec3::new(x, top, 0.), 17.));
            }
        }
        "mast" => {
            // It tells every machine on the plain what to do.
            p.add(Works, |h| {
                h.prism(&[(-2.8, -2.), (-0.5, 9.), (-0.2, 25.), (0.2, 25.), (0.5, 9.), (2.8, -2.)], 0.8, 0.2, 0.3, WALL);
                h.lamp([0., 15., 0.82], (0.025, 8.), CYAN);
                for (y, w) in [(12., 3.2), (17., 2.4), (21., 1.7)] {
                    h.prism(&[(-w, y), (-w * 0.8, y + 0.7), (w * 0.8, y + 0.7), (w, y)], 0.5, 0.1, 0.16, PANEL);
                    h.lamp([w * 0.9, y + 0.35, 0.51], (0.07, 0.07), blink(WHITE, y * 0.09));
                }
            });
        }
        "cloud_mill" => {
            // Where the green sky is made.
            p.add(Works, |h| {
                for (x, top) in [(-6., 19.), (6., 23.)] {
                    h.prism(&[(x - 5., -6.), (x - 2.6, top), (x + 2.6, top), (x + 5., -6.)], 4., 0.6, 1., WALL);
                    h.lamp([x, top - 1.2, 4.05], (2.2, 0.09), POISON);
                    lights(h, (x - 2.4, 0.), (6, 9), (0.9, 1.1), 4.05, 570, CYAN);
                }
                h.prism(&[(-11., -6.), (-10., 4.), (10., 4.), (11., -6.)], 5., 0.8, 1.2, WALL);
            });
            for (x, top) in [(-6., 19.), (6., 23.)] {
                p.stacks.push((Vec3::new(x, top - 1., 1.), 34.));
            }
        }
        _ => return desert::piece(name),
    }
    Some(p)
}

//! Open Sea: rigs that drill for nobody, and the heads of the drowned kings.

use super::*;

/// How high the water stands far out.
const SEA: Base = Base::Height(-5.5, -5.5);

pub const ROWS: [Row; 4] = [
    Row {
        z: (-13., -17.),
        spacing: 27.,
        order: &["buoy", "stump", "gauge", "buoy", "hulk", "gauge", "stump"],
        scale: (0.9, 1.1),
        base: SEA,
        ..GROUND
    },
    Row {
        z: (-30., -36.),
        spacing: 42.,
        order: &["rig", "king", "farm", "rig", "carrier", "farm", "king"],
        scale: (0.95, 1.15),
        base: SEA,
        ..GROUND
    },
    Row {
        z: (-54., -64.),
        spacing: 50.,
        order: &["sunk_city", "rig", "platform", "sunk_city", "carrier"],
        scale: (1.05, 1.3),
        base: SEA,
        ..GROUND
    },
    Row {
        z: (-88., -104.),
        spacing: 64.,
        parallax: 0.5,
        order: &["platform", "needle", "sunk_city", "bastion"],
        scale: (1.1, 1.4),
        base: SEA,
        ..GROUND
    },
];

pub fn piece(name: &str) -> Option<Piece> {
    let mut p = Piece::default();
    match name {
        "buoy" => {
            p.moving(Works, [0.; 3], Motion::Swing { amp: 0.09, rate: 0.9 }, |h| {
                h.tube([0., -0.8, 0.], [0., 0.6, 0.], 1.1, 0.9, 12, WALL);
                h.prism(&[(-0.5, 0.5), (-0.14, 3.2), (0.14, 3.2), (0.5, 0.5)], 0.3, 0.05, 0.08, PANEL);
                h.lamp([0., 1.7, 0.31], (0.03, 0.8), CYAN);
                h.plate([0., 3.4, 0.], [0.16, 0.16, 0.16], 0.03, blink(WHITE, 0.2));
            });
        }
        "stump" => {
            // The last arch of something that goes a long way down.
            p.add(Rock, |h| {
                h.with(Transform::from_xyz(0., -1., 0.).with_rotation(Quat::from_rotation_z(0.13)), |h| {
                    for x in [-2.2, 2.2] {
                        h.with(Transform::from_xyz(x, -1., 0.), |h| column(h, 4.4, 0.5));
                    }
                    h.plate([0.3, 3.8, 0.], [3.2, 0.36, 0.8], 0.08, SANDSTONE);
                    h.plate([-1., 4.5, 0.], [1.3, 0.3, 0.7], 0.08, SHADE);
                });
            });
        }
        "gauge" => {
            p.add(Works, |h| {
                for x in [-1., 1.] {
                    h.tube([x * 1.4, -2., 0.], [x * 0.6, 4., 0.], 0.16, 0.13, 8, PANEL);
                }
                h.plate([0., 4.2, 0.], [1.3, 0.3, 0.8], 0.08, WALL);
                h.lamp([0., 4.2, 0.81], (0.9, 0.03), CYAN);
            });
            p.moving(Works, [0., 4.6, 0.], Motion::Scan { amp: 1., rate: 0.4 }, |h| {
                h.prism(&[(-0.9, 0.), (-0.8, 0.8), (0.8, 0.8), (0.9, 0.)], 0.1, 0.03, 0.05, PANEL);
            });
        }
        "hulk" => {
            p.add(Works, |h| {
                h.with(Transform::from_xyz(0., -0.6, 0.).with_rotation(Quat::from_rotation_z(0.42)), |h| {
                    h.prism(&[(-5., 0.4), (-3.6, -1.4), (3., -1.4), (3.4, 0.6), (-1.6, 0.3)], 1.2, 0.2, 0.3, WALL);
                    h.prism(&[(0.2, 0.4), (0.6, 2.), (1.8, 2.), (2.2, 0.5)], 0.7, 0.12, 0.16, PANEL);
                });
            });
        }
        "rig" => {
            // It found the bottom of the sea long ago and kept going.
            p.add(Works, |h| {
                for (x, z) in [(-4.6, 2.), (4.6, 2.), (-3.6, -2.), (3.6, -2.)] {
                    h.tube([x * 1.1, -4., z], [x, 5., z], 0.62, 0.5, 12, PANEL);
                }
                for y in [1., 3.2] {
                    h.tube([-4.8, y, 2.], [4.8, y + 1.2, 2.], 0.13, 0.13, 6, WALL);
                    h.tube([4.8, y, 2.], [-4.8, y + 1.2, 2.], 0.13, 0.13, 6, WALL);
                }
                h.prism(&[(-7., 4.8), (-6.4, 6.4), (6.4, 6.4), (7., 4.8)], 3.2, 0.3, 0.5, WALL);
                h.lamp([0., 5.6, 3.21], (5.8, 0.04), CYAN);
                h.prism(&[(-5.8, 6.4), (-5.6, 9.2), (-3., 9.8), (-2.4, 6.4)], 2., 0.2, 0.3, PANEL);
                lights(h, (-5.2, 6.9), (6, 4), (0.44, 0.5), 2.01, 1100, CYAN);
                // The derrick.
                for s in [-1., 1.] {
                    h.tube([1.4 + s * 1.7, 6.4, 0.6], [1.4 + s * 0.4, 16., 0.6], 0.16, 0.12, 6, PANEL);
                }
                for k in 0..5 {
                    let y = 7.6 + k as f32 * 1.8;
                    let w = 1.6 - k as f32 * 0.24;
                    h.tube([1.4 - w, y, 0.6], [1.4 + w, y + 1.2, 0.6], 0.08, 0.08, 5, WALL);
                }
                h.plate([1.4, 16.2, 0.6], [0.7, 0.24, 0.5], 0.06, WALL);
                h.lamp([1.4, 16.6, 0.6], (0.1, 0.1), blink(WHITE, 0.1));
                h.tube([5.4, 6.4, 0.], [6.6, 11., 0.], 0.2, 0.16, 8, PANEL);
            });
            p.moving(Works, [1.4, 12., 0.7], Motion::Press { drop: 3.6, period: 6.4, at: 0.3 }, |h| {
                h.plate(Vec3::ZERO, [0.5, 0.5, 0.4], 0.08, PANEL);
                h.tube([0., 0., 0.], [0., -5., 0.], 0.12, 0.12, 8, WALL);
                h.lamp([0., 0., 0.41], (0.3, 0.04), WHITE);
            });
            p.stacks.push((Vec3::new(6.6, 11., 0.), 13.));
        }
        "king" => {
            // A colossus up to its chest. It looked over a valley once.
            p.add(Rock, |h| {
                h.with(Transform::from_xyz(0., -1.4, 0.).with_scale(Vec3::splat(1.7)), |h| guardian(h, true));
            });
            p.add(Works, |h| {
                cable(h, &[(-12., 2.), (-3., 5.6), (3., 5.4), (12., 1.6)], 2.6, 0.12);
            });
        }
        "farm" => {
            p.add(Works, |h| {
                for (x, top) in [(-5., 10.), (4., 13.)] {
                    h.tube([x, -3., 0.], [x, top, 0.], 0.44, 0.2, 10, PANEL);
                    h.plate([x, top + 0.2, 0.2], [0.36, 0.3, 0.8], 0.08, WALL);
                    h.lamp([x, top + 0.4, 1.01], (0.07, 0.05), blink(WHITE, x * 0.1));
                }
            });
            for (x, top, rate) in [(-5., 10., -1.1), (4., 13., -0.8)] {
                p.moving(Works, [x, top + 0.2, 1.1], Motion::Spin(rate), |h| {
                    for i in 0..3 {
                        h.with(Transform::from_rotation(Quat::from_rotation_z(i as f32 * TAU / 3.)), |h| {
                            h.prism(&[(-0.18, 0.3), (-0.3, 1.6), (0.02, 5.4), (0.12, 5.4), (0.2, 0.3)], 0.07, 0.03, 0.04, PANEL);
                        });
                    }
                });
            }
        }
        "carrier" => {
            p.moving(Works, [0.; 3], Motion::Shuttle { travel: Vec3::X * 3., rate: 0.05 }, |h| {
                h.prism(&[(-13., 2.6), (-10., -1.6), (11., -1.6), (12.4, 2.6)], 2.6, 0.3, 0.5, WALL);
                h.plate([-0.4, 2.8, 0.], [12.6, 0.22, 3.2], 0.05, PANEL);
                h.lamp([-0.4, 2.8, 3.21], (12., 0.05), CYAN);
                h.prism(&[(4., 3.), (4.4, 6.2), (6., 7.4), (7.4, 7.2), (8., 3.)], 1., 0.2, 0.3, WALL);
                h.lamp([6., 5.6, 1.01], (1., 0.08), WHITE);
                h.prism(&[(6., 7.2), (6.4, 10.), (6.7, 10.), (7., 7.2)], 0.24, 0.05, 0.07, PANEL);
                for i in 0..5 {
                    let x = -10. + i as f32 * 2.6;
                    h.prism(&[(x - 0.8, 3.), (x - 0.2, 3.5), (x + 0.6, 3.6), (x + 0.9, 3.)], 0.5, 0.1, 0.16, WALL);
                }
            });
        }
        "sunk_city" => {
            p.add(Stone, |h| {
                for i in 0..7 {
                    let x = i as f32 * 3.4 - 10.2;
                    let tall = 3. + 9. * chance(i, 1110);
                    let lean = 0.24 * (chance(i, 1111) - 0.5);
                    h.with(Transform::from_xyz(x, 0., 2. * (chance(i, 1112) - 0.5)).with_rotation(Quat::from_rotation_z(lean)), |h| {
                        h.plate([0., tall * 0.5 - 2., 0.], [1.2 + 0.4 * chance(i, 1113), tall * 0.5 + 2., 1.2], 0.1, if i % 2 == 0 { SHADE } else { SANDSTONE });
                    });
                }
            });
            p.add(Works, |h| {
                h.tube([-12., 4., 1.8], [12., 5., 1.8], 0.3, 0.3, 10, PANEL);
                h.lamp([0., 4.9, 2.11], (10., 0.05), CYAN);
            });
        }
        "platform" => {
            // A data centre on stilts, drinking the sea.
            p.add(Works, |h| {
                for x in [-9., -3., 3., 9.] {
                    h.tube([x, -4., 1.], [x, 5., 1.], 0.8, 0.8, 12, PANEL);
                }
                h.prism(&[(-12., 4.6), (-11.4, 7.), (-8., 7.), (-7.4, 15.), (2., 15.), (3., 11.), (10.4, 11.), (12., 4.6)], 4., 0.4, 0.6, WALL);
                lights(h, (-6.8, 7.4), (12, 8), (0.72, 0.84), 4.01, 1120, CYAN);
                lights(h, (3.4, 7.), (9, 4), (0.72, 0.84), 4.01, 1121, CYAN);
                h.lamp([0., 5.6, 4.01], (10.6, 0.05), WHITE);
            });
            p.stacks.push((Vec3::new(6., 11., 0.), 15.));
        }
        _ => return desert::piece(name),
    }
    Some(p)
}

//! Veyra: the capital, gutted and filled with servers. The advertising is
//! still running.

use super::*;

pub const ROWS: [Row; 5] = [
    Row {
        z: (-6.5, -10.),
        spacing: 10.,
        order: &["trunk", "statue", "vent", "fountain", "trunk", "kiosk", "vent", "statue", "kiosk"],
        scale: (0.9, 1.1),
        ..GROUND
    },
    Row {
        z: (-13., -16.),
        spacing: 26.,
        order: &["screen", "news", "screen", "chart"],
        scale: (0.9, 1.2),
        base: Base::Height(3.5, 8.),
        turn: 0.35,
        ..GROUND
    },
    Row {
        z: (-29., -36.),
        spacing: 20.,
        order: &["library", "coolers", "exchange", "temple", "coolers", "library", "racks"],
        scale: (0.95, 1.2),
        ..GROUND
    },
    Row {
        z: (-52., -62.),
        spacing: 27.,
        order: &["megablock", "data_centre", "megablock", "foundry"],
        scale: (1., 1.25),
        ..GROUND
    },
    Row {
        z: (-88., -104.),
        spacing: 34.,
        parallax: 0.5,
        order: &["towers", "needle", "bastion", "towers", "ziggurat"],
        scale: (1., 1.3),
        ..GROUND
    },
];

/// A pane of light with something written on it.
fn pane(p: &mut Piece, w: f32, hgt: f32, ink: impl FnOnce(&mut Hull)) {
    p.add(Works, |h| {
        for y in [-hgt, hgt] {
            h.plate([0., y, 0.], [w, 0.07, 0.1], 0.02, WALL);
            h.lamp([0., y, 0.101], (w * 0.96, 0.015), CYAN);
        }
        // Something has to hold it up.
        h.prism(&[(-w * 0.3, hgt), (-w * 0.2, hgt + 0.5), (w * 0.2, hgt + 0.5), (w * 0.3, hgt)], 0.4, 0.06, 0.1, PANEL);
        ink(h);
    });
    p.add(Beam, |h| {
        h.beam(Vec3::new(0., -hgt, 0.), Vec3::new(0., hgt, 0.), w, w, [0.05, 0.36, 0.5, 1.], 0.3, 0.14);
    });
}

pub fn piece(name: &str) -> Option<Piece> {
    let mut p = Piece::default();
    match name {
        "trunk" => {
            // A bundle of cable as thick as a street was wide.
            p.add(Works, |h| {
                for (i, (y, z, r)) in [(0., 0.5, 0.42), (0.1, -0.5, 0.5), (0.7, 0., 0.4), (-0.3, 1.2, 0.32)].into_iter().enumerate() {
                    h.tube([-4.8, y, z], [4.8, y, z], r, r, 12, if i % 2 == 0 { WALL } else { PANEL });
                }
                for x in [-3.6, 0., 3.6] {
                    h.prism(&[(x - 0.36, -1.4), (x - 0.24, 1.3), (x + 0.24, 1.3), (x + 0.36, -1.4)], 1.7, 0.08, 0.12, PANEL);
                    h.lamp([x, 0.7, 1.71], (0.04, 0.3), CYAN);
                }
            });
        }
        "statue" => {
            p.add(Rock, |h| {
                h.plate([0., -0.5, 0.], [1.5, 0.9, 1.2], 0.1, SHADE);
                h.with(Transform::from_xyz(0., 1.6, 0.).with_scale(Vec3::splat(0.42)), hand);
            });
        }
        "vent" => {
            p.add(Works, |h| {
                h.prism(&[(-1.7, -1.4), (-1.5, 1.2), (1.5, 1.2), (1.7, -1.4)], 1.1, 0.14, 0.2, WALL);
                h.ring(0.86, 0.09, 1.2, 0., TAU, PANEL);
                h.lamp([0., -0.95, 1.12], (1.2, 0.02), CYAN);
            });
            p.moving(Works, [0., 0., 1.14], Motion::Spin(4.4), |h| {
                for i in 0..5 {
                    h.with(Transform::from_rotation(Quat::from_rotation_z(i as f32 * TAU / 5.)), |h| {
                        h.prism(&[(0.1, -0.06), (0.76, -0.2), (0.76, 0.12), (0.1, 0.08)], 0.02, 0.01, 0.01, PANEL);
                    });
                }
            });
            p.add(Beam, |h| {
                h.beam(Vec3::new(0., 1.1, 0.), Vec3::new(0.7, 4.6, 0.), 0.7, 1.5, [0.20, 0.26, 0.30, 1.], 0.26, 0.);
            });
        }
        "fountain" => {
            p.add(Stone, |h| {
                h.tube([0., -1., 0.], [0., 0.1, 0.], 2.5, 2.4, 16, SANDSTONE);
                h.tube([0., 0.1, 0.], [0., 1.9, 0.], 0.5, 0.36, 10, SHADE);
                h.tube([0., 1.9, 0.], [0., 2.2, 0.], 0.5, 1.4, 14, SANDSTONE);
                h.plate([1.9, 0.3, 1.3], [0.5, 0.3, 0.36], 0.08, SHADE);
            });
            p.add(Works, |h| cable(h, &[(-4., -0.3), (-1.2, 0.5), (-0.1, 2.4), (0.5, 2.6)], 0.5, 0.08));
        }
        "kiosk" => {
            p.add(Works, |h| {
                h.prism(&[(-0.9, -1.2), (-0.7, 2.7), (-0.3, 3.2), (0.8, 3.), (0.9, -1.2)], 0.5, 0.12, 0.18, WALL);
                h.lamp([0., 1.8, 0.51], (0.5, 0.7), glow(0.03, 0.26, 0.36));
                for i in 0..4 {
                    h.lamp([-0.12 + 0.05 * i as f32, 2.24 - i as f32 * 0.26, 0.52], (0.32 - 0.05 * i as f32, 0.03), CYAN);
                }
            });
        }
        "screen" => pane(&mut p, 2.3, 1.4, |h| {
            // Six hands around a sun: whatever it was, it was on sale.
            h.with(Transform::from_xyz(-1.2, 0., 0.08), |h| {
                h.ring(0.46, 0.03, 0.01, 0., TAU, CYAN);
            });
            for i in 0..6 {
                let d = Vec2::from_angle(i as f32 * TAU / 6.) * 0.76;
                h.lamp([-1.2 + d.x, d.y, 0.08], (0.05, 0.05), WHITE);
            }
            for (i, w) in [0.9, 0.62, 0.8, 0.4].into_iter().enumerate() {
                h.lamp([0.2 + w * 0.9, 0.66 - i as f32 * 0.42, 0.08], (w * 0.9, 0.055), CYAN.map(|c| c * 0.7));
            }
        }),
        "news" => pane(&mut p, 1.2, 2.3, |h| {
            for i in 0..11 {
                let w = 0.5 + 0.45 * chance(i, 750);
                h.lamp([w - 1., 1.8 - i as f32 * 0.35, 0.08], (w, 0.05), if i == 0 { WHITE } else { CYAN.map(|c| c * 0.6) });
            }
        }),
        "chart" => pane(&mut p, 2.1, 1.2, |h| {
            // Occupancy, by century.
            for i in 0..13 {
                let tall = 0.9 * (1. - i as f32 / 12.).powi(2) + 0.02;
                h.lamp([-1.8 + i as f32 * 0.3, tall - 0.9, 0.08], (0.09, tall), if i == 12 { WHITE } else { CYAN.map(|c| c * 0.7) });
            }
        }),
        "library" => {
            // The columns were kept, since they carry the roof over the racks.
            p.add(Stone, |h| {
                h.plate([0., -0.8, 0.], [8., 1., 3.], 0.1, SHADE);
                for i in 0..6 {
                    if i == 4 {
                        continue;
                    }
                    h.with(Transform::from_xyz(i as f32 * 2.7 - 6.75, 0.2, 2.), |h| column(h, 6., 0.46));
                }
                h.prism(&[(-8.2, 6.5), (-8.2, 7.3), (0., 9.8), (3.4, 8.7), (3.6, 7.6), (4.6, 7.4), (4.4, 6.5)], 2.8, 0.1, 0.12, SANDSTONE);
            });
            p.add(Works, |h| {
                for i in 0..5 {
                    let x = i as f32 * 2.7 - 5.4;
                    h.plate([x, 2.9, 0.], [1.1, 2.9, 0.9], 0.08, WALL);
                    lights(h, (x - 0.76, 0.7), (4, 10), (0.5, 0.5), 0.91, 760 + i as u32, CYAN);
                }
                h.prism(&[(4.6, 0.), (4.8, 11.4), (6.4, 12.4), (7.2, 11.), (7.4, 0.)], 1.6, 0.2, 0.3, PANEL);
                h.lamp([6., 6.6, 1.61], (0.03, 4.4), WHITE);
            });
        }
        "coolers" => {
            p.add(Works, |h| {
                h.prism(&[(-8., -2.), (-7.6, 4.4), (7.6, 4.4), (8., -2.)], 2.4, 0.3, 0.4, WALL);
                for x in [-5., 0., 5.] {
                    h.with(Transform::from_xyz(x, 2., 0.), |h| {
                        h.ring(1.8, 0.2, 2.55, 0., TAU, PANEL);
                    });
                }
                h.lamp([0., -0.4, 2.41], (7.2, 0.03), CYAN);
                h.prism(&[(-7.6, 4.4), (-7., 5.4), (7., 5.4), (7.6, 4.4)], 1.4, 0.2, 0.3, PANEL);
            });
            for (i, x) in [-5., 0., 5.].into_iter().enumerate() {
                p.moving(Works, [x, 2., 2.44], Motion::Spin([2.1, -1.6, 2.6][i]), |h| {
                    for k in 0..7 {
                        h.with(Transform::from_rotation(Quat::from_rotation_z(k as f32 * TAU / 7.)), |h| {
                            h.prism(&[(0.2, -0.1), (1.58, -0.4), (1.58, 0.2), (0.2, 0.12)], 0.03, 0.02, 0.02, PANEL);
                        });
                    }
                    h.tube([0., 0., -0.1], [0., 0., 0.2], 0.4, 0.3, 10, WALL);
                });
            }
            p.stacks.push((Vec3::new(-3., 5.4, 0.), 11.));
        }
        "exchange" => {
            p.add(Works, |h| {
                h.prism(&[(-4., -2.), (-1.4, 6.), (1.4, 6.), (4., -2.)], 1.8, 0.3, 0.4, WALL);
                h.lamp([0., 2.4, 1.81], (0.04, 2.8), CYAN);
            });
            p.moving(Works, [0., 7.6, 0.4], Motion::Scan { amp: 0.6, rate: 0.2 }, |h| {
                h.tube([0., 0., 0.], [0., 0.4, 1.5], 4.6, 4.9, 26, PANEL);
                h.with(Transform::from_xyz(0., 0.42, 1.52), |h| {
                    h.ring(3.4, 0.05, 0.03, 0., TAU, CYAN);
                    h.ring(1.6, 0.04, 0.03, 0., TAU, CYAN);
                });
                h.tube([0., 0.4, 1.5], [0., 1., 4.2], 0.14, 0.05, 6, WALL);
            });
        }
        "megablock" => {
            p.add(Works, |h| {
                h.prism(&[(-11., -3.), (-11., 12.), (-8.4, 17.), (-3., 17.), (-1.6, 11.), (4., 11.), (5., 21.), (10.4, 21.), (11., -3.)], 4., 0.3, 0.5, WALL);
                lights(h, (-9.6, 1.), (9, 16), (0.76, 0.86), 4.01, 780, CYAN);
                lights(h, (5.6, 1.), (6, 21), (0.8, 0.88), 4.01, 790, CYAN);
                h.lamp([-2., 6.6, 4.01], (0.05, 4.), WHITE);
                h.lamp([4.5, 9., 4.01], (0.05, 6.4), WHITE);
            });
        }
        _ => return desert::piece(name),
    }
    Some(p)
}

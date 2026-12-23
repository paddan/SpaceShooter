//! Crown of Ash: a steelworks that boils the mountain. It has orders for a
//! war that ended when there was nobody left to lose it.

use super::*;

/// Steel that has not set. Dull, so it is never taken for an enemy.
const MOLTEN: Tone = glow(1.15, 0.27, 0.035);

pub const ROWS: [Row; 4] = [
    Row {
        z: (-9., -12.),
        spacing: 14.,
        order: &["pipes", "half_king", "slag", "bollards", "columns", "pipes", "slag"],
        scale: (0.9, 1.1),
        ..GROUND
    },
    Row {
        z: (-18., -24.),
        spacing: 23.,
        order: &["ladle", "mill", "temple", "converter", "ladle", "gantry", "mill"],
        scale: (0.95, 1.15),
        ..GROUND
    },
    Row {
        z: (-38., -48.),
        spacing: 30.,
        order: &["furnace", "coolers", "stacks", "furnace", "stacks"],
        scale: (1., 1.25),
        ..GROUND
    },
    Row {
        z: (-84., -104.),
        spacing: 44.,
        parallax: 0.5,
        order: &["stacks", "bastion", "furnace", "needle"],
        scale: (1.2, 1.6),
        ..GROUND
    },
];

pub fn piece(name: &str) -> Option<Piece> {
    let mut p = Piece::default();
    match name {
        "pipes" => {
            p.add(Works, |h| {
                for (y, z, r) in [(0.7, 0.3, 0.5), (1.9, -0.2, 0.34)] {
                    h.tube([-5.6, y, z], [5.6, y, z], r, r, 14, PANEL);
                    for k in 0..4 {
                        let x = k as f32 * 3.4 - 5.1;
                        h.tube([x - 0.14, y, z], [x + 0.14, y, z], r * 1.26, r * 1.26, 14, WALL);
                    }
                }
                for x in [-3.4, 3.4] {
                    h.prism(&[(x - 0.5, -1.4), (x - 0.3, 2.4), (x + 0.3, 2.4), (x + 0.5, -1.4)], 0.8, 0.08, 0.12, WALL);
                }
                h.lamp([0., 0.7, 0.81], (2.2, 0.03), WHITE);
            });
        }
        "half_king" => {
            // Cast into the lake up to the ribs.
            p.add(Rock, |h| {
                h.with(Transform::from_xyz(0., -2.6, 0.).with_rotation(Quat::from_rotation_z(0.22)), |h| guardian(h, true));
            });
        }
        "slag" => {
            p.add(Rock, |h| {
                for i in 0..5 {
                    let x = i as f32 * 1.3 - 2.6;
                    let top = 0.6 + 1.9 * chance(i, 1300);
                    h.prism(&[(x - 1.1, -0.8), (x - 0.5, top * 0.8), (x + 0.1, top), (x + 0.7, top * 0.5), (x + 1.2, -0.8)], 0.9 + 0.5 * chance(i, 1301), 0.3, 0.4, paint(0.10, 0.085, 0.082));
                }
            });
        }
        "bollards" => {
            p.add(Works, |h| {
                for i in 0..4 {
                    let x = i as f32 * 2. - 3.;
                    h.tube([x, -1., 0.], [x, 1.4, 0.], 0.36, 0.3, 10, WALL);
                    h.lamp([x, 1.1, 0.33], (0.12, 0.04), WHITE);
                }
                cable(h, &[(-3., 1.1), (-1., 1.1), (1., 1.1), (3., 1.1)], 0., 0.07);
            });
        }
        "ladle" => {
            // A crucible crosses overhead, tips, and goes back for more.
            p.add(Works, |h| {
                for x in [-8., 8.] {
                    h.prism(&[(x - 0.9, -2.), (x - 0.6, 12.), (x + 0.6, 12.), (x + 0.9, -2.)], 1., 0.1, 0.16, WALL);
                    h.lamp([x, 5., 1.01], (0.04, 3.4), CYAN);
                }
                h.prism(&[(-9., 11.8), (-8.6, 13.2), (8.6, 13.2), (9., 11.8)], 1.2, 0.14, 0.2, PANEL);
                h.lamp([0., 12.5, 1.21], (7.6, 0.03), WHITE);
            });
            p.moving(Works, [0., 11.6, 0.], Motion::Shuttle { travel: Vec3::X * 5., rate: 0.11 }, |h| {
                h.plate([0., 0., 0.], [1.3, 0.3, 1.1], 0.06, WALL);
                for x in [-1.7, 1.7] {
                    h.tube([x * 0.6, 0., 0.], [x, -4.4, 0.], 0.07, 0.07, 6, PANEL);
                }
                h.tube([0., -7.2, 0.], [0., -4.2, 0.], 1.3, 1.8, 14, WALL);
                h.tube([0., -4.3, 0.], [0., -4.1, 0.], 1.95, 1.95, 14, PANEL);
                h.tube([0., -4.16, 0.], [0., -4.06, 0.], 1.6, 1.6, 14, MOLTEN);
                h.lamp([0., -5.9, 1.66], (0.5, 0.03), MOLTEN);
            });
        }
        "mill" => {
            p.add(Works, |h| {
                h.prism(&[(-8., -1.6), (-7.8, 1.4), (7.8, 1.4), (8., -1.6)], 1.6, 0.1, 0.16, WALL);
                h.prism(&[(-2.4, 1.2), (-2., 6.4), (2., 6.4), (2.4, 1.2)], 1.1, 0.14, 0.2, PANEL);
                h.plate([0., 3., 1.12], [1.5, 1.1, 0.02], 0., paint(0.012, 0.013, 0.015));
                h.lamp([0., 5.6, 1.13], (1.4, 0.04), CYAN);
                h.lamp([0., -0.2, 1.62], (7., 0.03), WHITE);
            });
            for i in 0..4 {
                p.moving(Works, [-7.6, 1.8, 1.3], Motion::Belt { length: 15.2, speed: 1.5, at: i as f32 * 0.25 }, |h| {
                    h.plate(Vec3::ZERO, [1.2, 0.2, 0.5], 0.05, MOLTEN);
                });
            }
            p.moving(Works, [0., 4.6, 1.3], Motion::Press { drop: 1.5, period: 2.5, at: 0. }, |h| {
                h.plate([0., 0., 0.], [1.2, 0.7, 0.6], 0.08, PANEL);
                h.tube([0., 0.6, 0.], [0., 3.4, 0.], 0.24, 0.24, 10, WALL);
            });
        }
        "converter" => {
            p.add(Works, |h| {
                for x in [-3., 3.] {
                    h.prism(&[(x - 1.2, -1.6), (x - 0.5, 5.), (x + 0.5, 5.), (x + 1.2, -1.6)], 1.2, 0.14, 0.2, WALL);
                }
                h.lamp([-3., 2., 1.21], (0.04, 1.8), CYAN);
                h.lamp([3., 2., 1.21], (0.04, 1.8), CYAN);
            });
            p.moving(Works, [0., 4.6, 0.], Motion::Swing { amp: 0.7, rate: 0.24 }, |h| {
                h.tube([0., -2.6, 0.], [0., 1., 0.], 1.5, 2., 14, PANEL);
                h.tube([0., 1., 0.], [0., 2.9, 0.], 2., 1.1, 14, WALL);
                h.tube([0., 2.86, 0.], [0., 2.94, 0.], 0.86, 0.86, 14, MOLTEN);
                h.plate([0., 0., 0.], [2.9, 0.3, 0.3], 0.06, WALL);
            });
            p.stacks.push((Vec3::new(0., 7.6, 0.), 8.));
        }
        "gantry" => {
            p.add(Works, |h| {
                for x in [-7., 7.] {
                    h.tube([x - 1., -2., 0.], [x, 10., 0.], 0.24, 0.2, 8, PANEL);
                    h.tube([x + 1., -2., 0.], [x, 10., 0.], 0.24, 0.2, 8, PANEL);
                }
                h.plate([0., 10.4, 0.], [9., 0.5, 0.7], 0.1, WALL);
                h.lamp([0., 10.4, 0.71], (8.2, 0.03), CYAN);
            });
            p.moving(Works, [0., 9.8, 0.], Motion::Shuttle { travel: Vec3::X * 5.6, rate: 0.19 }, |h| {
                h.plate(Vec3::ZERO, [0.8, 0.34, 0.8], 0.06, PANEL);
                h.tube([0., 0., 0.], [0., -4.6, 0.], 0.05, 0.05, 6, WALL);
                h.plate([0., -5.2, 0.], [2.2, 0.6, 0.6], 0.08, WALL);
                h.lamp([0., -5.2, 0.61], (0.3, 0.05), WHITE);
            });
        }
        "furnace" => {
            p.add(Works, |h| {
                h.tube([0., -3., 0.], [0., 4., 0.], 4.6, 4., 18, WALL);
                h.tube([0., 4., 0.], [0., 14., 0.], 4., 2.6, 18, PANEL);
                h.tube([0., 14., 0.], [0., 17., 0.], 2.8, 2.2, 18, WALL);
                h.with(Transform::from_xyz(0., 1., 4.5), |h| {
                    h.plate(Vec3::ZERO, [1.1, 0.7, 0.05], 0., MOLTEN);
                    h.plate([0., 0.9, 0.], [1.4, 0.2, 0.2], 0.04, PANEL);
                });
                h.tube([2.6, 15.6, 0.], [7., 11., 0.], 0.7, 0.7, 12, PANEL);
                h.tube([7., 11., 0.], [7., -3., 0.], 0.9, 0.9, 12, WALL);
                h.tube([-3., -3., 2.], [-1.6, 15., 2.], 0.16, 0.16, 6, PANEL);
                for y in [6., 9., 12.] {
                    h.lamp([0., y, 4.1 - y * 0.12], (1.4, 0.05), CYAN);
                }
                h.lamp([7., 6., 0.91], (0.05, 3.), WHITE);
            });
            p.stacks.push((Vec3::new(0., 17., 0.), 17.));
        }
        "stacks" => {
            p.add(Works, |h| {
                h.prism(&[(-8., -3.), (-7.6, 4.), (7.6, 4.), (8., -3.)], 3., 0.3, 0.4, WALL);
                lights(h, (-6.6, 0.6), (18, 3), (0.72, 0.9), 3.01, 1310, CYAN);
                for (x, top) in [(-5., 17.), (-1., 20.), (3., 15.)] {
                    h.tube([x, 3., 0.], [x, top, 0.], 1.1, 0.7, 14, PANEL);
                    h.tube([x, top - 0.5, 0.], [x, top, 0.], 0.86, 0.86, 14, WALL);
                    h.lamp([x, top - 1.6, 0.9], (0.1, 0.1), blink(WHITE, x * 0.13));
                }
            });
            p.stacks.push((Vec3::new(-5., 17., 0.), 16.));
            p.stacks.push((Vec3::new(3., 15., 0.), 14.));
        }
        "coolers" => {
            p.add(Works, |h| {
                for (x, s) in [(-5., 1.), (4.6, 0.84)] {
                    for (y0, y1, r0, r1) in [(-3., 3., 4.6, 3.5), (3., 8., 3.5, 2.9), (8., 12., 2.9, 3.2)] {
                        h.tube([x, y0 * s, 0.], [x, y1 * s, 0.], r0 * s, r1 * s, 20, WALL);
                    }
                    h.lamp([x, 9. * s, 3.05 * s], (1.6 * s, 0.05), CYAN);
                }
            });
            p.stacks.push((Vec3::new(-5., 12., 0.), 18.));
            p.stacks.push((Vec3::new(4.6, 10., 0.), 15.));
        }
        _ => return desert::piece(name),
    }
    Some(p)
}

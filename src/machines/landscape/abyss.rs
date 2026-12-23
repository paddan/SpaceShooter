//! The Undertow: server halls lowered into the drowned city, where the water
//! is cold and nobody needs the light.

use super::*;

pub const ROWS: [Row; 4] = [
    Row {
        z: (-10., -13.),
        spacing: 16.,
        order: &["pod", "guard", "manifold", "arch", "pod", "vents", "manifold", "hand"],
        scale: (0.9, 1.1),
        ..GROUND
    },
    Row {
        z: (-18., -23.),
        spacing: 21.,
        order: &["hall", "basilica", "vents", "hall", "tether", "guards"],
        scale: (0.95, 1.2),
        ..GROUND
    },
    Row {
        z: (-40., -48.),
        spacing: 24.,
        order: &["stackyard", "dome", "stackyard", "data_centre"],
        scale: (1., 1.3),
        ..GROUND
    },
    Row {
        z: (-14., -18.),
        spacing: 31.,
        order: &["mains", "chandelier"],
        scale: (0.9, 1.1),
        base: Base::Height(7., 9.),
        ..GROUND
    },
];

pub fn piece(name: &str) -> Option<Piece> {
    let mut p = Piece::default();
    match name {
        "pod" => {
            // A sealed rack, warm to the touch.
            p.add(Works, |h| {
                h.tube([-2.4, 0.9, 0.], [2.4, 0.9, 0.], 1.05, 1.05, 16, WALL);
                for x in [-2.4, -0.8, 0.8, 2.4] {
                    h.tube([x - 0.12, 0.9, 0.], [x + 0.12, 0.9, 0.], 1.2, 1.2, 16, PANEL);
                }
                for x in [-1.6, 0., 1.6] {
                    h.lamp([x, 1.1, 1.06], (0.4, 0.16), CYAN.map(|c| c * 0.7));
                }
                h.plate([0., -0.4, 0.], [2.8, 0.3, 1.1], 0.08, PANEL);
            });
        }
        "guard" => {
            p.add(Rock, |h| {
                h.with(Transform::from_xyz(0., 0.2, 0.).with_rotation(Quat::from_rotation_z(-0.3)).with_scale(Vec3::splat(0.8)), |h| guardian(h, false));
            });
        }
        "guards" => {
            p.add(Rock, |h| {
                for (x, a) in [(-3.6, 0.04), (3.6, -0.12)] {
                    h.with(Transform::from_xyz(x, 0.4, 0.).with_rotation(Quat::from_rotation_z(a)).with_scale(Vec3::splat(1.2)), |h| guardian(h, true));
                }
            });
        }
        "hand" => {
            p.add(Rock, |h| {
                h.with(Transform::from_xyz(0., 0.4, 0.).with_rotation(Quat::from_rotation_z(0.24)).with_scale(Vec3::splat(0.62)), hand);
            });
        }
        "manifold" => {
            p.add(Works, |h| {
                for (y, z) in [(0.3, 0.6), (1.2, 0.), (2.1, -0.4)] {
                    h.tube([-5., y, z], [5., y, z], 0.34, 0.34, 12, PANEL);
                }
                for x in [-3.4, 0., 3.4] {
                    h.prism(&[(x - 0.4, -1.2), (x - 0.3, 2.7), (x + 0.3, 2.7), (x + 0.4, -1.2)], 1., 0.08, 0.12, WALL);
                    h.lamp([x, 1.4, 1.01], (0.04, 0.7), CYAN);
                }
            });
        }
        "arch" => {
            p.add(Stone, |h| {
                h.plate([-2.4, 1.6, 0.], [0.7, 2.6, 0.8], 0.08, SANDSTONE);
                h.plate([2.4, 1.6, 0.], [0.7, 2.6, 0.8], 0.08, SANDSTONE);
                h.plate([0.2, 4.6, 0.], [3.6, 0.46, 0.9], 0.08, SHADE);
                h.plate([0.8, 5.4, 0.], [1.4, 0.34, 0.7], 0.08, SANDSTONE);
            });
        }
        "vents" => {
            // Where the heat goes. Things gather here.
            p.add(Works, |h| {
                h.plate([0., -0.2, 0.], [3., 0.5, 1.4], 0.1, WALL);
                for x in [-1.8, 0., 1.8] {
                    h.tube([x, 0., 0.], [x, 1.5, 0.], 0.5, 0.62, 12, PANEL);
                    h.with(Transform::from_xyz(x, 1.52, 0.).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)), |h| {
                        h.ring(0.5, 0.05, 0.03, 0., TAU, CYAN);
                    });
                }
            });
            p.add(Beam, |h| {
                for x in [-1.8, 0., 1.8] {
                    h.beam(Vec3::new(x, 1.4, 0.), Vec3::new(x + 0.5, 7., 0.), 0.4, 1.2, [0.10, 0.28, 0.30, 1.], 0.34, 0.);
                }
            });
        }
        "hall" => {
            p.add(Works, |h| {
                h.prism(&[(-7., -1.4), (-6.4, 4.6), (-5.4, 5.6), (5.4, 5.6), (6.4, 4.6), (7., -1.4)], 2.4, 0.3, 0.5, WALL);
                for i in 0..5 {
                    let x = i as f32 * 2.3 - 4.6;
                    h.plate([x, 2.4, 2.4], [0.9, 1.8, 0.06], 0.03, paint(0.02, 0.026, 0.032));
                    lights(h, (x - 0.6, 0.9), (5, 8), (0.3, 0.42), 2.47, 1200 + i as u32, CYAN);
                }
                h.lamp([0., 5.1, 2.3], (4.8, 0.04), WHITE);
            });
        }
        "basilica" => {
            p.add(Stone, |h| {
                h.plate([0., -0.8, 0.], [7., 1., 2.8], 0.1, SHADE);
                for (i, top) in [6.4, 6.4, 3.1, 6.4, 6.4].into_iter().enumerate() {
                    h.with(Transform::from_xyz(i as f32 * 2.9 - 5.8, 0.2, 1.8), |h| column(h, top, 0.5));
                }
                h.plate([-4.3, 7.1, 1.], [2.4, 0.44, 1.6], 0.08, SANDSTONE);
                h.plate([4.4, 7.1, 1.], [2.3, 0.44, 1.6], 0.08, SANDSTONE);
                h.with(Transform::from_xyz(0.4, 1., 2.4).with_rotation(Quat::from_rotation_z(0.5)), |h| {
                    h.plate(Vec3::ZERO, [1.8, 0.4, 0.8], 0.08, SANDSTONE);
                });
            });
        }
        "tether" => {
            p.add(Works, |h| {
                h.plate([0., 0., 0.], [2., 0.8, 1.6], 0.14, WALL);
                h.lamp([0., 0.2, 1.61], (1.4, 0.04), CYAN);
                h.tube([0., 0.6, 0.], [2.4, 40., 0.], 0.16, 0.16, 8, PANEL);
            });
            p.moving(Works, [1.1, 14., 0.4], Motion::Shuttle { travel: Vec3::new(0.61, 10., 0.), rate: 0.16 }, |h| {
                h.plate(Vec3::ZERO, [0.7, 1., 0.6], 0.1, WALL);
                h.lamp([0., 0., 0.61], (0.4, 0.06), WHITE);
            });
        }
        "stackyard" => {
            p.add(Works, |h| {
                for i in 0..6 {
                    let x = i as f32 * 3.6 - 9.;
                    let top = 4. + 11. * chance(i, 1210);
                    h.plate([x, top * 0.5 - 1., 0.], [1.4, top * 0.5 + 1., 1.6], 0.12, if i % 2 == 0 { WALL } else { PANEL });
                    lights(h, (x - 0.9, 0.6), (4, (top / 0.9) as usize), (0.6, 0.8), 1.61, 1220 + i as u32, CYAN);
                }
            });
        }
        "dome" => {
            p.add(Stone, |h| {
                h.tube([0., -2., 0.], [0., 4., 0.], 7., 6.6, 20, SHADE);
                for k in 0..6 {
                    let (a, b) = (k as f32 * PI / 12., (k + 1) as f32 * PI / 12.);
                    h.tube([0., 4. + 6.6 * a.sin(), 0.], [0., 4. + 6.6 * b.sin(), 0.], 6.6 * a.cos(), 6.6 * b.cos(), 20, if k % 2 == 0 { SANDSTONE } else { SHADE });
                }
            });
            p.add(Works, |h| {
                h.prism(&[(3., 0.), (3.4, 14.), (5.4, 15.), (6., 0.)], 7., 0.3, 0.4, WALL);
                h.lamp([4.4, 7., 7.01], (0.06, 6.), CYAN);
            });
        }
        "mains" => {
            p.add(Works, |h| {
                for (y, r) in [(0., 0.6), (1.5, 0.4)] {
                    h.tube([-15., y, 0.], [15., y, 0.], r, r, 14, PANEL);
                    for k in 0..7 {
                        let x = k as f32 * 4.6 - 13.8;
                        h.tube([x - 0.2, y, 0.], [x + 0.2, y, 0.], r * 1.24, r * 1.24, 14, WALL);
                    }
                }
                h.lamp([0., 0., 0.61], (13., 0.03), CYAN);
                for x in [-9., 3., 11.] {
                    h.tube([x, 1.8, 0.], [x, 30., 0.], 0.07, 0.07, 6, WALL);
                }
            });
        }
        "chandelier" => {
            p.moving(Works, [0., 6., 0.], Motion::Swing { amp: 0.03, rate: 0.5 }, |h| {
                h.tube([0., 0., 0.], [0., 30., 0.], 0.08, 0.08, 6, PANEL);
                h.tube([0., -5., 0.], [0., -3., 0.], 2.6, 1.2, 12, WALL);
                h.tube([0., -3., 0.], [0., 0., 0.], 0.5, 0.3, 10, PANEL);
                h.lamp([0., -4.8, 2.5], (1.4, 0.07), WHITE);
            });
            p.add(Beam, |h| {
                h.beam(Vec3::new(0., 1., 0.4), Vec3::new(0., -13., 0.4), 2., 5.6, [0.16, 0.44, 0.50, 1.], 0.32, 0.);
            });
        }
        _ => return desert::piece(name),
    }
    Some(p)
}

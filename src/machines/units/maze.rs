//! Labyrinth: maintenance, as the AI understands the word.

use super::*;

pub const NAMES: [&str; 5] = ["key_mite", "fold_ray", "borer", "lace_worm", "facet"];

pub fn unit(name: &str) -> Option<Unit> {
    Some(match name {
        // Mite: small enough for the ducts.
        "key_mite" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.3, 0.), (-0.5, 0.26), (0.5, 0.3), (0.86, 0.12), (0.86, -0.12), (0.5, -0.3), (-0.5, -0.26)], 0.24, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.5, |h| {
                        fin(h, &[(-0.72, 0.18), (-1.16, 0.62), (-0.5, 0.96), (0.7, 0.72), (0.5, 0.24)], SLATE);
                        slit(h, (-0.9, 0.62), (0.44, 0.66), 0.058, 0.02, RED);
                    });
                });
                slit(h, (-0.92, 0.), (-0.16, 0.), 0.23, 0.036, RED);
            });
            u.burner([0.82, 0., 0.], 0.7, 0.13);
            u
        }
        // Fold: wings bent twice to pass through gaps.
        "fold_ray" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.36, -0.02), (-0.3, 0.2), (0.76, 0.22), (1.02, 0.), (0.76, -0.22), (-0.3, -0.2)], 0.23, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.75, |h| {
                        fin(h, &[(-0.36, 0.12), (0.2, 0.74), (0.62, 0.74), (0.66, 0.12)], SLATE);
                        slit(h, (-0.02, 0.4), (0.24, 0.68), 0.058, 0.018, RED);
                    });
                    fin(h, &[(0.14, 0.5), (0.02, 1.18), (0.9, 1.32), (1.3, 1.22), (0.66, 0.56)], BLACK);
                    slit(h, (0.12, 1.12), (0.96, 1.24), 0.058, 0.018, RED);
                });
                slit(h, (-1.02, -0.01), (-0.22, 0.02), 0.22, 0.026, RED);
            });
            u.burner([0.96, 0., 0.], 0.8, 0.12);
            u
        }
        // Borer: it makes the corridors, and you are in one.
        "borer" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-0.6, -0.62), (-0.36, 0.56), (0.3, 0.78), (1.2, 0.6), (1.44, 0.), (1.2, -0.6), (0.3, -0.78)], 0.52, BLACK);
                body(h, &[(-0.1, 0.5), (0.3, 0.98), (1.02, 0.94), (1.24, 0.5)], 0.26, SLATE);
                body(h, &[(-0.1, -0.5), (0.3, -0.98), (1.02, -0.94), (1.24, -0.5)], 0.26, SLATE);
                h.mirrored(|h| {
                    h.prism(&[(-0.2, 0.1), (-0.2, 0.62), (-0.96, 0.62), (-1.08, 0.4), (-0.86, 0.26)], 0.44, 0.06, 0.1, STEEL);
                    slit(h, (-0.2, 0.24), (1.0, 0.36), 0.51, 0.026, RED);
                });
                slit(h, (0.36, 0.), (1.2, 0.), 0.525, 0.04, HOT);
            });
            for (y, rate) in [(0.42, 11.), (-0.42, -11.)] {
                u.part([-0.94, y, 0.], Motion::Spin(rate), |h| {
                    h.tube([0., 0., -0.5], [0., 0., 0.5], 0.2, 0.2, 8, BLACK);
                    around(h, 6, |h, i| {
                        h.with(Transform::from_xyz(0., 0., (i % 3) as f32 * 0.34 - 0.34), |h| {
                            h.prism(&[(0.14, -0.14), (0.38, -0.02), (0.5, 0.14), (0.3, 0.16), (0.14, 0.12)], 0.13, 0.03, 0.06, STEEL);
                        });
                    });
                });
            }
            u.burner([1.38, 0., 0.], 0.5, 0.2);
            u
        }
        // Chain: a head and what it drags, each link swinging against the last.
        "lace_worm" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.4, 0.), (-0.8, 0.26), (-0.24, 0.3), (-0.06, 0.), (-0.24, -0.3), (-0.8, -0.26)], 0.26, BLACK);
                h.mirrored(|h| fin(h, &[(-0.7, 0.2), (-0.2, 0.74), (0.04, 0.7), (-0.14, 0.2)], STEEL));
                slit(h, (-1.1, 0.), (-0.36, 0.), 0.25, 0.036, RED);
            });
            for i in 0..4 {
                let k = i as f32;
                let s = 1. - 0.15 * k;
                let side = if i % 2 == 0 { 1. } else { -1. };
                u.part([0.16 + k * 0.4, 0., 0.], Motion::Shuttle { travel: Vec3::Y * 0.12 * side, rate: 1.3 }, |h| {
                    h.with(Transform::from_scale(Vec3::splat(s)), |h| {
                        body(h, &[(-0.26, 0.), (-0.1, 0.27), (0.18, 0.24), (0.1, 0.), (0.18, -0.24), (-0.1, -0.27)], 0.2, SLATE);
                        slit(h, (-0.06, -0.12), (-0.06, 0.12), 0.205, 0.03, RED);
                        h.mirrored(|h| fin(h, &[(-0.08, 0.2), (0.14, 0.56), (0.24, 0.52), (0.14, 0.18)], STEEL));
                    });
                });
            }
            u
        }
        // Facet: a cut stone that reflects nothing.
        "facet" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.1], [0., 0., 0.52], 0.98, 0.26, 6, BLACK);
                h.tube([0., 0., -0.5], [0., 0., -0.1], 0.26, 0.98, 6, SLATE);
                around(h, 6, |h, _| {
                    h.with(Transform::from_rotation(Quat::from_rotation_z(TAU / 12.)), |h| {
                        h.tube([0.3, 0., 0.5], [0.94, 0., -0.02], 0.022, 0.022, 4, RED);
                    });
                });
                h.plate([0., 0., 0.53], [0.12, 0.12, 0.02], 0., HOT);
            });
            u.part([0.; 3], Motion::Gyro { rate: -1.6, tilt: 0.4 }, |h| {
                around(h, 3, |h, _| {
                    h.prism(&[(1.12, -0.42), (1.34, -0.28), (1.52, 0.), (1.34, 0.28), (1.12, 0.42), (1.2, 0.)], 0.12, 0.05, 0.08, STEEL);
                });
            });
            u.tumbling()
        }
        _ => return None,
    })
}

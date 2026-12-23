//! Escape Velocity: the machines that make sure nothing leaves.

use super::*;

pub const NAMES: [&str; 7] = ["ion_skimmer", "cirrus_ray", "aurora_veil", "picket_sat", "mirror_drone", "debris_hulk", "lancer"];

pub fn unit(name: &str) -> Option<Unit> {
    Some(match name {
        // Skimmer: engine, blade, eye.
        "ion_skimmer" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.6, 0.), (-0.2, 0.18), (0.8, 0.24), (1., 0.), (0.8, -0.24), (-0.2, -0.18)], 0.2, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.34, |h| {
                        fin(h, &[(0.1, 0.12), (0.62, 1.42), (0.98, 1.44), (0.92, 0.14)], SLATE);
                        slit(h, (0.34, 0.4), (0.76, 1.36), 0.058, 0.022, RED);
                    });
                    fin(h, &[(-1.0, 0.06), (-0.66, 0.4), (-0.4, 0.4), (-0.46, 0.1)], STEEL);
                });
                slit(h, (-1.24, 0.), (-0.1, 0.), 0.19, 0.034, RED);
            });
            u.burner([0.96, 0., 0.], 1.1, 0.13);
            u
        }
        // Ray: a flying wing for air too thin to be called air.
        "cirrus_ray" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-0.98, 0.), (-0.2, 0.3), (0.62, 1.54), (0.96, 1.56), (0.66, 0.44), (0.9, 0.), (0.66, -0.44), (0.96, -1.56), (0.62, -1.54), (-0.2, -0.3)], 0.14, BLACK);
                body(h, &[(-0.8, 0.), (-0.1, 0.2), (0.66, 0.16), (0.84, 0.), (0.66, -0.16), (-0.1, -0.2)], 0.3, SLATE);
                h.mirrored(|h| slit(h, (0.02, 0.5), (0.7, 1.44), 0.14, 0.02, RED));
                slit(h, (-0.6, 0.), (0.1, 0.), 0.295, 0.032, RED);
            });
            u.burner([0.84, 0.18, 0.], 0.5, 0.08);
            u.burner([0.84, -0.18, 0.], 0.5, 0.08);
            u
        }
        // Veil: an emitter array that closes a piece of sky.
        "aurora_veil" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.3], [0., 0., 0.4], 0.46, 0.34, 8, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.41), |h| {
                    h.ring(0.2, 0.06, 0.03, 0., TAU, HOT);
                });
            });
            for (r, rate, tone) in [(0.8, 0.7, SLATE), (1.2, -0.5, BLACK)] {
                u.part([0.; 3], Motion::Gyro { rate, tilt: 0.3 }, |h| {
                    around(h, 3, |h, _| {
                        h.ring(r, 0.13, 0.2, 0., 1.6, tone);
                        h.with(Transform::from_xyz(0., 0., 0.21), |h| {
                            h.ring(r, 0.022, 0.02, 0.1, 1.4, RED);
                        });
                    });
                });
            }
            u.part([0.; 3], Motion::Gyro { rate: 0.3, tilt: 0.12 }, |h| {
                around(h, 6, |h, _| {
                    h.prism(&[(1.4, -0.1), (1.78, -0.03), (1.78, 0.03), (1.4, 0.1)], 0.06, 0.02, 0.03, STEEL);
                });
            });
            u.tumbling()
        }
        // Picket: a satellite whose only cargo is a gun.
        "picket_sat" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.5], [0., 0., 0.5], 0.5, 0.42, 8, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.51), |h| {
                    h.ring(0.25, 0.045, 0.02, 0., TAU, RED);
                });
                h.plate([0., 0., 0.52], [0.07, 0.07, 0.03], 0., HOT);
            });
            u.part([0.; 3], Motion::Gyro { rate: 0.5, tilt: 0.34 }, |h| {
                around(h, 3, |h, _| {
                    h.prism(&[(0.46, -0.09), (0.8, -0.07), (0.8, 0.07), (0.46, 0.09)], 0.07, 0.02, 0.03, STEEL);
                    h.prism(&[(0.78, -0.42), (1.66, -0.3), (1.76, 0.), (1.66, 0.3), (0.78, 0.42)], 0.045, 0.03, 0.02, SLATE);
                    slit(h, (0.96, 0.), (1.62, 0.), 0.05, 0.018, RED);
                    slit(h, (0.86, 0.34), (1.6, 0.24), 0.05, 0.014, RED);
                });
            });
            u.part([0., 0., 0.3], Motion::Scan { amp: 0.9, rate: 0.5 }, |h| railgun(h, 1.2, 0.08));
            u.tumbling()
        }
        // Mirror: facets that show you yourself, then fire.
        "mirror_drone" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.6], [0., 0., 0.], 0.1, 0.62, 6, SLATE);
                h.tube([0., 0., 0.], [0., 0., 0.6], 0.62, 0.1, 6, BLACK);
                around(h, 6, |h, _| slit(h, (0.2, 0.), (0.5, 0.), 0.34, 0.03, RED));
            });
            u.part([0.; 3], Motion::Gyro { rate: 1.8, tilt: 0.6 }, |h| {
                around(h, 4, |h, i| {
                    h.prism(&[(0.72, -0.52), (1.24, -0.4), (1.5, 0.), (1.24, 0.4), (0.72, 0.52), (0.86, 0.)], 0.07, 0.04, 0.05, if i % 2 == 0 { STEEL } else { BLACK });
                    slit(h, (0.96, -0.34), (1.3, 0.), 0.075, 0.022, RED);
                    slit(h, (1.3, 0.), (0.96, 0.34), 0.075, 0.022, RED);
                });
            });
            u.tumbling()
        }
        // Hulk: scrap that was given one more order.
        "debris_hulk" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.6, -0.3), (-1.3, 0.5), (-0.4, 0.74), (0.3, 0.5), (0.9, 0.84), (1.56, 0.3), (1.4, -0.5), (0.5, -0.8), (-0.6, -0.56)], 0.56, BLACK);
                h.with(Transform::from_xyz(-0.1, 0.06, 0.5), |h| {
                    h.prism(&[(-1.1, -0.2), (-0.9, 0.36), (0.1, 0.5), (0.3, -0.3)], 0.12, 0.06, 0.08, SLATE);
                    h.prism(&[(0.46, -0.44), (0.5, 0.36), (1.1, 0.5), (1.2, -0.3)], 0.1, 0.05, 0.07, SLATE);
                });
                slit(h, (-1.3, -0.06), (-0.4, 0.06), 0.63, 0.034, RED);
                slit(h, (0.6, 0.), (1.1, 0.06), 0.61, 0.026, RED);
                for (x, y, a) in [(-0.7, 0.7, 1.9), (1.1, 0.7, 0.9), (1.4, -0.4, -0.7), (-0.5, -0.6, -2.)] {
                    let d = Vec2::from_angle(a) * 0.36;
                    h.tube([x, y, 0.], [x + d.x, y + d.y, 0.1], 0.06, 0.03, 5, STEEL);
                }
                h.plate([0.36, 0.06, 0.5], [0.1, 0.3, 0.06], 0.02, HOT);
            });
            u.part([-0.5, -0.4, 0.3], Motion::Recoil { travel: 0.12, period: 1.9 }, |h| railgun(h, 1.24, 0.09));
            u.tumbling()
        }
        // Lancer: a gun with an engine at the other end.
        "lancer" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-0.5, 0.12), (0.1, 0.36), (0.9, 0.32), (1.2, 0.), (0.9, -0.32), (0.1, -0.36), (-0.5, -0.12)], 0.32, BLACK);
                h.mirrored(|h| {
                    h.prism(&[(-1.76, 0.09), (-1.7, 0.17), (-0.2, 0.26), (0.1, 0.12), (-0.4, 0.09)], 0.13, 0.03, 0.05, SLATE);
                    slit(h, (-1.6, 0.13), (-0.4, 0.17), 0.135, 0.018, RED);
                    leaning(h, 0.5, |h| fin(h, &[(0.1, 0.3), (0.74, 1.12), (1.24, 1.16), (0.96, 0.28)], SLATE));
                });
                h.plate([-0.46, 0., 0.], [0.12, 0.05, 0.1], 0.01, HOT);
                slit(h, (-0.2, 0.), (0.7, 0.), 0.32, 0.036, RED);
            });
            u.burner([1.16, 0., 0.], 1.1, 0.17);
            u
        }
        _ => return None,
    })
}

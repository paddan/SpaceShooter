//! Nightfall: the wardens of an evacuation that never ended.

use super::*;

pub const NAMES: [&str; 8] = [
    "prism_skate",
    "crown_hornet",
    "vault_weaver",
    "briar_spindle",
    "crescent_fin",
    "iris_warden",
    "rail_needle",
    "house_heart",
];

pub fn unit(name: &str) -> Option<Unit> {
    Some(match name {
        // Patrol: a split blade that sees with both tips.
        "prism_skate" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.45, 0.4), (-0.4, 0.34), (0.7, 0.28), (1.04, 0.), (0.7, -0.28), (-0.4, -0.34), (-1.45, -0.4), (-0.55, -0.02), (-0.55, 0.02)], 0.18, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.45, |h| {
                        fin(h, &[(-0.1, 0.2), (0.78, 1.14), (1.16, 1.2), (0.86, 0.2)], SLATE);
                        slit(h, (0.36, 0.72), (0.88, 1.12), 0.058, 0.016, RED);
                    });
                    slit(h, (-1.2, 0.35), (-0.4, 0.2), 0.15, 0.02, RED);
                });
            });
            u.burner([0.98, 0., 0.], 0.75, 0.1);
            u
        }
        // Hound: a gunship that never looks away from the street.
        "crown_hornet" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.4, -0.14), (-0.86, 0.2), (0.1, 0.36), (1.06, 0.24), (1.3, 0.02), (0.9, -0.24), (-0.6, -0.36)], 0.34, BLACK);
                body(h, &[(-0.1, 0.24), (0.5, 0.86), (1.12, 0.98), (0.98, 0.2)], 0.1, SLATE);
                // Rocket cells on either flank.
                for z in [-0.48, 0.48] {
                    h.with(Transform::from_xyz(0.24, -0.06, z), |h| {
                        body(h, &[(-0.62, 0.), (-0.44, 0.2), (0.5, 0.2), (0.7, 0.), (0.5, -0.2), (-0.44, -0.2)], 0.15, SLATE);
                        for i in 0..4 {
                            slit(h, (-0.34 + i as f32 * 0.22, -0.1), (-0.26 + i as f32 * 0.22, 0.1), 0.155, 0.02, RED);
                        }
                    });
                }
                fin(h, &[(0.2, -0.24), (0.84, -0.94), (1.16, -0.94), (0.88, -0.18)], SLATE);
                slit(h, (-1.12, -0.06), (-0.44, 0.18), 0.32, 0.028, RED);
            });
            u.part([-0.4, -0.42, 0.12], Motion::Recoil { travel: 0.1, period: 1.2 }, |h| railgun(h, 1.18, 0.08));
            u.burner([1.2, 0.02, 0.], 0.7, 0.13);
            u
        }
        // Captor: six clamps around a field that holds what it catches.
        "vault_weaver" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.4], [0., 0., 0.36], 0.5, 0.42, 6, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.37), |h| {
                    h.ring(0.3, 0.035, 0.02, 0., TAU, RED);
                    h.plate(Vec3::ZERO, [0.1, 0.1, 0.02], 0., HOT);
                });
                around(h, 6, |h, _| fin(h, &[(0.4, -0.06), (0.84, -0.04), (0.84, 0.04), (0.4, 0.06)], STEEL));
            });
            u.part([0.; 3], Motion::Gyro { rate: 0.7, tilt: 0.2 }, |h| {
                around(h, 6, |h, i| {
                    h.prism(&[(0.76, -0.34), (1.12, -0.42), (1.36, -0.1), (1.62, 0.34), (1.18, 0.3), (0.84, 0.36), (0.94, 0.02)], 0.2, 0.07, 0.1, if i % 2 == 0 { BLACK } else { SLATE });
                    slit(h, (1.04, -0.26), (1.26, 0.16), 0.205, 0.018, RED);
                });
            });
            u.tumbling()
        }
        // Caltrop: thrown up from the ground by the handful.
        "briar_spindle" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.3], [0., 0., 0.3], 0.62, 0.42, 5, BLACK);
                around(h, 5, |h, _| slit(h, (0.16, 0.), (0.38, 0.), 0.31, 0.034, RED));
            });
            u.part([0.; 3], Motion::Gyro { rate: 3.4, tilt: 0.35 }, |h| {
                around(h, 5, |h, i| {
                    h.prism(&[(0.36, -0.2), (0.86, -0.12), (1.52, 0.2), (0.8, 0.2), (0.4, 0.24)], 0.1, 0.05, 0.07, if i % 2 == 0 { STEEL } else { SLATE });
                });
            });
            u.tumbling()
        }
        // Sickle: a flying wing with its tips ahead of it.
        "crescent_fin" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.02, 1.22), (0.1, 0.94), (0.76, 0.42), (0.98, 0.), (0.76, -0.42), (0.1, -0.94), (-1.02, -1.22), (-0.16, -0.5), (0.08, 0.), (-0.16, 0.5)], 0.13, BLACK);
                body(h, &[(-0.42, 0.), (0.1, 0.17), (0.82, 0.14), (0.96, 0.), (0.82, -0.14), (0.1, -0.17)], 0.24, SLATE);
                h.mirrored(|h| slit(h, (-0.8, 1.08), (0.28, 0.6), 0.135, 0.02, RED));
                slit(h, (-0.26, 0.), (0.2, 0.), 0.24, 0.026, RED);
            });
            u.burner([0.92, 0., 0.], 0.8, 0.1);
            u
        }
        // Warden: shutters turning around one aperture.
        "iris_warden" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.42], [0., 0., 0.34], 0.72, 0.6, 12, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.36), |h| {
                    h.ring(0.46, 0.03, 0.02, 0., TAU, RED);
                    h.plate(Vec3::ZERO, [0.26, 0.034, 0.03], 0., HOT);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: -1.1, tilt: 0.14 }, |h| {
                around(h, 3, |h, _| {
                    h.ring(1.02, 0.17, 0.24, 0., 1.56, SLATE);
                    h.with(Transform::from_xyz(0., 0., 0.25), |h| {
                        h.ring(1.02, 0.02, 0.012, 0.2, 1.1, RED);
                    });
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: 1.9, tilt: 0.3 }, |h| {
                around(h, 3, |h, _| {
                    h.prism(&[(1.2, -0.3), (1.42, -0.1), (1.56, 0.5), (1.28, 0.32)], 0.08, 0.03, 0.05, STEEL);
                    h.ring(1.27, 0.05, 0.06, -0.24, 0.5, BLACK);
                });
            });
            u.tumbling()
        }
        // Bolt: a missile that chose its own target.
        "rail_needle" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.76, 0.), (-0.9, 0.13), (0.7, 0.19), (1.1, 0.1), (1.1, -0.1), (0.7, -0.19), (-0.9, -0.13)], 0.18, BLACK);
                for lean in [0.6, -0.6] {
                    leaning(h, lean, |h| {
                        h.mirrored(|h| {
                            fin(h, &[(0.2, 0.12), (0.84, 0.72), (1.36, 0.8), (1.02, 0.1)], SLATE);
                            fin(h, &[(-0.86, 0.1), (-0.6, 0.34), (-0.42, 0.34), (-0.46, 0.1)], STEEL);
                        });
                    });
                }
                slit(h, (-1.36, 0.), (-0.2, 0.), 0.165, 0.022, RED);
            });
            u.burner([1.08, 0., 0.], 1.1, 0.12);
            u
        }
        // Gun port: what sits in the launch bays of the houses.
        "house_heart" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.5], [0., 0., 0.24], 0.98, 0.84, 8, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.26), |h| {
                    h.ring(0.66, 0.045, 0.03, 0., TAU, RED);
                });
                h.tube([0., 0., 0.2], [0., 0., 0.44], 0.4, 0.24, 8, SLATE);
                h.plate([0., 0., 0.45], [0.13, 0.13, 0.02], 0., HOT);
            });
            u.part([0.; 3], Motion::Spin(0.8), |h| {
                around(h, 4, |h, _| {
                    h.prism(&[(0.7, -0.16), (1.2, -0.12), (1.46, -0.05), (1.46, 0.05), (1.2, 0.12), (0.7, 0.16)], 0.2, 0.06, 0.09, SLATE);
                    slit(h, (0.96, 0.), (1.34, 0.), 0.205, 0.022, RED);
                });
            });
            u.tumbling()
        }
        _ => return None,
    })
}

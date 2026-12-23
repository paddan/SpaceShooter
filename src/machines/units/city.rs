//! Veyra: what keeps people out of a city that no longer has any.

use super::*;

pub const NAMES: [&str; 8] = [
    "sun_lock",
    "kite_pair",
    "tuning_fork",
    "lantern_cage",
    "auger",
    "ribbon_ray",
    "gyro_crown",
    "falling_star",
];

pub fn unit(name: &str) -> Option<Unit> {
    Some(match name {
        // Shutter: one plate of a wall that closes across the street.
        "sun_lock" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-0.5, -1.2), (0.42, -1.2), (0.7, -0.8), (0.7, 0.8), (0.42, 1.2), (-0.5, 1.2), (-0.86, 0.62), (-0.86, -0.62)], 0.34, BLACK);
                h.mirrored(|h| {
                    h.prism(&[(-0.72, 0.5), (-0.98, 0.9), (-0.5, 1.28), (0.5, 1.28), (0.62, 0.92), (-0.36, 0.82)], 0.42, 0.06, 0.1, SLATE);
                    slit(h, (-0.6, 0.98), (0.4, 1.04), 0.425, 0.02, RED);
                });
                slit(h, (-0.62, 0.), (0.46, 0.), 0.35, 0.05, RED);
                slit(h, (-0.62, 0.), (-0.62, 0.4), 0.33, 0.018, RED);
                slit(h, (-0.62, 0.), (-0.62, -0.4), 0.33, 0.018, RED);
            });
            u.part([0.4, 0., 0.36], Motion::Shuttle { travel: Vec3::X * 0.12, rate: 2.2 }, |h| {
                h.plate(Vec3::ZERO, [0.1, 0.56, 0.05], 0.03, STEEL);
            });
            u
        }
        // Twins: two hulls on one spar, one mind between them.
        "kite_pair" => {
            let mut u = Unit::new(|h| {
                fin(h, &[(-0.1, -0.7), (0.34, -0.7), (0.5, 0.), (0.34, 0.7), (-0.1, 0.7), (0.06, 0.)], SLATE);
                h.mirrored(|h| {
                    h.with(Transform::from_xyz(0., 0.62, 0.), |h| {
                        body(h, &[(-1.4, -0.04), (-0.4, 0.13), (0.7, 0.16), (1.04, 0.02), (0.7, -0.13), (-0.4, -0.13)], 0.17, BLACK);
                        slit(h, (-1.04, -0.02), (-0.3, 0.03), 0.16, 0.022, RED);
                    });
                    leaning(h, 0.7, |h| fin(h, &[(0.1, 0.7), (0.72, 1.22), (1.06, 1.26), (0.78, 0.68)], STEEL));
                });
                h.plate([0.16, 0., 0.05], [0.12, 0.1, 0.06], 0., HOT);
            });
            u.burner([0.98, 0.62, 0.], 0.65, 0.075);
            u.burner([0.98, -0.62, 0.], 0.65, 0.075);
            u
        }
        // Breaker: the whole ship is the barrel.
        "tuning_fork" => {
            let mut u = Unit::new(|h| {
                h.mirrored(|h| {
                    body(h, &[(-1.72, 0.3), (-1.2, 0.46), (0.3, 0.6), (0.82, 0.44), (0.5, 0.2), (-0.2, 0.2), (-1.6, 0.2)], 0.24, BLACK);
                    slit(h, (-1.54, 0.225), (-0.2, 0.225), 0.2, 0.024, RED);
                    fin(h, &[(0.1, 0.5), (0.84, 1.24), (1.24, 1.28), (0.86, 0.4)], SLATE);
                    slit(h, (0.56, 0.9), (1.0, 1.2), 0.058, 0.016, RED);
                });
                body(h, &[(-0.3, 0.26), (1.06, 0.24), (1.3, 0.), (1.06, -0.24), (-0.3, -0.26), (0.02, 0.)], 0.36, SLATE);
                h.plate([-0.06, 0., 0.], [0.08, 0.14, 0.14], 0., HOT);
            });
            // The charge runs out along the rails.
            u.part([-0.3, 0., 0.], Motion::Recoil { travel: 0.4, period: 0.9 }, |h| {
                h.plate([-0.2, 0., 0.], [0.24, 0.05, 0.05], 0., RED);
            });
            u.burner([1.22, 0., 0.], 0.75, 0.15);
            u
        }
        // Cage: rings turning through each other around a captive charge.
        "lantern_cage" => {
            let mut u = Unit::new(|h| {
                h.tube([0., -0.72, 0.], [0., 0.72, 0.], 0.2, 0.2, 6, BLACK);
                h.tube([0., 0., -0.32], [0., 0., 0.32], 0.46, 0.36, 8, SLATE);
                h.plate([0., 0., 0.33], [0.17, 0.17, 0.02], 0., HOT);
                h.mirrored(|h| {
                    h.plate([0., 0.82, 0.], [0.3, 0.12, 0.26], 0.05, SLATE);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: 1.2, tilt: 0.5 }, |h| {
                h.ring(1.12, 0.1, 0.13, 0., TAU, BLACK);
                around(h, 4, |h, _| {
                    h.prism(&[(1.16, -0.26), (1.48, -0.1), (1.48, 0.1), (1.16, 0.26)], 0.17, 0.05, 0.08, SLATE);
                    slit(h, (1.24, 0.), (1.44, 0.), 0.175, 0.03, RED);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: -1.7, tilt: 0.8 }, |h| {
                around(h, 2, |h, _| {
                    h.ring(0.86, 0.06, 0.09, 0.2, 2.6, STEEL);
                });
            });
            u.tumbling()
        }
        // Saw: three teeth and a spindle.
        "auger" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.26], [0., 0., 0.28], 0.64, 0.4, 6, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.29), |h| {
                    h.ring(0.24, 0.04, 0.02, 0., TAU, RED);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: 7.5, tilt: 0.22 }, |h| {
                around(h, 3, |h, _| {
                    h.prism(&[(0.4, -0.3), (0.96, -0.36), (1.5, 0.08), (1.6, 0.5), (1.14, 0.3), (0.72, 0.42), (0.4, 0.26)], 0.09, 0.04, 0.06, STEEL);
                    slit(h, (0.78, -0.1), (1.24, 0.14), 0.095, 0.022, RED);
                });
            });
            u.tumbling()
        }
        // Glaive: almost only wing.
        "ribbon_ray" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.1, 0.), (-0.2, 0.26), (0.56, 0.4), (0.9, 0.), (0.56, -0.4), (-0.2, -0.26)], 0.19, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.3, |h| {
                        fin(h, &[(-0.3, 0.18), (0.42, 0.72), (0.9, 0.66), (0.66, 0.2)], BLACK);
                        fin(h, &[(0.38, 0.68), (0.88, 1.38), (1.5, 1.06), (0.94, 1.06), (0.86, 0.66)], SLATE);
                        slit(h, (0.0, 0.42), (0.78, 1.14), 0.058, 0.017, RED);
                    });
                });
                slit(h, (-0.84, 0.), (-0.1, 0.), 0.18, 0.026, RED);
            });
            u.burner([0.84, 0., 0.], 0.7, 0.11);
            u
        }
        // Sentinel: six plates that take turns facing you.
        "gyro_crown" => {
            let mut u = Unit::new(|h| {
                h.ring(0.62, 0.12, 0.24, 0., TAU, BLACK);
                h.tube([0., 0., -0.2], [0., 0., 0.2], 0.3, 0.22, 8, SLATE);
                h.plate([0., 0., 0.21], [0.13, 0.13, 0.02], 0., HOT);
                around(h, 3, |h, _| fin(h, &[(0.2, -0.05), (0.56, -0.05), (0.56, 0.05), (0.2, 0.05)], STEEL));
            });
            u.part([0.; 3], Motion::Gyro { rate: 1.5, tilt: 0.26 }, |h| {
                around(h, 6, |h, i| {
                    h.prism(&[(0.8, -0.4), (1.12, -0.44), (1.42, 0.02), (1.24, 0.5), (0.94, 0.34)], 0.19, 0.08, 0.12, if i % 2 == 0 { BLACK } else { SLATE });
                    slit(h, (0.96, -0.24), (1.2, 0.2), 0.195, 0.02, RED);
                });
            });
            u.tumbling()
        }
        // Falling star: four points, dropped on whoever stands still.
        "falling_star" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.24], [0., 0., 0.26], 0.62, 0.34, 4, BLACK);
                h.plate([0., 0., 0.27], [0.14, 0.14, 0.02], 0., HOT);
            });
            u.part([0.; 3], Motion::Gyro { rate: 5.2, tilt: 0.3 }, |h| {
                around(h, 4, |h, i| {
                    h.prism(&[(0.3, -0.3), (1.0, -0.12), (1.74, 0.), (1.0, 0.12), (0.3, 0.3)], 0.13, 0.08, 0.1, if i % 2 == 0 { SLATE } else { STEEL });
                    slit(h, (0.62, 0.), (1.36, 0.), 0.135, 0.02, RED);
                });
            });
            u.tumbling()
        }
        _ => return None,
    })
}

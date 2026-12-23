//! Savanna: machines that were built to farm and learned to cull.

use super::*;

pub const NAMES: [&str; 8] = [
    "quill_cloud",
    "vortex_kite",
    "thorn_oracle",
    "veil_fry",
    "choir_mother",
    "seed_ferry",
    "crown_strider",
    "tide_strider",
];

pub fn unit(name: &str) -> Option<Unit> {
    Some(match name {
        // Locust: four thin blades around a needle, flown by the dozen.
        "quill_cloud" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.6, 0.), (-0.5, 0.17), (0.6, 0.2), (0.98, 0.06), (0.98, -0.06), (0.6, -0.17), (-0.5, -0.14)], 0.18, BLACK);
                for (lean, side) in [(0.62, 1.), (-0.62, 1.), (0.62, -1.), (-0.62, -1.)] {
                    leaning(h, lean, |h| {
                        fin(h, &[(-0.3, side * 0.1), (0.72, side * 1.12), (1.12, side * 1.16), (0.66, side * 0.1)], SLATE);
                        slit(h, (0.42, side * 0.74), (0.88, side * 1.1), 0.058, 0.014, RED);
                    });
                }
                slit(h, (-1.02, 0.02), (-0.34, 0.03), 0.175, 0.022, RED);
            });
            u.burner([0.94, 0., 0.], 0.7, 0.09);
            u
        }
        // Reaper: a long-winged bomber that waits before it falls.
        "vortex_kite" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.45, -0.05), (-0.7, 0.15), (0.5, 0.2), (1.08, 0.08), (1.02, -0.1), (0.3, -0.24), (-0.7, -0.2)], 0.24, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.28, |h| {
                        fin(h, &[(-0.42, 0.12), (0.12, 0.72), (0.58, 0.74), (0.52, 0.08)], BLACK);
                        fin(h, &[(0.1, 0.7), (0.84, 1.42), (1.08, 1.42), (0.6, 0.72)], SLATE);
                        slit(h, (0.3, 0.86), (0.86, 1.38), 0.058, 0.015, RED);
                    });
                    // Bombs hang close to the root, sealed until the dive.
                    h.with(Transform::from_xyz(-0.05, 0.42, 0.16), |h| {
                        body(h, &[(-0.62, 0.), (-0.34, 0.09), (0.32, 0.08), (0.44, 0.), (0.32, -0.08), (-0.34, -0.09)], 0.08, STEEL);
                    });
                });
                slit(h, (-1.12, -0.03), (-0.6, 0.05), 0.235, 0.02, RED);
            });
            u.burner([1.02, 0., 0.], 0.75, 0.11);
            u
        }
        // Poacher: flat on its elbows in the crop, all barrel.
        "thorn_oracle" => {
            let mut u = Unit::new(|h| {
                for (s, z) in [(-1., 0.34), (1., 0.34), (-0.8, -0.34), (0.8, -0.34)] {
                    h.with(Transform::from_xyz(0.2, 0., z).with_scale(Vec3::new(s, 1., 1.)), |h| {
                        fin(h, &[(0.1, -0.5), (0.7, -0.04), (0.9, -0.12), (1.32, -1.), (1.14, -0.9), (0.74, -0.38), (0.3, -0.66)], SLATE);
                    });
                }
                body(h, &[(-0.6, -0.5), (-0.2, -0.2), (0.7, -0.14), (1.1, -0.42), (0.7, -0.72), (-0.3, -0.72)], 0.38, BLACK);
                slit(h, (-0.2, -0.58), (0.5, -0.54), 0.385, 0.016, RED);
            });
            u.part([0.3, -0.12, 0.], Motion::Swing { amp: 0.05, rate: 0.6 }, |h| {
                h.with(Transform::from_rotation(Quat::from_rotation_z(-0.2)), |h| {
                    body(h, &[(-0.4, -0.1), (-0.2, 0.16), (0.5, 0.18), (0.72, 0.02), (0.5, -0.14)], 0.22, SLATE);
                    railgun(h, 1.72, 0.07);
                    slit(h, (-0.14, 0.05), (0.34, 0.07), 0.222, 0.02, RED);
                });
            });
            u
        }
        // Harrow: one folded wing and nothing else.
        "veil_fry" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.25, 0.), (-0.2, 0.3), (0.7, 0.96), (1.16, 1.0), (0.72, 0.3), (0.9, 0.), (0.72, -0.3), (1.16, -1.), (0.7, -0.96), (-0.2, -0.3)], 0.13, BLACK);
                body(h, &[(-0.95, 0.), (-0.2, 0.16), (0.7, 0.14), (0.95, 0.), (0.7, -0.14), (-0.2, -0.16)], 0.26, SLATE);
                h.mirrored(|h| {
                    slit(h, (-0.1, 0.4), (0.78, 0.92), 0.135, 0.018, RED);
                    leaning(h, 1.05, |h| fin(h, &[(0.35, 0.1), (0.86, 0.6), (1.12, 0.6), (0.86, 0.08)], STEEL));
                });
                slit(h, (-0.72, 0.), (-0.16, 0.), 0.255, 0.024, RED);
            });
            u.burner([0.86, 0., 0.], 0.7, 0.1);
            u
        }
        // Matriarch: the gunship the small ones follow.
        "choir_mother" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.5, -0.08), (-0.7, 0.22), (0.4, 0.34), (1.2, 0.24), (1.34, 0.), (0.9, -0.24), (-0.5, -0.32)], 0.38, BLACK);
                body(h, &[(-0.5, 0.2), (0.1, 0.46), (1.02, 0.44), (1.2, 0.16)], 0.24, SLATE);
                for (z, y) in [(0.44, 0.04), (-0.44, 0.04)] {
                    h.with(Transform::from_xyz(0.42, y, z), |h| {
                        body(h, &[(-0.7, 0.), (-0.42, 0.17), (0.5, 0.18), (0.74, 0.), (0.5, -0.17), (-0.42, -0.16)], 0.16, SLATE);
                        h.plate([0.7, 0., 0.], [0.05, 0.1, 0.09], 0., HOT);
                    });
                }
                h.mirrored(|h| {
                    fin(h, &[(0.1, 0.2), (0.84, 1.16), (1.3, 1.24), (1.02, 0.2)], SLATE);
                    slit(h, (0.58, 0.76), (1.06, 1.18), 0.058, 0.016, RED);
                });
                slit(h, (-1.12, -0.03), (-0.48, 0.14), 0.36, 0.024, RED);
                for i in 0..5 {
                    let x = 0.02 + i as f32 * 0.16;
                    slit(h, (x, 0.28), (x + 0.07, 0.38), 0.245, 0.014, RED);
                }
            });
            u.part([-0.25, -0.34, 0.], Motion::Recoil { travel: 0.09, period: 1.1 }, |h| railgun(h, 1.26, 0.075));
            u.burner([1.24, 0.02, 0.], 0.6, 0.13);
            u
        }
        // Sower: a wheel of sealed cells around a cold core. It never needed
        // a front, so it turns whatever way it likes.
        "seed_ferry" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.36], [0., 0., 0.36], 0.46, 0.4, 8, BLACK);
                around(h, 4, |h, _| slit(h, (0.12, 0.), (0.36, 0.), 0.365, 0.026, RED));
            });
            u.part([0.; 3], Motion::Gyro { rate: 0.9, tilt: 0.16 }, |h| {
                h.ring(0.74, 0.07, 0.2, 0., TAU, SLATE);
                around(h, 8, |h, i| {
                    h.prism(&[(0.78, -0.24), (1.16, -0.2), (1.34, 0.), (1.16, 0.2), (0.78, 0.24)], 0.27, 0.08, 0.12, if i % 2 == 0 { BLACK } else { SLATE });
                    slit(h, (0.92, 0.), (1.2, 0.), 0.28, 0.018, RED);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: -2.4, tilt: 0.3 }, |h| {
                around(h, 3, |h, _| fin(h, &[(0.5, -0.05), (1.42, 0.12), (1.58, 0.42), (1.2, 0.26), (0.5, 0.12)], STEEL));
            });
            u.tumbling()
        }
        // Thresher: a siege machine behind a drum of blades.
        "crown_strider" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-0.96, -0.62), (-0.7, -0.06), (0.1, 0.2), (1.16, 0.12), (1.46, -0.3), (1.2, -0.68)], 0.56, BLACK);
                body(h, &[(-0.3, 0.12), (0.1, 0.44), (0.9, 0.5), (1.24, 0.2), (1., 0.02)], 0.36, SLATE);
                for z in [-0.62, 0.62] {
                    h.with(Transform::from_xyz(0., 0., z), |h| {
                        fin(h, &[(-1.02, -0.52), (-0.6, -0.22), (1.2, -0.16), (1.42, -0.42), (1.12, -0.66), (0.4, -0.58), (-0.4, -0.66)], SLATE);
                        // The arms that hold the drum.
                        fin(h, &[(-0.5, -0.3), (-1.2, -0.42), (-1.3, -0.56), (-0.6, -0.56)], STEEL);
                    });
                }
                slit(h, (-0.56, -0.2), (0.7, -0.02), 0.55, 0.022, RED);
                slit(h, (-0.6, -0.4), (1.2, -0.32), 0.68, 0.014, RED);
            });
            u.part([-1.22, -0.5, 0.], Motion::Spin(9.), |h| {
                h.tube([0., 0., -0.62], [0., 0., 0.62], 0.13, 0.13, 8, BLACK);
                around(h, 6, |h, i| {
                    h.with(Transform::from_xyz(0., 0., i as f32 * 0.2 - 0.5), |h| {
                        h.prism(&[(0.1, -0.12), (0.4, 0.02), (0.47, 0.18), (0.3, 0.14), (0.1, 0.12)], 0.09, 0.02, 0.05, STEEL);
                    });
                });
            });
            for i in 0..4 {
                wheel(&mut u, [-0.44 + i as f32 * 0.52, -0.74, 0.5], 0.26, 3.2);
            }
            u.part([0.2, 0.36, 0.], Motion::Swing { amp: 0.06, rate: 0.8 }, |h| railgun(h, 1.48, 0.085));
            u
        }
        // Runner: a field rover stripped down to a wedge and two scythes.
        "tide_strider" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.5, -0.7), (-0.6, -0.26), (0.5, -0.02), (1.2, -0.1), (1.42, -0.42), (1.1, -0.72)], 0.42, BLACK);
                body(h, &[(-0.1, -0.12), (0.5, 0.2), (1.24, 0.3), (1.06, -0.06)], 0.16, SLATE);
                for z in [-0.5, 0.5] {
                    h.with(Transform::from_xyz(0., 0., z), |h| {
                        fin(h, &[(-0.5, -0.42), (-1.36, -0.3), (-1.74, -0.52), (-1.2, -0.42), (-0.4, -0.6)], STEEL);
                    });
                }
                slit(h, (-1.0, -0.52), (0.1, -0.16), 0.41, 0.024, RED);
                h.plate([1.32, -0.36, 0.], [0.06, 0.08, 0.26], 0., HOT);
            });
            for x in [-0.5, 0.36, 1.0] {
                wheel(&mut u, [x, -0.72, 0.36], 0.28, 9.);
            }
            u
        }
        _ => return None,
    })
}

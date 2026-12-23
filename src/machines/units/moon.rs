//! Moon Attack: the core's own guard, dug out of the rock it hides in.

use super::*;

pub const NAMES: [&str; 7] = ["regolith_mite", "crescent_cutter", "shard_carrier", "tide_buoy", "eclipse_eye", "ore_freighter", "crater_battery"];

pub fn unit(name: &str) -> Option<Unit> {
    Some(match name {
        // Mite: the smallest thing that can carry a warhead.
        "regolith_mite" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.2, 0.), (-0.4, 0.3), (0.5, 0.34), (0.9, 0.), (0.5, -0.34), (-0.4, -0.3)], 0.26, BLACK);
                h.mirrored(|h| {
                    h.prism(&[(-0.9, 0.36), (-0.1, 0.56), (0.9, 0.96), (1.1, 0.88), (0.6, 0.3), (-0.2, 0.24)], 0.09, 0.03, 0.05, SLATE);
                    slit(h, (-0.5, 0.42), (0.84, 0.84), 0.095, 0.022, RED);
                });
                slit(h, (-0.88, 0.), (-0.06, 0.), 0.25, 0.04, RED);
            });
            u.burner([0.86, 0., 0.], 0.7, 0.14);
            u
        }
        // Crescent: two horns and nothing between them you want to meet.
        "crescent_cutter" => {
            let mut u = Unit::new(|h| {
                h.mirrored(|h| {
                    h.prism(&[(-1.34, 1.02), (-0.3, 1.2), (0.6, 0.84), (1.02, 0.), (0.5, 0.), (0.2, 0.5), (-0.5, 0.82)], 0.14, 0.05, 0.08, BLACK);
                    slit(h, (-1.0, 1.0), (-0.1, 0.96), 0.145, 0.026, RED);
                    slit(h, (0.02, 0.9), (0.62, 0.34), 0.145, 0.026, RED);
                    fin(h, &[(0.5, 0.7), (1.2, 1.08), (1.5, 1.02), (0.92, 0.3)], SLATE);
                });
                body(h, &[(0.1, 0.), (0.4, 0.26), (0.9, 0.24), (1.16, 0.), (0.9, -0.24), (0.4, -0.26)], 0.28, SLATE);
                h.plate([0.36, 0., 0.24], [0.1, 0.09, 0.06], 0.02, HOT);
            });
            u.burner([1.1, 0., 0.], 0.8, 0.13);
            u
        }
        // Carrier: a rack of blades around a brain.
        "shard_carrier" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.56], [0., 0., 0.], 0.3, 0.7, 7, BLACK);
                h.tube([0., 0., 0.], [0., 0., 0.56], 0.7, 0.44, 7, BLACK);
                around(h, 7, |h, _| slit(h, (0.16, 0.), (0.42, 0.), 0.57, 0.036, RED));
            });
            u.part([0.; 3], Motion::Gyro { rate: 0.6, tilt: 0.4 }, |h| {
                around(h, 7, |h, i| {
                    let tip = if i % 2 == 0 { 1.74 } else { 1.5 };
                    h.prism(&[(0.8, -0.2), (1.2, -0.17), (tip, 0.), (1.2, 0.17), (0.8, 0.2), (0.9, 0.)], 0.15, 0.06, 0.1, if i % 2 == 0 { STEEL } else { SLATE });
                    slit(h, (0.96, 0.), (tip - 0.2, 0.), 0.155, 0.022, RED);
                });
                h.ring(0.88, 0.05, 0.08, 0., TAU, BLACK);
            });
            u.tumbling()
        }
        // Buoy: it bends the space it hangs in, and your shots with it.
        "tide_buoy" => {
            let mut u = Unit::new(|h| {
                h.tube([0., -0.7, 0.], [0., 0., 0.], 0.14, 0.5, 8, BLACK);
                h.tube([0., 0., 0.], [0., 0.7, 0.], 0.5, 0.14, 8, BLACK);
                slit(h, (0., -0.5), (0., 0.5), 0.5, 0.05, HOT);
            });
            for (rate, tilt, r) in [(1., 0.5, 1.02), (-0.8, 1.0, 1.36)] {
                u.part([0.; 3], Motion::Gyro { rate, tilt }, |h| {
                    h.ring(r, 0.07, 0.13, 0., TAU, SLATE);
                    h.with(Transform::from_xyz(0., 0., 0.135), |h| {
                        h.ring(r, 0.018, 0.02, 0., TAU, RED);
                    });
                    around(h, 4, |h, _| {
                        h.plate([r, 0., 0.], [0.12, 0.16, 0.18], 0.04, BLACK);
                    });
                });
            }
            u.tumbling()
        }
        // Eclipse: a black disc with the light behind it.
        "eclipse_eye" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.3], [0., 0., 0.2], 1.04, 0.86, 16, BLACK);
                h.with(Transform::from_xyz(0., 0., -0.1), |h| {
                    h.ring(1.12, 0.05, 0.06, 0., TAU, HOT);
                });
                h.with(Transform::from_xyz(0., 0., 0.21), |h| {
                    h.ring(0.6, 0.03, 0.02, 0., TAU, RED);
                    h.ring(0.2, 0.08, 0.03, 0., TAU, RED);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: 0.45, tilt: 0.1 }, |h| {
                around(h, 3, |h, _| {
                    h.ring(1.42, 0.14, 0.2, 0., 1.3, SLATE);
                    h.with(Transform::from_xyz(0., 0., 0.21), |h| {
                        h.ring(1.42, 0.02, 0.02, 0.1, 1.1, RED);
                    });
                });
            });
            u.part([0., 0., 0.24], Motion::Gyro { rate: -1.2, tilt: 0.05 }, |h| {
                around(h, 5, |h, _| {
                    h.prism(&[(0.3, -0.1), (0.5, -0.16), (0.52, 0.08), (0.34, 0.06)], 0.04, 0.02, 0.02, STEEL);
                });
            });
            u.tumbling()
        }
        // Freighter: ore in the middle, armour outside, no crew.
        "ore_freighter" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.74, 0.), (-1.2, 0.34), (-0.8, 0.36), (-0.7, 0.2), (1.1, 0.2), (1.2, 0.5), (1.6, 0.44), (1.7, 0.), (1.6, -0.44), (1.2, -0.5), (1.1, -0.2), (-0.7, -0.2), (-0.8, -0.36), (-1.2, -0.3)], 0.34, BLACK);
                h.mirrored(|h| {
                    for i in 0..4 {
                        let x = i as f32 * 0.44 - 0.42;
                        h.prism(&[(x - 0.18, 0.24), (x - 0.14, 0.66), (x + 0.14, 0.66), (x + 0.18, 0.24)], 0.42, 0.06, 0.09, SLATE);
                        slit(h, (x, 0.32), (x, 0.58), 0.43, 0.022, RED);
                    }
                    h.prism(&[(-0.76, 0.64), (-0.6, 0.76), (1.14, 0.76), (1.24, 0.64)], 0.16, 0.03, 0.05, STEEL);
                });
                slit(h, (-1.5, 0.04), (-0.86, 0.1), 0.33, 0.036, RED);
                slit(h, (-0.6, 0.), (1.4, 0.), 0.34, 0.022, RED);
            });
            u.part([-0.9, 0.42, 0.2], Motion::Scan { amp: 0.4, rate: 0.6 }, |h| railgun(h, 0.8, 0.06));
            u.burner([1.64, 0.24, 0.], 0.9, 0.15);
            u.burner([1.64, -0.24, 0.], 0.9, 0.15);
            u
        }
        // Battery: it tore loose from the moon with its magazine.
        "crater_battery" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-0.9, -0.2), (-0.6, 0.4), (0.3, 0.64), (1.1, 0.4), (1.36, -0.1), (1., -0.6), (-0.5, -0.64)], 0.54, BLACK);
                h.with(Transform::from_xyz(0.2, 0., 0.48), |h| {
                    h.ring(0.46, 0.08, 0.1, 0., TAU, SLATE);
                    h.with(Transform::from_xyz(0., 0., 0.11), |h| {
                        h.ring(0.46, 0.022, 0.02, 0., TAU, RED);
                    });
                });
                fin(h, &[(0.6, 0.5), (1.1, 1.08), (1.44, 1.06), (1.26, 0.3)], SLATE);
                fin(h, &[(0.6, -0.5), (1.1, -1.06), (1.44, -1.04), (1.16, -0.4)], SLATE);
                slit(h, (-0.6, -0.36), (0.8, -0.4), 0.53, 0.026, RED);
            });
            for (y, period) in [(0.22, 1.5), (-0.14, 1.9)] {
                u.part([-0.2, y, 0.3], Motion::Recoil { travel: 0.14, period }, |h| railgun(h, 1.5, 0.1));
            }
            u.burner([1.26, 0., 0.], 0.7, 0.18);
            u
        }
        _ => return None,
    })
}

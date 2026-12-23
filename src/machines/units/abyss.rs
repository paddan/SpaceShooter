//! The Undertow: hunters that were given the dark and kept it.

use super::*;

pub const NAMES: [&str; 8] = [
    "prism_ray",
    "drift_bell",
    "glass_krill",
    "lantern_maw",
    "saw_star",
    "vent_crab",
    "pearl_cyst",
    "ribbon_squid",
];

pub fn unit(name: &str) -> Option<Unit> {
    Some(match name {
        // Manta: a stealth wing with the whole sea to hide in.
        "prism_ray" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.3, 0.), (-0.3, 0.34), (0.3, 1.0), (0.9, 1.5), (0.94, 1.0), (0.66, 0.4), (0.96, 0.), (0.66, -0.4), (0.94, -1.0), (0.9, -1.5), (0.3, -1.0), (-0.3, -0.34)], 0.17, BLACK);
                body(h, &[(-0.94, 0.), (-0.2, 0.22), (0.7, 0.18), (1., 0.), (0.7, -0.18), (-0.2, -0.22)], 0.32, SLATE);
                h.mirrored(|h| {
                    slit(h, (-0.1, 0.46), (0.76, 1.3), 0.17, 0.022, RED);
                    fin(h, &[(0.82, 0.04), (1.3, 0.24), (1.7, 0.2), (1.2, 0.02)], STEEL);
                });
                slit(h, (-0.76, 0.), (0.0, 0.), 0.315, 0.034, RED);
            });
            u.burner([1.02, 0., 0.], 0.5, 0.1);
            u
        }
        // Bell: a listening post that drifts until it hears you.
        "drift_bell" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.4], [0., 0., 0.34], 0.66, 0.54, 10, BLACK);
                for r in [0.42, 0.24] {
                    h.with(Transform::from_xyz(0., 0., 0.35), |h| {
                        h.ring(r, 0.024, 0.02, 0., TAU, RED);
                    });
                }
                h.plate([0., 0., 0.36], [0.07, 0.07, 0.03], 0., HOT);
            });
            u.part([0.; 3], Motion::Gyro { rate: 0.8, tilt: 0.45 }, |h| {
                h.ring(1.06, 0.09, 0.22, 0., TAU, SLATE);
                around(h, 5, |h, _| {
                    h.prism(&[(1.08, -0.2), (1.44, -0.12), (1.54, 0.1), (1.1, 0.2)], 0.14, 0.05, 0.07, BLACK);
                    slit(h, (1.16, 0.), (1.42, 0.), 0.145, 0.026, RED);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: -1.4, tilt: 0.9 }, |h| {
                h.ring(0.82, 0.035, 0.05, 0., TAU, STEEL);
            });
            u.tumbling()
        }
        // Needle: one of a shoal of them.
        "glass_krill" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.4, 0.04), (-0.4, 0.24), (0.7, 0.2), (1.02, 0.02), (0.7, -0.16), (-0.4, -0.18)], 0.2, BLACK);
                h.mirrored(|h| fin(h, &[(0.5, 0.08), (1.0, 0.7), (1.4, 0.76), (1.06, 0.06)], SLATE));
                for i in 0..4 {
                    let x = -0.5 + i as f32 * 0.3;
                    fin(h, &[(x, -0.12), (x + 0.2, -0.56), (x + 0.26, -0.54), (x + 0.12, -0.12)], STEEL);
                }
                slit(h, (-1.04, 0.04), (0.4, 0.06), 0.19, 0.036, RED);
            });
            u.burner([0.98, 0.02, 0.], 0.5, 0.09);
            u
        }
        // Maw: a hull that opens. The lamp in front of it is a gunsight.
        "lantern_maw" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-0.3, 0.), (0.1, 0.6), (0.8, 0.62), (1.3, 0.2), (1.3, -0.2), (0.8, -0.62), (0.1, -0.6)], 0.44, BLACK);
                h.plate([-0.2, 0., 0.], [0.08, 0.2, 0.2], 0., HOT);
                fin(h, &[(0.2, 0.5), (0.9, 1.24), (1.34, 1.26), (1.04, 0.44)], SLATE);
                slit(h, (0.1, 0.34), (1.04, 0.32), 0.43, 0.024, RED);
                slit(h, (0.1, -0.34), (1.04, -0.32), 0.43, 0.024, RED);
                h.mirrored(|h| fin(h, &[(1.16, 0.1), (1.56, 0.5), (1.72, 0.46), (1.4, 0.)], STEEL));
                // The boom with the sight on it.
                h.tube([0.2, 0.62, 0.], [-0.7, 1.02, 0.], 0.04, 0.03, 6, STEEL);
                h.tube([-0.7, 1.02, 0.], [-1.24, 0.82, 0.], 0.03, 0.02, 6, STEEL);
                h.plate([-1.28, 0.78, 0.], [0.08, 0.08, 0.08], 0.02, HOT);
            });
            for s in [1., -1.] {
                u.part([0.1, s * 0.3, 0.], Motion::Swing { amp: 0.1 * s, rate: 1.7 }, |h| {
                    h.with(Transform::from_scale(Vec3::new(1., s, 1.)), |h| {
                        body(h, &[(0.1, 0.32), (-0.6, 0.42), (-1.44, 0.14), (-1.5, 0.02), (-0.7, 0.06), (0.1, -0.1)], 0.36, SLATE);
                        for i in 0..5 {
                            let x = -1.34 + i as f32 * 0.24;
                            h.prism(&[(x, 0.1), (x + 0.15, 0.1), (x + 0.03, -0.18)], 0.26, 0.02, 0.05, STEEL);
                        }
                        slit(h, (-1.2, 0.18), (-0.3, 0.26), 0.36, 0.022, RED);
                    });
                });
            }
            u
        }
        // Saw: nothing but edge.
        "saw_star" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.24], [0., 0., 0.26], 0.64, 0.46, 9, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.27), |h| {
                    h.ring(0.3, 0.035, 0.02, 0., TAU, RED);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: 8.5, tilt: 0.18 }, |h| {
                h.ring(0.9, 0.2, 0.07, 0., TAU, SLATE);
                around(h, 9, |h, _| {
                    h.prism(&[(0.94, -0.26), (1.26, -0.1), (1.5, 0.2), (1.1, 0.16), (0.96, 0.26)], 0.07, 0.03, 0.04, STEEL);
                });
                around(h, 3, |h, _| slit(h, (0.8, 0.), (1.02, 0.), 0.075, 0.03, RED));
            });
            u.tumbling()
        }
        // Crab: a gun carriage that walks the sea floor.
        "vent_crab" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.1, -0.34), (-0.66, 0.06), (0.4, 0.24), (1.1, 0.02), (1.24, -0.34), (0.8, -0.6), (-0.7, -0.6)], 0.56, BLACK);
                body(h, &[(-0.4, 0.06), (0.1, 0.46), (0.74, 0.44), (1.0, 0.06)], 0.32, SLATE);
                slit(h, (-0.84, -0.18), (0.8, -0.1), 0.55, 0.026, RED);
                slit(h, (-0.1, 0.2), (0.66, 0.26), 0.31, 0.022, RED);
            });
            for (i, (x, z)) in [(-0.72, 0.46), (0.1, 0.56), (0.9, 0.46), (-0.3, -0.5), (0.6, -0.5)].into_iter().enumerate() {
                let s = if x < 0.1 { -1. } else { 1. };
                u.part([x, -0.36, z], Motion::Swing { amp: if i % 2 == 0 { 0.13 } else { -0.13 }, rate: 4.6 }, |h| {
                    h.prism(&[(-0.1, 0.1), (0.1, 0.1), (s * 0.46 + 0.07, 0.2), (s * 0.46 - 0.05, 0.02)], 0.09, 0.03, 0.04, SLATE);
                    h.prism(&[(s * 0.46 - 0.08, 0.16), (s * 0.46 + 0.08, 0.16), (s * 0.62 + 0.03, -0.62), (s * 0.62 - 0.03, -0.62)], 0.07, 0.02, 0.03, STEEL);
                });
            }
            for (z, period) in [(0.34, 1.4), (-0.2, 1.8)] {
                u.part([-0.1, 0.3, z], Motion::Recoil { travel: 0.1, period }, |h| railgun(h, 1.34, 0.08));
            }
            u
        }
        // Cyst: plates folded over a charge that keeps ticking.
        "pearl_cyst" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.4], [0., 0., 0.4], 0.62, 0.5, 7, SLATE);
                around(h, 7, |h, _| slit(h, (0.14, 0.), (0.4, 0.), 0.41, 0.04, HOT));
            });
            u.part([0.; 3], Motion::Gyro { rate: 0.35, tilt: 0.16 }, |h| {
                around(h, 5, |h, i| {
                    h.prism(&[(0.56, -0.5), (1.0, -0.66), (1.4, -0.2), (1.44, 0.24), (1.04, 0.56), (0.7, 0.42), (0.86, 0.)], 0.38, 0.13, 0.2, if i % 2 == 0 { BLACK } else { SLATE });
                    slit(h, (1.0, -0.4), (1.24, 0.1), 0.385, 0.026, RED);
                });
            });
            u.tumbling()
        }
        // Lash: a torpedo that trails its own nets.
        "ribbon_squid" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.5, 0.), (-0.9, 0.3), (0.1, 0.34), (0.5, 0.16), (0.5, -0.16), (0.1, -0.34), (-0.9, -0.3)], 0.3, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.5, |h| fin(h, &[(-1.0, 0.24), (-0.5, 0.86), (-0.14, 0.84), (-0.1, 0.24)], SLATE));
                });
                slit(h, (-1.2, 0.), (0.2, 0.), 0.3, 0.036, RED);
            });
            for i in 0..4 {
                let k = i as f32 - 1.5;
                u.part([0.46, k * 0.13, 0.08 * k], Motion::Swing { amp: 0.17, rate: 3. + 0.4 * k }, |h| {
                    h.tube([0., 0., 0.], [0.62, k * 0.14, 0.], 0.045, 0.034, 6, SLATE);
                    h.tube([0.62, k * 0.14, 0.], [1.14, k * 0.1, 0.], 0.034, 0.02, 6, STEEL);
                    h.plate([1.16, k * 0.1, 0.], [0.06, 0.03, 0.03], 0., RED);
                });
            }
            u
        }
        _ => return None,
    })
}

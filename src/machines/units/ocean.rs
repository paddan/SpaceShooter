//! Open Sea: the unmanned fleet, and what it keeps under the surface.

use super::*;

pub const NAMES: [&str; 7] = ["submarine", "serpent", "cutter", "flying_fish", "tern", "medusa", "urchin"];

pub fn unit(name: &str) -> Option<Unit> {
    Some(match name {
        // Submarine: a black shape that breaks the surface to fire.
        "submarine" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.7, -0.14), (-1.3, 0.16), (-0.4, 0.3), (0.9, 0.26), (1.6, 0.02), (1.66, -0.16), (0.9, -0.42), (-1.1, -0.42)], 0.46, BLACK);
                body(h, &[(-0.42, 0.24), (-0.12, 0.62), (0.44, 0.62), (0.76, 0.22)], 0.16, SLATE);
                // Launch cells along the back.
                for i in 0..5 {
                    slit(h, (0.42 + i as f32 * 0.17, 0.02), (0.42 + i as f32 * 0.17, 0.16), 0.42, 0.024, RED);
                }
                slit(h, (-1.42, -0.08), (-0.2, -0.02), 0.4, 0.026, RED);
                slit(h, (-0.24, 0.46), (0.2, 0.5), 0.165, 0.022, RED);
                fin(h, &[(1.14, 0.1), (1.36, 0.7), (1.62, 0.72), (1.58, -0.04)], SLATE);
                fin(h, &[(1.14, -0.3), (1.34, -0.78), (1.6, -0.76), (1.56, -0.1)], SLATE);
            });
            u.part([1.7, -0.08, 0.], Motion::Turn(17.), |h| {
                h.plate([0.; 3], [0.05, 0.44, 0.05], 0., STEEL);
            });
            u.part([-0.1, 0.62, 0.], Motion::Scan { amp: 0.8, rate: 0.6 }, |h| railgun(h, 0.82, 0.05));
            u
        }
        // Serpent: the head of a chain that swims.
        "serpent" => {
            let mut u = Unit::new(|h| {
                h.mirrored(|h| {
                    h.prism(&[(-1.62, 0.12), (-1.3, 0.46), (-0.3, 0.8), (0.7, 0.74), (1., 0.3), (0.4, 0.16), (-0.7, 0.2)], 0.42, 0.14, 0.22, BLACK);
                    slit(h, (-1.24, 0.3), (-0.2, 0.56), 0.42, 0.034, RED);
                    fin(h, &[(-0.1, 0.7), (0.62, 1.34), (1.12, 1.4), (0.8, 0.6)], SLATE);
                    // Cutting plates inside the mouth.
                    for i in 0..4 {
                        let x = -1.2 + i as f32 * 0.24;
                        h.prism(&[(x, 0.24), (x + 0.16, 0.24), (x + 0.02, 0.05)], 0.2, 0.02, 0.05, STEEL);
                    }
                });
                body(h, &[(-0.6, 0.18), (0.8, 0.3), (1.06, 0.), (0.8, -0.3), (-0.6, -0.18), (-0.36, 0.)], 0.3, SLATE);
                h.plate([-0.44, 0., 0.], [0.06, 0.13, 0.16], 0., HOT);
            });
            u.part([0.5, 0.52, 0.2], Motion::Recoil { travel: 0.08, period: 1.5 }, |h| railgun(h, 0.9, 0.06));
            u
        }
        // Cutter: a knife on the waves with a gun it never lowers.
        "cutter" => {
            let mut u = Unit::new(|h| {
                h.prism(&[(-1.76, -0.3), (-1.2, -0.96), (1.1, -0.96), (1.5, -0.3), (1.1, -0.2), (-1.2, -0.24)], 0.44, 0.1, 0.16, BLACK);
                body(h, &[(-0.5, -0.24), (-0.1, 0.3), (0.5, 0.4), (0.9, 0.14), (1.2, -0.24)], 0.3, SLATE);
                body(h, &[(0.22, 0.32), (0.34, 1.0), (0.5, 1.04), (0.62, 0.3)], 0.08, STEEL);
                slit(h, (-1.4, -0.42), (1.2, -0.42), 0.4, 0.022, RED);
                slit(h, (-0.16, 0.08), (0.5, 0.16), 0.28, 0.026, RED);
                slit(h, (0.4, 0.66), (0.44, 0.94), 0.085, 0.018, RED);
            });
            u.part([-0.62, -0.1, 0.], Motion::Swing { amp: 0.08, rate: 0.9 }, |h| {
                body(h, &[(-0.26, -0.12), (-0.12, 0.12), (0.22, 0.12), (0.3, -0.12)], 0.2, BLACK);
                railgun(h, 0.98, 0.06);
            });
            u
        }
        // Flying fish: a missile that skips from wave to wave.
        "flying_fish" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.6, 0.), (-0.7, 0.2), (0.6, 0.22), (1., 0.), (0.6, -0.2), (-0.7, -0.18)], 0.2, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.4, |h| {
                        fin(h, &[(-0.5, 0.12), (0.3, 1.3), (0.62, 1.32), (0.22, 0.14)], SLATE);
                        slit(h, (-0.24, 0.42), (0.36, 1.24), 0.058, 0.02, RED);
                    });
                    fin(h, &[(0.62, 0.1), (1.1, 0.62), (1.34, 0.62), (0.94, 0.06)], STEEL);
                });
                slit(h, (-1.2, 0.), (-0.4, 0.02), 0.19, 0.028, RED);
            });
            u.burner([0.96, 0., 0.], 0.85, 0.11);
            u
        }
        // Tern: gull wings, no gull.
        "tern" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.3, -0.04), (-0.5, 0.18), (0.6, 0.2), (1.02, 0.04), (0.6, -0.16), (-0.5, -0.18)], 0.2, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.62, |h| fin(h, &[(-0.44, 0.1), (-0.3, 0.76), (0.12, 0.8), (0.42, 0.12)], SLATE));
                    fin(h, &[(-0.32, 0.6), (0.52, 1.5), (0.94, 1.54), (0.14, 0.62)], BLACK);
                    slit(h, (-0.1, 0.78), (0.66, 1.46), 0.058, 0.018, RED);
                });
                slit(h, (-0.98, 0.), (-0.2, 0.03), 0.19, 0.024, RED);
            });
            u.burner([0.96, 0.02, 0.], 0.75, 0.1);
            u
        }
        // Medusa: a hovering ring that lets cables down to feel for you.
        "medusa" => {
            let mut u = Unit::new(|h| {
                h.tube([0., -0.12, 0.], [0., 0.42, 0.], 0.98, 0.42, 10, BLACK);
                h.tube([0., 0.42, 0.], [0., 0.6, 0.], 0.42, 0.24, 10, SLATE);
                h.tube([0., -0.3, 0.], [0., -0.12, 0.], 0.6, 1.08, 10, SLATE);
                for i in 0..5 {
                    let x = i as f32 * 0.38 - 0.76;
                    let z = (1.02 - x * x).max(0.04).sqrt();
                    h.plate([x, -0.12, z], [0.13, 0.024, 0.03], 0., RED);
                }
                h.tube([0., -0.44, 0.], [0., -0.28, 0.], 0.2, 0.36, 10, HOT);
            });
            u.part([0., 0.1, 0.], Motion::Gyro { rate: 0., tilt: 0.12 }, |h| {
                h.mirrored(|h| {
                    h.plate([0., 0., 0.], [1.2, 0.02, 0.4], 0.01, STEEL);
                });
            });
            for i in 0..5 {
                let k = i as f32 - 2.;
                u.part([k * 0.26, -0.4, 0.1 * (i % 2) as f32], Motion::Swing { amp: 0.16, rate: 1.4 + 0.2 * k }, |h| {
                    let long = 1.05 - 0.14 * k.abs();
                    h.tube([0., 0., 0.], [k * 0.05, -long, 0.], 0.035, 0.025, 6, SLATE);
                    h.prism(&[(k * 0.05 - 0.07, -long + 0.06), (k * 0.05, -long - 0.2), (k * 0.05 + 0.07, -long + 0.06)], 0.05, 0.01, 0.02, HOT);
                });
            }
            u.tumbling()
        }
        // Urchin: a mine with its fuses out.
        "urchin" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.5], [0., 0., 0.], 0.4, 0.8, 8, SLATE);
                h.tube([0., 0., 0.], [0., 0., 0.5], 0.8, 0.4, 8, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.51), |h| {
                    h.ring(0.24, 0.04, 0.02, 0., TAU, RED);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: 1.3, tilt: 0.5 }, |h| {
                around(h, 9, |h, i| {
                    let long = if i % 3 == 0 { 1.56 } else { 1.3 };
                    h.tube([0.6, 0., 0.], [long, 0., 0.], 0.1, 0.02, 5, STEEL);
                    h.plate([0.82, 0., 0.], [0.025, 0.11, 0.11], 0., RED);
                });
                for z in [-1., 1.] {
                    h.tube([0., 0., z * 0.4], [0.2, 0.1, z * 1.1], 0.1, 0.02, 5, STEEL);
                }
            });
            u.tumbling()
        }
        _ => return None,
    })
}

//! Crown of Ash: what the steelworks sends out before it has cooled.

use super::*;

pub const NAMES: [&str; 7] = ["cinder_imp", "glass_kite", "magma_ram", "slag_wheel", "basalt_organ", "sun_mine", "rift_wasp"];

pub fn unit(name: &str) -> Option<Unit> {
    Some(match name {
        // Cinder: a dart with a hot edge.
        "cinder_imp" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.5, -0.02), (-0.4, 0.22), (0.7, 0.24), (0.98, 0.02), (0.7, -0.2), (-0.4, -0.2)], 0.22, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.55, |h| {
                        fin(h, &[(-0.5, 0.14), (0.32, 1.24), (0.98, 1.36), (0.66, 0.16)], SLATE);
                        slit(h, (-0.2, 0.4), (0.5, 1.22), 0.058, 0.026, HOT);
                    });
                });
                slit(h, (-1.1, 0.), (-0.2, 0.02), 0.21, 0.036, RED);
            });
            u.burner([0.94, 0.02, 0.], 0.9, 0.13);
            u
        }
        // Kite: a flat bomber folded out of three plates.
        "glass_kite" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.6, 0.), (-0.2, 0.24), (0.8, 0.2), (1.1, 0.), (0.8, -0.2), (-0.2, -0.24)], 0.3, BLACK);
                h.mirrored(|h| {
                    leaning(h, 0.42, |h| {
                        fin(h, &[(-1.04, 0.1), (0.5, 1.48), (0.96, 1.5), (0.62, 0.7), (0.98, 0.12)], BLACK);
                        fin(h, &[(-0.5, 0.18), (0.36, 0.9), (0.44, 0.5), (0.74, 0.2)], STEEL);
                        slit(h, (-0.72, 0.34), (0.56, 1.4), 0.062, 0.02, RED);
                    });
                });
                slit(h, (-1.2, 0.), (0.1, 0.), 0.3, 0.028, RED);
            });
            u.burner([1.04, 0.08, 0.], 0.6, 0.09);
            u.burner([1.04, -0.08, 0.], 0.6, 0.09);
            u
        }
        // Ram: a wedge of armour with engines behind it, and no brakes.
        "magma_ram" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.74, 0.02), (-0.8, 0.52), (0.4, 0.68), (1.3, 0.5), (1.44, 0.), (1.3, -0.5), (0.4, -0.68), (-0.8, -0.46)], 0.5, BLACK);
                h.mirrored(|h| {
                    h.with(Transform::from_xyz(0., 0., 0.4), |h| {
                        h.prism(&[(-1.5, 0.08), (-0.7, 0.44), (0.1, 0.52), (0.4, 0.14)], 0.2, 0.08, 0.12, SLATE);
                    });
                    fin(h, &[(0.3, 0.56), (0.86, 1.14), (1.32, 1.18), (1.2, 0.44)], SLATE);
                    slit(h, (-1.3, 0.12), (0.2, 0.34), 0.615, 0.034, RED);
                    slit(h, (0.62, 0.2), (1.14, 0.2), 0.5, 0.03, HOT);
                });
            });
            u.burner([1.4, 0.26, 0.], 0.95, 0.17);
            u.burner([1.4, -0.26, 0.], 0.95, 0.17);
            u
        }
        // Wheel: a cutting disc that lost its machine.
        "slag_wheel" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.34], [0., 0., 0.36], 0.5, 0.4, 8, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.37), |h| {
                    h.ring(0.26, 0.05, 0.02, 0., TAU, HOT);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: 6.2, tilt: 0.24 }, |h| {
                h.ring(1.06, 0.24, 0.16, 0., TAU, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.17), |h| {
                    h.ring(1.06, 0.026, 0.02, 0., TAU, RED);
                });
                around(h, 4, |h, _| {
                    h.prism(&[(0.4, -0.14), (0.9, -0.08), (0.9, 0.08), (0.4, 0.14)], 0.1, 0.03, 0.04, SLATE);
                });
                around(h, 11, |h, _| {
                    h.prism(&[(1.22, -0.24), (1.56, -0.04), (1.62, 0.16), (1.24, 0.2)], 0.12, 0.04, 0.06, STEEL);
                });
            });
            u.tumbling()
        }
        // Organ: a battery of tubes on tracks, tuned to one note.
        "basalt_organ" => {
            let mut u = Unit::new(|h| {
                h.prism(&[(-1.5, -0.62), (-1.24, -0.28), (1.24, -0.28), (1.5, -0.62), (1.2, -0.98), (-1.2, -0.98)], 0.62, 0.08, 0.12, BLACK);
                body(h, &[(-1.1, -0.3), (-0.7, 0.04), (0.9, 0.1), (1.2, -0.3)], 0.48, SLATE);
                for i in 0..6 {
                    let x = i as f32 * 0.44 - 1.1;
                    slit(h, (x - 0.12, -0.63), (x + 0.12, -0.63), 0.615, 0.03, STEEL);
                }
                slit(h, (-0.8, -0.12), (0.9, -0.08), 0.48, 0.026, RED);
            });
            u.part([0.3, 0., 0.], Motion::Swing { amp: 0.06, rate: 0.7 }, |h| {
                h.with(Transform::from_rotation(Quat::from_rotation_z(-0.62)), |h| {
                    body(h, &[(-0.7, -0.1), (-0.7, 0.62), (0.5, 0.62), (0.7, -0.1)], 0.46, BLACK);
                    for (i, y) in [0.02, 0.26, 0.5].into_iter().enumerate() {
                        for z in [-0.24, 0.24] {
                            h.tube([-0.7, y, z], [-1.24 - 0.08 * i as f32, y, z], 0.1, 0.085, 8, STEEL);
                            h.tube([-1.24 - 0.08 * i as f32, y, z], [-1.27 - 0.08 * i as f32, y, z], 0.055, 0.055, 6, HOT);
                        }
                    }
                    slit(h, (-0.5, 0.26), (0.44, 0.26), 0.46, 0.028, RED);
                });
            });
            u
        }
        // Mine: a shell around something that wants out.
        "sun_mine" => {
            let mut u = Unit::new(|h| {
                h.tube([0., 0., -0.5], [0., 0., 0.], 0.36, 0.72, 9, BLACK);
                h.tube([0., 0., 0.], [0., 0., 0.44], 0.72, 0.5, 9, BLACK);
                h.with(Transform::from_xyz(0., 0., 0.45), |h| {
                    h.ring(0.32, 0.09, 0.03, 0., TAU, HOT);
                });
            });
            u.part([0.; 3], Motion::Gyro { rate: -0.9, tilt: 0.3 }, |h| {
                around(h, 6, |h, i| {
                    h.prism(&[(0.86, -0.4), (1.2, -0.5), (1.34, -0.1), (1.34, 0.2), (1.16, 0.46), (0.86, 0.36), (0.98, 0.)], 0.26, 0.08, 0.12, if i % 2 == 0 { SLATE } else { BLACK });
                    h.tube([1.2, 0., 0.], [1.7, 0., 0.], 0.07, 0.02, 5, STEEL);
                    slit(h, (1.06, -0.3), (1.2, 0.22), 0.265, 0.026, RED);
                });
            });
            u.tumbling()
        }
        // Wasp: a gunship that holds its sting under it.
        "rift_wasp" => {
            let mut u = Unit::new(|h| {
                body(h, &[(-1.5, 0.1), (-0.7, 0.4), (0.4, 0.42), (1.16, 0.16), (1.7, 0.1), (1.1, -0.1), (0.3, -0.26), (-0.8, -0.16)], 0.34, BLACK);
                leaning(h, 0.7, |h| {
                    fin(h, &[(-0.5, 0.3), (0.24, 1.46), (0.7, 1.5), (0.62, 0.32)], SLATE);
                    slit(h, (-0.2, 0.6), (0.36, 1.4), 0.058, 0.02, RED);
                });
                fin(h, &[(0.9, 0.12), (1.32, 0.7), (1.64, 0.72), (1.44, 0.1)], SLATE);
                slit(h, (-1.24, 0.14), (-0.3, 0.2), 0.335, 0.036, RED);
                slit(h, (0.4, 0.2), (1.1, 0.12), 0.33, 0.024, RED);
            });
            u.part([-0.1, -0.24, 0.14], Motion::Swing { amp: 0.14, rate: 0.9 }, |h| {
                h.prism(&[(-0.2, 0.08), (0.36, 0.08), (0.24, -0.26), (-0.12, -0.26)], 0.2, 0.05, 0.08, SLATE);
                h.with(Transform::from_xyz(0., -0.22, 0.), |h| railgun(h, 1.3, 0.07));
            });
            u.burner([1.3, 0.04, 0.], 0.7, 0.13);
            u
        }
        _ => return None,
    })
}

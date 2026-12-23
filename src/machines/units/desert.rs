//! Desert: the first line, built for open ground.

use super::*;

pub const NAMES: [&str; 8] = [
    "sun_mote",
    "dune_censer",
    "amber_sail",
    "shard_nest",
    "resonator",
    "glass_barge",
    "ember_cyst",
    "orbit_wheel",
];

pub fn unit(name: &str) -> Option<Unit> {
    Some(match name {
        // Interceptor: a thrown knife.
        "sun_mote" => {
            let mut u = Unit::new(|h| {
                h.prism(&[(-1.6, -0.02), (-0.25, 0.25), (0.72, 0.21), (1., 0.02), (0.74, -0.19), (-0.2, -0.21)], 0.24, 0.13, 0.19, BLACK);
                h.prism(&[(-0.2, 0.12), (0.2, 0.36), (0.95, 0.34), (0.75, 0.1)], 0.12, 0.05, 0.08, SLATE);
                h.mirrored(|h| {
                    h.prism(&[(-0.42, 0.12), (0.98, 1.06), (1.38, 1.06), (0.76, 0.14)], 0.055, 0.03, 0.035, SLATE);
                    slit(h, (0.62, 0.72), (1.08, 1.02), 0.056, 0.014, RED);
                });
                slit(h, (-0.86, 0.045), (-0.22, 0.075), 0.225, 0.022, RED);
            });
            u.burner([0.94, 0., 0.], 0.75, 0.1);
            u
        }
        // Gunship: a wedge flying around one long railgun.
        "dune_censer" => {
            let mut u = Unit::new(|h| {
                h.prism(&[(-1.42, -0.12), (-0.6, 0.24), (0.3, 0.42), (1.15, 0.32), (1.34, 0.04), (0.92, -0.27), (-0.5, -0.31)], 0.4, 0.2, 0.3, BLACK);
                h.prism(&[(-0.3, 0.3), (0.42, 0.66), (1.32, 0.74), (1.02, 0.28)], 0.17, 0.09, 0.12, SLATE);
                // Outboard engine, canted along the flank.
                h.with(Transform::from_xyz(0., 0., 0.44), |h| {
                    h.prism(&[(-0.2, -0.1), (0.22, 0.12), (0.98, 0.1), (1.18, -0.06), (0.92, -0.24), (0.05, -0.26)], 0.13, 0.07, 0.1, SLATE);
                    h.plate([1.08, -0.07, 0.], [0.05, 0.08, 0.07], 0., HOT);
                });
                h.prism(&[(0.02, -0.24), (0.78, -0.98), (1.14, -0.98), (0.78, -0.2)], 0.07, 0.04, 0.04, SLATE);
                slit(h, (-1.04, -0.045), (-0.42, 0.17), 0.36, 0.024, RED);
                slit(h, (0.72, -0.86), (1.02, -0.9), 0.072, 0.014, RED);
            });
            u.part([0.1, -0.42, 0.12], Motion::Recoil { travel: 0.1, period: 1.3 }, |h| railgun(h, 1.62, 0.085));
            u.burner([1.2, 0.05, 0.], 0.8, 0.12);
            u
        }
        // Lancer: forward-swept wings behind a needle.
        "amber_sail" => {
            let mut u = Unit::new(|h| {
                h.prism(&[(-1.75, 0.), (-0.3, 0.16), (0.62, 0.15), (1.02, 0.), (0.62, -0.13), (-0.3, -0.13)], 0.17, 0.09, 0.13, BLACK);
                h.mirrored(|h| {
                    h.prism(&[(0.86, 0.06), (0.1, 0.08), (-0.62, 1.2), (-0.4, 1.3), (0.5, 0.52)], 0.05, 0.028, 0.032, SLATE);
                    h.prism(&[(0.66, 0.08), (1.24, 0.54), (1.5, 0.52), (1.02, 0.05)], 0.05, 0.02, 0.03, BLACK);
                    slit(h, (0.02, 0.34), (-0.5, 1.13), 0.052, 0.016, RED);
                });
                slit(h, (-1.2, 0.018), (-0.28, 0.035), 0.155, 0.018, RED);
            });
            u.burner([0.96, 0.02, 0.], 0.95, 0.085);
            u
        }
        // Main battle tank: no crew, so there is nothing to see over it.
        "shard_nest" => {
            let mut u = Unit::new(|h| {
                h.prism(&[(-1.42, -0.56), (-1.02, -0.97), (1.1, -0.97), (1.42, -0.6), (1.2, -0.34), (-1.1, -0.34)], 0.46, 0.04, 0.06, BLACK);
                // Skirts fall over the running gear like a blade.
                for z in [-0.6, 0.6] {
                    h.with(Transform::from_xyz(0., 0., z), |h| {
                        h.prism(&[(-1.62, -0.62), (-1.06, -0.24), (1.3, -0.2), (1.52, -0.52), (1.02, -0.76), (0.3, -0.7), (-0.4, -0.78), (-1.1, -0.72)], 0.08, 0.05, 0.06, SLATE);
                    });
                }
                h.prism(&[(-1.36, -0.36), (-0.62, 0.), (0.9, 0.06), (1.38, -0.26)], 0.52, 0.16, 0.24, BLACK);
                h.prism(&[(-0.86, 0.06), (-0.2, 0.3), (0.78, 0.4), (1.18, 0.24), (0.86, 0.02), (-0.5, -0.02)], 0.36, 0.13, 0.24, SLATE);
                slit(h, (-0.52, 0.1), (0.06, 0.2), 0.33, 0.02, RED);
                slit(h, (-1.1, -0.44), (1.02, -0.4), 0.685, 0.012, RED);
                // Sealed launch cells along the back.
                for i in 0..4 {
                    let x = 0.36 + i as f32 * 0.17;
                    slit(h, (x, 0.12), (x + 0.07, 0.29), 0.35, 0.012, RED);
                }
            });
            for i in 0..5 {
                u.part([-0.88 + i as f32 * 0.44, -0.79, 0.5], Motion::Spin(3.4), |h| {
                    h.tube([0., 0., -0.1], [0., 0., 0.12], 0.19, 0.19, 14, BLACK);
                    h.ring(0.12, 0.022, 0.03, 0., std::f32::consts::TAU, STEEL);
                    h.plate([0., 0., 0.11], [0.12, 0.022, 0.02], 0., STEEL);
                });
            }
            u.part([-0.42, 0.2, 0.], Motion::Swing { amp: 0.07, rate: 0.9 }, |h| railgun(h, 1.24, 0.075));
            u
        }
        // Sentinel: a black splinter inside its own orbiting guns.
        "resonator" => {
            let mut u = Unit::new(|h| {
                h.prism(&[(-0.5, 0.05), (-0.1, 1.04), (0.12, 1.04), (0.5, 0.1), (0.16, -1.04), (-0.12, -1.04)], 0.34, 0.17, 0.27, BLACK);
                h.prism(&[(-0.66, 0.), (-0.2, 0.3), (0.62, 0.22), (0.78, 0.), (0.62, -0.2), (-0.2, -0.26)], 0.2, 0.09, 0.14, SLATE);
                slit(h, (-0.03, -0.62), (0.01, 0.62), 0.35, 0.026, RED);
            });
            u.part([0.; 3], Motion::Spin(1.15), |h| {
                for i in 0..4 {
                    h.with(Transform::from_rotation(Quat::from_rotation_z(i as f32 * std::f32::consts::FRAC_PI_2)), |h| {
                        h.prism(&[(1.02, -0.52), (1.5, -0.1), (1.6, 0.32), (1.3, 0.62), (1.34, 0.12), (1.14, -0.12)], 0.13, 0.05, 0.08, SLATE);
                        slit(h, (1.24, -0.2), (1.44, 0.3), 0.135, 0.018, RED);
                    });
                }
            });
            u.part([0.; 3], Motion::Gyro { rate: -2.1, tilt: 0.7 }, |h| {
                for i in 0..3 {
                    h.ring(0.86, 0.035, 0.07, i as f32 * 2.0944, 1.35, STEEL);
                }
            });
            u.tumbling()
        }
        // Assault carrier: a stealth frigate with its bays sealed.
        "glass_barge" => {
            let mut u = Unit::new(|h| {
                h.prism(&[(-1.72, -0.1), (-0.95, 0.18), (0.55, 0.34), (1.45, 0.32), (1.62, 0.02), (1.2, -0.3), (-0.8, -0.34)], 0.46, 0.2, 0.34, BLACK);
                h.prism(&[(-0.35, 0.24), (0.3, 0.6), (1.1, 0.7), (1.46, 0.3)], 0.22, 0.12, 0.17, SLATE);
                h.prism(&[(0.72, 0.5), (1.12, 1.12), (1.32, 1.12), (1.2, 0.5)], 0.05, 0.02, 0.03, BLACK);
                h.prism(&[(-0.7, -0.28), (0.5, -0.62), (1.12, -0.6), (1.02, -0.26)], 0.3, 0.12, 0.2, SLATE);
                // The hangar is only a line until something leaves it.
                slit(h, (-0.5, -0.1), (0.98, -0.02), 0.465, 0.026, RED);
                for i in 0..6 {
                    let x = -0.3 + i as f32 * 0.2;
                    slit(h, (x, 0.1), (x + 0.09, 0.19), 0.462, 0.014, STEEL);
                }
                slit(h, (-1.26, -0.05), (-0.8, 0.07), 0.4, 0.02, RED);
            });
            for (y, z) in [(0.14, 0.18), (-0.1, 0.18)] {
                u.burner([1.5, y, z], 0.62, 0.09);
            }
            u
        }
        // Emplacement: a folded predator that stands up to shoot.
        "ember_cyst" => {
            let mut u = Unit::new(|h| {
                for (s, z) in [(-1., 0.3), (1., 0.3), (-0.72, -0.32), (0.72, -0.32)] {
                    h.with(Transform::from_xyz(0., 0., z).with_scale(Vec3::new(s, 1., 1.)), |h| {
                        h.prism(&[(0.12, -0.12), (0.78, 0.4), (0.98, 0.3), (1.4, -1.), (1.2, -0.84), (0.78, -0.02), (0.3, -0.4)], 0.085, 0.045, 0.055, SLATE);
                    });
                }
                h.prism(&[(-0.66, -0.06), (-0.24, 0.28), (0.5, 0.36), (0.82, 0.08), (0.42, -0.34), (-0.36, -0.36)], 0.4, 0.16, 0.26, BLACK);
                slit(h, (-0.32, -0.2), (0.34, -0.14), 0.405, 0.018, RED);
            });
            u.part([0.06, 0.42, 0.], Motion::Swing { amp: 0.2, rate: 0.7 }, |h| {
                h.prism(&[(-0.42, -0.02), (-0.1, 0.2), (0.46, 0.24), (0.66, 0.04), (0.4, -0.16), (-0.2, -0.16)], 0.28, 0.1, 0.18, SLATE);
                slit(h, (-0.22, 0.04), (0.22, 0.09), 0.285, 0.02, RED);
                for z in [-0.18, 0.18] {
                    h.with(Transform::from_xyz(-0.2, -0.02, z), |h| railgun(h, 0.98, 0.052));
                }
            });
            u
        }
        // Hunter disc: three scythes around a sensor that never turns.
        "orbit_wheel" => {
            let mut u = Unit::new(|h| {
                h.prism(&[(-0.62, 0.), (-0.2, 0.34), (0.32, 0.3), (0.56, 0.), (0.32, -0.3), (-0.2, -0.34)], 0.28, 0.12, 0.2, BLACK);
                slit(h, (-0.34, 0.), (0.16, 0.), 0.285, 0.028, RED);
            });
            u.part([0.; 3], Motion::Gyro { rate: -7.5, tilt: 0.3 }, |h| {
                h.ring(0.62, 0.075, 0.12, 0., std::f32::consts::TAU, SLATE);
                for i in 0..3 {
                    h.with(Transform::from_rotation(Quat::from_rotation_z(i as f32 * 2.0944)), |h| {
                        h.prism(&[(0.6, -0.28), (1.08, -0.02), (1.3, 0.42), (1.22, 0.98), (1.02, 0.5), (0.62, 0.28)], 0.06, 0.05, 0.045, STEEL);
                        slit(h, (1.12, 0.16), (1.2, 0.66), 0.062, 0.016, RED);
                    });
                }
            });
            u.tumbling()
        }
        _ => return None,
    })
}

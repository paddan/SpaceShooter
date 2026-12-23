//! THE CHORUS, in world units: the machine every other one on the plain
//! listens to.

use super::*;
use crate::boss::trunk_laser::TRUNK_REST;

/// A walking siege platform. Its feet reach 2.3 below the middle.
pub fn chorus(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        body(h, &[(-2.9, 0.1), (-2., 0.86), (-0.4, 1.3), (1.5, 1.16), (2.6, 0.5), (2.3, -0.36), (0.8, -0.78), (-1.6, -0.62)], 1.15, BLACK);
        body(h, &[(-1.5, 0.9), (-0.5, 1.62), (1.1, 1.72), (1.8, 0.96)], 0.7, SLATE);
        body(h, &[(-2.5, -0.1), (-1.4, 0.2), (1.7, 0.1), (2.2, -0.3), (0.7, -0.66), (-1.5, -0.54)], 1.32, SLATE);
        slit(h, (-2.5, 0.2), (-0.9, 0.82), 1.13, 0.045, RED);
        slit(h, (-2.44, 0.06), (-1.3, 0.44), 1.14, 0.022, RED);
        // Launch cells for what it sows.
        for i in 0..7 {
            let x = -0.6 + i as f32 * 0.32;
            slit(h, (x, 1.02), (x + 0.14, 1.42), 0.72, 0.022, RED);
        }
        slit(h, (-1.2, -0.3), (1.6, -0.22), 1.33, 0.02, RED);
        h.plate([2.42, 0.1, 0.], [0.12, 0.24, 0.6], 0.04, HOT);
    });
    // Four scythe legs, out of step.
    for (i, (x, z)) in [(-1.5, 1.), (1.3, 1.1), (-0.9, -1.), (1.8, -0.9)].into_iter().enumerate() {
        let s = if i % 2 == 0 { 1. } else { -1. };
        p.moving(Stuff::Unit, [x, -0.3, z], Motion::Swing { amp: 0.2 * s, rate: 3.1 }, |h| {
            h.prism(&[(-0.34, 0.2), (0.36, 0.26), (0.66, -0.7), (0.4, -1.06), (0.04, -0.9)], 0.2, 0.07, 0.1, SLATE);
            h.prism(&[(0.6, -0.72), (0.34, -1.04), (-0.12, -1.98), (-0.02, -1.98), (0.4, -1.4)], 0.14, 0.05, 0.08, BLACK);
            slit(h, (0.06, -0.1), (0.36, -0.7), 0.205, 0.018, RED);
        });
    }
    // Reaping drums under the bow.
    for (y, rate) in [(-0.62, 7.), (-1.12, -8.)] {
        p.moving(Stuff::Unit, [-2.4, y, 0.], Motion::Spin(rate), |h| {
            h.tube([0., 0., -1.], [0., 0., 1.], 0.16, 0.16, 8, BLACK);
            around(h, 7, |h, i| {
                h.with(Transform::from_xyz(0., 0., i as f32 * 0.3 - 0.9), |h| {
                    h.prism(&[(0.12, -0.12), (0.46, 0.), (0.62, 0.24), (0.36, 0.16), (0.12, 0.12)], 0.12, 0.03, 0.06, STEEL);
                });
            });
        });
    }
}

/// The ring that calls the herd, standing behind the hull and turning.
pub fn crown(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.ring(2.42, 0.09, 0.16, 0., TAU, SLATE);
        h.with(Transform::from_xyz(0., 0., 0.17), |h| {
            h.ring(2.42, 0.02, 0.012, 0., TAU, RED);
        });
        around(h, 9, |h, i| {
            let reach = if i % 3 == 0 { 3.35 } else { 2.95 };
            h.prism(&[(2.36, -0.2), (2.8, -0.02), (reach, 0.46), (2.72, 0.34), (2.4, 0.26)], 0.09, 0.04, 0.055, if i % 3 == 0 { STEEL } else { BLACK });
        });
    });
}

/// The laser. It hangs from its mount and is aimed by turning around it.
pub fn gun(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -0.34], [0., 0., 0.3], 0.42, 0.36, 8, SLATE);
        h.with(Transform::from_rotation(Quat::from_rotation_z(TRUNK_REST.to_angle() - std::f32::consts::PI)), |h| {
            h.prism(&[(0.3, 0.), (0., 0.34), (-1.05, 0.26), (-1.25, 0.), (-1.05, -0.26), (0., -0.34)], 0.28, 0.12, 0.18, BLACK);
            h.with(Transform::from_xyz(-0.9, 0., 0.), |h| railgun(h, TRUNK_REST.length() - 0.9, 0.15));
            slit(h, (-0.92, 0.), (-0.1, 0.), 0.285, 0.04, RED);
        });
    });
}

//! THE SUN EATER, in world units.

use super::*;

/// Two halves of a blade that open around a furnace.
pub fn head(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-0.5, 0.42), (0.4, 0.74), (1.3, 0.62), (1.3, -0.62), (0.4, -0.74), (-0.5, -0.42)], 0.7, 0.2, 0.3, BLACK);
        h.plate([-0.5, 0., 0.], [0.12, 0.16, 0.4], 0.05, HOT);
        h.mirrored(|h| {
            for (x, reach) in [(0.25, 1.75), (0.72, 1.52)] {
                h.prism(&[(x, 0.6), (x + 0.72, reach), (x + 0.98, reach - 0.06), (x + 0.6, 0.56)], 0.09, 0.05, 0.06, STEEL);
            }
        });
    });
    for s in [1., -1.] {
        p.moving(Stuff::Unit, [0.55, s * 0.22, 0.], Motion::Swing { amp: s * 0.13, rate: 2.3 }, |h| {
            h.with(Transform::from_scale(Vec3::new(1., s, 1.)), |h| {
                h.prism(&[(-2.75, -0.1), (-1.7, 0.5), (-0.4, 0.92), (0.5, 0.74), (0.3, 0.1), (-0.8, 0.02)], 0.62, 0.26, 0.46, SLATE);
                // Teeth that close past each other.
                for i in 0..4 {
                    let x = -2.1 + i as f32 * 0.4 + if s > 0. { 0. } else { 0.2 };
                    h.prism(&[(x, 0.12), (x + 0.1, -0.3), (x + 0.24, 0.1)], 0.16, 0.05, 0.12, STEEL);
                }
                slit(h, (-1.55, 0.28), (-0.5, 0.58), 0.63, 0.036, RED);
            });
        });
    }
}

/// Overlapping barbs, each sliding into the one ahead of it.
pub fn segment(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-1.02, 0.), (-0.62, 0.44), (0.1, 0.7), (0.98, 0.86), (0.56, 0.3), (0.56, -0.3), (0.98, -0.86), (0.1, -0.7), (-0.62, -0.44)], 0.52, 0.22, 0.34, BLACK);
        h.prism(&[(-0.66, 0.), (-0.3, 0.3), (0.7, 0.36), (0.94, 0.), (0.7, -0.36), (-0.3, -0.3)], 0.66, 0.16, 0.24, SLATE);
        h.mirrored(|h| {
            h.prism(&[(-0.1, 0.56), (0.86, 1.34), (1.12, 1.36), (0.62, 0.7)], 0.05, 0.03, 0.035, STEEL);
            slit(h, (-0.5, 0.36), (0.62, 0.68), 0.44, 0.014, RED);
        });
    });
}

/// Mounted by `sandworm::armor_mount`, which lays its xz plane upright.
pub fn armour(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.with(Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)), |h| {
            h.prism(&[(-0.66, 0.16), (-0.24, 0.46), (0.52, 0.52), (0.36, 0.16), (0.52, -0.2), (-0.24, -0.14)], 0.15, 0.12, 0.13, STEEL);
            slit(h, (-0.36, 0.16), (0.2, 0.16), 0.152, 0.016, RED);
        });
    });
}

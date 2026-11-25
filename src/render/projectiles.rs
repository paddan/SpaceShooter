//! Projectile shapes: tracers, plasma bolts, needles, shells and missiles.
//!
//! Every projectile is built along `+x` in units of its collider radius (the
//! bullet entity is scaled by the radius and rotated along its velocity), so
//! the visible body stays honest to the hitbox: its half-width is at most
//! about one radius, and the length gives the sense of speed.
//!
//! Each kind has a glowing core mesh and, for the solid kinds (shell and
//! missile), a lit metal body as a child. Enemy kinds keep the magenta/cyan
//! palette on their glowing parts so threats still read at a glance.

use std::f32::consts::FRAC_PI_2;

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

use crate::combat::BulletKind;

/// Rotation taking a primitive's `+y` axis to `+x`, the flight direction.
fn along_x() -> Quat {
    Quat::from_rotation_z(-FRAC_PI_2)
}

/// A capsule pointing along `+x`, `length` long overall.
fn bolt(radius: f32, length: f32) -> Mesh {
    Mesh::from(Capsule3d::new(radius, (length - 2.0 * radius).max(0.0))).rotated_by(along_x())
}

fn merged(parts: impl IntoIterator<Item = Mesh>) -> Mesh {
    let mut parts = parts.into_iter();
    let mut mesh = parts.next().expect("at least one part");
    for part in parts {
        mesh.merge(&part).expect("primitive meshes share a layout");
    }
    mesh
}

/// The glowing part of each projectile kind.
pub fn core_mesh(kind: BulletKind) -> Mesh {
    match kind {
        // A long, thin tracer streak.
        BulletKind::Player => bolt(0.45, 10.0),
        // A plasma bolt: bright head, tapering tail.
        BulletKind::Orb => merged([
            bolt(0.8, 2.4).translated_by(Vec3::X * 0.4),
            Mesh::from(Cone {
                radius: 0.7,
                height: 2.6,
            })
            .rotated_by(Quat::from_rotation_z(FRAC_PI_2))
            .translated_by(Vec3::X * -1.6),
        ]),
        // A thin, fast needle.
        BulletKind::Dart => bolt(0.3, 6.0),
        // The tracer glowing in a shell's base.
        BulletKind::Shell => Mesh::from(Cylinder::new(0.62, 0.5))
            .rotated_by(along_x())
            .translated_by(Vec3::X * -1.45),
        // Missile warhead tip and exhaust nozzle glow.
        BulletKind::Missile => merged([
            Mesh::from(Cone {
                radius: 0.5,
                height: 1.3,
            })
            .rotated_by(along_x())
            .translated_by(Vec3::X * 2.15),
            Mesh::from(Cylinder::new(0.38, 0.3))
                .rotated_by(along_x())
                .translated_by(Vec3::X * -1.75),
        ]),
    }
}

/// The lit metal body of solid projectiles, or `None` for pure energy shots.
pub fn body_mesh(kind: BulletKind) -> Option<Mesh> {
    match kind {
        // An artillery shell: cylinder with a pointed ogive nose.
        BulletKind::Shell => Some(merged([
            Mesh::from(Cylinder::new(0.7, 2.2)).rotated_by(along_x()),
            Mesh::from(ConicalFrustum {
                radius_top: 0.12,
                radius_bottom: 0.7,
                height: 1.1,
            })
            .rotated_by(along_x())
            .translated_by(Vec3::X * 1.65),
        ])),
        // A missile: slim body plus four tail fins.
        BulletKind::Missile => {
            let fin = |angle: f32| {
                Mesh::from(Cuboid::new(0.8, 0.6, 0.08))
                    .translated_by(Vec3::new(-1.25, 0.65, 0.0))
                    .rotated_by(Quat::from_rotation_x(angle))
            };
            Some(merged([
                Mesh::from(Cylinder::new(0.5, 3.4)).rotated_by(along_x()),
                fin(0.0),
                fin(FRAC_PI_2),
                fin(2.0 * FRAC_PI_2),
                fin(3.0 * FRAC_PI_2),
            ]))
        }
        _ => None,
    }
}

/// HDR colour of a kind's glow: warm for the player, magenta or cyan for
/// enemy threats.
pub fn glow_color(kind: BulletKind) -> LinearRgba {
    match kind {
        BulletKind::Player => LinearRgba::rgb(6.0, 2.6, 0.6),
        BulletKind::Orb => LinearRgba::rgb(6.0, 0.4, 4.0),
        BulletKind::Dart => LinearRgba::rgb(0.4, 4.0, 6.5),
        BulletKind::Shell => LinearRgba::rgb(0.4, 4.0, 6.0),
        BulletKind::Missile => LinearRgba::rgb(6.0, 0.4, 3.6),
    }
}

/// White-hot core material, tinted towards the kind's glow colour.
pub fn core_material(kind: BulletKind) -> StandardMaterial {
    let glow = glow_color(kind);
    let hot = LinearRgba::rgb(
        4.0 + glow.red * 1.2,
        4.0 + glow.green * 1.2,
        4.0 + glow.blue * 1.2,
    );
    // Unlit materials render `base_color` only, so the HDR colour goes there;
    // `emissive` keeps the same value for clarity.
    StandardMaterial {
        base_color: Color::LinearRgba(hot),
        emissive: hot,
        unlit: true,
        fog_enabled: false,
        ..default()
    }
}

/// Soft additive glow around a core, sampled from a radial-gradient sprite.
pub fn glow_material(kind: BulletKind, sprite: Handle<Image>) -> StandardMaterial {
    let glow = glow_color(kind);
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba { alpha: 1.0, ..glow * 1.6 }),
        base_color_texture: Some(sprite),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }
}

/// Unit quad in the gameplay plane, stretched by [`glow_transform`].
pub fn glow_mesh() -> Mesh {
    Mesh::from(Rectangle::new(2.0, 2.0))
}

/// Places the glow quad around the core: centred on it, a little longer and
/// much wider, so the sprite's soft falloff surrounds the hot core.
pub fn glow_transform(kind: BulletKind) -> Transform {
    let (lo, hi) = mesh_bounds(&core_mesh(kind));
    let center = (lo + hi) / 2.0;
    let half = (hi - lo) / 2.0;
    Transform::from_translation(Vec3::new(center.x, center.y, 0.0))
        .with_scale(Vec3::new(half.x * 1.5 + 1.2, half.y.max(half.z) * 2.5 + 0.6, 1.0))
}

/// Gun-metal material for shell and missile bodies.
pub fn body_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(0.42, 0.43, 0.46),
        metallic: 0.85,
        perceptual_roughness: 0.35,
        fog_enabled: false,
        ..default()
    }
}

/// Axis-aligned bounds of a mesh's positions.
pub fn mesh_bounds(mesh: &Mesh) -> (Vec3, Vec3) {
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return (Vec3::ZERO, Vec3::ZERO);
    };
    positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))),
    )
}

/// Bounds of everything drawn for a kind (core plus body).
pub fn silhouette_bounds(kind: BulletKind) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = mesh_bounds(&core_mesh(kind));
    if let Some(body) = body_mesh(kind) {
        let (blo, bhi) = mesh_bounds(&body);
        lo = lo.min(blo);
        hi = hi.max(bhi);
    }
    (lo, hi)
}

pub const ALL_KINDS: [BulletKind; 5] = [
    BulletKind::Player,
    BulletKind::Orb,
    BulletKind::Dart,
    BulletKind::Missile,
    BulletKind::Shell,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_projectile_is_a_round_ball() {
        for kind in ALL_KINDS {
            let (lo, hi) = silhouette_bounds(kind);
            let size = hi - lo;
            assert!(
                size.x >= 2.0 * size.y.max(size.z),
                "{kind:?} must be elongated along its flight, size {size}"
            );
        }
    }

    #[test]
    fn projectiles_stay_honest_to_their_hitbox() {
        // In radius units the collider has half-width 1. The glowing core may
        // not be visibly fatter than the hitbox; missile fins may poke out a
        // little.
        for kind in ALL_KINDS {
            let (lo, hi) = mesh_bounds(&core_mesh(kind));
            let half_width = (hi.y - lo.y).max(hi.z - lo.z) / 2.0;
            assert!(half_width <= 1.0, "{kind:?} core half-width {half_width}");
        }
        let (lo, hi) = silhouette_bounds(BulletKind::Missile);
        assert!((hi.y - lo.y) / 2.0 <= 1.3);
    }

    #[test]
    fn solid_kinds_have_metal_bodies_and_energy_kinds_do_not() {
        assert!(body_mesh(BulletKind::Missile).is_some());
        assert!(body_mesh(BulletKind::Shell).is_some());
        for kind in [BulletKind::Player, BulletKind::Orb, BulletKind::Dart] {
            assert!(body_mesh(kind).is_none(), "{kind:?}");
        }
    }

    #[test]
    fn missile_has_fins_wider_than_its_body() {
        let (lo, hi) = silhouette_bounds(BulletKind::Missile);
        // Body diameter is 1.0.
        assert!(hi.y - lo.y > 1.5 && hi.z - lo.z > 1.5, "fins in both planes");
    }

    #[test]
    fn noses_point_forward() {
        // The pointed end leads: missile warhead and shell nose are at +x.
        for kind in [BulletKind::Missile, BulletKind::Shell] {
            let (lo, hi) = silhouette_bounds(kind);
            assert!(hi.x > -lo.x - 0.5, "{kind:?} nose at +x");
        }
        let (lo, hi) = mesh_bounds(&core_mesh(BulletKind::Missile));
        assert!(hi.x > 2.5 && lo.x < -1.5, "warhead tip and nozzle glow");
    }

    #[test]
    fn cores_are_white_hot() {
        // Unlit materials ignore `emissive`: the HDR colour must be the base,
        // and every channel is bright so the core reads white-hot.
        for kind in ALL_KINDS {
            let m = core_material(kind);
            assert!(m.unlit);
            let base = m.base_color.to_linear();
            assert!(base.red.min(base.green).min(base.blue) >= 4.0, "{kind:?} {base:?}");
            assert_eq!(base, m.emissive, "{kind:?}");
        }
    }

    #[test]
    fn glow_surrounds_the_core() {
        for kind in ALL_KINDS {
            let (lo, hi) = mesh_bounds(&core_mesh(kind));
            let glow = glow_transform(kind);
            // The quad is 2x2, so its half extents are the scale.
            assert!(glow.scale.x > (hi.x - lo.x) / 2.0, "{kind:?} longer than core");
            assert!(glow.scale.y > (hi.y - lo.y), "{kind:?} wider than core");
            assert!(glow.translation.x >= lo.x && glow.translation.x <= hi.x);
        }
    }

    #[test]
    fn glow_is_soft_and_additive() {
        let m = glow_material(BulletKind::Orb, Handle::default());
        assert_eq!(m.alpha_mode, AlphaMode::Add);
        assert!(m.base_color_texture.is_some(), "radial sprite gives a soft edge");
        assert!(m.unlit);
    }

    #[test]
    fn enemy_glow_keeps_the_threat_palette() {
        // Magenta: strong red and blue, weak green. Cyan: strong green and blue.
        for kind in [BulletKind::Orb, BulletKind::Missile] {
            let e = glow_color(kind);
            assert!(e.red > 4.0 * e.green && e.blue > 4.0 * e.green, "{kind:?} magenta");
        }
        for kind in [BulletKind::Dart, BulletKind::Shell] {
            let e = glow_color(kind);
            assert!(e.green > 4.0 * e.red && e.blue > 4.0 * e.red, "{kind:?} cyan");
        }
    }
}

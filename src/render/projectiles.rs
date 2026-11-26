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
        // A thin tracer streak. Kept slimmer and shorter than the enemy shots
        // so a full volley does not hide the bullets the player must dodge.
        BulletKind::Player => bolt(0.3, 7.0),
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
        // Rockets: a hot exhaust flame behind the nozzle and a glowing
        // seeker tip, in the threat colour.
        BulletKind::Shell | BulletKind::Missile => {
            let spec = rocket_spec(kind);
            // A short white-hot plume; the orange exhaust particles carry
            // the rest of the flame.
            let flame_len = spec.radius * 2.6;
            let nozzle_end = spec.tail_x() - spec.nozzle_len;
            merged([
                Mesh::from(Cone {
                    radius: spec.nozzle_radius * 0.6,
                    height: flame_len,
                })
                .rotated_by(Quat::from_rotation_z(FRAC_PI_2))
                .translated_by(Vec3::X * (nozzle_end - flame_len / 2.0)),
                Mesh::from(Cylinder::new(spec.nozzle_radius * 0.9, 0.06))
                    .rotated_by(along_x())
                    .translated_by(Vec3::X * nozzle_end),
                Mesh::from(Sphere::new(spec.radius * 0.28))
                    .translated_by(Vec3::X * spec.tip_x()),
            ])
        }
    }
}

/// Proportions of a rocket, in collider-radius units.
#[derive(Debug, Clone, Copy)]
pub struct RocketSpec {
    /// Tube radius.
    pub radius: f32,
    /// Tube length, centred on the origin.
    pub tube_len: f32,
    /// Ogive nose length in front of the tube.
    pub nose_len: f32,
    /// Bell nozzle behind the tube.
    pub nozzle_len: f32,
    pub nozzle_radius: f32,
    /// Tail fin length (along x) and height (out from the tube).
    pub fin: Vec2,
    /// Small forward canards, if any.
    pub canard: Option<Vec2>,
}

impl RocketSpec {
    fn tail_x(&self) -> f32 {
        -self.tube_len / 2.0
    }
    fn tip_x(&self) -> f32 {
        self.tube_len / 2.0 + self.nose_len
    }
    /// Where the exhaust leaves the nozzle.
    pub fn nozzle_x(&self) -> f32 {
        self.tail_x() - self.nozzle_len
    }
}

/// A slim homing missile with canards, or a stubby, heavy tank rocket.
pub fn rocket_spec(kind: BulletKind) -> RocketSpec {
    match kind {
        BulletKind::Shell => RocketSpec {
            radius: 0.55,
            tube_len: 3.0,
            nose_len: 1.15,
            nozzle_len: 0.35,
            nozzle_radius: 0.42,
            fin: Vec2::new(1.0, 0.42),
            canard: None,
        },
        _ => RocketSpec {
            radius: 0.36,
            tube_len: 3.8,
            nose_len: 1.25,
            nozzle_len: 0.3,
            nozzle_radius: 0.3,
            fin: Vec2::new(0.95, 0.5),
            canard: Some(Vec2::new(0.45, 0.28)),
        },
    }
}

/// Four raked fins of `size` around a tube of `radius`, centred at `x`.
fn fins(x: f32, radius: f32, size: Vec2) -> Vec<Mesh> {
    (0..4)
        .map(|i| {
            Mesh::from(Cuboid::new(size.x, size.y, 0.07))
                // Rake the fin back so it reads as swept.
                .rotated_by(Quat::from_rotation_z(0.38))
                .translated_by(Vec3::new(x, radius + size.y * 0.42, 0.0))
                .rotated_by(Quat::from_rotation_x(i as f32 * FRAC_PI_2))
        })
        .collect()
}

/// The lit metal body of solid projectiles, or `None` for pure energy shots.
pub fn body_mesh(kind: BulletKind) -> Option<Mesh> {
    match kind {
        // The rocket's tube and bell nozzle, in dark painted metal.
        BulletKind::Shell | BulletKind::Missile => {
            let spec = rocket_spec(kind);
            Some(merged([
                Mesh::from(Cylinder::new(spec.radius, spec.tube_len)).rotated_by(along_x()),
                Mesh::from(ConicalFrustum {
                    radius_top: spec.radius * 0.8,
                    radius_bottom: spec.nozzle_radius,
                    height: spec.nozzle_len,
                })
                .rotated_by(along_x())
                .translated_by(Vec3::X * (spec.tail_x() - spec.nozzle_len / 2.0)),
            ]))
        }
        _ => None,
    }
}

/// The painted parts of a rocket: nose cone, a band and the fins.
pub fn accent_mesh(kind: BulletKind) -> Option<Mesh> {
    if !matches!(kind, BulletKind::Shell | BulletKind::Missile) {
        return None;
    }
    let spec = rocket_spec(kind);
    let front = spec.tube_len / 2.0;
    let mut parts = vec![
        // Ogive nose: a wide frustum into a short sharp cone.
        Mesh::from(ConicalFrustum {
            radius_top: spec.radius * 0.62,
            radius_bottom: spec.radius,
            height: spec.nose_len * 0.55,
        })
        .rotated_by(along_x())
        .translated_by(Vec3::X * (front + spec.nose_len * 0.275)),
        Mesh::from(Cone {
            radius: spec.radius * 0.62,
            height: spec.nose_len * 0.45,
        })
        .rotated_by(along_x())
        .translated_by(Vec3::X * (front + spec.nose_len * 0.775)),
        // A painted band behind the warhead.
        Mesh::from(Cylinder::new(spec.radius * 1.04, spec.tube_len * 0.06))
            .rotated_by(along_x())
            .translated_by(Vec3::X * (front - spec.tube_len * 0.18)),
    ];
    parts.extend(fins(spec.tail_x() + spec.fin.x * 0.55, spec.radius, spec.fin));
    if let Some(canard) = spec.canard {
        parts.extend(fins(front - spec.tube_len * 0.32, spec.radius, canard));
    }
    Some(merged(parts))
}

/// HDR colour of a kind's glow: warm for the player, magenta or cyan for
/// enemy threats.
pub fn glow_color(kind: BulletKind) -> LinearRgba {
    match kind {
        BulletKind::Player => LinearRgba::rgb(3.2, 1.4, 0.3),
        BulletKind::Orb => LinearRgba::rgb(6.0, 0.4, 4.0),
        BulletKind::Dart => LinearRgba::rgb(0.4, 4.0, 6.5),
        BulletKind::Shell => LinearRgba::rgb(0.4, 4.0, 6.0),
        BulletKind::Missile => LinearRgba::rgb(6.0, 0.4, 3.6),
    }
}

/// White-hot core material, tinted towards the kind's glow colour.
pub fn core_material(kind: BulletKind) -> StandardMaterial {
    let glow = glow_color(kind);
    // Enemy cores burn white-hot; the player's stay warm amber so threats are
    // the brightest thing on screen.
    let white = if kind == BulletKind::Player { 1.5 } else { 4.0 };
    let hot = LinearRgba::rgb(
        white + glow.red * 1.2,
        white + glow.green * 1.2,
        white + glow.blue * 1.2,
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

/// Painted metal for rocket tubes: dark charcoal for the homing missile, olive
/// drab for the tank rocket.
pub fn body_material(kind: BulletKind) -> StandardMaterial {
    let base_color = match kind {
        BulletKind::Shell => Color::srgb(0.24, 0.27, 0.19),
        _ => Color::srgb(0.13, 0.14, 0.16),
    };
    StandardMaterial {
        base_color,
        metallic: 0.55,
        perceptual_roughness: 0.42,
        clearcoat: 0.4,
        fog_enabled: false,
        ..default()
    }
}

/// Paint for the nose, band and fins: signal red on the missile, hazard
/// yellow on the tank rocket.
pub fn accent_material(kind: BulletKind) -> StandardMaterial {
    let base_color = match kind {
        BulletKind::Shell => Color::srgb(0.86, 0.62, 0.10),
        _ => Color::srgb(0.72, 0.08, 0.10),
    };
    StandardMaterial {
        base_color,
        metallic: 0.2,
        perceptual_roughness: 0.38,
        clearcoat: 0.6,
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
    for part in [body_mesh(kind), accent_mesh(kind)].into_iter().flatten() {
        let (plo, phi) = mesh_bounds(&part);
        lo = lo.min(plo);
        hi = hi.max(phi);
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
    fn rockets_have_fins_wider_than_their_tube() {
        for kind in [BulletKind::Missile, BulletKind::Shell] {
            let tube = 2.0 * rocket_spec(kind).radius;
            let (lo, hi) = mesh_bounds(&accent_mesh(kind).unwrap());
            assert!(hi.y - lo.y > 1.4 * tube && hi.z - lo.z > 1.4 * tube, "{kind:?} fins in both planes");
        }
    }

    #[test]
    fn exhaust_flame_trails_the_nozzle() {
        for kind in [BulletKind::Missile, BulletKind::Shell] {
            let (lo, _) = mesh_bounds(&core_mesh(kind));
            assert!(lo.x < rocket_spec(kind).nozzle_x() - 0.8, "{kind:?}");
        }
    }

    #[test]
    fn noses_point_forward() {
        // The pointed end leads: the painted nose reaches further forward
        // than the tube and nozzle reach back.
        for kind in [BulletKind::Missile, BulletKind::Shell] {
            let (_, nose) = mesh_bounds(&accent_mesh(kind).unwrap());
            let (tail, _) = mesh_bounds(&body_mesh(kind).unwrap());
            assert!(nose.x > -tail.x, "{kind:?} nose at +x");
        }
        let (lo, hi) = mesh_bounds(&core_mesh(BulletKind::Missile));
        assert!(hi.x > 2.5 && lo.x < -2.5, "seeker tip and exhaust flame");
    }

    #[test]
    fn cores_are_white_hot() {
        // Unlit materials ignore `emissive`: the HDR colour must be the base,
        // and every channel is bright so the core reads white-hot. The
        // player's core is dimmer than every enemy core.
        let player = core_material(BulletKind::Player).base_color.to_linear();
        for kind in ALL_KINDS {
            let m = core_material(kind);
            assert!(m.unlit);
            let base = m.base_color.to_linear();
            let floor = if kind == BulletKind::Player { 1.5 } else { 4.0 };
            assert!(base.red.min(base.green).min(base.blue) >= floor, "{kind:?} {base:?}");
            if kind != BulletKind::Player {
                assert!(base.red + base.green + base.blue > player.red + player.green + player.blue, "{kind:?}");
            }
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

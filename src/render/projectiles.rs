//! Projectile shapes: tracers, plasma bolts, needles, shells and missiles.
//!
//! Every projectile is built along `+x` in units of its collider radius (the
//! bullet entity is scaled by the radius and rotated along its velocity), so
//! the visible body stays honest to the hitbox: its half-width is at most
//! about one radius, and the length gives the sense of speed.
//!
//! Each kind has a glowing core mesh and, for the solid kinds (shell and
//! missile), a lit metal body as a child. The threats module adds the silhouette
//! and colour of the current level to hostile fire, and the machine module
//! does the same on the machine planet.

pub(crate) mod machine;
pub(crate) mod threats;

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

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

/// A capsule of `radius` from `a` to `b` in the xy plane.
fn segment(a: Vec2, b: Vec2, radius: f32) -> Mesh {
    let d = b - a;
    bolt(radius, d.length() + 2.0 * radius)
        .rotated_by(Quat::from_rotation_z(d.to_angle()))
        .translated_by(((a + b) / 2.0).extend(0.0))
}

/// TIDAL WAVE's crescent: a sliver bowed up along its flight, thick in the
/// belly and thin at the horns, with a foam rim on its crest.
fn crescent() -> Mesh {
    const HALF: f32 = 2.0;
    const SAG: f32 = 0.55;
    const PIECES: usize = 6;
    let arc = |x: f32, lift: f32| Vec2::new(x, SAG * (1.0 - (x / HALF).powi(2)) + lift);
    merged((0..PIECES).flat_map(|i| {
        let x0 = -HALF + 2.0 * HALF * i as f32 / PIECES as f32;
        let x1 = -HALF + 2.0 * HALF * (i + 1) as f32 / PIECES as f32;
        let mid = ((x0 + x1) / 2.0 / HALF).abs();
        let body = 0.24 * (1.0 - 0.6 * mid);
        [segment(arc(x0, 0.0), arc(x1, 0.0), body), segment(arc(x0, 0.2), arc(x1, 0.2), body * 0.4)]
    }))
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
        // A plasma shard: a sharp double-pointed spindle with a thin
        // streak behind it, so it reads as small and fast.
        BulletKind::Orb => merged([
            Mesh::from(Cone {
                radius: 0.75,
                height: 1.3,
            })
            .rotated_by(along_x())
            .translated_by(Vec3::X * 0.65),
            Mesh::from(Cone {
                radius: 0.75,
                height: 3.0,
            })
            .rotated_by(Quat::from_rotation_z(FRAC_PI_2))
            .translated_by(Vec3::X * -1.5),
            bolt(0.16, 5.0).translated_by(Vec3::X * -3.5),
        ]),
        BulletKind::Fork => merged([-1., 1.].into_iter().flat_map(|side| {
            [-1., 1.].map(|x| bolt(0.17, 1.92)
                .rotated_by(Quat::from_rotation_z(-side * 0.46))
                .translated_by(Vec3::new(x, side * 0.35, 0.)))
        })),
        BulletKind::Echo => merged([-1., 1.].map(|side|
            bolt(0.25, 3.65).translated_by(Vec3::Y * side * 0.49))),
        BulletKind::Prism => merged([-1., 1.].map(|s|
            bolt(0.22, 4.3).rotated_by(Quat::from_rotation_z(s * 0.32)))),
        BulletKind::Drill => merged((0..4).map(|i| {
            let k = i as f32;
            bolt(0.24, 0.48 + k * 0.33).rotated_by(Quat::from_rotation_z(1.31))
                .translated_by(Vec3::X * (1.65 - k * 1.1))
        })),
        BulletKind::Comet => merged([
            Mesh::from(Sphere::new(0.68)).translated_by(Vec3::X * 0.75),
            bolt(0.18, 2.9).translated_by(Vec3::new(-0.88, 0.5, 0.)),
            bolt(0.18, 2.9).translated_by(Vec3::new(-0.88, -0.5, 0.)),
        ]),
        // A thin, fast needle.
        BulletKind::Dart => bolt(0.3, 6.0),
        // Rockets: a hot exhaust flame behind the nozzle and a glowing
        // seeker tip, in the threat colour.
        BulletKind::Shell | BulletKind::Missile => {
            let spec = rocket_spec(kind);
            // A short white-hot plume; the orange exhaust particles carry
            // the rest of the flame.
            let flame_len = spec.radius * 3.2;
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
        BulletKind::Comet => RocketSpec {
            radius: 0.5, tube_len: 1.5, nose_len: 0.6,
            nozzle_len: 0.45, nozzle_radius: 0.35,
            fin: Vec2::ZERO, canard: None,
        },
        // Small enough to read as a projectile, not a ship: about half a
        // world unit long at the collider radius.
        BulletKind::Shell => RocketSpec {
            radius: 0.42,
            tube_len: 1.5,
            nose_len: 0.6,
            nozzle_len: 0.22,
            nozzle_radius: 0.32,
            fin: Vec2::new(0.55, 0.3),
            canard: None,
        },
        _ => RocketSpec {
            radius: 0.3,
            tube_len: 1.7,
            nose_len: 0.6,
            nozzle_len: 0.2,
            nozzle_radius: 0.24,
            fin: Vec2::new(0.5, 0.32),
            canard: Some(Vec2::new(0.25, 0.18)),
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
        BulletKind::Comet => Some(merged([-1., 1.].map(|side|
            bolt(0.22, 2.4).rotated_by(Quat::from_rotation_z(-side * 0.30))
                .translated_by(Vec3::new(-0.22, side * 0.39, 0.))))),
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
        BulletKind::Fork => LinearRgba::rgb(0.18, 2.8, 10.),
        BulletKind::Prism => LinearRgba::rgb(10., 0.22, 2.4),
        BulletKind::Drill => LinearRgba::rgb(12., 3.2, 0.08),
        BulletKind::Echo => LinearRgba::rgb(10., 0.12, 0.52),
        BulletKind::Comet => LinearRgba::rgb(4.6, 0.28, 10.),
        BulletKind::Player => LinearRgba::rgb(3.2, 1.4, 0.3),
        BulletKind::Orb => LinearRgba::rgb(7.0, 0.35, 4.6),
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
    // The shard gets a tight glow so it stays crisp, not a soft blob.
    let width = match kind {
        BulletKind::Fork | BulletKind::Echo | BulletKind::Comet | BulletKind::Prism | BulletKind::Drill => 1.65,
        BulletKind::Orb => 1.8,
        _ => 2.5,
    };
    glow_around(&core_mesh(kind), width)
}

fn glow_around(core: &Mesh, width: f32) -> Transform {
    let (lo, hi) = mesh_bounds(core);
    let center = (lo + hi) / 2.0;
    let half = (hi - lo) / 2.0;
    Transform::from_translation(Vec3::new(center.x, center.y, 0.0))
        .with_scale(Vec3::new(half.x * 1.5 + 1.2, half.y.max(half.z) * width + 0.6, 1.0))
}

/// Fleet shots use each ship's signature shape and colour. The Seekers
/// perk has its own style regardless of the ship launching it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShotStyle {
    Feather,
    Rail,
    Crescent,
    Slug,
    Firefly,
    /// RICOCHET: a spinning bronze star disc.
    StarDisc,
    /// ARC: a jagged lime lightning bolt.
    ArcBolt,
    /// BLOOM: a coral seed that grows as it flies.
    BloomSeed,
    /// SINGULARITY: the amber core of a gravity well.
    WellCore,
    /// AURORA: the beam's leading spark.
    AuroraRibbon,
    /// The Seekers perk's homing missiles.
    Seeker,
    /// HEAVY SLUG's splinters.
    Shrapnel,
}

impl ShotStyle {
    pub const ALL: [ShotStyle; 12] = [
        Self::Feather,
        Self::Rail,
        Self::Crescent,
        Self::Slug,
        Self::Firefly,
        Self::StarDisc,
        Self::ArcBolt,
        Self::BloomSeed,
        Self::WellCore,
        Self::AuroraRibbon,
        Self::Seeker,
        Self::Shrapnel,
    ];

    /// Styles drawn round on purpose: discs, seeds and wells read as such.
    pub const ROUND: [ShotStyle; 3] = [Self::StarDisc, Self::BloomSeed, Self::WellCore];

    pub(crate) fn for_ship(ship: crate::fleet::Ship) -> Self {
        use crate::fleet::Ship;
        match ship {
            Ship::Phoenix => Self::Feather,
            Ship::Peregrine => Self::Rail,
            Ship::Manta => Self::Crescent,
            Ship::Valkyrie => Self::Slug,
            Ship::Dragonfly => Self::Firefly,
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|style| *style == self).unwrap_or(0)
    }

    /// HDR glow colour of the style.
    pub fn color(self) -> LinearRgba {
        match self {
            Self::Feather => LinearRgba::rgb(3.9, 1.85, 0.18),
            Self::Rail => LinearRgba::rgb(0.35, 3.5, 3.1),
            Self::Crescent => LinearRgba::rgb(1.8, 2.95, 2.8),
            Self::Slug => LinearRgba::rgb(4., 0.38, 0.06),
            Self::Firefly => LinearRgba::rgb(0.85, 3.7, 0.35),
            Self::StarDisc => LinearRgba::rgb(3.6, 2.2, 0.6),
            Self::ArcBolt => LinearRgba::rgb(2.4, 3.6, 1.2),
            Self::BloomSeed => LinearRgba::rgb(3.8, 1.6, 0.9),
            Self::WellCore => LinearRgba::rgb(3.6, 2.2, 0.5),
            Self::AuroraRibbon => LinearRgba::rgb(2.2, 3.4, 1.0),
            ShotStyle::Seeker => LinearRgba::rgb(4.0, 1.8, 0.2),
            Self::Shrapnel => LinearRgba::rgb(3.8, 1.2, 0.2),
        }
    }

    /// The glowing shape, along `+x` in collider-radius units.
    pub fn mesh(self) -> Mesh {
        let arrow = |radius: f32, height: f32| Mesh::from(Cone { radius, height }).rotated_by(along_x());
        match self {
            // A flame plume: a teardrop head that glows white at the nose,
            // a tapering body and two tongues of flame licking back.
            Self::Feather => merged([
                bolt(0.62, 2.0).translated_by(Vec3::X * 0.5),
                bolt(0.32, 2.2).translated_by(-Vec3::X * 0.9),
                bolt(0.2, 2.6).rotated_by(Quat::from_rotation_z(-0.12)).translated_by(Vec3::new(-1.3, 0.22, 0.)),
                bolt(0.18, 2.2).rotated_by(Quat::from_rotation_z(0.15)).translated_by(Vec3::new(-1.2, -0.2, 0.)),
            ]),
            Self::Rail => merged([-0.27, 0.27].map(|y| bolt(0.14, 11.).translated_by(Vec3::Y * y))),
            Self::Crescent => crescent(),
            // A white-hot shell: a glowing nose, the casing behind the copper
            // band and a short ember trail.
            Self::Slug => merged([
                bolt(0.91, 2.5),
                bolt(0.68, 0.52).translated_by(-Vec3::X * 2.05),
                bolt(0.32, 1.3).translated_by(-Vec3::X * 3.1),
            ]),
            // An insect: head, glowing lantern, a thin trail and two pairs
            // of swept wings.
            Self::Firefly => merged([
                bolt(0.35, 0.9).translated_by(Vec3::X * 0.75),
                bolt(0.5, 1.7).translated_by(-Vec3::X * 0.35),
                bolt(0.14, 2.6).translated_by(-Vec3::X * 1.6),
                segment(Vec2::new(0.35, 0.), Vec2::new(0.0, 0.75), 0.12),
                segment(Vec2::new(0.35, 0.), Vec2::new(0.0, -0.75), 0.12),
                segment(Vec2::new(-0.4, 0.), Vec2::new(-0.75, 0.7), 0.11),
                segment(Vec2::new(-0.4, 0.), Vec2::new(-0.75, -0.7), 0.11),
            ]),
            // A flat four-pointed star, with short points between.
            Self::StarDisc => merged([
                bolt(0.24, 1.9),
                bolt(0.24, 1.9).rotated_by(Quat::from_rotation_z(FRAC_PI_2)),
                bolt(0.15, 1.2).rotated_by(Quat::from_rotation_z(FRAC_PI_4)),
                bolt(0.15, 1.2).rotated_by(Quat::from_rotation_z(-FRAC_PI_4)),
            ]),
            // Three jagged strokes.
            Self::ArcBolt => merged([(-1.6, 0.45), (0.0, -0.45), (1.6, 0.45)].map(|(x, a)| {
                bolt(0.14, 1.9).rotated_by(Quat::from_rotation_z(a)).translated_by(Vec3::X * x)
            })),
            // A bubble with five petals around it.
            Self::BloomSeed => merged(
                std::iter::once(Mesh::from(Sphere::new(0.55))).chain((0..5).map(|i| {
                    bolt(0.2, 0.8)
                        .translated_by(Vec3::X * 0.55)
                        .rotated_by(Quat::from_rotation_z(i as f32 * std::f32::consts::TAU / 5.0))
                })),
            ),
            Self::WellCore => Mesh::from(Sphere::new(0.9)),
            Self::AuroraRibbon => merged([bolt(0.16, 5.0), bolt(0.1, 3.0).translated_by(-Vec3::X * 3.4)]),
            ShotStyle::Seeker => merged([
                arrow(0.55, 1.2).translated_by(Vec3::X * 1.6),
                bolt(0.4, 2.6),
                bolt(0.15, 5.0).translated_by(Vec3::X * -3.0),
            ]),
            // A glowing splinter.
            Self::Shrapnel => merged([bolt(0.6, 3.0), bolt(0.3, 2.0).translated_by(-Vec3::X * 1.8)]),
        }
    }

    /// A lit part drawn over the glowing core: RICOCHET's dark bronze hub.
    pub fn body_mesh(self) -> Option<Mesh> {
        match self {
            Self::StarDisc => Some(
                Mesh::from(Cylinder::new(0.34, 0.12))
                    .rotated_by(Quat::from_rotation_x(FRAC_PI_2))
                    .translated_by(Vec3::Z * 0.3),
            ),
            // The seeker's ivory tube.
            Self::Seeker => Some(Mesh::from(Cylinder::new(0.48, 2.6)).rotated_by(along_x()).translated_by(-Vec3::X * 0.3)),
            // The slug's copper driving band, just behind its nose.
            Self::Slug => Some(Mesh::from(Cylinder::new(0.97, 0.34)).rotated_by(along_x()).translated_by(-Vec3::X * 0.35)),
            _ => None,
        }
    }

    /// Painted parts over the body: the seeker's copper fins.
    pub fn accent_mesh(self) -> Option<Mesh> {
        match self {
            Self::Seeker => Some(merged([-1., 1.].map(|side| {
                Mesh::from(Cuboid::new(0.8, 0.7, 0.1))
                    .rotated_by(Quat::from_rotation_z(side * 0.5))
                    .translated_by(Vec3::new(-1.35, side * 0.6, 0.))
            }))),
            _ => None,
        }
    }

    pub fn accent_material(self) -> StandardMaterial {
        StandardMaterial {
            base_color: Color::srgb(0.76, 0.42, 0.2),
            metallic: 0.85,
            perceptual_roughness: 0.3,
            fog_enabled: false,
            ..default()
        }
    }

    pub fn body_material(self) -> StandardMaterial {
        let base_color = match self {
            Self::Slug => Color::srgb(0.72, 0.36, 0.17),
            Self::Seeker => Color::srgb(0.93, 0.89, 0.8),
            _ => Color::srgb(0.22, 0.13, 0.06),
        };
        StandardMaterial {
            base_color,
            metallic: 0.8,
            perceptual_roughness: 0.35,
            fog_enabled: false,
            ..default()
        }
    }

    /// Core material: warm white tinted with the style colour, dimmer than
    /// any enemy core.
    /// The core in Overdrive: 25 % hotter, but never as bright as the
    /// dimmest enemy core.
    pub fn overdrive_core_material(self) -> StandardMaterial {
        let mut material = self.core_material();
        let core = material.base_color.to_linear();
        let sum = core.red + core.green + core.blue;
        if sum <= 0.0 {
            return material;
        }
        let dimmest_enemy = THREAT_CORES
            .map(|kind| {
                let c = core_material(kind).base_color.to_linear();
                c.red + c.green + c.blue
            })
            .into_iter()
            .fold(f32::MAX, f32::min);
        // Some cores already sit close to the threat floor: they run only as
        // hot as that allows, and never dimmer than usual.
        let k = 1.25f32.min(0.99 * dimmest_enemy / sum).max(1.0);
        let hot = LinearRgba::rgb(core.red * k, core.green * k, core.blue * k);
        material.base_color = Color::LinearRgba(hot);
        material.emissive = hot;
        material
    }

    /// How far ahead of the centre the shape's nose is, in collider radii.
    pub fn nose(self) -> f32 {
        match self.mesh().attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(points)) => points.iter().map(|p| p[0]).fold(0.0, f32::max),
            _ => 0.0,
        }
    }

    pub fn core_material(self) -> StandardMaterial {
        if self == Self::WellCore {
            // A black hole: the amber is all in the glow around it.
            return StandardMaterial {
                base_color: Color::BLACK,
                unlit: true,
                fog_enabled: false,
                ..default()
            };
        }
        let glow = self.color();
        let hot = LinearRgba::rgb(1.5 + glow.red * 0.9, 1.5 + glow.green * 0.9, 1.5 + glow.blue * 0.9);
        StandardMaterial {
            base_color: Color::LinearRgba(hot),
            emissive: hot,
            unlit: true,
            fog_enabled: false,
            ..default()
        }
    }

    pub fn glow_material(self, sprite: Handle<Image>) -> StandardMaterial {
        StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba { alpha: 1.0, ..self.color() * 1.4 }),
            base_color_texture: Some(sprite),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        }
    }

    pub fn glow_transform(self) -> Transform {
        glow_around(&self.mesh(), 2.2)
    }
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

/// The enemy cores every player shot must stay dimmer than.
pub const THREAT_CORES: [BulletKind; 4] = [BulletKind::Orb, BulletKind::Dart, BulletKind::Missile, BulletKind::Shell];

pub const ALL_KINDS: [BulletKind; 10] = [
    BulletKind::Player,
    BulletKind::Orb,
    BulletKind::Dart,
    BulletKind::Missile,
    BulletKind::Shell,
    BulletKind::Fork,
    BulletKind::Echo,
    BulletKind::Comet,
    BulletKind::Prism,
    BulletKind::Drill,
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
        let spec = rocket_spec(BulletKind::Missile);
        let (lo, hi) = mesh_bounds(&core_mesh(BulletKind::Missile));
        assert!(hi.x > spec.tube_len / 2.0 && lo.x < spec.nozzle_x(), "seeker tip and exhaust flame");
    }

    #[test]
    fn rockets_are_projectiles_not_ships() {
        // At their collider radius a rocket, flame included, is well under a
        // world unit long; the player ship is about two.
        for (kind, radius) in [
            (BulletKind::Missile, crate::combat::MISSILE_RADIUS),
            (BulletKind::Shell, crate::combat::SHELL_RADIUS),
        ] {
            let (lo, hi) = silhouette_bounds(kind);
            assert!((hi.x - lo.x) * radius < 0.85, "{kind:?} is {} long", (hi.x - lo.x) * radius);
        }
    }

    #[test]
    fn fleet_weapons_have_distinct_shapes_and_colours() {
        let styles = crate::fleet::Ship::ALL.map(ShotStyle::for_ship);
        for (i, style) in styles.iter().enumerate() {
            assert!(ShotStyle::ALL.contains(style));
            let bounds = mesh_bounds(&style.mesh());
            for other in &styles[..i] {
                assert_ne!(style.color(), other.color(), "{style:?} and {other:?}");
                assert_ne!(bounds, mesh_bounds(&other.mesh()), "{style:?} and {other:?}");
            }
        }
    }

    #[test]
    fn seeker_style_has_a_body_and_fins() {
        assert!(ShotStyle::Seeker.body_mesh().is_some());
        assert!(ShotStyle::Seeker.accent_mesh().is_some());
        let ivory = ShotStyle::Seeker.body_material().base_color.to_srgba();
        assert!(ivory.red > 0.8 && ivory.green > 0.75 && ivory.blue > 0.6, "{ivory:?}");
        let copper = ShotStyle::Seeker.accent_material().base_color.to_srgba();
        assert!(copper.red > copper.green && copper.green > copper.blue, "{copper:?}");
    }

    #[test]
    fn overdrive_cores_stay_dimmer_than_threats() {
        let sum = |m: StandardMaterial| {
            let c = m.base_color.to_linear();
            c.red + c.green + c.blue
        };
        let dimmest_enemy = THREAT_CORES.map(|kind| sum(core_material(kind))).into_iter().fold(f32::MAX, f32::min);
        let hotter = ShotStyle::ALL.iter().filter(|style| sum(style.overdrive_core_material()) > sum(style.core_material())).count();
        assert!(hotter >= ShotStyle::ALL.len() / 2, "most styles visibly run hotter: {hotter}");
        for style in ShotStyle::ALL {
            let (normal, hot) = (sum(style.core_material()), sum(style.overdrive_core_material()));
            assert!(hot < dimmest_enemy, "{style:?} {hot} vs {dimmest_enemy}");
            assert!(hot >= normal, "{style:?} never dimmer");
        }
    }

    #[test]
    fn firefly_has_two_pairs_of_wings() {
        let mesh = ShotStyle::Firefly.mesh();
        let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("positions");
        };
        let tips: Vec<f32> = points.iter().filter(|p| p[1].abs() > 0.55).map(|p| p[0]).collect();
        let (front, back) = tips.iter().fold((f32::MIN, f32::MAX), |(hi, lo), x| (hi.max(*x), lo.min(*x)));
        assert!(front - back > 0.6, "wings at two places along the body: {back}..{front}");
        assert!(points.iter().any(|p| p[1] > 0.55) && points.iter().any(|p| p[1] < -0.55));
    }

    #[test]
    fn crescent_is_curved() {
        let mesh = ShotStyle::Crescent.mesh();
        let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("positions");
        };
        let mean_y = |keep: &dyn Fn(f32) -> bool| {
            let ys: Vec<f32> = points.iter().filter(|p| keep(p[0])).map(|p| p[1]).collect();
            ys.iter().sum::<f32>() / ys.len() as f32
        };
        let middle = mean_y(&|x| x.abs() < 0.4);
        let horns = mean_y(&|x| x.abs() > 1.4);
        assert!(middle - horns > 0.3, "the belly bows out past the horns: {middle} vs {horns}");
    }

    #[test]
    fn feather_is_a_flame_plume_widest_at_its_nose() {
        let mesh = ShotStyle::Feather.mesh();
        let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("positions");
        };
        let widest = points.iter().max_by(|a, b| a[1].abs().total_cmp(&b[1].abs())).unwrap();
        assert!(widest[0] > 0.0, "the plume's head leads: {widest:?}");
        let tail = points.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
        assert!(tail < -2.0, "flame tongues trail behind: {tail}");
    }

    #[test]
    fn well_core_is_a_black_heart_in_an_amber_glow() {
        let core = ShotStyle::WellCore.core_material().base_color.to_linear();
        assert!(core.red + core.green + core.blue < 0.1, "{core:?}");
        let glow = ShotStyle::WellCore.color();
        assert!(glow.red > glow.blue && glow.green > glow.blue);
    }

    #[test]
    fn star_disc_has_a_dark_hub_inside_its_points() {
        let (lo, hi) = mesh_bounds(&ShotStyle::StarDisc.mesh());
        assert!((hi.y - lo.y) / 2.0 <= 1.0 && (hi.x - lo.x) / 2.0 <= 1.0);
        let (hub_lo, hub_hi) = mesh_bounds(&ShotStyle::StarDisc.body_mesh().unwrap());
        assert!(hub_hi.x - hub_lo.x < 0.5 * (hi.x - lo.x));
        assert!(ShotStyle::Feather.body_mesh().is_none());
    }

    #[test]
    fn player_styles_stay_out_of_the_threat_palette_and_dimmer_than_threats() {
        let dimmest_enemy = [BulletKind::Orb, BulletKind::Dart, BulletKind::Missile, BulletKind::Shell]
            .map(|kind| {
                let c = core_material(kind).base_color.to_linear();
                c.red + c.green + c.blue
            })
            .into_iter()
            .fold(f32::MAX, f32::min);
        for style in ShotStyle::ALL {
            let c = style.color();
            // Not magenta (red and blue over green) and not cyan (green and
            // blue over red): blue never leads.
            assert!(c.blue < c.red.max(c.green), "{style:?} {c:?}");
            let core = style.core_material().base_color.to_linear();
            assert!(core.red + core.green + core.blue < dimmest_enemy, "{style:?}");
            let (lo, hi) = mesh_bounds(&style.mesh());
            assert!((hi.y - lo.y) / 2.0 <= 1.0, "{style:?} honest to its hitbox");
            if !ShotStyle::ROUND.contains(&style) {
                assert!(hi.x - lo.x >= 2.0 * (hi.y - lo.y), "{style:?} elongated");
            }
        }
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

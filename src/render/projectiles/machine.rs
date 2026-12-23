//! Hostile fire on the machine planet: machined rounds instead of living
//! plasma.
//!
//! Every round is a dark metal hull with white-hot slots in it and a crimson
//! halo. Each landscape's factories have their own pattern, and each kind its
//! own hull, so a volley can still be told apart. Size, speed and what a round
//! does are the same as in the living world; only the picture differs.
use super::*;
use crate::{combat::ProjectileHandles, level::biome::Biome};

/// Glowing slots stand this far out of the hull, towards the camera.
const PROUD: f32 = 0.24;

/// The colour of the halo.
///
/// Crimson, with more blue than green in it: the player's own shots are never
/// that. Over lava, where red would drown, the rounds burn ice blue.
fn palette(biome: Biome, kind: BulletKind) -> LinearRgba {
    if biome == Biome::Abyss {
        // The torpedoes of the deep are meant to be hard to see.
        match kind {
            BulletKind::Comet => return LinearRgba::rgb(0.23, 0.030, 0.045),
            BulletKind::Drill => return LinearRgba::rgb(0.21, 0.060, 0.075),
            _ => {}
        }
    }
    let shift = match kind {
        BulletKind::Dart | BulletKind::Echo => -12.,
        BulletKind::Shell | BulletKind::Comet | BulletKind::Drill => 6.,
        BulletKind::Missile => -5.,
        _ => 0.,
    };
    let (hue, saturation) = if biome == Biome::Caldera { (206., 0.62) } else { (348., 0.94) };
    Color::hsv(hue + shift, saturation, 1.).to_linear()
}

fn slot(x: f32, y: f32, u: f32, v: f32) -> Mesh {
    let (a, b) = (Vec2::new(x, y), Vec2::new(u, v));
    Mesh::from(Cuboid::new(a.distance(b) + 0.2, 0.2, 0.24))
        .rotated_by(Quat::from_rotation_z((b - a).to_angle()))
        .translated_by(((a + b) * 0.5).extend(PROUD))
}

/// A flat plate between two points, `wide` across.
fn plate(x: f32, y: f32, u: f32, v: f32, wide: f32) -> Mesh {
    let (a, b) = (Vec2::new(x, y), Vec2::new(u, v));
    Mesh::from(Cuboid::new(a.distance(b), wide, 0.34))
        .rotated_by(Quat::from_rotation_z((b - a).to_angle()))
        .translated_by(((a + b) * 0.5).extend(0.))
}

/// A bar with `sides` flat sides along the flight.
fn bar(from: f32, to: f32, radius: f32, sides: u32) -> Mesh {
    Cylinder::new(radius, to - from).mesh().resolution(sides).build().rotated_by(along_x()).translated_by(Vec3::X * (from + to) * 0.5)
}

/// A pointed tip with `sides` flat sides, ending at `to`.
fn tip(from: f32, to: f32, radius: f32, sides: u32) -> Mesh {
    Cone { radius, height: to - from }.mesh().resolution(sides).build().rotated_by(along_x()).translated_by(Vec3::X * (from + to) * 0.5)
}

/// A flat disc with `sides` corners, facing the camera.
fn nut(x: f32, radius: f32, sides: u32) -> Mesh {
    Cylinder::new(radius, 0.34).mesh().resolution(sides).build().rotated_by(Quat::from_rotation_x(FRAC_PI_2)).translated_by(Vec3::X * x)
}

fn mirrored(part: impl Fn(f32) -> Mesh) -> [Mesh; 2] {
    [part(-1.), part(1.)]
}

/// A landscape's own pattern: its slots and its hull.
fn pattern(biome: Biome) -> (Mesh, Mesh) {
    let both = |a: [Mesh; 2], rest: Vec<Mesh>| merged(a.into_iter().chain(rest));
    match biome {
        // A penetrator between two guide rails.
        Biome::Desert => (
            both(mirrored(|s| slot(-1.5, s * 0.62, 0.2, s * 0.62)), vec![slot(1.05, 0., 1.75, 0.), slot(-2.1, 0., -1.7, 0.)]),
            merged([bar(-1.5, 0.9, 0.36, 6), tip(0.9, 1.7, 0.36, 6)]),
        ),
        // A gas canister with three bands and a needle.
        Biome::Savanna => (
            merged([-0.95, -0.3, 0.35].map(|x| slot(x, -0.52, x, 0.52)).into_iter().chain([slot(1.0, 0., 1.9, 0.)])),
            merged([bar(-1.4, 0.8, 0.56, 8), tip(0.8, 1.3, 0.56, 8)]),
        ),
        // A hexagonal seeker with an eye and a pointed brow.
        Biome::Suburbs => (
            both(
                mirrored(|s| slot(0.62, s * 0.88, 1.5, 0.)),
                [slot(-0.3, 0., 0.3, 0.), slot(-1.75, 0.34, -1.05, 0.72), slot(-1.75, -0.34, -1.05, -0.72)].into(),
            ),
            nut(-0.1, 0.8, 6),
        ),
        // A packet of data: three staggered bars on a chip.
        Biome::City => (
            merged([slot(-1.3, 0.72, 0.5, 0.72), slot(-0.3, 0., 1.6, 0.), slot(-1.9, -0.72, 0.1, -0.72)]),
            plate(-1.2, 0., 1.0, 0., 1.2),
        ),
        // A cross-bolt behind a chevron.
        Biome::Maze => (
            both(mirrored(|s| slot(0.35, s * 0.9, 1.45, 0.)), vec![slot(-1.9, 0., -0.7, 0.)]),
            merged(mirrored(|s| plate(-1.2, -s * 0.72, 0.7, s * 0.72, 0.42))),
        ),
        // A hydrofoil: a solid delta with a bright rim.
        Biome::Ocean => (
            both(mirrored(|s| slot(-1.25, s * 0.88, 1.6, 0.)), vec![slot(-1.25, -0.6, -1.25, 0.6)]),
            tip(-1.2, 1.4, 0.72, 3),
        ),
        // A spiked mine on a shaft.
        Biome::Abyss => (
            both(
                mirrored(|s| slot(0.35, s * 0.5, 0.85, s * 0.92)),
                [slot(-0.4, 0.5, -0.9, 0.92), slot(-0.4, -0.5, -0.9, -0.92), slot(0.8, 0., 1.6, 0.), slot(-2., 0., -0.9, 0.)].into(),
            ),
            nut(0., 0.62, 8),
        ),
        // Two chevrons, one behind the other, on a rivet.
        Biome::Caldera => (
            merged([-0.75, 0.55].into_iter().flat_map(|x| mirrored(|s| slot(x - 0.1, s * 0.88, x + 0.95, 0.)))),
            merged([bar(-1.9, 0.6, 0.27, 6), nut(-1.5, 0.48, 6)]),
        ),
        // A satellite between its panels.
        Biome::Orbit => (
            both(mirrored(|s| slot(-0.8, s * 0.86, 0.8, s * 0.86)), vec![slot(1.2, 0., 1.8, 0.), slot(-1.9, 0., -1.4, 0.)]),
            merged([bar(-1.3, 1.1, 0.3, 4), plate(-0.4, -0.8, -0.4, 0.8, 0.2), plate(0.4, -0.8, 0.4, 0.8, 0.2)]),
        ),
        // Half a saw blade and its sparks.
        Biome::Moon => (
            both(
                mirrored(|s| slot(0.25, s * 0.95, 1.15, s * 0.42)),
                vec![slot(1.15, -0.3, 1.15, 0.3), slot(-1.25, 0., -0.7, 0.), slot(-2.1, 0., -1.75, 0.)],
            ),
            nut(0.35, 0.7, 10),
        ),
    }
}

/// The shape of a round: glowing slots, dark hull, and wings if it has any.
struct Round {
    glow: Mesh,
    hull: Mesh,
    wings: Option<Mesh>,
}

/// A twin jet behind a rocket, and the small mark of its factory.
fn rocket(tail: f32, jets: f32, mark: Mesh, at: f32, rest: Vec<Mesh>) -> Mesh {
    let jet = |s: f32| {
        Mesh::from(Cone { radius: 0.13, height: 1.0 })
            .rotated_by(Quat::from_rotation_z(FRAC_PI_2))
            .translated_by(Vec3::new(tail - 0.5, s * jets, 0.))
    };
    let mark = mark.scaled_by(Vec3::new(0.3, 0.42, 0.7)).translated_by(Vec3::new(at, 0., 0.3));
    merged(mirrored(jet).into_iter().chain([mark]).chain(rest))
}

fn round(biome: Biome, kind: BulletKind) -> Round {
    let (mark, hull) = pattern(biome);
    let small = |x: f32| mark.clone().scaled_by(Vec3::new(0.42, 0.72, 1.)).translated_by(Vec3::X * x);
    let (glow, hull, wings) = match kind {
        BulletKind::Orb | BulletKind::Prism => (mark, hull, None),
        // A needle of three segments, led by the pattern.
        BulletKind::Dart => (
            merged([small(1.3), slot(-1.4, 0., -0.3, 0.), slot(-2.6, 0., -1.9, 0.), slot(-3.5, 0., -3.1, 0.)]),
            merged([bar(-3.6, 1.2, 0.17, 4), hull.scaled_by(Vec3::new(0.42, 0.6, 1.)).translated_by(Vec3::X * 1.3)]),
            None,
        ),
        // Two swept blades, crossing ahead of their source.
        BulletKind::Fork => (
            merged(mirrored(|s| slot(-1.9, s * 0.22, 0.2, s * 0.9)).into_iter().chain(mirrored(|s| slot(0.2, s * 0.9, 1.9, s * 0.5))).chain([small(0.7)])),
            merged(mirrored(|s| plate(-1.7, s * 0.1, 0.4, s * 0.7, 0.34))),
            None,
        ),
        // Twin rods, broken into pulses.
        BulletKind::Echo => (
            merged([-1.6, -0.3, 1.0].into_iter().flat_map(|x| mirrored(|s| slot(x - 0.3, s * 0.62, x + 0.3, s * 0.62))).chain([small(1.5)])),
            merged(mirrored(|s| plate(-2.1, s * 0.62, 1.5, s * 0.62, 0.38))),
            None,
        ),
        // A stub-nosed slug with a square collar.
        BulletKind::Shell => (
            rocket(-1.05, 0.2, mark, -0.1, vec![slot(1.3, 0., 1.55, 0.)]),
            merged([bar(-1.05, 0.8, 0.46, 8), bar(0.8, 1.3, 0.32, 8)]),
            Some(merged(mirrored(|s| plate(-1.15, s * 0.78, -0.35, s * 0.45, 0.26)).into_iter().chain([bar(0.3, 0.55, 0.54, 8)]))),
        ),
        // Angular, with long swept wings, canards and one eye.
        BulletKind::Missile => (
            rocket(-1.2, 0.24, mark, -0.35, vec![slot(1.15, 0., 1.4, 0.)]),
            merged([bar(-1.2, 0.85, 0.34, 4), tip(0.85, 1.75, 0.34, 4)]),
            Some(merged(
                mirrored(|s| plate(-1.35, s * 0.95, 0.15, s * 0.3, 0.24))
                    .into_iter()
                    .chain(mirrored(|s| plate(0.45, s * 0.58, 0.95, s * 0.26, 0.16))),
            )),
        ),
        // A mine that locks on: an eye in a hexagon with three prongs.
        BulletKind::Comet => (
            merged(
                mirrored(|s| slot(-2.1, s * 0.5, -1.0, s * 0.5))
                    .into_iter()
                    .chain([slot(0.15, 0., 0.65, 0.), slot(1.35, 0., 1.75, 0.)])
                    .chain(mirrored(|s| slot(0.75, s * 0.82, 1.3, s * 0.5)))
                    .chain([small(-0.5)]),
            ),
            merged([nut(0.3, 0.86, 6), plate(-1.5, 0., 0., 0., 0.8)]),
            None,
        ),
        // An auger: a drill bit with bright flutes.
        BulletKind::Drill => (
            merged((0..4).map(|i| {
                let (x, reach) = (-1.15 + 0.68 * i as f32, 0.74 - 0.16 * i as f32);
                slot(x - 0.14, -reach, x + 0.14, reach)
            }).chain([slot(1.55, 0., 1.9, 0.), small(-1.7)])),
            merged([tip(-1.4, 1.8, 0.76, 6), bar(-1.9, -1.4, 0.44, 6)]),
            None,
        ),
        BulletKind::Player => unreachable!(),
    };
    Round { glow, hull, wings }
}

fn metal(shade: f32, roughness: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgb(shade, shade * 1.04, shade * 1.14),
        metallic: 0.7,
        perceptual_roughness: roughness,
        fog_enabled: false,
        ..default()
    }
}

pub(crate) fn bake(
    biome: Biome,
    kind: BulletKind,
    base: &ProjectileHandles,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    sprite: Handle<Image>,
) -> ProjectileHandles {
    let round = round(biome, kind);
    let tint = palette(biome, kind);
    // White-hot in the slots; the halo has the colour.
    let hot = tint * 7. + LinearRgba::WHITE * 2.2 * tint.red.max(tint.blue);
    ProjectileHandles {
        glow_transform: glow_around(&round.glow, 1.75),
        core_mesh: meshes.add(round.glow),
        core_material: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba { alpha: 1., ..hot }),
            emissive: hot,
            unlit: true,
            fog_enabled: false,
            ..default()
        }),
        glow_material: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba { alpha: 1., ..tint * 4. }),
            ..glow_material(kind, sprite)
        }),
        body_mesh: Some(meshes.add(round.hull)),
        body_material: materials.add(metal(0.035, 0.38)),
        accent_mesh: round.wings.map(|wings| meshes.add(wings)),
        accent_material: materials.add(metal(0.16, 0.3)),
        ..base.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORLDS: [Biome; 10] = [
        Biome::Desert,
        Biome::Savanna,
        Biome::Suburbs,
        Biome::City,
        Biome::Maze,
        Biome::Ocean,
        Biome::Abyss,
        Biome::Caldera,
        Biome::Orbit,
        Biome::Moon,
    ];

    #[test]
    fn rounds_fit_their_hitbox_and_point_along_the_flight() {
        for (world, kind) in WORLDS.into_iter().flat_map(|w| ALL_KINDS.into_iter().skip(1).map(move |k| (w, k))) {
            let round = round(world, kind);
            for part in [Some(&round.glow), Some(&round.hull), round.wings.as_ref()].into_iter().flatten() {
                let (lo, hi) = mesh_bounds(part);
                assert!(lo.y >= -1.15 && hi.y <= 1.15, "{world:?} {kind:?} {lo} {hi}");
                assert!(lo.x < 0. && hi.x > 0. || round.wings.is_some(), "{world:?} {kind:?} {lo} {hi}");
            }
            let (lo, hi) = mesh_bounds(&round.glow);
            assert!(hi.x - lo.x > 1.2 * (hi.y - lo.y), "{world:?} {kind:?}");
        }
    }

    #[test]
    fn every_landscape_and_kind_has_its_own_round_unlike_the_living_one() {
        let points = |mesh: &Mesh| match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(points)) => points.clone(),
            _ => panic!("positions"),
        };
        for kind in ALL_KINDS.into_iter().skip(1) {
            let shapes = WORLDS.map(|world| points(&round(world, kind).glow));
            for (i, world) in WORLDS.into_iter().enumerate() {
                assert!(shapes[..i].iter().all(|other| *other != shapes[i]), "{world:?} {kind:?}");
                assert_ne!(shapes[i], points(&threats::silhouette(world, kind)));
                assert_ne!(palette(world, kind), threats::palette(world, kind));
            }
        }
    }

    #[test]
    fn the_halo_is_never_a_colour_of_the_players_shots() {
        for (world, kind) in WORLDS.into_iter().flat_map(|w| ALL_KINDS.into_iter().skip(1).map(move |k| (w, k))) {
            let halo = palette(world, kind);
            assert!(halo.blue > halo.green || world == Biome::Caldera && halo.blue > halo.red, "{world:?} {kind:?}");
        }
        for style in ShotStyle::ALL {
            let own = style.color();
            assert!(own.green > own.blue, "{style:?}");
        }
    }
}

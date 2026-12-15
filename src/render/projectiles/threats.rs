//! Shared silhouettes, baked once. Keep the centre bright and leave negative
//! space between the strokes so successive volleys remain legible.
use super::*;
use crate::{combat::ProjectileHandles, level::biome::Biome};

fn palette(biome: Biome, kind: BulletKind) -> LinearRgba {
    let hues = match biome {
        Biome::Desert => [0.94, 0.52, 0.03, 0.84],
        Biome::Savanna => [0.35, 0.79, 0.96, 0.46],
        Biome::Suburbs => [0.075, 0.48, 0.91, 0.73],
        Biome::City => [0.59, 0.99, 0.77, 0.44],
        Biome::Maze => [0.92, 0.34, 0.055, 0.65],
        Biome::Ocean => [0.015, 0.27, 0.85, 0.13],
    };
    if biome == Biome::Ocean && kind == BulletKind::Echo {
        return LinearRgba::rgb(0.27, 0.07, 1.);
    }
    let slot = match kind {
        BulletKind::Dart | BulletKind::Echo => 1,
        BulletKind::Shell | BulletKind::Comet | BulletKind::Drill => 2,
        BulletKind::Missile => 3,
        _ => 0,
    };
    Color::hsv(hues[slot] * 360., 0.88, 1.).to_linear()
}

fn stroke(a: Vec2, b: Vec2, r: f32) -> Mesh {
    Mesh::from(Cuboid::new(a.distance(b) + r, 2. * r, 2. * r))
        .rotated_by(Quat::from_rotation_z((b - a).to_angle()))
        .translated_by(((a + b) * 0.5).extend(0.))
}

fn glyph(biome: Biome) -> Mesh {
    let line = |x, y, u, v| stroke(Vec2::new(x, y), Vec2::new(u, v), 0.17);
    match biome {
        Biome::Desert => merged([-1., 1.].map(|s| line(-1.85, s * 0.78, 1.15, 0.))),
        Biome::Savanna => merged((0..6).map(|i| {
            let p = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 6.);
            line(0., 0., p.x * 1.52, p.y * 0.98)
        })),
        Biome::Suburbs => merged((0..10).map(|i| {
            let point = |k: f32| {
                Vec2::from_angle(k * (std::f32::consts::TAU / 10.)) * Vec2::new(1.34, 0.82)
            };
            stroke(point(i as f32), point(i as f32 + 1.), 0.17)
        })),
        Biome::City => merged([
            line(-1.6, 0.69, 0.87, 0.69),
            line(-1.6, -0.69, 0.87, -0.69),
            line(0.87, -0.69, 0.87, 0.69),
        ]),
        Biome::Maze => merged([-1., 1.].map(|s| line(-1.36, -s * 0.8, 1.36, s * 0.8))),
        Biome::Ocean => merged(
            [-1., 1.]
                .into_iter()
                .flat_map(|s| [line(-1.7, 0., 0., s * 0.87), line(0., s * 0.87, 1.23, 0.)]),
        ),
    }
}

fn silhouette(biome: Biome, kind: BulletKind) -> Mesh {
    let mark = glyph(biome);
    match kind {
        BulletKind::Orb | BulletKind::Prism => mark,
        BulletKind::Dart => merged([
            mark.scaled_by(Vec3::new(0.75, 0.8, 1.)),
            stroke(Vec2::new(-3.2, 0.), Vec2::new(1.6, 0.), 0.18),
        ]),
        BulletKind::Shell => merged([core_mesh(kind), mark.translated_by(Vec3::Z * 0.48)]),
        BulletKind::Missile if biome == Biome::Ocean => merged([
            core_mesh(kind),
            stroke(Vec2::new(-2., 0.), Vec2::new(1.76, 0.), 0.22),
            stroke(Vec2::new(-1.9, 0.93), Vec2::new(0.7, 0.), 0.18),
            stroke(Vec2::new(-1.9, -0.93), Vec2::new(0.7, 0.), 0.18),
        ]),
        BulletKind::Missile => merged([
            core_mesh(kind),
            mark.scaled_by(Vec3::new(1.32, 1., 1.))
                .translated_by(Vec3::new(-0.54, 0., 0.45)),
            stroke(Vec2::new(-0.2, 0.), Vec2::new(1.86, 0.), 0.22),
        ]),
        BulletKind::Fork | BulletKind::Echo | BulletKind::Comet | BulletKind::Drill => merged([
            core_mesh(kind),
            mark.scaled_by(Vec3::new(0.48, 0.82, 1.))
                .translated_by(Vec3::new(1.7, 0., 0.41)),
        ]),
        BulletKind::Player => unreachable!(),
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
    let mesh = silhouette(biome, kind);
    let tint = palette(biome, kind);
    let hot = tint * 6. + LinearRgba::rgb(0.19, 0.19, 0.19);
    let core = StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba { alpha: 1., ..hot }),
        emissive: hot,
        unlit: true,
        fog_enabled: false,
        ..default()
    };
    let glow = StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba {
            alpha: 1.,
            ..tint * 4.
        }),
        ..glow_material(kind, sprite)
    };
    ProjectileHandles {
        glow_transform: glow_around(&mesh, 1.75),
        core_mesh: meshes.add(mesh),
        core_material: materials.add(core),
        glow_material: materials.add(glow),
        ..base.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn threats_have_distinct_palettes_and_fit_the_play_plane() {
        let worlds = [
            Biome::Desert,
            Biome::Savanna,
            Biome::Suburbs,
            Biome::City,
            Biome::Maze,
            Biome::Ocean,
        ];
        for kind in ALL_KINDS.into_iter().skip(1) {
            for (i, &world) in worlds.iter().enumerate() {
                let (lo, hi) = mesh_bounds(&silhouette(world, kind));
                assert!(lo.y >= -1.15 && hi.y <= 1.15 && lo.x < 0. && hi.x > 0.);
                for &other in &worlds[..i] {
                    assert_ne!(palette(world, kind), palette(other, kind));
                }
            }
        }
    }
}

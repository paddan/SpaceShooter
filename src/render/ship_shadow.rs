//! The shadow under the player's ship and its wingmen.
//!
//! It lies straight below them on the surface they would crash into, not
//! where the sun would throw it, so the gap between a ship and its shadow is
//! the room that is left. It gathers and darkens as the ship comes down.

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::time::Fixed;
use bevy::transform::TransformSystems;

use crate::core::interpolate_transforms;
use crate::level::terrain::{TERRAIN_CRASH_RADIUS, TerrainProfile};
use crate::level::timeline::{LevelClock, render_distance};
use crate::mechanics::wingmen::{WINGMAN_MODEL_SCALE, Wingman};
use crate::player::Player;

/// A ship higher than this above the ground throws no shadow. The playfield
/// is 18 high, so there is one wherever there is ground in the picture.
const REACH: f32 = 18.;
/// Points along the shadow, enough to follow the crest of a wave.
const COLS: usize = 17;
const ROWS: usize = 7;
/// The ground is exactly as high as the collision says this far from the
/// play plane, and dunes begin beyond it.
const HALF_DEPTH: f32 = 1.;
/// Keeps the shadow clear of the ground it lies on.
const LIFT: f32 = 0.03;

#[derive(Component)]
struct ShipShadow {
    scale: f32,
}

/// Half the width and the darkness of the shadow with `room` left to fall.
fn shade(room: f32) -> (f32, f32) {
    let near = 1. - (room / REACH).clamp(0., 1.);
    (1.15 + 0.5 * (1. - near), 0.16 + 0.62 * near.powi(3))
}

/// The surface a ship at height `y` would come down on.
fn surface(terrain: &TerrainProfile, x: f32, y: f32) -> f32 {
    match terrain.band(x) {
        (_, _, Some((_, top))) if y >= top => top,
        (floor, ..) => floor,
    }
}

/// Points and colours of the shadow of a ship at `ship`, relative to the
/// ship. `None` when there is no ground within reach.
fn cast(terrain: &TerrainProfile, distance: f32, ship: Vec2, scale: f32) -> Option<(Vec<[f32; 3]>, Vec<[f32; 4]>)> {
    let room = ship.y - surface(terrain, distance + ship.x, ship.y) - TERRAIN_CRASH_RADIUS;
    if room > REACH || terrain.dive > 0. {
        return None;
    }
    let (half, dark) = shade(room.max(0.));
    let (mut points, mut colors) = (Vec::with_capacity(COLS * ROWS), Vec::with_capacity(COLS * ROWS));
    for row in 0..ROWS {
        let v = row as f32 / (ROWS - 1) as f32 * 2. - 1.;
        for col in 0..COLS {
            let u = col as f32 / (COLS - 1) as f32 * 2. - 1.;
            let x = u * half * scale;
            let y = surface(terrain, distance + ship.x + x, ship.y) + LIFT - ship.y;
            points.push([x, y, v * HALF_DEPTH * scale]);
            let inside = (1. - u * u - v * v).max(0.);
            colors.push([0., 0., 0., dark * inside * (2. - inside)]);
        }
    }
    Some((points, colors))
}

fn attach(
    mut c: Commands,
    ships: Query<(Entity, Has<Wingman>), Or<(Added<Player>, Added<Wingman>)>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut ink: Local<Option<Handle<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    for (ship, wingman) in &ships {
        let ink = ink.get_or_insert_with(|| {
            materials.add(StandardMaterial {
                unlit: true,
                fog_enabled: false,
                cull_mode: None,
                alpha_mode: AlphaMode::Blend,
                // Sorts it behind the ship it belongs to.
                depth_bias: -1.,
                ..default()
            })
        });
        let mut indices = Vec::new();
        for row in 0..ROWS as u32 - 1 {
            for col in 0..COLS as u32 - 1 {
                let a = row * COLS as u32 + col;
                let b = a + COLS as u32;
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0f32; 3]; COLS * ROWS])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0f32, 1., 0.]; COLS * ROWS])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0f32; 4]; COLS * ROWS])
            .with_inserted_indices(Indices::U32(indices));
        c.entity(ship).with_child((
            ShipShadow { scale: if wingman { WINGMAN_MODEL_SCALE } else { 1. } },
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(ink.clone()),
            NotShadowCaster,
            // Its points move with the ground, away from where they began.
            NoFrustumCulling,
        ));
    }
}

fn follow_ground(
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    terrain: Option<Res<TerrainProfile>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    ships: Query<&Transform>,
    mut shadows: Query<(&ShipShadow, &ChildOf, &Mesh3d, &mut Visibility)>,
) {
    let Some(mut meshes) = meshes else {
        return;
    };
    let distance = render_distance(clock.as_deref(), &fixed);
    for (shadow, ship, mesh, mut visibility) in &mut shadows {
        let cast = ships.get(ship.parent()).ok().zip(terrain.as_ref()).and_then(|(ship, terrain)| {
            cast(terrain, distance, ship.translation.truncate(), shadow.scale)
        });
        visibility.set_if_neq(if cast.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((points, colors)) = cast
            && let Some(mut mesh) = meshes.get_mut(&mesh.0)
        {
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        }
    }
}

pub struct ShipShadowPlugin;

impl Plugin for ShipShadowPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, attach).add_systems(
            PostUpdate,
            // This frame's place of the ship, in time for this frame's picture.
            follow_ground
                .after(interpolate_transforms)
                .before(TransformSystems::Propagate)
                .before(AssetEventSystems),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::data::{TerrainDef, parse_level};

    fn slope() -> TerrainProfile {
        TerrainProfile::from_def(&TerrainDef { ground: vec![(-100., -9.), (100., 1.)], ceiling: Vec::new() })
    }

    #[test]
    fn the_shadow_lies_on_the_ground_straight_below() {
        let terrain = slope();
        let ship = Vec2::new(-10., 3.);
        let (points, _) = cast(&terrain, 40., ship, 1.).unwrap();
        for [x, y, _] in &points {
            let ground = terrain.ground_y(40. + ship.x + x);
            assert!((ship.y + y - ground - LIFT).abs() < 1e-4);
        }
        let middle = points.iter().map(|p| p[0]).sum::<f32>() / points.len() as f32;
        assert!(middle.abs() < 1e-4, "it hangs to one side by {middle}");
    }

    #[test]
    fn a_ship_that_crashes_touches_its_shadow() {
        let terrain = slope();
        let ground = terrain.ground_y(0.);
        let gap = |y: f32| -cast(&terrain, 0., Vec2::new(0., y), 1.).unwrap().0[COLS * ROWS / 2][1];
        assert!(terrain.collides(0., ground + TERRAIN_CRASH_RADIUS, TERRAIN_CRASH_RADIUS));
        // The hulls reach 0.53 to 0.57 below their middle.
        assert!(gap(ground + TERRAIN_CRASH_RADIUS) < 0.53);
        assert!(gap(ground + 2.) > 1.9);
    }

    #[test]
    fn the_shadow_gathers_and_darkens_on_the_way_down() {
        let mut last = shade(REACH);
        for i in (0..18).rev() {
            let now = shade(i as f32);
            assert!(now.0 < last.0 && now.1 > last.1, "at {i}");
            last = now;
        }
    }

    #[test]
    fn there_is_no_shadow_in_space() {
        for (text, ground) in [
            (include_str!("../../assets/levels/orbit.ron"), false),
            (include_str!("../../assets/levels/moon.ron"), false),
            (include_str!("../../assets/levels/abyss.ron"), true),
        ] {
            let level = parse_level(text).unwrap();
            let terrain = TerrainProfile::from_level(&level);
            assert_eq!(cast(&terrain, 100., Vec2::new(-10., 8.), 1.).is_some(), ground, "{}", level.name);
        }
    }

    #[test]
    fn in_a_divided_tunnel_the_shadow_falls_on_the_divider() {
        let level = parse_level(include_str!("../../assets/levels/maze.ron")).unwrap();
        let terrain = TerrainProfile::from_level(&level);
        let (x, floor, (low, top)) = (0..2000)
            .find_map(|x| match terrain.band(x as f32) {
                (floor, _, Some(island)) if island.1 - island.0 > 0.5 => Some((x as f32, floor, island)),
                _ => None,
            })
            .unwrap();
        assert_eq!(surface(&terrain, x, top + 1.), top);
        assert_eq!(surface(&terrain, x, low - 1.), floor);
    }
}

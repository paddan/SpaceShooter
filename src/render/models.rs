//! Model loading and environment scenery.
//!
//! Gameplay ships, enemies and the boss are loaded from
//! `assets/models/<name>.glb` when the file exists. A missing file is not an
//! error: [`spawn_model`] then returns an empty [`PlaceholderModel`] marker and
//! [`attach_placeholder_visuals`] gives it a simple, shared-material shape once
//! asset resources exist. That keeps unit tests built from `MinimalPlugins`
//! (no `AssetServer`, no render assets) panic-free.
//!
//! Gameplay models are marked [`NoFogScene`]; the [`disable_scene_fog`]
//! observer turns `fog_enabled` off on every material under such a root. The
//! environment props intentionally use [`spawn_model_with_fog`] instead so the
//! distance fog still separates them from the playfield.
//!
//! The scenery layout is a fixed, deterministic array. Props scroll with
//! [`LevelClock::distance`] and wrap by [`SCENERY_RECYCLE`] once they pass
//! [`SCENERY_LEFT_EDGE`], so a level of any length needs exactly one spawn.

use std::collections::{HashMap, HashSet};

use bevy::asset::AssetId;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::world_serialization::{WorldAsset, WorldInstanceReady};

use crate::core::PLAY_HALF_H;
use crate::level::terrain::TerrainProfile;
use bevy::time::Fixed;

use crate::level::timeline::{LevelClock, render_distance};

use super::materials::GameplayMaterials;
use super::terrain_mesh::{ceiling_spans, terrain_height};

/// Asset directory of the glTF models, relative to the asset root.
pub const MODEL_DIR: &str = "models";
/// Filesystem directory of the glTF models, relative to the working directory.
pub const MODEL_ROOT: &str = "assets/models";
/// The model used for the player and, scaled down, the wingmen.
pub const PLAYER_MODEL: &str = "player_ship";
/// Level distance after which a scenery prop wraps around.
pub const SCENERY_RECYCLE: f32 = 1200.0;
/// Screen x below which a scenery prop is recycled.
pub const SCENERY_LEFT_EDGE: f32 = -100.0;

/// Every glb name the game knows about.
///
/// Spelled out instead of scanning the directory at runtime so the library is
/// deterministic and works the same in tests and release builds.
pub const ALL_MODELS: [&str; 26] = [
    "player_ship",
    "enemy_drone",
    "enemy_gunship",
    "enemy_carrier",
    "ground_tank",
    "sandworm_head",
    "sandworm_segment",
    "sandworm_armor",
    "rock_boulder_large",
    "rock_boulder_round",
    "rock_boulder_small",
    "rock_boulders_flat",
    "rock_cluster",
    "rock_slab",
    "cliff_scan_a",
    "cliff_scan_b",
    "cliff_wall_a",
    "cliff_wall_b",
    "cliff_wall_c",
    "cliff_ceiling",
    "mesa_a",
    "mesa_b",
    "mesa_c",
    "mesa_arch",
    "wreck_talon_a",
    "wreck_talon_b",
];

/// Loaded glTF scene handles, keyed by model name.
///
/// `Default` is empty, which is what the `MinimalPlugins` test apps get: no
/// `AssetServer` means no handles and every model falls back to a placeholder.
#[derive(Resource, Debug, Clone, Default)]
pub struct ModelLibrary {
    models: HashMap<&'static str, Handle<WorldAsset>>,
}

impl ModelLibrary {
    /// Loads a scene handle for every model whose file exists.
    ///
    /// Missing files are skipped rather than requested from the asset server,
    /// so a build without downloaded models logs no "path not found" errors.
    pub fn new(asset_server: &AssetServer) -> Self {
        let mut models = HashMap::new();
        for &name in &ALL_MODELS {
            if std::path::Path::new(&model_file_path(name)).is_file() {
                let handle =
                    asset_server.load(GltfAssetLabel::Scene(0).from_asset(model_path(name)));
                models.insert(name, handle);
            }
        }
        Self { models }
    }

    /// Whether this model loaded from a glb.
    pub fn has(&self, name: &str) -> bool {
        self.models.contains_key(name)
    }

    /// The scene handle for `name`, if the glb exists.
    pub fn handle(&self, name: &str) -> Option<&Handle<WorldAsset>> {
        self.models.get(name)
    }

    /// Number of loaded models. Zero until [`setup_model_library`] runs.
    pub fn len(&self) -> usize {
        self.models.len()
    }

    /// Whether no model loaded, i.e. every model uses its placeholder.
    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }
}

/// Asset path of a model, relative to the asset root (`models/x.glb`).
pub fn model_path(name: &str) -> String {
    format!("{MODEL_DIR}/{name}.glb")
}

/// Filesystem path used to check whether a model file exists.
pub fn model_file_path(name: &str) -> String {
    format!("{MODEL_ROOT}/{name}.glb")
}

/// Marks a glb scene root whose materials must ignore distance fog.
#[derive(Component, Debug, Clone, Copy)]
pub struct NoFogScene;

/// Gameplay model materials that already received the emissive lift, so a
/// material shared by several scene instances is only lifted once.
#[derive(Resource, Debug, Default)]
struct EmissiveLift(HashSet<AssetId<StandardMaterial>>);

/// An entity spawned for a model that has no glb (yet).
///
/// The marker is enough for headless apps. When `Assets<Mesh>` and the shared
/// gameplay materials exist, [`attach_placeholder_visuals`] adds a simple
/// shape with the shared material.
#[derive(Component, Debug, Clone)]
pub struct PlaceholderModel {
    /// Name of the model that was requested.
    pub name: String,
}

/// A background prop that scrolls with the level.
#[derive(Component, Debug, Clone, Copy)]
pub struct SceneryProp {
    /// Position on the level's x axis, independent of scroll distance.
    pub level_x: f32,
}

/// One hanging ceiling rock tile in the ravine.
#[derive(Component, Debug, Clone, Copy)]
pub struct CeilingRock {
    /// Position on the level's x axis, independent of scroll distance.
    pub level_x: f32,
}

/// Model used for the ravine ceiling.
pub const CEILING_MODEL: &str = "cliff_ceiling";
/// Horizontal step between ceiling tiles. The model is 10 wide, so 8 overlaps
/// neighbouring tiles and hides the sky between them.
pub const CEILING_TILE_WIDTH: f32 = 8.0;
/// How far the ceiling model is lifted so its lowest point clears the spline.
pub const CEILING_MODEL_LIFT: f32 = 4.5;
/// Two overlapping depth rows make a thick roof instead of a single slab.
pub const CEILING_MODEL_Z_ROWS: [f32; 2] = [-2.0, -7.0];

/// One deterministic piece of environment scenery.
#[derive(Debug, Clone, Copy)]
pub struct ScenerySpec {
    /// Model name, one of [`ALL_MODELS`].
    pub name: &'static str,
    /// Position on the level's x axis.
    pub level_x: f32,
    /// Depth behind the gameplay plane (negative).
    pub z: f32,
    /// Uniform scale applied to the native model.
    pub scale: f32,
    /// Vertical offset above the terrain height.
    pub y_offset: f32,
    /// Yaw around the vertical axis, in degrees.
    pub yaw_deg: f32,
}

const fn prop(
    name: &'static str,
    level_x: f32,
    z: f32,
    scale: f32,
    y_offset: f32,
    yaw_deg: f32,
) -> ScenerySpec {
    ScenerySpec {
        name,
        level_x,
        z,
        scale,
        y_offset,
        yaw_deg,
    }
}

/// Background mesas on the far horizon (`z` in `-72..-50`), lifted slightly
/// above the dune surface so they stay visible through the reduced fog.
const MESAS: [ScenerySpec; 6] = [
    prop("mesa_a", 120.0, -56.0, 1.0, -2.5, 10.0),
    prop("mesa_b", 300.0, -68.0, 1.0, -2.5, -15.0),
    prop("mesa_c", 520.0, -60.0, 1.0, -2.5, 25.0),
    prop("mesa_arch", 760.0, -54.0, 1.0, -2.5, -8.0),
    prop("mesa_a", 980.0, -70.0, 1.0, -2.5, 40.0),
    prop("mesa_b", 1150.0, -64.0, 1.0, -2.5, -30.0),
];

/// Broken cliff faces in the middle distance (`z` in `-45..-25`).
const CLIFFS: [ScenerySpec; 6] = [
    prop("cliff_scan_a", 70.0, -30.0, 1.0, -2.5, 5.0),
    prop("cliff_scan_b", 250.0, -40.0, 1.0, -2.5, -12.0),
    prop("cliff_scan_a", 430.0, -28.0, 1.2, -2.5, 18.0),
    prop("cliff_scan_b", 610.0, -44.0, 1.0, -2.5, -5.0),
    prop("cliff_scan_a", 850.0, -34.0, 1.1, -2.5, 30.0),
    prop("cliff_scan_b", 1080.0, -38.0, 1.0, -2.5, -22.0),
];

/// Loose rocks just behind the plane (`z` in `-4..-25`).
const ROCKS: [ScenerySpec; 16] = [
    prop("rock_boulder_large", 45.0, -6.0, 1.0, -0.5, 0.0),
    prop("rock_boulder_round", 95.0, -12.0, 1.2, -0.5, 65.0),
    prop("rock_boulder_small", 135.0, -5.0, 1.0, -0.5, -20.0),
    prop("rock_boulders_flat", 190.0, -18.0, 1.6, -0.5, 15.0),
    prop("rock_cluster", 235.0, -8.0, 1.5, -0.5, 80.0),
    prop("rock_slab", 290.0, -22.0, 1.8, -0.5, -35.0),
    prop("rock_boulder_large", 360.0, -10.0, 0.9, -0.5, 45.0),
    prop("rock_boulder_round", 420.0, -16.0, 1.4, -0.5, -10.0),
    prop("rock_boulder_small", 475.0, -7.0, 1.2, -0.5, 30.0),
    prop("rock_boulders_flat", 530.0, -24.0, 1.8, -0.5, -60.0),
    prop("rock_cluster", 590.0, -13.0, 1.4, -0.5, 0.0),
    prop("rock_slab", 650.0, -9.0, 1.3, -0.5, 70.0),
    prop("rock_boulder_large", 720.0, -20.0, 1.5, -0.5, -25.0),
    prop("rock_boulder_round", 790.0, -6.0, 1.1, -0.5, 50.0),
    prop("rock_boulder_small", 900.0, -15.0, 1.6, -0.5, -45.0),
    prop("rock_cluster", 1030.0, -11.0, 1.5, -0.5, 20.0),
];

/// Wrecks resting on the sand near the convoy (level x `450..700`).
const WRECKS: [ScenerySpec; 2] = [
    prop("wreck_talon_a", 470.0, -4.0, 1.0, 0.0, 15.0),
    prop("wreck_talon_b", 660.0, -3.5, 1.0, 0.0, -20.0),
];

/// The complete deterministic scenery layout, roughly 30 props.
pub fn scenery_layout() -> Vec<ScenerySpec> {
    MESAS
        .into_iter()
        .chain(CLIFFS)
        .chain(ROCKS)
        .chain(WRECKS)
        .collect()
}

/// Level positions and heights of the hanging ceiling rock tiles.
pub fn ceiling_tile_positions(profile: &TerrainProfile) -> Vec<(f32, f32)> {
    let mut tiles = Vec::new();
    for (start, end) in ceiling_spans(profile) {
        let mut x = start;
        while x < end {
            let y = profile.ceiling_y(x).unwrap_or(PLAY_HALF_H) + CEILING_MODEL_LIFT;
            tiles.push((x, y));
            x += CEILING_TILE_WIDTH;
        }
    }
    tiles
}

/// Wraps a prop by [`SCENERY_RECYCLE`] once it has passed the left edge.
pub fn recycle_level_x(level_x: f32, distance: f32) -> f32 {
    if level_x - distance < SCENERY_LEFT_EDGE {
        level_x + SCENERY_RECYCLE
    } else {
        level_x
    }
}

/// Loads the model library at startup when an asset server is available.
fn setup_model_library(mut commands: Commands, asset_server: Option<Res<AssetServer>>) {
    if let Some(asset_server) = asset_server {
        commands.insert_resource(ModelLibrary::new(&asset_server));
    }
}

/// Spawns a gameplay model as a scene, or a placeholder marker when missing.
///
/// The returned root is already marked [`NoFogScene`] for glb scenes, so the
/// distance fog never dims a ship, enemy or bullet plane model. The caller
/// decides where to parent it.
pub fn spawn_model(commands: &mut Commands, lib: &ModelLibrary, name: &str) -> Entity {
    spawn_model_inner(commands, lib, name, false)
}

/// Spawns an environment model, which keeps the scene's distance fog.
fn spawn_model_with_fog(commands: &mut Commands, lib: &ModelLibrary, name: &str) -> Entity {
    spawn_model_inner(commands, lib, name, true)
}

fn spawn_model_inner(
    commands: &mut Commands,
    lib: &ModelLibrary,
    name: &str,
    keep_fog: bool,
) -> Entity {
    if let Some(handle) = lib.handle(name) {
        let mut entity = commands.spawn(WorldAssetRoot(handle.clone()));
        if !keep_fog {
            entity.insert(NoFogScene);
        }
        return entity.id();
    }

    commands
        .spawn(PlaceholderModel {
            name: name.to_string(),
        })
        .id()
}

/// Turns distance fog off on every material below a [`NoFogScene`] root and
/// gives it a very subtle warm emissive lift.
///
/// The lift keeps dark enemy and player silhouettes readable against the sand.
/// Environment materials are never touched: they are spawned without
/// [`NoFogScene`] so the distance fog still separates them from the playfield.
///
/// The scene instance is fully parented before `WorldInstanceReady` fires, so
/// walking the descendants here reaches every glb primitive. Materials shared
/// by several instances are only lifted once.
fn disable_scene_fog(
    ready: On<WorldInstanceReady>,
    no_fog_roots: Query<(), With<NoFogScene>>,
    children: Query<&Children>,
    materials: Query<&MeshMaterial3d<StandardMaterial>>,
    mut lifted: ResMut<EmissiveLift>,
    mut assets: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if no_fog_roots.get(ready.entity).is_err() {
        return;
    }
    let Some(assets) = assets.as_mut() else {
        return;
    };

    for descendant in
        std::iter::once(ready.entity).chain(children.iter_descendants(ready.entity))
    {
        let Ok(mesh_material) = materials.get(descendant) else {
            continue;
        };
        let id = mesh_material.0.id();
        if let Some(mut material) = assets.get_mut(&mesh_material.0) {
            material.fog_enabled = false;
            if lifted.0.insert(id) {
                material.emissive = LinearRgba::rgb(
                    material.emissive.red + 0.10,
                    material.emissive.green + 0.04,
                    material.emissive.blue + 0.015,
                );
            }
        }
    }
}

/// Gives missing models a simple shape built from the shared gameplay
/// materials, once assets exist.
fn attach_placeholder_visuals(
    mut commands: Commands,
    placeholders: Query<(Entity, &PlaceholderModel), Without<Mesh3d>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<Res<GameplayMaterials>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_ref()) else {
        return;
    };
    if materials.enemy == Handle::default() {
        return;
    }

    for (entity, placeholder) in &placeholders {
        let (mesh, material) = if placeholder.name == PLAYER_MODEL {
            (
                Mesh::from(Cuboid::new(2.0, 0.5, 0.4)),
                materials.player.clone(),
            )
        } else if placeholder.name.starts_with("enemy_")
            || placeholder.name == "ground_tank"
            || placeholder.name.starts_with("sandworm_")
        {
            (
                Mesh::from(Cuboid::new(1.2, 0.6, 0.6)),
                materials.enemy.clone(),
            )
        } else {
            (
                Mesh::from(Cuboid::new(2.0, 1.0, 1.5)),
                materials.enemy.clone(),
            )
        };

        commands
            .entity(entity)
            .insert((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material)));
    }
}

/// Spawns the fixed scenery layout once the terrain profile is available.
fn spawn_scenery(
    mut commands: Commands,
    models: Res<ModelLibrary>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    existing: Query<(), With<SceneryProp>>,
) {
    if !existing.is_empty() {
        return;
    }

    let distance = clock.as_ref().map_or(0.0, |clock| clock.distance);
    for spec in scenery_layout() {
        let ground = terrain
            .as_ref()
            .map_or(-6.0, |terrain| terrain_height(terrain, spec.level_x, spec.z));
        let entity = spawn_model_with_fog(&mut commands, &models, spec.name);
        commands.entity(entity).insert((
            SceneryProp {
                level_x: spec.level_x,
            },
            Transform::from_xyz(spec.level_x - distance, ground + spec.y_offset, spec.z)
                .with_rotation(Quat::from_rotation_y(spec.yaw_deg.to_radians()))
                .with_scale(Vec3::splat(spec.scale)),
        ));
    }
}

/// Scrolls scenery props with the level and wraps them by
/// [`SCENERY_RECYCLE`] at the left edge.
fn follow_scenery(
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    mut props: Query<(&mut SceneryProp, &mut Transform)>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);

    for (mut prop, mut transform) in &mut props {
        let level_x = recycle_level_x(prop.level_x, distance);
        prop.level_x = level_x;

        let x = level_x - distance;
        if (transform.translation.x - x).abs() > f32::EPSILON {
            transform.translation.x = x;
        }
    }
}

/// Spawns the sculpted ravine ceiling rocks along every ceiling span.
///
/// The procedural ceiling strip stays behind them as a dark backing; these
/// tiles give the roof a rocky silhouette instead of a flat slab.
fn spawn_ceiling_rocks(
    mut commands: Commands,
    models: Res<ModelLibrary>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    existing: Query<(), With<CeilingRock>>,
) {
    if !existing.is_empty() {
        return;
    }
    let Some(terrain) = terrain else {
        return;
    };
    let distance = clock.map_or(0.0, |clock| clock.distance);
    let mut index = 0usize;

    for (level_x, base_y) in ceiling_tile_positions(&terrain) {
        for &z in &CEILING_MODEL_Z_ROWS {
            // Break up the repeated scan with small yaw/scale/height changes.
            let yaw = ((index % 5) as f32 - 2.0) * 0.04;
            let scale = 1.0 + (index % 3) as f32 * 0.05;
            let y = base_y + (index % 4) as f32 * 0.15;

            let entity = spawn_model_with_fog(&mut commands, &models, CEILING_MODEL);
            commands.entity(entity).insert((
                CeilingRock { level_x },
                Transform::from_xyz(level_x - distance, y, z)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::splat(scale)),
            ));
            index += 1;
        }
    }
}

/// Scrolls the ravine ceiling rocks with the level.
fn follow_ceiling_rocks(
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    mut rocks: Query<(&CeilingRock, &mut Transform)>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);

    for (rock, mut transform) in &mut rocks {
        let x = rock.level_x - distance;
        if (transform.translation.x - x).abs() > f32::EPSILON {
            transform.translation.x = x;
        }
    }
}

/// Wires up the model library, scenery and placeholder fallbacks.
pub struct ModelsPlugin;

impl Plugin for ModelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModelLibrary>()
            .init_resource::<EmissiveLift>()
            .add_systems(Startup, setup_model_library)
            .add_systems(
                Update,
                (
                    spawn_scenery.run_if(resource_exists::<TerrainProfile>),
                    follow_scenery,
                    spawn_ceiling_rocks.run_if(resource_exists::<TerrainProfile>),
                    follow_ceiling_rocks,
                    attach_placeholder_visuals,
                ),
            )
            .add_observer(disable_scene_fog);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn model_fallback_when_glb_missing() {
        let lib = ModelLibrary::default();
        assert!(lib.is_empty());

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);

        let entity = app
            .world_mut()
            .run_system_once(move |mut commands: Commands| {
                spawn_model(&mut commands, &lib, "does_not_exist")
            })
            .expect("spawning a placeholder must not need an AssetServer");

        let entity = app.world().entity(entity);
        assert!(entity.contains::<PlaceholderModel>());
        assert!(!entity.contains::<WorldAssetRoot>());
        assert!(!entity.contains::<NoFogScene>());
    }

    #[test]
    fn scenery_layout_is_deterministic_and_known() {
        let layout = scenery_layout();
        assert!(
            (25..=35).contains(&layout.len()),
            "expected a modest ~30 prop layout, got {}",
            layout.len()
        );

        for spec in &layout {
            assert!(
                ALL_MODELS.contains(&spec.name),
                "{} is not a known model",
                spec.name
            );
            assert!(spec.level_x >= 0.0 && spec.level_x <= SCENERY_RECYCLE);
            assert!(spec.scale > 0.0);
        }

        for spec in &MESAS {
            assert!((-72.0..=-50.0).contains(&spec.z), "mesa z {}", spec.z);
            assert!(spec.y_offset < 0.0, "mesas are sunk into the dune");
        }
        for spec in &CLIFFS {
            assert!((-45.0..=-25.0).contains(&spec.z), "cliff z {}", spec.z);
            assert!(spec.y_offset < 0.0, "cliffs are sunk into the dune");
        }
        for spec in &ROCKS {
            assert!((-25.0..=-4.0).contains(&spec.z), "rock z {}", spec.z);
        }
        for spec in &WRECKS {
            assert!((450.0..=700.0).contains(&spec.level_x), "wreck x");
            assert!(spec.z > -5.0);
        }

        // Calling it twice is identical: no RNG, no directory scan.
        let again = scenery_layout();
        for (a, b) in layout.iter().zip(&again) {
            assert_eq!(a.name, b.name);
            assert_eq!(a.level_x, b.level_x);
            assert_eq!(a.z, b.z);
        }
    }

    #[test]
    fn scenery_recycles_past_left_edge() {
        // x = -50: still on (or near) the screen.
        assert_eq!(recycle_level_x(100.0, 150.0), 100.0);
        // x = -100 exactly: not past the edge.
        assert_eq!(recycle_level_x(100.0, 200.0), 100.0);
        // x = -100.1: wrapped one full world length to the right.
        assert_eq!(recycle_level_x(100.0, 200.1), 1300.0);
        let recycled = recycle_level_x(100.0, 200.1);
        assert!(
            recycled - 200.1 > crate::core::PLAY_HALF_W,
            "a recycled prop returns off-screen on the right"
        );
    }

    #[test]
    fn ceiling_tiles_cover_the_ravine() {
        let data = crate::level::data::parse_level(include_str!(
            "../../assets/levels/desert.ron"
        ))
        .expect("desert.ron should parse");
        let profile = TerrainProfile::from_def(&data.terrain);
        let tiles = ceiling_tile_positions(&profile);

        assert!(!tiles.is_empty(), "the ravine needs ceiling rocks");
        assert!(tiles[0].0 <= 220.0, "first tile at {}", tiles[0].0);
        assert!(
            tiles.last().unwrap().0 >= 450.0,
            "last tile at {}",
            tiles.last().unwrap().0
        );
        for pair in tiles.windows(2) {
            assert!(
                (pair[1].0 - pair[0].0 - CEILING_TILE_WIDTH).abs() < 1e-3,
                "tiles must be contiguous: {:?}",
                pair
            );
        }
        for (x, y) in &tiles {
            let ceiling = profile.ceiling_y(*x).expect("tile inside a span");
            assert!(*y > ceiling, "tile at {x} must hang above the spline");
        }
    }
}

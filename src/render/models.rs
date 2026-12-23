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

use crate::level::biome::{Biome, BiomeMap};
use std::collections::{HashMap, HashSet};

use bevy::asset::{AssetId, RenderAssetUsages};
use bevy::gltf::{GltfAssetLabel, GltfLoaderSettings, GltfMaterialName};
use bevy::prelude::*;
use bevy::world_serialization::{WorldAsset, WorldInstanceReady};

use crate::level::terrain::TerrainProfile;
use bevy::time::Fixed;

use crate::level::timeline::{LevelClock, render_distance};

use super::materials::GameplayMaterials;
use super::tall_grass::TallGrass;
use super::terrain_mesh::terrain_height;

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
pub const ALL_MODELS: [&str; 42] = [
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
    "alien_reed",
    "alien_glider",
    "alien_skitterer",
    "spore_pod",
    "stinger_glider",
    "canopy_tree",
    "hive_spire",
    "grass_tuft",
    "grazer",
    "grass_bird",
    "herd_runner",
    "herd_bull",
    "flock_flyer",
    "flock_matriarch",
    "herd_leader",
    "war_elephant",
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
                // Nothing reads model meshes or textures on the CPU, so keep
                // them on the GPU only instead of a second copy in RAM.
                let handle = asset_server
                    .load_builder()
                    .with_settings(|settings: &mut GltfLoaderSettings| {
                        settings.load_meshes = RenderAssetUsages::RENDER_WORLD;
                        settings.load_materials = RenderAssetUsages::RENDER_WORLD;
                    })
                    .load(GltfAssetLabel::Scene(0).from_asset(model_path(name)));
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

/// Filesystem path used to check whether a model file exists, under the same
/// root the asset server reads from.
pub fn model_file_path(name: &str) -> std::path::PathBuf {
    crate::level::asset_base_dir().join(format!("{MODEL_ROOT}/{name}.glb"))
}

/// Recolours a glb scene: every material's base colour is multiplied by
/// `color` and `glow` is added to its emissive, so one model can play several
/// enemies in different liveries.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ModelTint {
    pub color: LinearRgba,
    pub glow: LinearRgba,
}

impl ModelTint {
    /// The material `base` recoloured by this tint.
    pub fn apply(&self, base: &StandardMaterial) -> StandardMaterial {
        let c = base.base_color.to_linear();
        let mut tinted = base.clone();
        tinted.base_color = Color::LinearRgba(LinearRgba {
            red: c.red * self.color.red,
            green: c.green * self.color.green,
            blue: c.blue * self.color.blue,
            alpha: c.alpha,
        });
        tinted.emissive = LinearRgba::rgb(
            base.emissive.red + self.glow.red,
            base.emissive.green + self.glow.green,
            base.emissive.blue + self.glow.blue,
        );
        tinted.fog_enabled = false;
        tinted
    }

    fn key(&self) -> [u32; 6] {
        [self.color.red, self.color.green, self.color.blue, self.glow.red, self.glow.green, self.glow.blue]
            .map(f32::to_bits)
    }
}

/// Tinted copies of model materials, shared by every instance with the
/// same tint.
#[derive(Resource, Debug, Default)]
pub struct TintedMaterials(
    HashMap<(AssetId<StandardMaterial>, [u32; 6]), Handle<StandardMaterial>>,
);

/// Swaps the materials of a tinted scene for tinted copies once it is ready.
fn apply_model_tint(
    ready: On<WorldInstanceReady>,
    tints: Query<&ModelTint>,
    children: Query<&Children>,
    mut materials: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut cache: ResMut<TintedMaterials>,
    mut assets: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Ok(tint) = tints.get(ready.entity) else {
        return;
    };
    let Some(assets) = assets.as_mut() else {
        return;
    };
    let descendants: Vec<Entity> = children.iter_descendants(ready.entity).collect();
    for descendant in descendants {
        let Ok(mut material) = materials.get_mut(descendant) else {
            continue;
        };
        let key = (material.0.id(), tint.key());
        let handle = match cache.0.get(&key) {
            Some(handle) => handle.clone(),
            None => {
                let Some(tinted) = assets.get(&material.0).map(|base| tint.apply(base)) else {
                    continue;
                };
                let handle = assets.add(tinted);
                cache.0.insert(key, handle.clone());
                handle
            }
        };
        material.0 = handle;
    }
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

/// Marks the fixed environment scenery, so other props that scroll as
/// [`SceneryProp`] (the wildlife) cannot hide it from [`spawn_scenery`]'s
/// spawn-once guard.
#[derive(Component, Debug, Clone, Copy)]
pub struct EnvironmentScenery;

/// A background prop that scrolls with the level.
#[derive(Component, Debug, Clone, Copy)]
pub struct SceneryProp {
    /// Position on the level's x axis, independent of scroll distance.
    pub level_x: f32,
    /// Height above the ground surface at the prop's depth, kept when the
    /// prop wraps to a new x.
    pub y_offset: f32,
}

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

/// Deterministic pseudo-random numbers for the savanna layout.
struct LayoutRng(u32);

impl LayoutRng {
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        lo + (hi - lo) * ((self.0 >> 8) as f32 / (1u32 << 24) as f32)
    }
}

/// Scenery for the savanna: umbrella trees and hive spires in the distance,
/// a few boulders and clumps of grass near the plane. Shown only over
/// savanna ground (see [`PropBiome`]).
pub fn savanna_layout() -> Vec<ScenerySpec> {
    let mut rng = LayoutRng(0x5a7a_77a5);
    let mut specs = Vec::new();

    // Umbrella trees, mostly alone, twice in a small group.
    let mut trees: Vec<(f32, f32)> = Vec::new();
    let mut x = 30.0;
    let mut placed = 0;
    while placed < 14 && x < SCENERY_RECYCLE - 20.0 {
        let group = if placed == 4 || placed == 9 { 3 } else { 1 };
        for _ in 0..group {
            for _ in 0..12 {
                let tx = x + rng.range(-6.0, 6.0);
                let tz = rng.range(-72.0, -32.0);
                if trees.iter().all(|&(ox, oz)| (ox - tx).abs() >= 7.0 || (oz - tz).abs() >= 6.0) {
                    trees.push((tx, tz));
                    specs.push(prop("canopy_tree", tx, tz, rng.range(0.85, 1.25), -0.3, rng.range(-180.0, 180.0)));
                    placed += 1;
                    break;
                }
            }
        }
        x += rng.range(65.0, 95.0);
    }

    // Hive spires between the trees.
    let mut x = 70.0;
    for _ in 0..8 {
        specs.push(prop("hive_spire", x, rng.range(-45.0, -10.0), rng.range(0.7, 1.2), -0.4, rng.range(-180.0, 180.0)));
        x += rng.range(120.0, 160.0);
    }

    // A few boulders, reusing the desert's scanned rocks.
    const ROCK_NAMES: [&str; 3] = ["rock_boulder_round", "rock_boulders_flat", "rock_cluster"];
    let mut x = 110.0;
    for i in 0..6 {
        specs.push(prop(ROCK_NAMES[i % 3], x, rng.range(-20.0, -6.0), rng.range(0.9, 1.4), -0.5, rng.range(-90.0, 90.0)));
        x += rng.range(160.0, 220.0);
    }

    // Clumps of grass tufts just behind the plane.
    let mut x = 8.0;
    let mut tufts = 0;
    while tufts < 90 && x < SCENERY_RECYCLE - 10.0 {
        let z = rng.range(-14.0, -1.5);
        let count = (3 + (rng.range(0.0, 4.0) as usize)).min(90 - tufts);
        for _ in 0..count {
            let tz = (z + rng.range(-1.0, 1.0)).clamp(-14.0, -1.5);
            specs.push(prop("grass_tuft", x + rng.range(-2.0, 2.0), tz, rng.range(1.6, 2.6), 0.0, rng.range(-180.0, 180.0)));
            tufts += 1;
        }
        x += rng.range(28.0, 48.0);
    }
    specs
}

/// Wraps a prop by [`SCENERY_RECYCLE`] into the stretch from
/// [`SCENERY_LEFT_EDGE`] to one recycle length ahead of the camera.
///
/// Wrapping works both ways, so props flown far ahead return when the
/// distance rewinds for a new run.
pub fn recycle_level_x(level_x: f32, distance: f32) -> f32 {
    let relative = level_x - distance - SCENERY_LEFT_EDGE;
    if (0.0..SCENERY_RECYCLE).contains(&relative) {
        return level_x;
    }
    distance + SCENERY_LEFT_EDGE + relative.rem_euclid(SCENERY_RECYCLE)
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
pub(crate) fn spawn_model_with_fog(commands: &mut Commands, lib: &ModelLibrary, name: &str) -> Entity {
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
    materials: Query<(&MeshMaterial3d<StandardMaterial>, Option<&GltfMaterialName>)>,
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
        let Ok((mesh_material, name)) = materials.get(descendant) else {
            continue;
        };
        let id = mesh_material.0.id();
        if let Some(mut material) = assets.get_mut(&mesh_material.0) {
            material.fog_enabled = false;
            if lifted.0.insert(id) {
                material.emissive = if name.is_some_and(|name| name.0 == "M_Canopy") {
                    // Talon's glass is a lit instrument panel in the dark.
                    LinearRgba::rgb(0.12, 1.65, 3.2)
                } else {
                    LinearRgba::rgb(
                        material.emissive.red + 0.10,
                        material.emissive.green + 0.04,
                        material.emissive.blue + 0.015,
                    )
                };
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
        } else if placeholder.name == "sandworm_head" {
            (
                Mesh::from(Cuboid::new(2.4, 1.9, 1.8)),
                materials.enemy.clone(),
            )
        } else if placeholder.name == "sandworm_segment" {
            (
                Mesh::from(Cuboid::new(1.05, 1.15, 1.15)),
                materials.enemy.clone(),
            )
        } else if placeholder.name == "sandworm_armor" {
            (
                Mesh::from(Cuboid::new(0.7, 0.25, 0.9)),
                materials.player.clone(),
            )
        } else if placeholder.name.starts_with("enemy_") || placeholder.name == "ground_tank" {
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
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    existing: Query<(), With<EnvironmentScenery>>,
) {
    if !existing.is_empty() {
        return;
    }

    let distance = clock.as_ref().map_or(0.0, |clock| clock.distance);
    let desert = scenery_layout().into_iter().map(|spec| (spec, Biome::Desert));
    let savanna = savanna_layout().into_iter().map(|spec| (spec, Biome::Savanna));
    for (spec, home) in desert.chain(savanna) {
        let ground = terrain
            .as_ref()
            .map_or(-6.0, |terrain| terrain_height(terrain, BiomeMap::empty(), spec.level_x, spec.z));
        use crate::veyra::frontier::Shape;
        let shape = match spec.name {
            "canopy_tree" | "hive_spire" => Shape::Bloom,
            "grass_tuft" => Shape::Reef,
            name if name.starts_with("mesa") || name.starts_with("cliff") => Shape::Orrery,
            _ if home == Biome::Savanna => Shape::Reef,
            _ => Shape::Shards,
        };
        let entity = commands.spawn((shape, Visibility::Inherited)).id();
        if home == Biome::Savanna {
            commands
                .entity(entity)
                .insert(crate::render::wildlife::Swaying {
                    phase: spec.level_x * 0.37 + spec.z,
                    yaw: spec.yaw_deg.to_radians(),
                });
        }
        let scale = spec.scale * match spec.name {
            "grass_tuft" => 0.31,
            "canopy_tree" => 1.65,
            _ => 1.,
        };
        commands.entity(entity).insert((
            SceneryProp {
                level_x: spec.level_x,
                y_offset: spec.y_offset,
            },
            EnvironmentScenery,
            PropBiome(home),
            Transform::from_xyz(spec.level_x - distance, ground + spec.y_offset, spec.z)
                .with_rotation(Quat::from_rotation_y(spec.yaw_deg.to_radians()))
                .with_scale(Vec3::splat(scale)),
        ));
    }
}

/// Puts every prop back on the ground when the terrain changes, which only
/// happens past the next level's splice point, off screen.
fn reground_props(
    terrain: Option<Res<TerrainProfile>>,
    biome: Option<Res<BiomeMap>>,
    mut props: Query<(&SceneryProp, &mut Transform)>,
) {
    let Some(terrain) = terrain else {
        return;
    };
    let biome_changed = biome.as_ref().is_some_and(|biome| biome.is_changed());
    if !terrain.is_changed() && !biome_changed {
        return;
    }
    let biome = biome.as_deref().unwrap_or(BiomeMap::empty());
    for (prop, mut transform) in &mut props {
        let z = transform.translation.z;
        transform.translation.y = terrain_height(&terrain, biome, prop.level_x, z) + prop.y_offset;
    }
}

/// The landscape a prop or creature belongs to. Without it a prop is part
/// of the desert.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PropBiome(pub Biome);

/// A prop shows where its own biome accounts for most of the ground.
pub fn prop_visibility(biome: &BiomeMap, level_x: f32, home: Biome) -> Visibility {
    if biome.amount(level_x, home) > 0.5 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// Shows each prop only over ground of its own biome.
///
/// The map only changes ahead of the camera, so a prop never vanishes on screen.
fn hide_props_by_biome(
    biome: Option<Res<BiomeMap>>,
    settings: Option<Res<super::graphics::GraphicsSettings>>,
    mut props: Query<(&SceneryProp, Option<&PropBiome>, Has<TallGrass>, &mut Visibility)>,
) {
    let biome = biome.as_deref().unwrap_or(BiomeMap::empty());
    let modern = settings.is_some_and(|settings| settings.style.is_modern());
    for (prop, home, grass, mut visibility) in &mut props {
        let home = home.map_or(Biome::Desert, |home| home.0);
        // The modern style brings its own scenery. Only the grass stays, since
        // there are enemies hiding in it.
        let wanted = if modern && !grass {
            Visibility::Hidden
        } else {
            prop_visibility(biome, prop.level_x, home)
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
}

/// Scrolls scenery props with the level and wraps them by
/// [`SCENERY_RECYCLE`] at the left edge.
fn follow_scenery(
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    terrain: Option<Res<TerrainProfile>>,
    biome: Option<Res<BiomeMap>>,
    mut props: Query<(&mut SceneryProp, &mut Transform)>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);
    let biome = biome.as_deref().unwrap_or(BiomeMap::empty());

    for (mut prop, mut transform) in &mut props {
        let level_x = recycle_level_x(prop.level_x, distance);
        if level_x != prop.level_x
            && let Some(terrain) = terrain.as_deref()
        {
            // Rest on the ground where the prop lands, not where it started.
            transform.translation.y =
                terrain_height(terrain, biome, level_x, transform.translation.z) + prop.y_offset;
        }
        prop.level_x = level_x;

        let x = level_x - distance;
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
                    (reground_props, follow_scenery, hide_props_by_biome).chain(),
                    attach_placeholder_visuals,
                ),
            )
            .init_resource::<TintedMaterials>()
            .add_observer(disable_scene_fog)
            .add_observer(apply_model_tint);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn savanna_layout_is_deterministic_and_sized() {
        let layout = savanna_layout();
        assert_eq!(layout.len(), savanna_layout().len());
        for (a, b) in layout.iter().zip(savanna_layout()) {
            assert_eq!((a.name, a.level_x, a.z), (b.name, b.level_x, b.z));
        }
        let count = |name: &str| layout.iter().filter(|s| s.name == name).count() as f32;
        let near = |got: f32, want: f32| (got - want).abs() <= want * 0.2 + 0.5;
        assert!(near(count("canopy_tree"), 14.0), "trees {}", count("canopy_tree"));
        assert!(near(count("hive_spire"), 8.0), "spires {}", count("hive_spire"));
        assert!(near(count("grass_tuft"), 90.0), "tufts {}", count("grass_tuft"));
        let rocks = layout.iter().filter(|s| s.name.starts_with("rock_")).count() as f32;
        assert!(near(rocks, 6.0), "rocks {rocks}");
        for spec in &layout {
            assert!(spec.z < -1.0, "{} at z {}", spec.name, spec.z);
            assert!(ALL_MODELS.contains(&spec.name), "{}", spec.name);
            assert!((0.0..SCENERY_RECYCLE).contains(&spec.level_x));
        }
    }

    #[test]
    fn trees_do_not_overlap() {
        let trees: Vec<_> = savanna_layout().into_iter().filter(|s| s.name == "canopy_tree").collect();
        for (i, a) in trees.iter().enumerate() {
            for b in &trees[i + 1..] {
                if (a.z - b.z).abs() < 6.0 {
                    assert!((a.level_x - b.level_x).abs() >= 7.0, "trees at {} and {}", a.level_x, b.level_x);
                }
            }
        }
    }

    #[test]
    fn props_follow_the_ground_when_terrain_is_extended() {
        use crate::level::data::TerrainDef;
        use crate::level::terrain::TerrainProfile;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TerrainProfile::from_def(&TerrainDef { ground: vec![(0.0, -6.0)], ceiling: vec![] }))
            .add_systems(Update, reground_props);
        let prop = app
            .world_mut()
            .spawn((SceneryProp { level_x: 500.0, y_offset: -0.5 }, Transform::from_xyz(0.0, -6.5, -20.0)))
            .id();
        app.update();
        app.world_mut()
            .resource_mut::<TerrainProfile>()
            .append(&TerrainDef { ground: vec![(0.0, -6.0), (50.0, -3.0)], ceiling: vec![] }, 300.0);
        app.update();
        let y = app.world().get::<Transform>(prop).unwrap().translation.y;
        let profile = app.world().resource::<TerrainProfile>().clone();
        let expected = terrain_height(&profile, BiomeMap::empty(), 500.0, -20.0) - 0.5;
        assert!((y - expected).abs() < 1e-4, "{y} vs {expected}");
    }

    #[test]
    fn desert_props_hide_when_recycled_into_savanna() {
        use crate::level::biome::{Biome, BiomeMap};
        let mut map = BiomeMap::default();
        map.push(1000.0, Biome::Savanna);
        assert_eq!(prop_visibility(&map, 900.0, Biome::Desert), Visibility::Inherited);
        assert_eq!(prop_visibility(&map, 1040.0, Biome::Desert), Visibility::Inherited);
        assert_eq!(prop_visibility(&map, 1060.0, Biome::Desert), Visibility::Hidden);
        assert_eq!(prop_visibility(BiomeMap::empty(), 5000.0, Biome::Desert), Visibility::Inherited);
    }

    #[test]
    fn prop_visibility_by_biome() {
        use crate::level::biome::{Biome, BiomeMap};
        let mut map = BiomeMap::default();
        map.push(1000.0, Biome::Savanna);
        assert_eq!(prop_visibility(&map, 1040.0, Biome::Savanna), Visibility::Hidden);
        assert_eq!(prop_visibility(&map, 1060.0, Biome::Savanna), Visibility::Inherited);
        assert_eq!(prop_visibility(BiomeMap::empty(), 1060.0, Biome::Savanna), Visibility::Hidden);
    }

    #[test]
    fn savanna_props_hidden_after_reset() {
        use crate::level::biome::{Biome, BiomeMap};
        let mut map = BiomeMap::default();
        map.push(0.0, Biome::Savanna);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(map)
            .add_systems(Update, hide_props_by_biome);
        let grass = app
            .world_mut()
            .spawn((SceneryProp { level_x: 300.0, y_offset: 0.0 }, PropBiome(Biome::Savanna), Visibility::Hidden))
            .id();
        let rock = app
            .world_mut()
            .spawn((SceneryProp { level_x: 300.0, y_offset: 0.0 }, Visibility::Inherited))
            .id();
        app.update();
        assert_eq!(app.world().get::<Visibility>(grass), Some(&Visibility::Inherited));
        assert_eq!(app.world().get::<Visibility>(rock), Some(&Visibility::Hidden));
        app.insert_resource(BiomeMap::default());
        app.update();
        assert_eq!(app.world().get::<Visibility>(grass), Some(&Visibility::Hidden));
        assert_eq!(app.world().get::<Visibility>(rock), Some(&Visibility::Inherited));
    }

    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn scenery_spawns_even_when_wildlife_is_already_there() {
        let data = crate::level::data::parse_level(include_str!("../../assets/levels/desert.ron"))
            .expect("desert.ron should parse");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, ModelsPlugin))
            .insert_resource(crate::level::terrain::TerrainProfile::from_def(&data.terrain));
        // A reed or sand runner scrolls as a scenery prop too.
        app.world_mut().spawn(SceneryProp { level_x: 5.0, y_offset: 0.0 });
        app.update();
        let world = app.world_mut();
        let scenery = world
            .query_filtered::<(), With<EnvironmentScenery>>()
            .iter(world)
            .count();
        assert_eq!(scenery, scenery_layout().len() + savanna_layout().len());
    }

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
    fn scenery_wraps_back_after_a_rewind() {
        // A new run after the savanna rewinds the distance to 0: props far
        // ahead come back into the stretch the camera will cross.
        assert_eq!(recycle_level_x(1500.0, 0.0), 300.0);
        assert_eq!(recycle_level_x(2570.0, 0.0), 170.0);
        assert_eq!(recycle_level_x(1099.0, 0.0), 1099.0);
    }

    #[test]
    fn wrapped_prop_rests_on_the_ground_at_its_new_x() {
        use crate::level::terrain::TerrainProfile;
        use crate::level::data::TerrainDef;
        let profile = TerrainProfile::from_def(&TerrainDef {
            ground: vec![(0.0, -6.0), (1300.0, -3.0)],
            ceiling: vec![],
        });
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(profile.clone())
            .insert_resource(LevelClock { distance: 150.0, prev_distance: 150.0, ..default() })
            .add_systems(Update, follow_scenery);
        let prop = app
            .world_mut()
            .spawn((
                SceneryProp { level_x: 0.0, y_offset: -0.5 },
                Transform::from_xyz(0.0, -6.5, -10.0),
            ))
            .id();
        app.update();
        let (x, y) = {
            let p = app.world().get::<SceneryProp>(prop).unwrap();
            (p.level_x, app.world().get::<Transform>(prop).unwrap().translation.y)
        };
        assert_eq!(x, 1200.0);
        let expected = terrain_height(&profile, BiomeMap::empty(), 1200.0, -10.0) - 0.5;
        assert!((y - expected).abs() < 1e-4, "{y} vs {expected}");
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
}

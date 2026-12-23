//! The machine planet: the look of `VisualStyle::Modern`.
//!
//! The people of Veyra built an AI that ended up poisoning them. Long after,
//! it runs the planet alone, and its foundries, defences and data centres
//! stand on the ruins of the civilisation that made it.
//!
//! This module only draws. Enemies, scenery and traffic never touch the
//! game's rules, so both styles play the same.

pub mod climate;
mod costumes;
mod hull;
mod landscape;
mod motion;
mod parts;
mod skin;
mod surface;
mod traffic;
mod units;
mod warp;

use std::collections::HashMap;
use std::sync::Arc;

use bevy::mesh::MeshTag;
use bevy::prelude::*;

pub(crate) use costumes::{Costume, Prop};

use crate::level::biome::{Biome, BiomeMap};
use crate::level::data::LevelData;
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::{LevelClock, render_distance};
use crate::render::graphics::GraphicsSettings;
use crate::render::scene::{SceneLighting, cave_daylight};
use crate::render::terrain_blend::TerrainMaterial;
use crate::render::terrain_mesh::{CRYSTAL_COLORS, TerrainMaterials};
use crate::render::vfx::{HitFlash, VfxAssets};
use crate::render::weather::Storm;
use crate::veyra::{DefenderModels, Guardian};
use climate::Climate;
use motion::{Motion, Moving};
use surface::{Kit, MachineMaterial, Stuff};
use units::Unit;

/// How much of the machine planet shows, 0 or 1: 0 in the classic style.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Presence(pub f32);

struct BakedUnit {
    parts: Vec<(Handle<Mesh>, Vec3, Motion)>,
    level: bool,
}

/// How much of `biome` shows at level x while `level` is played.
fn amount(level: Option<&LevelData>, map: &BiomeMap, x: f32, biome: Biome) -> f32 {
    match level.map(|level| level.biome) {
        Some(now) if now.takes_over() => f32::from(biome == now),
        _ => map.amount(x, biome),
    }
}

/// The war machines, ready to attach to enemies.
#[derive(Clone, Resource)]
pub(crate) struct Units {
    enemies: Arc<HashMap<&'static str, BakedUnit>>,
    kit: Kit,
}

/// Marks what is drawn as a war machine, which moves its own parts.
#[derive(Component)]
pub(crate) struct Machine {
    /// Lies level whatever way it moves, instead of diving with its path.
    pub level: bool,
    /// What its parts hang on.
    pub frame: Entity,
}

/// A piece of the machine `root`.
#[derive(Component)]
struct Plating {
    root: Entity,
}

impl Units {
    /// Puts the machine called `name` on `parent`. False when there is none.
    pub(crate) fn attach(&self, c: &mut Commands, parent: Entity, name: &str, radius: f32) -> bool {
        let Some(unit) = self.enemies.get(name) else {
            return false;
        };
        self.assemble(c, parent, unit, radius);
        true
    }

    fn assemble(&self, c: &mut Commands, parent: Entity, unit: &BakedUnit, scale: f32) {
        let frame = c
            .spawn((warp::Frame::default(), Transform::from_scale(Vec3::splat(scale)), Visibility::Inherited, ChildOf(parent)))
            .id();
        c.entity(parent).insert(Machine { level: unit.level, frame });
        for (mesh, pivot, motion) in &unit.parts {
            let rest = Transform::from_translation(*pivot);
            let mut part = c.spawn((Plating { root: parent }, MeshTag::default(), rest, Visibility::Inherited, ChildOf(frame)));
            self.kit.dress(&mut part, Stuff::Unit, mesh.clone(), true);
            if *motion != Motion::Still {
                part.insert(Moving { motion: *motion, rest, seed: parent.index_u32() as f32 * 0.73 });
            }
        }
    }
}

fn bake(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, kit: Res<Kit>) {
    let mut ready = |unit: Unit| BakedUnit {
        parts: unit.parts.into_iter().map(|p| (meshes.add(p.hull.mesh()), p.pivot, p.motion)).collect(),
        level: unit.level,
    };
    let enemies = units::names()
        .filter_map(|name| Some((name, ready(units::unit(name)?))))
        .collect();
    c.insert_resource(Units { enemies: Arc::new(enemies), kit: kit.clone() });
}

/// Hands the machines to the enemy models in the modern style and takes them
/// back in the classic one.
fn choose_units(
    settings: Res<GraphicsSettings>,
    units: Res<Units>,
    defenders: Option<ResMut<DefenderModels>>,
    mut done: Local<bool>,
) {
    let Some(mut defenders) = defenders else {
        return;
    };
    if *done && !settings.is_changed() {
        return;
    }
    *done = true;
    defenders.machines = settings.style.is_modern().then(|| units.clone());
}

/// Works out which air and light the camera is in.
fn measure(
    settings: Res<GraphicsSettings>,
    time: Res<Time>,
    level: Option<Res<LevelData>>,
    terrain: Option<Res<TerrainProfile>>,
    map: Option<Res<BiomeMap>>,
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    mut presence: ResMut<Presence>,
    mut climate: ResMut<Climate>,
    mut lighting: ResMut<SceneLighting>,
    mut vfx: ResMut<VfxAssets>,
) {
    let modern = settings.style.is_modern();
    let shown = f32::from(modern);
    if presence.0 != shown {
        presence.0 = shown;
        vfx.machines = modern;
    }
    let x = render_distance(clock.as_deref(), &fixed);
    let elevation = lighting.current().sun_elevation_deg;
    let map = map.as_deref().unwrap_or(BiomeMap::empty());
    let mut here = Climate::at(|biome| amount(level.as_deref(), map, x, biome), elevation);
    // The air settles over a second or so where a level takes over at once.
    let begun = terrain.is_some_and(|terrain| terrain.is_added());
    if !begun && level.is_some_and(|level| level.biome.takes_over()) {
        here = climate.towards(here, 1. - (-2.2 * time.delta_secs()).exp());
    }
    climate.set_if_neq(here);
    let grade = modern.then_some(here);
    if lighting.grade != grade {
        lighting.grade = grade;
    }
}

/// Keeps the air between the camera and the landscape in step with the
/// section's fog and storm.
fn breathe(
    presence: Res<Presence>,
    climate: Res<Climate>,
    lighting: Res<SceneLighting>,
    storm: Option<Res<Storm>>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    kit: Res<Kit>,
    mut materials: ResMut<Assets<MachineMaterial>>,
) {
    if presence.0 <= 0. {
        return;
    }
    let storm = storm.map_or(0., |storm| storm.intensity * (0.7 + 0.3 * storm.gust));
    let fog = lighting.current().fog_color.to_linear();
    let daylight = terrain.map_or(1., |terrain| cave_daylight(&terrain, render_distance(clock.as_deref(), &fixed)));
    let calm = climate.air.truncate();
    let air = calm.lerp(Vec3::new(fog.red, fog.green, fog.blue) * 0.62, storm) * daylight * daylight;
    kit.set_air(&mut materials, air.extend(climate.air.w + 0.045 * storm), &climate);
}

/// Lights up the whole hull of a machine that was just hit.
fn show_hits(
    kit: Res<Kit>,
    hits: Query<&ChildOf, With<HitFlash>>,
    parents: Query<&ChildOf>,
    guardians: Query<(), With<Guardian>>,
    staged: Query<(), With<Costume>>,
    mut plates: Query<(&Plating, Option<&MeshTag>, &mut MeshMaterial3d<MachineMaterial>)>,
) {
    // The stage draws the guardian's body, piece by piece.
    let guardian = hits.iter().any(|hit| guardians.contains(hit.parent()));
    for (plate, missing, mut material) in &mut plates {
        if missing.is_some_and(|missing| missing.value > 0) {
            continue;
        }
        // A boss piece hangs one step below the body that takes the hit.
        let body = parents.get(plate.root).map(|parent| parent.parent()).ok();
        let boss = staged.contains(plate.root);
        let hit = boss && body.is_none() && guardian
            || hits.iter().any(|hit| hit.parent() == plate.root || Some(hit.parent()) == body);
        let wanted = kit.plating(hit, boss);
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

/// Turns the ground from desert sand to poisoned ash and back.
fn poison_ground(
    presence: Res<Presence>,
    ground: Option<Res<TerrainMaterials>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    mut standard: ResMut<Assets<StandardMaterial>>,
) {
    let Some(ground) = ground else {
        return;
    };
    let wanted = Vec4::X * presence.0;
    if materials.get(&ground.sand).is_some_and(|m| m.extension.machine != wanted)
        && let Some(mut material) = materials.get_mut(&ground.sand)
    {
        material.extension.machine = wanted;
        // The crystals under the cave roof give the same cold light as the
        // machines around them.
        for (crystal, own) in ground.crystals.iter().zip(CRYSTAL_COLORS) {
            if let Some(mut crystal) = standard.get_mut(crystal) {
                crystal.base_color = own.mix(&Color::linear_rgb(0.07, 0.34, 0.44), presence.0);
            }
        }
    }
}

pub(crate) fn build(app: &mut App) {
    app.init_resource::<Presence>().init_resource::<Climate>();
    if app.get_sub_app(bevy::render::RenderApp).is_none() {
        return;
    }
    surface::register(app);
    landscape::register(app);
    costumes::register(app);
    traffic::register(app);
    warp::register(app);
    app.add_systems(Startup, bake.after(surface::setup)).add_systems(
        Update,
        (
            measure.before(crate::render::scene::advance_scene_lighting),
            choose_units,
            breathe.after(crate::render::scene::advance_scene_lighting),
            poison_ground.after(measure),
            show_hits,
            motion::animate,
        ),
    );
}

#[cfg(test)]
const LEVELS: [&str; 10] = [
    include_str!("../../assets/levels/desert.ron"),
    include_str!("../../assets/levels/savanna.ron"),
    include_str!("../../assets/levels/suburbs.ron"),
    include_str!("../../assets/levels/city.ron"),
    include_str!("../../assets/levels/maze.ron"),
    include_str!("../../assets/levels/ocean.ron"),
    include_str!("../../assets/levels/abyss.ron"),
    include_str!("../../assets/levels/caldera.ron"),
    include_str!("../../assets/levels/orbit.ron"),
    include_str!("../../assets/levels/moon.ron"),
];

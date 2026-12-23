//! The alien flora and fauna: swaying reeds, gliding flocks and skittering
//! sand runners that react to the player, plus the models the creature
//! enemies share.
//!
//! None of it takes part in the game: no colliders, no score. The layout is
//! deterministic, scrolls with the level like the other scenery and keeps
//! behind the gameplay plane.

use crate::level::biome::{Biome, BiomeMap};
use std::f32::consts::TAU;

use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use crate::combat::EnemyKilled;
use crate::core::PlanePos;
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::player::Player;
use crate::render::enemy_motion::{Part, leg_swing, wing_rotation};
use crate::render::models::{ModelLibrary, PropBiome, SCENERY_RECYCLE, SceneryProp, spawn_model_with_fog};
use crate::render::terrain_mesh::terrain_height;
use crate::render::weather::Storm;

/// Kinds of ambient life.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wild {
    Reed,
    Skitterer,
    Glider,
    Grazer,
    Bird,
}

impl Wild {
    fn model(self) -> &'static str {
        match self {
            Wild::Reed => "alien_reed",
            Wild::Skitterer => "alien_skitterer",
            Wild::Glider => "alien_glider",
            Wild::Grazer => "grazer",
            Wild::Bird => "grass_bird",
        }
    }
}

/// One placed piece of ambient life.
#[derive(Debug, Clone, Copy)]
pub struct WildSpec {
    pub kind: Wild,
    /// Position on the level's x axis (gliders: start x on screen).
    pub level_x: f32,
    /// Height for gliders; ground life sits on the terrain.
    pub y: f32,
    /// Depth behind the plane (negative).
    pub z: f32,
    pub scale: f32,
    pub phase: f32,
}

/// Tiny deterministic generator so the layout is the same every run.
struct Lcg(u32);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

/// Where the reeds, critters and flocks live along the level.
pub fn wildlife_layout() -> Vec<WildSpec> {
    let mut rng = Lcg(0x5eed_a11e);
    let mut specs = Vec::new();

    // Reed clusters on the dunes behind the plane.
    let mut x = 10.0;
    while x < SCENERY_RECYCLE - 10.0 {
        let count = 2 + (rng.next() * 3.0) as usize;
        let z = rng.range(-18.0, -2.5);
        for _ in 0..count {
            specs.push(WildSpec {
                kind: Wild::Reed,
                level_x: x + rng.range(-1.6, 1.6),
                y: 0.0,
                z: (z + rng.range(-1.2, 1.2)).min(-2.0),
                scale: rng.range(1.0, 1.7),
                phase: rng.range(0.0, TAU),
            });
        }
        x += rng.range(14.0, 30.0);
    }

    // Small groups of sand runners just behind the plane.
    let mut x = 40.0;
    while x < SCENERY_RECYCLE - 20.0 {
        for _ in 0..2 + (rng.next() * 2.0) as usize {
            specs.push(WildSpec {
                kind: Wild::Skitterer,
                level_x: x + rng.range(-2.0, 2.0),
                y: 0.0,
                z: rng.range(-2.4, -1.3),
                // The model is a palm-sized critter; scaled up so it reads
                // at gameplay distance.
                scale: rng.range(2.2, 2.8),
                phase: rng.range(0.0, TAU),
            });
        }
        x += rng.range(70.0, 110.0);
    }

    // Glider flocks crossing the far sky. The playfield fills the frame, so
    // they keep to its top band on screen, above where enemies usually fly.
    for flock in 0..4 {
        let base_x = -60.0 + flock as f32 * 37.0;
        let z = rng.range(-42.0, -25.0);
        let base_y = rng.range(6.9, 7.8) * (CAMERA_DISTANCE - z) / CAMERA_DISTANCE;
        for i in 0..5 {
            specs.push(WildSpec {
                kind: Wild::Glider,
                level_x: base_x + i as f32 * 1.6 + rng.range(-0.6, 0.6),
                y: base_y + (i % 2) as f32 * 0.9 + rng.range(0.0, 0.4),
                z,
                scale: rng.range(1.0, 1.4),
                phase: rng.range(0.0, TAU),
            });
        }
    }
    specs
}

/// Where the savanna's herds graze and its birds sit, shown only over
/// savanna ground.
pub fn savanna_wildlife_layout() -> Vec<WildSpec> {
    let mut rng = Lcg(0x5a7a_b1d5);
    let mut specs = Vec::new();
    // Eight small herds far behind the plane.
    for herd in 0..8 {
        let x = 50.0 + herd as f32 * 145.0 + rng.range(-20.0, 20.0);
        let z = rng.range(-36.0, -18.0);
        for _ in 0..3 + (rng.next() * 3.0) as usize {
            specs.push(WildSpec {
                kind: Wild::Grazer,
                level_x: x + rng.range(-7.0, 7.0),
                y: 0.0,
                z: (z + rng.range(-3.0, 3.0)).clamp(-42.0, -14.0),
                scale: rng.range(0.9, 1.15),
                phase: rng.range(0.0, TAU),
            });
        }
    }
    // Flocks of small birds sitting in the grass near the plane.
    for flock in 0..6 {
        let x = 30.0 + flock as f32 * 190.0 + rng.range(-25.0, 25.0);
        let z = rng.range(-7.0, -4.0);
        for _ in 0..6 + (rng.next() * 4.0) as usize {
            specs.push(WildSpec {
                kind: Wild::Bird,
                level_x: x + rng.range(-3.0, 3.0),
                y: 0.0,
                z: (z + rng.range(-1.0, 1.0)).clamp(-8.0, -3.0),
                scale: rng.range(1.8, 2.3),
                phase: rng.range(0.0, TAU),
            });
        }
    }
    specs
}

/// Which way a grazer at screen position `grazer` bolts from a blast already
/// carried back to its depth: away from it within 18 units, else 0.
pub fn grazer_flee(grazer: Vec2, blast: Vec2) -> f32 {
    let dx = grazer.x - blast.x;
    if grazer.distance(blast) > 18.0 {
        return 0.0;
    }
    if dx >= 0.0 { 1.0 } else { -1.0 }
}

/// Whether a flying bird at screen position `pos` (x, y on screen, z depth)
/// is outside the camera's view, so it can land elsewhere unseen.
pub fn bird_out_of_frame(pos: Vec3) -> bool {
    // Half the frame at the gameplay plane, with a margin for the bird's
    // size and wider windows, grown with depth.
    let k = (CAMERA_DISTANCE - pos.z) / CAMERA_DISTANCE;
    pos.x.abs() > 22.0 * k || pos.y.abs() > 10.0 * k
}

/// Whether a ship close by and low over the grass startles a bird.
pub fn bird_takeoff(bird_x: f32, ground_y: f32, ship: Vec2) -> bool {
    (bird_x - ship.x).abs() < 6.0 && ship.y - ground_y < 4.0
}

/// Signed lean of a reed towards +x: a sway that grows and quickens with the
/// wind, plus a downwind lean (the wind blows towards −x).
pub fn reed_bend(t: f32, phase: f32, wind: f32) -> f32 {
    -0.10 * wind + (0.04 + 0.22 * wind) * (TAU * t * (0.35 + 0.6 * wind) + phase).sin()
}

/// Extra lean away from a ship flying low past a reed.
pub fn reed_push(reed_x: f32, ground_y: f32, ship: Vec2) -> f32 {
    let dx = reed_x - ship.x;
    if dx.abs() > 5.0 || ship.y - ground_y > 4.0 {
        return 0.0;
    }
    0.35 * (1.0 - dx.abs() / 5.0) * if dx >= 0.0 { 1.0 } else { -1.0 }
}

/// Which way a sand runner bolts from a ship that comes low and close, if
/// it does.
pub fn flee_direction(critter_x: f32, ground_y: f32, ship: Vec2) -> Option<f32> {
    let dx = critter_x - ship.x;
    if dx.abs() > 7.0 || ship.y - ground_y > 4.0 {
        return None;
    }
    Some(if dx >= 0.0 { 1.0 } else { -1.0 })
}

/// Push a blast gives a glider: away from it, fading out at 15 units.
pub fn scatter_velocity(glider: Vec2, blast: Vec2) -> Vec2 {
    let away = glider - blast;
    let distance = away.length();
    if distance > 15.0 || distance < 1e-4 {
        return Vec2::ZERO;
    }
    away / distance * 8.0 * (1.0 - distance / 15.0)
}

/// Distance from the camera to the gameplay plane at the default 16:9 fit,
/// used to place the far flocks by where they appear on screen.
pub const CAMERA_DISTANCE: f32 = 33.6;

/// A point on the gameplay plane carried back to depth `z` along the
/// camera's line of sight, so it lines up on screen with things at that depth.
pub fn project_to_depth(blast: Vec2, z: f32) -> Vec2 {
    blast * (CAMERA_DISTANCE - z) / CAMERA_DISTANCE
}

/// Eases a scattered glider back to its flock's height.
pub fn settle_toward(y: f32, home: f32, dt: f32) -> f32 {
    y + (home - y) * (1.0 - (-0.8 * dt).exp())
}

/// A savanna tree or grass tuft that moves in the wind.
#[derive(Component, Debug, Clone, Copy)]
pub struct Swaying {
    pub phase: f32,
    pub yaw: f32,
}

/// Tilt of a tree crown: a slow, small rock that grows a little with the
/// wind, at most 0.06 rad in calm air and 0.12 in a gale.
pub fn canopy_sway(t: f32, phase: f32, wind: f32) -> f32 {
    let wind = wind.clamp(0.0, 1.0);
    let amplitude = 0.04 + 0.06 * wind;
    let sway = (TAU * t * (0.12 + 0.1 * wind) + phase).sin() * 0.8
        + (TAU * t * 0.31 + phase * 1.7).sin() * 0.2;
    amplitude * sway - 0.02 * wind
}

/// Bend of grass blade `index`: each blade has its own phase and pace so a
/// tuft ripples instead of swinging as one.
pub fn blade_bend(t: f32, phase: f32, index: u8, wind: f32) -> f32 {
    let wind = wind.clamp(0.0, 1.0);
    let own = phase + index as f32 * 1.37;
    -0.12 * wind + (0.08 + 0.2 * wind) * (TAU * t * (0.5 + 0.08 * index as f32 + 0.6 * wind) + own).sin()
}

/// A swaying reed; its stem segments bend in turn.
#[derive(Component, Debug, Clone, Copy)]
pub struct Reed {
    phase: f32,
    push: f32,
}

/// A sand runner wandering about its home spot.
#[derive(Component, Debug, Clone, Copy)]
pub struct Skitterer {
    phase: f32,
    z: f32,
    flee: f32,
    flee_left: f32,
    gait: f32,
}

/// A glider crossing the far sky with its flock.
#[derive(Component, Debug, Clone, Copy)]
pub struct Glider {
    phase: f32,
    pos: Vec2,
    scatter: Vec2,
    home_y: f32,
    z: f32,
}

/// A grazer walking slowly with its herd, lowering its head to graze.
#[derive(Component, Debug, Clone, Copy)]
pub struct Grazer {
    phase: f32,
    z: f32,
    flee: f32,
    flee_left: f32,
    gait: f32,
}

/// A small bird sitting in the grass, or flying off for `flight` seconds.
#[derive(Component, Debug, Clone, Copy)]
pub struct Bird {
    pub phase: f32,
    pub z: f32,
    pub flight: Option<f32>,
    pub velocity: Vec3,
}

/// How long a startled bird flies at least; it lands again, off screen to the
/// right, once it has also left the frame.
pub const BIRD_FLIGHT_SECS: f32 = 3.0;
const GRAZE_WALK: f32 = 0.6;
const GRAZER_FLEE_SPEED: f32 = 7.0;
const GRAZER_FLEE_SECS: f32 = 2.5;

/// The named moving parts of an ambient creature or plant, with rest poses.
#[derive(Component, Debug, Default, Clone)]
pub struct WildRig {
    stems: Vec<(Entity, Transform)>,
    parts: Vec<(Part, Entity, Transform)>,
}

/// Glider speed across the sky, and the width it wraps around in.
const GLIDER_SPEED: f32 = 5.5;
const GLIDER_WRAP: f32 = 150.0;
/// Sand runner speeds.
const WANDER_SPEED: f32 = 0.9;
const FLEE_SPEED: f32 = 8.0;
const FLEE_SECS: f32 = 1.3;

/// Places the ambient life once the terrain and models are available.
fn spawn_wildlife(
    mut commands: Commands,
    models: Res<ModelLibrary>,
    terrain: Res<TerrainProfile>,
    clock: Option<Res<LevelClock>>,
    existing: Query<(), Or<(With<Reed>, With<Skitterer>, With<Glider>)>>,
) {
    if !existing.is_empty() || !models.has(Wild::Reed.model()) {
        return;
    }
    let distance = clock.as_ref().map_or(0.0, |clock| clock.distance);
    for spec in wildlife_layout().into_iter().chain(savanna_wildlife_layout()) {
        let entity = spawn_model_with_fog(&mut commands, &models, spec.kind.model());
        let scale = Vec3::splat(spec.scale);
        match spec.kind {
            Wild::Reed | Wild::Skitterer => {
                let ground = terrain_height(&terrain, BiomeMap::empty(), spec.level_x, spec.z);
                let transform =
                    Transform::from_xyz(spec.level_x - distance, ground, spec.z).with_scale(scale);
                commands.entity(entity).insert((SceneryProp { level_x: spec.level_x, y_offset: 0.0 }, transform));
                if spec.kind == Wild::Reed {
                    commands.entity(entity).insert(Reed { phase: spec.phase, push: 0.0 });
                } else {
                    commands.entity(entity).insert(Skitterer {
                        phase: spec.phase,
                        z: spec.z,
                        flee: 1.0,
                        flee_left: 0.0,
                        gait: 0.0,
                    });
                }
            }
            Wild::Grazer | Wild::Bird => {
                let ground = terrain_height(&terrain, BiomeMap::empty(), spec.level_x, spec.z);
                let transform =
                    Transform::from_xyz(spec.level_x - distance, ground, spec.z).with_scale(scale);
                commands.entity(entity).insert((
                    SceneryProp { level_x: spec.level_x, y_offset: 0.0 },
                    PropBiome(Biome::Savanna),
                    transform,
                ));
                if spec.kind == Wild::Grazer {
                    commands.entity(entity).insert(Grazer {
                        phase: spec.phase,
                        z: spec.z,
                        flee: 0.0,
                        flee_left: 0.0,
                        gait: 0.0,
                    });
                } else {
                    commands.entity(entity).insert(Bird {
                        phase: spec.phase,
                        z: spec.z,
                        flight: None,
                        velocity: Vec3::ZERO,
                    });
                }
            }
            Wild::Glider => {
                let pos = Vec2::new(spec.level_x, spec.y);
                commands.entity(entity).insert((
                    Glider {
                        phase: spec.phase,
                        pos,
                        scatter: Vec2::ZERO,
                        home_y: spec.y,
                        z: spec.z,
                    },
                    Transform::from_translation(pos.extend(spec.z)).with_scale(scale),
                ));
            }
        }
    }
}

/// Collects the moving parts once a creature's or plant's scene is ready.
fn rig_wildlife(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    wild: Query<(), Or<(With<Reed>, With<Skitterer>, With<Glider>, With<Swaying>, With<Grazer>, With<Bird>)>>,
    children: Query<&Children>,
    named: Query<(&Name, &Transform)>,
) {
    if wild.get(ready.entity).is_err() {
        return;
    }
    let mut rig = WildRig::default();
    for entity in children.iter_descendants(ready.entity) {
        let Ok((name, transform)) = named.get(entity) else {
            continue;
        };
        if let Some(index) = name.as_str().strip_prefix("Stem_") {
            if index.parse::<u8>().is_ok() {
                rig.stems.push((entity, *transform));
            }
        } else if let Some(part) = crate::render::enemy_motion::part_for_name(name.as_str()) {
            rig.parts.push((part, entity, *transform));
        }
    }
    commands.entity(ready.entity).try_insert(rig);
}

/// Bends the reeds in the wind and away from a low ship.
fn sway_reeds(
    time: Res<Time>,
    storm: Option<Res<Storm>>,
    players: Query<&PlanePos, With<Player>>,
    mut reeds: Query<(&mut Reed, &Transform, &WildRig)>,
    mut parts: Query<&mut Transform, Without<Reed>>,
) {
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    let wind = storm.map_or(0.0, |storm| storm.wind);
    let ship = players.iter().next().map(|pos| pos.curr);
    for (mut reed, transform, rig) in &mut reeds {
        let target = ship.map_or(0.0, |ship| {
            reed_push(transform.translation.x, transform.translation.y, ship)
        });
        reed.push += (target - reed.push) * (1.0 - (-5.0 * dt).exp());
        let bend = reed_bend(t, reed.phase, wind) + reed.push;
        let per_joint = Quat::from_rotation_z(-bend / rig.stems.len().max(1) as f32);
        for (entity, rest) in &rig.stems {
            if let Ok(mut part) = parts.get_mut(*entity) {
                part.rotation = rest.rotation * per_joint;
            }
        }
    }
}

/// Rocks the savanna's tree crowns and ripples its grass, bending tufts
/// away from a low ship like the desert reeds.
fn sway_savanna(
    time: Res<Time>,
    storm: Option<Res<Storm>>,
    players: Query<&PlanePos, With<Player>>,
    mut swaying: Query<(&Swaying, &mut Transform, &Visibility, Option<&WildRig>, Option<&crate::veyra::frontier::Shape>)>,
    mut parts: Query<&mut Transform, Without<Swaying>>,
) {
    let t = time.elapsed_secs();
    let wind = storm.map_or(0.0, |storm| storm.wind).max(0.25);
    let ship = players.iter().next().map(|pos| pos.curr);
    for (sway, mut transform, visibility, rig, shape) in &mut swaying {
        if *visibility == Visibility::Hidden {
            continue;
        }
        let push = ship.map_or(0.0, |ship| reed_push(transform.translation.x, transform.translation.y, ship));
        // Procedural colonies are a single mesh rooted at the soil.
        if let Some(shape) = shape {
            let angle = if *shape == crate::veyra::frontier::Shape::Bloom {
                canopy_sway(t, sway.phase, wind)
            } else {
                blade_bend(t, sway.phase, 0, wind) + push
            };
            transform.rotation = Quat::from_rotation_z(-angle) * Quat::from_rotation_y(sway.yaw);
        }
        let Some(rig) = rig else { continue };
        for (part, entity, rest) in &rig.parts {
            let angle = match part {
                Part::Canopy => canopy_sway(t, sway.phase, wind),
                Part::Blade(index) => blade_bend(t, sway.phase, *index, wind) + push,
                _ => continue,
            };
            if let Ok(mut part) = parts.get_mut(*entity) {
                part.rotation = rest.rotation * Quat::from_rotation_z(-angle);
            }
        }
    }
}

/// Lets the sand runners wander, bolt from a low ship and walk on the dunes.
fn move_skitterers(
    time: Res<Time>,
    terrain: Option<Res<TerrainProfile>>,
    biome: Option<Res<BiomeMap>>,
    players: Query<&PlanePos, With<Player>>,
    mut critters: Query<(&mut Skitterer, &mut SceneryProp, &mut Transform, Option<&WildRig>)>,
    mut parts: Query<&mut Transform, Without<Skitterer>>,
) {
    let Some(terrain) = terrain else {
        return;
    };
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    let ship = players.iter().next().map(|pos| pos.curr);
    for (mut critter, mut prop, mut transform, rig) in &mut critters {
        if critter.flee_left <= 0.0
            && let Some(dir) =
                ship.and_then(|ship| flee_direction(transform.translation.x, transform.translation.y, ship))
        {
            critter.flee = dir;
            critter.flee_left = FLEE_SECS;
        }
        let speed = if critter.flee_left > 0.0 {
            critter.flee_left -= dt;
            FLEE_SPEED * critter.flee
        } else {
            WANDER_SPEED * (0.7 * t + critter.phase).sin()
        };
        prop.level_x += speed * dt;
        critter.gait += TAU * speed.abs() * dt / 0.5;
        transform.translation.y = terrain_height(&terrain, biome.as_deref().unwrap_or(BiomeMap::empty()), prop.level_x, critter.z);
        // Face the way it runs (the model's nose points along −x).
        transform.rotation = Quat::from_rotation_y(if speed > 0.0 { std::f32::consts::PI } else { 0.0 });
        let Some(rig) = rig else {
            continue;
        };
        for (part, entity, rest) in &rig.parts {
            if let (Part::Leg { side: Some(side), index }, Ok(mut leg)) = (part, parts.get_mut(*entity)) {
                leg.rotation = rest.rotation * Quat::from_rotation_z(leg_swing(critter.gait, *index, *side));
            }
        }
    }
}

/// The desert's glider flocks keep to the desert sky: they hide while the
/// ground under the camera (level x `camera_x`) is mostly savanna.
pub fn glider_visibility(biome: &BiomeMap, camera_x: f32) -> Visibility {
    crate::render::models::prop_visibility(biome, camera_x, crate::level::biome::Biome::Desert)
}

/// Walks the herds, lowers their heads to graze and sends them running from
/// nearby explosions.
fn move_grazers(
    time: Res<Time>,
    terrain: Option<Res<TerrainProfile>>,
    biome: Option<Res<BiomeMap>>,
    mut kills: MessageReader<EnemyKilled>,
    mut grazers: Query<(&mut Grazer, &mut SceneryProp, &mut Transform, Option<&WildRig>)>,
    mut parts: Query<&mut Transform, Without<Grazer>>,
) {
    let Some(terrain) = terrain else {
        return;
    };
    let biome = biome.as_deref().unwrap_or(BiomeMap::empty());
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    let blasts: Vec<Vec2> = kills.read().map(|kill| kill.pos).collect();
    for (mut grazer, mut prop, mut transform, rig) in &mut grazers {
        let here = transform.translation.truncate();
        for blast in &blasts {
            let dir = grazer_flee(here, project_to_depth(*blast, grazer.z));
            if dir != 0.0 {
                grazer.flee = dir;
                grazer.flee_left = GRAZER_FLEE_SECS;
            }
        }
        let speed = if grazer.flee_left > 0.0 {
            grazer.flee_left -= dt;
            GRAZER_FLEE_SPEED * grazer.flee * (grazer.flee_left / GRAZER_FLEE_SECS).clamp(0.2, 1.0)
        } else {
            -GRAZE_WALK * (0.6 + 0.4 * (0.2 * t + grazer.phase).sin().abs())
        };
        prop.level_x += speed * dt;
        grazer.gait += TAU * speed.abs() * dt / 1.6;
        transform.translation.y = terrain_height(&terrain, biome, prop.level_x, grazer.z);
        transform.rotation = Quat::from_rotation_y(if speed > 0.0 { std::f32::consts::PI } else { 0.0 });
        let Some(rig) = rig else {
            continue;
        };
        // Head down to graze for a while, up again; always up when running.
        let graze = if grazer.flee_left > 0.0 {
            0.0
        } else {
            ((0.25 * t + grazer.phase).sin() * 1.6).clamp(0.0, 1.0)
        };
        for (part, entity, rest) in &rig.parts {
            let Ok(mut node) = parts.get_mut(*entity) else {
                continue;
            };
            match part {
                Part::Neck => node.rotation = rest.rotation * Quat::from_rotation_z(0.95 * graze),
                Part::Head => node.rotation = rest.rotation * Quat::from_rotation_z(0.3 * graze),
                Part::Leg { side: Some(side), index } => {
                    node.rotation = rest.rotation * Quat::from_rotation_z(leg_swing(grazer.gait, *index, *side));
                }
                _ => {}
            }
        }
    }
}

/// Startles birds from the grass under a low ship, flies them off and lands
/// them again off screen to the right.
fn move_birds(
    time: Res<Time>,
    clock: Option<Res<LevelClock>>,
    terrain: Option<Res<TerrainProfile>>,
    biome: Option<Res<BiomeMap>>,
    players: Query<&PlanePos, With<Player>>,
    mut birds: Query<(&mut Bird, &mut SceneryProp, &mut Transform, Option<&WildRig>)>,
    mut parts: Query<&mut Transform, Without<Bird>>,
) {
    let Some(terrain) = terrain else {
        return;
    };
    let biome = biome.as_deref().unwrap_or(BiomeMap::empty());
    let distance = clock.as_ref().map_or(0.0, |clock| clock.distance);
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    let ship = players.iter().next().map(|pos| pos.curr);
    for (mut bird, mut prop, mut transform, rig) in &mut birds {
        let ground = terrain_height(&terrain, biome, prop.level_x, bird.z);
        match bird.flight {
            None => {
                transform.translation.y = ground;
                if ship.is_some_and(|ship| bird_takeoff(transform.translation.x, ground, ship)) {
                    let lean = (bird.phase * 3.1).sin();
                    bird.flight = Some(0.0);
                    bird.velocity = Vec3::new(-2.0 + lean, 6.0 + lean, -4.0);
                }
            }
            Some(age)
                if age >= BIRD_FLIGHT_SECS
                    && (bird_out_of_frame(transform.translation) || age > 4.0 * BIRD_FLIGHT_SECS) =>
            {
                // Land again beyond the right edge, where nobody sees it arrive.
                bird.flight = None;
                prop.level_x = distance + 45.0 + (bird.phase * 13.0).rem_euclid(30.0);
                transform.translation.x = prop.level_x - distance;
                transform.translation.y = terrain_height(&terrain, biome, prop.level_x, bird.z);
                transform.translation.z = bird.z;
            }
            Some(age) => {
                bird.flight = Some(age + dt);
                prop.level_x += bird.velocity.x * dt;
                transform.translation.y += bird.velocity.y * dt;
                transform.translation.z += bird.velocity.z * dt;
            }
        }
        let Some(rig) = rig else {
            continue;
        };
        let flap = if bird.flight.is_some() { 0.8 * (TAU * 7.0 * t + bird.phase).sin() } else { -0.6 };
        for (part, entity, rest) in &rig.parts {
            if let (Part::Wing(side), Ok(mut wing)) = (part, parts.get_mut(*entity)) {
                wing.rotation = rest.rotation * wing_rotation(*side, flap);
            }
        }
    }
}

/// Flies the glider flocks across the sky, scattering them from blasts.
#[allow(clippy::too_many_arguments)]
fn fly_gliders(
    time: Res<Time>,
    biome: Option<Res<BiomeMap>>,
    clock: Option<Res<LevelClock>>,
    settings: Option<Res<crate::render::graphics::GraphicsSettings>>,
    mut kills: MessageReader<EnemyKilled>,
    mut gliders: Query<(&mut Glider, &mut Transform, &mut Visibility, Option<&WildRig>)>,
    mut parts: Query<&mut Transform, Without<Glider>>,
) {
    let camera_x = clock.as_ref().map_or(0.0, |clock| clock.distance);
    // Visibility is decided off screen only: when a glider wraps back in on
    // the right, or when the map is replaced (a new run, on the title screen).
    let map_changed = biome.as_ref().is_some_and(|biome| biome.is_changed())
        || settings.as_ref().is_some_and(|settings| settings.is_changed());
    let replaced = settings.is_some_and(|settings| settings.style.is_modern());
    let biome = biome.as_deref().unwrap_or(BiomeMap::empty());
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    let blasts: Vec<Vec2> = kills.read().map(|kill| kill.pos).collect();
    for (mut glider, mut transform, mut visibility, rig) in &mut gliders {
        for blast in &blasts {
            let push = scatter_velocity(glider.pos, project_to_depth(*blast, glider.z));
            glider.scatter += push;
        }
        glider.scatter *= (-1.2 * dt).exp();
        let drift = Vec2::new(-GLIDER_SPEED, 0.35 * (0.8 * t + glider.phase).cos());
        let step = (drift + glider.scatter) * dt;
        glider.pos += step;
        glider.pos.y = settle_toward(glider.pos.y, glider.home_y, dt);
        let wrapped = glider.pos.x < -GLIDER_WRAP / 2.0;
        if wrapped {
            glider.pos.x += GLIDER_WRAP;
        }
        if wrapped || map_changed || replaced {
            let shown = if replaced { Visibility::Hidden } else { glider_visibility(biome, camera_x + glider.pos.x) };
            if *visibility != shown {
                *visibility = shown;
            }
        }
        transform.translation.x = glider.pos.x;
        transform.translation.y = glider.pos.y;
        let Some(rig) = rig else {
            continue;
        };
        let flap = 0.5 * (TAU * 2.2 * t + glider.phase).sin() + 0.25 * glider.scatter.length().min(1.0);
        for (part, entity, rest) in &rig.parts {
            if let (Part::Wing(side), Ok(mut wing)) = (part, parts.get_mut(*entity)) {
                wing.rotation = rest.rotation * wing_rotation(*side, flap);
            }
        }
    }
}

/// Wires up the ambient wildlife.
pub struct WildlifePlugin;

impl Plugin for WildlifePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(rig_wildlife).add_systems(
            Update,
            (
                spawn_wildlife
                    .run_if(resource_exists::<TerrainProfile>)
                    .run_if(resource_exists::<ModelLibrary>),
                sway_reeds,
                sway_savanna,
                move_grazers,
                move_birds,
                move_skitterers,
                fly_gliders,
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn grazers_flee_from_near_blasts_only() {
        assert_eq!(grazer_flee(Vec2::new(10.0, -4.0), Vec2::new(0.0, -4.0)), 1.0);
        assert_eq!(grazer_flee(Vec2::new(-10.0, -4.0), Vec2::new(0.0, -4.0)), -1.0);
        assert_eq!(grazer_flee(Vec2::new(25.0, -4.0), Vec2::new(0.0, -4.0)), 0.0);
    }

    #[test]
    fn grazers_stay_in_their_depth_band() {
        let herd: Vec<_> = savanna_wildlife_layout().into_iter().filter(|s| s.kind == Wild::Grazer).collect();
        assert!((20..=35).contains(&herd.len()), "{} grazers", herd.len());
        assert!(herd.iter().all(|s| (-42.0..=-14.0).contains(&s.z)));
    }

    #[test]
    fn birds_take_off_from_a_low_close_ship() {
        assert!(bird_takeoff(2.0, -5.0, Vec2::new(4.0, -2.0)));
        assert!(!bird_takeoff(2.0, -5.0, Vec2::new(4.0, 3.0)), "ship too high");
        assert!(!bird_takeoff(2.0, -5.0, Vec2::new(12.0, -2.0)), "ship too far");
    }

    #[test]
    fn birds_return_off_screen() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(LevelClock { distance: 100.0, prev_distance: 100.0, ..default() })
            .insert_resource(TerrainProfile::from_def(&crate::level::data::TerrainDef {
                ground: vec![(0.0, -5.0)],
                ceiling: vec![],
            }))
            .add_systems(Update, move_birds);
        let bird = app
            .world_mut()
            .spawn((
                Bird { phase: 0.0, z: -4.0, flight: Some(BIRD_FLIGHT_SECS + 0.1), velocity: Vec3::ZERO },
                SceneryProp { level_x: 120.0, y_offset: 0.0 },
                Transform::from_xyz(20.0, 20.0, -4.0),
            ))
            .id();
        app.update();
        let b = app.world().get::<Bird>(bird).unwrap();
        assert!(b.flight.is_none(), "landed again");
        let x = app.world().get::<SceneryProp>(bird).unwrap().level_x;
        assert!(x > 100.0 + 40.0, "relocated off screen right, got {x}");
        let t = app.world().get::<Transform>(bird).unwrap();
        assert!((t.translation.y - -5.0).abs() < 0.5 && t.translation.z == -4.0, "{t:?}");
        assert!((t.translation.x - (x - 100.0)).abs() < 1e-4, "screen x follows the new spot at once");
    }

    #[test]
    fn birds_keep_flying_while_still_in_frame() {
        assert!(!bird_out_of_frame(Vec3::new(10.0, 8.0, -18.0)), "top of the frame, still visible");
        assert!(bird_out_of_frame(Vec3::new(10.0, 16.0, -18.0)));
        assert!(bird_out_of_frame(Vec3::new(-40.0, 2.0, -18.0)));
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(LevelClock { distance: 100.0, prev_distance: 100.0, ..default() })
            .insert_resource(TerrainProfile::from_def(&crate::level::data::TerrainDef {
                ground: vec![(0.0, -5.0)],
                ceiling: vec![],
            }))
            .add_systems(Update, move_birds);
        let bird = app
            .world_mut()
            .spawn((
                Bird { phase: 0.0, z: -4.0, flight: Some(BIRD_FLIGHT_SECS + 0.1), velocity: Vec3::new(0.0, 6.0, -4.0) },
                SceneryProp { level_x: 110.0, y_offset: 0.0 },
                Transform::from_xyz(10.0, 8.0, -18.0),
            ))
            .id();
        app.update();
        assert!(app.world().get::<Bird>(bird).unwrap().flight.is_some(), "no landing in plain sight");
    }

    #[test]
    fn gliders_change_visibility_only_off_screen() {
        use crate::level::biome::{Biome, BiomeMap};
        let mut map = BiomeMap::default();
        map.push(1000.0, Biome::Savanna);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<EnemyKilled>()
            .insert_resource(map)
            .insert_resource(LevelClock { distance: 1300.0, prev_distance: 1300.0, ..default() })
            .add_systems(Update, fly_gliders);
        let glider = app
            .world_mut()
            .spawn((
                Glider { phase: 0.0, pos: Vec2::new(0.0, 7.0), scatter: Vec2::ZERO, home_y: 7.0, z: -30.0 },
                Transform::default(),
                Visibility::Inherited,
            ))
            .id();
        app.update();
        app.world_mut().entity_mut(glider).insert(Visibility::Inherited);
        app.update();
        assert_eq!(app.world().get::<Visibility>(glider), Some(&Visibility::Inherited), "no blink on screen");
        app.world_mut().get_mut::<Glider>(glider).unwrap().pos.x = -GLIDER_WRAP / 2.0 - 0.1;
        app.update();
        assert_eq!(app.world().get::<Visibility>(glider), Some(&Visibility::Hidden), "hidden once it wraps in off screen");
    }

    #[test]
    fn canopy_sway_is_small_and_grows_with_wind() {
        let peak = |wind: f32| (0..400).map(|i| canopy_sway(i as f32 * 0.05, 0.3, wind).abs()).fold(0.0_f32, f32::max);
        assert!(peak(0.0) <= 0.06 + 1e-6, "{}", peak(0.0));
        assert!(peak(1.0) <= 0.12 + 1e-6, "{}", peak(1.0));
        assert!(peak(1.0) > peak(0.0));
    }

    #[test]
    fn blades_do_not_move_in_lockstep() {
        assert!((blade_bend(1.3, 0.0, 0, 0.2) - blade_bend(1.3, 0.0, 3, 0.2)).abs() > 1e-3);
    }

    #[test]
    fn desert_gliders_hide_over_savanna() {
        use crate::level::biome::{Biome, BiomeMap};
        let mut map = BiomeMap::default();
        map.push(1000.0, Biome::Savanna);
        assert_eq!(glider_visibility(&map, 900.0), Visibility::Inherited);
        assert_eq!(glider_visibility(&map, 1200.0), Visibility::Hidden);
        assert_eq!(glider_visibility(BiomeMap::empty(), 1200.0), Visibility::Inherited);
    }

    use super::*;

    #[test]
    fn layout_is_deterministic_and_stays_off_the_playfield() {
        let a = wildlife_layout();
        let b = wildlife_layout();
        assert_eq!(a.len(), b.len());
        let reeds = a.iter().filter(|s| s.kind == Wild::Reed).count();
        let critters = a.iter().filter(|s| s.kind == Wild::Skitterer).count();
        let gliders = a.iter().filter(|s| s.kind == Wild::Glider).count();
        assert!(reeds >= 40 && critters >= 8 && gliders >= 10, "{reeds} {critters} {gliders}");
        for (x, y) in a.iter().zip(&b) {
            assert_eq!((x.level_x, x.z), (y.level_x, y.z));
            match x.kind {
                Wild::Reed => assert!(x.z <= -2.0, "reed at z {}", x.z),
                Wild::Skitterer => assert!(x.z <= -1.2, "critter at z {}", x.z),
                Wild::Glider => assert!(x.z <= -20.0 && x.y >= 5.0, "glider {x:?}"),
                Wild::Grazer | Wild::Bird => panic!("savanna life in the desert layout: {x:?}"),
            }
        }
    }

    #[test]
    fn flocks_fly_above_the_playfield_on_screen() {
        for spec in wildlife_layout().into_iter().filter(|s| s.kind == Wild::Glider) {
            let on_screen = spec.y * CAMERA_DISTANCE / (CAMERA_DISTANCE - spec.z);
            assert!((6.8..=8.8).contains(&on_screen), "glider at y {} z {} shows at {on_screen}", spec.y, spec.z);
        }
    }

    #[test]
    fn blasts_are_projected_to_the_glider_depth() {
        let far = project_to_depth(Vec2::new(0.0, 4.0), -CAMERA_DISTANCE);
        assert!((far - Vec2::new(0.0, 8.0)).length() < 1e-4, "{far}");
        assert_eq!(project_to_depth(Vec2::new(3.0, 1.0), 0.0), Vec2::new(3.0, 1.0));
    }

    #[test]
    fn scattered_gliders_return_to_their_flock() {
        let home = 15.0;
        let mut y: f32 = home + 6.0;
        for _ in 0..600 {
            y = settle_toward(y, home, 1.0 / 60.0);
        }
        assert!((y - home).abs() < 0.3, "still at {y}");
    }

    #[test]
    fn reed_bulbs_do_not_look_like_graze_pickups() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/models/alien_reed.glb");
        let bytes = std::fs::read(path).unwrap();
        let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + len]).unwrap();
        for material in json["materials"].as_array().unwrap() {
            let Some(e) = material["emissiveFactor"].as_array() else {
                continue;
            };
            let (r, b) = (e[0].as_f64().unwrap(), e[2].as_f64().unwrap());
            if r + b > 0.0 {
                assert!(r > b, "{} glows cyan like a Graze pickup: {e:?}", material["name"]);
            }
        }
    }

    #[test]
    fn reeds_sway_more_in_the_wind() {
        let peak = |wind: f32| (0..400).map(|i| reed_bend(i as f32 * 0.03, 0.7, wind).abs()).fold(0.0, f32::max);
        assert!(peak(1.0) > 2.0 * peak(0.0), "calm {} windy {}", peak(0.0), peak(1.0));
        assert!(peak(1.0) < 0.6, "even a storm keeps the bend modest");
    }

    #[test]
    fn reeds_lean_away_from_a_close_ship() {
        let ground = -6.0;
        assert!(reed_push(0.0, ground, Vec2::new(-2.0, ground + 1.0)) > 0.0);
        assert!(reed_push(0.0, ground, Vec2::new(2.0, ground + 1.0)) < 0.0);
        assert_eq!(reed_push(0.0, ground, Vec2::new(-9.0, ground + 1.0)), 0.0);
        assert_eq!(reed_push(0.0, ground, Vec2::new(-1.0, ground + 6.0)), 0.0);
    }

    #[test]
    fn critters_flee_from_a_low_ship() {
        let ground = -6.0;
        assert_eq!(flee_direction(0.0, ground, Vec2::new(-2.0, ground + 1.5)), Some(1.0));
        assert_eq!(flee_direction(0.0, ground, Vec2::new(3.0, ground + 1.5)), Some(-1.0));
        assert_eq!(flee_direction(0.0, ground, Vec2::new(-12.0, ground + 1.5)), None);
        assert_eq!(flee_direction(0.0, ground, Vec2::new(-1.0, ground + 6.0)), None);
    }

    #[test]
    fn gliders_scatter_away_from_blasts() {
        let v = scatter_velocity(Vec2::new(0.0, 10.0), Vec2::new(-3.0, 8.0));
        assert!(v.x > 0.0 && v.y > 0.0, "{v}");
        assert_eq!(scatter_velocity(Vec2::new(0.0, 10.0), Vec2::new(-40.0, 8.0)), Vec2::ZERO);
    }
    fn glb_node_names(name: &str) -> Vec<String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/models")
            .join(format!("{name}.glb"));
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + len]).unwrap();
        json["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|node| node["name"].as_str().map(str::to_owned))
            .collect()
    }

    #[test]
    fn alien_models_have_named_parts() {
        let expected: [(&str, &[&str]); 5] = [
            ("alien_reed", &["Body", "Stem_0", "Stem_1", "Stem_2", "Stem_3", "Bulb_Glow"]),
            ("alien_glider", &["Body", "Wing_L", "Wing_R"]),
            (
                "alien_skitterer",
                &["Body", "Leg_L0", "Leg_L1", "Leg_L2", "Leg_R0", "Leg_R1", "Leg_R2"],
            ),
            (
                "spore_pod",
                &["Body", "Core_Glow", "Petal_0", "Petal_1", "Petal_2", "Petal_3", "Petal_4"],
            ),
            ("stinger_glider", &["Body", "Wing_L", "Wing_R", "Tail"]),
        ];
        for (model, parts) in expected {
            let names = glb_node_names(model);
            for part in parts {
                assert!(names.iter().any(|n| n == part), "{model} lacks {part}: {names:?}");
            }
        }
    }
}

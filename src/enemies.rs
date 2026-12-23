//! Data-driven enemies: movement paths, firing patterns and spawning.
//!
//! An enemy is fully described by an [`EnemyDef`] (loaded from a level file in
//! Task 5). Because there is no level registry yet, the behaviour data is
//! copied onto the entity in an [`EnemyBehaviour`] component at spawn time.

use std::collections::HashMap;
use std::f32::consts::TAU;

use bevy::prelude::*;
use bevy::time::Fixed;
use serde::Deserialize;

use crate::combat::patterns::{self, Pattern};
use crate::combat::{
    BulletAssets, BulletKind, BulletSpawn, CaptiveKind, DropKind, EnemyKilled, Health, Homing, Hostile,
    ScoreValue, spawn_bullet,
};
use crate::enemy_ai::{Leash, steer::keep_in_field};
use crate::core::{Collider, Depth, GameSet, InPlane, PLAY_HALF_H, PLAY_HALF_W, PlanePos};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::{LevelClock, PendingSpawns};
use crate::mechanics::powerups::PowerupKind;
use crate::mechanics::wingmen::WingmanKind;
use crate::player::Player;
use crate::render::materials::GameplayMaterials;
use crate::render::enemy_motion::{BodyMotion, EnemyModel, PartMotion};
use crate::render::ground_dust::{DustMode, KicksUpDust};
use crate::render::models::{ModelLibrary, spawn_model};

/// An enemy counts as being in the gameplay plane when its depth is closer
/// than this to z = 0.
pub const IN_PLANE_DEPTH: f32 = 0.05;

/// How an enemy moves over time.
#[derive(Deserialize, Clone, Debug)]
pub enum PathDef {
    /// Constant velocity from the spawn point.
    Straight { vel: Vec2 },
    /// Constant velocity plus a vertical sine wobble.
    Sine { vel: Vec2, amp: f32, freq: f32 },
    /// A weaving pass with independent horizontal and vertical excursions.
    Weave { vel: Vec2, amplitude: Vec2, frequency: f32 },
    /// Descends from `start_z` into the plane over `arrive_secs`, then follows
    /// `then` (x and y stay at the spawn point while descending).
    FromDepth {
        start_z: f32,
        arrive_secs: f32,
        then: Box<PathDef>,
    },
    /// Follows the terrain, moving left at `speed`.
    Ground { speed: f32 },
    /// Dive between missile salvos. Only surfaced boats enter the play plane.
    Submerge { speed: f32 },
    /// Flies in at `vel` until it reaches screen x `stop_x`, hovers there
    /// for `hold` seconds with a gentle bob, then leaves at `leave`.
    Hold {
        vel: Vec2,
        stop_x: f32,
        hold: f32,
        leave: Vec2,
    },
    /// Constant velocity plus a full loop-the-loop of `radius` every
    /// `period` seconds.
    Loop { vel: Vec2, radius: f32, period: f32 },
    /// Constant velocity plus a sharp triangle-wave zigzag of `amp`, one full
    /// zig and zag every `period` seconds.
    Zigzag { vel: Vec2, amp: f32, period: f32 },
    /// Dives `drop` below the spawn height and climbs back over `secs`, a
    /// swooping arc, then flies on at `vel`.
    Arc { vel: Vec2, drop: f32, secs: f32 },
    /// A quadratic curve from the spawn through control point `via` to `to`
    /// (both relative to the spawn) over `secs`, then straight on along the
    /// curve's last direction. A stooping vulture flies one.
    Curve { via: Vec2, to: Vec2, secs: f32 },
}

/// Point and velocity on a [`PathDef::Curve`] `t` seconds in, relative to
/// its start.
pub fn curve_point(via: Vec2, to: Vec2, secs: f32, t: f32) -> Vec2 {
    let secs = secs.max(1e-3);
    let u = t / secs;
    if u <= 1.0 {
        2.0 * (1.0 - u) * u * via + u * u * to
    } else {
        to + 2.0 * (to - via) / secs * (t - secs)
    }
}

/// A triangle wave in -1..1 with period 1, starting at 0 and rising.
pub fn triangle_wave(u: f32) -> f32 {
    let p = (u + 0.25).rem_euclid(1.0);
    1.0 - 4.0 * (p - 0.5).abs()
}

/// Vertical bob of a hovering [`PathDef::Hold`] enemy.
pub const HOLD_BOB: f32 = 0.25;

/// Seconds a [`PathDef::Hold`] path takes to reach its stop from `spawn`.
pub fn hold_arrival(vel: Vec2, stop_x: f32, spawn: Vec2) -> f32 {
    if vel.x.abs() < 1e-4 {
        return 0.0;
    }
    ((stop_x - spawn.x) / vel.x).max(0.0)
}

/// Position and depth of an enemy `t` seconds after spawning at `spawn`.
pub fn path_pos(path: &PathDef, spawn: Vec2, t: f32) -> (Vec2, f32) {
    match path {
        PathDef::Straight { vel } => (spawn + *vel * t, 0.0),
        PathDef::Sine { vel, amp, freq } => {
            let wobble = Vec2::Y * *amp * (TAU * *freq * t).sin();
            (spawn + *vel * t + wobble, 0.0)
        }
        PathDef::Weave { vel, amplitude, frequency } => {
            let phase = TAU * frequency * t;
            let offset = *amplitude * Vec2::new((phase * 2.0).sin(), phase.sin());
            (spawn + *vel * t + offset, 0.0)
        }
        PathDef::FromDepth {
            start_z,
            arrive_secs,
            then,
        } => {
            if *arrive_secs <= 0.0 || t >= *arrive_secs {
                // Arrived: follow the follow-up path with the remaining time.
                path_pos(then, spawn, (t - *arrive_secs).max(0.0))
            } else {
                // Ease out cubic from the starting depth down to the plane.
                let p = t / *arrive_secs;
                let ease = 1.0 - (1.0 - p).powi(3);
                (spawn, *start_z * (1.0 - ease))
            }
        }
        PathDef::Submerge { speed } => {
            let cycle = t.rem_euclid(3.9);
            let dive = ((cycle - 2.).abs() - 1.06).clamp(0., 0.82) / 0.82;
            (spawn - Vec2::X * (*speed * t), -2. * dive)
        }
        PathDef::Ground { speed } => (spawn + Vec2::new(-*speed, 0.0) * t, 0.0),
        PathDef::Loop { vel, radius, period } => {
            let a = TAU * t / period.max(1e-3);
            let offset = Vec2::new(-a.sin(), 1.0 - a.cos()) * *radius;
            (spawn + *vel * t + offset, 0.0)
        }
        PathDef::Zigzag { vel, amp, period } => {
            let offset = Vec2::Y * *amp * triangle_wave(t / period.max(1e-3));
            (spawn + *vel * t + offset, 0.0)
        }
        PathDef::Arc { vel, drop, secs } => {
            let u = (t / secs.max(1e-3)).min(1.0);
            let offset = Vec2::Y * -*drop * (std::f32::consts::PI * u).sin();
            (spawn + *vel * t + offset, 0.0)
        }
        PathDef::Curve { via, to, secs } => (spawn + curve_point(*via, *to, *secs, t), 0.0),
        PathDef::Hold {
            vel,
            stop_x,
            hold,
            leave,
        } => {
            let arrive = hold_arrival(*vel, *stop_x, spawn);
            if t <= arrive {
                return (spawn + *vel * t, 0.0);
            }
            let parked = spawn + *vel * arrive;
            let held = (t - arrive).min(*hold);
            // The bob starts and ends at zero so the path stays continuous.
            let bob = Vec2::Y * HOLD_BOB * (TAU * held / hold.max(1e-3)).sin();
            if t <= arrive + hold {
                (parked + bob, 0.0)
            } else {
                (parked + *leave * (t - arrive - hold), 0.0)
            }
        }
    }
}

/// When and how an enemy shoots.
#[derive(Deserialize, Clone, Debug)]
pub struct FireDef {
    pub pattern: Pattern,
    pub interval: f32,
    pub start_delay: f32,
    /// Projectile flavour. Defaults to [`BulletKind::Orb`] so level files that
    /// predate projectile kinds keep parsing unchanged.
    #[serde(default = "default_bullet_kind")]
    pub bullet: BulletKind,
    /// Turns every shot into a mine that bursts into `burst` after a delay.
    #[serde(default)]
    pub fuse: Option<crate::tactics::FuseDef>,
}

/// Serde default for [`FireDef::bullet`].
fn default_bullet_kind() -> BulletKind {
    BulletKind::Orb
}

/// Everything needed to spawn one kind of enemy.
#[derive(Deserialize, Clone, Debug)]
pub struct EnemyDef {
    pub hp: i32,
    pub radius: f32,
    pub score: u32,
    pub path: PathDef,
    pub fire: Option<FireDef>,
    pub drop: Option<PowerupKind>,
    pub model: String,
    pub captive: Option<WingmanKind>,
    /// Ground beasts that leap up at a low player and ram it.
    #[serde(default)]
    pub leap: Option<LeapDef>,
    /// Stops, shudders and then dashes straight at the player.
    #[serde(default)]
    pub dash: Option<crate::tactics::DashDef>,
    /// Bursts into smaller enemies when killed.
    #[serde(default)]
    pub split: Option<crate::tactics::SplitDef>,
    /// Scale of the model (not the collider).
    #[serde(default = "default_model_scale")]
    pub scale: f32,
    /// Livery: recolours the model so variants of one model read apart.
    #[serde(default)]
    pub tint: Option<TintDef>,
    /// Chases the player as part of a locust swarm and stings on contact.
    #[serde(default)]
    pub locust: Option<crate::hunters::LocustDef>,
    /// Circles, then stoops down through the player and climbs away.
    #[serde(default)]
    pub stoop: Option<crate::hunters::StoopDef>,
    /// Hides in the grass, rises, aims a sight line and fires one shot.
    #[serde(default)]
    pub snipe: Option<crate::hunters::SnipeDef>,
}

/// A livery for an enemy model: base colour multiplier and added glow, both
/// linear RGB.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct TintDef {
    pub color: [f32; 3],
    #[serde(default)]
    pub glow: [f32; 3],
}

impl TintDef {
    pub fn model_tint(&self) -> crate::render::models::ModelTint {
        let [r, g, b] = self.color;
        let [gr, gg, gb] = self.glow;
        crate::render::models::ModelTint {
            color: LinearRgba::rgb(r, g, b),
            glow: LinearRgba::rgb(gr, gg, gb),
        }
    }
}

/// Serde default for [`EnemyDef::scale`].
fn default_model_scale() -> f32 {
    1.0
}

/// How a ground beast leaps: it leaps when the player is within `reach`
/// horizontally and lower than `height + 1` above the ground, rising
/// `height` over `secs`, then rests `cooldown` seconds.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct LeapDef {
    pub reach: f32,
    pub height: f32,
    pub secs: f32,
    pub cooldown: f32,
}

/// The crouch before a leap leaves the ground, so it can be read coming.
pub const LEAP_WINDUP: f32 = 0.25;

/// A beast's leap state. `since` is the time into the current leap.
#[derive(Component, Debug, Clone, Copy)]
pub struct Leaper {
    pub def: LeapDef,
    pub since: Option<f32>,
    pub cooldown: f32,
    /// This leap has already rammed the player.
    pub hit: bool,
    /// Leaps on its own, player or not.
    pub wild: bool,
}

/// Appears in the middle of the picture instead of coming in over its edge.
#[derive(Component, Debug, Clone, Copy)]
pub struct PopsUp;

/// An enemy whose body hurts the player while it is leaping.
#[derive(Component, Debug, Clone, Copy)]
pub struct Rams;

/// Height above the ground `since` seconds into a leap.
pub fn leap_offset(def: &LeapDef, since: f32) -> f32 {
    let u = (since - LEAP_WINDUP) / def.secs.max(1e-3);
    if !(0.0..1.0).contains(&u) {
        return 0.0;
    }
    def.height * 4.0 * u * (1.0 - u)
}

/// Whether a player at `player` is low and close enough to be leapt at.
pub fn wants_to_leap(beast: Vec2, player: Vec2, ground_y: f32, def: &LeapDef) -> bool {
    (player.x - beast.x).abs() <= def.reach && player.y - ground_y <= def.height + 1.0
}

/// A cheap repeatable 0..1 value, so wild beasts don't leap in unison.
fn unit_hash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65_535.0
}

/// Starts, plays and ends leaps. Runs after the path has put the beast on
/// the ground, so the arc is added on top of the terrain height. A beast
/// whose flock has scattered leaps wildly.
pub(crate) fn leap_beasts(
    time: Res<Time<Fixed>>,
    players: Query<&PlanePos, (With<Player>, Without<Enemy>)>,
    mut beasts: Query<(Entity, &mut Leaper, &mut PlanePos, &Collider, Has<crate::flock::Scattered>), With<Enemy>>,
) {
    let dt = time.delta_secs();
    let player = players.iter().next().map(|pos| pos.curr);
    for (entity, mut leaper, mut pos, collider, scattered) in &mut beasts {
        let ground_y = pos.curr.y - collider.radius;
        let wild = leaper.wild || scattered;
        match leaper.since {
            None => {
                leaper.cooldown = (leaper.cooldown - dt).max(0.0);
                let triggered = wild
                    || player.is_some_and(|player| wants_to_leap(pos.curr, player, ground_y, &leaper.def));
                if leaper.cooldown <= 0.0 && triggered {
                    leaper.since = Some(0.0);
                    leaper.hit = false;
                }
            }
            Some(since) => {
                let since = since + dt;
                if since >= LEAP_WINDUP + leaper.def.secs {
                    leaper.since = None;
                    leaper.hit = false;
                    let scale = if wild {
                        0.8 + 0.5 * unit_hash(entity.index_u32(), (since * 1000.0) as u32)
                    } else {
                        1.0
                    };
                    leaper.cooldown = leaper.def.cooldown * scale;
                } else {
                    leaper.since = Some(since);
                    pos.curr.y += leap_offset(&leaper.def, since);
                }
            }
        }
    }
}

/// A live enemy.
#[derive(Component, Debug)]
pub struct Enemy {
    /// Key of the definition this enemy was spawned from.
    pub def_id: String,
    /// Seconds since spawning.
    pub age: f32,
    /// Spawn position, the anchor for the path.
    pub spawn: Vec2,
    /// How many shots have been fired, also the spiral shot index.
    pub shots: u32,
    /// Age at which the next shot is due; `None` until the first shot, which
    /// is due at the fire definition's `start_delay`.
    pub next_fire: Option<f32>,
}

/// The behaviour copied from the [`EnemyDef`] onto the entity.
///
/// TODO(Task 5): replace with a lookup into the level's enemy registry.
#[derive(Component, Debug, Clone)]
pub struct EnemyBehaviour {
    pub path: PathDef,
    pub fire: Option<FireDef>,
    /// glb model name from the enemy definition, used for the visual child.
    pub model: String,
    /// Scale of the visual model.
    pub scale: f32,
    /// Livery of the visual model.
    pub tint: Option<TintDef>,
}

impl EnemyBehaviour {
    /// Several enemy definitions share a creature model (e.g. locusts and flyers).
    pub fn is_organic(&self) -> bool {
        crate::veyra::frontier::NAMES.contains(&self.model.as_str()) || matches!(
            self.model.as_str(),
            "flock_flyer" | "flock_matriarch" | "herd_runner" | "herd_bull"
                | "stinger_glider" | "spore_pod" | "herd_leader" | "war_elephant"
        )
    }
}

/// Marks an enemy as a member of a timeline swarm wave.
///
/// The id is allocated per `EventKind::Spawn` event by [`SwarmRegistry`]. A
/// swarm only drops its reward once every member has been killed; members that
/// simply fly offscreen do not complete it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwarmMember(pub u32);

/// Progress of one swarm wave.
#[derive(Debug, Clone, Copy)]
pub struct SwarmState {
    /// Members still alive (killed ones decrement this).
    pub remaining: u32,
    /// Powerup awarded when the whole wave is cleared.
    pub reward: Option<PowerupKind>,
}

/// The swarm waves spawned by timeline events.
///
/// Filled when a `Spawn` event is enqueued, decremented on every kill by
/// [`crate::mechanics::powerups`] and pruned by [`prune_stale_swarms`] when a
/// wave can no longer be completed (all members gone without kills).
#[derive(Resource, Debug, Default)]
pub struct SwarmRegistry {
    /// Id handed to the next registered wave.
    pub next_id: u32,
    /// Live waves keyed by [`SwarmMember`] id.
    pub waves: HashMap<u32, SwarmState>,
}

impl SwarmRegistry {
    /// Registers a wave of `count` members and returns its id.
    pub fn register(&mut self, count: u32, reward: Option<PowerupKind>) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.waves.insert(id, SwarmState { remaining: count, reward });
        id
    }

    /// Drops every wave and restarts id allocation.
    pub fn clear(&mut self) {
        self.waves.clear();
        self.next_id = 0;
    }
}

/// Shared placeholder visuals for enemies.
///
/// Mirrors [`BulletAssets`]: the default holds empty handles so headless test
/// apps need no asset resources. Task 12 replaces the placeholder with real
/// models.
#[derive(Resource, Debug, Clone, Default)]
pub struct EnemyAssets {
    /// Unit cube, scaled to the enemy radius.
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

/// Spawns an enemy from `def` at `at` with all gameplay components.
pub fn spawn_enemy(commands: &mut Commands, id: &str, def: &EnemyDef, at: Vec2) -> Entity {
    let (_, z) = path_pos(&def.path, at, 0.0);

    let mut entity = commands.spawn((
        Enemy {
            def_id: id.to_string(),
            age: 0.0,
            spawn: at,
            shots: 0,
            next_fire: None,
        },
        EnemyBehaviour {
            path: def.path.clone(),
            fire: def.fire.clone(),
            model: def.model.clone(),
            scale: def.scale,
            tint: def.tint,
        },
        Hostile,
        Health {
            hp: def.hp,
            max: def.hp,
        },
        Collider { radius: def.radius },
        PlanePos::new(at),
        Depth(z),
        ScoreValue(def.score),
        DropKind(def.drop),
        CaptiveKind(def.captive),
        Transform::from_xyz(at.x, at.y, z),
        Visibility::Inherited,
    ));

    if z.abs() < IN_PLANE_DEPTH {
        entity.insert(InPlane);
    }
    if def.model == "serpent" {
        entity.insert(crate::veyra::ocean::Spine([at; 13]));
    }
    let dust = if matches!(def.path, PathDef::Ground { .. }) {
        DustMode::Trail
    } else {
        DustMode::Hover
    };
    entity.insert(KicksUpDust::new(dust));
    if let Some(dash) = def.dash {
        entity.insert(crate::tactics::Dasher::new(dash));
    }
    if let Some(split) = &def.split {
        entity.insert(crate::tactics::SplitsInto(split.clone()));
    }
    crate::hunters::insert_hunter(&mut entity, def);
    if let Some(leap) = def.leap {
        entity.insert((
            Leaper {
                def: leap,
                since: None,
                cooldown: 0.0,
                hit: false,
                wild: false,
            },
            Rams,
        ));
    }

    entity.id()
}

/// Creates the shared placeholder enemy mesh and material.
fn setup_enemy_assets(
    mut commands: Commands,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_mut()) else {
        return;
    };

    commands.insert_resource(EnemyAssets {
        mesh: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.16, 0.12),
            emissive: LinearRgba::rgb(0.6, 0.08, 0.05),
            metallic: 0.6,
            perceptual_roughness: 0.4,
            fog_enabled: false,
            ..default()
        }),
    });
}

/// Yaw applied to an enemy glb model. The models were authored nose-first
/// along −X (see `art/previews/enemy_drone_side.png`), which is also the
/// direction enemies travel, so no rotation is needed.
pub const ENEMY_MODEL_YAW: f32 = 0.0;

/// Local transform of an enemy's glb model child.
///
/// Enemies travel towards the player (to the left) and the glb noses already
/// point along −X, so the model keeps its authored orientation.
pub fn enemy_model_transform() -> Transform {
    Transform::from_rotation(Quat::from_rotation_y(ENEMY_MODEL_YAW))
}

/// Attaches the glb model (or the shared cube fallback) to newly spawned
/// enemies.
///
/// The enemy root stays unscaled so glb models keep their native dimensions;
/// the collision radius lives on [`Collider`] as before. Models are spawned as
/// children so the root remains the single gameplay/interpolation entity.
fn attach_enemy_visuals(
    mut commands: Commands,
    assets: Res<EnemyAssets>,
    models: Option<Res<ModelLibrary>>,
    materials: Option<Res<GameplayMaterials>>,
    defenders: Option<Res<crate::veyra::DefenderModels>>,
    enemies: Query<(Entity, &EnemyBehaviour, &Collider), Added<Enemy>>,
) {
    for (entity, behaviour, collider) in &enemies {
        if let Some(bank) = defenders.as_deref()
            && bank.attach(&mut commands, entity, &behaviour.model, collider.radius)
        {
            continue;
        }
        if let Some(lib) = models.as_deref().filter(|lib| lib.has(&behaviour.model)) {
            let model = spawn_model(&mut commands, lib, &behaviour.model);
            commands
                .entity(model)
                .insert((
                    enemy_model_transform().with_scale(Vec3::splat(behaviour.scale)),
                    EnemyModel,
                ));
            if let Some(tint) = behaviour.tint {
                commands.entity(model).insert(tint.model_tint());
            }
            commands.entity(entity).insert((
                BodyMotion::new(model, entity.index_u32()),
                PartMotion::new(entity.index_u32()),
            ));
            commands.entity(entity).add_child(model);
            continue;
        }

        if assets.mesh == Handle::default() {
            continue;
        }

        let material = materials
            .as_ref()
            .map_or_else(|| assets.material.clone(), |materials| materials.enemy.clone());
        let cube = commands
            .spawn((
                Mesh3d(assets.mesh.clone()),
                MeshMaterial3d(material),
                Transform::from_scale(Vec3::splat(collider.radius)),
            ))
            .id();
        commands.entity(entity).add_child(cube);
    }
}

/// How far a weapon has dragged an enemy off its path (SINGULARITY's pull).
/// It fades back to zero once nothing pulls, and is removed there.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Displaced {
    pub offset: Vec2,
}

/// Advances each enemy's age, position and depth, and maintains `InPlane`.
#[allow(clippy::type_complexity)]
pub(crate) fn advance_enemies(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    mut enemies: Query<(
        Entity,
        &mut Enemy,
        &EnemyBehaviour,
        &mut PlanePos,
        &mut Depth,
        &Collider,
        Option<&InPlane>,
        &mut Transform,
        Option<&Leash>,
        Option<&Displaced>,
        Option<&crate::machines::Machine>,
    )>,
) {
    let dt = time.delta_secs();
    for (entity, mut enemy, behaviour, mut pos, mut depth, collider, in_plane, mut transform, leash, displaced, machine) in
        &mut enemies
    {
        enemy.age += dt;
        let (mut next, z) = path_pos(&behaviour.path, enemy.spawn, enemy.age);
        // The commander's leash comes before the terrain clamp below, so no
        // order can push an enemy into rock.
        if let Some(leash) = leash {
            next = keep_in_field(next, next + leash.offset, collider.radius);
        }
        if let Some(displaced) = displaced {
            next = keep_in_field(next, next + displaced.offset, collider.radius);
        }

        // Ground enemies ride the terrain height (level x is
        // `distance + screen_x`). Without a level clock and profile, e.g. in
        // gameplay unit tests, they keep the raw path position.
        let grounded = matches!(behaviour.path, PathDef::Ground { .. } | PathDef::Submerge { .. });
        if let (Some(terrain), Some(clock)) = (&terrain, &clock) {
            if let Some(path) = terrain.corridor(clock.distance + next.x) {
                next.y = path.lane(next.y, enemy.spawn.y, collider.radius);
            } else if grounded {
                let x = clock.distance + next.x;
                next.y = terrain.ground_y(x) + collider.radius;
                if matches!(behaviour.path, PathDef::Submerge { .. }) {
                    next.y += z - 0.52;
                }
                if terrain.ocean_origin.is_some() {
                    let slope = terrain.ground_y(x + 0.5) - terrain.ground_y(x - 0.5);
                    transform.rotation = Quat::from_rotation_z(slope.atan() * 0.62);
                } else if machine.is_some() {
                    // A vehicle lies along the hill instead of cutting into it.
                    let half = collider.radius;
                    let slope = (terrain.ground_y(x + half) - terrain.ground_y(x - half)) / (2.0 * half);
                    transform.rotation = Quat::from_rotation_z(slope.atan());
                }
            } else if z.abs() < IN_PLANE_DEPTH {
                let x = clock.distance + next.x;
                let floor = terrain.ground_y(x).max(-PLAY_HALF_H) + collider.radius;
                let roof = terrain.ceiling_y(x).unwrap_or(PLAY_HALF_H).min(PLAY_HALF_H) - collider.radius;
                if floor < roof {
                    next.y = next.y.clamp(floor, roof);
                }
            }
        }

        // Winged war machines ride their waves lying level.
        if !grounded && !machine.is_some_and(|machine| machine.level) {
            let movement = next - pos.curr;
            let tilt = -movement.y.atan2((-movement.x).max(dt)).clamp(-0.55, 0.55);
            let target = Quat::from_rotation_z(tilt) * Quat::from_rotation_x(tilt * 0.75);
            transform.rotation = transform.rotation.slerp(target, 1.0 - (-9.0 * dt).exp());
        }

        pos.set(next);
        depth.0 = z;

        let now_in_plane = z.abs() < IN_PLANE_DEPTH;
        match (now_in_plane, in_plane.is_some()) {
            (true, false) => {
                commands.entity(entity).insert(InPlane);
            }
            (false, true) => {
                commands.entity(entity).remove::<InPlane>();
            }
            _ => {}
        }
    }
}

/// A flyer that comes down on the ground faster than this, in units per
/// second, crashes. Slower ones skim along it.
const CRASH_SINK: f32 = 2.0;

/// Seconds over which that is measured. Over a single tick the rounding in the
/// ground's curve would count.
const SINK_SPAN: f32 = 0.1;

/// How fast a flyer's own path takes it towards the ground, if it has taken
/// it there by now.
fn dive_into(
    ground: impl Fn(f32, f32) -> f32,
    path: &PathDef,
    spawn: Vec2,
    radius: f32,
    age: f32,
) -> Option<f32> {
    // Height above the ground, `back` seconds ago.
    let height = |back: f32| {
        let at = path_pos(path, spawn, age - back).0;
        at.y - radius - ground(at.x, back)
    };
    let (now, span) = (height(0.0), SINK_SPAN.min(age));
    (now <= 0.0 && span > 0.0).then(|| (height(span) - now) / span)
}

/// Wrecks flyers whose path runs into the ground. Only what lives in the
/// ground may go through it.
///
/// It counts as a kill without a score, so a wave can still be cleared.
#[allow(clippy::type_complexity)]
fn crash_into_ground(
    mut commands: Commands,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    flyers: Query<
        (
            Entity,
            &Enemy,
            &EnemyBehaviour,
            &PlanePos,
            &Collider,
            &DropKind,
            &CaptiveKind,
            Option<&SwarmMember>,
        ),
        // A swarm steers itself, and what a weapon drags about is not diving.
        (With<InPlane>, Without<PopsUp>, Without<Displaced>, Without<crate::hunters::Locust>),
    >,
    mut killed: MessageWriter<EnemyKilled>,
) {
    let (Some(terrain), Some(clock)) = (terrain, clock) else {
        return;
    };
    if terrain.ocean_origin.is_some() {
        return;
    }
    for (entity, enemy, behaviour, pos, collider, drop, captive, swarm) in &flyers {
        let x = clock.distance + pos.curr.x;
        let surface = terrain.ground_y(x);
        let touches = pos.curr.y - collider.radius <= surface + 0.02;
        if !touches
            || surface <= -PLAY_HALF_H
            || pos.curr.x.abs() > PLAY_HALF_W
            || terrain.corridor(x).is_some()
            || matches!(behaviour.path, PathDef::Ground { .. } | PathDef::Submerge { .. })
        {
            continue;
        }
        let ground = |x: f32, back: f32| terrain.ground_y(clock.distance - clock.speed * back + x);
        let sink = dive_into(ground, &behaviour.path, enemy.spawn, collider.radius, enemy.age);
        if sink.is_none_or(|sink| sink < CRASH_SINK) {
            continue;
        }
        killed.write(EnemyKilled {
            entity,
            pos: pos.curr,
            score: 0,
            drop: drop.0,
            captive: captive.0,
            swarm: swarm.map(|swarm| swarm.0),
            organic: behaviour.is_organic(),
            radius: collider.radius,
        });
        commands.entity(entity).despawn();
    }
}

/// Fires due shots for enemies that are in the plane.
///
/// The first shot happens at `start_delay`, then one every `interval`. The
/// shot index is the number of shots already fired, which makes
/// [`Pattern::Spiral`] rotate between shots.
fn enemy_fire(
    level: Option<Res<crate::level::timeline::CurrentLevel>>,
    assets: Res<BulletAssets>,
    mut commands: Commands,
    mut enemies: Query<(&mut Enemy, &EnemyBehaviour, &PlanePos, &Collider, Option<&Leash>), With<InPlane>>,
    players: Query<&PlanePos, With<Player>>,
    wingmen: Query<&PlanePos, With<crate::mechanics::wingmen::Wingman>>,
    difficulty: Option<Res<crate::mechanics::difficulty::Difficulty>>,
    orders: Option<Res<crate::enemy_ai::EnemyOrders>>,
    clock: Option<Res<crate::enemy_ai::fire::VolleyClock>>,
    time: Res<Time<Fixed>>,
) {
    let ship = players.iter().next();
    let player = ship.map(|pos| pos.curr);
    let ship_vel = ship.map_or(Vec2::ZERO, |pos| (pos.curr - pos.prev) / time.delta_secs().max(1e-4));
    let wingmen: Vec<(Vec2, Vec2)> = wingmen
        .iter()
        .map(|pos| (pos.curr, (pos.curr - pos.prev) / time.delta_secs().max(1e-4)))
        .collect();
    let wingman_pos: Vec<Vec2> = wingmen.iter().map(|w| w.0).collect();
    let beat = clock.is_some_and(|c| c.beat);
    let pace = difficulty.map_or(1.0, |d| d.fire_interval());
    let repeat = pace * level.map_or(1., |l| l.repeat_interval());

    for (mut enemy, behaviour, pos, collider, leash) in &mut enemies {
        let Some(fire) = &behaviour.fire else {
            continue;
        };

        let due = enemy.next_fire.unwrap_or(fire.start_delay * pace);
        if enemy.age + 1e-4 < due {
            continue;
        }
        // Commanded enemies may wait for the volley beat, never fire earlier.
        let commanded = leash.and(orders.as_deref()).map(|o| &o.0);
        if let Some(o) = commanded
            && crate::enemy_ai::fire::hold_shot(enemy.age, due, o.volley, beat, pos.curr.x, collider.radius)
        {
            continue;
        }
        // On time the cadence is kept exactly; a late shot (e.g. an enemy
        // arriving from depth after its start delay) restarts the interval
        // from now instead of firing the missed shots back to back.
        enemy.next_fire = Some(due.max(enemy.age) + fire.interval * repeat);

        // Aim at the player; without one, fire straight ahead.
        let mut target = player.unwrap_or(pos.curr + Vec2::X * 10.0);
        if let Some(o) = commanded
            && let Some(picked) = crate::enemy_ai::steer::pick_target(o.target, pos.curr, player, &wingman_pos)
        {
            let vel = if picked == player.unwrap_or(Vec2::NAN) {
                ship_vel
            } else {
                wingmen.iter().find(|w| w.0 == picked).map_or(Vec2::ZERO, |w| w.1)
            };
            let speed = fire.pattern.speed() * fire.bullet.speed_multiplier();
            target = crate::enemy_ai::fire::aim_point(pos.curr, picked, vel, speed, o.lead);
        }
        fire_pattern(&mut commands, &assets, fire, pos.curr, target, enemy.shots);
        enemy.shots += 1;
    }
}

pub(crate) fn fire_pattern(
    commands: &mut Commands,
    assets: &BulletAssets,
    fire: &FireDef,
    origin: Vec2,
    target: Vec2,
    shot_index: u32,
) {
    for (index, mut shot) in patterns::emit(&fire.pattern, origin, target, shot_index).into_iter().enumerate() {
        // Mixed salvos can override the default projectile for individual shots.
        if shot.kind == BulletKind::Orb {
            shot.kind = fire.bullet;
        }
        let kind = shot.kind;
        shot.radius = kind.radius();
        shot.damage = kind.damage();
        shot.vel *= kind.speed_multiplier();

        use crate::combat::trajectories::Motion;
        let motion = Motion::for_pattern(&fire.pattern, origin, target, &shot, index);
        let launch = BulletSpawn { vel: motion.map_or(shot.vel, |m| m.initial(shot.vel)), ..shot };
        let entity = spawn_bullet(commands, &launch, assets);
        if let Some(motion) = motion {
            commands.entity(entity).insert(assets.flight(motion, &shot));
        }
        if let Some(turn_rate) = kind.homing_turn_rate() {
            commands.entity(entity).insert(Homing { turn_rate });
        }
        if let Some(fuse) = &fire.fuse {
            commands.entity(entity).insert(crate::tactics::Fuse::new(fuse));
        }
    }
}

/// How far past the left edge an enemy may fly before it is removed.
pub const DESPAWN_MARGIN_LEFT: f32 = 3.0;
/// Spawn lane to the right of the playfield; enemies beyond it are removed.
pub const DESPAWN_MARGIN_RIGHT: f32 = 8.0;
/// How far above or below the playfield an enemy may fly before it is removed.
pub const DESPAWN_MARGIN_VERTICAL: f32 = 4.0;

/// Whether an enemy at `p` has left the area it can still matter in.
///
/// Enemies normally leave on the left; the other edges catch paths that
/// climb, dive or fly away, so they never linger forever off screen.
pub fn enemy_out_of_bounds(p: Vec2) -> bool {
    p.x < -PLAY_HALF_W - DESPAWN_MARGIN_LEFT
        || p.x > PLAY_HALF_W + DESPAWN_MARGIN_RIGHT
        || p.y.abs() > PLAY_HALF_H + DESPAWN_MARGIN_VERTICAL
}

/// Removes enemies that have left the playfield on any side.
fn despawn_offscreen_enemies(
    mut commands: Commands,
    enemies: Query<(Entity, &PlanePos), With<Enemy>>,
) {
    for (entity, pos) in &enemies {
        if enemy_out_of_bounds(pos.curr) {
            commands.entity(entity).despawn();
        }
    }
}

/// Drops swarm waves that can never be completed any more.
///
/// A wave whose members all left the playfield (despawned without a kill) or
/// whose definition vanished has no living members and no queued spawns left.
/// Removing it keeps the registry from growing across a long level. Waves that
/// were just queued still have pending spawns, so they are kept.
fn prune_stale_swarms(
    mut registry: ResMut<SwarmRegistry>,
    members: Query<&SwarmMember>,
    pending: Option<Res<PendingSpawns>>,
) {
    if registry.waves.is_empty() {
        return;
    }

    let mut alive: HashMap<u32, u32> = HashMap::new();
    for member in &members {
        *alive.entry(member.0).or_default() += 1;
    }

    let pending = pending.as_ref();
    registry.waves.retain(|id, _| {
        alive.get(id).copied().unwrap_or(0) > 0
            || pending.is_some_and(|pending| {
                pending
                    .0
                    .iter()
                    .any(|plan| plan.swarm == Some(*id))
            })
    });
}

/// Wires up enemy spawning data, placeholder visuals and the fixed-step
/// movement and firing systems.
pub struct EnemyPlugin;

impl Plugin for EnemyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EnemyAssets>()
            .init_resource::<SwarmRegistry>()
            .add_systems(Startup, setup_enemy_assets)
            .add_systems(Update, (attach_enemy_visuals, prune_stale_swarms))
            .add_systems(
                FixedUpdate,
                (
                    advance_enemies.in_set(GameSet::Movement),
                    leap_beasts.in_set(GameSet::Movement).after(advance_enemies),
                    crash_into_ground
                        .after(GameSet::Movement)
                        .before(GameSet::Spawn)
                        .run_if(in_state(crate::state::AppState::Playing)),
                    enemy_fire.in_set(GameSet::Spawn),
                    despawn_offscreen_enemies.in_set(GameSet::Cleanup),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{Bullet, Faction};
    use crate::state::AppState;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::state::app::StatesPlugin;
    use std::time::Duration;

    const STEP: f32 = 1.0 / 120.0;

    #[test]
    fn weave_exits_on_the_same_course_after_its_vertical_excursions() {
        let spawn = Vec2::new(12.0, 2.0);
        let vel = Vec2::new(-5.0, 0.0);
        let path = PathDef::Weave {
            vel,
            amplitude: Vec2::new(0.6, 2.0),
            frequency: 0.5,
        };
        assert_eq!(path_pos(&path, spawn, 0.0).0, spawn);
        let (climbing, _) = path_pos(&path, spawn, 0.25);
        assert!(climbing.y > spawn.y + 1.0 && climbing.x > spawn.x + vel.x * 0.25);
        assert!(path_pos(&path, spawn, 1.5).0.y < spawn.y - 1.5);
        assert!(path_pos(&path, spawn, 2.0).0.distance(spawn + vel * 2.0) < 1e-5);
    }

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        app
    }

    /// Advances the fixed clock by one tick and runs the gameplay schedule.
    fn tick(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(STEP));
        app.world_mut().run_schedule(FixedUpdate);
    }

    fn spawn_test_enemy(app: &mut App, def: EnemyDef, at: Vec2) -> Entity {
        app.world_mut()
            .run_system_once(move |mut commands: Commands| spawn_enemy(&mut commands, "test", &def, at))
            .expect("spawning an enemy should succeed")
    }

    fn simple_def(path: PathDef, fire: Option<FireDef>) -> EnemyDef {
        EnemyDef {
            hp: 1,
            radius: 0.5,
            score: 100,
            path,
            fire,
            drop: None,
            model: "enemy_drone".to_string(),
            captive: None,
            leap: None,
            dash: None,
            split: None,
            scale: 1.0,
            tint: None,
            locust: None,
            stoop: None,
            snipe: None,
        }
    }

    const LEAP: LeapDef = LeapDef {
        reach: 2.5,
        height: 3.0,
        secs: 0.9,
        cooldown: 1.6,
    };

    #[test]
    fn leap_arc_rises_and_lands() {
        assert_eq!(leap_offset(&LEAP, 0.1), 0.0, "still winding up");
        let top = leap_offset(&LEAP, LEAP_WINDUP + LEAP.secs * 0.5);
        assert!((top - LEAP.height).abs() < 1e-4, "{top}");
        assert_eq!(leap_offset(&LEAP, LEAP_WINDUP + LEAP.secs), 0.0);
        assert_eq!(leap_offset(&LEAP, LEAP_WINDUP + LEAP.secs + 2.0), 0.0);
    }

    #[test]
    fn only_a_low_player_in_reach_triggers_a_leap() {
        let beast = Vec2::new(10.0, 0.6);
        assert!(wants_to_leap(beast, Vec2::new(11.0, 2.0), 0.0, &LEAP));
        assert!(!wants_to_leap(beast, Vec2::new(11.0, 6.0), 0.0, &LEAP), "too high");
        assert!(!wants_to_leap(beast, Vec2::new(14.0, 1.0), 0.0, &LEAP), "far ahead");
        assert!(!wants_to_leap(beast, Vec2::new(6.0, 1.0), 0.0, &LEAP), "far behind");
    }

    fn leaper_def(speed: f32) -> EnemyDef {
        EnemyDef {
            leap: Some(LEAP),
            dash: None,
            split: None,
            scale: 1.0,
            tint: None,
            locust: None,
            stoop: None,
            snipe: None,
            ..simple_def(PathDef::Ground { speed }, None)
        }
    }

    fn flat_ground(app: &mut App) {
        use crate::level::data::TerrainDef;
        app.insert_resource(TerrainProfile::from_def(&TerrainDef {
            ground: vec![(-100.0, 0.0), (100.0, 0.0)],
            ceiling: vec![],
        }));
        app.insert_resource(LevelClock::default());
    }

    #[test]
    fn ground_beast_leaps_at_low_player() {
        let mut app = test_app();
        flat_ground(&mut app);
        let player = app
            .world_mut()
            .query_filtered::<Entity, With<Player>>()
            .single(app.world())
            .unwrap();
        // Invulnerable, so the ram does not end the run mid-test.
        app.world_mut()
            .entity_mut(player)
            .insert(crate::combat::Invulnerable { secs: 100.0 });
        app.world_mut().get_mut::<PlanePos>(player).unwrap().set(Vec2::new(10.0, 1.5));
        let beast = spawn_test_enemy(&mut app, leaper_def(2.0), Vec2::new(13.0, 0.0));
        let mut highest: f32 = 0.0;
        for _ in 0..240 {
            tick(&mut app);
            app.world_mut().get_mut::<PlanePos>(player).unwrap().set(Vec2::new(10.0, 1.5));
            highest = highest.max(app.world().get::<PlanePos>(beast).unwrap().curr.y);
        }
        assert!(highest > 0.5 + 2.0, "the beast leapt only to {highest}");
        let leaper = app.world().get::<Leaper>(beast).unwrap();
        if leaper.since.is_none() {
            let y = app.world().get::<PlanePos>(beast).unwrap().curr.y;
            assert!((y - 0.5).abs() < 1e-4, "landed beasts ride the ground, got {y}");
        }
    }

    #[test]
    fn wild_beast_leaps_without_a_player() {
        let mut app = test_app();
        flat_ground(&mut app);
        let players: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<Player>>()
            .iter(app.world())
            .collect();
        for player in players {
            app.world_mut().despawn(player);
        }
        let beast = spawn_test_enemy(&mut app, leaper_def(2.0), Vec2::new(5.0, 0.0));
        app.world_mut().flush();
        app.world_mut().get_mut::<Leaper>(beast).unwrap().wild = true;
        let mut leapt = false;
        for _ in 0..((LEAP.cooldown + 0.1) * 120.0) as usize {
            tick(&mut app);
            leapt |= app.world().get::<Leaper>(beast).unwrap().since.is_some();
        }
        assert!(leapt, "a wild beast leaps on its own");
    }

    #[test]
    fn enemy_model_keeps_authored_orientation() {
        let rotation = enemy_model_transform().rotation;
        let nose = rotation * Vec3::NEG_X;
        assert!(
            (nose - Vec3::NEG_X).length() < 1e-5,
            "the authored −X nose must stay −X, got {nose:?}"
        );
        assert!(
            (rotation * Vec3::Y - Vec3::Y).length() < 1e-5,
            "up must stay +Y"
        );
    }

    #[test]
    fn from_depth_arrives_in_plane() {
        let path = PathDef::FromDepth {
            start_z: -40.0,
            arrive_secs: 2.0,
            then: Box::new(PathDef::Straight {
                vel: Vec2::new(-3.0, 0.0),
            }),
        };

        assert_eq!(path_pos(&path, Vec2::ZERO, 0.0).1, -40.0);
        assert_eq!(path_pos(&path, Vec2::ZERO, 2.0).1, 0.0);
        assert_eq!(path_pos(&path, Vec2::ZERO, 3.0).0, Vec2::new(-3.0, 0.0));
    }

    #[test]
    fn a_vehicle_lies_along_the_hill_only_in_the_modern_style() {
        let mut app = test_app();
        app.insert_resource(TerrainProfile::from_def(&crate::level::data::TerrainDef {
            ground: vec![(-100.0, -20.0), (100.0, 20.0)],
            ceiling: vec![],
        }));
        app.insert_resource(LevelClock::default());
        let path = || PathDef::Ground { speed: 0.0 };
        let beast = spawn_test_enemy(&mut app, simple_def(path(), None), Vec2::ZERO);
        let tank = spawn_test_enemy(&mut app, simple_def(path(), None), Vec2::ZERO);
        let machine = crate::machines::Machine { level: false, frame: Entity::PLACEHOLDER };
        app.world_mut().entity_mut(tank).insert(machine);
        tick(&mut app);
        let lean = |app: &App, e| app.world().get::<Transform>(e).unwrap().rotation.to_euler(EulerRot::XYZ).2;
        let slope = app.world().resource::<TerrainProfile>();
        let slope = (slope.ground_y(0.5) - slope.ground_y(-0.5)).atan();
        assert!(slope > 0.1);
        assert!((lean(&app, tank) - slope).abs() < 0.05, "{} on a slope of {slope}", lean(&app, tank));
        assert_eq!(lean(&app, beast), 0.0);
    }

    /// Flies an enemy along `path` from 3 units above flat ground until it is
    /// gone or 2 seconds have passed. Gives the kills reported on the way.
    fn fly_low(path: PathDef, prepare: impl FnOnce(&mut World, Entity)) -> (bool, Vec<EnemyKilled>) {
        let mut app = test_app();
        let mut terrain = TerrainProfile::from_def(&crate::level::data::TerrainDef {
            ground: vec![(-100.0, -5.0), (100.0, -5.0)],
            ceiling: vec![],
        });
        terrain.ocean_origin = None;
        app.insert_resource(terrain);
        app.insert_resource(LevelClock::default());
        let flyer = spawn_test_enemy(&mut app, simple_def(path, None), Vec2::new(5.0, -2.0));
        app.world_mut().entity_mut(flyer).insert(SwarmMember(7));
        prepare(app.world_mut(), flyer);
        let mut kills = Vec::new();
        for _ in 0..240 {
            tick(&mut app);
            kills.extend(app.world_mut().resource_mut::<Messages<EnemyKilled>>().drain());
        }
        (app.world().get_entity(flyer).is_err(), kills)
    }

    #[test]
    fn a_flyer_that_dives_into_the_ground_crashes() {
        let dive = || PathDef::Straight { vel: Vec2::new(-3.0, -4.0) };
        let (gone, kills) = fly_low(dive(), |_, _| ());
        assert!(gone);
        let [kill] = kills[..] else { panic!("one crash, not {}", kills.len()) };
        assert_eq!((kill.score, kill.swarm), (0, Some(7)));
        assert!((kill.pos.y + 4.5).abs() < 0.1, "on the ground, at {}", kill.pos);

        // Skimming the ground is not a crash.
        let (gone, kills) = fly_low(PathDef::Straight { vel: Vec2::new(-1.0, -1.5) }, |_, _| ());
        assert!(!gone && kills.is_empty());
        // What came out of the ground may go back, and water is no ground.
        let (gone, _) = fly_low(dive(), |world, flyer| {
            world.entity_mut(flyer).insert(PopsUp);
        });
        assert!(!gone);
        let (gone, _) = fly_low(dive(), |world, _| {
            world.resource_mut::<TerrainProfile>().ocean_origin = Some(500.0);
        });
        assert!(!gone);
    }

    #[test]
    fn in_plane_marker_follows_depth() {
        let mut app = test_app();
        let path = PathDef::FromDepth {
            start_z: -40.0,
            arrive_secs: 2.0,
            then: Box::new(PathDef::Straight {
                vel: Vec2::new(-3.0, 0.0),
            }),
        };
        let enemy = spawn_test_enemy(&mut app, simple_def(path, None), Vec2::ZERO);

        assert!(
            !app.world().entity(enemy).contains::<InPlane>(),
            "an enemy descending from depth starts out of the plane"
        );

        // Slightly more than `arrive_secs` worth of ticks.
        for _ in 0..246 {
            tick(&mut app);
        }

        let entity = app.world().entity(enemy);
        assert!(
            entity.contains::<InPlane>(),
            "the enemy is in the plane after arriving"
        );
        assert!(entity.get::<Depth>().unwrap().0.abs() < IN_PLANE_DEPTH);
    }

    #[test]
    fn ground_enemy_follows_terrain() {
        use crate::level::data::TerrainDef;

        let mut app = test_app();
        // Flat ground at y = 0; the enemy centre should ride at its radius.
        app.insert_resource(TerrainProfile::from_def(&TerrainDef {
            ground: vec![(0.0, 0.0), (100.0, 0.0)],
            ceiling: vec![],
        }));
        app.insert_resource(LevelClock::default());

        let enemy = spawn_test_enemy(
            &mut app,
            simple_def(PathDef::Ground { speed: 2.0 }, None),
            Vec2::new(10.0, 0.0),
        );

        for _ in 0..60 {
            tick(&mut app);
        }

        let y = app.world().entity(enemy).get::<PlanePos>().unwrap().curr.y;
        assert!(
            (y - 0.5).abs() < 1e-4,
            "ground enemy should ride the terrain at y=0.5, got {y}"
        );
    }

    #[test]
    fn enemies_leave_on_every_edge() {
        // Spawn lanes used by the desert stay in bounds.
        assert!(!enemy_out_of_bounds(Vec2::new(18.0, 4.0)));
        assert!(!enemy_out_of_bounds(Vec2::new(14.0, -4.0)));
        assert!(!enemy_out_of_bounds(Vec2::new(-18.0, 0.0)));
        // Past any edge they are removed.
        assert!(enemy_out_of_bounds(Vec2::new(-19.5, 0.0)));
        assert!(enemy_out_of_bounds(Vec2::new(24.5, 0.0)));
        assert!(enemy_out_of_bounds(Vec2::new(0.0, 13.5)));
        assert!(enemy_out_of_bounds(Vec2::new(0.0, -13.5)));
    }

    #[test]
    fn late_arrival_fires_one_volley() {
        let mut app = test_app();
        let fire = FireDef {
            pattern: Pattern::Aimed {
                count: 1,
                spread_deg: 0.0,
                speed: 5.0,
            },
            interval: 1.1,
            start_delay: 1.0,
            bullet: BulletKind::Orb,
            fuse: None,
        };
        // Like the desert ambusher: arrives after its start delay.
        let path = PathDef::FromDepth {
            start_z: -35.0,
            arrive_secs: 2.2,
            then: Box::new(PathDef::Straight { vel: Vec2::ZERO }),
        };
        spawn_test_enemy(&mut app, simple_def(path, Some(fire)), Vec2::new(5.0, 0.0));

        // The ease-out puts it in the plane at about 1.95 s, after its 1.0 s
        // start delay. Run until just before one interval later (~3.05 s).
        for _ in 0..(120.0 * 2.9) as usize {
            tick(&mut app);
        }
        assert_eq!(fired_shots(&mut app).len(), 1, "one volley on arrival, not two");
    }

    #[test]
    fn out_of_plane_enemy_does_not_fire() {
        let mut app = test_app();
        let fire = FireDef {
            pattern: Pattern::Aimed {
                count: 1,
                spread_deg: 0.0,
                speed: 5.0,
            },
            interval: 0.1,
            start_delay: 0.0,
            bullet: BulletKind::Orb,
            fuse: None,
        };
        // Far above the plane for the whole test.
        let path = PathDef::FromDepth {
            start_z: -10.0,
            arrive_secs: 1000.0,
            then: Box::new(PathDef::Straight { vel: Vec2::ZERO }),
        };
        let enemy = spawn_test_enemy(&mut app, simple_def(path, Some(fire)), Vec2::new(5.0, 0.0));

        for _ in 0..60 {
            tick(&mut app);
        }

        let mut bullets = app.world_mut().query_filtered::<Entity, With<Bullet>>();
        assert_eq!(
            bullets.iter(app.world()).count(),
            0,
            "an enemy outside the plane must not fire"
        );
        assert!(!app.world().entity(enemy).contains::<InPlane>());
    }

    fn fired_shots(app: &mut App) -> Vec<(Bullet, BulletKind, Option<Homing>)> {
        let mut bullets = app
            .world_mut()
            .query::<(&Bullet, &crate::combat::BulletVisual, Option<&Homing>)>();
        bullets
            .iter(app.world())
            .map(|(bullet, visual, homing)| (*bullet, visual.0, homing.copied()))
            .collect()
    }

    fn fire_for(kind: BulletKind, speed: f32) -> FireDef {
        FireDef {
            pattern: Pattern::Aimed {
                count: 1,
                spread_deg: 0.0,
                speed,
            },
            interval: 1.0,
            start_delay: 0.0,
            bullet: kind,
            fuse: None,
        }
    }

    #[test]
    fn missile_fire_inserts_homing() {
        let mut app = test_app();
        spawn_test_enemy(
            &mut app,
            simple_def(
                PathDef::Straight { vel: Vec2::ZERO },
                Some(fire_for(BulletKind::Missile, 5.0)),
            ),
            Vec2::new(5.0, 0.0),
        );

        tick(&mut app);

        let shots = fired_shots(&mut app);
        assert_eq!(shots.len(), 1, "the missile enemy fires on its first tick");
        let (bullet, kind, homing) = shots[0];
        assert_eq!(bullet.faction, Faction::Enemy);
        assert_eq!(kind, BulletKind::Missile);
        assert_eq!(
            homing.expect("missile bullets home").turn_rate,
            1.6,
            "enemy missiles use the 1.6 rad/s kind turn rate"
        );
        assert!((bullet.vel.length() - 5.0 * 0.7).abs() < 1e-4);
        assert_eq!(bullet.damage, 1);
    }

    #[test]
    fn dart_is_faster_than_orb_for_same_pattern() {
        fn fired_speed(kind: BulletKind) -> f32 {
            let mut app = test_app();
            spawn_test_enemy(
                &mut app,
                simple_def(
                    PathDef::Straight { vel: Vec2::ZERO },
                    Some(fire_for(kind, 5.0)),
                ),
                Vec2::new(5.0, 0.0),
            );
            tick(&mut app);

            let shots = fired_shots(&mut app);
            assert_eq!(shots.len(), 1, "one aimed shot for {kind:?}");
            shots[0].0.vel.length()
        }

        let orb = fired_speed(BulletKind::Orb);
        let dart = fired_speed(BulletKind::Dart);

        assert!((orb - 6.5).abs() < 1e-4, "orb speed {orb}");
        assert!((dart - 7.25).abs() < 1e-4, "dart speed {dart}");
        assert!(dart > orb, "darts stay the fastest shot");
    }
}

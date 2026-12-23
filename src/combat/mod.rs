//! Bullets, factions, health and hit detection.

pub mod collision;
pub mod damage;
pub mod hits;
pub mod modules;
#[cfg(test)]
pub(crate) mod testkit;
#[cfg(test)]
mod bench;
pub(crate) mod fleet;
pub mod patterns;
pub mod status;
pub(crate) mod trajectories;
pub mod weapons;

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::time::Fixed;
use leafwing_input_manager::prelude::ActionState;
use serde::{Deserialize, Serialize};

use crate::core::{Collider, Depth, GameSet, InPlane, PlanePos};
use crate::input::Action;
use crate::mechanics::parry::nearest_hostile;
use crate::mechanics::powerups::PowerupKind;
use crate::mechanics::wingmen::WingmanKind;
use crate::player::Player;
use crate::level::biome::Biome;

/// Which side a bullet or combatant belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Faction {
    Player,
    Enemy,
}

/// Visual and gameplay flavour of a projectile.
///
/// The variant is data-driven: [`crate::enemies::FireDef`] names which kind an
/// enemy fires. A bullet's [`Bullet`] component stays kind-agnostic, so only
/// the spawner has to know the kind; [`BulletVisual`] carries it for rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[derive(Default)]
pub enum BulletKind {
    /// The player's own shot. Its stats live in [`weapons`].
    Player,
    /// Standard magenta enemy shot: a small, fast plasma shard.
    #[default]
    Orb,
    /// Small, fast cyan dart.
    Dart,
    /// Enemy missile that homes in on the player.
    Missile,
    /// Heavy enemy rocket.
    Shell,
    /// Paired blue chevrons crossing ahead of their source.
    Fork,
    /// Twin red rails fired in successive pulses.
    Echo,
    /// A breakable violet missile that takes a single bearing in flight.
    Comet,
    Prism,
    Drill,
}

/// Collision radius of an [`BulletKind::Orb`].
pub const ORB_RADIUS: f32 = 0.19;
/// Collision radius of a [`BulletKind::Dart`].
pub const DART_RADIUS: f32 = 0.14;
/// Collision radius of a [`BulletKind::Missile`].
pub const MISSILE_RADIUS: f32 = 0.20;
/// Collision radius of a [`BulletKind::Shell`].
pub const SHELL_RADIUS: f32 = 0.2;
/// Damage dealt by every enemy bullet kind.
pub const ENEMY_BULLET_DAMAGE: i32 = 1;
/// How fast enemy missiles turn towards the player, in radians per second.
pub const MISSILE_HOMING_TURN_RATE: f32 = 1.6;

impl BulletKind {
    /// Collision radius of this kind.
    pub const fn radius(self) -> f32 {
        match self {
            BulletKind::Player => weapons::BULLET_RADIUS,
            BulletKind::Orb => ORB_RADIUS,
            BulletKind::Dart => DART_RADIUS,
            BulletKind::Missile => MISSILE_RADIUS,
            BulletKind::Shell => SHELL_RADIUS,
            BulletKind::Fork => 0.17,
            BulletKind::Echo => 0.18,
            BulletKind::Comet => 0.23,
            BulletKind::Prism => 0.16,
            BulletKind::Drill => 0.22,
        }
    }

    /// Damage dealt by one bullet of this kind.
    pub const fn damage(self) -> i32 {
        match self {
            BulletKind::Player => weapons::BULLET_DAMAGE,
            _ => ENEMY_BULLET_DAMAGE,
        }
    }

    /// Multiplier applied to a pattern's base speed.
    pub const fn speed_multiplier(self) -> f32 {
        match self {
            BulletKind::Player => 1.0,
            BulletKind::Orb => 1.3,
            BulletKind::Dart => 1.45,
            BulletKind::Missile => 0.7,
            BulletKind::Shell | BulletKind::Fork | BulletKind::Echo | BulletKind::Comet | BulletKind::Prism | BulletKind::Drill => 1.0,
        }
    }

    /// Rockets (homing missiles and tank rockets) can be shot down.
    pub const fn is_rocket(self) -> bool {
        matches!(self, BulletKind::Missile | BulletKind::Shell | BulletKind::Comet | BulletKind::Drill)
    }

    /// Turn rate for a homing bullet, or `None` for kinds that fly straight.
    pub const fn homing_turn_rate(self) -> Option<f32> {
        match self {
            BulletKind::Missile => Some(MISSILE_HOMING_TURN_RATE),
            BulletKind::Drill => Some(0.55),
            _ => None,
        }
    }
}


/// The visual kind a spawned bullet uses.
///
/// Kept separate from [`Bullet`] so gameplay code and test literals do not need
/// a new field just to change how a projectile looks.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BulletVisual(pub BulletKind);

/// A bullet that steers towards a target.
#[derive(Component, Debug, Clone, Copy)]
pub struct Homing {
    /// Maximum turn rate in radians per second.
    pub turn_rate: f32,
}

/// A projectile travelling through the gameplay plane.
#[derive(Component, Debug, Clone, Copy)]
pub struct Bullet {
    pub faction: Faction,
    pub vel: Vec2,
    pub damage: i32,
}

/// An enemy rocket that player shots can destroy.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Shootable;

/// Marker set on an enemy bullet once it has contributed a graze.
///
/// Used by the graze system in a later task.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Grazed;

/// Everything needed to spawn one bullet.
#[derive(Debug, Clone, Copy)]
pub struct BulletSpawn {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub damage: i32,
    pub faction: Faction,
    pub kind: BulletKind,
}

/// Handles for one projectile kind: its glowing core and optional metal body.
#[derive(Debug, Clone, Default)]
pub struct ProjectileHandles {
    pub core_mesh: Handle<Mesh>,
    pub core_material: Handle<StandardMaterial>,
    /// Lit metal body (rockets), drawn as a child entity.
    pub body_mesh: Option<Handle<Mesh>>,
    pub body_material: Handle<StandardMaterial>,
    /// Painted nose, band and fins (rockets), drawn as a child entity.
    pub accent_mesh: Option<Handle<Mesh>>,
    pub accent_material: Handle<StandardMaterial>,
    /// Soft additive glow around the core, drawn as a child entity.
    pub glow_material: Handle<StandardMaterial>,
    pub glow_transform: Transform,
    /// Player styles: the hotter core of shots fired in Overdrive.
    pub overdrive_material: Handle<StandardMaterial>,
    /// Player styles: the nose, in collider radii, where a tungsten tip sits.
    pub nose: f32,
}

/// Shared meshes and materials for every bullet kind.
///
/// Bullets are spawned in the hundreds, so each kind references one shared mesh
/// and material. Meshes use a unit collider convention: [`spawn_bullet`] scales
/// them by the bullet's radius and rotates them along the velocity, so every
/// shape is modelled elongated along +x (see [`crate::render::projectiles`]).
///
/// The default value holds empty handles so headless tests can insert the
/// resource without any asset plugins; [`setup_bullet_assets`] replaces it with
/// real handles once `Assets<Mesh>` and `Assets<StandardMaterial>` exist.
#[derive(Resource, Debug, Clone, Default)]
pub struct BulletAssets {
    biome: Biome,
    /// Draw hostile fire as the machines' own ammunition.
    machines: bool,
    /// Hostile fire by style (machines or not), landscape and kind.
    threats: Vec<(bool, Biome, BulletKind, ProjectileHandles)>,
    pub player: ProjectileHandles,
    pub orb: ProjectileHandles,
    pub dart: ProjectileHandles,
    pub missile: ProjectileHandles,
    pub shell: ProjectileHandles,
    pub fork: ProjectileHandles,
    pub echo: ProjectileHandles,
    pub comet: ProjectileHandles,
    pub prism: ProjectileHandles,
    pub drill: ProjectileHandles,
    /// The player's shot styles, indexed by
    /// [`ShotStyle::index`](crate::render::projectiles::ShotStyle::index).
    /// Empty in headless tests, which fall back to [`Self::player`].
    pub player_styles: Vec<ProjectileHandles>,
    /// HEAVY ROUNDS: a dark tungsten tip with a bright edge on the nose.
    pub tungsten_tip: (Handle<Mesh>, Handle<StandardMaterial>),
    /// Quad shared by every glow.
    pub glow_mesh: Handle<Mesh>,
}

impl BulletAssets {
    /// How much faster than authored this world's shots of `kind` fly.
    pub(crate) fn pace(&self, kind: BulletKind) -> f32 {
        threat_speed(self.biome, kind)
    }

    pub(crate) fn flight(&self, motion: trajectories::Motion, shot: &BulletSpawn) -> trajectories::Flight {
        trajectories::Flight::new(motion, shot.vel * threat_speed(self.biome, shot.kind))
    }

    fn handles(&self, kind: BulletKind) -> &ProjectileHandles {
        match kind {
            BulletKind::Player => &self.player,
            BulletKind::Orb => &self.orb,
            BulletKind::Dart => &self.dart,
            BulletKind::Missile => &self.missile,
            BulletKind::Shell => &self.shell,
            BulletKind::Fork => &self.fork,
            BulletKind::Echo => &self.echo,
            BulletKind::Comet => &self.comet,
            BulletKind::Prism => &self.prism,
            BulletKind::Drill => &self.drill,
        }
    }

    /// Handles for a player shot style.
    pub fn style(&self, style: crate::render::projectiles::ShotStyle) -> &ProjectileHandles {
        self.player_styles.get(style.index()).unwrap_or(&self.player)
    }

    fn handles_mut(&mut self, kind: BulletKind) -> &mut ProjectileHandles {
        match kind {
            BulletKind::Player => &mut self.player,
            BulletKind::Orb => &mut self.orb,
            BulletKind::Dart => &mut self.dart,
            BulletKind::Missile => &mut self.missile,
            BulletKind::Shell => &mut self.shell,
            BulletKind::Fork => &mut self.fork,
            BulletKind::Echo => &mut self.echo,
            BulletKind::Comet => &mut self.comet,
            BulletKind::Prism => &mut self.prism,
            BulletKind::Drill => &mut self.drill,
        }
    }
}

/// Hit points of anything that can be damaged.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    pub hp: i32,
    pub max: i32,
}

/// Temporary damage immunity, counted down each fixed tick.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Invulnerable {
    pub secs: f32,
}

/// Marker for entities player bullets can damage: enemies and the boss head.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Hostile;

/// An in-plane collider that absorbs player shots without taking damage.
#[derive(Component)]
pub struct ShotBlocker;

/// A hostile that handles its own death sequence after its health reaches zero.
#[derive(Component)]
pub struct ScriptedDeath;

/// Score awarded when this entity dies. Zero unless a definition supplies one.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScoreValue(pub u32);

/// Powerup this entity drops when killed, copied from its definition.
///
/// The entity is despawned before the powerup system runs, so the kind travels
/// on [`EnemyKilled::drop`] instead.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DropKind(pub Option<PowerupKind>);

/// Wingman carried captive by this enemy, copied from its definition.
///
/// Like [`DropKind`], the killed entity is despawned before the wingman system
/// runs, so the kind travels on [`EnemyKilled::captive`] instead.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaptiveKind(pub Option<WingmanKind>);

/// Sent once when a hostile entity's health reaches zero.
#[derive(Message, Debug, Clone, Copy)]
pub struct EnemyKilled {
    pub entity: Entity,
    pub pos: Vec2,
    pub score: u32,
    /// Powerup to spawn at `pos`, if the enemy's definition had one.
    pub drop: Option<PowerupKind>,
    /// Wingman to rescue at `pos`, if the enemy's definition had one.
    pub captive: Option<WingmanKind>,
    /// Swarm wave the killed enemy belonged to, copied from
    /// [`SwarmMember`](crate::enemies::SwarmMember).
    ///
    /// The target entity is despawned before
    /// [`spawn_drops`](crate::mechanics::powerups) runs, so the swarm id has
    /// to travel on the message.
    pub swarm: Option<u32>,
    /// Copied before despawn so the renderer can add blood at the killing hit.
    pub organic: bool,
    /// Collider radius of the killed entity, so effects can scale with size.
    pub radius: f32,
}

/// Sent when an enemy bullet hits the player.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayerHit {
    pub pos: Vec2,
}

/// Sent whenever a bullet damages an entity.
#[derive(Message, Debug, Clone, Copy)]
pub struct Damaged {
    pub entity: Entity,
    pub amount: i32,
}

/// Spawns a bullet with all gameplay components and its kind's visuals.
///
/// Every projectile is elongated, so it starts pointing along its velocity and
/// looks right even before [`orient_shots`] first runs.
pub fn spawn_bullet(commands: &mut Commands, spawn: &BulletSpawn, assets: &BulletAssets) -> Entity {
    let mut shot = *spawn;
    let mut handles = assets.handles(shot.kind);
    if shot.faction == Faction::Enemy && shot.kind != BulletKind::Player {
        shot.vel *= threat_speed(assets.biome, shot.kind);
        if let Some((.., themed)) = assets.threats.iter()
            .find(|(machines, world, kind, _)| {
                (*machines, *world, *kind) == (assets.machines, assets.biome, shot.kind)
            })
        {
            handles = themed;
        }
    }
    let entity = spawn_bullet_with(commands, &shot, handles, &assets.glow_mesh);
    if shot.faction == Faction::Enemy {
        if assets.biome == Biome::Abyss && matches!(shot.kind, BulletKind::Comet | BulletKind::Drill) {
            commands.entity(entity).insert(Torpedo);
        } else if shot.kind == BulletKind::Comet {
            commands.entity(entity).insert(CometLock(0.55));
        }
    }
    entity
}

/// Spawns a player shot drawn in `style`.
pub fn spawn_player_shot(
    commands: &mut Commands,
    spawn: &BulletSpawn,
    assets: &BulletAssets,
    style: crate::render::projectiles::ShotStyle,
) -> Entity {
    spawn_bullet_with(commands, spawn, assets.style(style), &assets.glow_mesh)
}

/// Spawns a bullet with all gameplay components and the given visuals.
fn spawn_bullet_with(
    commands: &mut Commands,
    spawn: &BulletSpawn,
    handles: &ProjectileHandles,
    glow_mesh: &Handle<Mesh>,
) -> Entity {
    let transform = Transform::from_xyz(spawn.pos.x, spawn.pos.y, 0.0)
        .with_scale(Vec3::splat(spawn.radius))
        .with_rotation(Quat::from_rotation_z(spawn.vel.to_angle()));

    let mut bullet = commands.spawn((
        Bullet {
            faction: spawn.faction,
            vel: spawn.vel,
            damage: spawn.damage,
        },
        BulletVisual(spawn.kind),
        PlanePos::new(spawn.pos),
        Collider {
            radius: spawn.radius,
        },
        Depth(0.0),
        InPlane,
        transform,
        Mesh3d(handles.core_mesh.clone()),
        MeshMaterial3d(handles.core_material.clone()),
        // The glowing core and halo emit light; a dark shadow under them
        // would be wrong and costs a draw in every shadow cascade.
        NotShadowCaster,
    ));
    bullet.with_child((
        Mesh3d(glow_mesh.clone()),
        MeshMaterial3d(handles.glow_material.clone()),
        handles.glow_transform,
        NotShadowCaster,
    ));
    if let Some(body) = &handles.body_mesh {
        bullet.with_child((
            Mesh3d(body.clone()),
            MeshMaterial3d(handles.body_material.clone()),
        ));
    }
    if let Some(accent) = &handles.accent_mesh {
        bullet.with_child((
            Mesh3d(accent.clone()),
            MeshMaterial3d(handles.accent_material.clone()),
        ));
    }
    if spawn.faction == Faction::Enemy && spawn.kind.is_rocket() {
        bullet.insert(Shootable);
    }
    bullet.id()
}

#[derive(Component)]
pub(crate) struct Torpedo;

/// A comet drifts apart from its partner, then commits to one bearing.
/// A parry during the drift cancels the lock.
#[derive(Component)]
struct CometLock(f32);

fn lock_comets(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    mut comets: Query<(Entity, &mut CometLock, &mut Bullet, &PlanePos)>,
    players: Query<&PlanePos, With<Player>>,
) {
    for (entity, mut delay, mut bullet, pos) in &mut comets {
        delay.0 -= time.delta_secs();
        if bullet.faction == Faction::Enemy {
            if delay.0 > 0. {
                continue;
            }
            if let Some(player) = players.iter().next() {
                let bearing = steer(bullet.vel, pos.curr, player.curr, 1.2, 1.);
                bullet.vel = bearing * 2.25;
            }
        }
        commands.entity(entity).remove::<CometLock>();
    }
}

/// Creates the shared bullet meshes and materials when asset resources exist.
///
/// Runs at startup in the real app. Headless test apps have no asset
/// resources, so the default (empty handle) [`BulletAssets`] stays in place.
fn setup_bullet_assets(
    mut commands: Commands,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut images: Option<ResMut<Assets<Image>>>,
) {
    use crate::render::particle_textures::{SPRITE_SIZE, spark_pixels, sprite_image};
    use crate::render::projectiles::{
        ALL_KINDS, accent_material, accent_mesh, body_material, body_mesh, core_material,
        core_mesh, glow_material, glow_mesh, glow_transform,
    };

    let (Some(meshes), Some(materials), Some(images)) =
        (meshes.as_mut(), materials.as_mut(), images.as_mut())
    else {
        return;
    };

    let glow_sprite = images.add(sprite_image(spark_pixels(SPRITE_SIZE)));
    let mut assets = BulletAssets {
        glow_mesh: meshes.add(glow_mesh()),
        ..default()
    };
    assets.player_styles = crate::render::projectiles::ShotStyle::ALL
        .map(|style| ProjectileHandles {
            core_mesh: meshes.add(style.mesh()),
            core_material: materials.add(style.core_material()),
            body_mesh: style.body_mesh().map(|mesh| meshes.add(mesh)),
            body_material: materials.add(style.body_material()),
            glow_material: materials.add(style.glow_material(glow_sprite.clone())),
            glow_transform: style.glow_transform(),
            accent_mesh: style.accent_mesh().map(|mesh| meshes.add(mesh)),
            accent_material: materials.add(style.accent_material()),
            overdrive_material: materials.add(style.overdrive_core_material()),
            nose: style.nose(),
        })
        .to_vec();
    assets.tungsten_tip = (
        meshes.add(Mesh::from(Cone { radius: 0.62, height: 1.1 }).rotated_by(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2))),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.16, 0.17, 0.19),
            emissive: LinearRgba::rgb(0.5, 0.55, 0.6),
            metallic: 0.95,
            perceptual_roughness: 0.25,
            fog_enabled: false,
            ..default()
        }),
    );
    for kind in ALL_KINDS {
        *assets.handles_mut(kind) = ProjectileHandles {
            core_mesh: meshes.add(core_mesh(kind)),
            core_material: materials.add(core_material(kind)),
            body_mesh: body_mesh(kind).map(|mesh| meshes.add(mesh)),
            body_material: materials.add(body_material(kind)),
            accent_mesh: accent_mesh(kind).map(|mesh| meshes.add(mesh)),
            accent_material: materials.add(accent_material(kind)),
            glow_material: materials.add(glow_material(kind, glow_sprite.clone())),
            glow_transform: glow_transform(kind),
            ..default()
        };
    }
    for biome in [Biome::Desert, Biome::Savanna, Biome::Suburbs, Biome::City, Biome::Maze, Biome::Ocean, Biome::Abyss, Biome::Caldera, Biome::Orbit, Biome::Moon] {
        for kind in ALL_KINDS.into_iter().skip(1) {
            use crate::render::projectiles::{machine, threats};
            let living = threats::bake(biome, kind, assets.handles(kind), meshes, materials, glow_sprite.clone());
            let machined = machine::bake(biome, kind, assets.handles(kind), meshes, materials, glow_sprite.clone());
            assets.threats.push((false, biome, kind, living));
            assets.threats.push((true, biome, kind, machined));
        }
    }
    commands.insert_resource(assets);
}

/// Turns `vel` towards `target`, keeping its speed.
///
/// The turn is limited to `turn_rate * dt` radians, taking the shortest way
/// around. A stationary bullet or a target exactly on `pos` keeps its velocity.
pub fn steer(vel: Vec2, pos: Vec2, target: Vec2, turn_rate: f32, dt: f32) -> Vec2 {
    let speed = vel.length();
    if speed <= f32::EPSILON {
        return vel;
    }

    let desired = target - pos;
    if desired.length_squared() <= f32::EPSILON {
        return vel;
    }

    let current = vel.to_angle();
    let delta = (desired.to_angle() - current + PI).rem_euclid(TAU) - PI;
    let max_turn = turn_rate * dt;
    let turned = current + delta.clamp(-max_turn, max_turn);
    Vec2::from_angle(turned) * speed
}

/// Advances every bullet by one fixed step.
pub(crate) fn move_bullets(time: Res<Time<Fixed>>, mut bullets: Query<(&Bullet, &mut PlanePos)>) {
    let dt = time.delta_secs();
    for (bullet, mut pos) in &mut bullets {
        let next = pos.curr + bullet.vel * dt;
        pos.set(next);
    }
}

/// Steers homing bullets before they move: player shots towards the nearest
/// hostile, enemy missiles towards the player.
fn steer_homing(
    time: Res<Time<Fixed>>,
    mut bullets: Query<(&Homing, &mut Bullet, &PlanePos, Has<fleet::Flit>)>,
    players: Query<&PlanePos, With<Player>>,
    hostiles: Query<(&PlanePos, Has<status::Lit>), (With<Hostile>, With<InPlane>)>,
) {
    let dt = time.delta_secs();
    let player = players.iter().next().map(|pos| pos.curr);

    for (homing, mut bullet, pos, firefly) in &mut bullets {
        let target = match bullet.faction {
            // The swarm goes for marked enemies first.
            Faction::Player if firefly => {
                fleet::swarm_target(pos.curr, hostiles.iter().map(|(pos, lit)| (pos.curr, lit)))
            }
            Faction::Player => nearest_hostile(pos.curr, hostiles.iter().map(|(pos, _)| pos.curr)),
            Faction::Enemy => player,
        };
        let Some(target) = target else {
            continue;
        };

        bullet.vel = steer(bullet.vel, pos.curr, target, homing.turn_rate, dt);
    }
}

/// Points every shot along its velocity.
///
/// Runs after [`move_bullets`] so the rotation matches the step just taken.
/// [`interpolate_transforms`](crate::core::interpolate_transforms) only writes
/// translation, so these rotations survive to the render frame.
fn orient_shots(mut shots: Query<(&Bullet, &mut Transform)>) {
    for (bullet, mut transform) in &mut shots {
        transform.rotation = Quat::from_rotation_z(bullet.vel.to_angle());
    }
}

/// Fires the player's current weapon while `Action::Fire` is held.
///
/// Each volley heats the guns and hotter guns fire more slowly. Heat drains
/// while the trigger is released, or always while overheated.
fn player_fire(
    ship: Option<Res<crate::fleet::Ship>>,
    time: Res<Time<Fixed>>,
    level: Res<weapons::WeaponLevel>,
    mut surplus: ResMut<weapons::WeaponSurplus>,
    mut heat: ResMut<weapons::WeaponHeat>,
    mut triggers: ResMut<crate::input::TriggerState>,
    assets: Res<BulletAssets>,
    mut commands: Commands,
    mut cooldown: Local<f32>,
    mut lower_rail: Local<bool>,
    mut sound: MessageWriter<crate::audio::SoundCue>,
    mut fired: MessageWriter<hits::ShotFired>,
    mut clock: ResMut<modules::WeaponClock>,
    mut volleys: MessageWriter<modules::Volley>,
    players: Query<(&ActionState<Action>, &PlanePos), With<Player>>,
    mut perks: Option<ResMut<crate::mechanics::perks::Perks>>,
) {
    let dt = time.delta_secs();
    // Overdrive keeps the guns cold and counts down whether or not they fire.
    if surplus.overdrive_active() {
        surplus.overdrive = (surplus.overdrive - dt).max(0.0);
        *heat = weapons::WeaponHeat::default();
    }
    let player = players.iter().next();
    let focused = player.is_some_and(|(actions, _)| actions.pressed(&Action::Focus));
    let ship = ship.as_deref().copied().unwrap_or_default();
    let guns = ship.guns(level.clamped_level(), focused);
    let tapped = std::mem::take(&mut triggers.fire_tapped);
    let held = player.is_some_and(|(actions, _)| {
        actions.pressed(&Action::Fire) || triggers.fire_held || tapped
    });
    if !held || !heat.can_fire() {
        heat.cool(dt * guns.cooling);
    }

    let Some((_, pos)) = player.filter(|_| held && heat.can_fire()) else {
        *cooldown = 0.0;
        return;
    };

    *cooldown -= dt;
    if *cooldown > 0.0 {
        return;
    }
    let overdrive = surplus.overdrive_active();
    *cooldown = level.fire_interval() * guns.interval
        * heat.interval_multiplier()
        * if overdrive { weapons::OVERDRIVE_INTERVAL } else { 1.0 };
    let perks = perks.as_deref_mut();
    if !overdrive {
        heat.add_scaled_volley(guns.heat * perks.as_ref().map_or(1.0, |perks| perks.heat_factor()));
    }
    sound.write(crate::audio::SoundCue::for_ship(ship));
    let bonus = perks.as_ref().map_or(0, |perks| perks.bonus_damage());

    // Just past the ship's nose, so the first shot is visible on the very
    // frame it is fired instead of being born inside the hull.
    let origin = pos.curr + Vec2::new(1.1, 0.0);
    use crate::render::projectiles::ShotStyle;
    *lower_rail = !*lower_rail;
    let side = if *lower_rail { -1. } else { 1. };
    let trigger = fleet::Trigger {
        bonus,
        side,
        tier: crate::fleet::Ship::tier(level.clamped_level()),
        number: clock.volleys + 1,
        overdrive,
        focused,
        ..fleet::Trigger::at(origin)
    };
    let strong = fleet::emit(&mut commands, &assets, ship, &guns, &trigger);
    clock.volleys += 1;
    volleys.write(modules::Volley {
        number: clock.volleys,
        origin,
        modules: level.module_ids(),
        bonus,
        ship,
        overdrive,
    });
    fired.write(hits::ShotFired { style: ShotStyle::for_ship(ship), pos: origin, dir: Vec2::X, strong });
    if perks.is_some_and(|perks| perks.launch_seekers()) {
        for shot in weapons::seeker_salvo(pos.curr, 1 + bonus) {
            let entity = hits::spawn_styled_shot(&mut commands, &shot, &assets, ShotStyle::Seeker, hits::OnHit::default());
            commands.entity(entity).insert(Homing { turn_rate: weapons::SEEKER_TURN_RATE });
        }
    }
}

/// Counts down temporary invulnerability and removes it at zero.
fn tick_invulnerable(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    mut invulnerable: Query<(Entity, &mut Invulnerable)>,
) {
    let dt = time.delta_secs();
    for (entity, mut invulnerable) in &mut invulnerable {
        invulnerable.secs -= dt;
        if invulnerable.secs <= 0.0 {
            commands.entity(entity).remove::<Invulnerable>();
        }
    }
}

// Only newly fired enemy rounds take on the level's speed and appearance.
fn select_threats(
    level: Option<Res<crate::level::data::LevelData>>,
    settings: Option<Res<crate::render::graphics::GraphicsSettings>>,
    mut assets: ResMut<BulletAssets>,
) {
    let machines = settings.is_some_and(|settings| settings.style.is_modern());
    if assets.machines != machines {
        assets.machines = machines;
    }
    if let Some(level) = level && assets.biome != level.biome {
        assets.biome = level.biome;
    }
}

fn threat_speed(biome: Biome, kind: BulletKind) -> f32 {
    let (shot, dart, rocket, missile) = match biome {
        Biome::Desert => (1., 1., 1., 1.),
        Biome::Savanna => (0.87, 1.14, 1.19, 0.94),
        Biome::Suburbs => (1.12, 0.91, 1.05, 1.13),
        Biome::City => (1.05, 1.09, 1.12, 1.08),
        Biome::Maze => (1.09, 1.04, 1.17, 1.19),
        Biome::Ocean => (1.24, 1.18, 1.31, 1.37),
        Biome::Caldera => (1.28, 1.22, 1.35, 1.41),
        Biome::Orbit => (1.31, 1.25, 1.38, 1.44),
        Biome::Moon => (1.34, 1.28, 1.41, 1.47),
        Biome::Abyss => (1.26, 1.20, 1.33, 1.39),
    };
    match kind {
        BulletKind::Player => 1.,
        BulletKind::Dart | BulletKind::Echo => dart,
        BulletKind::Missile => missile,
        k if k.is_rocket() => rocket,
        _ => shot,
    }
}

/// Wires up bullets, the player's weapon and hit detection.
pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<weapons::WeaponLevel>()
            .init_resource::<weapons::WeaponHeat>()
            .init_resource::<weapons::WeaponSurplus>()
            .add_message::<weapons::WeaponStripped>()

            .init_resource::<BulletAssets>()
            .add_plugins(modules::ModulesPlugin)
            .add_message::<EnemyKilled>()
            .add_message::<PlayerHit>()
            .add_message::<Damaged>()
            .add_message::<hits::ShotHit>()
            .add_message::<hits::ShotFired>()
            .add_message::<hits::Bounced>()
            .add_message::<status::Smoldered>()
            .add_message::<fleet::Crested>()
            .add_systems(Startup, setup_bullet_assets)
            .add_systems(
                FixedUpdate,
                (
                    select_threats.before(GameSet::Input),
                    // Before bullet movement, so a homing shot turns then moves.
                    (steer_homing, fleet::flit.after(steer_homing), lock_comets, trajectories::fly, fleet::oscillate)
                        .in_set(GameSet::Input),
                    (
                        move_bullets,
                        orient_shots.after(move_bullets),
                        modules::ricochet::spin_discs.after(orient_shots),
                        modules::bloom::grow_seeds.after(move_bullets),
                        fleet::corona.after(move_bullets),
                        fleet::crests.after(move_bullets),
                    )
                        .in_set(GameSet::Movement),
                    (player_fire, fleet::brood).in_set(GameSet::Spawn),
                    (
                        modules::ricochet::bounce_off_world,
                        collision::player_bullets_hit_missiles,
                        collision::player_bullets_hit_hostiles,
                        modules::arc::chain_arcs,
                        fleet::shrapnel,
                        fleet::stagger,
                        modules::bloom::pop_blooms,
                        status::apply_statuses,
                        status::burn,
                        status::fade_marks,
                        collision::enemy_bullets_hit_player,
                        collision::rams_hit_player,
                    )
                        .chain()
                        .in_set(GameSet::Collision),
                    (tick_invulnerable, fleet::rebirth).in_set(GameSet::Resolve),
                    // After collision, so a shot still hits within its last step.
                    (collision::despawn_offscreen_bullets, hits::expire_ranges).in_set(GameSet::Cleanup),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_volley_reports_its_modules() {
        use modules::{ModuleId, Volley};
        let mut app = testkit::app();
        let mut level = weapons::WeaponLevel::new(6);
        assert!(level.select(0));
        app.insert_resource(level);
        let mut volleys = Vec::new();
        for _ in 0..240 {
            let world = app.world_mut();
            world
                .query_filtered::<&mut ActionState<Action>, With<Player>>()
                .single_mut(world)
                .unwrap()
                .press(&Action::Fire);
            testkit::step(&mut app, 1);
            volleys.extend(app.world_mut().resource_mut::<Messages<Volley>>().drain());
            if volleys.len() >= 2 {
                break;
            }
        }
        assert_eq!(volleys.iter().map(|v| v.number).collect::<Vec<_>>(), [1, 2]);
        for volley in &volleys {
            assert_eq!(volley.modules, [Some(ModuleId::Ricochet), Some(ModuleId::Arc)]);
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn holding_fire_overheats_and_releasing_cools() {
        use crate::state::AppState;
        use bevy::state::app::StatesPlugin;
        use std::time::Duration;

        let step = 1.0 / 120.0;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();

        let tick = |app: &mut App, fire: bool| {
            let world = app.world_mut();
            let mut actions = world
                .query_filtered::<&mut ActionState<Action>, With<Player>>()
                .single_mut(world)
                .unwrap();
            if fire {
                actions.press(&Action::Fire);
            } else {
                actions.release(&Action::Fire);
            }
            world
                .resource_mut::<Time<Fixed>>()
                .advance_by(Duration::from_secs_f32(step));
            world.run_schedule(FixedUpdate);
        };

        for _ in 0..(20.0 / step) as usize {
            tick(&mut app, true);
            if app.world().resource::<weapons::WeaponHeat>().overheated {
                break;
            }
        }
        assert!(app.world().resource::<weapons::WeaponHeat>().overheated, "holding fire overheats");

        // Still holding: no new player shots while overheated.
        let count = |app: &mut App| {
            let world = app.world_mut();
            world
                .query::<&Bullet>()
                .iter(world)
                .filter(|bullet| bullet.faction == Faction::Player)
                .count()
        };
        let before = count(&mut app);
        let mut spawned = 0;
        for _ in 0..30 {
            tick(&mut app, true);
            spawned += count(&mut app).saturating_sub(before);
        }
        assert_eq!(spawned, 0, "overheated guns stay silent");

        for _ in 0..(3.0 / step) as usize {
            tick(&mut app, false);
        }
        let heat = *app.world().resource::<weapons::WeaponHeat>();
        assert!(!heat.overheated && heat.value < weapons::OVERHEAT_RECOVER);
    }

    #[test]
    fn each_world_sets_a_distinct_enemy_speed_without_changing_player_shots() {
        let worlds = [Biome::Desert, Biome::Savanna, Biome::Suburbs, Biome::City, Biome::Maze, Biome::Ocean, Biome::Abyss, Biome::Caldera, Biome::Orbit, Biome::Moon];
        for (i, &world) in worlds.iter().enumerate() {
            assert_eq!(threat_speed(world, BulletKind::Player), 1.);
            for kind in crate::render::projectiles::ALL_KINDS.into_iter().skip(1) {
                for &other in &worlds[..i] {
                    assert_ne!(threat_speed(world, kind), threat_speed(other, kind));
                }
            }
        }
    }

    #[test]
    fn enemy_kinds_have_distinct_stats() {
        assert!(close(BulletKind::Orb.radius(), 0.19));
        assert!(close(BulletKind::Dart.radius(), 0.14));
        assert!(close(BulletKind::Missile.radius(), 0.20));
        assert!(close(BulletKind::Shell.radius(), 0.2));

        assert!(close(BulletKind::Orb.speed_multiplier(), 1.3));
        assert!(close(BulletKind::Dart.speed_multiplier(), 1.45));
        assert!(close(BulletKind::Missile.speed_multiplier(), 0.7));
        assert!(close(BulletKind::Shell.speed_multiplier(), 1.0));
        // Darts stay the fastest shot, so the shapes still tell them apart.
        assert!(BulletKind::Dart.speed_multiplier() > BulletKind::Orb.speed_multiplier());

        assert_eq!(BulletKind::Missile.homing_turn_rate(), Some(MISSILE_HOMING_TURN_RATE));
        assert_eq!(BulletKind::Orb.homing_turn_rate(), None);
        assert_eq!(BulletKind::Dart.homing_turn_rate(), None);
        assert_eq!(BulletKind::Shell.homing_turn_rate(), None);


        for kind in [
            BulletKind::Player,
            BulletKind::Orb,
            BulletKind::Dart,
            BulletKind::Missile,
            BulletKind::Shell,
        ] {
            assert_eq!(kind.damage(), 1, "{kind:?} should deal 1 damage");
        }
    }

    #[test]
    fn comet_locks_once_unless_parried() {
        let mut world = World::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(0.3));
        world.insert_resource(time);
        let pilot = world.spawn((Player, PlanePos::new(Vec2::ONE))).id();
        let mut schedule = Schedule::default();
        schedule.add_systems(lock_comets);
        let [live, parried] = [0, 1].map(|_| {
            spawn_bullet(&mut world.commands(), &BulletSpawn {
                pos: Vec2::ZERO,
                vel: Vec2::X,
                radius: BulletKind::Comet.radius(),
                damage: 1,
                faction: Faction::Enemy,
                kind: BulletKind::Comet,
            }, &BulletAssets::default())
        });
        world.flush();
        assert!(world.get::<Shootable>(live).is_some());
        schedule.run(&mut world);
        assert_eq!(world.get::<Bullet>(live).unwrap().vel, Vec2::X);
        world.get_mut::<Bullet>(parried).unwrap().faction = Faction::Player;
        schedule.run(&mut world);
        let locked = world.get::<Bullet>(live).unwrap().vel;
        assert!(locked.distance(Vec2::ONE.normalize() * 2.25) < 1e-4);
        world.get_mut::<PlanePos>(pilot).unwrap().set(Vec2::NEG_Y);
        schedule.run(&mut world);
        assert_eq!(world.get::<Bullet>(live).unwrap().vel, locked);
        assert_eq!(world.get::<Bullet>(parried).unwrap().vel, Vec2::X);
    }

    #[test]
    fn the_style_changes_how_hostile_fire_looks_and_nothing_else() {
        use crate::render::graphics::{GraphicsSettings, VisualStyle};
        let mut world = World::new();
        // The place of the glow tells the two looks apart.
        let look = |x: f32| ProjectileHandles { glow_transform: Transform::from_xyz(x, 0.0, 0.0), ..default() };
        let biome = Biome::default();
        world.insert_resource(BulletAssets {
            threats: vec![(false, biome, BulletKind::Missile, look(1.0)), (true, biome, BulletKind::Missile, look(2.0))],
            ..default()
        });
        let choose = world.register_system(select_threats);
        let mut fired = |style: VisualStyle| {
            world.insert_resource(GraphicsSettings { style, ..default() });
            world.run_system(choose).unwrap();
            let assets = world.resource::<BulletAssets>().clone();
            let spawn = BulletSpawn {
                pos: Vec2::ZERO,
                vel: Vec2::new(-3.0, 1.0),
                radius: 0.2,
                damage: 1,
                faction: Faction::Enemy,
                kind: BulletKind::Missile,
            };
            let shot = spawn_bullet(&mut world.commands(), &spawn, &assets);
            world.flush();
            let glow = world.get::<Children>(shot).unwrap()[0];
            let (bullet, collider) = (world.get::<Bullet>(shot).unwrap(), world.get::<Collider>(shot).unwrap());
            (world.get::<Transform>(glow).unwrap().translation.x, bullet.vel, bullet.damage, collider.radius)
        };
        let (living, machine) = (fired(VisualStyle::Classic), fired(VisualStyle::Modern));
        assert_eq!((living.0, machine.0), (1.0, 2.0));
        assert_eq!((living.1, living.2, living.3), (machine.1, machine.2, machine.3));
        assert_eq!(fired(VisualStyle::Classic), living, "and back again");
    }

    #[test]
    fn every_shot_spawns_pointing_along_its_velocity() {
        // Every projectile is elongated, so every kind must face its flight.
        let mut world = World::new();
        let assets = BulletAssets::default();
        for kind in crate::render::projectiles::ALL_KINDS {
            let vel = Vec2::new(-3.0, 4.0);
            let mut commands = world.commands();
            let entity = spawn_bullet(
                &mut commands,
                &BulletSpawn {
                    pos: Vec2::ZERO,
                    vel,
                    radius: 0.2,
                    damage: 1,
                    faction: Faction::Enemy,
                    kind,
                },
                &assets,
            );
            world.flush();
            let forward = world.get::<Transform>(entity).unwrap().rotation * Vec3::X;
            assert!(
                forward.truncate().angle_to(vel).abs() < 1e-4,
                "{kind:?} faces {forward}"
            );
        }
    }

    #[test]
    fn steer_respects_turn_rate() {
        let v = steer(Vec2::X * 18.0, Vec2::ZERO, Vec2::new(0.0, 10.0), 4.0, 0.1);
        assert!(
            (v.to_angle() - 0.4).abs() < 1e-3,
            "turned by {} rad",
            v.to_angle()
        );
        assert!(
            (v.length() - 18.0).abs() < 1e-3,
            "speed changed to {}",
            v.length()
        );
    }
}


#[cfg(test)]
mod quick_tap_tests {
    use super::*;
    use crate::state::AppState;
    use bevy::input::ButtonState;
    use bevy::input::mouse::MouseButtonInput;
    use bevy::state::app::StatesPlugin;

    fn player_shots(app: &mut App) -> usize {
        let world = app.world_mut();
        world
            .query::<&Bullet>()
            .iter(world)
            .filter(|bullet| bullet.faction == Faction::Player)
            .count()
    }

    /// A click whose press and release land in the same frame still fires.
    #[test]
    fn quick_click_fires_one_volley() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        app.update();
        assert_eq!(player_shots(&mut app), 0);

        for state in [ButtonState::Pressed, ButtonState::Released] {
            app.world_mut().write_message(MouseButtonInput {
                button: MouseButton::Left,
                state,
                window: Entity::PLACEHOLDER,
            });
        }
        for _ in 0..4 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            app.update();
        }
        assert!(player_shots(&mut app) > 0, "a quick click must fire");
    }
}

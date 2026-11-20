//! Bullets, factions, health and hit detection.

pub mod collision;
pub mod patterns;
pub mod weapons;

use bevy::prelude::*;
use bevy::time::Fixed;
use leafwing_input_manager::prelude::ActionState;

use crate::core::{Collider, Depth, GameSet, InPlane, PlanePos};
use crate::input::Action;
use crate::mechanics::powerups::PowerupKind;
use crate::mechanics::wingmen::WingmanKind;
use crate::player::Player;

/// Which side a bullet or combatant belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Faction {
    Player,
    Enemy,
}

/// A projectile travelling through the gameplay plane.
#[derive(Component, Debug, Clone, Copy)]
pub struct Bullet {
    pub faction: Faction,
    pub vel: Vec2,
    pub damage: i32,
}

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
}

/// Shared mesh and materials for every bullet.
///
/// Bullets are spawned in the hundreds, so they all reference the same unit
/// sphere mesh and one material per faction. The mesh is scaled to the bullet's
/// radius by [`spawn_bullet`].
///
/// The default value holds empty handles so headless tests can insert the
/// resource without any asset plugins; [`setup_bullet_assets`] replaces it with
/// real handles once `Assets<Mesh>` and `Assets<StandardMaterial>` exist.
#[derive(Resource, Debug, Clone, Default)]
pub struct BulletAssets {
    /// Unit sphere, scaled per bullet.
    pub mesh: Handle<Mesh>,
    /// Warm, near-white player bullets.
    pub player_material: Handle<StandardMaterial>,
    /// Emissive magenta enemy bullets (`#FF2BD6`).
    pub enemy_material: Handle<StandardMaterial>,
    /// Emissive cyan enemy bullets (`#29E6FF`), for later bullet patterns.
    pub enemy_alt_material: Handle<StandardMaterial>,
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

/// Spawns a bullet with all gameplay components and its shared visuals.
pub fn spawn_bullet(commands: &mut Commands, spawn: &BulletSpawn, assets: &BulletAssets) -> Entity {
    let material = match spawn.faction {
        Faction::Player => assets.player_material.clone(),
        Faction::Enemy => assets.enemy_material.clone(),
    };

    commands
        .spawn((
            Bullet {
                faction: spawn.faction,
                vel: spawn.vel,
                damage: spawn.damage,
            },
            PlanePos::new(spawn.pos),
            Collider {
                radius: spawn.radius,
            },
            Depth(0.0),
            InPlane,
            Transform::from_xyz(spawn.pos.x, spawn.pos.y, 0.0)
                .with_scale(Vec3::splat(spawn.radius)),
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(material),
        ))
        .id()
}

/// Creates the shared bullet mesh and materials when asset resources exist.
///
/// Runs at startup in the real app. Headless test apps have no asset
/// resources, so the default (empty handle) [`BulletAssets`] stays in place.
fn setup_bullet_assets(
    mut commands: Commands,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_mut()) else {
        return;
    };

    let mesh = meshes.add(Sphere::new(1.0));

    let player_material = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.94, 0.78),
        emissive: LinearRgba::rgb(6.0, 4.5, 2.2),
        metallic: 0.0,
        perceptual_roughness: 0.3,
        ..default()
    });

    let enemy_material = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.17, 0.84),
        emissive: LinearRgba::rgb(9.0, 0.5, 5.5),
        unlit: true,
        ..default()
    });

    let enemy_alt_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.9, 1.0),
        emissive: LinearRgba::rgb(0.7, 6.5, 9.0),
        unlit: true,
        ..default()
    });

    commands.insert_resource(BulletAssets {
        mesh,
        player_material,
        enemy_material,
        enemy_alt_material,
    });
}

/// Advances every bullet by one fixed step.
fn move_bullets(time: Res<Time<Fixed>>, mut bullets: Query<(&Bullet, &mut PlanePos)>) {
    let dt = time.delta_secs();
    for (bullet, mut pos) in &mut bullets {
        let next = pos.curr + bullet.vel * dt;
        pos.set(next);
    }
}

/// Fires the player's current weapon while `Action::Fire` is held.
fn player_fire(
    time: Res<Time<Fixed>>,
    level: Res<weapons::WeaponLevel>,
    assets: Res<BulletAssets>,
    mut commands: Commands,
    mut cooldown: Local<f32>,
    players: Query<(&ActionState<Action>, &PlanePos), With<Player>>,
) {
    let Some((actions, pos)) = players.iter().next() else {
        *cooldown = 0.0;
        return;
    };

    if !actions.pressed(&Action::Fire) {
        *cooldown = 0.0;
        return;
    }

    *cooldown -= time.delta_secs();
    if *cooldown > 0.0 {
        return;
    }
    *cooldown = weapons::FIRE_INTERVAL;

    // The nose of the ship, slightly ahead of its centre.
    let origin = pos.curr + Vec2::new(0.6, 0.0);
    for shot in weapons::player_volley(level.clamped_level(), origin) {
        spawn_bullet(&mut commands, &shot, &assets);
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

/// Wires up bullets, the player's weapon and hit detection.
pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<weapons::WeaponLevel>()
            .init_resource::<BulletAssets>()
            .add_message::<EnemyKilled>()
            .add_message::<PlayerHit>()
            .add_message::<Damaged>()
            .add_systems(Startup, setup_bullet_assets)
            .add_systems(
                FixedUpdate,
                (
                    move_bullets.in_set(GameSet::Movement),
                    player_fire.in_set(GameSet::Spawn),
                    (
                        collision::player_bullets_hit_hostiles,
                        collision::enemy_bullets_hit_player,
                    )
                        .chain()
                        .in_set(GameSet::Collision),
                    tick_invulnerable.in_set(GameSet::Resolve),
                    collision::despawn_offscreen_bullets.in_set(GameSet::Cleanup),
                ),
            );
    }
}

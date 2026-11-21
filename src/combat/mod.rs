//! Bullets, factions, health and hit detection.

pub mod collision;
pub mod patterns;
pub mod weapons;

use std::f32::consts::{PI, TAU};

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
    /// Standard magenta enemy orb.
    #[default]
    Orb,
    /// Small, fast cyan dart, oriented along its velocity.
    Dart,
    /// Slow, oriented enemy missile that homes in on the player.
    Missile,
    /// Large, slow enemy shell.
    Shell,
}

/// Collision radius of an [`BulletKind::Orb`].
pub const ORB_RADIUS: f32 = 0.25;
/// Collision radius of a [`BulletKind::Dart`].
pub const DART_RADIUS: f32 = 0.14;
/// Collision radius of a [`BulletKind::Missile`].
pub const MISSILE_RADIUS: f32 = 0.20;
/// Collision radius of a [`BulletKind::Shell`].
pub const SHELL_RADIUS: f32 = 0.38;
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
            BulletKind::Player | BulletKind::Orb => 1.0,
            BulletKind::Dart => 1.4,
            BulletKind::Missile => 0.7,
            BulletKind::Shell => 0.75,
        }
    }

    /// Whether the sprite should point along the bullet's velocity.
    pub const fn is_oriented(self) -> bool {
        matches!(self, BulletKind::Dart | BulletKind::Missile)
    }

    /// Turn rate for a homing bullet, or `None` for kinds that fly straight.
    pub const fn homing_turn_rate(self) -> Option<f32> {
        match self {
            BulletKind::Missile => Some(MISSILE_HOMING_TURN_RATE),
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

/// Shared meshes and materials for every bullet kind.
///
/// Bullets are spawned in the hundreds, so each kind references one shared mesh
/// and material. Meshes use a unit collider convention: [`spawn_bullet`] scales
/// them by the bullet's radius, so oriented shapes are modelled elongated along
/// +x.
///
/// The default value holds empty handles so headless tests can insert the
/// resource without any asset plugins; [`setup_bullet_assets`] replaces it with
/// real handles once `Assets<Mesh>` and `Assets<StandardMaterial>` exist.
#[derive(Resource, Debug, Clone, Default)]
pub struct BulletAssets {
    /// Unit sphere, scaled to player bullets.
    pub player_mesh: Handle<Mesh>,
    /// Warm, near-white player bullets.
    pub player_material: Handle<StandardMaterial>,
    /// Unit sphere for orbs.
    pub orb_mesh: Handle<Mesh>,
    /// Emissive magenta orbs (`#FF2BD6`).
    pub orb_material: Handle<StandardMaterial>,
    /// Elongated cuboid for darts.
    pub dart_mesh: Handle<Mesh>,
    /// Emissive cyan darts (`#29E6FF`).
    pub dart_material: Handle<StandardMaterial>,
    /// Elongated cuboid for missiles.
    pub missile_mesh: Handle<Mesh>,
    /// Emissive magenta missiles (`#FF2BD6`), told apart from orbs by shape.
    pub missile_material: Handle<StandardMaterial>,
    /// Unit sphere for shells.
    pub shell_mesh: Handle<Mesh>,
    /// Emissive cyan shells (`#29E6FF`), told apart from darts by size and shape.
    pub shell_material: Handle<StandardMaterial>,
}

impl BulletAssets {
    fn mesh(&self, kind: BulletKind) -> Handle<Mesh> {
        match kind {
            BulletKind::Player => self.player_mesh.clone(),
            BulletKind::Orb => self.orb_mesh.clone(),
            BulletKind::Dart => self.dart_mesh.clone(),
            BulletKind::Missile => self.missile_mesh.clone(),
            BulletKind::Shell => self.shell_mesh.clone(),
        }
    }

    fn material(&self, kind: BulletKind) -> Handle<StandardMaterial> {
        match kind {
            BulletKind::Player => self.player_material.clone(),
            BulletKind::Orb => self.orb_material.clone(),
            BulletKind::Dart => self.dart_material.clone(),
            BulletKind::Missile => self.missile_material.clone(),
            BulletKind::Shell => self.shell_material.clone(),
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

/// Spawns a bullet with all gameplay components and its kind's visuals.
///
/// Oriented kinds start pointing along their velocity so they look right even
/// before [`orient_shots`] first runs.
pub fn spawn_bullet(commands: &mut Commands, spawn: &BulletSpawn, assets: &BulletAssets) -> Entity {
    let mut transform = Transform::from_xyz(spawn.pos.x, spawn.pos.y, 0.0)
        .with_scale(Vec3::splat(spawn.radius));
    if spawn.kind.is_oriented() {
        transform.rotation = Quat::from_rotation_z(spawn.vel.to_angle());
    }

    commands
        .spawn((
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
            Mesh3d(assets.mesh(spawn.kind)),
            MeshMaterial3d(assets.material(spawn.kind)),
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

    let player_mesh = meshes.add(Sphere::new(1.0));
    let orb_mesh = meshes.add(Sphere::new(1.0));
    // Elongated along +x so scaling by the radius keeps a dart's silhouette.
    let dart_mesh = meshes.add(Cuboid::new(3.0, 0.6, 0.6));
    let missile_mesh = meshes.add(Cuboid::new(2.4, 0.7, 0.7));
    let shell_mesh = meshes.add(Sphere::new(1.0));

    let player_material = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.94, 0.78),
        emissive: LinearRgba::rgb(6.0, 4.5, 2.2),
        metallic: 0.0,
        perceptual_roughness: 0.3,
        fog_enabled: false,
        ..default()
    });

    let orb_material = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.17, 0.84),
        emissive: LinearRgba::rgb(9.0, 0.5, 5.5),
        unlit: true,
        fog_enabled: false,
        ..default()
    });

    let dart_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.9, 1.0),
        emissive: LinearRgba::rgb(0.7, 6.5, 9.0),
        unlit: true,
        fog_enabled: false,
        ..default()
    });

    let missile_material = materials.add(StandardMaterial {
        // Spec palette: enemy fire is only magenta or cyan.
        base_color: Color::srgb(1.0, 0.17, 0.84),
        emissive: LinearRgba::rgb(8.0, 0.6, 5.0),
        unlit: true,
        fog_enabled: false,
        ..default()
    });

    let shell_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.9, 1.0),
        emissive: LinearRgba::rgb(0.6, 5.5, 8.0),
        unlit: true,
        fog_enabled: false,
        ..default()
    });

    commands.insert_resource(BulletAssets {
        player_mesh,
        player_material,
        orb_mesh,
        orb_material,
        dart_mesh,
        dart_material,
        missile_mesh,
        missile_material,
        shell_mesh,
        shell_material,
    });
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
fn move_bullets(time: Res<Time<Fixed>>, mut bullets: Query<(&Bullet, &mut PlanePos)>) {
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
    mut bullets: Query<(&Homing, &mut Bullet, &PlanePos)>,
    players: Query<&PlanePos, With<Player>>,
    hostiles: Query<&PlanePos, (With<Hostile>, With<InPlane>)>,
) {
    let dt = time.delta_secs();
    let player = players.iter().next().map(|pos| pos.curr);

    for (homing, mut bullet, pos) in &mut bullets {
        let target = match bullet.faction {
            Faction::Player => nearest_hostile(pos.curr, hostiles.iter().map(|pos| pos.curr)),
            Faction::Enemy => player,
        };
        let Some(target) = target else {
            continue;
        };

        bullet.vel = steer(bullet.vel, pos.curr, target, homing.turn_rate, dt);
    }
}

/// Points oriented shots (darts and missiles) along their velocity.
///
/// Runs after [`move_bullets`] so the rotation matches the step just taken.
/// [`interpolate_transforms`](crate::core::interpolate_transforms) only writes
/// translation, so these rotations survive to the render frame.
fn orient_shots(mut shots: Query<(&BulletVisual, &Bullet, &mut Transform), With<Bullet>>) {
    for (visual, bullet, mut transform) in &mut shots {
        if visual.0.is_oriented() {
            transform.rotation = Quat::from_rotation_z(bullet.vel.to_angle());
        }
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
                    // Before bullet movement, so a homing shot turns then moves.
                    steer_homing.in_set(GameSet::Input),
                    (move_bullets, orient_shots.after(move_bullets)).in_set(GameSet::Movement),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn enemy_kinds_have_distinct_stats() {
        assert!(close(BulletKind::Orb.radius(), 0.25));
        assert!(close(BulletKind::Dart.radius(), 0.14));
        assert!(close(BulletKind::Missile.radius(), 0.20));
        assert!(close(BulletKind::Shell.radius(), 0.38));

        assert_eq!(BulletKind::Orb.speed_multiplier(), 1.0);
        assert!(close(BulletKind::Dart.speed_multiplier(), 1.4));
        assert!(close(BulletKind::Missile.speed_multiplier(), 0.7));
        assert!(close(BulletKind::Shell.speed_multiplier(), 0.75));

        assert_eq!(BulletKind::Missile.homing_turn_rate(), Some(1.6));
        assert_eq!(BulletKind::Orb.homing_turn_rate(), None);
        assert_eq!(BulletKind::Dart.homing_turn_rate(), None);
        assert_eq!(BulletKind::Shell.homing_turn_rate(), None);

        assert!(BulletKind::Dart.is_oriented());
        assert!(BulletKind::Missile.is_oriented());
        assert!(!BulletKind::Orb.is_oriented());
        assert!(!BulletKind::Shell.is_oriented());
        assert!(!BulletKind::Player.is_oriented());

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

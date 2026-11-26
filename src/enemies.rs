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
    BulletAssets, BulletKind, CaptiveKind, DropKind, Health, Homing, Hostile, ScoreValue,
    spawn_bullet,
};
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
        PathDef::Ground { speed } => (spawn + Vec2::new(-*speed, 0.0) * t, 0.0),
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
    ));

    if z.abs() < IN_PLANE_DEPTH {
        entity.insert(InPlane);
    }
    let dust = if matches!(def.path, PathDef::Ground { .. }) {
        DustMode::Trail
    } else {
        DustMode::Hover
    };
    entity.insert(KicksUpDust::new(dust));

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
    enemies: Query<(Entity, &EnemyBehaviour, &Collider), Added<Enemy>>,
) {
    for (entity, behaviour, collider) in &enemies {
        if let Some(lib) = models.as_deref().filter(|lib| lib.has(&behaviour.model)) {
            let model = spawn_model(&mut commands, lib, &behaviour.model);
            commands
                .entity(model)
                .insert((enemy_model_transform(), EnemyModel));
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

/// Advances each enemy's age, position and depth, and maintains `InPlane`.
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
    )>,
) {
    let dt = time.delta_secs();
    for (entity, mut enemy, behaviour, mut pos, mut depth, collider, in_plane, mut transform) in
        &mut enemies
    {
        enemy.age += dt;
        let (mut next, z) = path_pos(&behaviour.path, enemy.spawn, enemy.age);

        // Ground enemies ride the terrain height (level x is
        // `distance + screen_x`). Without a level clock and profile, e.g. in
        // gameplay unit tests, they keep the raw path position.
        let grounded = matches!(behaviour.path, PathDef::Ground { .. });
        if let (Some(terrain), Some(clock)) = (&terrain, &clock) {
            if grounded {
                next.y = terrain.ground_y(clock.distance + next.x) + collider.radius;
            } else if z.abs() < IN_PLANE_DEPTH {
                let x = clock.distance + next.x;
                let floor = terrain.ground_y(x).max(-PLAY_HALF_H) + collider.radius;
                let roof = terrain.ceiling_y(x).unwrap_or(PLAY_HALF_H).min(PLAY_HALF_H) - collider.radius;
                if floor < roof {
                    next.y = next.y.clamp(floor, roof);
                }
            }
        }

        if !grounded {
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

/// Fires due shots for enemies that are in the plane.
///
/// The first shot happens at `start_delay`, then one every `interval`. The
/// shot index is the number of shots already fired, which makes
/// [`Pattern::Spiral`] rotate between shots.
fn enemy_fire(
    assets: Res<BulletAssets>,
    mut commands: Commands,
    mut enemies: Query<(&mut Enemy, &EnemyBehaviour, &PlanePos), With<InPlane>>,
    players: Query<&PlanePos, With<Player>>,
) {
    let player = players.iter().next().map(|pos| pos.curr);

    for (mut enemy, behaviour, pos) in &mut enemies {
        let Some(fire) = &behaviour.fire else {
            continue;
        };

        let due = enemy.next_fire.unwrap_or(fire.start_delay);
        if enemy.age + 1e-4 < due {
            continue;
        }
        // On time the cadence is kept exactly; a late shot (e.g. an enemy
        // arriving from depth after its start delay) restarts the interval
        // from now instead of firing the missed shots back to back.
        enemy.next_fire = Some(due.max(enemy.age) + fire.interval);

        // Aim at the player; without one, fire straight ahead.
        let target = player.unwrap_or(pos.curr + Vec2::X * 10.0);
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
    let kind = fire.bullet;
    for mut shot in patterns::emit(&fire.pattern, origin, target, shot_index) {
        shot.kind = kind;
        shot.radius = kind.radius();
        shot.damage = kind.damage();
        shot.vel *= kind.speed_multiplier();

        let entity = spawn_bullet(commands, &shot, assets);
        if let Some(turn_rate) = kind.homing_turn_rate() {
            commands.entity(entity).insert(Homing { turn_rate });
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
        }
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

        assert!((orb - 5.0).abs() < 1e-4, "orb speed {orb}");
        assert!((dart - 7.0).abs() < 1e-4, "dart speed {dart}");
        assert!(dart > orb, "the dart's 1.4x pattern speed applies");
    }
}

//! Enemy tactics beyond following a path and firing: dashing at the player,
//! splitting apart on death and laying mines that burst after a fuse.
//!
//! Each tactic is opt-in data on an [`EnemyDef`](crate::enemies::EnemyDef)
//! or [`FireDef`](crate::enemies::FireDef), so a level file can mix them into
//! any enemy.

use bevy::prelude::*;
use bevy::time::Fixed;
use serde::Deserialize;

use crate::combat::patterns::Pattern;
use crate::combat::{Bullet, BulletAssets, BulletKind, EnemyKilled, Health, Invulnerable, PlayerHit};
use crate::core::{Collider, GameSet, InPlane, PlanePos};
use crate::enemies::{Enemy, EnemyBehaviour, FireDef, PathDef, fire_pattern, spawn_enemy};
use crate::level::data::LevelData;
use crate::player::Player;

/// How a dashing enemy attacks: `after` seconds from spawning it shudders in
/// place for `windup` seconds, then flies straight at where the player was at
/// `speed` until it leaves the screen. It hurts the player on contact.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct DashDef {
    pub after: f32,
    pub windup: f32,
    pub speed: f32,
}

/// Where a dasher is in its attack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DashState {
    /// Still following its path.
    Waiting,
    /// Shuddering in place; `since` seconds into the windup.
    Winding { since: f32 },
    /// Flying at the player.
    Dashing,
}

/// A dashing enemy's attack state.
#[derive(Component, Debug, Clone, Copy)]
pub struct Dasher {
    pub def: DashDef,
    pub state: DashState,
}

impl Dasher {
    pub fn new(def: DashDef) -> Self {
        Self {
            def,
            state: DashState::Waiting,
        }
    }
}

/// Peak shudder offset while a dasher winds up.
pub const DASH_SHUDDER: f32 = 0.12;

/// Shudder offset `since` seconds into a windup of `windup` seconds. It grows
/// towards the dash so the attack reads as imminent.
pub fn shudder(since: f32, windup: f32) -> Vec2 {
    let grow = (since / windup.max(1e-3)).clamp(0.0, 1.0);
    let a = since * 71.0;
    Vec2::new(a.sin(), (a * 1.3).cos()) * DASH_SHUDDER * (0.3 + 0.7 * grow)
}

/// Velocity of a dash from `from` towards `target`. A target straight on top
/// of the dasher sends it left, the way enemies travel.
pub fn dash_velocity(from: Vec2, target: Vec2, speed: f32) -> Vec2 {
    (target - from).try_normalize().unwrap_or(Vec2::NEG_X) * speed
}

/// Advances dashers: starts the windup, shudders and launches the dash.
/// Runs after the path has moved the enemy, so the shudder sits on top.
fn advance_dashers(
    time: Res<Time<Fixed>>,
    players: Query<&PlanePos, (With<Player>, Without<Dasher>)>,
    mut dashers: Query<(&mut Dasher, &mut Enemy, &mut EnemyBehaviour, &mut PlanePos), With<InPlane>>,
) {
    let dt = time.delta_secs();
    let player = players.iter().next().map(|pos| pos.curr);
    for (mut dasher, mut enemy, mut behaviour, mut pos) in &mut dashers {
        match dasher.state {
            DashState::Waiting => {
                if enemy.age >= dasher.def.after {
                    dasher.state = DashState::Winding { since: 0.0 };
                }
            }
            DashState::Winding { since } => {
                let since = since + dt;
                if since >= dasher.def.windup {
                    let target = player.unwrap_or(pos.curr + Vec2::NEG_X);
                    let vel = dash_velocity(pos.curr, target, dasher.def.speed);
                    enemy.spawn = pos.curr;
                    enemy.age = 0.0;
                    behaviour.path = PathDef::Straight { vel };
                    behaviour.fire = None;
                    dasher.state = DashState::Dashing;
                } else {
                    dasher.state = DashState::Winding { since };
                    pos.curr += shudder(since, dasher.def.windup);
                }
            }
            DashState::Dashing => {}
        }
    }
}

/// A dashing enemy that reaches the player hurts it and is destroyed.
fn dashers_hit_player(
    mut commands: Commands,
    dashers: Query<(Entity, &Dasher, &PlanePos, &Collider, Option<&EnemyBehaviour>), With<InPlane>>,
    players: Query<(&PlanePos, &Collider, Has<Invulnerable>), (With<Player>, With<InPlane>)>,
    mut hit: MessageWriter<PlayerHit>,
    mut killed: MessageWriter<EnemyKilled>,
) {
    for (entity, dasher, pos, collider, behaviour) in &dashers {
        if dasher.state != DashState::Dashing {
            continue;
        }
        for (player_pos, player_collider, invulnerable) in &players {
            // The body is a little smaller than the collider, so near misses
            // stay misses.
            if pos.curr.distance(player_pos.curr) < collider.radius * 0.75 + player_collider.radius {
                if !invulnerable {
                    hit.write(PlayerHit { pos: player_pos.curr });
                }
                killed.write(EnemyKilled {
                    entity,
                    pos: pos.curr,
                    score: 0,
                    drop: None,
                    captive: None,
                    swarm: None,
                    organic: behaviour.is_some_and(EnemyBehaviour::is_organic),
                    radius: collider.radius,
                });
                commands.entity(entity).despawn();
                break;
            }
        }
    }
}

/// Smaller enemies released when an enemy is killed: `count` of `enemy`,
/// fanned `spread` apart vertically.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct SplitDef {
    pub enemy: String,
    pub count: u32,
    pub spread: f32,
}

/// An enemy that splits apart when it is killed.
#[derive(Component, Debug, Clone)]
pub struct SplitsInto(pub SplitDef);

/// Spawn points for `count` split-offs fanned `spread` apart around `at`.
pub fn split_points(at: Vec2, count: u32, spread: f32) -> Vec<Vec2> {
    let mid = (count.max(1) - 1) as f32 * 0.5;
    (0..count)
        .map(|i| at + Vec2::new(0.25 * i as f32, (i as f32 - mid) * spread))
        .collect()
}

/// A killed splitter releases its brood. One that leaves alive (off screen,
/// checkpoint restart) does not.
fn split_on_death(
    remove: On<Remove<SplitsInto>>,
    mut commands: Commands,
    level: Option<Res<LevelData>>,
    splitters: Query<(&SplitsInto, &Health, &PlanePos)>,
) {
    let Ok((split, health, at)) = splitters.get(remove.entity) else {
        return;
    };
    if health.hp > 0 {
        return;
    }
    let Some(def) = level.as_ref().and_then(|level| level.enemies.get(&split.0.enemy)) else {
        return;
    };
    for point in split_points(at.curr, split.0.count, split.0.spread) {
        spawn_enemy(&mut commands, &split.0.enemy, def, point);
    }
}

/// A mine: every shot of a fused [`FireDef`] slows to a stop and bursts into
/// `burst` after `secs`. Mines can be shot down before they burst.
#[derive(Deserialize, Clone, Debug)]
pub struct FuseDef {
    pub secs: f32,
    pub burst: Pattern,
    #[serde(default = "default_burst_kind")]
    pub bullet: BulletKind,
}

fn default_burst_kind() -> BulletKind {
    BulletKind::Orb
}

/// A live mine's countdown.
#[derive(Component, Debug, Clone)]
pub struct Fuse {
    pub left: f32,
    pub total: f32,
    pub burst: Pattern,
    pub bullet: BulletKind,
}

impl Fuse {
    pub fn new(def: &FuseDef) -> Self {
        Self {
            left: def.secs,
            total: def.secs,
            burst: def.burst.clone(),
            bullet: def.bullet,
        }
    }
}

/// How quickly a mine slows down, per second.
pub const MINE_DRAG: f32 = 1.4;

/// The scale pulse of a mine: it blinks faster as the fuse runs out.
pub fn mine_pulse(left: f32, total: f32) -> f32 {
    let burnt = 1.0 - (left / total.max(1e-3)).clamp(0.0, 1.0);
    let rate = 4.0 + 22.0 * burnt * burnt;
    1.0 + 0.25 * burnt * (left * rate).sin().abs()
}

/// Counts mines down, slows them, pulses them and bursts them.
fn tick_fuses(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    assets: Res<BulletAssets>,
    players: Query<&PlanePos, (With<Player>, Without<Fuse>)>,
    mut mines: Query<(Entity, &mut Fuse, &mut Bullet, &PlanePos, &Collider, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let player = players.iter().next().map(|pos| pos.curr);
    for (entity, mut fuse, mut bullet, pos, collider, mut transform) in &mut mines {
        fuse.left -= dt;
        bullet.vel *= (-MINE_DRAG * dt).exp();
        if fuse.left > 0.0 {
            transform.scale = Vec3::splat(collider.radius * mine_pulse(fuse.left, fuse.total));
            continue;
        }
        let burst = FireDef {
            pattern: fuse.burst.clone(),
            interval: 0.0,
            start_delay: 0.0,
            bullet: fuse.bullet,
            fuse: None,
        };
        let target = player.unwrap_or(pos.curr + Vec2::NEG_X);
        fire_pattern(&mut commands, &assets, &burst, pos.curr, target, 0);
        commands.entity(entity).despawn();
    }
}

/// Wires up dashing, splitting and mines.
pub struct TacticsPlugin;

impl Plugin for TacticsPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(split_on_death).add_systems(
            FixedUpdate,
            (
                advance_dashers
                    .in_set(GameSet::Movement)
                    .after(crate::enemies::advance_enemies),
                tick_fuses.in_set(GameSet::Spawn),
                dashers_hit_player
                    .in_set(GameSet::Collision)
                    .after(crate::combat::collision::rams_hit_player),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemies::path_pos;

    #[test]
    fn hold_path_parks_bobs_and_leaves() {
        let path = PathDef::Hold {
            vel: Vec2::new(-4.0, 0.0),
            stop_x: 8.0,
            hold: 3.0,
            leave: Vec2::new(-2.0, 1.0),
        };
        let spawn = Vec2::new(16.0, 2.0);
        // Two seconds to fly from x=16 to x=8.
        assert!(path_pos(&path, spawn, 1.0).0.distance(Vec2::new(12.0, 2.0)) < 1e-4);
        let parked = path_pos(&path, spawn, 2.0).0;
        assert!(parked.distance(Vec2::new(8.0, 2.0)) < 1e-4);
        let hovering = path_pos(&path, spawn, 3.0).0;
        assert!((hovering.x - 8.0).abs() < 1e-4 && (hovering.y - 2.0).abs() <= crate::enemies::HOLD_BOB);
        // The bob ends at zero so leaving is continuous.
        assert!(path_pos(&path, spawn, 5.0).0.distance(Vec2::new(8.0, 2.0)) < 1e-3);
        assert!(path_pos(&path, spawn, 6.0).0.distance(Vec2::new(6.0, 3.0)) < 1e-3);
    }

    #[test]
    fn dash_aims_at_the_target() {
        let vel = dash_velocity(Vec2::new(5.0, 0.0), Vec2::new(-5.0, 0.0), 10.0);
        assert!(vel.distance(Vec2::new(-10.0, 0.0)) < 1e-5);
        assert_eq!(dash_velocity(Vec2::ONE, Vec2::ONE, 3.0), Vec2::new(-3.0, 0.0));
    }

    #[test]
    fn shudder_grows_and_stays_small() {
        let early = (0..50).map(|i| shudder(i as f32 * 0.001, 1.0).length()).fold(0.0, f32::max);
        let late = (0..50).map(|i| shudder(0.95 + i as f32 * 0.001, 1.0).length()).fold(0.0, f32::max);
        assert!(late > early);
        assert!(late <= DASH_SHUDDER * 1.5);
    }

    #[test]
    fn split_points_fan_around_the_centre() {
        let points = split_points(Vec2::ZERO, 3, 1.0);
        assert_eq!(points.len(), 3);
        assert!((points[0].y + 1.0).abs() < 1e-5 && points[1].y.abs() < 1e-5 && (points[2].y - 1.0).abs() < 1e-5);
        assert_eq!(split_points(Vec2::ZERO, 0, 1.0).len(), 0);
    }

    mod app {
        use super::super::*;
        use crate::combat::{BulletSpawn, Faction, spawn_bullet};
        use crate::enemies::EnemyDef;
        use crate::level::data::parse_level;
        use crate::state::AppState;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::state::app::StatesPlugin;
        use std::time::Duration;

        fn test_app() -> App {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
            app.update();
            app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
            app.update();
            app
        }

        fn tick(app: &mut App) {
            app.world_mut()
                .resource_mut::<Time<Fixed>>()
                .advance_by(Duration::from_secs_f32(1.0 / 120.0));
            app.world_mut().run_schedule(FixedUpdate);
        }

        fn enemy_count(app: &mut App) -> usize {
            let world = app.world_mut();
            world.query_filtered::<(), With<Enemy>>().iter(world).count()
        }

        const LEVEL: &str = r#"(name: "T", scroll_speed: 4.0, sections: [], events: [], terrain: (),
            enemies: {
                "brood": (hp: 1, radius: 0.8, score: 10, path: Straight(vel: (0.0, 0.0)), fire: None,
                    drop: None, model: "spore_pod", captive: None,
                    split: Some((enemy: "mite", count: 3, spread: 0.8))),
                "mite": (hp: 1, radius: 0.4, score: 5, path: Straight(vel: (-3.0, 0.0)), fire: None,
                    drop: None, model: "enemy_drone", captive: None, scale: 0.6),
            })"#;

        #[test]
        fn a_killed_splitter_releases_its_brood() {
            let mut app = test_app();
            let level = parse_level(LEVEL).expect("test level parses");
            let brood: EnemyDef = level.enemies["brood"].clone();
            app.insert_resource(level);
            let splitter = app
                .world_mut()
                .run_system_once(move |mut commands: Commands| {
                    spawn_enemy(&mut commands, "brood", &brood, Vec2::new(10.0, 0.0))
                })
                .expect("spawns");
            app.world_mut().flush();
            assert_eq!(enemy_count(&mut app), 1);

            app.world_mut().get_mut::<Health>(splitter).expect("health").hp = 0;
            app.world_mut().despawn(splitter);
            app.world_mut().flush();
            assert_eq!(enemy_count(&mut app), 3, "three mites replace the brood");
        }

        #[test]
        fn a_splitter_that_leaves_alive_releases_nothing() {
            let mut app = test_app();
            let level = parse_level(LEVEL).expect("test level parses");
            let brood: EnemyDef = level.enemies["brood"].clone();
            app.insert_resource(level);
            let splitter = app
                .world_mut()
                .run_system_once(move |mut commands: Commands| {
                    spawn_enemy(&mut commands, "brood", &brood, Vec2::new(10.0, 0.0))
                })
                .expect("spawns");
            app.world_mut().flush();
            app.world_mut().despawn(splitter);
            app.world_mut().flush();
            assert_eq!(enemy_count(&mut app), 0);
        }

        #[test]
        fn a_mine_bursts_into_its_pattern_when_the_fuse_runs_out() {
            let mut app = test_app();
            let mine = app
                .world_mut()
                .run_system_once(|mut commands: Commands| {
                    let shot = BulletSpawn {
                        pos: Vec2::new(5.0, 2.0),
                        vel: Vec2::new(-2.0, 0.0),
                        radius: 0.26,
                        damage: 1,
                        faction: Faction::Enemy,
                        kind: BulletKind::Shell,
                    };
                    let entity = spawn_bullet(&mut commands, &shot, &BulletAssets::default());
                    commands.entity(entity).insert(Fuse::new(&FuseDef {
                        secs: 0.5,
                        burst: Pattern::Ring { count: 8, speed: 4.0, rotation_deg: 0.0 },
                        bullet: BulletKind::Orb,
                    }));
                    entity
                })
                .expect("spawns");
            for _ in 0..30 {
                tick(&mut app);
            }
            assert!(app.world().get_entity(mine).is_ok(), "still ticking");
            let slowed = app.world().get::<Bullet>(mine).expect("mine").vel.length();
            assert!(slowed < 2.0, "the mine slows down");
            for _ in 0..40 {
                tick(&mut app);
            }
            assert!(app.world().get_entity(mine).is_err(), "the mine burst");
            let world = app.world_mut();
            let shards = world.query::<&Bullet>().iter(world).filter(|b| b.faction == Faction::Enemy).count();
            assert_eq!(shards, 8);
        }

        #[test]
        fn a_dasher_winds_up_then_rams_the_player() {
            let mut app = test_app();
            let ship = {
                let world = app.world_mut();
                world.query_filtered::<&PlanePos, With<Player>>().single(world).expect("ship").curr
            };
            let def = EnemyDef {
                hp: 3,
                radius: 0.6,
                score: 0,
                path: PathDef::Straight { vel: Vec2::ZERO },
                fire: None,
                drop: None,
                model: "enemy_drone".into(),
                captive: None,
                leap: None,
                dash: Some(DashDef { after: 0.1, windup: 0.2, speed: 30.0 }),
                split: None,
                scale: 1.0,
            tint: None,
            locust: None,
            stoop: None,
            snipe: None,
            };
            app.world_mut()
                .run_system_once(move |mut commands: Commands| {
                    spawn_enemy(&mut commands, "dasher", &def, ship + Vec2::new(8.0, 0.0))
                })
                .expect("spawns");
            app.world_mut().resource_mut::<crate::mechanics::lives::Lives>().0 = 3;
            for _ in 0..120 {
                tick(&mut app);
            }
            assert_eq!(app.world().resource::<crate::mechanics::lives::Lives>().0, 2);
            assert_eq!(enemy_count(&mut app), 0, "the dasher is spent");
        }
    }

    #[test]
    fn mine_pulse_quickens_and_grows_towards_the_burst() {
        assert_eq!(mine_pulse(2.0, 2.0), 1.0);
        let late = (0..200).map(|i| mine_pulse(0.2 - i as f32 * 0.001, 2.0)).fold(0.0, f32::max);
        assert!(late > 1.1 && late <= 1.25);
    }
}

#[cfg(test)]
mod path_tests {
    use crate::enemies::{PathDef, path_pos, triangle_wave};
    use crate::render::models::ModelTint;
    use bevy::prelude::*;

    #[test]
    fn loop_returns_to_its_course_after_a_full_turn() {
        let path = PathDef::Loop { vel: Vec2::new(-4.0, 0.0), radius: 2.0, period: 2.0 };
        let spawn = Vec2::new(10.0, 0.0);
        assert!(path_pos(&path, spawn, 0.0).0.distance(spawn) < 1e-5);
        // Half way round it is a full diameter above its course.
        let top = path_pos(&path, spawn, 1.0).0;
        assert!((top.y - 4.0).abs() < 1e-4);
        assert!(path_pos(&path, spawn, 2.0).0.distance(Vec2::new(2.0, 0.0)) < 1e-4);
    }

    #[test]
    fn zigzag_turns_sharply_between_its_extremes() {
        assert!(triangle_wave(0.0).abs() < 1e-5);
        assert!((triangle_wave(0.25) - 1.0).abs() < 1e-5);
        assert!(triangle_wave(0.5).abs() < 1e-5);
        assert!((triangle_wave(0.75) + 1.0).abs() < 1e-5);
        let path = PathDef::Zigzag { vel: Vec2::new(-5.0, 0.0), amp: 2.0, period: 1.0 };
        let up = path_pos(&path, Vec2::ZERO, 0.25).0;
        assert!((up.y - 2.0).abs() < 1e-4);
    }

    #[test]
    fn arc_dives_and_climbs_back() {
        let path = PathDef::Arc { vel: Vec2::new(-6.0, 0.0), drop: 5.0, secs: 2.0 };
        let spawn = Vec2::new(12.0, 4.0);
        assert!((path_pos(&path, spawn, 1.0).0.y - -1.0).abs() < 1e-4);
        assert!((path_pos(&path, spawn, 2.0).0.y - 4.0).abs() < 1e-4);
        assert!((path_pos(&path, spawn, 3.0).0.y - 4.0).abs() < 1e-4);
    }

    #[test]
    fn tint_recolours_and_adds_glow() {
        let tint = ModelTint { color: LinearRgba::rgb(1.0, 0.5, 0.0), glow: LinearRgba::rgb(0.0, 0.0, 2.0) };
        let base = StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::rgb(0.8, 0.8, 0.8)),
            emissive: LinearRgba::rgb(0.1, 0.1, 0.1),
            ..default()
        };
        let tinted = tint.apply(&base);
        let c = tinted.base_color.to_linear();
        assert!((c.red - 0.8).abs() < 1e-5 && (c.green - 0.4).abs() < 1e-5 && c.blue.abs() < 1e-5);
        assert!((tinted.emissive.blue - 2.1).abs() < 1e-5);
        assert!(!tinted.fog_enabled);
    }
}

//! The savanna's hunters: enemy behaviours that go after the ship.
//!
//! * **Locusts** ([`LocustDef`]) come in swarms that chase the ship for a
//!   while, each on its own jittery course, and sting it on contact.
//! * **Vultures** ([`StoopDef`]) circle at the top of the screen, shudder,
//!   and stoop on a curve down through where the ship was, then climb away.
//! * **Poachers** ([`SnipeDef`]) creep through the tall grass out of reach,
//!   rise, track the ship with a red sight line that locks before the shot,
//!   fire once and duck again.
//!
//! Each is opt-in data on an [`EnemyDef`], so a level file can mix them
//! into any enemy.

use std::f32::consts::TAU;

use bevy::ecs::system::EntityCommands;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::time::Fixed;
use serde::Deserialize;

use crate::combat::patterns::Pattern;
use crate::combat::{BulletAssets, BulletKind, EnemyKilled, Hostile, Invulnerable, PlayerHit};
use crate::core::{Collider, GameSet, InPlane, PLAY_HALF_H, PlanePos};
use crate::enemies::{Enemy, EnemyBehaviour, EnemyDef, FireDef, PathDef, fire_pattern};
use crate::player::Player;
use crate::tactics::shudder;

/// A locust: chases the ship at `speed` for `chase` seconds, turning at
/// `turn` (higher is nimbler), then flies off to the left.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct LocustDef {
    pub speed: f32,
    pub turn: f32,
    pub chase: f32,
}

/// A vulture: `after` seconds from spawning it shudders for `windup`, then
/// stoops through the ship's position at `speed`.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct StoopDef {
    pub after: f32,
    pub windup: f32,
    pub speed: f32,
}

/// A poacher: hidden `hide` seconds between shots, aims for `aim` seconds
/// (the last [`SNIPE_LOCK`] of it locked), then fires one dart at
/// `shot_speed`. Hidden, it sits `sink` below the grass and cannot be hit.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct SnipeDef {
    pub hide: f32,
    pub aim: f32,
    pub shot_speed: f32,
    #[serde(default = "default_sink")]
    pub sink: f32,
}

fn default_sink() -> f32 {
    1.4
}

/// Seconds at the end of a poacher's aim when the sight stops tracking.
pub const SNIPE_LOCK: f32 = 0.3;
/// Seconds a poacher takes to rise out of or duck back into the grass.
pub const SNIPE_RISE: f32 = 0.35;
/// How far ahead of the poacher's muzzle the sight line reaches.
pub const SIGHT_LENGTH: f32 = 45.0;
/// Where the climbing vulture leaves the screen, above the top edge.
pub const STOOP_EXIT_Y: f32 = PLAY_HALF_H + 5.0;

/// Adds the hunter components an enemy definition asks for.
pub fn insert_hunter(entity: &mut EntityCommands, def: &EnemyDef) {
    let seed = entity.id().index_u32();
    if let Some(locust) = def.locust {
        entity.insert((
            Locust {
                def: locust,
                vel: Vec2::NEG_X * locust.speed,
                age: 0.0,
                seed: unit_hash(seed) * TAU,
            },
            Stings,
        ));
    }
    if let Some(stoop) = def.stoop {
        entity.insert(Stooper {
            def: stoop,
            state: StoopState::Circling,
        });
    }
    if let Some(snipe) = def.snipe {
        // Starts hidden: out of reach until it first rises.
        entity.insert(Poacher {
            def: snipe,
            state: SnipeState::Hidden { left: snipe.hide * (0.5 + 0.5 * unit_hash(seed ^ 0x51)) },
        });
        entity.remove::<Hostile>();
    }
}

fn unit_hash(a: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65_535.0
}

/// An enemy that hurts the ship by touching it, and dies doing so.
#[derive(Component, Debug, Clone, Copy)]
pub struct Stings;

/// A locust's chase.
#[derive(Component, Debug, Clone, Copy)]
pub struct Locust {
    pub def: LocustDef,
    pub vel: Vec2,
    pub age: f32,
    /// Phase of its own weave, so a swarm never flies as one.
    pub seed: f32,
}

/// The heading a locust wants: at the ship while it chases, weaving across
/// the line, then away to the left.
pub fn locust_heading(locust: &Locust, pos: Vec2, ship: Option<Vec2>) -> Vec2 {
    let speed = locust.def.speed;
    let chasing = locust.age < locust.def.chase;
    let base = match ship.filter(|_| chasing) {
        Some(ship) => (ship - pos).try_normalize().unwrap_or(Vec2::NEG_X),
        None => Vec2::NEG_X,
    };
    let weave = (locust.age * 9.0 + locust.seed).sin() * 0.45 + (locust.age * 3.1 + locust.seed * 2.0).sin() * 0.25;
    let leave = if chasing { 1.0 } else { 1.3 };
    (base + base.perp() * weave).normalize_or(Vec2::NEG_X) * speed * leave
}

/// Steers every locust after its path step and sets the next one.
fn steer_locusts(
    time: Res<Time<Fixed>>,
    players: Query<&PlanePos, (With<Player>, Without<Locust>)>,
    mut locusts: Query<(&mut Locust, &mut Enemy, &mut EnemyBehaviour, &PlanePos)>,
) {
    let dt = time.delta_secs();
    let ship = players.iter().next().map(|pos| pos.curr);
    for (mut locust, mut enemy, mut behaviour, pos) in &mut locusts {
        locust.age += dt;
        let wanted = locust_heading(&locust, pos.curr, ship);
        let blend = 1.0 - (-locust.def.turn * dt).exp();
        locust.vel = locust.vel.lerp(wanted, blend);
        enemy.spawn = pos.curr;
        enemy.age = 0.0;
        behaviour.path = PathDef::Straight { vel: locust.vel };
    }
}

/// Where a vulture is in its attack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StoopState {
    /// Following its path along the top of the screen.
    Circling,
    /// Shuddering in place before the dive; `since` seconds in.
    Winding { since: f32 },
    /// On its curve down through the ship's position and away.
    Stooping,
}

/// A vulture's attack state.
#[derive(Component, Debug, Clone, Copy)]
pub struct Stooper {
    pub def: StoopDef,
    pub state: StoopState,
}

/// The curve of a stoop from `from` down through `target` and up out of the
/// top of the screen, as a [`PathDef::Curve`] relative to `from`.
pub fn stoop_curve(from: Vec2, target: Vec2, speed: f32) -> PathDef {
    let run = (from.x - target.x).abs().max(5.0);
    let exit = Vec2::new(target.x - run, STOOP_EXIT_Y);
    // The control point that makes the curve pass through the target halfway.
    let via = 2.0 * target - 0.5 * (from + exit);
    let length = from.distance(target) + target.distance(exit);
    PathDef::Curve {
        via: via - from,
        to: exit - from,
        secs: length / speed.max(1e-3),
    }
}

fn advance_stoopers(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    players: Query<&PlanePos, (With<Player>, Without<Stooper>)>,
    mut vultures: Query<(Entity, &mut Stooper, &mut Enemy, &mut EnemyBehaviour, &mut PlanePos), With<InPlane>>,
) {
    let dt = time.delta_secs();
    let ship = players.iter().next().map(|pos| pos.curr);
    for (entity, mut vulture, mut enemy, mut behaviour, mut pos) in &mut vultures {
        match vulture.state {
            StoopState::Circling => {
                if enemy.age >= vulture.def.after {
                    vulture.state = StoopState::Winding { since: 0.0 };
                }
            }
            StoopState::Winding { since } => {
                let since = since + dt;
                if since >= vulture.def.windup {
                    let target = ship.unwrap_or(pos.curr + Vec2::new(-6.0, -8.0));
                    behaviour.path = stoop_curve(pos.curr, target, vulture.def.speed);
                    behaviour.fire = None;
                    enemy.spawn = pos.curr;
                    enemy.age = 0.0;
                    vulture.state = StoopState::Stooping;
                    commands.entity(entity).insert(Stings);
                } else {
                    // Hold still against the path while it shudders.
                    vulture.state = StoopState::Winding { since };
                    enemy.age -= dt;
                    pos.curr += shudder(since, vulture.def.windup) * 0.5;
                }
            }
            StoopState::Stooping => {}
        }
    }
}

/// Where a poacher is in its cycle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SnipeState {
    /// Down in the grass, out of reach, `left` seconds before it rises.
    Hidden { left: f32 },
    /// Rising out of the grass.
    Rising { since: f32 },
    /// Aiming at `target`; tracking until the last [`SNIPE_LOCK`].
    Aiming { since: f32, target: Vec2 },
    /// Ducking back down after the shot.
    Ducking { since: f32 },
}

/// A poacher's hunt.
#[derive(Component, Debug, Clone, Copy)]
pub struct Poacher {
    pub def: SnipeDef,
    pub state: SnipeState,
}

impl Poacher {
    /// How far down in the grass it is: 1 hidden, 0 standing.
    pub fn sunk(&self) -> f32 {
        match self.state {
            SnipeState::Hidden { .. } => 1.0,
            SnipeState::Rising { since } => 1.0 - (since / SNIPE_RISE).clamp(0.0, 1.0),
            SnipeState::Aiming { .. } => 0.0,
            SnipeState::Ducking { since } => (since / SNIPE_RISE).clamp(0.0, 1.0),
        }
    }

    /// The sight line's target and whether it is locked, while aiming.
    pub fn sight(&self) -> Option<(Vec2, bool)> {
        match self.state {
            SnipeState::Aiming { since, target } => Some((target, since >= self.def.aim - SNIPE_LOCK)),
            _ => None,
        }
    }

    /// Steps the cycle by `dt`. Returns where to fire when the shot is due.
    pub fn step(&mut self, dt: f32, ship: Option<Vec2>, muzzle: Vec2) -> Option<Vec2> {
        let def = self.def;
        let mut shot = None;
        self.state = match self.state {
            SnipeState::Hidden { left } if left - dt <= 0.0 => SnipeState::Rising { since: 0.0 },
            SnipeState::Hidden { left } => SnipeState::Hidden { left: left - dt },
            SnipeState::Rising { since } if since + dt >= SNIPE_RISE => SnipeState::Aiming {
                since: 0.0,
                target: ship.unwrap_or(muzzle + Vec2::new(-10.0, 4.0)),
            },
            SnipeState::Rising { since } => SnipeState::Rising { since: since + dt },
            SnipeState::Aiming { since, target } => {
                let since = since + dt;
                if since >= def.aim {
                    shot = Some(target);
                    SnipeState::Ducking { since: 0.0 }
                } else if since < def.aim - SNIPE_LOCK {
                    SnipeState::Aiming { since, target: ship.unwrap_or(target) }
                } else {
                    SnipeState::Aiming { since, target }
                }
            }
            SnipeState::Ducking { since } if since + dt >= SNIPE_RISE => SnipeState::Hidden { left: def.hide },
            SnipeState::Ducking { since } => SnipeState::Ducking { since: since + dt },
        };
        shot
    }
}

/// Where a poacher's shot leaves from: the top of its body.
pub fn muzzle(pos: Vec2, collider: &Collider) -> Vec2 {
    pos + Vec2::new(-0.2, collider.radius * 0.6)
}

/// Runs each poacher's cycle after the ground path has placed it, sinks it
/// into the grass and fires its shot.
fn hunt_with_poachers(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    assets: Res<BulletAssets>,
    players: Query<&PlanePos, (With<Player>, Without<Poacher>)>,
    mut poachers: Query<(Entity, &mut Poacher, &mut PlanePos, &Collider, Has<Hostile>)>,
) {
    let dt = time.delta_secs();
    let ship = players.iter().next().map(|pos| pos.curr);
    for (entity, mut poacher, mut pos, collider, hostile) in &mut poachers {
        let standing = muzzle(pos.curr, collider);
        if let Some(target) = poacher.step(dt, ship, standing) {
            let fire = FireDef {
                pattern: Pattern::Aimed {
                    count: 1,
                    spread_deg: 0.0,
                    speed: poacher.def.shot_speed / BulletKind::Dart.speed_multiplier(),
                },
                interval: 0.0,
                start_delay: 0.0,
                bullet: BulletKind::Dart,
                fuse: None,
            };
            fire_pattern(&mut commands, &assets, &fire, standing, target, 0);
        }
        let sunk = poacher.sunk();
        pos.curr.y -= poacher.def.sink * sunk;
        // Bullets pass over a poacher deep in the grass.
        let reachable = sunk < 0.6;
        if reachable != hostile {
            if reachable {
                commands.entity(entity).insert(Hostile);
            } else {
                commands.entity(entity).remove::<Hostile>();
            }
        }
    }
}

/// Stinging enemies that touch the ship hurt it and die.
fn stings_hit_player(
    mut commands: Commands,
    stingers: Query<(Entity, &PlanePos, &Collider), (With<Stings>, With<InPlane>)>,
    players: Query<(&PlanePos, &Collider, Has<Invulnerable>), (With<Player>, With<InPlane>)>,
    mut hit: MessageWriter<PlayerHit>,
    mut killed: MessageWriter<EnemyKilled>,
) {
    let mut hurt = false;
    for (entity, pos, collider) in &stingers {
        for (ship, ship_collider, invulnerable) in &players {
            if pos.curr.distance(ship.curr) >= collider.radius * 0.75 + ship_collider.radius {
                continue;
            }
            if !invulnerable && !hurt {
                hit.write(PlayerHit { pos: ship.curr });
                hurt = true;
            }
            killed.write(EnemyKilled {
                entity,
                pos: pos.curr,
                score: 0,
                drop: None,
                captive: None,
                swarm: None,
                radius: collider.radius,
            });
            commands.entity(entity).despawn();
            break;
        }
    }
}

/// The red sight line a poacher aims with.
#[derive(Component, Debug, Clone, Copy)]
pub struct SniperSight;

/// Mesh and materials for poachers' sight lines.
#[derive(Resource, Debug, Clone, Default)]
pub struct HunterAssets {
    beam: Handle<Mesh>,
    tracking: Handle<StandardMaterial>,
    locked: Handle<StandardMaterial>,
}

fn setup_hunter_assets(
    mut commands: Commands,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_mut()) else {
        return;
    };
    let beam = |glow: LinearRgba, alpha: f32| StandardMaterial {
        base_color: Color::srgba(1.0, 0.2, 0.15, alpha),
        emissive: glow,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        fog_enabled: false,
        ..default()
    };
    commands.insert_resource(HunterAssets {
        beam: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        tracking: materials.add(beam(LinearRgba::rgb(2.0, 0.15, 0.1), 0.35)),
        locked: materials.add(beam(LinearRgba::rgb(9.0, 0.8, 0.5), 0.9)),
    });
}

/// Gives every new poacher a hidden sight line.
fn attach_sights(mut commands: Commands, assets: Res<HunterAssets>, poachers: Query<Entity, Added<Poacher>>) {
    if assets.beam == Handle::default() {
        return;
    }
    for entity in &poachers {
        let sight = commands
            .spawn((
                SniperSight,
                Mesh3d(assets.beam.clone()),
                MeshMaterial3d(assets.tracking.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .id();
        commands.entity(entity).add_child(sight);
    }
}

/// Points each sight line from the muzzle past the ship; thin while
/// tracking, thick and bright once locked.
fn aim_sights(
    assets: Res<HunterAssets>,
    poachers: Query<(&Poacher, &PlanePos, &Collider, &Children)>,
    mut sights: Query<
        (&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>),
        With<SniperSight>,
    >,
) {
    for (poacher, pos, collider, children) in &poachers {
        for child in children.iter() {
            let Ok((mut transform, mut visibility, mut material)) = sights.get_mut(child) else {
                continue;
            };
            let Some((target, locked)) = poacher.sight() else {
                if *visibility != Visibility::Hidden {
                    *visibility = Visibility::Hidden;
                }
                continue;
            };
            let from = muzzle(pos.curr, collider) - pos.curr;
            let direction = (target - muzzle(pos.curr, collider)).normalize_or(Vec2::NEG_X);
            let width = if locked { 0.09 } else { 0.035 };
            let middle = from + direction * SIGHT_LENGTH * 0.5;
            *transform = Transform::from_translation(middle.extend(0.05))
                .with_rotation(Quat::from_rotation_z(direction.to_angle()))
                .with_scale(Vec3::new(SIGHT_LENGTH, width, width));
            *visibility = Visibility::Inherited;
            let wanted = if locked { &assets.locked } else { &assets.tracking };
            if material.0 != *wanted {
                material.0 = wanted.clone();
            }
        }
    }
}

/// Wires up the hunters' behaviours and sight lines.
pub struct HuntersPlugin;

impl Plugin for HuntersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HunterAssets>()
            .add_systems(Startup, setup_hunter_assets)
            .add_systems(Update, (attach_sights, aim_sights).chain())
            .add_systems(
                FixedUpdate,
                (
                    (steer_locusts, advance_stoopers, hunt_with_poachers)
                        .in_set(GameSet::Movement)
                        .after(crate::enemies::advance_enemies),
                    stings_hit_player.in_set(GameSet::Collision),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemies::{curve_point, path_pos};

    fn snipe() -> SnipeDef {
        SnipeDef { hide: 1.0, aim: 1.0, shot_speed: 16.0, sink: 1.4 }
    }

    #[test]
    fn stoop_passes_through_the_target_and_climbs_out() {
        let from = Vec2::new(8.0, 7.5);
        let target = Vec2::new(-4.0, -3.0);
        let path = stoop_curve(from, target, 14.0);
        let PathDef::Curve { secs, .. } = path else { panic!("a curve") };
        let mid = path_pos(&path, from, secs * 0.5).0;
        assert!(mid.distance(target) < 1e-3, "{mid}");
        assert!(path_pos(&path, from, secs).0.y > PLAY_HALF_H, "climbs out of the top");
        assert!(path_pos(&path, from, 0.0).0.distance(from) < 1e-5);
    }

    #[test]
    fn curve_continues_straight_past_its_end() {
        let (via, to) = (Vec2::new(2.0, -4.0), Vec2::new(4.0, 0.0));
        let end = curve_point(via, to, 2.0, 2.0);
        let later = curve_point(via, to, 2.0, 3.0);
        assert!(end.distance(to) < 1e-5);
        assert!((later - end).normalize().distance((to - via).normalize()) < 1e-4);
    }

    #[test]
    fn locusts_chase_then_leave() {
        let mut locust = Locust {
            def: LocustDef { speed: 6.0, turn: 3.0, chase: 2.0 },
            vel: Vec2::NEG_X,
            age: 0.5,
            seed: 0.0,
        };
        let chase = locust_heading(&locust, Vec2::new(0.0, -5.0), Some(Vec2::new(0.0, 5.0)));
        assert!(chase.y > 0.0, "heads for the ship: {chase}");
        locust.age = 3.0;
        let leave = locust_heading(&locust, Vec2::new(0.0, -5.0), Some(Vec2::new(0.0, 5.0)));
        assert!(leave.x < 0.0 && leave.x.abs() > leave.y.abs(), "leaves left: {leave}");
    }

    #[test]
    fn poacher_hides_rises_aims_locks_fires_and_ducks() {
        let mut poacher = Poacher { def: snipe(), state: SnipeState::Hidden { left: 0.5 } };
        let dt = 0.05;
        let mut ship = Vec2::new(-5.0, 0.0);
        let mut shots = Vec::new();
        let mut locked_at = None;
        for step in 0..120 {
            if let Some(shot) = poacher.step(dt, Some(ship), Vec2::ZERO) {
                shots.push(shot);
            }
            if let Some((target, true)) = poacher.sight()
                && locked_at.is_none()
            {
                locked_at = Some(target);
            }
            if step == 30 {
                assert_eq!(poacher.sunk(), 0.0, "standing while it aims");
            }
            ship.y += 0.05;
        }
        assert!(!shots.is_empty(), "fires");
        assert_eq!(Some(shots[0]), locked_at, "fires where the sight locked, not where the ship went");
        assert!(shots.len() <= 3);
        let hidden = Poacher { def: snipe(), state: SnipeState::Hidden { left: 1.0 } };
        assert_eq!(hidden.sunk(), 1.0);
        assert!(hidden.sight().is_none());
    }

    mod app {
        use super::super::*;
        use crate::level::data::parse_level;
        use crate::state::AppState;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::state::app::StatesPlugin;
        use std::time::Duration;

        const LEVEL: &str = r#"(name: "T", scroll_speed: 4.0, sections: [], events: [], terrain: (),
            enemies: {
                "poacher": (hp: 5, radius: 0.6, score: 10, path: Ground(speed: 0.0), fire: None,
                    drop: None, model: "ground_tank", captive: None,
                    snipe: Some((hide: 0.5, aim: 1.0, shot_speed: 16.0))),
                "locust": (hp: 1, radius: 0.35, score: 5, path: Straight(vel: (-6.0, 0.0)), fire: None,
                    drop: None, model: "flock_flyer", captive: None,
                    locust: Some((speed: 6.0, turn: 3.0, chase: 4.0))),
            })"#;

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

        fn spawn(app: &mut App, id: &'static str, at: Vec2) -> Entity {
            let level = parse_level(LEVEL).expect("test level parses");
            let def = level.enemies[id].clone();
            let entity = app
                .world_mut()
                .run_system_once(move |mut commands: Commands| crate::enemies::spawn_enemy(&mut commands, id, &def, at))
                .expect("spawns");
            app.world_mut().flush();
            entity
        }

        #[test]
        fn a_hidden_poacher_cannot_be_shot_until_it_rises() {
            let mut app = test_app();
            let poacher = spawn(&mut app, "poacher", Vec2::new(8.0, -4.0));
            tick(&mut app);
            assert!(app.world().get::<Hostile>(poacher).is_none(), "hidden in the grass");
            let mut rose = false;
            for _ in 0..240 {
                tick(&mut app);
                if app.world().get::<Hostile>(poacher).is_some() {
                    rose = true;
                    break;
                }
            }
            assert!(rose, "rises within two seconds");
        }

        #[test]
        fn a_locust_closes_in_on_the_ship() {
            let mut app = test_app();
            let ship = {
                let world = app.world_mut();
                world.query_filtered::<&PlanePos, With<Player>>().single(world).expect("a ship").curr
            };
            let locust = spawn(&mut app, "locust", ship + Vec2::new(8.0, 4.0));
            let start = app.world().get::<PlanePos>(locust).unwrap().curr.distance(ship);
            for _ in 0..60 {
                tick(&mut app);
            }
            let now = app.world().get::<PlanePos>(locust).map(|pos| pos.curr.distance(ship));
            assert!(now.is_none_or(|now| now < start - 2.0), "closes in: {start} -> {now:?}");
        }
    }
}

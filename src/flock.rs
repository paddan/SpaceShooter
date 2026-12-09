//! Flocks: groups of enemies that share one path and move as a herd.
//!
//! A `Flock` timeline event spawns an optional leader and its members at
//! formation offsets from one anchor. Every member follows the same path from
//! its own slot, so the formation holds by itself; a small per-member jitter
//! keeps it from looking rigid. When the leader is killed the flock breaks
//! up: flyers scatter away from where it died and stop shooting, ground
//! beasts stampede on faster and wilder. A flock of flyers without a leader
//! breaks up as soon as one of them is shot down.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::combat::Health;
use crate::core::{GameSet, PlanePos};
use crate::enemies::{Enemy, EnemyBehaviour, PathDef, SwarmMember, SwarmRegistry, advance_enemies, leap_beasts};
use crate::level::data::Formation;

/// Largest jitter offset on each axis, in world units.
pub const FLOCK_JITTER: f32 = 0.3;
/// How fast scattering flyers flee from where their leader died.
pub const SCATTER_SPEED: f32 = 7.0;
/// How much faster ground beasts run once their leader is dead.
pub const WILD_SPEED_FACTOR: f32 = 1.7;

/// A member of flock `flock`; `seed` decorrelates its jitter.
#[derive(Component, Debug, Clone, Copy)]
pub struct FlockMember {
    pub flock: u32,
    pub seed: f32,
}

/// The leader of flock `.0`.
#[derive(Component, Debug, Clone, Copy)]
pub struct FlockLeader(pub u32);

/// A member whose flock has broken up.
#[derive(Component, Debug, Clone, Copy)]
pub struct Scattered;

/// Where a planned spawn sits in its flock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlockSlot {
    pub flock: u32,
    pub leader: bool,
    pub seed: f32,
}

/// Hands out flock ids; reset on a checkpoint restart.
#[derive(Resource, Debug, Default)]
pub struct FlockIds(pub u32);

impl FlockIds {
    pub fn allocate(&mut self) -> u32 {
        let id = self.0;
        self.0 = self.0.wrapping_add(1);
        id
    }
}

/// Offset of slot `index` from the flock's anchor. Slot 0 is the leader's.
pub fn formation_offset(formation: Formation, index: u32, spacing: Vec2) -> Vec2 {
    if index == 0 {
        return Vec2::ZERO;
    }
    match formation {
        Formation::Line => spacing * index as f32,
        Formation::Vee => {
            let rank = index.div_ceil(2) as f32;
            let sign = if index % 2 == 1 { 1.0 } else { -1.0 };
            Vec2::new(rank * spacing.x, sign * rank * spacing.y)
        }
        Formation::Cluster => {
            const GOLDEN_ANGLE: f32 = 2.399_963;
            let angle = index as f32 * GOLDEN_ANGLE;
            let radius = spacing.x * (index as f32).sqrt();
            Vec2::new(angle.cos(), angle.sin()) * radius
        }
    }
}

/// Smooth wandering offset of a member `t` seconds after it spawned.
pub fn flock_jitter(t: f32, seed: f32) -> Vec2 {
    let slow = TAU * t / 2.3;
    let fast = TAU * t / 1.7;
    Vec2::new(
        0.18 * (fast + seed).sin() + 0.12 * (slow + seed * 1.7).sin(),
        0.18 * (slow + seed * 2.3).sin() + 0.12 * (fast + seed * 0.6).sin(),
    )
}

/// Velocity of a flyer fleeing from `leader`: away from it, drifting left
/// with the scroll.
pub fn scatter_velocity(member: Vec2, leader: Vec2) -> Vec2 {
    let away = (member - leader).try_normalize().unwrap_or(Vec2::Y);
    away * SCATTER_SPEED + Vec2::new(-3.0, 0.0)
}

fn walks(path: &PathDef) -> bool {
    matches!(path, PathDef::Ground { .. })
}

/// Breaks one member out of its flock: flyers flee from `from` and stop
/// shooting, ground beasts run on faster. The path restarts where the member
/// is now.
pub fn scatter_member(
    commands: &mut Commands,
    entity: Entity,
    enemy: &mut Enemy,
    behaviour: &mut EnemyBehaviour,
    pos: Vec2,
    from: Vec2,
) {
    enemy.spawn = pos;
    enemy.age = 0.0;
    enemy.next_fire = None;
    behaviour.path = match behaviour.path {
        PathDef::Ground { speed } => PathDef::Ground {
            speed: speed * WILD_SPEED_FACTOR,
        },
        _ => {
            behaviour.fire = None;
            PathDef::Straight {
                vel: scatter_velocity(pos, from),
            }
        }
    };
    commands.entity(entity).insert(Scattered);
}

/// A broken flock scatters off screen and can no longer be wiped out, so
/// the kill that breaks it completes its wave and pays the reward.
fn pay_on_this_kill(swarms: &mut SwarmRegistry, wave: Option<&SwarmMember>) {
    if let Some(state) = wave.and_then(|wave| swarms.waves.get_mut(&wave.0)) {
        state.remaining = 1;
    }
}

type Members<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static FlockMember, &'static mut Enemy, &'static mut EnemyBehaviour, &'static PlanePos),
    Without<Scattered>,
>;

/// A killed leader breaks up its flock. A leader that leaves alive (off
/// screen, checkpoint restart) does not.
fn leader_down(
    remove: On<Remove<FlockLeader>>,
    mut commands: Commands,
    leaders: Query<(&FlockLeader, &Health, &PlanePos, Option<&SwarmMember>)>,
    mut members: Members,
    mut swarms: ResMut<SwarmRegistry>,
) {
    let Ok((leader, health, at, wave)) = leaders.get(remove.entity) else {
        return;
    };
    if health.hp > 0 {
        return;
    }
    pay_on_this_kill(&mut swarms, wave);
    let (flock, from) = (leader.0, at.curr);
    for (entity, member, mut enemy, mut behaviour, pos) in &mut members {
        if member.flock == flock {
            scatter_member(&mut commands, entity, &mut enemy, &mut behaviour, pos.curr, from);
        }
    }
}

/// A shot-down flyer breaks up a flock that has no leader.
fn member_down(
    remove: On<Remove<FlockMember>>,
    mut commands: Commands,
    leaders: Query<&FlockLeader>,
    mut members: Members,
    fallen: Query<(&FlockMember, &Health, &PlanePos, Option<&SwarmMember>)>,
    mut swarms: ResMut<SwarmRegistry>,
) {
    let Ok((dead, health, at, wave)) = fallen.get(remove.entity) else {
        return;
    };
    // A scattered member's flock has already broken up.
    let Ok((.., behaviour, _)) = members.get(remove.entity) else {
        return;
    };
    if health.hp > 0 || walks(&behaviour.path) {
        return;
    }
    let (flock, from) = (dead.flock, at.curr);
    if leaders.iter().any(|leader| leader.0 == flock) {
        return;
    }
    pay_on_this_kill(&mut swarms, wave);
    for (entity, member, mut enemy, mut behaviour, pos) in &mut members {
        if entity != remove.entity && member.flock == flock {
            scatter_member(&mut commands, entity, &mut enemy, &mut behaviour, pos.curr, from);
        }
    }
}

/// Lets each member wander a little around its slot. Ground beasts only
/// wander along the ground.
fn apply_flock_jitter(
    mut members: Query<(&FlockMember, &Enemy, &EnemyBehaviour, &mut PlanePos), Without<Scattered>>,
) {
    for (member, enemy, behaviour, mut pos) in &mut members {
        let mut jitter = flock_jitter(enemy.age, member.seed);
        if walks(&behaviour.path) {
            jitter.y = 0.0;
        }
        pos.curr += jitter;
    }
}

/// Wires up flock ids, jitter and break-up.
pub struct FlockPlugin;

impl Plugin for FlockPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FlockIds>()
            .add_observer(leader_down)
            .add_observer(member_down)
            .add_systems(
                FixedUpdate,
                apply_flock_jitter
                    .in_set(GameSet::Movement)
                    .after(advance_enemies)
                    .after(leap_beasts),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::state::app::StatesPlugin;

    use crate::enemies::{EnemyDef, spawn_enemy};
    use crate::level::data::parse_level;
    use crate::level::timeline::{LevelClock, PendingSpawns};
    use crate::state::AppState;

    const FORMATIONS: [Formation; 3] = [Formation::Line, Formation::Vee, Formation::Cluster];

    #[test]
    fn formation_offsets_are_distinct_and_lead_at_origin() {
        let spacing = Vec2::new(1.2, 0.8);
        for formation in FORMATIONS {
            assert_eq!(formation_offset(formation, 0, spacing), Vec2::ZERO);
            let points: Vec<Vec2> = (0..8).map(|i| formation_offset(formation, i, spacing)).collect();
            for (i, a) in points.iter().enumerate() {
                for b in &points[i + 1..] {
                    assert!(a.distance(*b) > 1e-3, "{formation:?} repeats a slot: {points:?}");
                }
            }
        }
        let one = formation_offset(Formation::Vee, 1, spacing);
        let two = formation_offset(Formation::Vee, 2, spacing);
        assert_eq!(one.x, two.x);
        assert_eq!(one.y, -two.y);
        assert!(one.x > 0.0 && two.x > 0.0, "the vee trails its leader");
        assert_eq!(formation_offset(Formation::Line, 3, spacing), spacing * 3.0);
    }

    #[test]
    fn jitter_is_small_and_moves() {
        for step in 0..400 {
            let j = flock_jitter(step as f32 * 0.05, 0.7);
            assert!(j.x.abs() <= FLOCK_JITTER && j.y.abs() <= FLOCK_JITTER, "{j:?}");
        }
        assert!(flock_jitter(0.0, 0.7).distance(flock_jitter(1.0, 0.7)) > 1e-3);
        assert!(flock_jitter(1.0, 0.7).distance(flock_jitter(1.0, 2.9)) > 1e-3);
    }

    #[test]
    fn scatter_points_away_from_leader() {
        let v = scatter_velocity(Vec2::new(2.0, 1.0), Vec2::ZERO);
        let away = v - Vec2::new(-3.0, 0.0);
        assert!(away.dot(Vec2::new(2.0, 1.0)) > 0.0);
        assert!((away.length() - SCATTER_SPEED).abs() < 1e-4);
        assert!(scatter_velocity(Vec2::ONE, Vec2::ONE).is_finite());
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        app
    }

    fn def(path: PathDef) -> EnemyDef {
        EnemyDef {
            hp: 1,
            radius: 0.5,
            score: 10,
            path,
            fire: None,
            drop: None,
            model: "flock_flyer".into(),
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

    fn spawn(app: &mut App, path: PathDef, at: Vec2, tag: impl Bundle) -> Entity {
        let def = def(path);
        app.world_mut()
            .run_system_once({
            let mut tag = Some(tag);
            move |mut commands: Commands| {
                let entity = spawn_enemy(&mut commands, "test", &def, at);
                if let Some(tag) = tag.take() {
                    commands.entity(entity).insert(tag);
                }
                entity
            }
        })
        .unwrap()
    }

    fn kill(app: &mut App, entity: Entity) {
        app.world_mut().get_mut::<Health>(entity).unwrap().hp = 0;
        app.world_mut().despawn(entity);
        app.world_mut().flush();
    }

    const WEAVE: PathDef = PathDef::Weave {
        vel: Vec2::new(-5.0, 0.0),
        amplitude: Vec2::new(0.5, 1.0),
        frequency: 0.4,
    };

    #[test]
    fn flock_event_spawns_leader_and_members() {
        let mut app = app();
        let level = parse_level(
            r#"(name: "F", scroll_speed: 5.0, sections: [], terrain: (),
                events: [(t: 0.0, kind: Flock(leader: Some("bull"), member: "runner",
                    at: (18.0, 3.0), count: 5, formation: Vee, spacing: (1.2, 0.8), interval: 0.0))],
                enemies: {
                    "bull": (hp: 8, radius: 0.85, score: 300, path: Straight(vel: (-4.0, 0.0)),
                        fire: None, drop: Some(Weapon), model: "herd_bull", captive: None),
                    "runner": (hp: 1, radius: 0.6, score: 50, path: Straight(vel: (-4.0, 0.0)),
                        fire: None, drop: None, model: "herd_runner", captive: None),
                })"#,
        )
        .expect("flock level parses");
        app.insert_resource(level);
        app.insert_resource(LevelClock::default());
        app.init_resource::<PendingSpawns>();
        app.world_mut().run_system_once(crate::level::enqueue_level_events).unwrap();
        app.world_mut().run_system_once(crate::level::spawn_pending).unwrap();
        app.world_mut().flush();

        let world = app.world_mut();
        let leaders: Vec<u32> = world.query::<&FlockLeader>().iter(world).map(|l| l.0).collect();
        assert_eq!(leaders.len(), 1);
        let members: Vec<(u32, Vec2)> = world
            .query::<(&FlockMember, &Enemy)>()
            .iter(world)
            .map(|(m, e)| (m.flock, e.spawn))
            .collect();
        assert_eq!(members.len(), 5);
        let spacing = Vec2::new(1.2, 0.8);
        for (flock, spawn) in &members {
            assert_eq!(*flock, leaders[0]);
            assert!(
                (1..=5).any(|i| formation_offset(Formation::Vee, i, spacing) + Vec2::new(18.0, 3.0) == *spawn),
                "member at {spawn} is not on a slot"
            );
        }
        let swarms = world.resource::<SwarmRegistry>();
        assert_eq!(swarms.waves.len(), 1);
        assert_eq!(swarms.waves.values().next().unwrap().remaining, 6);
    }

    #[test]
    fn killed_leader_scatters_flyers_and_maddens_ground_beasts() {
        let mut app = app();
        let leader = spawn(&mut app, WEAVE, Vec2::new(10.0, 0.0), FlockLeader(3));
        let flyer = spawn(&mut app, WEAVE, Vec2::new(11.0, 1.0), FlockMember { flock: 3, seed: 0.1 });
        let beast = spawn(
            &mut app,
            PathDef::Ground { speed: 3.0 },
            Vec2::new(12.0, -4.0),
            FlockMember { flock: 3, seed: 0.2 },
        );
        app.world_mut().get_mut::<Enemy>(flyer).unwrap().age = 2.0;
        kill(&mut app, leader);

        let world = app.world();
        for member in [flyer, beast] {
            assert!(world.get::<Scattered>(member).is_some());
            let enemy = world.get::<Enemy>(member).unwrap();
            assert_eq!(enemy.age, 0.0);
            assert_eq!(enemy.spawn, world.get::<PlanePos>(member).unwrap().curr);
        }
        let flyer_behaviour = world.get::<EnemyBehaviour>(flyer).unwrap();
        let expected = scatter_velocity(Vec2::new(11.0, 1.0), Vec2::new(10.0, 0.0));
        assert!(matches!(flyer_behaviour.path, PathDef::Straight { vel } if vel.distance(expected) < 1e-4));
        assert!(flyer_behaviour.fire.is_none());
        assert!(matches!(
            world.get::<EnemyBehaviour>(beast).unwrap().path,
            PathDef::Ground { speed } if (speed - 5.1).abs() < 1e-4
        ));
    }

    fn tick(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time<bevy::time::Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(1.0 / 120.0));
        app.world_mut().run_schedule(FixedUpdate);
    }

    fn shoot(app: &mut App, target: Entity) {
        use crate::combat::{Bullet, Faction};
        use crate::core::Collider;
        let at = app.world().get::<PlanePos>(target).unwrap().curr;
        app.world_mut().spawn((
            Bullet { faction: Faction::Player, vel: Vec2::ZERO, damage: 1 },
            PlanePos::new(at),
            Collider { radius: 0.12 },
        ));
    }

    fn powerups(app: &mut App) -> usize {
        let world = app.world_mut();
        world.query::<&crate::mechanics::powerups::Powerup>().iter(world).count()
    }

    #[test]
    fn breaking_a_flock_pays_its_reward() {
        use crate::enemies::SwarmMember;
        use crate::mechanics::powerups::PowerupKind;
        // Leaderless flyers scatter on the first kill, which pays the wave.
        let mut app = app();
        let wave = app.world_mut().resource_mut::<SwarmRegistry>().register(4, Some(PowerupKind::Graze));
        let flyers: Vec<Entity> = (0..4)
            .map(|i| {
                spawn(&mut app, WEAVE, Vec2::new(8.0 + i as f32 * 1.5, 3.0), (FlockMember { flock: 9, seed: 0.0 }, SwarmMember(wave)))
            })
            .collect();
        shoot(&mut app, flyers[0]);
        tick(&mut app);
        assert_eq!(powerups(&mut app), 1, "breaking the flock pays its reward");

        // A led flock pays when its leader falls.
        let mut app = super::tests::app();
        let wave = app.world_mut().resource_mut::<SwarmRegistry>().register(3, Some(PowerupKind::Weapon));
        let leader = spawn(&mut app, WEAVE, Vec2::new(8.0, 3.0), (FlockLeader(4), SwarmMember(wave)));
        for i in 1..3 {
            spawn(&mut app, WEAVE, Vec2::new(8.0 + i as f32 * 1.5, 3.0), (FlockMember { flock: 4, seed: 0.0 }, SwarmMember(wave)));
        }
        shoot(&mut app, leader);
        tick(&mut app);
        assert_eq!(powerups(&mut app), 1, "the leader's kill pays the flock's reward");
    }

    #[test]
    fn leader_leaving_alive_does_not_scatter() {
        let mut app = app();
        let leader = spawn(&mut app, WEAVE, Vec2::new(10.0, 0.0), FlockLeader(1));
        let member = spawn(&mut app, WEAVE, Vec2::new(11.0, 1.0), FlockMember { flock: 1, seed: 0.0 });
        app.world_mut().despawn(leader);
        app.world_mut().flush();
        assert!(app.world().get::<Scattered>(member).is_none());
    }

    #[test]
    fn leaderless_flyers_scatter_when_one_is_shot() {
        let mut app = app();
        let flyers: Vec<Entity> = (0..4)
            .map(|i| spawn(&mut app, WEAVE, Vec2::new(10.0 + i as f32, 2.0), FlockMember { flock: 7, seed: i as f32 }))
            .collect();
        kill(&mut app, flyers[0]);
        for &flyer in &flyers[1..] {
            assert!(app.world().get::<Scattered>(flyer).is_some());
        }

        let herd: Vec<Entity> = (0..3)
            .map(|i| {
                spawn(
                    &mut app,
                    PathDef::Ground { speed: 3.0 },
                    Vec2::new(10.0 + i as f32, -4.0),
                    FlockMember { flock: 8, seed: i as f32 },
                )
            })
            .collect();
        kill(&mut app, herd[0]);
        for &beast in &herd[1..] {
            assert!(app.world().get::<Scattered>(beast).is_none(), "a herd runs on when one falls");
        }
    }
}

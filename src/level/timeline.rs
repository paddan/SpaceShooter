//! Level time, section tracking and checkpoints.
//!
//! The clock advances on the fixed timestep while playing. Events are consumed
//! from a half-open interval so a restart can rewind time without replaying the
//! events that were already handled before the checkpoint.

use bevy::prelude::*;

use crate::boss::{BossHealth, sandworm::BossPart};
use crate::render::enemy_motion::Collapse;
use crate::combat::Bullet;
use crate::enemies::{Enemy, SwarmRegistry};
use crate::mechanics::powerups::Powerup;

use super::data::{LevelData, LevelEvent, SectionDef};

/// Level time and scroll distance, advanced once per fixed tick.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct LevelClock {
    /// Current level time in seconds.
    pub t: f32,
    /// World units scrolled so far. Level x is `distance + screen_x`.
    pub distance: f32,
    /// Level time at the previous tick. Event processing uses `(prev_t, t]`.
    ///
    /// Kept explicitly (instead of deriving it from `t - dt`) so a restart can
    /// jump backwards without the next tick replaying old events.
    pub prev_t: f32,
    /// Scroll distance at the previous tick, for render interpolation.
    pub prev_distance: f32,
}

impl LevelClock {
    /// Scroll distance interpolated between the last two fixed ticks.
    ///
    /// Scenery and terrain use this so they move in step with the
    /// interpolated gameplay entities instead of in 120 Hz jumps.
    pub fn render_distance(&self, overstep_fraction: f32) -> f32 {
        self.prev_distance + (self.distance - self.prev_distance) * overstep_fraction
    }
}

/// [`LevelClock::render_distance`] for render systems, or 0 without a level.
pub fn render_distance(clock: Option<&LevelClock>, fixed: &Time<bevy::time::Fixed>) -> f32 {
    clock.map_or(0.0, |clock| clock.render_distance(fixed.overstep_fraction()))
}

/// Index of the section the clock is currently in.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CurrentSection(pub usize);

/// Sent whenever the section index changes, including checkpoints.
#[derive(Message, Debug, Clone, Copy)]
pub struct SectionChanged(pub usize);

/// A spawn the timeline has scheduled for a future level time.
#[derive(Debug, Clone)]
pub struct PlannedSpawn {
    /// Level time at which to spawn.
    pub t: f32,
    /// Enemy definition key in [`LevelData::enemies`].
    pub enemy: String,
    /// Spawn position in screen/playfield coordinates (level x is
    /// `distance + screen_x`).
    pub at: Vec2,
    /// Swarm wave this spawn belongs to, if any.
    pub swarm: Option<u32>,
}

/// Spawns queued by the timeline, waiting for their level time.
#[derive(Resource, Debug, Default)]
pub struct PendingSpawns(pub Vec<PlannedSpawn>);

/// Events due in the half-open interval `(prev_t, t]`.
///
/// At the very start of a level `prev_t == t == 0`; events at `t == 0` count as
/// due then, so a level can trigger content immediately. In every other case
/// an event exactly on `prev_t` has already been handled and is skipped.
pub fn due_events(
    events: &[LevelEvent],
    prev_t: f32,
    t: f32,
) -> impl Iterator<Item = &LevelEvent> {
    let at_start = prev_t == 0.0 && t == 0.0;
    events.iter().filter(move |event| {
        if at_start {
            event.t == 0.0
        } else {
            event.t > prev_t && event.t <= t
        }
    })
}

/// Index of the last section whose `start` is at or before `t`.
///
/// Returns 0 for an empty section list.
pub fn section_at(sections: &[SectionDef], t: f32) -> usize {
    let mut index = 0;
    for (i, section) in sections.iter().enumerate() {
        if section.start <= t {
            index = i;
        } else {
            break;
        }
    }
    index
}

/// Rewinds the level to the start of section `idx`.
///
/// Despawns enemies, bullets, powerups and boss parts, drops queued spawns, moves the
/// clock to the section start and publishes [`SectionChanged`]. The caller is
/// responsible for anything else that should reset (score, player state).
pub fn restart_from_section(world: &mut World, idx: usize) {
    let Some((start, scroll_speed)) = world.get_resource::<LevelData>().and_then(|level| {
        level
            .sections
            .get(idx)
            .map(|section| (section.start, level.scroll_speed))
    }) else {
        warn!("restart_from_section: no section {idx}");
        return;
    };

    let doomed: Vec<Entity> = {
        let mut query = world.query_filtered::<
            Entity,
            Or<(With<Enemy>, With<Bullet>, With<Powerup>, With<BossPart>, With<Collapse>)>,
        >();
        query.iter(world).collect()
    };
    for entity in doomed {
        world.despawn(entity);
    }
    world.remove_resource::<BossHealth>();

    if let Some(mut pending) = world.get_resource_mut::<PendingSpawns>() {
        pending.0.clear();
    }

    if let Some(mut swarms) = world.get_resource_mut::<SwarmRegistry>() {
        swarms.clear();
    }

    if let Some(mut clock) = world.get_resource_mut::<LevelClock>() {
        clock.t = start;
        clock.prev_t = start;
        clock.distance = start * scroll_speed;
        clock.prev_distance = clock.distance;
    }

    if let Some(mut current) = world.get_resource_mut::<CurrentSection>() {
        current.0 = idx;
    }

    if let Some(mut messages) = world.get_resource_mut::<Messages<SectionChanged>>() {
        messages.write(SectionChanged(idx));
    }
}

/// Advances the clock by one fixed step.
pub fn advance_clock(
    time: Res<Time<Fixed>>,
    level: Res<LevelData>,
    mut clock: ResMut<LevelClock>,
) {
    let dt = time.delta_secs();
    clock.prev_t = clock.t;
    clock.t += dt;
    clock.prev_distance = clock.distance;
    clock.distance += level.scroll_speed * dt;
}

/// Updates [`CurrentSection`] and announces changes.
pub fn track_section(
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    mut current: ResMut<CurrentSection>,
    mut messages: MessageWriter<SectionChanged>,
) {
    let index = section_at(&level.sections, clock.t);
    if index != current.0 {
        current.0 = index;
        messages.write(SectionChanged(index));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::Faction;
    use crate::level::data::{EventKind, parse_level};
    use bevy::ecs::system::RunSystemOnce;
    use bevy::time::Fixed;

    const DESERT: &str = include_str!("../../assets/levels/desert.ron");

    fn boss_event(t: f32) -> LevelEvent {
        LevelEvent {
            t,
            kind: EventKind::Boss,
        }
    }

    #[test]
    fn due_events_half_open() {
        let events = vec![boss_event(1.0), boss_event(2.0)];

        let first: Vec<f32> = due_events(&events, 0.5, 1.0).map(|e| e.t).collect();
        assert_eq!(first, vec![1.0]);

        let second: Vec<f32> = due_events(&events, 1.0, 2.0).map(|e| e.t).collect();
        assert_eq!(second, vec![2.0]);

        // Nothing is due before the level starts.
        assert_eq!(due_events(&events, 0.0, 0.0).count(), 0);
    }

    #[test]
    fn render_distance_interpolates_between_ticks() {
        let clock = LevelClock {
            t: 1.0,
            prev_t: 0.99,
            distance: 4.0,
            prev_distance: 3.96,
        };
        assert!((clock.render_distance(0.0) - 3.96).abs() < 1e-5);
        assert!((clock.render_distance(0.5) - 3.98).abs() < 1e-5);
        assert!((clock.render_distance(1.0) - 4.0).abs() < 1e-5);
    }

    #[test]
    fn due_events_at_zero_fire_on_first_tick() {
        let events = vec![boss_event(0.0)];
        assert_eq!(due_events(&events, 0.0, 0.0).count(), 1);
    }

    #[test]
    fn section_at_boundaries() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        assert_eq!(section_at(&data.sections, 54.9), 0);
        assert_eq!(section_at(&data.sections, 55.0), 1);
        assert_eq!(section_at(&data.sections, 300.0), 4);
    }

    #[test]
    fn restart_clears_death_wrecks() {
        use crate::render::enemy_motion::{Collapse, CollapseStyle};
        let data = parse_level(DESERT).expect("desert.ron should parse");
        let mut world = World::new();
        world.insert_resource(data);
        world.insert_resource(LevelClock::default());
        world.insert_resource(CurrentSection(1));
        let wreck = world
            .spawn(Collapse {
                age: 0.1,
                style: CollapseStyle::Tumble,
                velocity: Vec2::ZERO,
                radius: 0.5,
                start: Vec3::ZERO,
                enemy: Entity::PLACEHOLDER,
            })
            .id();
        restart_from_section(&mut world, 0);
        assert!(world.get_entity(wreck).is_err(), "a wreck must not explode after a rewind");
    }

    #[test]
    fn restart_from_section_resets_clock_and_clears() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(data)
            .insert_resource(LevelClock::default())
            .insert_resource(CurrentSection(0))
            .init_resource::<PendingSpawns>()
            .init_resource::<SwarmRegistry>()
            .add_message::<SectionChanged>();

        app.world_mut()
            .resource_mut::<SwarmRegistry>()
            .register(4, None);

        for _ in 0..3 {
            app.world_mut().spawn(Enemy {
                def_id: "enemy_drone".to_string(),
                age: 0.0,
                spawn: Vec2::ZERO,
                shots: 0,
                next_fire: None,
            });
        }
        for _ in 0..10 {
            app.world_mut().spawn(Bullet {
                faction: Faction::Enemy,
                vel: Vec2::ZERO,
                damage: 1,
            });
        }

        restart_from_section(app.world_mut(), 2);

        let mut enemies = app.world_mut().query_filtered::<Entity, With<Enemy>>();
        assert_eq!(enemies.iter(app.world()).count(), 0, "enemies cleared");
        let mut bullets = app.world_mut().query_filtered::<Entity, With<Bullet>>();
        assert_eq!(bullets.iter(app.world()).count(), 0, "bullets cleared");

        let clock = app.world().resource::<LevelClock>();
        assert_eq!(clock.t, 115.0);
        assert!((clock.distance - 460.0).abs() < 1e-3, "{}", clock.distance);
        assert_eq!(clock.prev_t, 115.0);
        assert_eq!(app.world().resource::<CurrentSection>().0, 2);
        assert!(
            app.world().resource::<SwarmRegistry>().waves.is_empty(),
            "a restart drops every swarm wave"
        );
        assert_eq!(app.world().resource::<SwarmRegistry>().next_id, 0);
    }

    #[test]
    fn advance_clock_scrolls_with_level_speed() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(parse_level(DESERT).unwrap())
            .init_resource::<LevelClock>()
            .insert_resource(Time::<Fixed>::from_hz(crate::core::FIXED_HZ));
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(1.0 / 120.0));
        app.world_mut()
            .run_system_once(advance_clock)
            .expect("clock advances");
        let clock = *app.world().resource::<LevelClock>();
        assert!((clock.t - 1.0 / 120.0).abs() < 1e-5);
        assert!((clock.distance - 4.0 / 120.0).abs() < 1e-4);
        assert_eq!(clock.prev_t, 0.0);
    }
}

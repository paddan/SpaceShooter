//! The campaign: levels follow one another without a break.
//!
//! A level ends when its boss dies or its timeline reaches an `End` event,
//! which sends [`LevelComplete`]. If the level names a `next` one, that file
//! is loaded and handed over while the player keeps flying: the clock starts
//! again at 0, the scroll distance carries on, and the next level's ground
//! and biome are spliced in just beyond what the camera can see
//! ([`handoff_splice_x`]). The last level ends in Victory.

use bevy::prelude::*;

use super::biome::{BIOME_BLEND_LEN, Biome, BiomeMap};
use super::data::{LevelData, load_level};
use super::terrain::{TerrainProfile, TerrainRebuild};
use super::timeline::{
    CurrentLevel, CurrentSection, LevelClock, PendingSpawns, SectionChanged, restart_from_section,
    scroll_speed_at,
};
use super::{FIRST_LEVEL, level_file_for};
use crate::render::terrain_mesh::handoff_splice_x;
use crate::state::AppState;

/// Sent when the current level is over (boss beaten or `End` reached).
#[derive(Message, Debug, Clone, Copy, Default)]
pub struct LevelComplete;

/// Moves the campaign on: to the level's `next`, or to Victory.
pub fn complete_level(world: &mut World) {
    let next = world
        .get_resource::<LevelData>()
        .and_then(|level| level.next.clone());
    let Some(id) = next else {
        set_state(world, AppState::Victory);
        return;
    };
    match load_level(level_file_for(&id)) {
        Ok(data) => {
            info!("Level complete, flying on into '{}'", data.name);
            hand_over(world, id, data);
        }
        Err(err) => {
            error!("Failed to load next level {id}: {err}");
            set_state(world, AppState::Victory);
        }
    }
}

/// Makes `data` the current level, starting at the current scroll distance.
///
/// The player, wingmen, enemies, bullets and effects already in flight are
/// left alone so the handoff cannot be seen. The weapon, though, is stripped
/// back to its first level: each level is fought up from the bottom.
pub fn hand_over(world: &mut World, id: String, data: LevelData) {
    let origin = world
        .get_resource::<LevelClock>()
        .map_or(0.0, |clock| clock.distance);
    let previous_biome = world
        .get_resource::<LevelData>()
        .map(|level| level.biome)
        .unwrap_or_default();
    // The new ground and biome begin off screen, on a chunk boundary, so
    // nothing the player can see changes and the mesh still matches the
    // collision ground everywhere.
    let splice = handoff_splice_x(origin);
    if let Some(mut terrain) = world.get_resource_mut::<TerrainProfile>() {
        if matches!(data.biome, Biome::Abyss | Biome::Caldera | Biome::Orbit | Biome::Moon) {
            // Both surface crossings replace the entire ground plane.
            *terrain = TerrainProfile::from_level(&data);
        } else {
            terrain.append(&data.terrain, splice);
        }
        terrain.ocean_origin = (data.biome == Biome::Ocean).then_some(origin);
        terrain.maze_origin = (data.biome == Biome::Maze).then_some(origin);
    }
    // The sea is flat across the exit. Breakers start just beyond the right edge.
    world.write_message(if matches!(data.biome, Biome::Ocean | Biome::Abyss | Biome::Caldera | Biome::Orbit | Biome::Moon) {
        TerrainRebuild::ALL
    } else {
        TerrainRebuild { from_x: splice }
    });
    if data.biome != previous_biome {
        world
            .get_resource_or_insert_with(BiomeMap::default)
            .push(splice, data.biome);
    }
    let speed = scroll_speed_at(&data, 0.0);
    world.insert_resource(data);
    world.insert_resource(CurrentLevel { id, origin });
    if let Some(mut clock) = world.get_resource_mut::<LevelClock>() {
        clock.t = 0.0;
        clock.prev_t = 0.0;
        clock.speed = speed;
    }
    world.insert_resource(CurrentSection(0));
    crate::combat::weapons::strip_weapon(world);
    if let Some(mut pending) = world.get_resource_mut::<PendingSpawns>() {
        pending.0.clear();
    }
    if let Some(mut messages) = world.get_resource_mut::<Messages<SectionChanged>>() {
        messages.write(SectionChanged(0));
    }
}

/// Puts the campaign back at the start of the first level, for a new run.
///
/// Does nothing beyond the section restart while the first level is still
/// the current one, so runs that never left the desert keep their data.
pub fn restart_campaign(world: &mut World) {
    let on_first = world
        .get_resource::<CurrentLevel>()
        .is_none_or(|level| level.id == FIRST_LEVEL && level.origin == 0.0);
    if !on_first {
        match load_level(level_file_for(FIRST_LEVEL)) {
            Ok(data) => {
                world.insert_resource(TerrainProfile::from_level(&data));
                world.write_message(TerrainRebuild::ALL);
                world.insert_resource(data);
            }
            Err(err) => error!("Failed to reload level {FIRST_LEVEL}: {err}"),
        }
        world.insert_resource(BiomeMap::default());
        world.insert_resource(CurrentLevel::default());
    }
    restart_from_section(world, 0);
}

/// Sets a new run up to start at the beginning of level `id` instead of the
/// first one, as if the campaign had always been there: its own ground and
/// biome from the very start, scroll distance 0.
pub fn start_level(world: &mut World, id: &str) {
    if id == FIRST_LEVEL {
        restart_campaign(world);
        return;
    }
    let data = match load_level(level_file_for(id)) {
        Ok(data) => data,
        Err(err) => {
            error!("Failed to load level {id}: {err}");
            restart_campaign(world);
            return;
        }
    };
    world.insert_resource(TerrainProfile::from_level(&data));
    let mut biome = BiomeMap::default();
    if data.biome != Biome::Desert {
        // Fully blended well before anything the camera can see.
        biome.push(-400.0 - BIOME_BLEND_LEN, data.biome);
    }
    world.insert_resource(biome);
    world.write_message(TerrainRebuild::ALL);
    world.insert_resource(data);
    world.insert_resource(CurrentLevel { id: id.to_string(), origin: 0.0 });
    restart_from_section(world, 0);
}

fn set_state(world: &mut World, state: AppState) {
    if let Some(mut next) = world.get_resource_mut::<NextState<AppState>>() {
        next.set(state);
    } else {
        world.insert_resource(NextState::<AppState>::Pending(state));
    }
}

/// Runs [`complete_level`] once for this frame's [`LevelComplete`] messages.
fn on_level_complete(mut done: MessageReader<LevelComplete>, mut commands: Commands) {
    if done.read().count() > 0 {
        commands.queue(complete_level);
    }
}

/// Keys that end the current level in debug builds. N works on Mac
/// keyboards, whose F-row sends media keys unless fn is held.
#[cfg(debug_assertions)]
pub const SKIP_LEVEL_KEYS: [KeyCode; 2] = [KeyCode::F6, KeyCode::KeyN];

/// Whether a skip-level key was just pressed.
#[cfg(debug_assertions)]
pub fn skip_level_pressed(keys: &ButtonInput<KeyCode>) -> bool {
    keys.any_just_pressed(SKIP_LEVEL_KEYS)
}

/// F6 or N ends the current level, to try the handoff without playing it
/// through.
#[cfg(debug_assertions)]
fn complete_level_on_f6(keys: Option<Res<ButtonInput<KeyCode>>>, mut done: MessageWriter<LevelComplete>) {
    if keys.is_some_and(|keys| skip_level_pressed(&keys)) {
        info!("Skipping the level (debug key)");
        done.write(LevelComplete);
    }
}

/// Wires the level handoff into the app.
pub(super) fn build(app: &mut App) {
    app.add_message::<LevelComplete>()
        .add_systems(Update, on_level_complete.run_if(in_state(AppState::Playing)));
    #[cfg(debug_assertions)]
    app.add_systems(Update, complete_level_on_f6.run_if(in_state(AppState::Playing)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::data::{EventKind, parse_level};
    use crate::mechanics::lives::Lives;
    use crate::mechanics::score::Score;
    use crate::render::terrain_mesh::HANDOFF_LEAD;

    const DESERT: &str = include_str!("../../assets/levels/desert.ron");

    fn desert_world(distance: f32, t: f32) -> World {
        let data = parse_level(DESERT).unwrap();
        let mut world = World::new();
        world.insert_resource(TerrainProfile::from_level(&data));
        world.insert_resource(data);
        world.insert_resource(LevelClock { t, prev_t: t, distance, prev_distance: distance, speed: 4.0 });
        world.insert_resource(CurrentLevel::default());
        world.insert_resource(CurrentSection(4));
        world.insert_resource(BiomeMap::default());
        world.insert_resource(PendingSpawns::default());
        world.insert_resource(crate::enemies::SwarmRegistry::default());
        world.insert_resource(Messages::<SectionChanged>::default());
        world.insert_resource(Messages::<TerrainRebuild>::default());
        world.insert_resource(Score { points: 4321, ..default() });
        world.insert_resource(Lives(2));
        world.insert_resource(crate::combat::weapons::WeaponLevel::new(6));
        world.insert_resource(crate::combat::weapons::WeaponSurplus { stacks: 1, overdrive: 4.0 });
        world.insert_resource(State::new(AppState::Playing));
        world.insert_resource(NextState::<AppState>::default());
        world
    }

    fn next_state(world: &World) -> Option<AppState> {
        match world.resource::<NextState<AppState>>() {
            NextState::Pending(state) => Some(*state),
            _ => None,
        }
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_run_can_start_in_the_savanna() {
        let mut world = desert_world(0.0, 0.0);
        start_level(&mut world, "savanna");
        assert_eq!(world.resource::<LevelData>().name, "Savanna");
        assert_eq!(world.resource::<CurrentLevel>(), &CurrentLevel { id: "savanna".into(), origin: 0.0 });
        assert_eq!(world.resource::<LevelClock>().distance, 0.0);
        assert_eq!(world.resource::<BiomeMap>().savanna_amount(-100.0), 1.0, "savanna ground from the start");
        let savanna = TerrainProfile::from_def(&parse_level(SAVANNA).unwrap().terrain);
        assert!((world.resource::<TerrainProfile>().ground_y(300.0) - savanna.ground_y(300.0)).abs() < 1e-5);

        // A new run from the menu goes back to the desert.
        restart_campaign(&mut world);
        assert_eq!(world.resource::<LevelData>().name, "Desert");
        assert!(world.resource::<BiomeMap>().is_empty());
    }

    #[test]
    fn every_listed_level_loads_in_campaign_order() {
        use crate::level::LEVELS;
        assert_eq!(LEVELS[0].0, FIRST_LEVEL);
        for pair in LEVELS.windows(2) {
            let level = load_level(level_file_for(pair[0].0)).unwrap();
            assert_eq!(level.next.as_deref(), Some(pair[1].0), "{} leads to {}", pair[0].0, pair[1].0);
        }
        for (id, name) in LEVELS {
            assert_eq!(load_level(level_file_for(id)).unwrap().name, name);
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    fn n_or_f6_skips_the_level() {
        for key in [KeyCode::F6, KeyCode::KeyN] {
            let mut keys = ButtonInput::<KeyCode>::default();
            keys.press(key);
            assert!(skip_level_pressed(&keys), "{key:?} should end the level");
        }
        assert!(!skip_level_pressed(&ButtonInput::<KeyCode>::default()));
    }

    #[test]
    fn desert_complete_hands_off_to_savanna() {
        let mut world = desert_world(1100.0, 260.0);
        let before = world.resource::<TerrainProfile>().ground_y(1100.0);
        complete_level(&mut world);
        assert_eq!(world.resource::<LevelData>().name, "Savanna");
        let clock = *world.resource::<LevelClock>();
        assert_eq!((clock.t, clock.prev_t), (0.0, 0.0));
        assert_eq!(clock.distance, 1100.0);
        assert_eq!(world.resource::<CurrentLevel>(), &CurrentLevel { id: "savanna".into(), origin: 1100.0 });
        assert_eq!(world.resource::<CurrentSection>().0, 0);
        assert_eq!(next_state(&world), None, "still playing");
        assert_eq!(world.resource::<Score>().points, 4321);
        assert_eq!(world.resource::<Lives>().0, 2);
        use crate::combat::weapons::{WeaponLevel, WeaponSurplus};
        assert_eq!(*world.resource::<WeaponLevel>(), WeaponLevel::default(), "the weapon is stripped");
        assert_eq!(*world.resource::<WeaponSurplus>(), WeaponSurplus::default());
        let splice = handoff_splice_x(1100.0);
        let desert = TerrainProfile::from_def(&parse_level(DESERT).unwrap().terrain);
        let terrain = world.resource::<TerrainProfile>();
        assert!((terrain.ground_y(1100.0) - before).abs() < 1e-4);
        // Ground already built (up to the splice) is still the desert's.
        let mut x = 1000.0;
        while x <= splice {
            assert!((terrain.ground_y(x) - desert.ground_y(x)).abs() < 1e-5, "changed at {x}");
            x += 1.0;
        }
        let biome = world.resource::<BiomeMap>();
        assert_eq!(biome.savanna_amount(splice), 0.0);
        assert_eq!(biome.savanna_amount(splice + 400.0), 1.0);
    }

    #[test]
    fn early_boss_kill_keeps_built_ground_until_splice() {
        let mut world = desert_world(950.0, 237.5);
        complete_level(&mut world);
        let desert = TerrainProfile::from_def(&parse_level(DESERT).unwrap().terrain);
        let terrain = world.resource::<TerrainProfile>();
        let mut x = 900.0;
        while x <= handoff_splice_x(950.0) {
            assert!((terrain.ground_y(x) - desert.ground_y(x)).abs() < 1e-5, "changed at {x}");
            x += 1.0;
        }
    }

    #[test]
    fn handoff_asks_for_hidden_chunks_ahead_to_be_rebuilt() {
        let mut world = desert_world(1100.0, 260.0);
        complete_level(&mut world);
        let sent: Vec<_> = world
            .resource_mut::<Messages<TerrainRebuild>>()
            .drain()
            .collect();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].from_x, handoff_splice_x(1100.0));
    }

    #[test]
    fn last_level_complete_shows_victory() {
        let mut world = desert_world(0.0, 10.0);
        world.resource_mut::<LevelData>().next = None;
        complete_level(&mut world);
        assert_eq!(next_state(&world), Some(AppState::Victory));
        assert_eq!(world.resource::<LevelData>().name, "Desert");
    }

    #[test]
    fn missing_next_level_falls_back_to_victory() {
        let mut world = desert_world(0.0, 10.0);
        world.resource_mut::<LevelData>().next = Some("no_such_level".into());
        complete_level(&mut world);
        assert_eq!(next_state(&world), Some(AppState::Victory));
    }

    #[test]
    fn continue_on_savanna_stays_on_savanna() {
        let mut world = desert_world(1100.0, 260.0);
        complete_level(&mut world);
        world.resource_mut::<LevelClock>().distance = 1180.0;
        world.resource_mut::<LevelClock>().t = 15.0;
        world.insert_resource(Messages::<crate::level::timeline::SectionChanged>::default());
        crate::mechanics::lives::continue_game(&mut world);
        assert_eq!(world.resource::<LevelData>().name, "Savanna");
        let clock = *world.resource::<LevelClock>();
        assert_eq!(clock.t, 0.0);
        assert!((clock.distance - 1100.0).abs() < 1e-4, "{}", clock.distance);
    }

    #[test]
    fn menu_after_savanna_restarts_desert() {
        let mut world = desert_world(1100.0, 260.0);
        complete_level(&mut world);
        crate::mechanics::lives::reset_run(&mut world);
        assert_eq!(world.resource::<LevelData>().name, "Desert");
        assert_eq!(world.resource::<CurrentLevel>(), &CurrentLevel::default());
        assert!(world.resource::<BiomeMap>().is_empty());
        assert_eq!(world.resource::<LevelClock>().distance, 0.0);
        let desert = TerrainProfile::from_def(&parse_level(DESERT).unwrap().terrain);
        assert_eq!(world.resource::<TerrainProfile>().ground_y(1500.0), desert.ground_y(1500.0));
    }

    #[test]
    fn savanna_file_is_linked_and_ends_with_its_boss() {
        let desert = parse_level(DESERT).unwrap();
        assert_eq!(desert.next.as_deref(), Some("savanna"));
        let savanna = load_level(level_file_for("savanna")).expect("savanna.ron loads");
        assert!(matches!(savanna.events.last().map(|e| &e.kind), Some(EventKind::Boss)));
    }

    const SAVANNA: &str = include_str!("../../assets/levels/savanna.ron");

    /// Every enemy a wave of `event` puts on screen, with where it enters.
    fn wave_spawns(level: &LevelData, event: &crate::level::data::LevelEvent) -> Vec<(String, Vec2)> {
        match &event.kind {
            EventKind::Spawn { enemy, at, count, spacing, .. } => {
                (0..*count).map(|i| (enemy.clone(), *at + *spacing * i as f32)).collect()
            }
            EventKind::Flock { leader, member, at, count, formation, spacing, .. } => {
                let led = u32::from(leader.is_some());
                leader
                    .iter()
                    .map(|id| (id.clone(), *at))
                    .chain((0..*count).map(|i| {
                        (member.clone(), *at + crate::flock::formation_offset(*formation, i + led, *spacing))
                    }))
                    .collect()
            }
            _ => {
                let _ = level;
                Vec::new()
            }
        }
    }

    fn boss_t(level: &LevelData) -> f32 {
        level
            .events
            .iter()
            .find(|e| matches!(e.kind, EventKind::Boss))
            .expect("the savanna has a boss")
            .t
    }

    #[test]
    fn savanna_parses_and_ends_with_the_herd_leader() {
        let level = parse_level(SAVANNA).expect("savanna.ron parses");
        assert_eq!(level.biome, crate::level::biome::Biome::Savanna);
        assert_eq!(level.next.as_deref(), Some("suburbs"));
        assert!(level.scroll_speed > 4.0 * 1.3 && level.scroll_speed < 4.0 * 1.4 + 1e-4);
        assert!(matches!(level.events.last().map(|e| &e.kind), Some(EventKind::Boss)));
        assert!(!level.events.iter().any(|e| matches!(e.kind, EventKind::End)));
        assert!(level.herd_leader.is_some() && level.boss.is_none());
        let t = boss_t(&level);
        assert!((220.0..=260.0).contains(&t), "boss at {t}");
        assert_eq!(level.sections.len(), 5);
        assert_eq!(level.sections[4].start, t, "the boss is its own checkpoint");
        assert!(level.sections.iter().all(|s| !s.sandstorm));
    }

    #[test]
    fn savanna_waves_reference_known_enemies_and_reward() {
        let level = parse_level(SAVANNA).unwrap();
        let known = |id: &str| assert!(level.enemies.contains_key(id), "unknown enemy {id}");
        for event in &level.events {
            for (id, _) in wave_spawns(&level, event) {
                known(&id);
            }
            let reward = match &event.kind {
                EventKind::Spawn { enemy, .. } => level.enemies[enemy].drop,
                EventKind::Flock { leader: Some(id), .. } => level.enemies[id].drop,
                EventKind::Flock { member, .. } => level.enemies[member].drop,
                _ => continue,
            };
            assert!(reward.is_some(), "the wave at t={} gives no reward", event.t);
        }
        let leader = level.herd_leader.as_ref().unwrap();
        for phase in &leader.phases {
            if let Some(herd) = &phase.herd {
                known(&herd.enemy);
            }
            if let Some(flock) = &phase.flock {
                known(&flock.member);
                if let Some(id) = &flock.leader {
                    known(id);
                }
            }
        }
        assert!(leader.phases.last().unwrap().charge, "phase 3 charges");
    }

    #[test]
    fn savanna_spawns_enough_and_builds_up() {
        use crate::level::timeline::section_at;
        let level = parse_level(SAVANNA).unwrap();
        let waves: Vec<_> = level
            .events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Spawn { .. } | EventKind::Flock { .. }))
            .collect();
        assert!(waves.len() >= 45, "{} waves", waves.len());
        let mut totals = vec![0usize; level.sections.len()];
        for event in &waves {
            totals[section_at(&level.sections, event.t)] += wave_spawns(&level, event).len();
        }
        let total: usize = totals.iter().sum();
        assert!(total >= 320, "{total} enemies");
        for pair in totals[..4].windows(2) {
            assert!(pair[0] < pair[1], "each section must be busier than the last: {totals:?}");
        }
        let flocks: Vec<_> = waves.iter().filter(|e| matches!(e.kind, EventKind::Flock { .. })).collect();
        assert!(flocks.len() >= 12, "{} flocks", flocks.len());
        let led = flocks
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Flock { leader: Some(_), .. }))
            .count();
        assert!(led >= 4, "{led} flocks have a leader");
    }

    #[test]
    fn savanna_starts_flat_for_handoff_lead() {
        let level = parse_level(SAVANNA).unwrap();
        let profile = TerrainProfile::from_def(&level.terrain);
        let start = profile.ground_y(0.0);
        let mut x = 0.0;
        while x <= HANDOFF_LEAD {
            assert!((profile.ground_y(x) - start).abs() < 1e-4, "not flat at {x}: {}", profile.ground_y(x) - start);
            x += 1.0;
        }
        let ys: Vec<f32> = (0..1600).map(|x| profile.ground_y(x as f32)).collect();
        let (lo, hi) = ys.iter().fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(*y), hi.max(*y)));
        assert!(lo >= -5.7 && hi <= -4.3, "gentle hills, got {lo}..{hi}");
        assert!(hi - lo > 0.6, "the savanna rolls, got {lo}..{hi}");
    }

    #[test]
    fn savanna_is_open() {
        assert!(parse_level(SAVANNA).unwrap().terrain.ceiling.is_empty());
    }

    #[test]
    fn savanna_spawns_off_screen_and_in_bounds() {
        use crate::core::{PLAY_HALF_H, PLAY_HALF_W};
        use crate::enemies::PathDef;
        let level = parse_level(SAVANNA).unwrap();
        let profile = TerrainProfile::from_def(&level.terrain);
        let mut starts: Vec<(f32, Vec2)> = Vec::new();
        for event in &level.events {
            let spawns = wave_spawns(&level, event);
            for (enemy, p) in &spawns {
                let def = &level.enemies[enemy];
                assert!(p.x >= PLAY_HALF_W + 0.5, "{enemy} at t={} pops in at x {}", event.t, p.x);
                if matches!(def.path, PathDef::Ground { .. }) {
                    continue;
                }
                assert!(p.y.abs() <= PLAY_HALF_H - def.radius, "{enemy} at t={} leaves the field", event.t);
                assert!(p.y - def.radius > profile.ground_y(0.0) + 1.0, "{enemy} at t={} spawns in the ground", event.t);
            }
            if let Some((_, first)) = spawns.first() {
                for (t, other) in &starts {
                    assert!(
                        (event.t - t).abs() >= 0.6 || first.distance(*other) >= 1.0,
                        "waves at t={t} and t={} start on top of each other",
                        event.t
                    );
                }
                starts.push((event.t, *first));
            }
        }
    }

    #[test]
    fn boss_deaths_lead_through_nightfall_and_veyra_to_victory() {
        use crate::boss::herd_leader::HerdLeader;
        use crate::combat::{Bullet, Faction, Health};
        use crate::core::{Collider, PlanePos};
        use crate::mechanics::score::HighScore;
        use bevy::state::app::StatesPlugin;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin, crate::level::LevelPlugin));
        app.update();
        app.update();
        let savanna = load_level(level_file_for("savanna")).unwrap();
        let boss_section = savanna.sections.len() - 1;
        hand_over(app.world_mut(), "savanna".into(), savanna);
        crate::level::timeline::restart_from_section(app.world_mut(), boss_section);
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
        app.update();
        let tick = |app: &mut App, n: usize| {
            for _ in 0..n {
                let world = app.world_mut();
                world
                    .resource_mut::<Time<bevy::time::Fixed>>()
                    .advance_by(std::time::Duration::from_secs_f32(1.0 / 120.0));
                world.run_schedule(FixedUpdate);
            }
        };
        tick(&mut app, 240);
        let world = app.world_mut();
        let leader = world.query_filtered::<Entity, With<HerdLeader>>().single(world).expect("the herd leader");
        world.resource_mut::<Score>().points = 50_000;
        world.get_mut::<Health>(leader).unwrap().hp = 1;
        let pos = world.get::<PlanePos>(leader).unwrap().curr;
        world.spawn((
            Bullet { faction: Faction::Player, vel: Vec2::ZERO, damage: 1 },
            PlanePos::new(pos),
            Collider { radius: 0.12 },
        ));
        tick(&mut app, 1 + 360);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(app.world().resource::<CurrentLevel>().id, "suburbs");
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Playing);
        crate::level::timeline::restart_from_section(app.world_mut(), 4);
        tick(&mut app, 120);
        let world = app.world_mut();
        let guardian = world.query_filtered::<Entity, With<crate::boss::Boss>>().single(world).unwrap();
        world.get_mut::<Health>(guardian).unwrap().hp = 0;
        tick(&mut app, 720);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(app.world().resource::<CurrentLevel>().id, "city");
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Playing);
        crate::level::timeline::restart_from_section(app.world_mut(), 4);
        tick(&mut app, 120);
        let world = app.world_mut();
        let core = world.query_filtered::<Entity, With<crate::boss::Boss>>().single(world).unwrap();
        assert_eq!(world.resource::<crate::boss::BossHealth>().name, "THE PULSE");
        world.get_mut::<Health>(core).unwrap().hp = 0;
        tick(&mut app, 720);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(app.world().resource::<CurrentLevel>().id, "maze");
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Playing);
        crate::level::timeline::restart_from_section(app.world_mut(), 4);
        tick(&mut app, 120);
        let world = app.world_mut();
        let core = world.query_filtered::<Entity, With<crate::boss::Boss>>().single(world).unwrap();
        assert_eq!(world.resource::<crate::boss::BossHealth>().name, "THE CARTOGRAPHER");
        world.get_mut::<Health>(core).unwrap().hp = 0;
        tick(&mut app, 720);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(app.world().resource::<CurrentLevel>().id, "ocean");
        assert!(app.world().resource::<TerrainProfile>().maze_origin.is_none());
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Playing);
        crate::level::timeline::restart_from_section(app.world_mut(), 4);
        tick(&mut app, 120);
        let world = app.world_mut();
        let core = world.query_filtered::<Entity, With<crate::boss::Boss>>().single(world).unwrap();
        assert_eq!(world.resource::<crate::boss::BossHealth>().name, "THE LEVIATHAN");
        world.get_mut::<Health>(core).unwrap().hp = 0;
        tick(&mut app, 420);
        let world = app.world_mut();
        assert!(world.resource::<TerrainProfile>().dive > 0.5);
        tick(&mut app, 300);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(app.world().resource::<CurrentLevel>().id, "abyss");
        let seabed = app.world().resource::<TerrainProfile>();
        assert!(seabed.ocean_origin.is_none());
        assert_eq!(seabed.dive, 0.);
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Playing);
        crate::level::timeline::restart_from_section(app.world_mut(), 4);
        tick(&mut app, 120);
        let world = app.world_mut();
        let core = world.query_filtered::<Entity, With<crate::boss::Boss>>().single(world).unwrap();
        assert_eq!(world.resource::<crate::boss::BossHealth>().name, "THE ARCHIVIST");
        world.get_mut::<Health>(core).unwrap().hp = 0;
        tick(&mut app, 720);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(app.world().resource::<CurrentLevel>().id, "caldera");
        crate::level::timeline::restart_from_section(app.world_mut(), 4);
        tick(&mut app, 120);
        let world = app.world_mut();
        let core = world.query_filtered::<Entity, With<crate::boss::Boss>>().single(world).unwrap();
        assert!(world.resource::<crate::boss::BossHealth>().name.contains("WORLDSMITH"));
        world.get_mut::<Health>(core).unwrap().hp = 0;
        tick(&mut app, 720);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(app.world().resource::<CurrentLevel>().id, "orbit");
        crate::level::timeline::restart_from_section(app.world_mut(), 4);
        tick(&mut app, 120);
        let world = app.world_mut();
        let core = world.query_filtered::<Entity, With<crate::boss::Boss>>().single(world).unwrap();
        assert!(world.resource::<crate::boss::BossHealth>().name.contains("ORRERY"));
        world.get_mut::<Health>(core).unwrap().hp = 0;
        tick(&mut app, 720);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(app.world().resource::<CurrentLevel>().id, "moon");
        crate::level::timeline::restart_from_section(app.world_mut(), 4);
        tick(&mut app, 120);
        let world = app.world_mut();
        let core = world.query_filtered::<Entity, With<crate::boss::Boss>>().single(world).unwrap();
        assert!(world.resource::<crate::boss::BossHealth>().name.contains("HOLLOW MOON"));
        world.get_mut::<Health>(core).unwrap().hp = 0;
        // The moon takes its time to blow apart.
        tick(&mut app, 720);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Playing);
        assert!(app.world().resource::<crate::veyra::moon::MoonSky>().burst > crate::veyra::moon::BREAK);
        tick(&mut app, 600);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Victory);
        assert!(app.world().resource::<HighScore>().0 >= 50_000);
    }

}

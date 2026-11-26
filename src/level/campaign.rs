//! The campaign: levels follow one another without a break.
//!
//! A level ends when its boss dies or its timeline reaches an `End` event,
//! which sends [`LevelComplete`]. If the level names a `next` one, that file
//! is loaded and handed over while the player keeps flying: the clock starts
//! again at 0, the scroll distance carries on, and the next level's ground
//! and biome are spliced in just beyond what the camera can see
//! ([`handoff_splice_x`]). The last level ends in Victory.

use bevy::prelude::*;

use super::biome::BiomeMap;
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
/// left alone so the handoff cannot be seen.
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
        terrain.append(&data.terrain, splice);
    }
    world.write_message(TerrainRebuild { from_x: splice });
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
                world.insert_resource(TerrainProfile::from_def(&data.terrain));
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

/// F6 ends the current level, to try the handoff without playing it through.
#[cfg(debug_assertions)]
fn complete_level_on_f6(keys: Option<Res<ButtonInput<KeyCode>>>, mut done: MessageWriter<LevelComplete>) {
    if keys.is_some_and(|keys| keys.just_pressed(KeyCode::F6)) {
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
        world.insert_resource(TerrainProfile::from_def(&data.terrain));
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
    fn savanna_file_is_linked_and_ends() {
        let desert = parse_level(DESERT).unwrap();
        assert_eq!(desert.next.as_deref(), Some("savanna"));
        let savanna = load_level(level_file_for("savanna")).expect("savanna.ron loads");
        assert!(matches!(savanna.events.last().map(|e| &e.kind), Some(EventKind::End)));
    }

    const SAVANNA: &str = include_str!("../../assets/levels/savanna.ron");

    #[test]
    fn savanna_parses_and_ends() {
        let level = parse_level(SAVANNA).expect("savanna.ron parses");
        assert_eq!(level.biome, crate::level::biome::Biome::Savanna);
        assert!(level.next.is_none());
        assert!(level.scroll_speed > 4.0 * 1.3 && level.scroll_speed < 4.0 * 1.4 + 1e-4);
        assert!(matches!(level.events.last().map(|e| &e.kind), Some(EventKind::End)));
        assert!(!level.events.iter().any(|e| matches!(e.kind, EventKind::Boss)));
        assert!(level.sections.len() >= 3);
        assert!(level.sections.iter().all(|s| !s.sandstorm));
        let waves = level.events.iter().filter(|e| matches!(e.kind, EventKind::Spawn { .. })).count();
        assert!(waves >= 8, "{waves} waves");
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
        let level = parse_level(SAVANNA).unwrap();
        let profile = TerrainProfile::from_def(&level.terrain);
        for event in &level.events {
            let EventKind::Spawn { enemy, at, count, spacing, .. } = &event.kind else {
                continue;
            };
            let def = level.enemies.get(enemy).unwrap_or_else(|| panic!("unknown enemy {enemy}"));
            for i in 0..*count {
                let p = *at + *spacing * i as f32;
                assert!(p.x >= PLAY_HALF_W + 0.5, "{enemy} at t={} pops in at x {}", event.t, p.x);
                assert!(p.y.abs() <= PLAY_HALF_H - def.radius, "{enemy} at t={} leaves the field", event.t);
                assert!(p.y - def.radius > profile.ground_y(0.0) + 1.0, "{enemy} at t={} spawns in the ground", event.t);
            }
        }
    }
}

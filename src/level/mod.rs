//! Level data, timeline and section checkpoints.
//!
//! [`LevelPlugin`] is intentionally **not** part of [`crate::GamePlugin`].
//! Gameplay unit tests build an app from `GamePlugin` only; they must not read
//! level files from disk or spawn timeline content behind their back. The real
//! app adds `LevelPlugin` explicitly in `main.rs`.
//!
//! Loading is synchronous (`std::fs`): small RON files read at startup, at a
//! level handoff, when a new run returns to the first level and on F5 in
//! debug builds. This keeps the loader testable without an
//! `AssetServer` and avoids an async round trip for a single document.

pub mod biome;
pub mod campaign;
pub mod data;
pub mod terrain;
pub mod timeline;

use bevy::prelude::*;

use crate::boss::Boss;
use crate::boss::herd_leader::spawn_herd_leader;
use crate::boss::sandworm::spawn_sandworm;
use crate::core::GameSet;
use crate::enemies::{SwarmMember, SwarmRegistry, spawn_enemy};
use crate::flock::{FlockIds, FlockLeader, FlockMember, FlockSlot, formation_offset};
use crate::mechanics::powerups::{PowerupAssets, spawn_powerup};
use crate::render::models::ModelLibrary;
use crate::state::AppState;

use data::{EventKind, LevelData, load_level};
use terrain::TerrainProfile;
use timeline::{
    CurrentLevel, CurrentSection, LevelClock, PendingSpawns, PlannedSpawn, SectionChanged, advance_clock,
    due_events, track_section,
};

/// Id of the level a new run starts in. Each level names the next with `next`.
pub const FIRST_LEVEL: &str = "desert";

/// The levels a run can start in from the title screen, as (id, name), in
/// campaign order.
pub const LEVELS: [(&str, &str); 10] = [(FIRST_LEVEL, "Desert"), ("savanna", "Savanna"), ("suburbs", "Nightfall"), ("city", "Veyra"), ("maze", "Labyrinth"), ("ocean", "Open Sea"), ("abyss", "The Undertow"), ("caldera", "Crown of Ash"), ("orbit", "Escape Velocity"), ("moon", "Moon Attack")];

/// Directory that relative asset paths are resolved against.
///
/// Mirrors Bevy's own asset root so the level file is found exactly where the
/// models are: `BEVY_ASSET_ROOT`, then `CARGO_MANIFEST_DIR` (set by `cargo
/// run`), then the executable's directory (and `../Resources` inside a macOS
/// `.app` bundle). The working directory is never used, so the game also
/// starts from Finder.
pub fn asset_base_dir() -> std::path::PathBuf {
    use std::path::PathBuf;

    if let Some(dir) = std::env::var_os("BEVY_ASSET_ROOT").or_else(|| std::env::var_os("CARGO_MANIFEST_DIR")) {
        return PathBuf::from(dir);
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .unwrap_or_default();
    let bundle_resources = exe_dir.join("../Resources");
    if bundle_resources.join("assets").is_dir() {
        bundle_resources
    } else {
        exe_dir
    }
}

/// Absolute path of the level file with id `id` (`assets/levels/<id>.ron`).
pub fn level_file_for(id: &str) -> std::path::PathBuf {
    asset_base_dir().join(format!("assets/levels/{id}.ron"))
}

/// Loads the level when the app enters [`AppState::Loading`], then goes to the
/// menu even if loading failed (so the app stays usable and the error is
/// visible in the log).
fn load_level_on_enter(mut commands: Commands, mut next: ResMut<NextState<AppState>>) {
    match load_level(level_file_for(FIRST_LEVEL)) {
        Ok(data) => {
            info!(
                "Loaded level '{}' ({} sections, {} events)",
                data.name,
                data.sections.len(),
                data.events.len()
            );
            commands.insert_resource(LevelClock::default());
            commands.insert_resource(CurrentLevel::default());
            commands.insert_resource(CurrentSection(0));
            commands.insert_resource(TerrainProfile::from_level(&data));
            commands.insert_resource(data);
        }
        Err(err) => error!("Failed to load level {FIRST_LEVEL}: {err}"),
    }
    next.set(AppState::Menu);
}

/// Turns due timeline events into queued spawns or immediate powerups.
///
/// Enemy spawns are queued so `count`/`interval` groups stagger over time;
/// powerups and the boss spawn at once.
pub(crate) fn enqueue_level_events(
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    mut pending: ResMut<PendingSpawns>,
    mut swarms: ResMut<SwarmRegistry>,
    assets: Res<PowerupAssets>,
    terrain: Option<Res<TerrainProfile>>,
    models: Option<Res<ModelLibrary>>,
    beams: Option<Res<crate::render::laser::LaserAssets>>,
    bosses: Query<(), With<Boss>>,
    mut flocks: ResMut<FlockIds>,
    mut done: MessageWriter<campaign::LevelComplete>,
    mut commands: Commands,
    mut perks: Option<ResMut<crate::mechanics::perks::Perks>>,
    perk_assets: Option<Res<crate::mechanics::perks::PerkAssets>>,
    mut framing: Option<ResMut<crate::render::scene::CameraFraming>>,
    difficulty: Option<Res<crate::mechanics::difficulty::Difficulty>>,
) {
    let difficulty = difficulty.map_or_else(Default::default, |d| *d);
    // Replay the opening warning or boss exactly once after a checkpoint jump.
    let checkpoint_events = level.events.iter().filter(|event| {
        clock.t != 0.0
            && clock.prev_t == clock.t
            && event.t == clock.t
            && matches!(event.kind, EventKind::Boss | EventKind::Defence { .. })
    });
    let mut boss_spawned = !bosses.is_empty();
    for event in due_events(&level.events, clock.prev_t, clock.t).chain(checkpoint_events) {
        match &event.kind {
            EventKind::Spawn {
                enemy,
                at,
                count,
                spacing,
                interval,
            } => {
                // One event is one swarm: all members share an id, and the
                // wave's reward is the enemy definition's drop.
                let reward = level.enemies.get(enemy).and_then(|def| def.drop);
                let count = difficulty.enemy_count(*count);
                let swarm = (count > 0).then(|| swarms.register(count, reward));
                for i in 0..count {
                    pending.0.push(PlannedSpawn {
                        t: clock.t + i as f32 * *interval,
                        enemy: enemy.clone(),
                        at: *at + *spacing * i as f32,
                        swarm,
                        flock: None,
                    });
                }
            }
            EventKind::Flock {
                leader,
                member,
                at,
                count,
                formation,
                spacing,
                interval,
            } => {
                // The leader's drop rewards the whole flock; a leaderless
                // flock uses its members' drop.
                let reward = match leader {
                    Some(id) => level.enemies.get(id).and_then(|def| def.drop),
                    None => level.enemies.get(member).and_then(|def| def.drop),
                };
                let led = u32::from(leader.is_some());
                let count = difficulty.enemy_count(*count);
                let total = count + led;
                let swarm = (total > 0).then(|| swarms.register(total, reward));
                let flock = flocks.allocate();
                if let Some(id) = leader {
                    pending.0.push(PlannedSpawn {
                        t: clock.t,
                        enemy: id.clone(),
                        at: *at,
                        swarm,
                        flock: Some(FlockSlot { flock, leader: true, seed: 0.0 }),
                    });
                }
                for i in 0..count {
                    let slot = i + led;
                    pending.0.push(PlannedSpawn {
                        t: clock.t + slot as f32 * *interval,
                        enemy: member.clone(),
                        at: *at + formation_offset(*formation, slot, *spacing),
                        swarm,
                        flock: Some(FlockSlot {
                            flock,
                            leader: false,
                            seed: slot as f32 * 1.37 + flock as f32 * 0.61,
                        }),
                    });
                }
            }
            EventKind::Powerup { kind, at } => {
                spawn_powerup(&mut commands, *kind, *at, &assets);
            }
            EventKind::Defence { attack, count, height } => {
                crate::veyra::warn_wave(&mut commands, *attack, *count, *height, clock.t);
            }
            EventKind::Boss if !boss_spawned => {
                if level.biome.is_veyra() || matches!(level.biome, biome::Biome::Ocean | biome::Biome::Abyss | biome::Biome::Caldera | biome::Biome::Orbit | biome::Biome::Moon) {
                    crate::veyra::spawn_guardian(&mut commands, level.biome);
                    boss_spawned = true;
                    continue;
                }
                if let (Some(terrain), Some(models)) = (&terrain, &models) {
                    if let Some(def) = &level.herd_leader {
                        spawn_herd_leader(&mut commands, def, terrain, &clock, models, beams.as_deref());
                        boss_spawned = true;
                    } else if let Some(def) = &level.boss {
                        spawn_sandworm(&mut commands, def, terrain, &clock);
                        boss_spawned = true;
                    }
                }
            }
            EventKind::Boss => {}
            EventKind::End => {
                done.write(campaign::LevelComplete);
            }
            EventKind::PerkGate => {
                if let (Some(perks), Some(perk_assets)) = (perks.as_deref_mut(), perk_assets.as_deref()) {
                    crate::mechanics::perks::open_gate(
                        &mut commands,
                        perks,
                        perk_assets,
                        terrain.as_deref(),
                        clock.distance,
                    );
                }
            }
            EventKind::Camera { pitch_deg, yaw_deg, zoom, secs } => {
                if let Some(framing) = framing.as_deref_mut() {
                    framing.set(crate::render::scene::Framing {
                        pitch_deg: *pitch_deg,
                        yaw_deg: *yaw_deg,
                        zoom: *zoom,
                    }, *secs);
                }
            }
        }
    }
}

/// Spawns queued enemies whose scheduled level time has arrived.
pub(crate) fn spawn_pending(
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    mut pending: ResMut<PendingSpawns>,
    mut commands: Commands,
) {
    let now = clock.t;
    let mut i = 0;
    while i < pending.0.len() {
        if pending.0[i].t > now {
            i += 1;
            continue;
        }

        let plan = pending.0.swap_remove(i);
        match level.enemies.get(&plan.enemy) {
            Some(def) => {
                let enemy = spawn_enemy(&mut commands, &plan.enemy, def, plan.at);
                if let Some(swarm) = plan.swarm {
                    commands.entity(enemy).insert(SwarmMember(swarm));
                }
                match plan.flock {
                    Some(FlockSlot { flock, leader: true, .. }) => {
                        commands.entity(enemy).insert(FlockLeader(flock));
                    }
                    Some(FlockSlot { flock, seed, .. }) => {
                        commands.entity(enemy).insert(FlockMember { flock, seed });
                    }
                    None => {}
                }
            }
            None => warn!(
                "Timeline queued unknown enemy '{}' at t={}",
                plan.enemy, plan.t
            ),
        }
    }
}

/// F5 reloads the level from disk and restarts from the current section.
#[cfg(debug_assertions)]
fn reload_level_on_f5(world: &mut World) {
    let pressed = world
        .get_resource::<ButtonInput<KeyCode>>()
        .is_some_and(|keys| keys.just_pressed(KeyCode::F5));
    if !pressed {
        return;
    }

    let current = world
        .get_resource::<CurrentSection>()
        .map(|current| current.0)
        .unwrap_or(0);

    let level = world.get_resource::<CurrentLevel>().cloned().unwrap_or_default();
    match load_level(level_file_for(&level.id)) {
        Ok(data) => {
            let index = current.min(data.sections.len().saturating_sub(1));
            info!(
                "Reloaded level '{}', restarting from section {index}",
                data.name
            );
            // A later level's ground is spliced onto the earlier ones, so only
            // the first level's terrain can be rebuilt from its own file.
            if level.origin == 0.0 {
                world.insert_resource(TerrainProfile::from_level(&data));
                world.write_message(terrain::TerrainRebuild::ALL);
            }
            world.insert_resource(data);
            timeline::restart_from_section(world, index);
        }
        Err(err) => error!("Failed to reload level {}: {err}", level.id),
    }
}

/// Loads the level, drives the timeline and exposes section checkpoints.
///
/// Not part of [`crate::GamePlugin`]; see the module documentation.
pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SectionChanged>()
            .add_message::<terrain::TerrainRebuild>()
            .init_resource::<biome::BiomeMap>()
            .init_resource::<CurrentLevel>()
            .init_resource::<PendingSpawns>()
            .init_resource::<FlockIds>()
            .add_systems(OnEnter(AppState::Loading), load_level_on_enter)
            .add_systems(
                FixedUpdate,
                (
                    // Queue first, then spawn whatever is already due. The
                    // clock advances afterwards (Cleanup), so the first fixed
                    // tick still sees `t == prev_t == 0` and can fire t=0
                    // events.
                    (enqueue_level_events, spawn_pending)
                        .chain()
                        .in_set(GameSet::Spawn),
                    (advance_clock, track_section)
                        .chain()
                        .in_set(GameSet::Cleanup),
                )
                    .run_if(resource_exists::<LevelData>),
            );

        campaign::build(app);
        crate::veyra::build(app);

        #[cfg(debug_assertions)]
        app.add_systems(
            Update,
            reload_level_on_f5.run_if(in_state(AppState::Playing)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn level_file_found_outside_working_directory() {
        let file = level_file_for(FIRST_LEVEL);
        assert!(file.exists(), "{file:?} should exist");
    }

    const DESERT: &str = include_str!("../../assets/levels/desert.ron");

    #[test]
    fn end_event_completes_level() {
        let mut level = data::parse_level(DESERT).expect("desert.ron should parse");
        level.events = vec![data::LevelEvent { t: 1.0, kind: EventKind::End }];
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(level)
            .insert_resource(LevelClock { t: 1.0, prev_t: 0.9, ..default() })
            .init_resource::<PendingSpawns>()
            .init_resource::<FlockIds>()
            .init_resource::<SwarmRegistry>()
            .init_resource::<PowerupAssets>()
            .add_message::<campaign::LevelComplete>();
        app.world_mut()
            .run_system_once(enqueue_level_events)
            .expect("enqueue runs");
        assert_eq!(app.world().resource::<Messages<campaign::LevelComplete>>().len(), 1);
        app.insert_resource(LevelClock { t: 1.1, prev_t: 1.0, ..default() });
        app.world_mut()
            .run_system_once(enqueue_level_events)
            .expect("enqueue runs");
        assert_eq!(
            app.world().resource::<Messages<campaign::LevelComplete>>().len(),
            1,
            "End fires once"
        );
    }

    #[test]
    fn spawn_event_registers_one_swarm_with_its_reward() {
        let level = data::parse_level(DESERT).expect("desert.ron should parse");
        let (event_t, expected_count, expected_reward) = level
            .events
            .iter()
            .find_map(|event| match &event.kind {
                data::EventKind::Spawn { enemy, count, .. } => Some((
                    event.t,
                    *count,
                    level.enemies.get(enemy).and_then(|def| def.drop),
                )),
                _ => None,
            })
            .expect("the desert has an intro spawn event");
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(level)
            .insert_resource(LevelClock {
                t: event_t,
                prev_t: event_t - 0.1,
                distance: 0.0,
                prev_distance: 0.0,
                speed: 4.0,
            })
            .init_resource::<PendingSpawns>()
            .init_resource::<FlockIds>()
            .init_resource::<SwarmRegistry>()
            .init_resource::<PowerupAssets>()
            .add_message::<campaign::LevelComplete>();

        app.world_mut()
            .run_system_once(enqueue_level_events)
            .expect("enqueuing the t=1 event should succeed");

        let swarms = app.world().resource::<SwarmRegistry>();
        assert_eq!(swarms.waves.len(), 1, "one Spawn event is one swarm");
        let (&id, state) = swarms
            .waves
            .iter()
            .next()
            .expect("the drone swarm is registered");
        assert_eq!(
            state.remaining, expected_count,
            "the intro wave registers every member"
        );
        assert_eq!(
            state.reward, expected_reward,
            "the wave reward is the enemy definition's drop"
        );

        let pending = app.world().resource::<PendingSpawns>();
        assert_eq!(pending.0.len(), expected_count as usize, "every member is queued");
        assert!(
            pending.0.iter().all(|plan| plan.swarm == Some(id)),
            "every queued member carries the swarm id"
        );
    }
}

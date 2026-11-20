//! Level data, timeline and section checkpoints.
//!
//! [`LevelPlugin`] is intentionally **not** part of [`crate::GamePlugin`].
//! Gameplay unit tests build an app from `GamePlugin` only; they must not read
//! level files from disk or spawn timeline content behind their back. The real
//! app adds `LevelPlugin` explicitly in `main.rs`.
//!
//! Loading is synchronous (`std::fs`): one small RON file read once at startup
//! and on F5 in debug builds. This keeps the loader testable without an
//! `AssetServer` and avoids an async round trip for a single document.

pub mod data;
pub mod terrain;
pub mod timeline;

use bevy::prelude::*;

use crate::core::GameSet;
use crate::enemies::spawn_enemy;
use crate::mechanics::powerups::{PowerupAssets, spawn_powerup};
use crate::state::AppState;

use data::{EventKind, LevelData, load_level};
use terrain::TerrainProfile;
use timeline::{
    CurrentSection, LevelClock, PendingSpawns, PlannedSpawn, SectionChanged, advance_clock,
    due_events, restart_from_section, track_section,
};

/// The level loaded at startup and reloaded with F5 in debug builds.
pub const LEVEL_PATH: &str = "assets/levels/desert.ron";

/// Loads the level when the app enters [`AppState::Loading`], then goes to the
/// menu even if loading failed (so the app stays usable and the error is
/// visible in the log).
fn load_level_on_enter(mut commands: Commands, mut next: ResMut<NextState<AppState>>) {
    match load_level(LEVEL_PATH) {
        Ok(data) => {
            info!(
                "Loaded level '{}' ({} sections, {} events)",
                data.name,
                data.sections.len(),
                data.events.len()
            );
            commands.insert_resource(LevelClock::default());
            commands.insert_resource(CurrentSection(0));
            commands.insert_resource(TerrainProfile::from_def(&data.terrain));
            commands.insert_resource(data);
        }
        Err(err) => error!("Failed to load level {LEVEL_PATH}: {err}"),
    }
    next.set(AppState::Menu);
}

/// Turns due timeline events into queued spawns or immediate powerups.
///
/// Enemy spawns are queued so `count`/`interval` groups stagger over time;
/// powerups spawn at once. The boss event is logged only until Task 14.
fn enqueue_level_events(
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    mut pending: ResMut<PendingSpawns>,
    assets: Res<PowerupAssets>,
    mut commands: Commands,
) {
    for event in due_events(&level.events, clock.prev_t, clock.t) {
        match &event.kind {
            EventKind::Spawn {
                enemy,
                at,
                count,
                spacing,
                interval,
            } => {
                for i in 0..*count {
                    pending.0.push(PlannedSpawn {
                        t: clock.t + i as f32 * *interval,
                        enemy: enemy.clone(),
                        at: *at + *spacing * i as f32,
                    });
                }
            }
            EventKind::Powerup { kind, at } => {
                spawn_powerup(&mut commands, *kind, *at, &assets);
            }
            EventKind::Boss => {
                // TODO(Task 14): spawn the sandworm boss.
                info!("Boss event at t={} (spawning arrives in Task 14)", event.t);
            }
        }
    }
}

/// Spawns queued enemies whose scheduled level time has arrived.
fn spawn_pending(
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
                spawn_enemy(&mut commands, &plan.enemy, def, plan.at);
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

    match load_level(LEVEL_PATH) {
        Ok(data) => {
            let index = current.min(data.sections.len().saturating_sub(1));
            info!(
                "Reloaded level '{}', restarting from section {index}",
                data.name
            );
            world.insert_resource(TerrainProfile::from_def(&data.terrain));
            world.insert_resource(data);
            restart_from_section(world, index);
        }
        Err(err) => error!("Failed to reload level {LEVEL_PATH}: {err}"),
    }
}

/// Loads the level, drives the timeline and exposes section checkpoints.
///
/// Not part of [`crate::GamePlugin`]; see the module documentation.
pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SectionChanged>()
            .init_resource::<PendingSpawns>()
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

        #[cfg(debug_assertions)]
        app.add_systems(
            Update,
            reload_level_on_f5.run_if(in_state(AppState::Playing)),
        );
    }
}

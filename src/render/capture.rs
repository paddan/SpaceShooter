//! TEMPORARY development helper: automated screenshots for visual checks.
//!
//! Enabled only when `SPACESHOOTER_CAPTURE` is set. The plugin starts the
//! game, keeps the player alive, holds fire and saves three window screenshots
//! (approach, ravine and convoy) to the system temp directory before exiting.
//!
//! This is not part of the game. Remove it when the visual pass is done.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use leafwing_input_manager::prelude::ActionState;

use crate::combat::Invulnerable;
use crate::input::Action;
use crate::level::timeline::LevelClock;
use crate::mechanics::lives::Lives;
use crate::player::Player;
use crate::state::AppState;

/// Default level times at which the screenshots are taken. Override with a
/// comma-separated `SPACESHOOTER_CAPTURE_TIMES`, e.g. `8,60,183`.
const CAPTURE_TIMES: [f32; 3] = [4.0, 60.0, 120.0];

fn capture_times() -> Vec<f32> {
    std::env::var("SPACESHOOTER_CAPTURE_TIMES")
        .ok()
        .map(|list| list.split(',').filter_map(|t| t.trim().parse().ok()).collect::<Vec<f32>>())
        .filter(|times| !times.is_empty())
        .unwrap_or_else(|| CAPTURE_TIMES.to_vec())
}
/// Seconds to wait after the last screenshot before exiting.
const EXIT_DELAY: f32 = 3.0;

#[derive(Resource, Default)]
struct CaptureState {
    times: Vec<f32>,
    taken: usize,
    exit_in: Option<f32>,
    player_ready: bool,
    /// Desert time at which to end the level and fly into the next one, from
    /// `SPACESHOOTER_CAPTURE_HANDOFF`; capture times then count in that level.
    handoff: Option<f32>,
    handed_off: bool,
    /// The next level's clock has started.
    in_next: bool,
}

/// Ends the first level at the configured time so the captures show the next.
fn capture_handoff(
    mut state: ResMut<CaptureState>,
    clock: Option<Res<LevelClock>>,
    mut done: MessageWriter<crate::level::campaign::LevelComplete>,
) {
    let (Some(at), Some(clock)) = (state.handoff, clock) else {
        return;
    };
    if state.handed_off {
        if clock.t < at {
            state.in_next = true;
        }
        return;
    }
    if clock.t >= at {
        info!("capture: ending the level at t={:.1}", clock.t);
        done.write(crate::level::campaign::LevelComplete);
        state.handed_off = true;
    }
}

fn capture_path(index: usize) -> PathBuf {
    std::env::temp_dir().join(format!("spaceshooter_capture_{index}.png"))
}

fn auto_start(mut next: ResMut<NextState<AppState>>) {
    next.set(AppState::Playing);
}

/// The capture window is often unfocused, and losing focus pauses the game.
/// Keep the run playing so the level clock reaches every capture time.
fn force_playing(state: Res<State<AppState>>, mut next: ResMut<NextState<AppState>>) {
    if matches!(*state.get(), AppState::Paused) {
        next.set(AppState::Playing);
    }
}

/// Keeps the capture run alive and firing so the screenshots show gameplay.
fn prepare_player(
    mut state: ResMut<CaptureState>,
    mut commands: Commands,
    mut lives: ResMut<Lives>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut players: Query<(Entity, &mut ActionState<Action>), With<Player>>,
) {
    if state.player_ready {
        return;
    }
    let Some((entity, mut actions)) = players.iter_mut().next() else {
        return;
    };

    lives.0 = 99;
    // Leafwing derives `Action::Fire` from the mouse button; pressing it once
    // keeps the action held because nothing ever releases it.
    mouse.press(MouseButton::Left);
    actions.press(&Action::Fire);
    commands.entity(entity).insert(Invulnerable { secs: 999.0 });
    state.player_ready = true;
}

/// Seconds before each screenshot at which to set off test explosions, from
/// `SPACESHOOTER_CAPTURE_BOOM`; unset means none.
fn boom_lead() -> Option<f32> {
    std::env::var("SPACESHOOTER_CAPTURE_BOOM").ok()?.parse().ok()
}

/// Sets off a small and a large explosion shortly before each screenshot so
/// the particle effects can be checked visually.
fn test_explosions(
    mut commands: Commands,
    vfx: Res<crate::render::vfx::VfxAssets>,
    clock: Option<Res<LevelClock>>,
    state: Res<CaptureState>,
    mut fired: Local<usize>,
) {
    let (Some(lead), Some(clock)) = (boom_lead(), clock) else {
        return;
    };
    if *fired >= state.times.len() || clock.t < state.times[*fired] - lead {
        return;
    }
    *fired += 1;
    crate::render::vfx::spawn_explosion(&mut commands, &vfx, Vec2::new(-3.0, 3.0), false);
    crate::render::vfx::spawn_explosion(&mut commands, &vfx, Vec2::new(6.0, 1.0), true);
}

/// Spawns one slow projectile of every kind in a column shortly before each
/// screenshot, when `SPACESHOOTER_CAPTURE_SHOTS` is set.
fn test_shots(
    mut commands: Commands,
    assets: Res<crate::combat::BulletAssets>,
    clock: Option<Res<LevelClock>>,
    state: Res<CaptureState>,
    mut fired: Local<usize>,
) {
    use crate::combat::{BulletSpawn, Faction, spawn_bullet};
    if std::env::var_os("SPACESHOOTER_CAPTURE_SHOTS").is_none() {
        return;
    }
    let Some(clock) = clock else {
        return;
    };
    if *fired >= state.times.len() || clock.t < state.times[*fired] - 0.6 {
        return;
    }
    *fired += 1;
    for (i, kind) in crate::render::projectiles::ALL_KINDS.into_iter().enumerate() {
        let y = 6.0 - i as f32 * 2.2;
        spawn_bullet(
            &mut commands,
            &BulletSpawn {
                pos: Vec2::new(4.0, y),
                vel: Vec2::new(-4.0, 0.6),
                radius: kind.radius(),
                damage: 0,
                faction: Faction::Enemy,
                kind,
            },
            &assets,
        );
    }
}

fn take_screenshots(
    mut commands: Commands,
    clock: Option<Res<LevelClock>>,
    mut state: ResMut<CaptureState>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
) {
    if let Some(remaining) = state.exit_in.as_mut() {
        *remaining -= time.delta_secs();
        if *remaining <= 0.0 {
            exit.write(AppExit::Success);
        }
        return;
    }

    let Some(clock) = clock else {
        return;
    };
    if state.handoff.is_some() && !state.in_next {
        return;
    }
    if state.taken >= state.times.len() || clock.t < state.times[state.taken] {
        return;
    }

    let path = capture_path(state.taken);
    info!("capturing screenshot to {}", path.display());
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
    state.taken += 1;

    if state.taken >= state.times.len() {
        state.exit_in = Some(EXIT_DELAY);
    }
}

/// TEMPORARY: automated visual-check screenshots. No-op unless the environment
/// variable is set.
pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        if std::env::var_os("SPACESHOOTER_CAPTURE").is_none() {
            return;
        }

        info!("SPACESHOOTER_CAPTURE set: automated screenshots enabled");
        if std::env::var_os("SPACESHOOTER_CAPTURE_FPS").is_some() {
            app.add_plugins((
                bevy::diagnostic::FrameTimeDiagnosticsPlugin::default(),
                bevy::diagnostic::LogDiagnosticsPlugin::default(),
            ));
        }
        app.insert_resource(CaptureState {
            times: capture_times(),
            handoff: std::env::var("SPACESHOOTER_CAPTURE_HANDOFF").ok().and_then(|t| t.parse().ok()),
            ..default()
        })
            .add_systems(
                Update,
                (auto_start.run_if(in_state(AppState::Menu)), force_playing),
            )
            .add_systems(
                Update,
                (prepare_player, test_explosions, test_shots, capture_handoff, take_screenshots)
                    .chain()
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

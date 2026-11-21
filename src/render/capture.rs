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

/// Level times at which the three screenshots are taken.
const CAPTURE_TIMES: [f32; 3] = [4.0, 60.0, 120.0];
/// Seconds to wait after the last screenshot before exiting.
const EXIT_DELAY: f32 = 3.0;

#[derive(Resource, Default)]
struct CaptureState {
    taken: usize,
    exit_in: Option<f32>,
    player_ready: bool,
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
    if state.taken >= CAPTURE_TIMES.len() || clock.t < CAPTURE_TIMES[state.taken] {
        return;
    }

    let path = capture_path(state.taken);
    info!("capturing screenshot to {}", path.display());
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
    state.taken += 1;

    if state.taken >= CAPTURE_TIMES.len() {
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
        app.init_resource::<CaptureState>()
            .add_systems(
                Update,
                (auto_start.run_if(in_state(AppState::Menu)), force_playing),
            )
            .add_systems(
                Update,
                (prepare_player, take_screenshots).run_if(in_state(AppState::Playing)),
            );
    }
}

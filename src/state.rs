//! Global game states.

use bevy::prelude::*;

/// Top-level states of the game.
#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Loading,
    Menu,
    Playing,
    Paused,
    GameOver,
    Victory,
}

/// Placeholder transition until level loading is implemented in Task 5.
pub fn loading_to_menu(mut next: ResMut<NextState<AppState>>) {
    next.set(AppState::Menu);
}

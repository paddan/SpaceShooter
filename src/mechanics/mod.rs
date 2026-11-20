//! Meta-game mechanics: powerups, wingmen, lives, score and more.
//!
//! Task 4 defines the data types; lives, score and the graze meter arrive in
//! Task 7.

pub mod graze;
pub mod lives;
pub mod powerups;
pub mod score;
pub mod wingmen;

use bevy::prelude::*;

/// Wires up lives, respawning, scoring and the graze meter.
pub struct MechanicsPlugin;

impl Plugin for MechanicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            lives::LivesPlugin,
            score::ScorePlugin,
            graze::GrazePlugin,
        ));
    }
}

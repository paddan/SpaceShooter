//! Meta-game mechanics: powerups, wingmen, lives, score and more.
//!
//! Task 4 defines the data types; lives, score and the graze meter arrive in
//! Task 7.

pub(crate) mod badges;
pub mod difficulty;
pub mod graze;
pub mod leaderboard;
pub mod lives;
pub mod parry;
pub mod perks;
pub mod powerups;
pub mod score;
pub mod wingmen;

use bevy::prelude::*;

/// Wires up lives, respawning, scoring, the graze meter, the parry pulse,
/// powerups and rescuable wingmen.
pub struct MechanicsPlugin;

impl Plugin for MechanicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            lives::LivesPlugin,
            score::ScorePlugin,
            difficulty::DifficultyPlugin,
            leaderboard::LeaderboardPlugin,
            graze::GrazePlugin,
            parry::ParryPlugin,
            perks::PerkPlugin,
            powerups::PowerupPlugin,
            wingmen::WingmanPlugin,
        ));
    }
}

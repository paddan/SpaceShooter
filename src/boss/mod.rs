//! Boss encounters driven by level data.

#[cfg(test)]
mod bench;
pub mod herd_leader;
pub mod sandworm;
pub mod trunk_laser;

use bevy::prelude::*;

pub use sandworm::{BossHealth, BossPlugin};

/// The root of a boss encounter, whichever boss it is. Only one is alive.
#[derive(Component, Debug, Clone, Copy)]
pub struct Boss;

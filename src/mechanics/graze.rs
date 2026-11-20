//! The graze meter.
//!
//! Task 7 only defines the meter so lives and scoring can reset it. The graze
//! detection and multiplier growth arrive in Task 8.

use bevy::prelude::*;

/// How much graze energy the player has stored, in `0..=100`.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct GrazeMeter {
    pub value: f32,
}

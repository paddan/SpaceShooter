//! Powerups dropped by enemies.
//!
//! Task 4 only defines the kind so level and enemy data can name a drop. The
//! pickup, movement and effect systems arrive in Task 10.

use bevy::prelude::*;
use serde::Deserialize;

/// What a dropped powerup grants when collected.
#[derive(Deserialize, Clone, Copy, Debug, Component, PartialEq, Eq)]
pub enum PowerupKind {
    /// Raises the weapon level.
    Weapon,
    /// Refills the graze meter.
    Graze,
    /// Grants an extra life.
    ExtraLife,
}

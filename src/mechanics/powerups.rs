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

/// A live powerup entity on the field.
///
/// Defined now so section checkpoints can despawn powerups together with
/// enemies and bullets; Task 10 adds the spawn, movement and pickup systems.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Powerup(pub PowerupKind);

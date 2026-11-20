//! Rescuable wingmen.
//!
//! Task 4 only defines the kind so enemy data can mark a captive pilot. The
//! rescue, formation and ability systems arrive in Task 11.

use serde::Deserialize;

/// The ability a rescued wingman brings.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WingmanKind {
    /// Fires a three-way spread.
    Spread,
    /// Fires homing missiles.
    Missile,
}

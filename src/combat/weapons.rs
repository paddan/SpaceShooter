//! The player's weapon: levels, volleys and fire timing.

use bevy::prelude::*;

use super::{BulletKind, BulletSpawn, Faction};

/// Seconds between player volleys while fire is held.
pub const FIRE_INTERVAL: f32 = 0.08;
/// Bullet speed in world units per second.
pub const BULLET_SPEED: f32 = 40.0;
/// Damage per player bullet.
pub const BULLET_DAMAGE: i32 = 1;
/// Collision radius of a player bullet.
pub const BULLET_RADIUS: f32 = 0.12;
/// Highest weapon level.
pub const MAX_WEAPON_LEVEL: u8 = 3;

/// The player's current weapon level, from 1 to 3.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponLevel(pub u8);

impl Default for WeaponLevel {
    fn default() -> Self {
        Self(1)
    }
}

impl WeaponLevel {
    /// The level clamped to the supported range.
    pub fn clamped_level(&self) -> u8 {
        self.0.clamp(1, MAX_WEAPON_LEVEL)
    }
}

/// Builds one volley for the given weapon level.
///
/// Level 1 fires a single shot, level 2 three shots at 0° and ±5°, and level 3
/// five shots at 0°, ±5° and ±12°. Every bullet flies along +x at
/// [`BULLET_SPEED`].
pub fn player_volley(level: u8, origin: Vec2) -> Vec<BulletSpawn> {
    let angles_deg: &[f32] = match level.clamp(1, MAX_WEAPON_LEVEL) {
        1 => &[0.0],
        2 => &[0.0, 5.0, -5.0],
        _ => &[0.0, 5.0, -5.0, 12.0, -12.0],
    };

    angles_deg
        .iter()
        .map(|deg| {
            let angle = deg.to_radians();
            BulletSpawn {
                pos: origin,
                vel: Vec2::new(angle.cos(), angle.sin()) * BULLET_SPEED,
                radius: BULLET_RADIUS,
                damage: BULLET_DAMAGE,
                faction: Faction::Player,
                kind: BulletKind::Player,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volley_counts() {
        assert_eq!(
            [1, 2, 3].map(|level| player_volley(level, Vec2::ZERO).len()),
            [1, 3, 5]
        );
    }

    #[test]
    fn volley_level3_angles() {
        let volley = player_volley(3, Vec2::ZERO);
        let mut angles: Vec<i32> = volley
            .iter()
            .map(|bullet| bullet.vel.to_angle().to_degrees().round() as i32)
            .collect();
        angles.sort();
        assert_eq!(angles, vec![-12, -5, 0, 5, 12]);
    }
}

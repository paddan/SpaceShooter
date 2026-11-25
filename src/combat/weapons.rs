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
pub const MAX_WEAPON_LEVEL: u8 = 6;

/// The player's current weapon level.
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

    pub fn name(&self) -> &'static str {
        match self.clamped_level() {
            1 => "PULSE",
            2 => "TRIDENT",
            3 => "FAN",
            4 => "TWIN LANCE",
            5 => "CROSSFIRE",
            _ => "STORM",
        }
    }

    pub fn fire_interval(&self) -> f32 {
        match self.clamped_level() {
            4 => 0.095,
            5 => 0.09,
            6 => 0.105,
            _ => FIRE_INTERVAL,
        }
    }
}

/// Builds one volley for the given weapon level.
pub fn player_volley(level: u8, origin: Vec2) -> Vec<BulletSpawn> {
    let (core, angles): (&[(f32, f32)], &[f32]) = match level.clamp(1, MAX_WEAPON_LEVEL) {
        1 => (&[], &[0.0]),
        2 => (&[], &[0.0, 5.0, -5.0]),
        3 => (&[], &[0.0, 5.0, -5.0, 12.0, -12.0]),
        4 => (&[(0.32, 0.0), (-0.32, 0.0)], &[0.0, 5.0, -5.0]),
        5 => (
            &[(0.73, -7.0), (-0.73, 7.0)],
            &[0.0, 10.0, -10.0, 20.0, -20.0],
        ),
        _ => (
            &[(0.0, 0.0), (0.52, 3.0), (-0.52, -3.0)],
            &[10.0, -10.0, 21.0, -21.0],
        ),
    };

    let shot = |offset_y: f32, angle_deg: f32, heavy: bool| {
        let angle = angle_deg.to_radians();
        BulletSpawn {
            pos: origin + Vec2::Y * offset_y,
            vel: Vec2::from_angle(angle)
                * if heavy {
                    BULLET_SPEED * 1.3
                } else {
                    BULLET_SPEED
                },
            radius: if heavy {
                BULLET_RADIUS * 1.6
            } else {
                BULLET_RADIUS
            },
            damage: if heavy { 2 } else { BULLET_DAMAGE },
            faction: Faction::Player,
            kind: BulletKind::Player,
        }
    };
    core.iter()
        .map(|&(offset, angle)| shot(offset, angle, true))
        .chain(angles.iter().map(|&angle| shot(0.0, angle, false)))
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

    #[test]
    fn advanced_upgrades_have_distinct_patterns() {
        let lance = player_volley(4, Vec2::ZERO);
        let crossfire = player_volley(5, Vec2::ZERO);
        let storm = player_volley(MAX_WEAPON_LEVEL, Vec2::ZERO);
        assert!(lance[0].pos.y > 0.0 && lance[0].vel.y == 0.0 && lance[0].damage == 2);
        assert!(crossfire[0].pos.y > 0.0 && crossfire[0].vel.y < 0.0);
        assert!(crossfire[1].pos.y < 0.0 && crossfire[1].vel.y > 0.0);
        assert_eq!(storm[0].pos, Vec2::ZERO);
        assert!(storm[0].damage > BULLET_DAMAGE);
        assert!(storm.iter().map(|shot| shot.damage).sum::<i32>() > 8);
    }
}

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

/// Most surplus stacks a maxed weapon can hold.
pub const MAX_SURPLUS: u8 = 3;
/// Extra damage per surplus stack on the volley's heavy shots.
pub const SURPLUS_HEAVY_DAMAGE: i32 = 1;
/// Overdrive seconds one surplus pickup grants.
pub const OVERDRIVE_SECS: f32 = 6.0;
/// Overdrive time stacks up to this many seconds.
pub const MAX_OVERDRIVE_SECS: f32 = 15.0;
/// Fire interval multiplier while overdrive runs.
pub const OVERDRIVE_INTERVAL: f32 = 0.7;

/// What weapon upgrades beyond [`MAX_WEAPON_LEVEL`] are worth.
///
/// Every upgrade collected at max level:
/// * starts or extends **overdrive**: no heat and faster fire for a few seconds;
/// * adds a **surplus stack** (up to [`MAX_SURPLUS`]): each one gives the heavy
///   shots more damage, and a hit drains the stacks instead of a weapon level.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct WeaponSurplus {
    pub stacks: u8,
    /// Seconds of overdrive left.
    pub overdrive: f32,
}

impl WeaponSurplus {
    /// Banks one upgrade collected at max level.
    pub fn charge(&mut self) {
        self.stacks = (self.stacks + 1).min(MAX_SURPLUS);
        self.overdrive = (self.overdrive + OVERDRIVE_SECS).min(MAX_OVERDRIVE_SECS);
    }

    pub fn overdrive_active(&self) -> bool {
        self.overdrive > 0.0
    }

    /// Extra damage for heavy shots.
    pub fn heavy_bonus(&self) -> i32 {
        i32::from(self.stacks) * SURPLUS_HEAVY_DAMAGE
    }

    /// Takes a hit: drains every stack and returns whether one was there to
    /// shield the weapon level. Overdrive ends as well.
    pub fn absorb_hit(&mut self) -> bool {
        self.overdrive = 0.0;
        std::mem::take(&mut self.stacks) > 0
    }
}

/// Sent when a new level strips the weapon back to its first level.
#[derive(Message, Debug, Clone, Copy, Default)]
pub struct WeaponStripped;

/// Strips the weapon back to [`WeaponLevel::default`] with no surplus and
/// cold guns, so every level is fought up from the bottom again.
pub fn strip_weapon(world: &mut World) {
    world.insert_resource(WeaponLevel::default());
    world.insert_resource(WeaponSurplus::default());
    world.insert_resource(WeaponHeat::default());
    if let Some(mut messages) = world.get_resource_mut::<Messages<WeaponStripped>>() {
        messages.write(WeaponStripped);
    }
}

/// Raises the weapon one level, or banks surplus at the cap.
pub fn upgrade_weapon(weapon: &mut WeaponLevel, surplus: &mut WeaponSurplus) {
    if weapon.0 < MAX_WEAPON_LEVEL {
        weapon.0 += 1;
    } else {
        surplus.charge();
    }
}

/// Heat one volley adds; the meter runs from 0 (cold) to 1 (overheated).
pub const HEAT_PER_VOLLEY: f32 = 0.011;
/// Heat lost per second while the trigger is released or the guns are
/// overheated. A full meter cools down in 2.5 s.
pub const HEAT_COOL_RATE: f32 = 0.4;
/// The guns fire again once an overheat has cooled to this level.
pub const OVERHEAT_RECOVER: f32 = 0.3;
/// How much slower the guns fire at full heat, on top of the normal interval:
/// the interval is multiplied by `1 + HEAT_SLOWDOWN · heat²`.
pub const HEAT_SLOWDOWN: f32 = 2.0;

/// How hot the player's guns are.
///
/// Every volley adds heat, and hotter guns fire more slowly. At full heat the
/// guns lock until they cool to [`OVERHEAT_RECOVER`]. Heat only drains while
/// the trigger is released, so the player has to pause to cool down.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct WeaponHeat {
    /// 0 is cold, 1 is overheated.
    pub value: f32,
    /// The guns are locked until they cool to [`OVERHEAT_RECOVER`].
    pub overheated: bool,
}

impl WeaponHeat {
    /// Multiplier on the weapon's fire interval at the current heat.
    pub fn interval_multiplier(&self) -> f32 {
        1.0 + HEAT_SLOWDOWN * self.value * self.value
    }

    /// Whether the guns may fire at all.
    pub fn can_fire(&self) -> bool {
        !self.overheated
    }

    /// Adds one volley's heat and locks the guns at the top.
    pub fn add_volley(&mut self) {
        self.add_scaled_volley(1.0);
    }

    /// Adds `factor` times one volley's heat, e.g. with cooler guns.
    pub fn add_scaled_volley(&mut self, factor: f32) {
        self.value = (self.value + HEAT_PER_VOLLEY * factor).min(1.0);
        if self.value >= 1.0 {
            self.overheated = true;
        }
    }

    /// Drains heat for `dt` seconds and unlocks the guns once cool enough.
    pub fn cool(&mut self, dt: f32) {
        self.value = (self.value - HEAT_COOL_RATE * dt).max(0.0);
        if self.overheated && self.value <= OVERHEAT_RECOVER {
            self.overheated = false;
        }
    }
}

/// How fast a seeker turns towards its target, in radians per second.
pub const SEEKER_TURN_RATE: f32 = 6.0;
/// Speed of a seeker.
pub const SEEKER_SPEED: f32 = 22.0;

/// Two homing seekers launched up and down from the ship.
pub fn seeker_salvo(origin: Vec2, damage: i32) -> [BulletSpawn; 2] {
    [55.0_f32, -55.0].map(|angle: f32| BulletSpawn {
        pos: origin + Vec2::new(0.2, angle.signum() * 0.35),
        vel: Vec2::from_angle(angle.to_radians()) * SEEKER_SPEED,
        radius: BULLET_RADIUS * 1.4,
        damage,
        faction: Faction::Player,
        kind: BulletKind::Player,
    })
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
    fn heat_slows_fire_then_locks_until_cool() {
        let mut heat = WeaponHeat::default();
        assert_eq!(heat.interval_multiplier(), 1.0);

        let mut volleys = 0;
        while heat.can_fire() {
            heat.add_volley();
            volleys += 1;
        }
        assert_eq!(volleys, (1.0 / HEAT_PER_VOLLEY).ceil() as i32);
        assert!(heat.overheated);
        assert!((heat.interval_multiplier() - (1.0 + HEAT_SLOWDOWN)).abs() < 1e-5);

        heat.cool(0.5);
        assert!(!heat.can_fire(), "still locked above the recovery level");
        heat.cool((1.0 - OVERHEAT_RECOVER) / HEAT_COOL_RATE);
        assert!(heat.can_fire());
        assert!(heat.value <= OVERHEAT_RECOVER + 1e-5);

        heat.cool(10.0);
        assert_eq!(heat.value, 0.0);
    }

    #[test]
    fn hotter_guns_fire_more_slowly() {
        let warm = WeaponHeat { value: 0.5, overheated: false };
        let hot = WeaponHeat { value: 0.9, overheated: false };
        assert!(warm.interval_multiplier() > 1.0);
        assert!(hot.interval_multiplier() > warm.interval_multiplier());
    }

    #[test]
    fn upgrades_past_max_bank_surplus_and_overdrive() {
        let mut weapon = WeaponLevel(MAX_WEAPON_LEVEL - 1);
        let mut surplus = WeaponSurplus::default();
        upgrade_weapon(&mut weapon, &mut surplus);
        assert_eq!((weapon.0, surplus.stacks), (MAX_WEAPON_LEVEL, 0));
        assert!(!surplus.overdrive_active());

        for _ in 0..10 {
            upgrade_weapon(&mut weapon, &mut surplus);
        }
        assert_eq!(weapon.0, MAX_WEAPON_LEVEL);
        assert_eq!(surplus.stacks, MAX_SURPLUS);
        assert_eq!(surplus.heavy_bonus(), i32::from(MAX_SURPLUS) * SURPLUS_HEAVY_DAMAGE);
        assert_eq!(surplus.overdrive, MAX_OVERDRIVE_SECS);

        assert!(surplus.absorb_hit());
        assert_eq!(surplus, WeaponSurplus::default());
        assert!(!surplus.absorb_hit(), "no stacks left to shield the level");
    }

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

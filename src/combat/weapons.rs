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

/// Each row adds the pairs made possible by the latest pickup. Zero
/// denotes an empty slot. The first slot is the active ship’s primary emitter.
const PAIRS: [[u8; 2]; 10] = [
    [2, 3],
    [2, 4],
    [3, 4],
    [2, 5],
    [3, 5],
    [4, 5],
    [2, 6],
    [3, 6],
    [4, 6],
    [5, 6],
];

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponLevel {
    unlocked: u8,
    pair: usize,
}

impl Default for WeaponLevel {
    fn default() -> Self {
        Self::new(1)
    }
}

impl WeaponLevel {
    pub fn new(level: u8) -> Self {
        let unlocked = level.clamp(1, MAX_WEAPON_LEVEL);
        let mut weapon = Self { unlocked, pair: 0 };
        weapon.pair = weapon.pair_count() - 1;
        weapon
    }

    pub fn clamped_level(&self) -> u8 {
        self.unlocked
    }

    pub fn pair_count(&self) -> usize {
        PAIRS
            .iter()
            .take_while(|pair| pair[1] <= self.unlocked)
            .count()
            .max(1)
    }

    pub fn pair_number(&self) -> usize {
        self.pair + 1
    }

    pub fn cycle(&mut self, step: i32) {
        self.pair = (self.pair as i32 + step).rem_euclid(self.pair_count() as i32) as usize;
    }

    /// Names of the loadouts the current level allows, in cycling order.
    pub fn loadouts(&self) -> Vec<String> {
        (0..self.pair_count())
            .map(|pair| Self { pair, ..*self }.loadout_name())
            .collect()
    }

    /// Equips the loadout at `index` in [`Self::loadouts`]. False if out of range.
    pub fn select(&mut self, index: usize) -> bool {
        let ok = index < self.pair_count();
        if ok {
            self.pair = index;
        }
        ok
    }

    pub fn downgrade(&mut self) {
        self.unlocked = self.unlocked.saturating_sub(1).max(1);
        self.pair = self.pair.min(self.pair_count() - 1);
    }

    fn modules(&self) -> [u8; 2] {
        match self.unlocked {
            1 => [0, 0],
            2 => [2, 0],
            _ => PAIRS[self.pair],
        }
    }

    pub fn name(&self) -> &'static str {
        module_name(self.unlocked)
    }

    pub fn loadout_name(&self) -> String {
        match self.modules() {
            [0, 0] => "PULSE".into(),
            [a, 0] => module_name(a).into(),
            [a, b] => format!("{} + {}", module_name(a), module_name(b)),
        }
    }

    pub fn fire_interval(&self) -> f32 {
        // Heavy modules trade fire rate for damage.
        FIRE_INTERVAL + 0.016 * self.modules().iter().filter(|&&m| m >= 4).count() as f32
    }
}

/// One line per weapon module, for players and AI tacticians.
pub fn module_notes() -> String {
    // Keep in step with the shot table in `player_volley`.
    [
        (1, "ship-specific primary, upgraded at levels 3 and 5"),
        (2, "narrow pair at +/-5 degrees"),
        (3, "wide pair at +/-12 degrees"),
        (4, "heavy parallel pair"),
        (5, "heavy pair from the wings angled inwards"),
        (6, "heavy very wide pair at +/-21 degrees"),
    ]
    .iter()
    .map(|(id, note)| format!("{} {note}", module_name(*id)))
    .collect::<Vec<_>>()
    .join("; ")
}

fn module_name(id: u8) -> &'static str {
    match id {
        1 => "PULSE",
        2 => "TRIDENT",
        3 => "FAN",
        4 => "TWIN LANCE",
        5 => "CROSSFIRE",
        6 => "STORM",
        _ => unreachable!(),
    }
}

/// A surplus pickup protects one module loss and refreshes a short burst.
/// Neither damage nor overdrive duration stacks.
pub const MAX_SURPLUS: u8 = 1;
pub const OVERDRIVE_SECS: f32 = 2.0;
pub const OVERDRIVE_INTERVAL: f32 = 0.85;

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct WeaponSurplus {
    pub stacks: u8,
    pub overdrive: f32,
}

impl WeaponSurplus {
    pub fn charge(&mut self) {
        self.stacks = MAX_SURPLUS;
        self.overdrive = OVERDRIVE_SECS;
    }

    pub fn overdrive_active(&self) -> bool {
        self.overdrive > 0.0
    }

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
    if weapon.unlocked < MAX_WEAPON_LEVEL {
        *weapon = WeaponLevel::new(weapon.unlocked + 1);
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

/// Each shot keeps the style of its source module, even in a mixed pair.
pub fn player_volley(weapon: &WeaponLevel, origin: Vec2) -> Vec<(u8, BulletSpawn)> {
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
    let mut volley = Vec::with_capacity(5);
    volley.push((1, shot(0., 0., false)));
    for module in weapon.modules() {
        let (offset, angle, heavy) = match module {
            0 => continue,
            2 => (0., 5., false),
            3 => (0., 12., false),
            4 => (0.32, 0., true),
            5 => (0.73, -7., true),
            6 => (0.18, 21., true),
            _ => unreachable!(),
        };
        for sign in [1., -1.] {
            volley.push((module, shot(offset * sign, angle * sign, heavy)));
        }
    }
    volley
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
        let warm = WeaponHeat {
            value: 0.5,
            overheated: false,
        };
        let hot = WeaponHeat {
            value: 0.9,
            overheated: false,
        };
        assert!(warm.interval_multiplier() > 1.0);
        assert!(hot.interval_multiplier() > warm.interval_multiplier());
    }

    #[test]
    fn upgrades_past_max_bank_surplus_and_overdrive() {
        let mut weapon = WeaponLevel::new(MAX_WEAPON_LEVEL - 1);
        let mut surplus = WeaponSurplus::default();
        upgrade_weapon(&mut weapon, &mut surplus);
        assert_eq!(
            (weapon.clamped_level(), surplus.stacks),
            (MAX_WEAPON_LEVEL, 0)
        );
        assert!(!surplus.overdrive_active());

        for _ in 0..10 {
            upgrade_weapon(&mut weapon, &mut surplus);
        }
        assert_eq!(weapon.clamped_level(), MAX_WEAPON_LEVEL);
        assert_eq!(surplus.stacks, MAX_SURPLUS);
        assert_eq!(surplus.overdrive, OVERDRIVE_SECS);

        assert!(surplus.absorb_hit());
        assert_eq!(surplus, WeaponSurplus::default());
        assert!(!surplus.absorb_hit(), "no stacks left to shield the level");
    }

    #[test]
    fn volley_counts() {
        assert_eq!(
            [1, 2, 3].map(|level| player_volley(&WeaponLevel::new(level), Vec2::ZERO).len()),
            [1, 3, 5]
        );
    }

    #[test]
    fn volley_level3_angles() {
        let volley = player_volley(&WeaponLevel::new(3), Vec2::ZERO);
        let mut angles: Vec<i32> = volley
            .iter()
            .map(|(_, bullet)| bullet.vel.to_angle().to_degrees().round() as i32)
            .collect();
        angles.sort();
        assert_eq!(angles, vec![-12, -5, 0, 5, 12]);
    }

    #[test]
    fn all_pairs_are_reachable_in_both_directions_and_limit_firepower() {
        let mut weapon = WeaponLevel::new(MAX_WEAPON_LEVEL);
        let mut pairs = std::collections::HashSet::new();
        for _ in 0..10 {
            let [a, b] = weapon.modules();
            assert!(a >= 2 && a < b && b <= MAX_WEAPON_LEVEL);
            assert!(pairs.insert([a, b]));
            let volley = player_volley(&weapon, Vec2::ZERO);
            assert_eq!(volley.len(), 5);
            assert_eq!(
                volley.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
                [1, a, a, b, b]
            );
            assert!(volley.iter().map(|(_, shot)| shot.damage).sum::<i32>() <= 9);
            weapon.cycle(1);
        }
        assert_eq!(weapon.modules(), [5, 6]);
        weapon.cycle(1);
        assert_eq!(weapon.modules(), [2, 3]);
        weapon.downgrade();
        assert_eq!(weapon.modules(), [2, 3]);
        weapon.cycle(-1);
        assert_eq!(weapon.modules(), [4, 5]);
        weapon.downgrade();
        assert_eq!(weapon.modules(), [3, 4]);
    }

    #[test]
    fn advanced_modules_have_distinct_patterns() {
        let mut weapon = WeaponLevel::new(6);
        weapon.cycle(-1);
        let volley = player_volley(&weapon, Vec2::ZERO);
        assert!(volley[1].1.pos.y > 0. && volley[1].1.vel.y == 0. && volley[1].1.damage == 2);
        assert!(volley[3].1.vel.y > 0. && volley[4].1.vel.y < 0.);
        weapon.cycle(1);
        let volley = player_volley(&weapon, Vec2::ZERO);
        assert!(volley[1].1.pos.y > 0. && volley[1].1.vel.y < 0.);
        assert!(volley[2].1.pos.y < 0. && volley[2].1.vel.y > 0.);
    }
}

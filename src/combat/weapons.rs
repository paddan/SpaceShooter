//! The player's weapon: levels, volleys and fire timing.

use bevy::prelude::*;

use super::modules::ModuleId;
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

    /// The weapon a capture run starts with: `level` is `1..=6`; `loadout` is
    /// a 0-based pair index or a name from [`Self::loadouts`] (any case). A
    /// missing or unknown loadout keeps the newest pair, as [`Self::new`] does.
    pub fn from_capture(level: Option<&str>, loadout: Option<&str>) -> Option<WeaponLevel> {
        let level: u8 = level?.trim().parse().ok()?;
        if !(1..=MAX_WEAPON_LEVEL).contains(&level) {
            return None;
        }
        let mut weapon = Self::new(level);
        if let Some(loadout) = loadout.map(str::trim) {
            let index = loadout
                .parse::<usize>()
                .ok()
                .or_else(|| weapon.loadouts().iter().position(|name| name.eq_ignore_ascii_case(loadout)));
            if let Some(index) = index {
                weapon.select(index);
            }
        }
        Some(weapon)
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

    /// The equipped modules, by slot.
    pub fn module_ids(&self) -> [Option<ModuleId>; 2] {
        self.modules().map(ModuleId::from_id)
    }

    /// The name of the newest module unlocked, or PULSE at level 1.
    pub fn name(&self) -> &'static str {
        ModuleId::from_id(self.unlocked).map_or(PRIMARY_NAME, ModuleId::name)
    }

    pub fn loadout_name(&self) -> String {
        match self.module_ids() {
            [Some(a), Some(b)] => format!("{} + {}", a.name(), b.name()),
            [Some(a), None] | [None, Some(a)] => a.name().into(),
            [None, None] => PRIMARY_NAME.into(),
        }
    }

    pub fn fire_interval(&self) -> f32 {
        // Heavy modules trade fire rate for damage.
        FIRE_INTERVAL + 0.016 * self.module_ids().iter().flatten().filter(|m| m.heavy()).count() as f32
    }
}

/// The name of the ship's own gun at level 1.
const PRIMARY_NAME: &str = "PULSE";

/// One line per weapon module, for players and AI tacticians.
pub fn module_notes() -> String {
    std::iter::once(format!("{PRIMARY_NAME} ship-specific primary, upgraded at levels 3 and 5"))
        .chain(ModuleId::ALL.map(|module| format!("{} {}", module.name(), module.note())))
        .collect::<Vec<_>>()
        .join("; ")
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

/// The ship's primary shot, straight ahead from `origin`.
pub fn primary_shot(origin: Vec2) -> BulletSpawn {
    BulletSpawn {
        pos: origin,
        vel: Vec2::X * BULLET_SPEED,
        radius: BULLET_RADIUS,
        damage: BULLET_DAMAGE,
        faction: Faction::Player,
        kind: BulletKind::Player,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_picks_level_and_loadout() {
        assert_eq!(WeaponLevel::from_capture(Some("6"), Some("9")).unwrap().pair_number(), 10);
        let name = WeaponLevel::new(6).loadouts()[3].to_lowercase();
        assert_eq!(WeaponLevel::from_capture(Some("6"), Some(&name)).unwrap().pair_number(), 4);
        assert_eq!(WeaponLevel::from_capture(Some("6"), Some("nonsense")).unwrap(), WeaponLevel::new(6));
        assert!(WeaponLevel::from_capture(Some("7"), None).is_none());
        assert!(WeaponLevel::from_capture(None, Some("1")).is_none());
    }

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
    fn all_pairs_are_reachable_in_both_directions() {
        let mut weapon = WeaponLevel::new(MAX_WEAPON_LEVEL);
        let mut pairs = std::collections::HashSet::new();
        for _ in 0..10 {
            let [a, b] = weapon.modules();
            assert!(a >= 2 && a < b && b <= MAX_WEAPON_LEVEL);
            assert!(pairs.insert([a, b]));
            assert!(weapon.module_ids().iter().all(Option::is_some));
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
}

//! Fleet selection persists across lives and menu visits. Specialisations
//! follow the equipped weapon level, including downgrades and continues.
use bevy::prelude::*;

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ship {
    #[default]
    Phoenix,
    Peregrine,
    Manta,
    Valkyrie,
    Dragonfly,
}

impl Ship {
    pub const ALL: [Self; 5] = [
        Self::Phoenix,
        Self::Peregrine,
        Self::Manta,
        Self::Valkyrie,
        Self::Dragonfly,
    ];

    pub fn moved(self, step: i32) -> Self {
        let index = Self::ALL.iter().position(|&s| s == self).unwrap();
        Self::ALL[(index as i32 + step).rem_euclid(Self::ALL.len() as i32) as usize]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Phoenix => "Phoenix",
            Self::Peregrine => "Peregrine",
            Self::Manta => "Manta",
            Self::Valkyrie => "Valkyrie",
            Self::Dragonfly => "Dragonfly",
        }
    }

    pub fn image(self, server: Option<&AssetServer>) -> Handle<Image> {
        server
            .map(|s| s.load(format!("fleet/{}.png", self.name().to_ascii_lowercase())))
            .unwrap_or_default()
    }

    pub fn weapon(self) -> &'static str {
        match self {
            Self::Phoenix => "SOLAR FLARE",
            Self::Peregrine => "TWIN RAILS",
            Self::Manta => "TIDAL WAVE",
            Self::Valkyrie => "HEAVY SLUG",
            Self::Dragonfly => "FIREFLIES",
        }
    }

    pub fn description(self) -> (&'static str, &'static str) {
        match self {
            Self::Phoenix => ("Braided flame feathers  /  20% faster cooling", "Rebirth sparks  /  Corona flares"),
            Self::Peregrine => ("Piercing rails  /  15% faster flight", "Faster rails, pierce 2  /  Sonic crack"),
            Self::Manta => ("Crashing waves  /  25% more graze charge", "Wider crests  /  Focus jet"),
            Self::Valkyrie => ("Punch-through slugs  /  10% slower flight", "Shrapnel  /  Stagger"),
            Self::Dragonfly => ("Marking fireflies  /  35% wider pickup range", "+1 on marked  /  Fireflies split"),
        }
    }

    pub fn tier(level: u8) -> u8 {
        match level {
            0..=2 => 0,
            3..=4 => 1,
            _ => 2,
        }
    }

    pub fn flight(self, mut cfg: crate::player::PlayerConfig) -> crate::player::PlayerConfig {
        let factor = match self {
            Self::Peregrine => 1.15,
            Self::Valkyrie => 0.9,
            _ => 1.,
        };
        cfg.speed *= factor;
        cfg.mouse_speed *= factor;
        cfg
    }

    pub fn guns(self, level: u8, _focused: bool) -> Guns {
        let tier = Self::tier(level);
        let mut guns = Guns::default();
        match self {
            Self::Phoenix => {
                guns.interval = 1.24;
                guns.cooling = 1.2;
            }
            Self::Peregrine => {
                guns.interval = 0.7;
                // TWIN RAILS: 25 % faster, and 20 % more from tier 1.
                guns.speed = 1.25 * if tier >= 1 { 1.2 } else { 1. };
            }
            Self::Manta => {
                guns.speed = 0.81;
                guns.interval = 1.15;
            }
            Self::Valkyrie => {
                guns.interval = 1.42;
                guns.speed = 0.72;
                guns.pulse_bonus = 1 + tier as i32;
            }
            Self::Dragonfly => {
                guns.speed = 0.87;
                guns.interval = 0.72;
                guns.tracking = crate::combat::fleet::FIREFLY_TURN_RATE;
            }
        }
        guns
    }
}

pub struct Guns {
    pub cooling: f32,
    pub heat: f32,
    pub speed: f32,
    pub interval: f32,
    pub pulse_bonus: i32,
    pub tracking: f32,
}

impl Default for Guns {
    fn default() -> Self {
        Self {
            cooling: 1.,
            heat: 1.,
            speed: 1.,
            interval: 1.,
            pulse_bonus: 0,
            tracking: 0.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_ship_has_two_upgrade_steps() {
        let cfg = crate::player::PlayerConfig::default();
        assert!(Ship::Peregrine.flight(cfg).speed > cfg.speed);
        assert!(Ship::Valkyrie.flight(cfg).mouse_speed < cfg.mouse_speed);
        assert_eq!(Ship::Dragonfly.guns(2, false).tracking, 3.);
        assert_eq!(Ship::Manta.guns(6, false).interval, 1.15);
        for (low, high) in [(2, 3), (4, 5)] {
            let pair = |ship: Ship| (ship.guns(low, true), ship.guns(high, true));
            // Phoenix's steps are rebirth and corona (combat::fleet); its
            // guns heat the same on every tier and cool 20 % faster.
            let (a, b) = pair(Ship::Phoenix);
            assert_eq!((a.heat, b.heat, b.cooling), (1.0, 1.0, 1.2));
            // Peregrine's second step is the crack (combat::fleet).
            let (a, b) = pair(Ship::Peregrine);
            assert!(a.speed <= b.speed && b.speed == 1.5);
            // Manta's steps are the larger crest and the Focus jet
            // (combat::fleet); its fire rate stays put.
            let (a, b) = pair(Ship::Manta);
            assert_eq!(a.interval, b.interval);
            let (a, b) = pair(Ship::Valkyrie);
            assert!(a.pulse_bonus < b.pulse_bonus);
            // Dragonfly's steps are the lit bonus and the brood
            // (combat::fleet); steering stays at 3 rad/s.
            let (a, b) = pair(Ship::Dragonfly);
            assert_eq!((a.tracking, b.tracking), (3., 3.));
        }
    }
}

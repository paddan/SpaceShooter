//! The five weapon modules, each with its own verb, rhythm and look.
//!
//! `player_fire` writes one [`Volley`] per volley, after the ship's primary.
//! Each module's system reads it and fires when [`Volley::fires`] says its
//! turn has come: two modules with the same rhythm take turns.

use bevy::prelude::*;

use super::weapons::WeaponStripped;
use crate::core::GameSet;
use crate::fleet::Ship;
use crate::render::projectiles::ShotStyle;
use crate::state::AppState;

pub mod arc;
pub mod aurora;
pub mod bloom;
pub mod ricochet;
pub mod singularity;

/// A weapon module, on its pickup level's slot (2–6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModuleId {
    Ricochet,
    Arc,
    Bloom,
    Singularity,
    Aurora,
}

impl ModuleId {
    pub const ALL: [ModuleId; 5] = [Self::Ricochet, Self::Arc, Self::Bloom, Self::Singularity, Self::Aurora];

    /// The module unlocked at weapon level `id`.
    pub fn from_id(id: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|module| module.id() == id)
    }

    pub fn id(self) -> u8 {
        match self {
            Self::Ricochet => 2,
            Self::Arc => 3,
            Self::Bloom => 4,
            Self::Singularity => 5,
            Self::Aurora => 6,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ricochet => "RICOCHET",
            Self::Arc => "ARC",
            Self::Bloom => "BLOOM",
            Self::Singularity => "SINGULARITY",
            Self::Aurora => "AURORA",
        }
    }

    /// What it does, in a short phrase for players and AI tacticians.
    pub fn note(self) -> &'static str {
        match self {
            Self::Ricochet => "discs bounce off ground and rock; hits flanks",
            Self::Arc => "bolt chains through swarms",
            Self::Bloom => "heavy seed grows, best far away",
            Self::Singularity => "heavy well pulls scattered enemies in",
            Self::Aurora => "heavy laser burns one tough target, hardest up close",
        }
    }

    /// Heavy modules slow the guns.
    pub fn heavy(self) -> bool {
        matches!(self, Self::Bloom | Self::Singularity | Self::Aurora)
    }

    /// Fires every `cadence`-th volley.
    pub fn cadence(self) -> u32 {
        match self {
            Self::Ricochet | Self::Arc => 2,
            Self::Bloom => 3,
            Self::Singularity | Self::Aurora => 1,
        }
    }

    pub fn style(self) -> ShotStyle {
        match self {
            Self::Ricochet => ShotStyle::StarDisc,
            Self::Arc => ShotStyle::ArcBolt,
            Self::Bloom => ShotStyle::BloomSeed,
            Self::Singularity => ShotStyle::WellCore,
            Self::Aurora => ShotStyle::AuroraRibbon,
        }
    }
}

/// Whether `module` in `slot` fires on the volley after `volley` earlier ones.
pub fn fires_on(module: ModuleId, volley: u32, slot: u32) -> bool {
    (volley + slot).is_multiple_of(module.cadence())
}

/// Volleys fired since the weapon was last stripped.
#[derive(Resource, Debug, Default)]
pub struct WeaponClock {
    pub volleys: u32,
}

/// One volley of the player's guns, written after the primary has fired.
#[derive(Message, Debug, Clone, Copy)]
pub struct Volley {
    /// 1 for the first volley after a strip.
    pub number: u32,
    pub origin: Vec2,
    pub modules: [Option<ModuleId>; 2],
    /// Extra damage per shot (HEAVY ROUNDS).
    pub bonus: i32,
    pub ship: Ship,
    pub overdrive: bool,
}

impl Volley {
    /// Whether `module` is equipped and fires on this volley.
    pub fn fires(&self, module: ModuleId) -> bool {
        self.modules
            .iter()
            .position(|slot| *slot == Some(module))
            .is_some_and(|slot| fires_on(module, self.number.saturating_sub(1), slot as u32))
    }
}

fn reset_clock(mut stripped: MessageReader<WeaponStripped>, mut clock: ResMut<WeaponClock>) {
    if stripped.read().count() > 0 {
        clock.volleys = 0;
    }
}

/// The module systems, after the primary in `GameSet::Spawn`.
pub struct ModulesPlugin;

impl Plugin for ModulesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WeaponClock>()
            .add_message::<Volley>()
            .add_message::<singularity::WellCollapsed>()
            .add_systems(
                Update,
                (reset_clock, arc::fade_links, singularity::clear_wells_on_strip, aurora::clear_beams_on_strip),
            )
            .add_systems(OnEnter(AppState::GameOver), (singularity::clear_wells, aurora::clear_beams))
            .add_systems(OnEnter(AppState::Victory), (singularity::clear_wells, aurora::clear_beams))
            .add_systems(OnEnter(AppState::Menu), (singularity::clear_wells, aurora::clear_beams))
            .add_systems(
                FixedUpdate,
                (singularity::run_wells.in_set(GameSet::Collision), aurora::track_beam.in_set(GameSet::Movement)),
            )
            .add_systems(
                FixedUpdate,
                (ricochet::fire, arc::fire, bloom::fire, singularity::fire, aurora::fire)
                    .after(super::player_fire)
                    .in_set(GameSet::Spawn),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::weapons::{FIRE_INTERVAL, WeaponLevel};

    #[test]
    fn modules_keep_their_slots_under_new_names() {
        assert_eq!(ModuleId::ALL.map(ModuleId::id), [2, 3, 4, 5, 6]);
        assert_eq!(ModuleId::ALL.map(ModuleId::name), ["RICOCHET", "ARC", "BLOOM", "SINGULARITY", "AURORA"]);
        assert_eq!(WeaponLevel::new(6).loadouts()[9], "SINGULARITY + AURORA");
        assert_eq!(WeaponLevel::new(1).loadout_name(), "PULSE");
        assert_eq!(WeaponLevel::new(2).loadout_name(), "RICOCHET");
    }

    #[test]
    fn cadence_alternates_modules_with_the_same_rhythm() {
        let on = |m, slot| (0..6).map(|v| fires_on(m, v, slot)).collect::<Vec<_>>();
        assert_eq!(on(ModuleId::Ricochet, 0), [true, false, true, false, true, false]);
        assert_eq!(on(ModuleId::Arc, 1), [false, true, false, true, false, true]);
        assert_eq!(on(ModuleId::Bloom, 0), [true, false, false, true, false, false]);
    }

    #[test]
    fn heavy_modules_still_slow_the_guns() {
        let mut level = WeaponLevel::new(6);
        level.select(9);
        assert!((level.fire_interval() - (FIRE_INTERVAL + 0.032)).abs() < 1e-6);
    }
}

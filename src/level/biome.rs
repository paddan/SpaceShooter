//! Which world the ground belongs to at each level x.
//!
//! The biome is spatial, not timed: a level handoff pushes a boundary a little
//! ahead of the camera, and everything built from then on (terrain chunks,
//! scenery, dust) asks [`BiomeMap::savanna_amount`] at its own x. Ground that
//! is already on screen never changes colour while the player watches.

use bevy::prelude::*;
use serde::Deserialize;

/// Length over which one biome blends into the next.
pub const BIOME_BLEND_LEN: f32 = 96.0;

/// The landscapes a level can be set in.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Biome {
    #[default]
    Desert,
    Savanna,
    Suburbs,
    City,
    Maze,
    Ocean,
    Abyss,
    Caldera,
    Orbit,
    Moon,
}

impl Biome {
    pub fn is_veyra(self) -> bool {
        matches!(self, Self::Suburbs | Self::City | Self::Maze)
    }

    /// Whether the whole picture changes the moment the level begins, instead
    /// of the new ground scrolling into view.
    pub fn takes_over(self) -> bool {
        matches!(self, Self::Ocean | Self::Abyss | Self::Caldera | Self::Orbit | Self::Moon)
    }
}

/// Biome boundaries along the scroll track, ordered by x.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct BiomeMap {
    boundaries: Vec<(f32, Biome)>,
}

impl BiomeMap {
    /// The desert everywhere, for code that runs without a map.
    pub fn empty() -> &'static BiomeMap {
        static EMPTY: BiomeMap = BiomeMap { boundaries: Vec::new() };
        &EMPTY
    }

    /// From `start_x` on, the ground blends into `biome`.
    pub fn push(&mut self, start_x: f32, biome: Biome) {
        self.boundaries.push((start_x, biome));
        self.boundaries.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    /// How much of the savanna shows at level x, 0..1.
    pub fn savanna_amount(&self, x: f32) -> f32 {
        self.amount(x, Biome::Savanna)
    }

    pub fn paving_amount(&self, x: f32) -> f32 {
        self.amount(x, Biome::Suburbs) + self.amount(x, Biome::City) + self.amount(x, Biome::Maze)
    }

    pub fn amount(&self, x: f32, wanted: Biome) -> f32 {
        let mut amount = if wanted == Biome::Desert { 1.0 } else { 0.0 };
        for &(start, biome) in &self.boundaries {
            if x <= start {
                break;
            }
            let target = if biome == wanted { 1.0 } else { 0.0 };
            let t = ((x - start) / BIOME_BLEND_LEN).clamp(0.0, 1.0);
            let blend = t * t * (3.0 - 2.0 * t);
            amount += (target - amount) * blend;
        }
        amount
    }

    /// Whether any boundary has been pushed.
    pub fn is_empty(&self) -> bool {
        self.boundaries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn savanna_amount_blends_after_boundary() {
        let mut m = BiomeMap::default();
        m.push(1000.0, Biome::Savanna);
        assert_eq!(m.savanna_amount(999.0), 0.0);
        assert!((m.savanna_amount(1000.0 + BIOME_BLEND_LEN / 2.0) - 0.5).abs() < 1e-4);
        assert_eq!(m.savanna_amount(1000.0 + BIOME_BLEND_LEN), 1.0);
        assert_eq!(m.savanna_amount(9000.0), 1.0);
        assert_eq!(BiomeMap::default().savanna_amount(5000.0), 0.0);
    }

    #[test]
    fn biome_defaults_to_desert() {
        assert_eq!(Biome::default(), Biome::Desert);
    }
}

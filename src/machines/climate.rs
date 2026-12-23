//! The air and light of each level on the machine planet: one place for every
//! colour that is not painted on something.

use bevy::prelude::*;

use crate::level::biome::Biome;

/// Colours are linear unless they say otherwise. What stands in `w` belongs
/// to the same subject.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub struct Climate {
    /// The sky at the horizon. w: how clear the ring around the planet is.
    pub low: Vec4,
    /// Halfway up. w: how clear the gas giant is.
    pub mid: Vec4,
    /// Overhead. w: stars.
    pub top: Vec4,
    /// Glow around the sun. w: strata of cloud.
    pub glow: Vec4,
    /// The air in front of the landscape. w: how fast it thickens.
    pub air: Vec4,
    /// sRGB. Sunlight. w: how much of the section's own colour it replaces.
    pub sun: Vec4,
    /// sRGB. Fog over the ground. w: as for the sun.
    pub fog: Vec4,
    /// sRGB. Light in the shadows.
    pub ambient: Vec4,
    /// The light that outlines whatever fights in the play plane. w: how
    /// brightly its faces are lit.
    pub rim: Vec4,
    /// Light from below, off lava, water or streets. w: how much of all this
    /// goes out when the sun has set.
    pub under: Vec4,
}

const BIOMES: [Biome; 10] = [
    Biome::Desert,
    Biome::Savanna,
    Biome::Suburbs,
    Biome::City,
    Biome::Maze,
    Biome::Ocean,
    Biome::Abyss,
    Biome::Caldera,
    Biome::Orbit,
    Biome::Moon,
];

impl Climate {
    pub fn of(biome: Biome) -> Self {
        let v = Vec4::new;
        // Poisoned dust under a pale sun.
        let desert = Self {
            low: v(0.330, 0.305, 0.245, 1.),
            mid: v(0.082, 0.140, 0.162, 1.),
            top: v(0.010, 0.019, 0.033, 0.),
            glow: v(0.62, 0.50, 0.36, 1.),
            air: v(0.112, 0.142, 0.154, 0.0125),
            sun: v(0.84, 0.87, 0.87, 1.),
            fog: v(0.38, 0.41, 0.41, 1.),
            ambient: v(0.52, 0.64, 0.72, 0.),
            rim: v(0.187, 0.286, 0.341, 0.5),
            under: v(0., 0., 0., 0.),
        };
        match biome {
            Biome::Desert => desert,
            // Spray that never settles, greener than any field below it.
            Biome::Savanna => Self {
                low: v(0.262, 0.302, 0.196, 0.9),
                mid: v(0.076, 0.138, 0.118, 0.7),
                top: v(0.009, 0.022, 0.026, 0.),
                glow: v(0.52, 0.55, 0.30, 0.8),
                air: v(0.104, 0.146, 0.118, 0.0118),
                sun: v(0.86, 0.90, 0.80, 1.),
                fog: v(0.36, 0.43, 0.35, 1.),
                ambient: v(0.54, 0.68, 0.62, 0.),
                under: v(0.004, 0.012, 0.004, 0.82),
                ..desert
            },
            // Night over streets nobody walks.
            Biome::Suburbs => Self {
                low: v(0.040, 0.062, 0.076, 0.75),
                mid: v(0.0125, 0.0230, 0.0335, 0.3),
                top: v(0.0020, 0.0042, 0.0092, 1.),
                glow: v(0., 0., 0., 0.55),
                air: v(0.0190, 0.0315, 0.0410, 0.0150),
                sun: v(0.62, 0.76, 0.90, 1.),
                fog: v(0.13, 0.17, 0.20, 1.),
                ambient: v(0.50, 0.66, 0.80, 0.),
                rim: v(0.34, 0.52, 0.66, 0.95),
                under: v(0.010, 0.022, 0.030, 0.),
            },
            // The same night, lit by what thinks in the towers.
            Biome::City => Self {
                low: v(0.018, 0.078, 0.092, 0.7),
                mid: v(0.0075, 0.0265, 0.0390, 0.2),
                top: v(0.0014, 0.0040, 0.0092, 0.8),
                glow: v(0., 0., 0., 0.7),
                air: v(0.0100, 0.0385, 0.0480, 0.0150),
                sun: v(0.58, 0.78, 0.92, 1.),
                fog: v(0.08, 0.17, 0.20, 1.),
                ambient: v(0.46, 0.68, 0.82, 0.),
                rim: v(0.30, 0.55, 0.68, 0.95),
                under: v(0.006, 0.040, 0.052, 0.),
            },
            Biome::Maze => Self {
                air: v(0.0050, 0.0170, 0.0220, 0.020),
                rim: v(0.32, 0.50, 0.60, 1.05),
                ..Self::of(Biome::City)
            },
            // Lead: the sea and everything above it.
            Biome::Ocean => Self {
                low: v(0.205, 0.232, 0.232, 0.),
                mid: v(0.066, 0.088, 0.098, 0.),
                top: v(0.017, 0.026, 0.034, 0.),
                glow: v(0.20, 0.17, 0.13, 1.),
                air: v(0.098, 0.128, 0.136, 0.0170),
                sun: v(0.80, 0.86, 0.88, 0.8),
                fog: v(0.33, 0.38, 0.39, 1.),
                ambient: v(0.52, 0.66, 0.72, 0.),
                rim: v(0.24, 0.34, 0.39, 0.6),
                under: v(0.012, 0.026, 0.030, 0.6),
            },
            Biome::Abyss => Self {
                air: v(0.0045, 0.0360, 0.0460, 0.0300),
                sun: v(0.62, 0.90, 0.92, 0.6),
                fog: v(0.03, 0.14, 0.17, 0.8),
                ambient: v(0.40, 0.72, 0.80, 0.),
                rim: v(0.16, 0.48, 0.54, 0.75),
                under: v(0.002, 0.020, 0.024, 0.45),
                ..Self::of(Biome::Ocean)
            },
            // Smoke with steel burning under it.
            Biome::Caldera => Self {
                air: v(0.0560, 0.0215, 0.0130, 0.0160),
                sun: v(0.95, 0.62, 0.42, 0.7),
                fog: v(0.20, 0.10, 0.07, 1.),
                ambient: v(0.72, 0.58, 0.54, 0.),
                rim: v(0.36, 0.34, 0.36, 0.55),
                under: v(0.95, 0.235, 0.040, 0.),
                ..Self::of(Biome::Suburbs)
            },
            Biome::Orbit => Self {
                air: v(0.060, 0.082, 0.120, 0.0040),
                sun: v(0.80, 0.78, 0.76, 0.4),
                fog: v(0.10, 0.13, 0.20, 0.4),
                ambient: v(0.36, 0.44, 0.56, 0.),
                rim: v(0.42, 0.52, 0.66, 0.9),
                under: v(0.020, 0.036, 0.062, 0.),
                ..Self::of(Biome::Suburbs)
            },
            Biome::Moon => Self {
                air: v(0.003, 0.004, 0.010, 0.0010),
                sun: v(1., 0.98, 0.95, 0.4),
                fog: v(0.02, 0.02, 0.05, 0.),
                ambient: v(0.58, 0.68, 0.84, 0.),
                rim: v(0.50, 0.60, 0.74, 1.0),
                under: v(0.010, 0.014, 0.024, 0.),
                ..Self::of(Biome::Suburbs)
            },
        }
    }

    /// What it is like where each biome shows by `amount`, with the sun at
    /// `elevation` degrees.
    pub fn at(amount: impl Fn(Biome) -> f32, elevation: f32) -> Self {
        let mut sum = Self::default();
        for biome in BIOMES {
            let amount = amount(biome);
            if amount > 0. {
                sum = sum.zip(Self::of(biome), |a, b| a + b * amount);
            }
        }
        // Night takes the colour out of the air and sharpens every edge.
        let night = (-elevation / 16.).clamp(0., 1.) * sum.under.w;
        let dim = Vec4::new(1. - 0.96 * night, 1. - 0.93 * night, 1. - 0.88 * night, 1.);
        for tone in [&mut sum.low, &mut sum.mid, &mut sum.top, &mut sum.glow, &mut sum.air] {
            *tone *= dim;
        }
        sum.top.w += night;
        sum.rim *= 1. + night;
        sum
    }

    /// A step of `share` towards `goal`, all the way once it is close.
    pub fn towards(self, goal: Self, share: f32) -> Self {
        if (self.low - goal.low).length() + (self.air - goal.air).length() + (self.fog - goal.fog).length() < 1e-3 {
            return goal;
        }
        self.zip(goal, |a, b| a.lerp(b, share))
    }

    fn zip(self, o: Self, f: impl Fn(Vec4, Vec4) -> Vec4) -> Self {
        Self {
            low: f(self.low, o.low),
            mid: f(self.mid, o.mid),
            top: f(self.top, o.top),
            glow: f(self.glow, o.glow),
            air: f(self.air, o.air),
            sun: f(self.sun, o.sun),
            fog: f(self.fog, o.fog),
            ambient: f(self.ambient, o.ambient),
            rim: f(self.rim, o.rim),
            under: f(self.under, o.under),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::biome::BiomeMap;

    #[test]
    fn every_level_has_its_own_air() {
        for (i, a) in BIOMES.into_iter().enumerate() {
            assert!(Climate::of(a).air.min_element() > 0., "{a:?}");
            for b in &BIOMES[i + 1..] {
                assert_ne!(Climate::of(a).air, Climate::of(*b).air, "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn the_air_settles_on_its_goal() {
        let goal = Climate::of(Biome::Ocean);
        let mut air = Climate::of(Biome::Maze);
        for _ in 0..600 {
            air = air.towards(goal, 0.04);
        }
        assert_eq!(air, goal);
    }

    #[test]
    fn the_air_changes_gradually_between_levels() {
        let mut map = BiomeMap::default();
        map.push(1000., Biome::Savanna);
        assert_eq!(Climate::at(|biome| map.amount(900., biome), 20.), Climate::of(Biome::Desert));
        let after = Climate::at(|biome| map.amount(1300., biome), 20.);
        assert!((after.low - Climate::of(Biome::Savanna).low).length() < 1e-5);
        let mut last = Climate::at(|biome| map.amount(900., biome), 20.).low;
        for i in 0..400 {
            let low = Climate::at(|biome| map.amount(900. + i as f32, biome), 20.).low;
            assert!((low - last).length() < 0.05, "a jump at {}", 900 + i);
            last = low;
        }
    }

    #[test]
    fn night_falls_where_there_is_a_day() {
        let mut savanna = BiomeMap::default();
        savanna.push(0., Biome::Savanna);
        let (day, night) = (Climate::at(|biome| savanna.amount(500., biome), 30.), Climate::at(|biome| savanna.amount(500., biome), -16.));
        assert!(night.low.y < 0.3 * day.low.y && night.rim.y > day.rim.y);
        let mut city = BiomeMap::default();
        city.push(0., Biome::City);
        let dusk = |elevation| Climate::at(|biome| city.amount(500., biome), elevation);
        assert_eq!(dusk(-16.), dusk(5.));
    }
}

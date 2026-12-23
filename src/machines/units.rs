//! The AI's war machines. They are weapons, not robots: low faceted hulls in
//! matte composite, a hairline of red where they look, and blades for wings.
//!
//! Everything is in collider radii with the nose along −x, the way enemies
//! fly. The hitbox stays the collider; blades may reach past it.

mod abyss;
mod caldera;
mod city;
mod desert;
mod maze;
mod moon;
mod ocean;
mod orbit;
mod savanna;
mod suburbs;

use bevy::prelude::*;

use std::f32::consts::TAU;

use super::hull::{Hull, Tone, glow, paint};
use super::motion::Motion;

pub const BLACK: Tone = paint(0.022, 0.025, 0.031);
pub const SLATE: Tone = paint(0.050, 0.056, 0.068);
pub const STEEL: Tone = paint(0.125, 0.137, 0.158);
/// Red light is reserved for what can kill you.
pub const RED: Tone = glow(7.5, 0.42, 0.10);
pub const HOT: Tone = glow(5.6, 1.7, 0.42);

/// One rigid piece of a unit.
pub struct Part {
    pub hull: Hull,
    pub pivot: Vec3,
    pub motion: Motion,
}

pub struct Unit {
    pub parts: Vec<Part>,
    /// Ships with a nose and wings fly level like the player's. Round and odd
    /// ones dive and tumble as they please.
    pub level: bool,
}

impl Unit {
    pub fn new(build: impl FnOnce(&mut Hull)) -> Self {
        let mut unit = Self { parts: Vec::new(), level: true };
        unit.part([0.; 3], Motion::Still, build);
        unit
    }

    pub fn part(&mut self, pivot: impl Into<Vec3>, motion: Motion, build: impl FnOnce(&mut Hull)) {
        let mut hull = Hull::default();
        build(&mut hull);
        self.parts.push(Part { hull, pivot: pivot.into(), motion });
    }

    pub fn tumbling(mut self) -> Self {
        self.level = false;
        self
    }

    /// Exhaust from a nozzle at `at`, `width` across.
    pub fn burner(&mut self, at: impl Into<Vec3>, length: f32, width: f32) {
        self.part(at, Motion::Flame, |h| {
            h.prism(&[(0., width), (length * 0.3, width * 0.7), (length, 0.), (length * 0.3, -width * 0.7), (0., -width)], width * 0.5, 0., 0., HOT);
        });
    }
}

/// A faceted hull, `depth` to each side of the middle.
pub fn body(h: &mut Hull, outline: &[(f32, f32)], depth: f32, tone: Tone) {
    h.prism(outline, depth, depth * 0.5, depth * 0.75, tone);
}

/// A wing or blade: thin, with its edges ground sharp.
pub fn fin(h: &mut Hull, outline: &[(f32, f32)], tone: Tone) {
    h.prism(outline, 0.055, 0.03, 0.036, tone);
}

/// Runs `build` turned by `angle` radians around the flight direction, so a
/// wing leans towards the camera or away from it.
pub fn leaning(h: &mut Hull, angle: f32, build: impl FnOnce(&mut Hull)) {
    h.with(Transform::from_rotation(Quat::from_rotation_x(angle)), build);
}

/// Runs `build` `count` times around z.
pub fn around(h: &mut Hull, count: usize, build: impl Fn(&mut Hull, usize)) {
    for i in 0..count {
        h.with(Transform::from_rotation(Quat::from_rotation_z(i as f32 * TAU / count as f32)), |h| build(h, i));
    }
}

/// A road wheel that turns with the ground.
pub fn wheel(u: &mut Unit, at: [f32; 3], r: f32, rate: f32) {
    u.part(at, Motion::Spin(rate), |h| {
        h.tube([0., 0., -0.1], [0., 0., 0.12], r, r, 14, BLACK);
        h.ring(r * 0.63, r * 0.12, 0.03, 0., TAU, STEEL);
        h.plate([0., 0., 0.11], [r * 0.63, r * 0.12, 0.02], 0., STEEL);
    });
}

/// A line of light lying on a surface that faces the camera.
pub fn slit(h: &mut Hull, from: (f32, f32), to: (f32, f32), z: f32, width: f32, tone: Tone) {
    let (a, b) = (Vec2::from(from), Vec2::from(to));
    let at = Transform::from_translation(((a + b) * 0.5).extend(z)).with_rotation(Quat::from_rotation_z((b - a).to_angle()));
    h.with(at, |h| {
        h.plate(Vec3::ZERO, [a.distance(b) * 0.5, width, 0.02], 0., tone);
    });
}

/// A railgun along −x from the origin: two rails with the charge between.
pub fn railgun(h: &mut Hull, length: f32, gauge: f32) {
    for s in [-1., 1.] {
        h.prism(
            &[(0.1, s * gauge * 0.3), (-length, s * gauge * 0.42), (-length * 0.94, s * gauge), (0.1, s * gauge * 1.25)],
            gauge * 0.8,
            gauge * 0.14,
            gauge * 0.2,
            STEEL,
        );
    }
    h.plate([-length * 0.44, 0., 0.], [length * 0.46, gauge * 0.2, gauge * 0.3], 0., RED);
    h.plate([-length * 0.16, 0., 0.], [length * 0.13, gauge * 1.5, gauge * 1.1], gauge * 0.3, BLACK);
}

/// The machines of one level.
pub struct Force {
    pub names: &'static [&'static str],
    pub unit: fn(&str) -> Option<Unit>,
}

pub const FORCES: [Force; 10] = [
    Force { names: &desert::NAMES, unit: desert::unit },
    Force { names: &savanna::NAMES, unit: savanna::unit },
    Force { names: &suburbs::NAMES, unit: suburbs::unit },
    Force { names: &city::NAMES, unit: city::unit },
    Force { names: &maze::NAMES, unit: maze::unit },
    Force { names: &ocean::NAMES, unit: ocean::unit },
    Force { names: &abyss::NAMES, unit: abyss::unit },
    Force { names: &caldera::NAMES, unit: caldera::unit },
    Force { names: &orbit::NAMES, unit: orbit::unit },
    Force { names: &moon::NAMES, unit: moon::unit },
];

/// Every model name with a machine version.
pub fn names() -> impl Iterator<Item = &'static str> {
    FORCES.iter().flat_map(|force| force.names).copied()
}

pub fn unit(name: &str) -> Option<Unit> {
    FORCES.iter().find_map(|force| (force.unit)(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::data::parse_level;

    #[test]
    fn every_enemy_has_a_unit() {
        let levels = crate::machines::LEVELS.map(|text| parse_level(text).unwrap());
        let models = || levels.iter().flat_map(|level| level.enemies.values()).map(|enemy| enemy.model.as_str());
        for model in models() {
            assert!(unit(model).is_some(), "{model} has no machine");
        }
        for name in names() {
            assert!(name == "house_heart" || models().any(|model| model == name), "{name} is unused");
        }
    }

    #[test]
    fn units_stay_close_to_their_hitbox() {
        let mut wrong = Vec::new();
        for name in names() {
            let unit = unit(name).unwrap();
            let mut widest = 0f32;
            for part in &unit.parts {
                assert!(!part.hull.is_empty());
                // Exhaust is light, not something the player can collide with.
                if part.motion != Motion::Flame {
                    let reach = part.hull.reach_from(part.pivot);
                    if reach >= 1.85 {
                        wrong.push(format!("{name} reaches {reach}"));
                    }
                    widest = widest.max(reach);
                }
                // Units stay in front of the scenery and out of the camera.
                let (back, front) = part.hull.depth_range();
                if back <= -1.2 || front >= 1.2 {
                    wrong.push(format!("{name} is {back}..{front} deep"));
                }
            }
            // The machine fills the hitbox rather than hiding inside it.
            if widest <= 0.95 {
                wrong.push(format!("{name} is smaller than its hitbox"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn hulls_never_tip_on_their_own() {
        // Only blades, guns, wheels and exhaust move. What has wings flies
        // level like the player, and only round or odd shapes may tumble.
        for name in names() {
            let unit = unit(name).unwrap();
            assert_eq!(unit.parts[0].motion, Motion::Still, "{name}");
            let burns = unit.parts.iter().any(|part| part.motion == Motion::Flame);
            assert!(unit.level || !burns, "{name} has an engine to fly level with");
        }
    }

    #[test]
    fn ground_units_stand_on_the_ground() {
        for name in ["shard_nest", "ember_cyst"] {
            let unit = unit(name).unwrap();
            let low = unit.parts.iter().map(|p| p.pivot.y + p.hull.lowest()).fold(0f32, f32::min);
            assert!((low + 1.).abs() < 0.05, "{name} ends at {low}, the ground is at -1");
        }
    }
}

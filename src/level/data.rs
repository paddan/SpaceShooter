//! The level file format.
//!
//! A level is one RON document: timed sections, a timeline of events, the
//! preliminary terrain profile and the registry of enemy definitions the
//! timeline can spawn. [`parse_level`] is pure so tests can parse an embedded
//! document; [`load_level`] adds the disk read used by the plugin and F5.

use std::collections::HashMap;
use std::path::Path;

use bevy::prelude::*;
use serde::Deserialize;

use crate::boss::sandworm::BossDef;
use crate::enemies::EnemyDef;
use crate::mechanics::powerups::PowerupKind;

/// A complete level, loaded once and kept as a resource.
#[derive(Deserialize, Resource, Clone, Debug)]
pub struct LevelData {
    /// Display name, logged on load.
    pub name: String,
    /// World units the camera scrolls per second. Level x is
    /// `distance + screen_x`.
    pub scroll_speed: f32,
    /// Timed atmosphere sections, ordered by `start`.
    pub sections: Vec<SectionDef>,
    /// The level timeline, ordered by `t` (not required, but conventional).
    pub events: Vec<LevelEvent>,
    /// Preliminary terrain consumed by Task 6.
    pub terrain: TerrainDef,
    /// Enemy definitions keyed by the ids the timeline references.
    pub enemies: HashMap<String, EnemyDef>,
    #[serde(default)]
    pub boss: Option<BossDef>,
    /// The savanna's boss; spawned by the `Boss` event instead of `boss`.
    #[serde(default)]
    pub herd_leader: Option<crate::boss::herd_leader::HerdLeaderDef>,
    /// Id of the level that follows this one (`assets/levels/<id>.ron`).
    #[serde(default)]
    pub next: Option<String>,
    /// The landscape the level is set in.
    #[serde(default)]
    pub biome: super::biome::Biome,
    /// Ramps the scroll speed up from the previous level's pace.
    #[serde(default)]
    pub speed_ramp: Option<SpeedRamp>,
}

/// A linear scroll-speed ramp from `from` to the level's `scroll_speed`
/// over the first `secs` seconds of the level.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct SpeedRamp {
    pub from: f32,
    pub secs: f32,
}

/// One timed atmosphere section (sun, fog, sandstorm).
#[derive(Deserialize, Clone, Debug)]
pub struct SectionDef {
    pub name: String,
    /// Level time in seconds at which the section begins.
    pub start: f32,
    pub sun_elevation_deg: f32,
    pub sun_color: [f32; 3],
    pub fog_density: f32,
    pub sandstorm: bool,
    /// Fog colour (sRGB); the desert's warm haze when omitted.
    #[serde(default)]
    pub fog_color: Option<[f32; 3]>,
    /// How the camera frames this section; side-on when omitted.
    #[serde(default)]
    pub camera: Option<crate::render::scene::Framing>,
}

/// One thing that happens at level time `t`.
#[derive(Deserialize, Clone, Debug)]
pub struct LevelEvent {
    pub t: f32,
    pub kind: EventKind,
}

/// The kinds of timeline events.
#[derive(Deserialize, Clone, Debug)]
pub enum EventKind {
    /// Spawn `count` enemies `interval` seconds apart, stepping by `spacing`.
    Spawn {
        enemy: String,
        at: Vec2,
        count: u32,
        spacing: Vec2,
        interval: f32,
    },
    /// A telegraphed city defence. Count includes the formation leader.
    Defence { attack: crate::veyra::Attack, count: u32, height: f32 },
    /// Boss encounter trigger (Task 14).
    Boss,
    /// Drop a powerup (Task 10).
    Powerup { kind: PowerupKind, at: Vec2 },
    /// The level is complete: the campaign moves on to `next` or to Victory.
    End,
    /// An upgrade gate: three perk badges to choose from.
    PerkGate,
    /// Reframes the camera: pitch (look down), yaw (look along the flight)
    /// and zoom (above 1 pulls back), eased over `secs`.
    Camera { pitch_deg: f32, yaw_deg: f32, zoom: f32, secs: f32 },
    /// A flock: an optional `leader` at `at` and `count` members at
    /// [`formation_offset`](crate::flock::formation_offset) slots behind it,
    /// spawned `interval` seconds apart. The whole flock is one swarm wave.
    Flock {
        #[serde(default)]
        leader: Option<String>,
        member: String,
        at: Vec2,
        count: u32,
        formation: Formation,
        spacing: Vec2,
        #[serde(default)]
        interval: f32,
    },
}

/// How a flock's members are arranged around its anchor.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formation {
    /// Members follow one another, each `spacing` further on.
    Line,
    /// Members trail the leader in two diagonal ranks.
    Vee,
    /// Members bunch round the leader in a disc.
    Cluster,
}

/// Preliminary terrain profile in level coordinates.
///
/// Task 6 consumes these and replaces the placeholder collision with a real
/// profile. Both fields are optional so a level without terrain still parses.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct TerrainDef {
    /// Ground height samples `(x, y)`.
    #[serde(default)]
    pub ground: Vec<(f32, f32)>,
    /// Overhead rock spans; the free gap below each span must stay passable.
    #[serde(default)]
    pub ceiling: Vec<CeilingSpan>,
}

/// One overhead rock span, sampled as `(x, y)` points.
#[derive(Deserialize, Clone, Debug)]
pub struct CeilingSpan {
    pub points: Vec<(f32, f32)>,
}

/// Why a level could not be loaded.
#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    Parse(ron::error::SpannedError),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Io(err) => write!(f, "could not read level file: {err}"),
            LoadError::Parse(err) => write!(f, "could not parse level file: {err}"),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<std::io::Error> for LoadError {
    fn from(err: std::io::Error) -> Self {
        LoadError::Io(err)
    }
}

impl From<ron::error::SpannedError> for LoadError {
    fn from(err: ron::error::SpannedError) -> Self {
        LoadError::Parse(err)
    }
}

/// Parses a level document. Pure, so it can be tested without disk access.
pub fn parse_level(text: &str) -> Result<LevelData, ron::error::SpannedError> {
    ron::from_str(text)
}

/// Reads and parses a level from disk.
///
/// Loading is synchronous on purpose: there is exactly one level file and it
/// is read once at startup (and on F5), so a dedicated async asset loader
/// would add more machinery than it saves. This keeps loading testable.
pub fn load_level(path: impl AsRef<Path>) -> Result<LevelData, LoadError> {
    let text = std::fs::read_to_string(path)?;
    Ok(parse_level(&text)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::timeline::section_at;

    const DESERT: &str = include_str!("../../assets/levels/desert.ron");

    #[test]
    fn level_parses_next_ramp_and_end() {
        let data = parse_level(
            r#"(name: "S", scroll_speed: 5.4, next: Some("x"),
                speed_ramp: Some((from: 4.0, secs: 8.0)), sections: [],
                events: [(t: 60.0, kind: End)], terrain: (), enemies: {})"#,
        )
        .expect("level with next, ramp and End parses");
        assert_eq!(data.next.as_deref(), Some("x"));
        let ramp = data.speed_ramp.expect("ramp");
        assert_eq!((ramp.from, ramp.secs), (4.0, 8.0));
        assert!(matches!(data.events[0].kind, EventKind::End));
    }

    #[test]
    fn desert_ron_parses() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        assert_eq!(data.name, "Desert");
        assert_eq!(data.scroll_speed, 4.0);
        assert_eq!(data.sections.len(), 5);
        assert!(
            data.enemies.values().any(|enemy| enemy.captive.is_some()),
            "at least one enemy must carry a captive wingman"
        );
    }

    #[test]
    fn both_levels_have_upgrade_gates_cameras_and_valid_broods() {
        const SAVANNA: &str = include_str!("../../assets/levels/savanna.ron");
        for text in [DESERT, SAVANNA] {
            let data = parse_level(text).expect("level parses");
            let gates = data.events.iter().filter(|e| matches!(e.kind, EventKind::PerkGate)).count();
            assert!(gates >= 3, "{} has only {gates} upgrade gates", data.name);
            assert!(
                data.sections.iter().all(|section| section.camera.is_some()),
                "every {} section frames the camera",
                data.name
            );
            for (id, def) in &data.enemies {
                if let Some(split) = &def.split {
                    assert!(data.enemies.contains_key(&split.enemy), "{id} splits into unknown {}", split.enemy);
                }
            }
            for event in &data.events {
                if let EventKind::Spawn { enemy, .. } = &event.kind {
                    assert!(data.enemies.contains_key(enemy), "{} t={} unknown {enemy}", data.name, event.t);
                }
            }
            let tactics = data.enemies.values().filter(|def| def.dash.is_some() || def.split.is_some()).count();
            assert!(tactics >= 2, "{} uses the new enemy tactics", data.name);
        }
    }

    #[test]
    fn desert_events_reference_known_enemies() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        for event in &data.events {
            if let EventKind::Spawn { enemy, .. } = &event.kind {
                assert!(
                    data.enemies.contains_key(enemy),
                    "event at t={} references unknown enemy '{enemy}'",
                    event.t
                );
            }
        }
    }

    #[test]
    fn every_desert_swarm_has_a_reward() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        for event in &data.events {
            let EventKind::Spawn { enemy, .. } = &event.kind else {
                continue;
            };
            let def = data.enemies.get(enemy).unwrap_or_else(|| {
                panic!("spawn event at t={} references unknown '{enemy}'", event.t)
            });
            assert!(
                def.drop.is_some(),
                "clearing the '{enemy}' swarm at t={} would give no powerup",
                event.t
            );
        }
    }

    #[test]
    fn desert_terrain_has_ground_and_ceiling() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        assert!(!data.terrain.ground.is_empty(), "ground profile is empty");
        assert!(
            !data.terrain.ceiling.is_empty(),
            "expected at least one ravine ceiling span"
        );
    }

    #[test]
    fn desert_spawns_enough_enemies() {
        let data = parse_level(DESERT).expect("desert.ron should parse");

        let waves = data
            .events
            .iter()
            .filter(|event| matches!(event.kind, EventKind::Spawn { .. }))
            .count();
        assert!(
            waves >= 40,
            "desert has only {waves} spawn waves, expected at least 40"
        );

        let total: u32 = data
            .events
            .iter()
            .filter_map(|event| match &event.kind {
                EventKind::Spawn { count, .. } => Some(*count),
                _ => None,
            })
            .sum();
        assert!(
            total >= 250,
            "desert spawns only {total} enemies in total, expected at least 250"
        );
    }

    #[test]
    fn desert_difficulty_increases_by_section() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        let mut totals = vec![0u32; data.sections.len()];
        for event in &data.events {
            if let EventKind::Spawn { count, .. } = &event.kind {
                totals[section_at(&data.sections, event.t)] += *count;
            }
        }

        for pair in totals[..4].windows(2) {
            assert!(
                pair[0] < pair[1],
                "expected each section to be harder than the last, got {totals:?}"
            );
        }
    }

    #[test]
    fn exactly_two_captive_spawns_in_desert() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        let total: u32 = data
            .events
            .iter()
            .filter_map(|event| match &event.kind {
                EventKind::Spawn { enemy, count, .. } => data
                    .enemies
                    .get(enemy)
                    .filter(|def| def.captive.is_some())
                    .map(|_| *count),
                _ => None,
            })
            .sum();
        assert_eq!(total, 2, "the desert must spawn exactly two captives");
    }
}

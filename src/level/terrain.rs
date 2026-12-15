//! The sampled terrain profile: spline heights, collision and safe spawns.
//!
//! [`TerrainProfile`] is built from [`TerrainDef`] whenever a level is loaded
//! (or reloaded with F5). Both `ground_y` and `ceiling_y` evaluate a
//! centripetal Catmull-Rom spline (alpha 0.5) through the sampled points, so
//! the same curve drives collision now and the terrain mesh in Task 12.
//!
//! Terrain systems only run while a [`TerrainProfile`] resource exists, which
//! keeps the gameplay unit tests (built from [`crate::GamePlugin`] alone)
//! terrain-free.

use bevy::prelude::*;

use super::data::{CeilingSpan, TerrainDef};
use super::timeline::LevelClock;
use crate::combat::PlayerHit;
use crate::core::{GameSet, PLAY_HALF_H, PlanePos};
use crate::player::Player;

/// How far inside the playfield a safe spawn or a clamped height stays.
pub const SPAWN_MARGIN: f32 = 0.5;

/// Radius the ship uses against terrain.
///
/// Larger than the 0.15 bullet hitbox: the ship model is about two units long,
/// and a crash should happen when the hull visibly touches rock or sand, not
/// once the wings are already buried in it.
pub const TERRAIN_CRASH_RADIUS: f32 = 0.5;

/// Minimum knot distance, so duplicate samples cannot divide by zero.
const MIN_KNOT: f32 = 1e-4;

/// Asks the terrain mesh to rebuild every chunk from level x `from_x` on.
///
/// A freshly loaded profile rebuilds everything ([`TerrainRebuild::ALL`]). A
/// level handoff rebuilds only chunks far enough ahead to be off screen, so
/// the next level's ground and biome appear soon without anything visible
/// changing.
#[derive(Message, Debug, Clone, Copy)]
pub struct TerrainRebuild {
    pub from_x: f32,
}

impl TerrainRebuild {
    /// Rebuild every chunk.
    pub const ALL: TerrainRebuild = TerrainRebuild { from_x: f32::NEG_INFINITY };
}

/// A level's terrain, sampled and ready for collision and spawn queries.
#[derive(Resource, Clone, Debug, Default)]
pub struct TerrainProfile {
    pub(crate) maze_origin: Option<f32>,
    pub(crate) maze_exit: Option<f32>,
    pub(crate) ocean_origin: Option<f32>,
    pub(crate) dive: f32,
    /// Ground samples `(x, y)`, ordered by x. May be empty.
    ground: Vec<(f32, f32)>,
    /// Ground of following levels, each a spline that takes over from its
    /// first sample's x. Kept apart so splicing a level on never bends the
    /// spline the player has already flown over.
    later_ground: Vec<Vec<(f32, f32)>>,
    /// Overhead spans, each ordered by x. May be empty.
    ceilings: Vec<Vec<(f32, f32)>>,
}

impl TerrainProfile {
    /// Level-coordinate extents of the overhead rock spans.
    pub(crate) fn ceiling_ranges(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        self.ceilings.iter().filter_map(|points| {
            Some((points.first()?.0, points.last()?.0))
        })
    }

    /// Splices a following level's terrain onto this profile at `origin`.
    ///
    /// From `origin` on, the ground follows `def`, shifted
    /// right by `origin` and vertically so its first ground sample meets this
    /// profile's height at `origin`. Old ceilings that start at or past
    /// `origin` are dropped; the new ones move by the same offset. An
    /// empty ground definition leaves the profile untouched.
    pub fn append(&mut self, def: &TerrainDef, origin: f32) {
        let Some(&(_, first_y)) = def.ground.first() else {
            return;
        };
        let join_y = self.ground_y(origin);
        let dy = join_y - first_y;
        let shift = |&(x, y): &(f32, f32)| (x + origin, y + dy);
        self.later_ground
            .retain(|points| points.first().is_some_and(|&(x, _)| x < origin));
        self.later_ground.push(def.ground.iter().map(shift).collect());
        // Roofs the old level had not reached yet belong to its future.
        self.ceilings
            .retain(|points| points.first().is_some_and(|&(x, _)| x < origin));
        self.ceilings.extend(
            def.ceiling
                .iter()
                .map(|span| span.points.iter().map(shift).collect()),
        );
    }

    pub(crate) fn from_level(data: &super::data::LevelData) -> Self {
        let mut profile = Self::from_def(&data.terrain);
        profile.ocean_origin = (data.biome == super::biome::Biome::Ocean).then_some(0.);
        profile.maze_origin = (data.biome == super::biome::Biome::Maze).then_some(0.);
        profile
    }

    pub(crate) fn corridor(&self, x: f32) -> Option<crate::veyra::maze::Passage> {
        let local = x - self.maze_origin?;
        if self.maze_exit.is_some_and(|end| x > end) {
            return None;
        }
        (local >= crate::veyra::maze::ENTRANCE).then(|| crate::veyra::maze::passage(local))
    }

    /// Builds a profile from the level's terrain definition.
    pub fn from_def(def: &TerrainDef) -> Self {
        Self {
            maze_origin: None,
            maze_exit: None,
            ocean_origin: None,
            dive: 0.,
            ground: def.ground.clone(),
            later_ground: Vec::new(),
            ceilings: def
                .ceiling
                .iter()
                .map(|CeilingSpan { points }| points.clone())
                .collect(),
        }
    }

    /// Ground height at level x.
    ///
    /// Outside the sampled range the nearest end sample is used. A profile
    /// without ground reports the bottom of the playfield, i.e. no ground.
    pub fn ground_y(&self, x: f32) -> f32 {
        if let Some(origin) = self.ocean_origin {
            // Fixed wave fronts scroll through the play plane. Linear interpolation
            // between mesh columns keeps the exact same crest under the collider.
            let height = |world: f32| {
                let d = world - origin;
                let swell = (d * 0.43).sin() + 0.46 * (d * 0.93).sin();
                let breaker = (d * 0.166).cos().max(0.).powi(8);
                -5.5 + ((d - 16.) / 14.).clamp(0., 1.) * (0.44 + 0.85 * swell + 2.35 * breaker)
            };
            let lo = x.floor();
            return height(lo).lerp(height(lo + 1.), x - lo);
        }
        let piece = self
            .later_ground
            .iter()
            .rev()
            .find(|points| points.first().is_some_and(|&(start, _)| start <= x))
            .unwrap_or(&self.ground);
        spline_y(piece, x).unwrap_or(-PLAY_HALF_H)
    }

    /// Ceiling height at level x, or `None` outside every overhead span.
    ///
    /// With overlapping spans the lowest ceiling wins, which is the one that
    /// actually limits the free space.
    pub fn ceiling_y(&self, x: f32) -> Option<f32> {
        self.ceilings
            .iter()
            .filter_map(|points| {
                let (first, last) = (points.first()?, points.last()?);
                if x < first.0 || x > last.0 {
                    return None;
                }
                spline_y(points, x)
            })
            .reduce(f32::min)
    }

    /// The free band at level x as collision sees it: floor, roof (if any)
    /// and an island (bottom, top) in the middle of a maze tunnel.
    pub fn band(&self, x: f32) -> (f32, Option<f32>, Option<(f32, f32)>) {
        match self.corridor(x) {
            Some(path) => (path.floor, Some(path.roof), path.island),
            None => (self.ground_y(x), self.ceiling_y(x), None),
        }
    }

    /// Whether a circle at `(x, y)` with radius `r` touches ground or ceiling.
    pub fn collides(&self, x: f32, y: f32, r: f32) -> bool {
        if let Some(path) = self.corridor(x) {
            return path.hits(y, r);
        }
        if y - r <= self.ground_y(x) {
            return true;
        }
        self.ceiling_y(x).is_some_and(|ceiling| y + r >= ceiling)
    }

    /// A safe y for spawning at level x: the middle of the free gap, clamped
    /// inside the playfield.
    pub fn safe_spawn_y(&self, x: f32) -> f32 {
        if let Some(path) = self.corridor(x) {
            return path.safe_y();
        }
        let ground = self.ground_y(x);
        let ceiling = self.ceiling_y(x).unwrap_or(PLAY_HALF_H);
        let mid = 0.5 * (ground + ceiling);
        let limit = PLAY_HALF_H - SPAWN_MARGIN;
        mid.clamp(-limit, limit)
    }
}

/// Centripetal Catmull-Rom (alpha 0.5) through `points`, evaluated at x.
///
/// Returns `None` for an empty sample list. Outside the sampled x range the
/// nearest end sample is returned.
fn spline_y(points: &[(f32, f32)], x: f32) -> Option<f32> {
    let (first, last) = (points.first()?, points.last()?);
    if x <= first.0 {
        return Some(first.1);
    }
    if x >= last.0 {
        return Some(last.1);
    }

    // Segment i -> i+1 with points[i].x <= x < points[i+1].x.
    let mut i = 0;
    while i + 1 < points.len() - 1 && points[i + 1].0 <= x {
        i += 1;
    }

    let p0 = Vec2::from(points[i.saturating_sub(1)]);
    let p1 = Vec2::from(points[i]);
    let p2 = Vec2::from(points[i + 1]);
    let p3 = Vec2::from(points[(i + 2).min(points.len() - 1)]);

    // Barry-Goldman evaluation with centripetal knots.
    let t0 = 0.0;
    let t1 = t0 + knot_gap(p0, p1);
    let t2 = t1 + knot_gap(p1, p2);
    let t3 = t2 + knot_gap(p2, p3);

    let u = (x - p1.x) / (p2.x - p1.x);
    let t = t1 + u * (t2 - t1);

    let a1 = (p0 * (t1 - t) + p1 * (t - t0)) / (t1 - t0);
    let a2 = (p1 * (t2 - t) + p2 * (t - t1)) / (t2 - t1);
    let a3 = (p2 * (t3 - t) + p3 * (t - t2)) / (t3 - t2);
    let b1 = (a1 * (t2 - t) + a2 * (t - t0)) / (t2 - t0);
    let b2 = (a2 * (t3 - t) + a3 * (t - t1)) / (t3 - t1);
    let c = (b1 * (t2 - t) + b2 * (t - t1)) / (t2 - t1);

    Some(c.y)
}

/// Centripetal knot spacing: distance^0.5, clamped away from zero.
fn knot_gap(a: Vec2, b: Vec2) -> f32 {
    a.distance(b).sqrt().max(MIN_KNOT)
}

/// Kills the player on terrain contact, even while invulnerable.
///
/// The player's level x is `distance + screen_x`; at most one [`PlayerHit`] is
/// sent per player per tick.
fn terrain_crash(
    terrain: Res<TerrainProfile>,
    clock: Res<LevelClock>,
    players: Query<&PlanePos, With<Player>>,
    mut hit: MessageWriter<PlayerHit>,
) {
    if terrain.dive > 0. { return; }
    for pos in &players {
        let level_x = clock.distance + pos.curr.x;
        if terrain.collides(level_x, pos.curr.y, TERRAIN_CRASH_RADIUS) {
            hit.write(PlayerHit { pos: pos.curr });
        }
    }
}

/// Terrain collision against the loaded profile.
///
/// Systems only run when a [`TerrainProfile`] exists, so tests without a level
/// are unaffected.
pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            terrain_crash
                .in_set(GameSet::Collision)
                // A level picked in the menu builds the profile before LevelPlugin's clock exists.
                .run_if(resource_exists::<TerrainProfile>)
                .run_if(resource_exists::<LevelClock>),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::Invulnerable;
    use crate::level::data::parse_level;
    use crate::state::AppState;
    use bevy::state::app::StatesPlugin;
    use bevy::time::Fixed;
    use std::time::Duration;

    const DESERT: &str = include_str!("../../assets/levels/desert.ron");
    const STEP: f32 = 1.0 / 120.0;

    fn def(ground: &[(f32, f32)], ceiling: &[&[(f32, f32)]]) -> TerrainDef {
        TerrainDef {
            ground: ground.to_vec(),
            ceiling: ceiling
                .iter()
                .map(|points| CeilingSpan {
                    points: points.to_vec(),
                })
                .collect(),
        }
    }

    #[test]
    fn append_is_continuous_at_origin() {
        let desert = def(&[(0.0, -5.0), (100.0, -4.0)], &[]);
        let mut p = TerrainProfile::from_def(&desert);
        p.append(&def(&[(0.0, -2.0), (300.0, -2.0), (400.0, -3.0)], &[]), 150.0);
        assert!((p.ground_y(150.0) - -4.0).abs() < 1e-4);
        assert!((p.ground_y(450.0) - -4.0).abs() < 1e-4, "{}", p.ground_y(450.0));
        assert!((p.ground_y(550.0) - -5.0).abs() < 1e-4, "{}", p.ground_y(550.0));
        let before = TerrainProfile::from_def(&desert);
        assert!((p.ground_y(50.0) - before.ground_y(50.0)).abs() < 1e-5);
    }

    #[test]
    fn append_shifts_ceilings_with_the_ground() {
        let mut p = TerrainProfile::from_def(&def(&[(0.0, -5.0)], &[]));
        p.append(&def(&[(0.0, -2.0)], &[&[(10.0, 4.0), (20.0, 4.0)]]), 100.0);
        assert_eq!(p.ceiling_ranges().collect::<Vec<_>>(), vec![(110.0, 120.0)]);
        assert!((p.ceiling_y(115.0).unwrap() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn append_drops_old_ceilings_past_origin() {
        let mut p = TerrainProfile::from_def(&def(
            &[(0.0, -5.0)],
            &[&[(10.0, 4.0), (40.0, 4.0)], &[(220.0, 4.0), (300.0, 4.0)]],
        ));
        p.append(&def(&[(0.0, -5.0)], &[]), 100.0);
        assert_eq!(p.ceiling_ranges().collect::<Vec<_>>(), vec![(10.0, 40.0)]);
        assert!(p.ceiling_y(250.0).is_none());
    }

    #[test]
    fn append_empty_def_is_noop() {
        let original = TerrainProfile::from_def(&def(&[(0.0, -5.0), (100.0, -4.0)], &[]));
        let mut p = original.clone();
        p.append(&TerrainDef::default(), 50.0);
        for x in [-10.0, 0.0, 50.0, 75.0, 200.0] {
            assert_eq!(p.ground_y(x), original.ground_y(x));
        }
    }

    #[test]
    fn spline_passes_through_points() {
        let profile = TerrainProfile::from_def(&def(&[(0., -7.), (10., -5.), (20., -7.)], &[]));
        assert!(
            (profile.ground_y(10.0) + 5.0).abs() < 1e-4,
            "{}",
            profile.ground_y(10.0)
        );
    }

    #[test]
    fn below_ground_collides() {
        let profile = TerrainProfile::from_def(&def(&[(0., -7.), (10., -5.), (20., -7.)], &[]));
        let g = profile.ground_y(5.0);
        assert!(
            profile.collides(5.0, g + 0.1, 0.15),
            "a circle overlapping the ground collides"
        );
        assert!(
            !profile.collides(5.0, g + 0.2, 0.15),
            "a circle clear of the ground does not collide"
        );
    }

    #[test]
    fn ceiling_only_in_span() {
        let span: &[(f32, f32)] = &[(50., 5.), (65., 4.), (80., 5.)];
        let profile = TerrainProfile::from_def(&def(&[(0., -6.), (100., -6.)], &[span]));
        assert_eq!(profile.ceiling_y(40.0), None);
        assert!(profile.ceiling_y(60.0).is_some());
        assert_eq!(profile.ceiling_y(90.0), None);
    }

    #[test]
    fn safe_spawn_no_ceiling() {
        let profile = TerrainProfile::from_def(&def(&[(0., -6.), (100., -6.)], &[]));
        let y = profile.safe_spawn_y(50.0);
        assert!(
            y.abs() <= PLAY_HALF_H,
            "safe y {y} must stay inside the playfield"
        );
        assert!(
            !profile.collides(50.0, y, 1.0),
            "a radius-1 circle at the safe y must be free"
        );
    }

    #[test]
    fn safe_spawn_inside_ravine() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        let profile = TerrainProfile::from_def(&data.terrain);

        let mut x = 55.0 * 4.0;
        while x <= 115.0 * 4.0 {
            let y = profile.safe_spawn_y(x);
            assert!(
                !profile.collides(x, y, 1.0),
                "safe spawn at x={x} (y={y}) collides"
            );
            x += 1.0;
        }
    }

    #[test]
    fn desert_slopes_fair() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        let profile = TerrainProfile::from_def(&data.terrain);

        let ground_end = data
            .terrain
            .ground
            .last()
            .map(|point| point.0)
            .unwrap_or(0.0);
        let mut x = data.terrain.ground.first().map_or(0.0, |point| point.0);
        while x < ground_end {
            let slope = (profile.ground_y(x + 0.5) - profile.ground_y(x)).abs() / 0.5;
            assert!(slope <= 1.0, "ground slope {slope} at x={x} is too steep");
            x += 0.5;
        }

        for span in &data.terrain.ceiling {
            let (Some(first), Some(last)) = (span.points.first(), span.points.last()) else {
                continue;
            };
            let mut x = first.0;
            while x <= last.0 {
                let ceiling = profile
                    .ceiling_y(x)
                    .unwrap_or_else(|| panic!("ceiling missing at x={x}"));
                let gap = ceiling - profile.ground_y(x);
                assert!(gap >= 6.0 - 1e-4, "free gap {gap} at x={x} is too low");
                x += 0.5;
            }
        }
    }

    #[test]
    fn crash_radius_matches_the_hull() {
        let profile = TerrainProfile::from_def(&def(&[(0., -5.), (100., -5.)], &[]));
        // The hull touches the sand before the 0.15 bullet hitbox would.
        assert!(profile.collides(50.0, -5.0 + 0.4, TERRAIN_CRASH_RADIUS));
        assert!(!profile.collides(50.0, -5.0 + 0.6, TERRAIN_CRASH_RADIUS));
    }

    #[test]
    fn crash_kills_even_when_invulnerable() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        // A flat ground through the playfield centre: the player spawns at
        // y = 0, so its hitbox sits inside the ground.
        app.insert_resource(TerrainProfile::from_def(&def(
            &[(-40., 0.), (40., 0.)],
            &[],
        )));
        app.insert_resource(LevelClock::default());
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();

        let player = {
            let mut players = app.world_mut().query_filtered::<Entity, With<Player>>();
            players
                .single(app.world())
                .expect("the player spawns on entering Playing")
        };
        app.world_mut()
            .entity_mut(player)
            .insert(Invulnerable { secs: 10.0 });

        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(STEP));
        app.world_mut().run_schedule(FixedUpdate);

        assert_eq!(
            app.world().resource::<Messages<PlayerHit>>().len(),
            1,
            "terrain contact must kill even an invulnerable player"
        );
    }
}

//! Sand kicked up under anything that flies low, and dust trails behind
//! ground vehicles.

use crate::level::biome::BiomeMap;
use bevy::prelude::*;

use crate::core::{Collider, FIXED_HZ, InPlane, PlanePos};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::render::vfx::{VfxAssets, spawn_burst};
use crate::state::AppState;

/// Sand starts to blow up under anything flying this close to the ground.
pub const GROUND_DUST_HEIGHT: f32 = 3.0;
/// Most sand bursts per second one entity can kick up.
const MAX_BURSTS_PER_SEC: f32 = 8.0;
/// Steady dust amount behind a ground vehicle.
const TRAIL_DUST: f32 = 0.7;
/// Speed (units per second) at which the speed bonus saturates.
const FULL_SPEED: f32 = 12.0;
/// Dust sits just behind the plane, like explosion smoke, so it never
/// covers ships or bullets.
pub const GROUND_DUST_DEPTH: f32 = -0.4;
/// Dust is only kicked up this far past the screen edge.
const OFF_SCREEN_MARGIN: f32 = 4.0;

/// Whether plane x is on screen, or close enough for its dust to drift in.
pub fn on_screen(x: f32) -> bool {
    x.abs() <= crate::core::PLAY_HALF_W + OFF_SCREEN_MARGIN
}

/// How long a single sand burst lives.
const BURST_SECS: f32 = 1.2;

/// How an entity stirs up the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DustMode {
    /// Flies; kicks up sand only when low.
    Hover,
    /// Drives on the ground; leaves a dust trail behind it.
    Trail,
}

/// Kicks up sand from the ground under (or behind) this entity.
#[derive(Component, Debug, Clone, Copy)]
pub struct KicksUpDust {
    pub mode: DustMode,
    /// Seconds until the next burst may spawn.
    cooldown: f32,
}

impl KicksUpDust {
    pub fn new(mode: DustMode) -> Self {
        Self { mode, cooldown: 0.0 }
    }
}

/// How much sand a flyer kicks up, 0..1: none at or above
/// [`GROUND_DUST_HEIGHT`] or below the ground, growing quadratically towards
/// the ground and a little with speed.
pub fn dust_amount(height_above_ground: f32, speed: f32) -> f32 {
    if !(0.0..GROUND_DUST_HEIGHT).contains(&height_above_ground) {
        return 0.0;
    }
    let near = 1.0 - height_above_ground / GROUND_DUST_HEIGHT;
    near * near * (0.6 + 0.4 * (speed / FULL_SPEED).min(1.0))
}

/// Dust left over ground that is `savanna` parts grass: none on full savanna.
pub fn over_biome(amount: f32, savanna: f32) -> f32 {
    amount * (1.0 - savanna)
}

/// Height of `y` above the ground at level x. Cave roofs do not count: the
/// sand comes from the floor.
pub fn height_above_ground(terrain: &TerrainProfile, level_x: f32, y: f32) -> f32 {
    y - terrain.ground_y(level_x)
}

/// Spawns sand bursts at the ground point under low flyers and behind
/// ground vehicles.
fn kick_up_dust(
    mut commands: Commands,
    time: Res<Time>,
    clock: Option<Res<LevelClock>>,
    terrain: Option<Res<TerrainProfile>>,
    vfx: Option<Res<VfxAssets>>,
    biome: Option<Res<BiomeMap>>,
    mut dusters: Query<(&mut KicksUpDust, &PlanePos, Option<&Collider>), With<InPlane>>,
) {
    let (Some(clock), Some(terrain), Some(vfx)) = (clock, terrain, vfx) else {
        return;
    };
    let dt = time.delta_secs();
    for (mut duster, pos, collider) in &mut dusters {
        duster.cooldown -= dt;
        let radius = collider.map_or(0.5, |collider| collider.radius);
        let (amount, x) = match duster.mode {
            DustMode::Hover => {
                let level_x = clock.distance + pos.curr.x;
                let height = height_above_ground(&terrain, level_x, pos.curr.y) - radius;
                let speed = (pos.curr - pos.prev).length() * FIXED_HZ as f32;
                (dust_amount(height, speed), pos.curr.x)
            }
            // Ground vehicles drive left, so their dust trails at +x.
            DustMode::Trail => (TRAIL_DUST, pos.curr.x + radius * 0.8),
        };
        let biome = biome.as_deref().unwrap_or(BiomeMap::empty());
        let amount = over_biome(amount, 1.0 - biome.amount(clock.distance + x, crate::level::biome::Biome::Desert));
        if amount <= 0.0 || duster.cooldown > 0.0 || !on_screen(x) {
            continue;
        }
        duster.cooldown = 1.0 / (MAX_BURSTS_PER_SEC * amount);
        let ground = terrain.ground_y(clock.distance + x);
        spawn_burst(
            &mut commands,
            &vfx.ground_dust,
            Vec2::new(x, ground),
            GROUND_DUST_DEPTH,
            BURST_SECS,
        );
    }
}

/// Wires up the ground dust.
pub struct GroundDustPlugin;

impl Plugin for GroundDustPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, kick_up_dust.run_if(in_state(AppState::Playing)));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_dust_over_savanna() {
        assert_eq!(over_biome(0.8, 1.0), 0.0);
        assert!((over_biome(0.8, 0.25) - 0.6).abs() < 1e-6);
        assert_eq!(over_biome(0.8, 0.0), 0.8);
    }

    use super::*;
    use crate::level::data::parse_level;
    use crate::level::terrain::TerrainProfile;

    const DESERT: &str = include_str!("../../assets/levels/desert.ron");

    #[test]
    fn dust_sits_behind_the_plane() {
        const { assert!(GROUND_DUST_DEPTH < 0.0) };
    }

    #[test]
    fn off_screen_dusters_are_skipped() {
        use crate::core::PLAY_HALF_W;
        assert!(on_screen(0.0));
        assert!(on_screen(PLAY_HALF_W));
        assert!(!on_screen(PLAY_HALF_W + 6.0));
        assert!(!on_screen(-PLAY_HALF_W - 6.0));
    }

    #[test]
    fn burst_rate_is_capped_low() {
        const { assert!(MAX_BURSTS_PER_SEC <= 8.0) };
    }

    #[test]
    fn no_dust_above_threshold() {
        assert_eq!(dust_amount(GROUND_DUST_HEIGHT, 10.0), 0.0);
        assert_eq!(dust_amount(5.0, 10.0), 0.0);
    }

    #[test]
    fn more_dust_closer_to_the_ground() {
        let low = dust_amount(0.5, 5.0);
        let high = dust_amount(2.0, 5.0);
        assert!(low > high && high > 0.0, "low {low}, high {high}");
    }

    #[test]
    fn faster_means_more_dust() {
        assert!(dust_amount(1.0, 12.0) > dust_amount(1.0, 0.0));
    }

    #[test]
    fn no_dust_below_ground() {
        assert_eq!(dust_amount(-0.5, 5.0), 0.0);
    }

    #[test]
    fn near_the_cave_roof_but_high_above_the_floor_gives_no_dust() {
        let level = parse_level(DESERT).expect("desert.ron should parse");
        let terrain = TerrainProfile::from_def(&level.terrain);
        let (start, end) = terrain.ceiling_ranges().next().expect("desert cave");
        let x = (start + end) / 2.0;
        let roof = terrain.ceiling_y(x).expect("roof over the cave");
        let height = height_above_ground(&terrain, x, roof - 0.5);
        assert!(height > GROUND_DUST_HEIGHT, "height under the roof {height}");
        assert_eq!(dust_amount(height, 10.0), 0.0);
    }

    #[test]
    fn despawned_flyer_leaves_no_state() {
        use crate::core::PlanePos;
        use crate::state::AppState;
        use bevy::state::app::StatesPlugin;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        let flyer = app
            .world_mut()
            .spawn((
                KicksUpDust::new(DustMode::Hover),
                PlanePos::new(Vec2::new(0.0, -8.5)),
                crate::core::InPlane,
            ))
            .id();
        app.update();
        app.world_mut().despawn(flyer);
        app.update();
        app.update();
    }
}

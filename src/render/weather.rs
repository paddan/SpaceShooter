//! Storm strength and wind gusts shared by the sky, the fog and the dust.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::scene::{SceneLighting, advance_scene_lighting};
use crate::state::AppState;

/// Weakest and strongest gust multiplier.
pub const GUST_MIN: f32 = 0.6;
pub const GUST_MAX: f32 = 1.0;
/// How much a full gust thickens the storm fog, relative to the section's
/// density.
const GUST_FOG_BOOST: f32 = 0.6;

/// Gust strength at time `t`, smooth and deterministic, in
/// [`GUST_MIN`]..=[`GUST_MAX`]. Three sine waves with unrelated periods keep
/// the pattern from visibly repeating.
pub fn gust(t: f32) -> f32 {
    let wave = 0.5 * (TAU * t / 3.7).sin()
        + 0.3 * (TAU * t / 6.1 + 1.3).sin()
        + 0.2 * (TAU * t / 11.3 + 2.1).sin();
    let mid = (GUST_MIN + GUST_MAX) * 0.5;
    mid + (GUST_MAX - mid) * wave
}

/// How stormy the air is, from the current fog density: 0 in clear air,
/// 1 at full sandstorm density. The sky shader used this mapping first.
pub fn storm_intensity(fog_density: f32) -> f32 {
    ((fog_density - 0.01) / 0.04).clamp(0.0, 1.0)
}

/// The section's fog density thickened by the current gust. Never thinner
/// than `base`, and unchanged in clear air.
pub fn gusty_fog_density(base: f32, intensity: f32, gust: f32) -> f32 {
    let push = ((gust - GUST_MIN) / (GUST_MAX - GUST_MIN)).clamp(0.0, 1.0);
    base * (1.0 + GUST_FOG_BOOST * intensity * push)
}

/// The weather this frame, read by the sky, the fog and the dust layers.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Storm {
    /// 0 in clear air, 1 in a full sandstorm.
    pub intensity: f32,
    /// Current gust multiplier, [`GUST_MIN`]..=[`GUST_MAX`].
    pub gust: f32,
    /// `intensity * gust`: how hard the wind blows right now.
    pub wind: f32,
    /// Weather time in seconds. It only runs while the game is not paused,
    /// so the gusts and the sky freeze with the game.
    pub clock: f32,
}

/// Updates [`Storm`] from the blended section lighting. Its clock only
/// advances while this system runs, which is never while the game is paused.
fn update_storm(time: Res<Time>, lighting: Option<Res<SceneLighting>>, mut storm: ResMut<Storm>) {
    let intensity = lighting.map_or(0.0, |lighting| storm_intensity(lighting.current().fog_density));
    let clock = storm.clock + time.delta_secs();
    let gust = gust(clock);
    let next = Storm {
        intensity,
        gust,
        wind: intensity * gust,
        clock,
    };
    if *storm != next {
        *storm = next;
    }
}

/// Wires up [`Storm`].
pub struct WeatherPlugin;

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Storm>()
            .add_systems(
                Update,
                update_storm
                    .after(advance_scene_lighting)
                    .run_if(not(in_state(AppState::Paused))),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn gust_stays_in_range() {
        for i in 0..12_000 {
            let g = gust(i as f32 * 0.05);
            assert!((0.6..=1.0).contains(&g), "gust({}) = {g}", i as f32 * 0.05);
        }
    }

    #[test]
    fn gust_is_smooth() {
        for i in 0..12_000 {
            let t = i as f32 * 0.05;
            let step = (gust(t + 1.0 / 60.0) - gust(t)).abs();
            assert!(step < 0.02, "jump {step} at t = {t}");
        }
    }

    #[test]
    fn fog_never_drops_below_section() {
        for intensity in [0.0, 0.5, 1.0] {
            for g in [0.6, 0.8, 1.0] {
                assert!(gusty_fog_density(0.035, intensity, g) >= 0.035);
            }
        }
        assert_eq!(gusty_fog_density(0.035, 0.0, 1.0), 0.035);
        assert!(gusty_fog_density(0.035, 1.0, 1.0) > gusty_fog_density(0.035, 1.0, 0.6));
    }

    #[test]
    fn storm_intensity_follows_the_fog() {
        assert_eq!(storm_intensity(0.005), 0.0);
        assert_eq!(storm_intensity(0.05), 1.0);
        assert!((storm_intensity(0.03) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn storm_freezes_while_the_game_is_paused() {
        use crate::state::AppState;
        use bevy::state::app::StatesPlugin;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        std::thread::sleep(Duration::from_millis(20));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Paused);
        app.update();
        let before = *app.world().resource::<Storm>();
        std::thread::sleep(Duration::from_millis(40));
        app.update();
        app.update();
        assert_eq!(*app.world().resource::<Storm>(), before);
    }

    #[test]
    fn storm_pauses_with_virtual_time() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, WeatherPlugin));
        app.init_resource::<crate::render::SceneLighting>();
        app.update();
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .advance_by(Duration::from_secs_f32(1.3));
        app.update();
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        let before = app.world().resource::<Storm>().gust;
        std::thread::sleep(Duration::from_millis(30));
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Storm>().gust, before);
    }
}

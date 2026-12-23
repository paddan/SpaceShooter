//! SpaceShooter – a horizontal 2.5D shoot'em'up.

// Bevy systems take their dependencies as parameters and queries, so long
// argument lists and nested query types are the norm, not a smell.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod ai;
mod audio;
pub mod boss;
pub mod combat;
pub mod core;
pub mod enemies;
pub mod enemy_ai;
pub mod flock;
pub mod hunters;
pub mod input;
pub mod level;
mod machines;
pub mod mechanics;
pub mod playtest;
pub mod player;
pub mod fleet;
pub mod render;
pub mod state;
pub mod tactics;
pub mod ui;
mod veyra;
pub mod window_icon;

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::{Fixed, Virtual};
use bevy::window::WindowFocused;

use crate::core::{FIXED_HZ, GameSet, MAX_FRAME_DELTA_SECS, interpolate_transforms};
use crate::state::AppState;

/// Wires up the shared game configuration: fixed timestep, state machine,
/// fixed-update phase ordering and render interpolation.
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(FIXED_HZ));

        if app.world().get_resource::<Time<Virtual>>().is_none() {
            app.insert_resource(Time::<Virtual>::default());
        }
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_max_delta(Duration::from_secs_f32(MAX_FRAME_DELTA_SECS));

        // Headless tests use `MinimalPlugins`, which has no input or window
        // plugin. Add the input plugin when it is missing so that keyboard and
        // gamepad resources exist; in the real app `DefaultPlugins` already
        // added it.
        if !app.is_plugin_added::<bevy::input::InputPlugin>() {
            app.add_plugins(bevy::input::InputPlugin);
        }
        app.add_message::<WindowFocused>();

        app.add_plugins((
            input::PlayerInputPlugin,
            player::PlayerPlugin,
            combat::CombatPlugin,
            boss::BossPlugin,
            enemies::EnemyPlugin,
            (tactics::TacticsPlugin, hunters::HuntersPlugin, enemy_ai::EnemyAiPlugin),
            flock::FlockPlugin,
            level::terrain::TerrainPlugin,
            mechanics::MechanicsPlugin,
            render::models::ModelsPlugin,
            render::ScenePlugin,
            (render::vfx::VfxPlugin, render::weapon_fx::WeaponFxPlugin, render::aurora_beam::AuroraBeamPlugin, render::status_fx::StatusFxPlugin, render::shot_trails::ShotTrailsPlugin),
            render::heat_haze::HeatHazePlugin,
            audio::SoundPlugin,
            ui::TempUiPlugin,
        ));

        playtest::register(app);
        machines::build(app);
        app.init_state::<AppState>()
            .configure_sets(
                FixedUpdate,
                (
                    GameSet::Input,
                    GameSet::Movement,
                    GameSet::Spawn,
                    GameSet::Collision,
                    GameSet::Resolve,
                    GameSet::Cleanup,
                )
                    .chain()
                    .run_if(in_state(AppState::Playing)),
            )
            // Before propagation, so `GlobalTransform` (and every child model)
            // uses this frame's interpolated position instead of last frame's.
            .add_systems(
                PostUpdate,
                interpolate_transforms.before(bevy::transform::TransformSystems::Propagate),
            )
            .add_systems(OnEnter(AppState::Loading), state::loading_to_menu)
            .add_systems(OnEnter(AppState::Playing), state::capture_cursor)
            .add_systems(OnExit(AppState::Playing), state::release_cursor)
            .add_systems(OnEnter(AppState::Paused), state::freeze_time)
            .add_systems(OnExit(AppState::Paused), state::thaw_time)
            .add_systems(
                PreUpdate,
                state::update_pause.after(leafwing_input_manager::plugin::InputManagerSystem::Update),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, GamePlugin));
        app
    }

    #[test]
    fn max_substeps_clamped() {
        let app = test_app();
        let max_delta = app.world().resource::<Time<Virtual>>().max_delta();
        assert_eq!(max_delta, Duration::from_secs_f32(MAX_FRAME_DELTA_SECS));
    }

    #[test]
    fn fixed_timestep_is_120_hz() {
        let app = test_app();
        let timestep = app.world().resource::<Time<Fixed>>().timestep();
        assert_eq!(timestep, Duration::from_secs_f64(1.0 / FIXED_HZ));
    }

    #[test]
    fn starts_loading_then_moves_to_menu() {
        let mut app = test_app();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Loading
        );
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Menu
        );
    }
}

//! SpaceShooter – a horizontal 2.5D shoot'em'up.

pub mod core;
pub mod state;

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::{Fixed, Virtual};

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
            .add_systems(PostUpdate, interpolate_transforms)
            .add_systems(OnEnter(AppState::Loading), state::loading_to_menu);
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

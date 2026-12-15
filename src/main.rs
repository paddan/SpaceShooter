// No console window behind the game in Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use bevy::prelude::*;
use bevy::window::{MonitorSelection, VideoModeSelection, WindowMode, WindowResolution};

use space_shooter::GamePlugin;
use space_shooter::level::LevelPlugin;

fn main() {
    space_shooter::mechanics::score::migrate_legacy_data();
    let mut app = App::new();
    app
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "SpaceShooter".to_string(),
                resolution: WindowResolution::new(1920, 1080),
                // Queue only one frame ahead of the GPU, so a click shows up
                // on screen a frame sooner.
                desired_maximum_frame_latency: std::num::NonZeroU32::new(1),
                // Automated capture runs open behind the user's work.
                focused: !space_shooter::render::capture::enabled(),
                ..default()
            }),
            ..default()
        }).set(AssetPlugin {
            // The same root the level files come from, so an app bundle
            // (assets in Contents/Resources) or a loose build both work.
            file_path: space_shooter::level::asset_base_dir().join("assets").to_string_lossy().into_owned(),
            ..default()
        }))
        .add_plugins(GamePlugin)
        .add_plugins(space_shooter::window_icon::WindowIconPlugin)
        // Read the mouse buttons from the hardware state: Bevy's event path
        // delivers quick clicks late on macOS.
        .insert_resource(space_shooter::input::PollMouseHardware)
        // Level loading and timeline live outside `GamePlugin` so gameplay
        // unit tests do not read level files or spawn level content.
        .add_plugins(LevelPlugin)
        .add_systems(Update, toggle_fullscreen);

    // Development helper: env-var-gated automated screenshots for visual
    // checks (`SPACESHOOTER_CAPTURE=1`). Opt-in for release profiling.
    #[cfg(any(debug_assertions, feature = "capture"))]
    app.add_plugins(space_shooter::render::capture::CapturePlugin);

    #[cfg(all(unix, feature = "mcp"))]
    space_shooter::playtest::connect(&mut app);

    app.run();
}

/// Cmd+F toggles between windowed and borderless fullscreen.
fn toggle_fullscreen(keys: Res<ButtonInput<KeyCode>>, mut windows: Query<&mut Window>) {
    let command_down = keys.pressed(KeyCode::SuperLeft) || keys.pressed(KeyCode::SuperRight);
    if !(command_down && keys.just_pressed(KeyCode::KeyF)) {
        return;
    }

    let Ok(mut window) = windows.single_mut() else {
        return;
    };

    window.mode = match window.mode {
        WindowMode::Windowed => {
            WindowMode::Fullscreen(MonitorSelection::Primary, VideoModeSelection::Current)
        }
        _ => WindowMode::Windowed,
    };
}

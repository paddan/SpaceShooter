//! Gives the game window the app icon on Windows and Linux (X11).
//!
//! macOS shows the icon from the app bundle and ignores window icons.

use bevy::prelude::*;
use bevy::winit::WINIT_WINDOWS;

/// The icon, built into the binary so a loose executable still has it.
const ICON_PNG: &[u8] = include_bytes!("../assets/icon/icon.png");

/// Decodes the icon into RGBA pixels and its size.
pub fn icon_pixels() -> Option<(Vec<u8>, u32, u32)> {
    let image = image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png).ok()?;
    let rgba = image.into_rgba8();
    let (width, height) = rgba.dimensions();
    Some((rgba.into_raw(), width, height))
}

/// Sets the icon once the primary window exists.
fn set_icon(mut done: Local<bool>, windows: Query<Entity, With<bevy::window::PrimaryWindow>>) {
    if *done {
        return;
    }
    let Ok(entity) = windows.single() else {
        return;
    };
    WINIT_WINDOWS.with_borrow(|winit| {
        let Some(window) = winit.get_window(entity) else {
            return;
        };
        *done = true;
        let icon = icon_pixels().and_then(|(rgba, w, h)| winit::window::Icon::from_rgba(rgba, w, h).ok());
        window.set_window_icon(icon);
    });
}

pub struct WindowIconPlugin;

impl Plugin for WindowIconPlugin {
    fn build(&self, app: &mut App) {
        if !cfg!(target_os = "macos") {
            app.add_systems(Update, set_icon);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_built_in_icon_decodes() {
        let (rgba, width, height) = super::icon_pixels().expect("icon decodes");
        assert_eq!((width, height), (256, 256));
        assert_eq!(rgba.len(), 256 * 256 * 4);
    }
}

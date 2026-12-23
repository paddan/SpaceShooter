//! Graphics settings, chosen on the title screen and saved between runs.
//!
//! * [`Quality`] trades anti-aliasing and bloom detail for frame rate.
//! * [`RenderScale`] renders the 3D scene below the window's resolution and
//!   stretches it to fit, while the UI stays sharp: on a Retina display a
//!   window otherwise renders at twice its size in each direction.
//! * [`VisualStyle`] picks between the machine planet and the original look.

use std::path::PathBuf;

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::image::Image;
use bevy::picking::Pickable;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::Msaa;
use bevy::window::PrimaryWindow;
use serde::{Deserialize, Serialize};

use super::scene::SceneCamera;

/// How much of the GPU the effects may use.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    /// 4× MSAA and the full bloom chain.
    #[default]
    High,
    /// 2× MSAA and a shorter bloom chain: about 10 % more frames.
    Balanced,
}

impl Quality {
    pub const ALL: [Quality; 2] = [Quality::High, Quality::Balanced];

    pub fn name(self) -> &'static str {
        match self {
            Self::High => "HIGH",
            Self::Balanced => "BALANCED",
        }
    }

    pub fn moved(self, step: i32) -> Self {
        cycle(&Self::ALL, self, step)
    }

    pub fn msaa(self) -> Msaa {
        match self {
            Self::High => Msaa::Sample4,
            Self::Balanced => Msaa::Sample2,
        }
    }

    pub fn bloom(self) -> Bloom {
        match self {
            Self::High => Bloom::NATURAL,
            Self::Balanced => Bloom {
                max_mip_dimension: Bloom::NATURAL.max_mip_dimension / 2,
                ..Bloom::NATURAL
            },
        }
    }
}

/// The 3D scene's resolution as a share of the window's.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderScale {
    #[default]
    Full,
    ThreeQuarters,
    Half,
}

impl RenderScale {
    pub const ALL: [RenderScale; 3] = [RenderScale::Full, RenderScale::ThreeQuarters, RenderScale::Half];

    pub fn factor(self) -> f32 {
        match self {
            Self::Full => 1.0,
            Self::ThreeQuarters => 0.75,
            Self::Half => 0.5,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Full => "100%",
            Self::ThreeQuarters => "75%",
            Self::Half => "50%",
        }
    }

    pub fn moved(self, step: i32) -> Self {
        cycle(&Self::ALL, self, step)
    }

    /// The scene's size in pixels for a window of `physical` pixels, or
    /// `None` when the scene renders straight into the window.
    pub fn scene_size(self, physical: UVec2) -> Option<UVec2> {
        (self != Self::Full).then(|| {
            (physical.as_vec2() * self.factor()).round().as_uvec2().max(UVec2::ONE)
        })
    }
}

/// Which of the two looks the game is drawn in. It never changes the game
/// itself: paths, colliders, shots and scores are the same in both.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisualStyle {
    /// The machine planet: foundries, defences and data centres built by an
    /// AI on the ruins of the people who made it. Players see it as MACHINE
    /// WORLD; the settings file keeps the name of the variant.
    #[default]
    Modern,
    /// The original look, LIVING WORLD in the menu.
    Classic,
}

impl VisualStyle {
    pub const ALL: [VisualStyle; 2] = [VisualStyle::Modern, VisualStyle::Classic];

    pub fn name(self) -> &'static str {
        match self {
            Self::Modern => "MACHINE WORLD",
            Self::Classic => "LIVING WORLD",
        }
    }

    pub fn moved(self, step: i32) -> Self {
        cycle(&Self::ALL, self, step)
    }

    pub fn is_modern(self) -> bool {
        self == Self::Modern
    }
}

fn cycle<T: Copy + PartialEq>(all: &[T], current: T, step: i32) -> T {
    let at = all.iter().position(|item| *item == current).unwrap_or(0) as i32;
    all[(at + step).rem_euclid(all.len() as i32) as usize]
}

/// The player's graphics choices.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsSettings {
    pub quality: Quality,
    pub scale: RenderScale,
    pub style: VisualStyle,
}

impl GraphicsSettings {
    /// Reads a list such as `balanced,75,living`; unknown parts keep defaults.
    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for part in text.split(',').map(str::trim) {
            if let Some(quality) = Quality::ALL.into_iter().find(|q| q.name().eq_ignore_ascii_case(part)) {
                settings.quality = quality;
            }
            if let Some(style) = VisualStyle::ALL.into_iter().find(|s| {
                s.name().split(' ').next().is_some_and(|word| word.eq_ignore_ascii_case(part))
            }) {
                settings.style = style;
            }
            if let Some(scale) = RenderScale::ALL
                .into_iter()
                .find(|s| s.name().trim_end_matches('%') == part.trim_end_matches('%'))
            {
                settings.scale = scale;
            }
        }
        settings
    }

    fn load(path: &std::path::Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| ron::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = ron::to_string(self).map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }
}

/// Where the settings are saved; `None` keeps them for this run only, as in
/// tests and automated capture runs.
#[derive(Resource, Debug, Clone)]
struct SettingsFile(Option<PathBuf>);

/// The offscreen scene image and the camera that shows it, while the scene
/// renders below the window's resolution.
#[derive(Resource, Default)]
struct ScaledScene {
    image: Option<Handle<Image>>,
    size: UVec2,
    presenter: Option<Entity>,
    backdrop: Option<Entity>,
}

/// The full-window picture of the scaled scene, behind all other UI.
#[derive(Component)]
struct SceneBackdrop;

/// Gives the scene camera the chosen MSAA and bloom.
fn apply_quality(
    settings: Res<GraphicsSettings>,
    mut commands: Commands,
    cameras: Query<Entity, With<SceneCamera>>,
    added: Query<(), Added<SceneCamera>>,
) {
    if !settings.is_changed() && added.is_empty() {
        return;
    }
    for camera in &cameras {
        commands
            .entity(camera)
            .insert((settings.quality.msaa(), settings.quality.bloom()));
    }
}

/// Points the scene camera at the window, or at an image of the chosen
/// scale that a second camera stretches over the window.
fn apply_render_scale(
    settings: Res<GraphicsSettings>,
    mut scaled: ResMut<ScaledScene>,
    mut commands: Commands,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(Entity, &RenderTarget), With<SceneCamera>>,
    mut backdrops: Query<&mut ImageNode, With<SceneBackdrop>>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let (Ok(window), Ok((camera, target)), Some(mut images)) =
        (windows.single(), cameras.single(), images)
    else {
        return;
    };

    let Some(size) = settings.scale.scene_size(window.physical_size()) else {
        for entity in [scaled.presenter.take(), scaled.backdrop.take()].into_iter().flatten() {
            commands.entity(entity).despawn();
        }
        if let Some(image) = scaled.image.take() {
            images.remove(&image);
        }
        if !matches!(target, RenderTarget::Window(_)) {
            commands.entity(camera).insert(RenderTarget::default());
        }
        return;
    };

    if scaled.image.is_none() || scaled.size != size {
        let image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
        let handle = images.add(image);
        if let Some(old) = scaled.image.replace(handle.clone()) {
            images.remove(&old);
        }
        scaled.size = size;
        commands
            .entity(camera)
            .insert(RenderTarget::Image(ImageRenderTarget::from(handle.clone())));
        for mut backdrop in &mut backdrops {
            backdrop.image = handle.clone();
        }
    }

    if scaled.presenter.is_none() {
        let image = scaled.image.clone().unwrap_or_default();
        // A higher order than the scene camera, so the UI draws through it
        // at the window's full resolution.
        let presenter = commands
            .spawn((Camera2d, Camera { order: 1, ..default() }))
            .id();
        // A UI root of its own: a node parented to the camera would not draw.
        let backdrop = commands.spawn((
            SceneBackdrop,
            ImageNode::new(image),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            GlobalZIndex(i32::MIN),
            Pickable::IGNORE,
            UiTargetCamera(presenter),
        )).id();
        scaled.presenter = Some(presenter);
        scaled.backdrop = Some(backdrop);
    }
}

/// Converts window coordinates (logical pixels) to the scene camera's
/// viewport, which is smaller than the window at a reduced render scale.
pub fn window_to_viewport(camera: &Camera, window: &Window) -> Vec2 {
    let window_size = window.size();
    match camera.logical_viewport_size() {
        Some(viewport) if window_size.x > 0.0 && window_size.y > 0.0 => viewport / window_size,
        _ => Vec2::ONE,
    }
}

fn save_settings(settings: Res<GraphicsSettings>, file: Res<SettingsFile>) {
    if !settings.is_changed() || settings.is_added() {
        return;
    }
    if let Some(path) = &file.0
        && let Err(error) = settings.save(path)
    {
        warn!("could not save graphics settings to {}: {error}", path.display());
    }
}

pub struct GraphicsPlugin;

impl Plugin for GraphicsPlugin {
    fn build(&self, app: &mut App) {
        let capture = super::capture::enabled();
        let file = (!cfg!(test) && !capture)
            .then(|| crate::mechanics::score::data_dir().join("graphics.ron"));
        let settings = match (&file, std::env::var("SPACESHOOTER_CAPTURE_GRAPHICS")) {
            (_, Ok(text)) if capture => GraphicsSettings::parse(&text),
            (Some(path), _) => GraphicsSettings::load(path),
            _ => GraphicsSettings::default(),
        };
        app.insert_resource(settings)
            .insert_resource(SettingsFile(file))
            .init_resource::<ScaledScene>()
            .add_systems(PostUpdate, (apply_quality, apply_render_scale, save_settings));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_wrap_both_ways() {
        assert_eq!(Quality::High.moved(-1), Quality::Balanced);
        assert_eq!(Quality::Balanced.moved(1), Quality::High);
        assert_eq!(RenderScale::Full.moved(1), RenderScale::ThreeQuarters);
        assert_eq!(RenderScale::Full.moved(-1), RenderScale::Half);
    }

    #[test]
    fn scene_size_follows_the_window() {
        let window = UVec2::new(3840, 2160);
        assert_eq!(RenderScale::Full.scene_size(window), None);
        assert_eq!(RenderScale::ThreeQuarters.scene_size(window), Some(UVec2::new(2880, 1620)));
        assert_eq!(RenderScale::Half.scene_size(window), Some(UVec2::new(1920, 1080)));
        assert_eq!(RenderScale::Half.scene_size(UVec2::ZERO), Some(UVec2::ONE));
    }

    #[test]
    fn balanced_quality_is_cheaper() {
        assert_eq!(Quality::High.msaa(), Msaa::Sample4);
        assert_eq!(Quality::Balanced.msaa(), Msaa::Sample2);
        assert!(Quality::Balanced.bloom().max_mip_dimension < Quality::High.bloom().max_mip_dimension);
    }

    #[test]
    fn settings_parse_and_round_trip() {
        let parsed = GraphicsSettings::parse("balanced, 75");
        assert_eq!(parsed, GraphicsSettings {
            quality: Quality::Balanced,
            scale: RenderScale::ThreeQuarters,
            style: VisualStyle::Modern,
        });
        assert_eq!(GraphicsSettings::parse("50%").scale, RenderScale::Half);

        let path = std::env::temp_dir().join(format!("spaceshooter-test-graphics-{}.ron", std::process::id()));
        parsed.save(&path).unwrap();
        assert_eq!(GraphicsSettings::load(&path), parsed);
        std::fs::remove_file(&path).ok();
        assert_eq!(GraphicsSettings::load(&path), GraphicsSettings::default());
    }

    #[test]
    fn style_cycles_and_is_saved() {
        assert_eq!(VisualStyle::Modern.moved(1), VisualStyle::Classic);
        assert_eq!(VisualStyle::Modern.moved(-1), VisualStyle::Classic);
        assert_eq!(VisualStyle::Classic.moved(1), VisualStyle::Modern);
        let settings = GraphicsSettings::parse("living,balanced");
        assert_eq!(settings.style, VisualStyle::Classic);
        assert_eq!(settings.quality, Quality::Balanced);
        let text = ron::to_string(&settings).unwrap();
        assert_eq!(ron::from_str::<GraphicsSettings>(&text).unwrap(), settings);
        // Saved before the styles got their names.
        let saved: GraphicsSettings = ron::from_str("(quality:High,scale:Full,style:Classic)").unwrap();
        assert_eq!(saved.style.name(), "LIVING WORLD");
    }

    #[test]
    fn settings_without_a_style_load_as_modern() {
        // What v0.1.11 and earlier wrote.
        let old: GraphicsSettings = ron::from_str("(quality:Balanced,scale:Half)").unwrap();
        assert_eq!(old.style, VisualStyle::Modern);
        assert_eq!((old.quality, old.scale), (Quality::Balanced, RenderScale::Half));
    }
}

//! The 3D scene: camera fit, dramatic tilt, sun, atmosphere and fog.
//!
//! The gameplay playfield is 32x18 world units in the `z = 0` plane. The
//! camera sits on the +Z axis, looks at the origin along -Z and its distance
//! comes from [`camera_distance`], so the whole playfield is always visible.
//!
//! [`CameraTilt`] is a small pitch used in dramatic moments (sandstorm, boss
//! entrance). Tilting a camera towards the plane brings the near edge closer
//! to the lens, so the distance grows by `PLAY_HALF_H * |sin(pitch)|` on top
//! of the fit distance; [`tilt_keeps_playfield_visible`] proves the corners
//! still project inside NDC for every supported aspect ratio.
//!
//! Sun colour/elevation and fog density come from the section definitions and
//! blend over [`LIGHTING_TRANSITION_SECS`] whenever [`SectionChanged`] fires.

use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::{
    AmbientLight, Atmosphere, AtmosphereEnvironmentMapLight, DirectionalLight,
    GeneratedEnvironmentMapLight, SunDisk,
};
use bevy::pbr::{AtmosphereSettings, DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::Msaa;
use bevy::window::{PrimaryWindow, WindowResized};

use crate::core::{PLAY_HALF_H, PLAY_HALF_W};
use crate::core::camera_fit::camera_distance;
use crate::level::data::{LevelData, SectionDef};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::{CurrentSection, LevelClock, SectionChanged, render_distance};
use crate::machines::climate::Climate;

use super::heat_haze::{CAMERA_NEAR, HeatHaze};
use super::desert_sky::DesertSkyPlugin;
use super::materials::{GameplayMaterials, setup_gameplay_materials};
use super::vfx::ScreenShake;
use super::terrain_mesh::{
    follow_terrain_chunks, setup_terrain_materials, stream_terrain_chunks,
};

/// Vertical field of view of the scene camera.
pub const FOV_DEG: f32 = 30.0;
/// Largest dramatic tilt. Never more than this, so the playfield stays framed.
pub const MAX_TILT_DEG: f32 = 1.5;
/// How long a section's sun/fog change takes to blend in.
pub const LIGHTING_TRANSITION_SECS: f32 = 3.0;
/// Fog density used before a level section provides one.
pub const FALLBACK_FOG_DENSITY: f32 = 0.005;
/// Fog density a sandstorm section ramps up to.
pub const SANDSTORM_FOG_DENSITY: f32 = 0.05;
/// How long the ramp into (or out of) a sandstorm takes.
pub const SANDSTORM_TRANSITION_SECS: f32 = 4.0;
/// Warm sunlight. The atmosphere supplies the ambient and reflection light.
pub const SUN_ILLUMINANCE: f32 = 32_000.0;
/// Weak warm ambient fill, on top of the atmosphere environment map.
pub const AMBIENT_FILL_BRIGHTNESS: f32 = 22.0;
/// Low, cool fill from the camera side. Separates silhouettes, no shadows.
pub const FILL_ILLUMINANCE: f32 = 3_500.0;

/// How quickly the tilt follows its target (per second).
const PITCH_SMOOTH_RATE: f32 = 6.0;
/// Aspect used until a window reports its size.
const DEFAULT_ASPECT: f32 = 16.0 / 9.0;
/// Distance from the mouth at which the camera is entirely under cover.
const CAVE_DAYLIGHT_REACH: f32 = 42.0;
/// Share of daylight left deep under the cave roof.
const CAVE_DAYLIGHT: f32 = 0.10;
/// The ambient fill never drops below this share, so the roof and walls stay
/// visible as obstacles even where the sun does not reach.
const CAVE_AMBIENT_FLOOR: f32 = 0.45;

/// Marker for the scene camera entity.
#[derive(Component, Debug, Clone, Copy)]
pub struct SceneCamera;

/// Marker for the sun entity.
#[derive(Component, Debug, Clone, Copy)]
pub struct SunLight;

#[derive(Component)]
pub(crate) struct FillLight;

/// The warm sand colour of the distance fog.
pub fn fog_color() -> Color {
    Color::srgb(0.80, 0.62, 0.42)
}

/// The orange-brown dust colour of the sandstorm fog.
pub fn sandstorm_fog_color() -> Color {
    Color::srgb(0.72, 0.45, 0.24)
}

/// Camera fit values, refreshed when the window is resized.
#[derive(Resource, Debug, Clone, Copy)]
pub struct CameraRig {
    /// Vertical field of view in radians.
    pub fov: f32,
    /// Window aspect ratio.
    pub aspect: f32,
    /// Distance at which the playfield fits without any tilt.
    pub base_distance: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        let fov = FOV_DEG.to_radians();
        Self {
            fov,
            aspect: DEFAULT_ASPECT,
            base_distance: camera_distance(fov, DEFAULT_ASPECT),
        }
    }
}

impl CameraRig {
    /// Recomputes the fit distance for `aspect`.
    pub fn refit(&mut self, aspect: f32) {
        self.aspect = aspect.max(0.1);
        self.base_distance = camera_distance(self.fov, self.aspect);
    }
}

/// Largest framing pitch (looking down on the playfield) in degrees.
pub const MAX_FRAMING_PITCH_DEG: f32 = 10.0;
/// Largest framing yaw (looking along the flight) in degrees.
pub const MAX_FRAMING_YAW_DEG: f32 = 9.0;
/// Largest framing zoom-out factor.
pub const MAX_FRAMING_ZOOM: f32 = 1.3;
/// Seconds a section's framing takes to ease in.
pub const FRAMING_SECTION_SECS: f32 = 4.0;

/// How the camera frames the playfield: it orbits the playfield centre by
/// `pitch_deg` (from above) and `yaw_deg` (from behind, looking ahead along
/// the flight) and pulls back by `zoom`. The playfield always stays in view.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Framing {
    pub pitch_deg: f32,
    pub yaw_deg: f32,
    pub zoom: f32,
}

impl Default for Framing {
    fn default() -> Self {
        Self {
            pitch_deg: 0.0,
            yaw_deg: 0.0,
            zoom: 1.0,
        }
    }
}

impl Framing {
    /// The framing limited to the range that keeps the playfield visible.
    pub fn clamped(self) -> Self {
        Self {
            pitch_deg: self.pitch_deg.clamp(-MAX_FRAMING_PITCH_DEG, MAX_FRAMING_PITCH_DEG),
            yaw_deg: self.yaw_deg.clamp(-MAX_FRAMING_YAW_DEG, MAX_FRAMING_YAW_DEG),
            zoom: self.zoom.clamp(1.0, MAX_FRAMING_ZOOM),
        }
    }

    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            pitch_deg: self.pitch_deg + (other.pitch_deg - self.pitch_deg) * t,
            yaw_deg: self.yaw_deg + (other.yaw_deg - self.yaw_deg) * t,
            zoom: self.zoom + (other.zoom - self.zoom) * t,
        }
    }
}

/// The camera framing, eased from one [`Framing`] to the next.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct CameraFraming {
    from: Framing,
    to: Framing,
    elapsed: f32,
    secs: f32,
}

impl CameraFraming {
    /// Starts easing from the current framing to `target` over `secs`.
    pub fn set(&mut self, target: Framing, secs: f32) {
        self.from = self.current();
        self.to = target.clamped();
        self.elapsed = 0.0;
        self.secs = secs.max(0.0);
    }

    /// The framing right now.
    pub fn current(&self) -> Framing {
        if self.secs <= 0.0 || self.elapsed >= self.secs {
            return self.to;
        }
        self.from.lerp(self.to, smoothstep(self.elapsed / self.secs))
    }

    /// The framing the camera is heading for.
    pub fn target(&self) -> Framing {
        self.to
    }

    pub fn tick(&mut self, dt: f32) {
        self.elapsed = (self.elapsed + dt).min(self.secs.max(0.0));
    }
}

/// Dramatic camera pitch, smoothed towards `target_pitch_deg`.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct CameraTilt {
    /// Requested pitch in degrees, clamped to [`MAX_TILT_DEG`].
    pub target_pitch_deg: f32,
    /// Current, smoothed pitch in degrees. Read by the camera system.
    pub current_pitch_deg: f32,
}

impl CameraTilt {
    /// Requests a pitch, clamped to the safe range.
    pub fn set_target(&mut self, degrees: f32) {
        self.target_pitch_deg = degrees.clamp(-MAX_TILT_DEG, MAX_TILT_DEG);
    }
}

/// One section's lighting and fog values.
#[derive(Debug, Clone, Copy)]
pub struct LightingState {
    pub sun_color: Color,
    pub sun_elevation_deg: f32,
    pub fog_density: f32,
    pub fog_color: Color,
    /// Whether the section is a sandstorm; it also sets the blend time.
    pub sandstorm: bool,
}

impl Default for LightingState {
    fn default() -> Self {
        Self {
            // The desert's approach section, so the first frame looks right
            // even before the level has finished loading.
            sun_color: Color::srgb(1.0, 0.70, 0.42),
            sun_elevation_deg: 12.0,
            fog_density: FALLBACK_FOG_DENSITY,
            fog_color: fog_color(),
            sandstorm: false,
        }
    }
}

impl LightingState {
    /// Reads a section's atmosphere values. A sandstorm section always
    /// thickens the fog to [`SANDSTORM_FOG_DENSITY`] with dust-coloured fog.
    pub fn from_section(section: &SectionDef) -> Self {
        let (fog_density, fog_color) = if section.sandstorm {
            (SANDSTORM_FOG_DENSITY, sandstorm_fog_color())
        } else {
            let color = section
                .fog_color
                .map_or_else(fog_color, |[r, g, b]| Color::srgb(r, g, b));
            (section.fog_density.max(0.0), color)
        };
        Self {
            sun_color: Color::srgb(section.sun_color[0], section.sun_color[1], section.sun_color[2]),
            sun_elevation_deg: section.sun_elevation_deg,
            fog_density,
            fog_color,
            sandstorm: section.sandstorm,
        }
    }

    /// Blend time from `self` to `target`: a sandstorm coming or going takes
    /// [`SANDSTORM_TRANSITION_SECS`], every other change
    /// [`LIGHTING_TRANSITION_SECS`].
    fn transition_secs(&self, target: &Self) -> f32 {
        if self.sandstorm != target.sandstorm {
            SANDSTORM_TRANSITION_SECS
        } else {
            LIGHTING_TRANSITION_SECS
        }
    }

    /// The same section under the machine planet's sky. Elevation and fog
    /// density belong to the level.
    fn graded(self, climate: Option<Climate>) -> Self {
        let Some(climate) = climate else {
            return self;
        };
        let toward = |own: Color, tone: Vec4| {
            let own = own.to_srgba();
            let c = Vec3::new(own.red, own.green, own.blue).lerp(tone.truncate(), tone.w);
            Color::srgb(c.x, c.y, c.z)
        };
        Self {
            // A low sun is reddened by the atmosphere on top of this.
            sun_color: toward(self.sun_color, climate.sun),
            fog_color: if self.sandstorm { Color::srgb(0.52, 0.45, 0.35) } else { toward(self.fog_color, climate.fog) },
            ..self
        }
    }

    fn lerp(self, other: Self, t: f32) -> Self {
        let channel = |a: f32, b: f32| a + (b - a) * t;
        let mix = |a: Color, b: Color| {
            if t >= 1.0 {
                return b;
            }
            let (a, b) = (a.to_linear(), b.to_linear());
            Color::LinearRgba(LinearRgba::rgb(
                channel(a.red, b.red),
                channel(a.green, b.green),
                channel(a.blue, b.blue),
            ))
        };
        Self {
            sun_color: mix(self.sun_color, other.sun_color),
            sun_elevation_deg: channel(self.sun_elevation_deg, other.sun_elevation_deg),
            fog_density: channel(self.fog_density, other.fog_density),
            fog_color: mix(self.fog_color, other.fog_color),
            sandstorm: other.sandstorm,
        }
    }
}

/// The blended scene lighting, driven by level sections.
#[derive(Resource, Debug, Clone, Copy)]
pub struct SceneLighting {
    from: LightingState,
    to: LightingState,
    current: LightingState,
    progress: f32,
    duration: f32,
    transitioning: bool,
    initialised: bool,
    /// The machine planet's light, while that is what the game is drawn in.
    pub grade: Option<Climate>,
}

impl Default for SceneLighting {
    fn default() -> Self {
        let default = LightingState::default();
        Self {
            from: default,
            to: default,
            current: default,
            progress: 1.0,
            duration: LIGHTING_TRANSITION_SECS,
            transitioning: false,
            initialised: false,
            grade: None,
        }
    }
}

impl SceneLighting {
    /// Starts a blend from the current state to `target`.
    fn begin(&mut self, target: LightingState) {
        self.duration = self.current.transition_secs(&target);
        self.from = self.current;
        self.to = target;
        self.progress = 0.0;
        self.transitioning = true;
        self.initialised = true;
    }

    fn snap(&mut self, state: LightingState) {
        self.from = state;
        self.to = state;
        self.current = state;
        self.progress = 1.0;
        self.transitioning = false;
        self.initialised = true;
    }

    /// Advances an active blend by `dt` seconds.
    fn step(&mut self, dt: f32) {
        if !self.transitioning {
            return;
        }
        self.progress = (self.progress + dt / self.duration.max(1e-3)).min(1.0);
        self.current = self.from.lerp(self.to, smoothstep(self.progress));
        if self.progress >= 1.0 {
            self.transitioning = false;
        }
    }

    /// The blended lighting this frame.
    pub fn current(&self) -> LightingState {
        self.current.graded(self.grade)
    }
}

/// Distance at which the playfield fits at `pitch_rad`.
///
/// Tilting the camera towards the plane shortens the depth to the near edge,
/// so the fit distance grows by `PLAY_HALF_H * |sin(pitch)|`.
pub fn tilt_distance(base_distance: f32, pitch_rad: f32) -> f32 {
    base_distance + PLAY_HALF_H * pitch_rad.sin().abs()
}

/// Camera transform for a fit distance and pitch: on a sphere around the
/// origin, always looking at the playfield centre.
pub fn tilted_transform(base_distance: f32, pitch_rad: f32) -> Transform {
    framed_transform(base_distance, pitch_rad, 0.0, 1.0)
}

/// Distance at which the playfield fits at `pitch_rad` and `yaw_rad`, pulled
/// back by `zoom`. Yawing brings the playfield's near end closer just as
/// pitching does, so it is compensated the same way with the half width.
pub fn framed_distance(base_distance: f32, pitch_rad: f32, yaw_rad: f32, zoom: f32) -> f32 {
    (tilt_distance(base_distance, pitch_rad) + PLAY_HALF_W * yaw_rad.sin().abs() * 1.15) * zoom.max(1.0)
}

/// View depth of the playfield's farthest corner for a framing. Pitch and
/// yaw tilt the plane away from the lens, so its far edge lies up to
/// `PLAY_HALF_W·sin|yaw| + PLAY_HALF_H·sin|pitch|` beyond the centre.
pub fn plane_far_depth(base_distance: f32, pitch_rad: f32, yaw_rad: f32, zoom: f32) -> f32 {
    framed_distance(base_distance, pitch_rad, yaw_rad, zoom)
        + PLAY_HALF_W * yaw_rad.sin().abs()
        + PLAY_HALF_H * pitch_rad.sin().abs()
}

/// Camera transform for a framing: on a sphere around the playfield centre,
/// above by `pitch_rad` and behind the flight (to the left) by `yaw_rad`,
/// always looking at the centre.
pub fn framed_transform(base_distance: f32, pitch_rad: f32, yaw_rad: f32, zoom: f32) -> Transform {
    let distance = framed_distance(base_distance, pitch_rad, yaw_rad, zoom);
    let position = Vec3::new(
        -distance * pitch_rad.cos() * yaw_rad.sin(),
        distance * pitch_rad.sin(),
        distance * pitch_rad.cos() * yaw_rad.cos(),
    );
    Transform::from_translation(position).looking_at(Vec3::ZERO, Vec3::Y)
}

/// Exponential smoothing of the tilt; monotone and never overshoots.
pub fn smooth_pitch(current_deg: f32, target_deg: f32, dt: f32) -> f32 {
    let blend = 1.0 - (-PITCH_SMOOTH_RATE * dt).exp();
    current_deg + (target_deg - current_deg) * blend
}

/// The sun transform for a given elevation.
///
/// The light comes from the upper left, slightly behind the playfield, so it
/// travels towards the camera and the long shadows fall across the sand in
/// view rather than away from the lens.
pub fn sun_transform(elevation_deg: f32) -> Transform {
    let elevation = elevation_deg.to_radians();
    let direction = Vec3::new(
        -0.65,
        elevation.sin().max(0.02),
        -0.55,
    )
    .normalize();
    Transform::from_translation(direction * 120.0).looking_at(Vec3::ZERO, Vec3::Y)
}

/// A cool fill from above the camera, so ship and enemy silhouettes separate
/// from the sand without washing out the sun's shadows.
pub fn fill_transform() -> Transform {
    Transform::from_xyz(0.0, 55.0, 120.0).looking_at(Vec3::ZERO, Vec3::Y)
}

/// Projects a world point through a camera transform into NDC.
#[cfg(test)]
fn project_ndc(transform: &Transform, fov_y: f32, aspect: f32, point: Vec3) -> Vec2 {
    let local = transform.to_matrix().inverse().transform_point3(point);
    let tan_half = (fov_y * 0.5).tan();
    Vec2::new(
        local.x / (-local.z * tan_half * aspect),
        local.y / (-local.z * tan_half),
    )
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn window_aspect(window: &Window) -> f32 {
    if window.height() > 0.0 {
        (window.width() / window.height()).max(0.1)
    } else {
        DEFAULT_ASPECT
    }
}

/// Spawns the camera, sun and atmosphere. No-ops without the render stack.
fn setup_scene(
    mut commands: Commands,
    windows: Query<&Window, With<PrimaryWindow>>,
    asset_server: Option<Res<AssetServer>>,
    mut media: Option<ResMut<Assets<ScatteringMedium>>>,
    mut rig: ResMut<CameraRig>,
) {
    if asset_server.is_none() {
        return;
    }

    let aspect = windows
        .single()
        .map(window_aspect)
        .unwrap_or(DEFAULT_ASPECT);
    rig.refit(aspect);

    commands.spawn((
        SceneCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: rig.fov,
            aspect_ratio: rig.aspect,
            near: CAMERA_NEAR,
            far: 2000.0,
            ..default()
        }),
        tilted_transform(rig.base_distance, 0.0),
        Hdr,
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
        Msaa::Sample4,
        DistanceFog {
            color: fog_color(),
            directional_light_color: Color::srgba(1.0, 0.72, 0.42, 0.35),
            directional_light_exponent: 8.0,
            falloff: FogFalloff::ExponentialSquared {
                density: FALLBACK_FOG_DENSITY,
            },
        },
        AtmosphereSettings::default(),
        AtmosphereEnvironmentMapLight::default(),
        AmbientLight {
            color: Color::srgb(0.85, 0.63, 0.44),
            brightness: AMBIENT_FILL_BRIGHTNESS,
            ..default()
        },
        HeatHaze::default(),
    ));

    commands.spawn((
        SunLight,
        DirectionalLight {
            color: LightingState::default().sun_color,
            illuminance: SUN_ILLUMINANCE,
            shadow_maps_enabled: true,
            ..default()
        },
        SunDisk::EARTH,
        // The playfield sits ~34 m from the camera, so Bevy's default first
        // cascade (0-10 m) holds nothing. Two cascades fitted to the scene
        // give the same shadows with half the shadow passes.
        bevy::light::CascadeShadowConfig::from(bevy::light::CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: 50.0,
            maximum_distance: 150.0,
            ..default()
        }),
        sun_transform(12.0),
    ));

    // A weak cool fill from the camera side lifts the shadowed faces of the
    // ships and enemies. No shadows: it must not compete with the sun.
    commands.spawn((
        FillLight,
        DirectionalLight {
            color: Color::srgb(0.48, 0.62, 0.88),
            illuminance: FILL_ILLUMINANCE,
            shadow_maps_enabled: false,
            ..default()
        },
        fill_transform(),
    ));

    if let Some(media) = media.as_mut() {
        let medium = media.add(ScatteringMedium::earth(256, 256));
        commands.spawn(Atmosphere::earth(medium));
    }
}

/// Updates the projection and fit distance when the window changes size.
fn sync_camera_window(
    mut resized: MessageReader<WindowResized>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut rig: ResMut<CameraRig>,
    mut cameras: Query<&mut Projection, With<SceneCamera>>,
) {
    if resized.read().count() == 0 {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };

    let aspect = window_aspect(window);
    rig.refit(aspect);
    for mut projection in &mut cameras {
        if let Projection::Perspective(perspective) = &mut *projection {
            perspective.aspect_ratio = aspect;
            perspective.fov = rig.fov;
        }
    }
}

/// Smooths the requested tilt and writes the camera transform.
fn apply_camera_tilt(
    time: Res<Time>,
    rig: Res<CameraRig>,
    mut tilt: ResMut<CameraTilt>,
    mut framing: ResMut<CameraFraming>,
    shake: Option<Res<ScreenShake>>,
    mut cameras: Query<&mut Transform, With<SceneCamera>>,
) {
    tilt.current_pitch_deg = smooth_pitch(
        tilt.current_pitch_deg,
        tilt.target_pitch_deg,
        time.delta_secs(),
    );
    framing.tick(time.delta_secs());
    let frame = framing.current();
    let pitch = (frame.pitch_deg + tilt.current_pitch_deg)
        .clamp(-MAX_FRAMING_PITCH_DEG - MAX_TILT_DEG, MAX_FRAMING_PITCH_DEG + MAX_TILT_DEG)
        .to_radians();
    let mut transform = framed_transform(rig.base_distance, pitch, frame.yaw_deg.to_radians(), frame.zoom);
    if let Some(shake) = shake {
        transform.translation += shake.offset(time.elapsed_secs()).extend(0.0);
    }
    for mut camera_transform in &mut cameras {
        *camera_transform = transform;
    }
}

/// Snap to the loaded level's section on load, and blend on section changes.
fn update_lighting_targets(
    level: Res<LevelData>,
    current: Option<Res<CurrentSection>>,
    mut lighting: ResMut<SceneLighting>,
    mut changes: MessageReader<SectionChanged>,
) {
    if !lighting.initialised
        && let Some(section) = current
            .as_ref()
            .and_then(|current| level.sections.get(current.0))
        {
            lighting.snap(LightingState::from_section(section));
        }

    for change in changes.read() {
        if let Some(section) = level.sections.get(change.0) {
            let target = LightingState::from_section(section);
            if level.biome.is_veyra() || change.0 == 0 && lighting.current.sun_elevation_deg < 0.0 {
                lighting.snap(target);
            } else {
                lighting.begin(target);
            }
        }
    }
}

pub(crate) fn cave_daylight(terrain: &TerrainProfile, x: f32) -> f32 {
    let depth = terrain
        .ceiling_ranges()
        .map(|(start, end)| (x - start).min(end - x))
        .fold(0.0, f32::max);
    let cover = smoothstep(depth / CAVE_DAYLIGHT_REACH);
    1.0 + (CAVE_DAYLIGHT - 1.0) * cover
}

/// Blends section lighting and attenuates daylight under the cave roof.
pub(crate) fn advance_scene_lighting(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    mut lighting: ResMut<SceneLighting>,
    storm: Option<Res<super::weather::Storm>>,
    mut suns: Query<(&mut DirectionalLight, &mut Transform), With<SunLight>>,
    mut fills: Query<&mut DirectionalLight, (With<FillLight>, Without<SunLight>)>,
    mut cameras: Query<
        (&mut DistanceFog, &mut AmbientLight, Option<&mut GeneratedEnvironmentMapLight>),
        With<SceneCamera>,
    >,
) {
    lighting.step(time.delta_secs());

    let state = lighting.current();
    let x = render_distance(clock.as_deref(), &fixed);
    let night = (-state.sun_elevation_deg / 16.0).clamp(0.0, 1.0);
    let daylight = (1.0 - 0.76 * night) * terrain
        .as_deref()
        .map_or(1.0, |terrain| cave_daylight(terrain, x));
    for (mut sun, mut transform) in &mut suns {
        sun.color = state.sun_color;
        sun.illuminance = SUN_ILLUMINANCE * daylight;
        *transform = sun_transform(state.sun_elevation_deg.abs());
    }

    for mut fill in &mut fills {
        fill.illuminance = FILL_ILLUMINANCE * (daylight + night * 0.94);
    }
    for (mut fog, mut ambient, environment) in &mut cameras {
        let color = state.fog_color.to_linear();
        let sun_glow = fog.directional_light_color.to_linear();
        fog.color = Color::linear_rgb(
            color.red * daylight,
            color.green * daylight,
            color.blue * daylight,
        );
        fog.directional_light_color = Color::LinearRgba(LinearRgba {
            alpha: 0.35 * daylight * if lighting.grade.is_some() { 0.3 } else { 1.0 },
            ..sun_glow
        });
        let shade = lighting.grade.map_or(Vec3::new(0.85, 0.63, 0.44), |climate| climate.ambient.truncate());
        ambient.color = Color::srgb(shade.x, shade.y, shade.z);
        ambient.brightness = AMBIENT_FILL_BRIGHTNESS * daylight.max(CAVE_AMBIENT_FLOOR);
        if let Some(mut environment) = environment
            && environment.intensity != daylight
        {
            environment.intensity = daylight;
        }
        let density = storm.as_deref().map_or(state.fog_density, |storm| {
            super::weather::gusty_fog_density(state.fog_density, storm.intensity, storm.gust)
        });
        match &mut fog.falloff {
            FogFalloff::ExponentialSquared { density: current } => *current = density,
            other => *other = FogFalloff::ExponentialSquared { density },
        }
    }
}

/// Tilts the camera while the sandstorm section is active.
fn tilt_on_section(
    level: Res<LevelData>,
    mut tilt: ResMut<CameraTilt>,
    mut framing: ResMut<CameraFraming>,
    mut changes: MessageReader<SectionChanged>,
) {
    for change in changes.read() {
        // Each section eases into its own framing, side-on by default.
        let frame = level
            .sections
            .get(change.0)
            .and_then(|section| section.camera)
            .unwrap_or_default();
        framing.set(frame, FRAMING_SECTION_SECS);
        let target = level
            .sections
            .get(change.0)
            .filter(|section| section.sandstorm)
            .map_or(0.0, |_| MAX_TILT_DEG);
        tilt.set_target(target);
    }
}

/// Wires the camera, lighting, gameplay materials and terrain.
pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            DesertSkyPlugin,
            super::graphics::GraphicsPlugin,
            super::terrain_blend::TerrainBlendPlugin,
            super::weather::WeatherPlugin,
            super::ground_dust::GroundDustPlugin,
            super::dirt::DirtPlugin,
            super::ship_shadow::ShipShadowPlugin,
            super::enemy_motion::EnemyMotionPlugin,
            super::wildlife::WildlifePlugin,
            super::tall_grass::TallGrassPlugin,
        ))
            .init_resource::<CameraRig>()
            .init_resource::<CameraTilt>()
            .init_resource::<CameraFraming>()
            .init_resource::<SceneLighting>()
            .init_resource::<GameplayMaterials>()
            // `WindowResized` comes from `WindowPlugin` and `SectionChanged`
            // from `LevelPlugin` in the real app; both registrations are
            // idempotent and make `ScenePlugin` usable on its own.
            .add_message::<WindowResized>()
            .add_message::<SectionChanged>()
            .add_message::<crate::level::terrain::TerrainRebuild>()
            .add_systems(
                Startup,
                (
                    setup_scene,
                    setup_gameplay_materials,
                    setup_terrain_materials,
                ),
            )
            .add_systems(
                Update,
                (
                    (sync_camera_window, apply_camera_tilt).chain(),
                    advance_scene_lighting,
                    update_lighting_targets.before(advance_scene_lighting).run_if(resource_exists::<LevelData>),
                    tilt_on_section.run_if(resource_exists::<LevelData>),
                    stream_terrain_chunks,
                    follow_terrain_chunks,
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilt_keeps_playfield_visible() {
        let fov = FOV_DEG.to_radians();
        let corners = [
            Vec3::new(-PLAY_HALF_W, -PLAY_HALF_H, 0.0),
            Vec3::new(PLAY_HALF_W, -PLAY_HALF_H, 0.0),
            Vec3::new(-PLAY_HALF_W, PLAY_HALF_H, 0.0),
            Vec3::new(PLAY_HALF_W, PLAY_HALF_H, 0.0),
        ];

        for aspect in [0.6, 1.2, 16.0 / 9.0, 7680.0 / 3240.0, 2.370_370_4] {
            let base = camera_distance(fov, aspect);
            for pitch_deg in [0.0, MAX_TILT_DEG, -MAX_TILT_DEG] {
                let pitch = pitch_deg.to_radians();
                let transform = tilted_transform(base, pitch);
                for corner in corners {
                    let ndc = project_ndc(&transform, fov, aspect, corner);
                    assert!(
                        ndc.x.abs() <= 1.0 + 1e-4 && ndc.y.abs() <= 1.0 + 1e-4,
                        "corner {corner:?} outside NDC ({ndc:?}) at aspect {aspect}, pitch {pitch_deg}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_framing_keeps_the_playfield_visible() {
        let fov = FOV_DEG.to_radians();
        let corners = [
            Vec3::new(-PLAY_HALF_W, -PLAY_HALF_H, 0.0),
            Vec3::new(PLAY_HALF_W, -PLAY_HALF_H, 0.0),
            Vec3::new(-PLAY_HALF_W, PLAY_HALF_H, 0.0),
            Vec3::new(PLAY_HALF_W, PLAY_HALF_H, 0.0),
        ];
        let pitch_max = MAX_FRAMING_PITCH_DEG + MAX_TILT_DEG;
        for aspect in [0.6, 1.2, 16.0 / 9.0, 7680.0 / 3240.0] {
            let base = camera_distance(fov, aspect);
            for pitch_deg in [0.0, pitch_max * 0.5, pitch_max, -pitch_max] {
                for yaw_deg in [0.0, MAX_FRAMING_YAW_DEG * 0.5, MAX_FRAMING_YAW_DEG, -MAX_FRAMING_YAW_DEG] {
                    for zoom in [1.0, MAX_FRAMING_ZOOM] {
                        let transform =
                            framed_transform(base, pitch_deg.to_radians(), yaw_deg.to_radians(), zoom);
                        for corner in corners {
                            let ndc = project_ndc(&transform, fov, aspect, corner);
                            assert!(
                                ndc.x.abs() <= 1.0 + 1e-4 && ndc.y.abs() <= 1.0 + 1e-4,
                                "corner {corner:?} outside NDC ({ndc:?}) at aspect {aspect}, pitch {pitch_deg}, yaw {yaw_deg}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn framing_eases_to_its_target_and_clamps() {
        let mut framing = CameraFraming::default();
        framing.set(Framing { pitch_deg: 40.0, yaw_deg: 6.0, zoom: 0.5 }, 2.0);
        assert_eq!(framing.target().pitch_deg, MAX_FRAMING_PITCH_DEG);
        assert_eq!(framing.target().zoom, 1.0);
        framing.tick(1.0);
        let half = framing.current();
        assert!(half.yaw_deg > 0.0 && half.yaw_deg < 6.0);
        framing.tick(1.5);
        assert_eq!(framing.current().yaw_deg, 6.0);
    }

    #[test]
    fn yaw_looks_ahead_along_the_flight() {
        let transform = framed_transform(40.0, 0.0, 8f32.to_radians(), 1.0);
        assert!(transform.translation.x < 0.0, "the camera swings behind the ship");
        assert!(transform.forward().x > 0.0, "and looks ahead to the right");
    }

    #[test]
    fn tilt_compensation_covers_the_shift() {
        let fov = FOV_DEG.to_radians();
        let aspect = 16.0 / 9.0;
        let base = camera_distance(fov, aspect);
        let pitch = MAX_TILT_DEG.to_radians();

        // The naive `base / cos(pitch)` compensation is not enough: the near
        // edge loses more depth than the distance gain.
        let naive = base / pitch.cos();
        let compensated = tilt_distance(base, pitch);
        assert!(compensated >= naive, "compensation should cover the tilt");
    }

    fn section(fog_density: f32, sandstorm: bool) -> SectionDef {
        SectionDef {
            name: "test".into(),
            start: 0.0,
            sun_elevation_deg: 20.0,
            sun_color: [1.0, 0.8, 0.6],
            fog_density,
            sandstorm,
            fog_color: None,
            camera: None,
        }
    }

    #[test]
    fn section_fog_color_overrides_default() {
        let mut grass = section(0.003, false);
        grass.fog_color = Some([0.78, 0.80, 0.74]);
        let state = LightingState::from_section(&grass);
        assert_eq!(state.fog_color, Color::srgb(0.78, 0.80, 0.74));
        assert_eq!(LightingState::from_section(&section(0.003, false)).fog_color, fog_color());
        let mut storm = section(0.02, true);
        storm.fog_color = Some([0.78, 0.80, 0.74]);
        assert_eq!(LightingState::from_section(&storm).fog_color, sandstorm_fog_color());
    }

    #[test]
    fn cave_light_fades_in_and_out_at_the_roof_edges() {
        let level = crate::level::data::parse_level(include_str!("../../assets/levels/desert.ron"))
            .expect("desert.ron should parse");
        let terrain = TerrainProfile::from_def(&level.terrain);
        let (start, end) = terrain.ceiling_ranges().next().expect("desert cave");
        let middle = (start + end) / 2.0;
        assert_eq!(cave_daylight(&terrain, start - 1.0), 1.0);
        assert_eq!(cave_daylight(&terrain, end + 1.0), 1.0);
        let inside = cave_daylight(&terrain, middle);
        let entering = cave_daylight(&terrain, start + CAVE_DAYLIGHT_REACH / 2.0);
        let leaving = cave_daylight(&terrain, end - CAVE_DAYLIGHT_REACH / 2.0);
        assert!(inside <= CAVE_DAYLIGHT + 1e-6 && entering > inside && entering < 1.0);
        assert!((entering - leaving).abs() < 1e-6);
    }

    #[test]
    fn sandstorm_fog_ramps_to_target_over_four_seconds() {
        let mut lighting = SceneLighting::default();
        lighting.snap(LightingState::from_section(&section(0.004, false)));
        lighting.begin(LightingState::from_section(&section(0.004, true)));

        lighting.step(2.0);
        let mid = lighting.current.fog_density;
        assert!(mid > 0.004 && mid < SANDSTORM_FOG_DENSITY, "mid-ramp density {mid}");

        lighting.step(1.9);
        assert!(lighting.current.fog_density < SANDSTORM_FOG_DENSITY, "still ramping at 3.9 s");

        lighting.step(0.2);
        assert!((lighting.current.fog_density - SANDSTORM_FOG_DENSITY).abs() < 1e-6);
        assert_eq!(lighting.current.fog_color, sandstorm_fog_color());
    }

    #[test]
    fn calm_sections_keep_three_second_blend() {
        let mut lighting = SceneLighting::default();
        lighting.snap(LightingState::from_section(&section(0.004, false)));
        lighting.begin(LightingState::from_section(&section(0.010, false)));
        lighting.step(3.01);
        assert!((lighting.current.fog_density - 0.010).abs() < 1e-6);
        assert_eq!(lighting.current.fog_color, fog_color());
    }

    #[test]
    fn sun_elevation_raises_the_light() {
        let low = sun_transform(5.0);
        let high = sun_transform(45.0);
        assert!(high.translation.y > low.translation.y);
    }
}

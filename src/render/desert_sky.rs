//! A distant sky with high clouds and lower dust lit by each section's sun.

use bevy::asset::embedded_asset;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::{RenderApp, render_resource::AsBindGroup};
use bevy::shader::ShaderRef;

use super::scene::{SceneLighting, advance_scene_lighting};
use super::weather::Storm;
use crate::level::biome::BiomeMap;
use crate::level::timeline::{LevelClock, render_distance};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct SkyMaterial {
    #[uniform(0)]
    sun_color: LinearRgba,
    #[uniform(0)]
    weather: Vec4,
    /// x: weather clock in seconds (frozen while paused).
    #[uniform(0)]
    clock: Vec4,
    /// x: how much of the savanna's clearer sky shows, 0..1.
    #[uniform(0)]
    palette: Vec4,
    /// x: how much of the machine planet's sky shows, 0..1.
    #[uniform(0)]
    machine: Vec4,
    /// That sky at the horizon, halfway up and overhead, and the sun's glow.
    #[uniform(0)]
    tones: [Vec4; 4],
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://space_shooter/render/desert_sky.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Resource)]
struct SkyHandle(Handle<SkyMaterial>);

/// Cloud drift accumulated over time, so a change in wind speed changes how
/// fast the clouds move instead of teleporting them.
#[derive(Resource, Default)]
struct CloudDrift(f32);

/// How far the clouds drift in `dt` seconds: slowly in calm air, about four
/// times as fast at full storm wind.
fn cloud_drift_step(wind: f32, dt: f32) -> f32 {
    (1.0 + wind * 3.0) * dt
}

/// The sky's weather uniform: sun elevation, storm intensity, wind and the
/// accumulated cloud drift.
fn sky_weather(sun_elevation_deg: f32, storm: &Storm, drift: f32) -> Vec4 {
    Vec4::new(sun_elevation_deg, storm.intensity, storm.wind, drift)
}

/// The sky's palette uniform: x is the savanna amount.
fn sky_palette(savanna: f32) -> Vec4 {
    Vec4::new(savanna, 0.0, 0.0, 0.0)
}

/// Savanna amount under the camera, which sits over level x `distance`.
fn sky_savanna(biome: &BiomeMap, distance: f32) -> f32 {
    biome.savanna_amount(distance)
}

fn spawn_sky(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    let material = materials.add(SkyMaterial {
        sun_color: LinearRgba::WHITE,
        weather: Vec4::ZERO,
        clock: Vec4::ZERO,
        palette: Vec4::ZERO,
        machine: Vec4::ZERO,
        tones: [Vec4::ZERO; 4],
    });
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(2400.0, 1200.0))),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(0.0, 0.0, -440.0),
        NotShadowCaster,
    ));
    commands.insert_resource(SkyHandle(material));
}

fn update_sky(
    time: Res<Time>,
    lighting: Res<SceneLighting>,
    level: Option<Res<crate::level::data::LevelData>>,
    terrain: Option<Res<crate::level::terrain::TerrainProfile>>,
    storm: Res<Storm>,
    mut drift: ResMut<CloudDrift>,
    sky: Res<SkyHandle>,
    biome: Option<Res<BiomeMap>>,
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    moon: Option<Res<crate::veyra::moon::MoonSky>>,
    presence: Option<Res<crate::machines::Presence>>,
    cameras: Query<(&Camera, &GlobalTransform), With<super::scene::SceneCamera>>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);
    let mut palette = sky_palette(sky_savanna(biome.as_deref().unwrap_or(BiomeMap::empty()), distance));
    palette.y = level.as_ref().is_some_and(|level| level.biome == crate::level::biome::Biome::Ocean) as u8 as f32;
    palette.z = if level.as_ref().is_some_and(|l| l.biome == crate::level::biome::Biome::Abyss) {
        1.
    } else {
        terrain.map_or(0., |profile| profile.dive)
    };
    if palette.z > 0. && palette.y == 0. { palette.w = clock.as_ref().map_or(0., |c| (c.t/240.).min(1.)); }
    let state = lighting.current();
    drift.0 += cloud_drift_step(storm.wind, time.delta_secs());
    let weather = sky_weather(state.sun_elevation_deg, &storm, drift.0);
    let caldera = level.as_ref().is_some_and(|l| l.biome == crate::level::biome::Biome::Caldera);
    let age = clock.as_ref().map_or(0., |c| c.t);
    if caldera && age < 3. {
        palette.z = 1.;
        palette.w = 1.;
    }
    let orbit = level.as_ref().is_some_and(|l| l.biome == crate::level::biome::Biome::Orbit);
    let lunar = level.as_ref().is_some_and(|l| l.biome == crate::level::biome::Biome::Moon);
    let world = if lunar { 3. } else if orbit { 2. } else { caldera as u8 as f32 };
    let mut burst = 0.0;
    if lunar {
        // The sky draws the moon. In the fight it sits exactly where the
        // play plane puts its body, so the limb carries the batteries.
        let (mut centre, mut radius) = moon_approach(age);
        let moon = moon.as_deref().copied().unwrap_or_default();
        if moon.arrive > 0.
            && let Some((target, size)) = cameras.iter().next().and_then(|(camera, at)| {
                let view = camera.logical_viewport_size()?;
                let screen = |p: Vec2| {
                    camera.world_to_viewport(at, p.extend(0.)).ok().map(|px| {
                        Vec2::new((px.x - view.x * 0.5) / view.y, (view.y * 0.5 - px.y) / view.y)
                    })
                };
                let c = screen(moon.centre)?;
                Some((c, screen(moon.centre + Vec2::Y * moon.radius)?.distance(c)))
            })
        {
            let k = moon.arrive * moon.arrive * (3. - 2. * moon.arrive);
            centre = centre.lerp(target, k);
            radius += (size - radius) * k;
        }
        palette = Vec4::new(centre.x, centre.y, radius, moon.crack);
        burst = moon.burst;
    }
    let clock = Vec4::new(storm.clock, world, age, burst);
    let sun_color = state.sun_color.to_linear();
    let machine = Vec4::X * presence.map_or(0.0, |presence| presence.0);
    let tones = lighting.grade.map_or([Vec4::ZERO; 4], |air| [air.low, air.mid, air.top, air.glow]);
    if materials
        .get(&sky.0)
        .is_some_and(|m| {
            m.sun_color != sun_color
                || m.weather != weather
                || m.clock != clock
                || m.palette != palette
                || m.machine != machine
                || m.tones != tones
        })
        && let Some(mut material) = materials.get_mut(&sky.0)
    {
        material.sun_color = sun_color;
        material.weather = weather;
        material.clock = clock;
        material.palette = palette;
        material.machine = machine;
        material.tones = tones;
    }
}

/// Where the sky puts the moon before the fight, in units of screen height
/// from the centre: ahead and growing, then sinking below as the flight
/// skims its surface.
fn moon_approach(age: f32) -> (Vec2, f32) {
    const KEYS: [(f32, Vec2, f32); 6] = [
        (0., Vec2::new(0.5, 0.14), 0.23),
        (55., Vec2::new(0.56, 0.12), 0.33),
        (115., Vec2::new(0.7, 0.02), 0.6),
        (162., Vec2::new(0.74, 0.), 0.7),
        (192., Vec2::new(0.3, -4.6), 4.2),
        (240., Vec2::new(0.28, -4.66), 4.25),
    ];
    let mut prev = KEYS[0];
    for key in KEYS {
        if age <= key.0 {
            let u = ((age - prev.0) / (key.0 - prev.0).max(1e-3)).clamp(0., 1.);
            let u = u * u * (3. - 2. * u);
            return (prev.1.lerp(key.1, u), prev.2 + (key.2 - prev.2) * u);
        }
        prev = key;
    }
    (prev.1, prev.2)
}

pub(super) struct DesertSkyPlugin;

impl Plugin for DesertSkyPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(RenderApp).is_none() {
            return;
        }
        embedded_asset!(app, "desert_sky.wesl");
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default())
            .init_resource::<CloudDrift>()
            .add_systems(Startup, spawn_sky)
            .add_systems(
                Update,
                update_sky
                    .after(advance_scene_lighting)
                    .run_if(resource_exists::<Storm>)
                    .run_if(not(in_state(crate::state::AppState::Paused)))
                    .run_if(resource_exists::<SkyHandle>),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::weather::Storm;

    #[test]
    fn sky_palette_carries_savanna_amount() {
        assert_eq!(sky_palette(0.4).x, 0.4);
        assert_eq!(sky_palette(0.0), Vec4::ZERO);
    }

    #[test]
    fn sky_follows_camera_biome() {
        use crate::level::biome::{Biome, BiomeMap};
        let mut map = BiomeMap::default();
        map.push(1000.0, Biome::Savanna);
        assert_eq!(sky_savanna(&map, 900.0), 0.0);
        assert!((sky_savanna(&map, 1300.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn sky_weather_carries_wind() {
        let storm = Storm { intensity: 0.5, gust: 0.8, wind: 0.4, clock: 0.0 };
        assert_eq!(sky_weather(20.0, &storm, 3.0), Vec4::new(20.0, 0.5, 0.4, 3.0));
    }

    #[test]
    fn cloud_drift_speeds_up_with_wind_without_jumping() {
        let calm = cloud_drift_step(0.0, 1.0);
        let windy = cloud_drift_step(1.0, 1.0);
        assert!(calm > 0.0);
        assert!(windy > 2.0 * calm, "wind makes the clouds race");
        // The drift is integrated, so a sudden gust only changes the speed.
        assert!(cloud_drift_step(1.0, 1.0 / 60.0) < 0.1);
    }
}

//! A distant sky with high clouds and lower dust lit by each section's sun.

use bevy::asset::embedded_asset;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::{RenderApp, render_resource::AsBindGroup};
use bevy::shader::ShaderRef;

use super::scene::{SceneLighting, advance_scene_lighting};
use super::weather::Storm;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct SkyMaterial {
    #[uniform(0)]
    sun_color: LinearRgba,
    #[uniform(0)]
    weather: Vec4,
    /// x: weather clock in seconds (frozen while paused).
    #[uniform(0)]
    clock: Vec4,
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

fn spawn_sky(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    let material = materials.add(SkyMaterial {
        sun_color: LinearRgba::WHITE,
        weather: Vec4::ZERO,
        clock: Vec4::ZERO,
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
    storm: Res<Storm>,
    mut drift: ResMut<CloudDrift>,
    sky: Res<SkyHandle>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    let state = lighting.current();
    drift.0 += cloud_drift_step(storm.wind, time.delta_secs());
    let weather = sky_weather(state.sun_elevation_deg, &storm, drift.0);
    let clock = Vec4::new(storm.clock, 0.0, 0.0, 0.0);
    let sun_color = state.sun_color.to_linear();
    if materials
        .get(&sky.0)
        .is_some_and(|m| m.sun_color != sun_color || m.weather != weather || m.clock != clock)
        && let Some(mut material) = materials.get_mut(&sky.0)
    {
        material.sun_color = sun_color;
        material.weather = weather;
        material.clock = clock;
    }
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

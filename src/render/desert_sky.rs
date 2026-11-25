//! A distant sky with high clouds and lower dust lit by each section's sun.

use bevy::asset::embedded_asset;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::{RenderApp, render_resource::AsBindGroup};
use bevy::shader::ShaderRef;

use super::scene::{SceneLighting, advance_scene_lighting};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct SkyMaterial {
    #[uniform(0)]
    sun_color: LinearRgba,
    #[uniform(0)]
    weather: Vec4,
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

fn spawn_sky(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    let material = materials.add(SkyMaterial {
        sun_color: LinearRgba::WHITE,
        weather: Vec4::ZERO,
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
    lighting: Res<SceneLighting>,
    sky: Res<SkyHandle>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    let state = lighting.current();
    let dust = ((state.fog_density - 0.01) / 0.04).clamp(0.0, 1.0);
    let weather = Vec4::new(state.sun_elevation_deg, dust, 0.0, 0.0);
    let sun_color = state.sun_color.to_linear();
    if materials
        .get(&sky.0)
        .is_some_and(|m| m.sun_color != sun_color || m.weather != weather)
        && let Some(mut material) = materials.get_mut(&sky.0)
    {
        material.sun_color = sun_color;
        material.weather = weather;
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
            .add_systems(Startup, spawn_sky)
            .add_systems(
                Update,
                update_sky
                    .after(advance_scene_lighting)
                    .run_if(resource_exists::<SkyHandle>),
            );
    }
}

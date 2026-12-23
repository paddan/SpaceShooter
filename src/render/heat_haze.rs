//! Heat haze: a post-process that shimmers pixels behind the gameplay plane.
//!
//! The pass runs in [`Core3dSystems::EarlyPostProcess`], on the HDR image and
//! before bloom and tonemapping. It reads the camera's main depth texture and
//! only distorts pixels whose depth is more than [`PLANE_MARGIN`] units behind
//! the `z = 0` plane, so bullets, ships and the playable ground row never
//! shimmer. It is switched off during the sandstorm, when the fog takes over.

use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::FullscreenShader;
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::extract_component::{
    ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
    UniformComponentPlugin,
};
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_2d_multisampled, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::{
    ExtractedView, Msaa, ViewDepthStencilTexture, ViewTarget, prepare_view_targets,
};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};

use super::scene::{CameraFraming, CameraRig, CameraTilt, SceneCamera, SceneLighting, plane_far_depth};

/// UV offset amplitude of the shimmer.
pub const HAZE_STRENGTH: f32 = 0.002;
/// Pixels must lie this many world units behind the plane to shimmer.
pub const PLANE_MARGIN: f32 = 1.0;
/// Near plane of the scene camera; must match `setup_scene`.
pub const CAMERA_NEAR: f32 = 0.1;

/// Haze strength for the current weather: none in a sandstorm.
pub fn haze_strength(sandstorm: bool) -> f32 {
    if sandstorm { 0.0 } else { HAZE_STRENGTH }
}

/// Reverse-Z depth threshold: pixels with a smaller depth than this are more
/// than [`PLANE_MARGIN`] behind the plane at `distance` from the camera.
pub fn behind_plane_depth(near: f32, distance: f32) -> f32 {
    near / (distance + PLANE_MARGIN).max(near)
}

/// Per-camera haze settings, extracted and uploaded as a uniform each frame.
#[derive(Component, Debug, Default, Clone, Copy, ExtractComponent, ShaderType)]
#[extract_app(RenderApp)]
pub struct HeatHaze {
    pub strength: f32,
    pub behind_depth: f32,
    pub time: f32,
    pub _padding: f32,
}

/// Writes strength, depth threshold and time onto the scene camera.
fn update_heat_haze(
    time: Res<Time>,
    rig: Res<CameraRig>,
    tilt: Res<CameraTilt>,
    framing: Option<Res<CameraFraming>>,
    lighting: Res<SceneLighting>,
    mut cameras: Query<&mut HeatHaze, With<SceneCamera>>,
) {
    // The whole playfield, including its far corner under a framed camera,
    // must stay in front of the haze threshold.
    let frame = framing.map(|framing| framing.current()).unwrap_or_default();
    let distance = plane_far_depth(
        rig.base_distance,
        (frame.pitch_deg + tilt.current_pitch_deg).to_radians(),
        frame.yaw_deg.to_radians(),
        frame.zoom,
    );
    for mut haze in &mut cameras {
        // Straight walls would wobble like jelly, so the machine planet's cold
        // air does not shimmer.
        haze.strength = haze_strength(lighting.current().sandstorm) * f32::from(lighting.grade.is_none());
        haze.behind_depth = behind_plane_depth(CAMERA_NEAR, distance);
        haze.time = time.elapsed_secs_wrapped();
    }
}

/// Adds the heat-haze pass. Main-world parts work headless; the render parts
/// only install when a [`RenderApp`] exists.
pub struct HeatHazePlugin;

impl Plugin for HeatHazePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, update_heat_haze);

        if app.get_sub_app(RenderApp).is_none() {
            return;
        }
        embedded_asset!(app, "heat_haze.wesl");
        app.add_plugins((
            ExtractComponentPlugin::<HeatHaze>::default(),
            UniformComponentPlugin::<HeatHaze>::default(),
        ));

        let render_app = app.sub_app_mut(RenderApp);
        render_app
            .init_resource::<SpecializedRenderPipelines<HeatHazePipeline>>()
            .add_systems(RenderStartup, init_heat_haze_pipeline)
            .add_systems(
                Render,
                (
                    prepare_heat_haze_pipelines.in_set(RenderSystems::Prepare),
                    allow_depth_sampling
                        .in_set(RenderSystems::PrepareViews)
                        .after(prepare_view_targets)
                        .ambiguous_with_all(),
                ),
            )
            .add_systems(Core3d, heat_haze_pass.in_set(Core3dSystems::EarlyPostProcess));
    }
}

#[derive(Resource)]
struct HeatHazePipeline {
    layout: BindGroupLayoutDescriptor,
    layout_msaa: BindGroupLayoutDescriptor,
    sampler: Sampler,
    fullscreen_shader: FullscreenShader,
    fragment_shader: Handle<Shader>,
}

#[derive(PartialEq, Eq, Hash, Clone, Copy)]
struct HeatHazeKey {
    target_format: TextureFormat,
    samples: u32,
}

impl SpecializedRenderPipeline for HeatHazePipeline {
    type Key = HeatHazeKey;

    fn specialize(&self, key: Self::Key) -> RenderPipelineDescriptor {
        let multisampled = key.samples > 1;
        let layout = if multisampled { &self.layout_msaa } else { &self.layout };
        let mut shader_defs = Vec::new();
        if multisampled {
            shader_defs.push("MULTISAMPLED".into());
        }
        RenderPipelineDescriptor {
            label: Some("heat_haze_pipeline".into()),
            layout: vec![layout.clone()],
            vertex: self.fullscreen_shader.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.fragment_shader.clone(),
                shader_defs,
                targets: vec![Some(ColorTargetState {
                    format: key.target_format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

fn init_heat_haze_pipeline(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    fullscreen_shader: Res<FullscreenShader>,
    asset_server: Res<AssetServer>,
) {
    let entries = |depth| {
        BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                depth,
                uniform_buffer::<HeatHaze>(true),
            ),
        )
    };
    let layout = BindGroupLayoutDescriptor::new(
        "heat_haze_layout",
        &entries(texture_2d(TextureSampleType::Float { filterable: false })),
    );
    let layout_msaa = BindGroupLayoutDescriptor::new(
        "heat_haze_layout_msaa",
        &entries(texture_2d_multisampled(TextureSampleType::Float {
            filterable: false,
        })),
    );
    let sampler = render_device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..default()
    });
    commands.insert_resource(HeatHazePipeline {
        layout,
        layout_msaa,
        sampler,
        fullscreen_shader: fullscreen_shader.clone(),
        fragment_shader: load_embedded_asset!(asset_server.as_ref(), "heat_haze.wesl"),
    });
}

#[derive(Component)]
struct HeatHazePipelineId(CachedRenderPipelineId);

fn prepare_heat_haze_pipelines(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<HeatHazePipeline>>,
    pipeline: Option<Res<HeatHazePipeline>>,
    views: Query<(Entity, &ExtractedView, &Msaa), With<HeatHaze>>,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    for (entity, view, msaa) in &views {
        let id = pipelines.specialize(
            &pipeline_cache,
            &pipeline,
            HeatHazeKey {
                target_format: view.target_format,
                samples: msaa.samples(),
            },
        );
        commands.entity(entity).insert(HeatHazePipelineId(id));
    }
}

/// The pass samples the main depth texture, which needs `TEXTURE_BINDING`.
fn allow_depth_sampling(mut cameras: Query<&mut Camera3d, With<HeatHaze>>) {
    for mut camera in &mut cameras {
        camera.depth_texture_usages.0 |= TextureUsages::TEXTURE_BINDING.bits();
    }
}

fn heat_haze_pass(
    view: ViewQuery<(
        &ViewTarget,
        &ViewDepthStencilTexture,
        &HeatHaze,
        &DynamicUniformIndex<HeatHaze>,
        &HeatHazePipelineId,
        &Msaa,
    )>,
    haze_pipeline: Option<Res<HeatHazePipeline>>,
    pipeline_cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<HeatHaze>>,
    mut ctx: RenderContext,
) {
    let (view_target, depth, haze, uniform_index, pipeline_id, msaa) = view.into_inner();
    if haze.strength <= 0.0 {
        return;
    }
    let Some(haze_pipeline) = haze_pipeline else {
        return;
    };
    let Some(pipeline) = pipeline_cache.get_render_pipeline(pipeline_id.0) else {
        return;
    };
    let Some(uniform_binding) = uniforms.uniforms().binding() else {
        return;
    };
    let Some(depth_view) = depth.attachment.depth_stencil_views().depth_only_view() else {
        return;
    };

    let post_process = view_target.post_process_write();
    let layout = if msaa.samples() > 1 {
        &haze_pipeline.layout_msaa
    } else {
        &haze_pipeline.layout
    };
    let bind_group = ctx.render_device().create_bind_group(
        Some("heat_haze_bind_group"),
        &pipeline_cache.get_bind_group_layout(layout),
        &BindGroupEntries::sequential((
            post_process.source,
            &haze_pipeline.sampler,
            depth_view,
            uniform_binding,
        )),
    );

    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("heat_haze_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post_process.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group, &[uniform_index.index()]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framed_playfield_never_shimmers() {
        use crate::core::camera_fit::camera_distance;
        use crate::core::{PLAY_HALF_H, PLAY_HALF_W};
        use crate::render::scene::{
            FOV_DEG, MAX_FRAMING_PITCH_DEG, MAX_FRAMING_YAW_DEG, MAX_FRAMING_ZOOM, MAX_TILT_DEG,
            framed_transform,
        };
        let base = camera_distance(FOV_DEG.to_radians(), 16.0 / 9.0);
        let pitch_max = MAX_FRAMING_PITCH_DEG + MAX_TILT_DEG;
        for pitch in [0.0, pitch_max, -pitch_max] {
            for yaw in [0.0, MAX_FRAMING_YAW_DEG, -MAX_FRAMING_YAW_DEG] {
                for zoom in [1.0, MAX_FRAMING_ZOOM] {
                    let (p, y) = (f32::to_radians(pitch), f32::to_radians(yaw));
                    let camera = framed_transform(base, p, y, zoom);
                    let threshold = behind_plane_depth(CAMERA_NEAR, plane_far_depth(base, p, y, zoom));
                    for corner in [
                        Vec3::new(-PLAY_HALF_W, -PLAY_HALF_H, 0.0),
                        Vec3::new(PLAY_HALF_W, -PLAY_HALF_H, 0.0),
                        Vec3::new(-PLAY_HALF_W, PLAY_HALF_H, 0.0),
                        Vec3::new(PLAY_HALF_W, PLAY_HALF_H, 0.0),
                    ] {
                        let depth = (corner - camera.translation).dot(*camera.forward());
                        assert!(
                            CAMERA_NEAR / depth > threshold,
                            "corner {corner:?} would shimmer at pitch {pitch}, yaw {yaw}, zoom {zoom}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn haze_strength_off_in_sandstorm() {
        assert!((haze_strength(false) - HAZE_STRENGTH).abs() < 1e-9);
        assert_eq!(haze_strength(true), 0.0);
    }

    #[test]
    fn behind_plane_threshold_is_past_the_plane() {
        // Reverse-Z: depth = near / view distance. Pixels behind the plane
        // have a smaller depth than the threshold.
        let near = 0.1;
        let distance = 40.0;
        let threshold = behind_plane_depth(near, distance);
        let plane_depth = near / distance;
        let far_dune = near / (distance + 20.0);
        assert!(threshold < plane_depth, "plane itself must not shimmer");
        assert!(far_dune < threshold, "distant dunes must shimmer");
    }
}

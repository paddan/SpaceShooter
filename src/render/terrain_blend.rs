//! The terrain material: the standard sand material with a second, grass
//! texture that the vertex colour's alpha (the savanna amount) blends in.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// The ground material used by every terrain chunk.
pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainBlend>;

/// Grass layered over the base material by vertex alpha.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct TerrainBlend {
    /// Grass tint (linear RGB) multiplied into the grass texture.
    #[uniform(100)]
    pub grass_tint: LinearRgba,
    #[texture(101)]
    #[sampler(102)]
    pub grass: Option<Handle<Image>>,
    /// Ocean blend, wave time and daylight.
    #[uniform(103)]
    pub sea: Vec4,
    /// x: how much of the machine planet's poisoned ground shows.
    #[uniform(104)]
    pub machine: Vec4,
}

impl MaterialExtension for TerrainBlend {
    fn fragment_shader() -> ShaderRef {
        "embedded://space_shooter/render/terrain_blend.wesl".into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://space_shooter/render/terrain_blend.wesl".into()
    }
}

/// Registers the terrain material where there is a renderer.
pub struct TerrainBlendPlugin;

impl Plugin for TerrainBlendPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(RenderApp).is_none() {
            return;
        }
        embedded_asset!(app, "terrain_blend.wesl");
        app.add_plugins(MaterialPlugin::<TerrainMaterial>::default());
    }
}

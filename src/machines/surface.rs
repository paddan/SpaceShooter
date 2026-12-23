//! The materials of the machine planet and the air they are seen through.

use bevy::asset::embedded_asset;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

use super::climate::Climate;
use super::skin;

pub type MachineMaterial = ExtendedMaterial<StandardMaterial, Surface>;

/// What the surface shader adds to a standard material.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default, PartialEq)]
#[bind_group_data(Beamed)]
pub struct Surface {
    /// rgb: colour of the air. a: how fast it thickens with depth.
    #[uniform(100)]
    pub haze: Vec4,
    /// x: share of the rim light. y: of the key light. z: height of the
    /// ground mist. w: its strength.
    #[uniform(100)]
    pub look: Vec4,
    /// rgb: the light along every edge. a: strength of the key light.
    #[uniform(100)]
    pub rim: Vec4,
    /// rgb: light from below.
    #[uniform(100)]
    pub under: Vec4,
    /// Can be drawn with parts missing.
    pub beamed: bool,
}

/// Picks the shader variant that leaves blocks out. A shader that may do so
/// costs a fifth of the frame rate when the whole landscape uses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Beamed(bool);

impl From<&Surface> for Beamed {
    fn from(surface: &Surface) -> Self {
        Self(surface.beamed)
    }
}

impl MaterialExtension for Surface {
    fn fragment_shader() -> ShaderRef {
        "embedded://space_shooter/machines/surface.wesl".into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://space_shooter/machines/surface.wesl".into()
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.0
            && let Some(fragment) = descriptor.fragment.as_mut()
        {
            fragment.shader_defs.push("BEAMED".into());
        }
        Ok(())
    }
}

/// Smoke rising from a stack.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Vapour {
    #[uniform(0)]
    pub color: Vec4,
    /// x: lean at the top. y: speed. z: width at the mouth. w: at the top.
    #[uniform(0)]
    pub shape: Vec4,
}

impl Material for Vapour {
    fn fragment_shader() -> ShaderRef {
        "embedded://space_shooter/machines/vapour.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// Which material a piece is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stuff {
    /// Machines in the play plane: no haze, a strong rim.
    Unit,
    /// Machines in the landscape.
    Works,
    /// Walls the makers left behind.
    Stone,
    /// What they carved in one piece: statues and columns.
    Rock,
    /// Light shafts and holograms; vertex alpha is their opacity.
    Beam,
    Smoke,
}

/// The shared materials.
#[derive(Resource, Clone)]
pub struct Kit {
    unit: Handle<MachineMaterial>,
    struck: Handle<MachineMaterial>,
    /// A boss is hit all the time, so it only shimmers.
    grazed: Handle<MachineMaterial>,
    /// Armour on its way in or out.
    beamed: Handle<MachineMaterial>,
    works: Handle<MachineMaterial>,
    stone: Handle<MachineMaterial>,
    rock: Handle<MachineMaterial>,
    beam: Handle<StandardMaterial>,
    smoke: Handle<Vapour>,
}

impl Kit {
    /// Gives `entity` its mesh and the material for `stuff`. Only pieces near
    /// the play plane are worth a `shadow`.
    pub fn dress(&self, entity: &mut EntityCommands, stuff: Stuff, mesh: Handle<Mesh>, shadow: bool) {
        entity.insert(Mesh3d(mesh));
        if !shadow {
            entity.insert(bevy::light::NotShadowCaster);
        }
        match stuff {
            Stuff::Unit => entity.insert(MeshMaterial3d(self.unit.clone())),
            Stuff::Works => entity.insert(MeshMaterial3d(self.works.clone())),
            Stuff::Stone => entity.insert(MeshMaterial3d(self.stone.clone())),
            Stuff::Rock => entity.insert(MeshMaterial3d(self.rock.clone())),
            Stuff::Beam => entity.insert(MeshMaterial3d(self.beam.clone())),
            Stuff::Smoke => entity.insert(MeshMaterial3d(self.smoke.clone())),
        };
    }

    /// The material of a war machine, which glows for a moment when `hit`.
    pub fn plating(&self, hit: bool, boss: bool) -> &Handle<MachineMaterial> {
        match (hit, boss) {
            (false, _) => &self.unit,
            (true, false) => &self.struck,
            (true, true) => &self.grazed,
        }
    }

    /// The material of a war machine of which `missing` parts in 255 are not
    /// there.
    pub fn beamed(&self, missing: u32) -> &Handle<MachineMaterial> {
        if missing == 0 { &self.unit } else { &self.beamed }
    }

    /// Fills the landscape with air of this colour and density, and lights
    /// everything as the climate does.
    pub fn set_air(&self, materials: &mut Assets<MachineMaterial>, air: Vec4, climate: &Climate) {
        let clear = Vec4::ZERO;
        for (handle, haze) in [
            (&self.unit, clear),
            (&self.struck, clear),
            (&self.grazed, clear),
            (&self.beamed, clear),
            (&self.works, air),
            (&self.stone, air),
            (&self.rock, air),
        ] {
            let wanted = |now: &Surface| Surface { haze, rim: climate.rim, under: climate.under, ..now.clone() };
            if materials.get(handle).is_some_and(|m| m.extension != wanted(&m.extension))
                && let Some(mut material) = materials.get_mut(handle)
            {
                material.extension = wanted(&material.extension);
            }
        }
    }
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut machines: ResMut<Assets<MachineMaterial>>,
    mut standard: ResMut<Assets<StandardMaterial>>,
    mut vapours: ResMut<Assets<Vapour>>,
) {
    // `tiles` scales the pattern: a hall has larger panels than a drone.
    let mut surface = |skin: skin::Skin, metallic: f32, tiles: f32| {
        let arm = images.add(skin.surface);
        StandardMaterial {
            base_color_texture: Some(images.add(skin.color)),
            normal_map_texture: Some(images.add(skin.normal)),
            metallic_roughness_texture: Some(arm),
            metallic,
            perceptual_roughness: 1.,
            fog_enabled: false,
            uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(tiles)),
            ..default()
        }
    };
    let armour = surface(skin::armour(), 0.6, 1.);
    let struck = StandardMaterial { emissive: LinearRgba::rgb(1.5, 1.6, 1.75), ..armour.clone() };
    let grazed = StandardMaterial { emissive: LinearRgba::rgb(0.045, 0.048, 0.054), ..armour.clone() };
    let cladding = surface(skin::cladding(), 0.55, 0.3);
    let masonry = surface(skin::masonry(), 0., 0.62);
    let rock = surface(skin::rock(), 0., 0.4);
    let bright = Vec4::new(1., 1., 0., 0.);
    let beamed = machines.add(MachineMaterial {
        base: armour.clone(),
        extension: Surface { look: bright, beamed: true, ..default() },
    });
    let mut add = |base: &StandardMaterial, look: Vec4| {
        machines.add(MachineMaterial {
            base: base.clone(),
            extension: Surface { look, ..default() },
        })
    };
    commands.insert_resource(Kit {
        unit: add(&armour, bright),
        beamed,
        grazed: add(&grazed, bright),
        struck: add(&struck, bright),
        works: add(&cladding, Vec4::new(0.218, 0.16, -7., 0.7)),
        stone: add(&masonry, Vec4::new(0.091, 0.18, -7., 0.7)),
        rock: add(&rock, Vec4::new(0.091, 0.18, -7., 0.7)),
        beam: standard.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Add,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        }),
        smoke: vapours.add(Vapour {
            color: Vec4::new(0.17, 0.185, 0.19, 0.6),
            shape: Vec4::new(0.24, 0.55, 0.045, 0.24),
        }),
    });
}

pub fn register(app: &mut App) {
    embedded_asset!(app, "surface.wesl");
    embedded_asset!(app, "vapour.wesl");
    app.add_plugins((
        MaterialPlugin::<MachineMaterial>::default(),
        MaterialPlugin::<Vapour>::default(),
    ))
    .add_systems(Startup, setup);
}

//! Tall savanna grass: dense, waist-high blades instead of a lawn.
//!
//! The grass is built from a few procedural patch meshes, each a few units
//! wide and full of tapered, curved blades shaded from a dark violet base to
//! mint tips. Patches are laid out in rows along the level as
//! [`SceneryProp`]s, so they scroll, wrap, rest on the ground and show only
//! over savanna ground exactly like the other props (see
//! [`crate::render::models`]). A short, sparse row stands just in front of
//! the gameplay plane, the tallest rows just behind it: low flying and the
//! poachers' hiding happen in the grass. Every patch sways on its own phase.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::level::biome::{Biome, BiomeMap};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::render::graphics::{GraphicsSettings, VisualStyle};
use crate::render::models::{PropBiome, SCENERY_RECYCLE, SceneryProp};
use crate::render::terrain_mesh::terrain_height;
use crate::render::weather::Storm;

/// Width of one patch along the level.
pub const PATCH_WIDTH: f32 = 4.0;
/// Number of distinct patch meshes.
pub const PATCH_VARIANTS: usize = 4;
/// Blades in one patch.
pub const BLADES_PER_PATCH: usize = 150;

/// One row of grass patches at a depth band.
#[derive(Debug, Clone, Copy)]
pub struct GrassRow {
    /// Depth band (z), negative is behind the gameplay plane.
    pub z: (f32, f32),
    /// Height scale band applied to the patch mesh.
    pub height: (f32, f32),
    /// Distance between patch centres.
    pub step: f32,
    /// Footprint scale of each patch; far rows use wider patches.
    pub spread: f32,
}

/// The rows, front to back. The foreground rows fill the ground below the
/// fight; the row just in front of the plane masks the smaller
/// creatures in patches; the rows behind the plane are the tall ones,
/// and wider patches carry the grass out towards the horizon.
pub const GRASS_ROWS: [GrassRow; 13] = [
    GrassRow { z: (12.0, 16.0), height: (1.3, 1.8), step: 3.0, spread: 1.5 },
    GrassRow { z: (9.0, 12.0), height: (1.2, 1.7), step: 3.0, spread: 1.35 },
    GrassRow { z: (6.6, 9.0), height: (1.1, 1.5), step: 3.0, spread: 1.2 },
    GrassRow { z: (4.4, 6.6), height: (1.0, 1.3), step: 2.8, spread: 1.1 },
    GrassRow { z: (2.6, 4.4), height: (0.85, 1.1), step: 2.8, spread: 1.0 },
    // Broken cover in front of the herd hides small bodies between leaps.
    GrassRow { z: (0.9, 2.2), height: (1.24, 1.94), step: 5.5, spread: 1.32 },
    GrassRow { z: (-1.2, -0.3), height: (1.25, 1.7), step: 3.0, spread: 1.0 },
    GrassRow { z: (-3.0, -1.5), height: (1.4, 1.9), step: 3.0, spread: 1.0 },
    GrassRow { z: (-5.5, -3.0), height: (1.5, 2.0), step: 3.0, spread: 1.1 },
    GrassRow { z: (-9.0, -5.5), height: (1.5, 2.1), step: 3.4, spread: 1.3 },
    GrassRow { z: (-14.0, -9.0), height: (1.6, 2.2), step: 5.0, spread: 1.8 },
    GrassRow { z: (-24.0, -14.0), height: (1.8, 2.4), step: 7.0, spread: 2.6 },
    GrassRow { z: (-40.0, -24.0), height: (2.0, 2.8), step: 10.0, spread: 3.6 },
];

/// A grass patch; `phase` decorrelates its sway.
#[derive(Component, Debug, Clone, Copy)]
pub struct TallGrass {
    pub phase: f32,
    /// Fixed turn around the vertical axis, so patches don't repeat.
    pub yaw: f32,
    /// Which of the patch meshes it shows.
    pub variant: usize,
}

/// The shared grass meshes and material.
#[derive(Resource, Debug, Clone)]
pub struct GrassAssets {
    /// By [`VisualStyle`]: the crop, then the wild grass.
    meshes: [[Handle<Mesh>; PATCH_VARIANTS]; 2],
    material: Handle<StandardMaterial>,
}

impl GrassAssets {
    fn mesh(&self, style: VisualStyle, variant: usize) -> Mesh3d {
        Mesh3d(self.meshes[usize::from(!style.is_modern())][variant].clone())
    }
}

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

/// Positions, normals, colours and indices of one patch of blades. The
/// patch rests on y = 0 and spans [`PATCH_WIDTH`] around x = 0.
///
/// In the modern style nobody has harvested this field for an age. The same
/// blades stand as a dead crop: straight, bleached and heavy at the ear, with
/// the poison they were fed still showing in a few of them.
pub fn patch_geometry(seed: u32, style: VisualStyle) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 4]>, Vec<u32>) {
    const SEGMENTS: usize = 4;
    let mut rng = Rng(seed.wrapping_mul(2_654_435_761).wrapping_add(1));
    let (mut positions, mut normals, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let linear = |r: f32, g: f32, b: f32| Vec3::from_array(Color::srgb(r, g, b).to_linear().to_f32_array_no_alpha());
    let crop = style.is_modern();
    let base = if crop { linear(0.075, 0.085, 0.065) } else { linear(0.12, 0.07, 0.24) };
    for _ in 0..BLADES_PER_PATCH {
        let root = Vec3::new(rng.range(-0.5, 0.5) * PATCH_WIDTH, 0.0, rng.range(-1.0, 1.0));
        // Shared variation within a tussock keeps the field from reading as a flat wall.
        let tuft = (root.x * 2.4 + seed as f32 + root.z).cos();
        let height = rng.range(0.6, 1.45) * (0.83 + 0.17 * tuft);
        let width = rng.range(0.05, 0.09);
        let lean = rng.range(-0.45, 0.45);
        let yaw = rng.range(-0.9, 0.9);
        let side = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let bend = Vec3::new(lean, 0.0, rng.range(-0.15, 0.15));
        // Alternate cool blade tips and pale seed heads.
        let kind = ((rng.next() * 1.7 + seed as f32 + tuft).floor() as i32).rem_euclid(4);
        let tip = match kind {
            0 if crop => linear(0.47, 0.45, 0.33),
            1 if crop => linear(0.36, 0.36, 0.28),
            2 if crop => linear(0.56, 0.51, 0.37),
            _ if crop => linear(0.33, 0.40, 0.20),
            0 => linear(0.19, 0.62, 0.58),
            1 => linear(0.19, 0.47, 0.64),
            2 => linear(0.45, 0.28, 0.64),
            _ => linear(0.32, 0.72, 0.65),
        } * rng.range(0.85, 1.1);
        let normal = side.cross(Vec3::Y).normalize_or(Vec3::Z);
        let first = positions.len() as u32;
        for segment in 0..=SEGMENTS {
            let u = segment as f32 / SEGMENTS as f32;
            let centre = root + Vec3::Y * height * u + bend * height * u * u;
            // Swollen luminous buds above a narrow stalk.
            let profile = if crop { [0.30, 0.24, 0.20, 0.52, 0.0] } else { [0.45, 0.32, 0.25, 0.83, 0.0] };
            let half = width * profile[segment];
            let bright = if crop { 1.15 } else { 1.65 };
            let shade = base.lerp(tip, u.powf(1.6)) * if segment >= 3 { bright } else { 1.0 };
            for offset in [-half, half] {
                positions.push((centre + side * offset).to_array());
                normals.push(normal.to_array());
                colors.push([shade.x, shade.y, shade.z, 1.0]);
            }
        }
        for segment in 0..SEGMENTS as u32 {
            let a = first + segment * 2;
            indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }
    (positions, normals, colors, indices)
}

fn patch_mesh(seed: u32, style: VisualStyle) -> Mesh {
    let (positions, normals, colors, indices) = patch_geometry(seed, style);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

fn setup_grass_assets(
    mut commands: Commands,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_mut()) else {
        return;
    };
    commands.insert_resource(GrassAssets {
        meshes: VisualStyle::ALL.map(|style| std::array::from_fn(|i| meshes.add(patch_mesh(i as u32 + 7, style)))),
        material: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.92,
            reflectance: 0.2,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
    });
}

/// One placed patch: level x, depth, height scale, mesh variant and yaw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PatchSpec {
    pub level_x: f32,
    pub z: f32,
    pub height: f32,
    pub variant: usize,
    pub flip: bool,
    /// Footprint scale along x and z.
    pub spread: f32,
}

/// Every patch of every row over one [`SCENERY_RECYCLE`] stretch.
pub fn grass_layout() -> Vec<PatchSpec> {
    let mut rng = Rng(0x7a11_6a55);
    let mut specs = Vec::new();
    for row in GRASS_ROWS {
        let mut x = rng.range(0.0, row.step);
        while x < SCENERY_RECYCLE {
            specs.push(PatchSpec {
                level_x: x + rng.range(-0.15, 0.15) * row.step,
                z: rng.range(row.z.0, row.z.1),
                height: rng.range(row.height.0, row.height.1)
                    * if row.z.0 > 0.0 { 0.62 } else { 1.0 },
                variant: (rng.next() * PATCH_VARIANTS as f32) as usize % PATCH_VARIANTS,
                flip: rng.next() < 0.5,
                spread: row.spread,
            });
            x += row.step * rng.range(0.85, 1.1);
        }
    }
    specs
}

/// Spawns the grass once, when the meshes and the terrain are ready.
fn spawn_tall_grass(
    mut commands: Commands,
    assets: Option<Res<GrassAssets>>,
    terrain: Res<TerrainProfile>,
    biome: Option<Res<BiomeMap>>,
    clock: Option<Res<LevelClock>>,
    settings: Option<Res<GraphicsSettings>>,
    existing: Query<(), With<TallGrass>>,
) {
    let Some(assets) = assets else {
        return;
    };
    if !existing.is_empty() {
        return;
    }
    let biome = biome.as_deref().unwrap_or(BiomeMap::empty());
    let distance = clock.map_or(0.0, |clock| clock.distance);
    let style = settings.map_or_else(default, |settings| settings.style);
    for spec in grass_layout() {
        let ground = terrain_height(&terrain, biome, spec.level_x, spec.z);
        let yaw = if spec.flip { std::f32::consts::PI } else { 0.0 };
        commands.spawn((
            TallGrass { phase: spec.level_x * 0.53 + spec.z * 1.7, yaw, variant: spec.variant },
            SceneryProp { level_x: spec.level_x, y_offset: -0.05 },
            PropBiome(Biome::Savanna),
            assets.mesh(style, spec.variant),
            MeshMaterial3d(assets.material.clone()),
            Transform::from_xyz(spec.level_x - distance, ground - 0.05, spec.z)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(spec.spread, spec.height, spec.spread)),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

/// Swaps the wild grass for the crop, or back, when the player changes style.
fn restyle_grass(
    settings: Res<GraphicsSettings>,
    assets: Res<GrassAssets>,
    mut grass: Query<(&TallGrass, &mut Mesh3d)>,
) {
    for (patch, mut mesh) in &mut grass {
        mesh.set_if_neq(assets.mesh(settings.style, patch.variant));
    }
}

/// How far a patch leans in the wind `t` seconds in: a slow roll with a
/// quicker ripple on top, stronger in a gale.
pub fn grass_lean(t: f32, phase: f32, wind: f32) -> f32 {
    let wind = wind.clamp(0.0, 1.0);
    let roll = (TAU * t * (0.22 + 0.1 * wind) + phase).sin();
    let ripple = (TAU * t * 0.71 + phase * 2.3).sin();
    -(0.05 + 0.08 * wind) * (0.75 * roll + 0.25 * ripple) - 0.05 * wind
}

/// Sways every visible patch around its base.
fn sway_tall_grass(
    time: Res<Time>,
    storm: Option<Res<Storm>>,
    mut grass: Query<(&TallGrass, &Visibility, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    let wind = storm.map_or(0.0, |storm| storm.wind).max(0.3);
    for (patch, visibility, mut transform) in &mut grass {
        if *visibility == Visibility::Hidden {
            continue;
        }
        transform.rotation =
            Quat::from_rotation_z(grass_lean(t, patch.phase, wind)) * Quat::from_rotation_y(patch.yaw);
    }
}

/// Wires up the tall savanna grass.
pub struct TallGrassPlugin;

impl Plugin for TallGrassPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_grass_assets).add_systems(
            Update,
            (
                spawn_tall_grass.run_if(resource_exists::<TerrainProfile>),
                restyle_grass
                    .run_if(resource_exists_and_changed::<GraphicsSettings>)
                    .run_if(resource_exists::<GrassAssets>),
                sway_tall_grass,
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patches_are_blades_rooted_on_the_ground() {
        for style in VisualStyle::ALL {
            let (positions, normals, colors, indices) = patch_geometry(3, style);
            assert_eq!(positions.len(), normals.len());
            assert_eq!(positions.len(), colors.len());
            assert_eq!(indices.len(), BLADES_PER_PATCH * 4 * 6);
            assert!(indices.iter().all(|&i| (i as usize) < positions.len()));
            let lowest = positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            let highest = positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            assert!(lowest.abs() < 1e-5, "blades start at the ground");
            assert!(highest > 1.0, "tall blades, got {highest}");
            assert!(positions.iter().all(|p| p[0].abs() <= PATCH_WIDTH * 0.5 + 0.8));
            assert_ne!(patch_geometry(3, style).0, patch_geometry(4, style).0, "variants differ");
        }
    }

    #[test]
    fn the_crop_hides_as_much_as_the_wild_grass() {
        let [crop, wild] = VisualStyle::ALL.map(|style| patch_geometry(5, style).0);
        for (a, b) in crop.iter().zip(&wild) {
            assert_eq!(a[1], b[1], "every blade is as tall in both styles");
        }
    }

    #[test]
    fn layout_is_dense_and_tallest_behind_the_plane() {
        let specs = grass_layout();
        assert_eq!(specs, grass_layout(), "deterministic");
        // The row just in front of the plane is sparse and short.
        let front: Vec<_> = specs.iter().filter(|s| (0.0..3.0).contains(&s.z)).collect();
        let behind: Vec<_> = specs.iter().filter(|s| (-4.0..0.0).contains(&s.z)).collect();
        assert!(behind.len() > 3 * front.len(), "{} behind, {} in front", behind.len(), front.len());
        assert!(specs.iter().any(|s| s.z > 10.0), "the foreground is grassed");
        assert!(specs.iter().any(|s| s.z < -24.0), "the grass reaches the horizon");
        let tallest_front = front.iter().map(|s| s.height).fold(0.0, f32::max);
        let shortest_behind = behind.iter().map(|s| s.height).fold(f32::MAX, f32::min);
        assert!(tallest_front < shortest_behind);
        assert!(specs.iter().all(|s| (-1.0..SCENERY_RECYCLE + 1.0).contains(&s.level_x)));
        // Gaps along the tall row never leave bare ground.
        let mut row: Vec<f32> = specs.iter().filter(|s| (-1.2..=-0.3).contains(&s.z)).map(|s| s.level_x).collect();
        row.sort_by(f32::total_cmp);
        assert!(row.windows(2).all(|w| w[1] - w[0] < PATCH_WIDTH * 1.2));
    }

    #[test]
    fn lean_is_small_and_moves() {
        let samples: Vec<f32> = (0..200).map(|i| grass_lean(i as f32 * 0.05, 1.0, 0.3)).collect();
        assert!(samples.iter().all(|a| a.abs() < 0.2));
        let spread = samples.iter().fold(f32::MIN, |a, b| a.max(*b)) - samples.iter().fold(f32::MAX, |a, b| a.min(*b));
        assert!(spread > 0.03);
    }
}

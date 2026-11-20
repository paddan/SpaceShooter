//! Procedural sand and cliff meshes built from the level's [`TerrainProfile`].
//!
//! The terrain is a height field per 32-unit chunk. The rows at `z = 0` and
//! `z = -1` sit exactly on `ground_y(x)`, so what the mesh shows at the
//! gameplay plane is exactly what the player collides with. Behind the plane
//! the surface gains fBm dune detail whose amplitude grows with depth.
//!
//! The ravine ceiling is a hanging cliff strip built from `ceiling_y(x)` over
//! `z` in `[-1, -20]`, one piece per ceiling span.
//!
//! Chunks are spawned once per profile change and then moved by
//! `-LevelClock.distance`; 1200 units of level need only 38 chunks, so no
//! recycling is necessary.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use noise::{Fbm, NoiseFn, Perlin};

use crate::core::PLAY_HALF_H;
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;

/// Width of one terrain chunk in world units.
pub const CHUNK_WIDTH: f32 = 32.0;
/// Level distance covered by the terrain chunks.
pub const TERRAIN_LENGTH: f32 = 1200.0;
/// How deep the sand mesh reaches behind the gameplay plane.
pub const TERRAIN_DEPTH: f32 = 80.0;
/// How deep the hanging ceiling strip reaches.
pub const CEILING_DEPTH: f32 = 20.0;

const X_STEP: f32 = 1.0;
const CEILING_X_STEP: f32 = 2.0;
const TERRAIN_SEED: u32 = 7;
const DUNE_AMPLITUDE: f32 = 2.6;
const DUNE_FREQUENCY: f64 = 0.045;
const UV_SCALE: f32 = 8.0;

/// Rows of the sand grid, from the gameplay plane back into the distance.
const Z_ROWS: [f32; 12] = [
    0.0, -1.0, -2.0, -4.0, -8.0, -12.0, -18.0, -26.0, -36.0, -48.0, -64.0, -80.0,
];
/// Rows of the ceiling grid. Both `0` and `-1` sit on the profile height.
const CEILING_Z_ROWS: [f32; 7] = [0.0, -1.0, -2.0, -4.0, -8.0, -13.0, -20.0];

/// Shared sand and cliff materials.
///
/// The default holds empty handles so headless tests need no asset plugins;
/// [`setup_terrain_materials`] fills it at startup.
#[derive(Resource, Debug, Clone, Default)]
pub struct TerrainMaterials {
    pub sand: Handle<StandardMaterial>,
    pub cliff: Handle<StandardMaterial>,
}

/// Marks one terrain mesh piece and remembers its level-x origin.
#[derive(Component, Debug, Clone, Copy)]
pub struct TerrainChunk {
    pub start_x: f32,
}

/// Vertices of one sand chunk, in chunk-local x.
///
/// Local x runs from 0 to [`CHUNK_WIDTH`]; level x is `start_x + local x`.
/// Vertices with `|z| <= 1` equal `ground_y(level_x)` exactly.
pub fn terrain_vertices(profile: &TerrainProfile, start_x: f32) -> Vec<[f32; 3]> {
    let noise = Fbm::<Perlin>::new(TERRAIN_SEED);
    let cols = column_count(CHUNK_WIDTH, X_STEP);
    let mut vertices = Vec::with_capacity(cols * Z_ROWS.len());

    for &z in &Z_ROWS {
        for col in 0..cols {
            let local_x = col as f32 * X_STEP;
            let level_x = start_x + local_x;
            let y = profile.ground_y(level_x) + dune_offset(&noise, level_x, z);
            vertices.push([local_x, y, z]);
        }
    }

    vertices
}

/// Vertices of one hanging ceiling piece over `[start_x, end_x]`.
fn ceiling_vertices(profile: &TerrainProfile, start_x: f32, end_x: f32) -> Vec<[f32; 3]> {
    let noise = Fbm::<Perlin>::new(TERRAIN_SEED + 1);
    let cols = ceiling_column_count(start_x, end_x);
    let mut vertices = Vec::with_capacity(cols * CEILING_Z_ROWS.len());

    for &z in &CEILING_Z_ROWS {
        for col in 0..cols {
            let local_x = col as f32 * CEILING_X_STEP;
            let level_x = start_x + local_x;
            let ceiling = profile.ceiling_y(level_x).unwrap_or(PLAY_HALF_H + 4.0);
            let hang = ceiling_offset(&noise, level_x, z);
            vertices.push([local_x, ceiling + hang, z]);
        }
    }

    vertices
}

/// Contiguous level-x ranges where the profile defines a ceiling.
pub fn ceiling_spans(profile: &TerrainProfile) -> Vec<(f32, f32)> {
    let mut spans = Vec::new();
    let mut start: Option<f32> = None;
    let mut x = 0.0;

    while x <= TERRAIN_LENGTH {
        match (profile.ceiling_y(x).is_some(), start) {
            (true, None) => start = Some(x),
            (false, Some(span_start)) => {
                spans.push((span_start, x));
                start = None;
            }
            _ => {}
        }
        x += 1.0;
    }

    if let Some(span_start) = start {
        spans.push((span_start, TERRAIN_LENGTH));
    }
    spans
}

fn column_count(width: f32, step: f32) -> usize {
    (width / step).round() as usize + 1
}

fn ceiling_column_count(start_x: f32, end_x: f32) -> usize {
    (((end_x - start_x) / CEILING_X_STEP).ceil() as usize) + 1
}

/// Sand dune displacement. Zero in the gameplay plane and at `z = -1`.
fn dune_offset(noise: &Fbm<Perlin>, level_x: f32, z: f32) -> f32 {
    let depth = (-z - 1.0).max(0.0);
    if depth <= 0.0 {
        return 0.0;
    }
    let t = (depth / (TERRAIN_DEPTH - 1.0)).clamp(0.0, 1.0);
    let amplitude = DUNE_AMPLITUDE * t.powf(0.6);
    let value = noise.get([level_x as f64 * DUNE_FREQUENCY, z as f64 * 0.09]);
    value as f32 * amplitude
}

/// Hanging rock displacement. Zero in the gameplay plane and at `z = -1`.
fn ceiling_offset(noise: &Fbm<Perlin>, level_x: f32, z: f32) -> f32 {
    let depth = (-z - 1.0).max(0.0);
    if depth <= 0.0 {
        return 0.0;
    }
    let t = (depth / (CEILING_DEPTH - 1.0)).clamp(0.0, 1.0);
    let amplitude = 3.0 * t.powf(0.8);
    let value = noise.get([level_x as f64 * 0.06, z as f64 * 0.1]) as f32;
    -value.abs() * amplitude
}

/// Builds a triangle-list mesh from a row-major vertex grid.
fn grid_mesh(positions: Vec<[f32; 3]>, cols: usize, uv_origin: f32, flip: bool) -> Mesh {
    let rows = positions.len() / cols;
    let normals = grid_normals(&positions, cols, rows, flip);
    let uvs: Vec<[f32; 2]> = positions
        .iter()
        .map(|vertex| [(uv_origin + vertex[0]) / UV_SCALE, -vertex[2] / UV_SCALE])
        .collect();
    let indices = grid_indices(cols, rows, flip);

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices));

    // Normal maps need tangents; errors only mean the mesh stays unlit by
    // the normal map, which is not worth failing the whole build for.
    let _ = mesh.generate_tangents();
    mesh
}

fn grid_normals(positions: &[[f32; 3]], cols: usize, rows: usize, flip: bool) -> Vec<[f32; 3]> {
    let mut normals = Vec::with_capacity(positions.len());
    let point = |row: usize, col: usize| Vec3::from(positions[row * cols + col]);

    for row in 0..rows {
        for col in 0..cols {
            let left = point(row, col.saturating_sub(1));
            let right = point(row, (col + 1).min(cols - 1));
            let back = point(row.saturating_sub(1), col);
            let front = point((row + 1).min(rows - 1), col);

            let mut normal = (right - left).cross(front - back).normalize_or_zero();
            if flip {
                normal = -normal;
            }
            if normal == Vec3::ZERO {
                normal = Vec3::Y;
            }
            normals.push(normal.to_array());
        }
    }

    normals
}

fn grid_indices(cols: usize, rows: usize, flip: bool) -> Vec<u32> {
    let mut indices = Vec::with_capacity((cols - 1) * (rows - 1) * 6);

    for row in 0..rows - 1 {
        for col in 0..cols - 1 {
            let a = (row * cols + col) as u32;
            let b = a + 1;
            let c = ((row + 1) * cols + col) as u32;
            let d = c + 1;
            if flip {
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            } else {
                indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
    }

    indices
}

/// Loads the sand and cliff PBR materials with repeat-wrapped textures.
pub fn setup_terrain_materials(
    mut commands: Commands,
    asset_server: Option<Res<AssetServer>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(asset_server), Some(materials)) = (asset_server, materials.as_mut()) else {
        return;
    };

    let sand = materials.add(terrain_material(
        &asset_server,
        "textures/desert/dense_sand",
        Color::srgb(0.80, 0.66, 0.46),
        0.92,
    ));
    let cliff = materials.add(terrain_material(
        &asset_server,
        "textures/desert/cliff_side",
        Color::srgb(0.62, 0.50, 0.38),
        0.85,
    ));

    commands.insert_resource(TerrainMaterials { sand, cliff });
}

fn terrain_material(
    asset_server: &AssetServer,
    stem: &str,
    tint: Color,
    roughness: f32,
) -> StandardMaterial {
    let diffuse: Handle<Image> = asset_server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.sampler = repeat_sampler();
        })
        .load(format!("{stem}_diff_2k.jpg"));
    let normal = load_linear(asset_server, format!("{stem}_nor_gl_2k.jpg"));
    let arm = load_linear(asset_server, format!("{stem}_arm_2k.jpg"));

    StandardMaterial {
        base_color: tint,
        base_color_texture: Some(diffuse),
        normal_map_texture: Some(normal),
        metallic_roughness_texture: Some(arm.clone()),
        occlusion_texture: Some(arm),
        metallic: 0.0,
        perceptual_roughness: roughness,
        ..default()
    }
}

fn load_linear(asset_server: &AssetServer, path: String) -> Handle<Image> {
    asset_server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.is_srgb = false;
            settings.sampler = repeat_sampler();
        })
        .load(path)
}

fn repeat_sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        ..default()
    })
}

/// Spawns every terrain chunk when the profile first appears or is reloaded.
pub fn spawn_terrain_chunks(
    mut commands: Commands,
    profile: Option<Res<TerrainProfile>>,
    materials: Option<Res<TerrainMaterials>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    clock: Option<Res<LevelClock>>,
    existing: Query<Entity, With<TerrainChunk>>,
) {
    let (Some(profile), Some(materials), Some(meshes)) = (profile, materials, meshes.as_mut()) else {
        return;
    };
    if materials.sand == Handle::default() {
        return;
    }

    for entity in &existing {
        commands.entity(entity).despawn();
    }

    let offset = clock.map_or(0.0, |clock| clock.distance);

    let mut start_x = 0.0;
    while start_x < TERRAIN_LENGTH {
        let positions = terrain_vertices(&profile, start_x);
        let mesh = grid_mesh(positions, column_count(CHUNK_WIDTH, X_STEP), start_x, false);
        commands.spawn((
            TerrainChunk { start_x },
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.sand.clone()),
            Transform::from_xyz(start_x - offset, 0.0, 0.0),
        ));
        start_x += CHUNK_WIDTH;
    }

    for (span_start, span_end) in ceiling_spans(&profile) {
        let mut x = span_start;
        while x < span_end {
            let end = (x + CHUNK_WIDTH).min(span_end);
            let positions = ceiling_vertices(&profile, x, end);
            let mesh = grid_mesh(positions, ceiling_column_count(x, end), x, true);
            commands.spawn((
                TerrainChunk { start_x: x },
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.cliff.clone()),
                Transform::from_xyz(x - offset, 0.0, 0.0),
            ));
            x = end;
        }
    }
}

/// Scrolls the terrain chunks with the level.
pub fn follow_terrain_chunks(
    clock: Option<Res<LevelClock>>,
    mut chunks: Query<(&TerrainChunk, &mut Transform)>,
) {
    let distance = clock.map_or(0.0, |clock| clock.distance);

    for (chunk, mut transform) in &mut chunks {
        let x = chunk.start_x - distance;
        if (transform.translation.x - x).abs() > f32::EPSILON {
            transform.translation.x = x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::data::parse_level;

    const DESERT: &str = include_str!("../../assets/levels/desert.ron");

    #[test]
    fn terrain_mesh_matches_profile_in_plane() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        let profile = TerrainProfile::from_def(&data.terrain);

        for start_x in [0.0, CHUNK_WIDTH, 4.0 * CHUNK_WIDTH, 30.0 * CHUNK_WIDTH] {
            let vertices = terrain_vertices(&profile, start_x);
            assert!(
                !vertices.is_empty(),
                "chunk at {start_x} produced no vertices"
            );

            let in_plane = vertices.iter().filter(|vertex| vertex[2].abs() <= 1.0);
            for vertex in in_plane {
                let level_x = start_x + vertex[0];
                let expected = profile.ground_y(level_x);
                assert!(
                    (vertex[1] - expected).abs() < 1e-4,
                    "vertex at level x {level_x} has y {} but the profile says {expected}",
                    vertex[1]
                );
            }
        }
    }

    #[test]
    fn dune_detail_grows_with_depth() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        let profile = TerrainProfile::from_def(&data.terrain);
        let vertices = terrain_vertices(&profile, 0.0);
        let cols = column_count(CHUNK_WIDTH, X_STEP);

        // No displacement in the two plane rows.
        for &row in Z_ROWS.iter().filter(|z| z.abs() <= 1.0) {
            let index = Z_ROWS.iter().position(|z| *z == row).unwrap() * cols;
            let level_x = vertices[index][0];
            assert!((vertices[index][1] - profile.ground_y(level_x)).abs() < 1e-4);
        }

        // The deepest row has dunes somewhere along the chunk.
        let deepest = (Z_ROWS.len() - 1) * cols;
        let max_offset = (0..cols)
            .map(|col| {
                let vertex = vertices[deepest + col];
                (vertex[1] - profile.ground_y(vertex[0])).abs()
            })
            .fold(0.0, f32::max);
        assert!(max_offset > 0.2, "deep row is flat ({max_offset})");
    }

    #[test]
    fn ceiling_spans_follow_the_profile() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        let profile = TerrainProfile::from_def(&data.terrain);
        let spans = ceiling_spans(&profile);

        assert_eq!(spans.len(), 1, "the desert has one ravine ceiling");
        let (start, end) = spans[0];
        assert!(start <= 220.0 && end >= 460.0, "span {start}..{end}");
    }
}

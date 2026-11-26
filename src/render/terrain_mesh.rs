//! Procedural sand and cliff meshes built from the level's [`TerrainProfile`].
//!
//! The terrain is a height field per 32-unit chunk. The foreground rows at
//! `z > 0` and the plane rows at `z = 0` and `z = -1` sit exactly on
//! `ground_y(x)`, so the mesh fills the frame below the playfield and what it
//! shows at the gameplay plane is exactly what the player collides with.
//! Behind the plane the surface gains fBm dune detail whose amplitude grows
//! with depth.
//!
//! The ravine's roof and rear wall form one continuous rock surface. Its lip
//! at z = 0 follows the same ceiling profile used by collision.
//!
//! Chunks are spawned once per profile change and then moved by
//! `-LevelClock.distance`; 1200 units of level need only 38 chunks, so no
//! recycling is necessary.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use noise::{Fbm, NoiseFn, Perlin};

use crate::level::terrain::TerrainProfile;
use bevy::time::Fixed;

use crate::level::timeline::{LevelClock, render_distance};

/// Width of one terrain chunk in world units.
pub const CHUNK_WIDTH: f32 = 32.0;
/// Level distance covered by the terrain chunks.
pub const TERRAIN_LENGTH: f32 = 1200.0;
/// Extends sand behind the opening camera, including the title screen.
const TERRAIN_START: f32 = -3.0 * CHUNK_WIDTH;
/// How deep the sand mesh reaches behind the gameplay plane.
pub const TERRAIN_DEPTH: f32 = 80.0;

const X_STEP: f32 = 1.0;
const TERRAIN_SEED: u32 = 7;
const DUNE_AMPLITUDE: f32 = 2.6;
const DUNE_FREQUENCY: f64 = 0.045;
const UV_SCALE: f32 = 8.0;
const CAVE_MOUTH_LIGHT_REACH: f32 = 24.0;
const CAVE_LIP_ROW: usize = 3;
const CRYSTAL_COLORS: [Color; 3] = [
    Color::linear_rgb(0.13, 0.80, 1.35),
    Color::linear_rgb(0.48, 0.36, 1.18),
    Color::linear_rgb(0.19, 0.95, 0.65),
];

/// Rows of the sand grid, from in front of the gameplay plane back into the
/// distance. The foreground rows (positive `z`) are flat at `ground_y`, which
/// fills the frame below the near edge of the playfield instead of showing the
/// atmosphere's ground band.
const Z_ROWS: [f32; 21] = [
    200.0, 120.0, 60.0, 36.0, 20.0, 10.0, 4.0, 2.0, 1.0, 0.0, -1.0, -2.0, -4.0, -8.0,
    -12.0, -18.0, -26.0, -36.0, -48.0, -64.0, -80.0,
];

/// Shared terrain and cave crystal materials.
///
/// The default holds empty handles so headless tests need no asset plugins;
/// [`setup_terrain_materials`] fills it at startup.
#[derive(Resource, Debug, Clone, Default)]
pub struct TerrainMaterials {
    pub sand: Handle<StandardMaterial>,
    pub cliff: Handle<StandardMaterial>,
    pub crystals: [Handle<StandardMaterial>; CRYSTAL_COLORS.len()],
}

/// Marks one terrain mesh piece and remembers its level-x origin.
#[derive(Component, Debug, Clone, Copy)]
pub struct TerrainChunk {
    pub start_x: f32,
}

/// Terrain surface height at `(level_x, z)`, including the dune displacement.
///
/// Scenery props use this so they rest on the dunes at their own depth instead
/// of on the flat gameplay-plane height, which would leave them floating where
/// the sand dips.
pub fn terrain_height(profile: &TerrainProfile, level_x: f32, z: f32) -> f32 {
    let noise = Fbm::<Perlin>::new(TERRAIN_SEED);
    profile.ground_y(level_x) + dune_offset(&noise, level_x, z)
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

fn cave_vertices(profile: &TerrainProfile, start: f32, end: f32, cols: usize) -> Vec<[f32; 3]> {
    let noise = Fbm::<Perlin>::new(19);
    let mut vertices = Vec::with_capacity(cols * 9);
    for row in 0..9 {
        for col in 0..cols {
            let fraction = col as f32 / (cols - 1) as f32;
            let x = if col == cols - 1 { end } else { start.lerp(end, fraction) };
            let ceiling = profile.ceiling_y(x).expect("column inside ceiling span");
            let floor = profile.ground_y(x);
            let rim = noise.get([x as f64 * 0.26, 2.0]) as f32;
            let rock = noise.get([x as f64 * 0.16, row as f64 * 0.43]) as f32;
            let mouth = ((x - start).min(end - x) / 34.0).clamp(0.0, 1.0);
            let back = -65.0 + 46.0 * (mouth * mouth * (3.0 - 2.0 * mouth)) + rock * 3.5;
            let (y, z) = match row {
                0 => (ceiling + 27.0, 2.0),
                1 => (ceiling + 6.0 + rim * 2.2, 5.5 + rim * 1.5),
                2 => (ceiling + 0.8 + rim * 0.45, 2.5 + rim),
                CAVE_LIP_ROW => (ceiling, 0.0),
                4 => (ceiling + 0.9 + rock * 1.9, back * 0.29),
                5 => (ceiling - 0.35 + rock * 2.5, back * 0.65),
                6 => (ceiling - 1.6 + rock * 2.0, back),
                7 => (ceiling.lerp(floor, 0.60) + rock * 2.0, back + 1.0),
                _ => (floor - 4.0, back + 2.5),
            };
            vertices.push([x - start, y, z]);
        }
    }
    vertices
}

/// Bakes gradual occlusion into the cave rock and the sand under its roof.
fn cave_shading(
    positions: &[[f32; 3]],
    origin: f32,
    spans: &[(f32, f32)],
    rock: bool,
) -> Vec<[f32; 4]> {
    positions
        .iter()
        .map(|&[x, _, z]| {
            let level_x = origin + x;
            let depth = spans.iter().fold(0.0_f32, |deepest, &(start, end)| {
                deepest.max((level_x - start).min(end - level_x))
            });
            let t = (depth / CAVE_MOUTH_LIGHT_REACH).clamp(0.0, 1.0);
            let shade = t * t * (3.0 - 2.0 * t);
            let interior = if rock {
                let rear = ((2.5 - z) / 18.0).clamp(0.0, 1.0);
                Vec3::new(0.30, 0.33, 0.39).lerp(Vec3::new(0.07, 0.10, 0.15), rear)
            } else {
                Vec3::new(0.10, 0.13, 0.18)
            };
            Vec3::ONE.lerp(interior, shade).extend(1.0).to_array()
        })
        .collect()
}

/// A tapered hexagonal crystal with colour varying across its facets.
fn crystal_mesh() -> Mesh {
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let corner = |i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 6.0);
    let ring_vertex = |corner: Vec2, radius, y| [corner.x * radius, y, corner.y * radius];
    for (side, shade) in [1.0, 0.69, 0.48, 0.59, 0.84, 1.13].into_iter().enumerate() {
        let a = corner(side);
        let b = corner(side + 1);
        let upper_a = ring_vertex(a, 0.14, 0.09);
        let upper_b = ring_vertex(b, 0.14, 0.09);
        let lower_a = ring_vertex(a, 0.19, -0.66);
        let lower_b = ring_vertex(b, 0.19, -0.66);
        positions.extend([
            upper_a, upper_b, lower_a,
            upper_b, lower_b, lower_a,
            lower_a, lower_b, [0.035, -1.0, 0.025],
        ]);
        colors.extend([[shade, shade, shade, 1.0]; 6]);
        colors.extend([[shade * 1.3, shade * 1.3, shade * 1.3, 1.0]; 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_computed_flat_normals()
}

fn hang_crystals(
    roof: &mut ChildSpawnerCommands,
    lip: &[[f32; 3]],
    mesh: &Handle<Mesh>,
    materials: &[Handle<StandardMaterial>; CRYSTAL_COLORS.len()],
) {
    // Offsets, tilt, width and length for each shard in a cluster.
    const SHAPES: [&[(f32, f32, f32, f32)]; 5] = [
        &[(0.00, -0.18, 1.05, 1.13)],
        &[(-0.15, -0.40, 0.72, 0.71), (0.08, 0.10, 0.81, 1.24)],
        &[
            (-0.27, -0.72, 0.63, 0.57),
            (-0.10, -0.24, 0.84, 1.20),
            (0.12, 0.23, 0.92, 0.87),
            (0.31, 0.66, 0.63, 0.58),
        ],
        &[(0.03, 0.29, 1.25, 0.73), (-0.21, -0.58, 0.70, 0.49)],
        &[
            (-0.29, -0.46, 0.72, 0.82),
            (0.02, -0.10, 0.71, 1.41),
            (0.21, 0.57, 0.69, 0.67),
        ],
    ];
    const SPACING: [f32; 7] = [4.2, 8.8, 3.1, 6.5, 5.3, 9.4, 4.7];
    const PALETTE: [usize; 7] = [0, 2, 0, 1, 2, 1, 0];
    let mut next_x = 8.0;
    let mut cluster = 0;
    let end = lip.last().map_or(0.0, |vertex| vertex[0]);
    for &[x, y, _] in lip {
        if x < next_x || x > end - 7.0 {
            continue;
        }
        let turn = (cluster as f32 * 0.71).sin();
        let size = 0.40 + 0.30 * (cluster as f32 * 1.31).sin().abs();
        let hue = PALETTE[cluster % PALETTE.len()];
        for (i, &(dx, tilt, width, length)) in SHAPES[cluster % SHAPES.len()].iter().enumerate() {
            let depth = -0.19 - 0.08 * (i % 2) as f32;
            roof.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(materials[hue].clone()),
                Transform::from_xyz(x + dx, y + 0.045, depth)
                    .with_rotation(
                        Quat::from_rotation_z(tilt + turn * 0.26) * Quat::from_rotation_y(turn),
                    )
                    .with_scale(Vec3::new(width, length, width) * size),
                NotShadowCaster,
            ));
        }
        roof.spawn((
            PointLight {
                color: CRYSTAL_COLORS[hue],
                intensity: 5_200.0 * size,
                range: 3.2,
                radius: 0.22,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(x, y - 0.75, -0.40),
        ));
        next_x = x + SPACING[cluster % SPACING.len()];
        cluster += 1;
    }
}

fn column_count(width: f32, step: f32) -> usize {
    (width / step).round() as usize + 1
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

/// Builds a triangle-list mesh from a row-major vertex grid.
///
/// `height_uv` folds the vertex height into the V coordinate, which keeps the
/// cliff texture from stretching on the steep end ramps of the ceiling.
fn grid_mesh(
    positions: Vec<[f32; 3]>,
    cols: usize,
    uv_origin: f32,
    flip: bool,
    height_uv: bool,
) -> Mesh {
    let rows = positions.len() / cols;
    let normals = grid_normals(&positions, cols, rows, flip);
    let uvs: Vec<[f32; 2]> = positions
        .iter()
        .map(|vertex| {
            let v = if height_uv {
                -(vertex[2] + vertex[1]) / UV_SCALE
            } else {
                -vertex[2] / UV_SCALE
            };
            [(uv_origin + vertex[0]) / UV_SCALE, v]
        })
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
    let mut cave_material = terrain_material(
        &asset_server,
        "textures/desert/cliff_side",
        Color::srgb(0.62, 0.50, 0.38),
        0.85,
    );
    // The warm distance fog would lift the rear wall out of shadow indoors.
    cave_material.fog_enabled = false;
    let cliff = materials.add(cave_material);
    let crystals = CRYSTAL_COLORS.map(|base_color| {
        materials.add(StandardMaterial {
            base_color,
            unlit: true,
            fog_enabled: false,
            ..default()
        })
    });

    commands.insert_resource(TerrainMaterials {
        sand,
        cliff,
        crystals,
    });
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
    let spans = profile
        .ceiling_ranges()
        .filter(|(start, end)| end > start)
        .collect::<Vec<_>>();

    let mut start_x = TERRAIN_START;
    while start_x < TERRAIN_LENGTH {
        let positions = terrain_vertices(&profile, start_x);
        let colors = cave_shading(&positions, start_x, &spans, false);
        let mesh = grid_mesh(positions, column_count(CHUNK_WIDTH, X_STEP), start_x, false, false)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        commands.spawn((
            TerrainChunk { start_x },
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.sand.clone()),
            Transform::from_xyz(start_x - offset, 0.0, 0.0),
        ));
        start_x += CHUNK_WIDTH;
    }
    if spans.is_empty() {
        return;
    }
    let crystal = meshes.add(crystal_mesh());
    for &(start, end) in &spans {
        let cols = ((end - start) / X_STEP).ceil() as usize + 1;
        let positions = cave_vertices(&profile, start, end, cols);
        let colors = cave_shading(&positions, start, &[(start, end)], true);
        let lip = positions[CAVE_LIP_ROW * cols..(CAVE_LIP_ROW + 1) * cols].to_vec();
        let mesh = grid_mesh(positions, cols, start, true, true)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        commands
            .spawn((
                TerrainChunk { start_x: start },
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.cliff.clone()),
                Transform::from_xyz(start - offset, 0.0, 0.0),
            ))
            .with_children(|roof| hang_crystals(roof, &lip, &crystal, &materials.crystals));
    }
}

/// Scrolls the terrain chunks with the level.
pub fn follow_terrain_chunks(
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    mut chunks: Query<(&TerrainChunk, &mut Transform)>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);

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

        for start_x in [TERRAIN_START, 0.0, CHUNK_WIDTH, 4.0 * CHUNK_WIDTH, 30.0 * CHUNK_WIDTH] {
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
    fn cave_connects_the_collision_ceiling_to_the_ground() {
        let data = parse_level(DESERT).expect("desert.ron should parse");
        let profile = TerrainProfile::from_def(&data.terrain);
        let spans = profile.ceiling_ranges().collect::<Vec<_>>();

        assert_eq!(spans.len(), 1, "the desert has one ravine ceiling");
        let (start, end) = spans[0];
        assert!(start <= 220.0 && end >= 460.0, "span {start}..{end}");
        let cols = 121;
        let vertices = cave_vertices(&profile, start, end, cols);
        for c in 0..cols {
            let [x, y, z] = vertices[CAVE_LIP_ROW * cols + c];
            assert_eq!(z, 0.0);
            assert!((y - profile.ceiling_y(start + x).unwrap()).abs() < 1e-4);
            let [_, bottom, depth] = vertices[8 * cols + c];
            assert!(bottom < profile.ground_y(start + x) && depth < -10.0);
        }
    }
}

//! AURORA's ribbon: one shared mesh, rewritten every frame.
//!
//! The ribbon runs from the ship's nose to the beam's reach, green at the
//! guns, gold in the middle and white at the tip, and sways gently.

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::combat::modules::aurora::{AuroraBeam, BEAM_HALF_WIDTH};

/// Pieces along the ribbon.
pub const RIBBON_SEGMENTS: usize = 48;
/// Half the ribbon's drawn width: the beam's hit width.
pub const RIBBON_HALF_WIDTH: f32 = BEAM_HALF_WIDTH;
/// Furthest the ribbon sways off the line.
pub const RIBBON_SWAY: f32 = 0.08;
/// Strongest alpha anywhere on the ribbon.
const RIBBON_ALPHA: f32 = 0.6;

/// The ribbon's vertices (two per step along x) and their colours.
pub fn ribbon(reach: f32, time: f32) -> (Vec<[f32; 3]>, Vec<[f32; 4]>) {
    let green = Vec3::new(0.35, 1.0, 0.4);
    let gold = Vec3::new(1.0, 0.78, 0.25);
    let white = Vec3::new(1.0, 0.96, 0.88);
    let mut positions = Vec::with_capacity(2 * (RIBBON_SEGMENTS + 1));
    let mut colors = Vec::with_capacity(2 * (RIBBON_SEGMENTS + 1));
    for i in 0..=RIBBON_SEGMENTS {
        let k = i as f32 / RIBBON_SEGMENTS as f32;
        let x = reach * k;
        // Pinned at the guns, free further out.
        let sway = RIBBON_SWAY * k.min(0.2) * 5.0 * (x * 1.3 - time * 7.0).sin();
        let width = RIBBON_HALF_WIDTH * (0.75 + 0.25 * (x * 2.1 + time * 11.0).sin());
        let color = if k < 0.5 { green.lerp(gold, k * 2.0) } else { gold.lerp(white, k * 2.0 - 1.0) };
        let alpha = RIBBON_ALPHA * (0.7 + 0.3 * (x * 3.0 - time * 9.0).sin().abs());
        for side in [-1.0, 1.0] {
            positions.push([x, sway + side * width, 0.0]);
            colors.push([color.x, color.y, color.z, alpha]);
        }
    }
    (positions, colors)
}

fn ribbon_mesh(reach: f32, time: f32) -> Mesh {
    let (positions, colors) = ribbon(reach, time);
    let n = positions.len();
    let indices: Vec<u32> = (0..RIBBON_SEGMENTS as u32)
        .flat_map(|i| {
            let a = 2 * i;
            [a, a + 2, a + 1, a + 1, a + 2, a + 3]
        })
        .collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// The one ribbon mesh and its glowing material.
#[derive(Resource, Debug, Default)]
struct RibbonAssets {
    mesh: Option<Handle<Mesh>>,
    material: Option<Handle<StandardMaterial>>,
}

fn setup_ribbon(
    mut assets: ResMut<RibbonAssets>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    assets.mesh = Some(meshes.add(ribbon_mesh(0.0, 0.0)));
    assets.material = Some(materials.add(StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(2.2, 2.2, 2.2, 1.0)),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }));
}

/// Draws the beam: gives it the shared mesh and bends that mesh to its reach.
fn draw_ribbon(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<RibbonAssets>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    beams: Query<(Entity, &AuroraBeam, Has<Mesh3d>)>,
) {
    let (Some(mesh), Some(material), Some(mut meshes)) = (assets.mesh.clone(), assets.material.clone(), meshes) else {
        return;
    };
    for (entity, beam, drawn) in &beams {
        if !drawn {
            commands.entity(entity).insert((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), NotShadowCaster));
        }
        if let Some(mut shared) = meshes.get_mut(&mesh) {
            *shared = ribbon_mesh(beam.reach, time.elapsed_secs());
        }
    }
}

/// Draws AURORA's beam.
pub struct AuroraBeamPlugin;

impl Plugin for AuroraBeamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RibbonAssets>()
            .add_systems(Startup, setup_ribbon)
            .add_systems(Update, draw_ribbon);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ribbon_runs_green_to_gold_to_white_and_stops_at_its_reach() {
        let (positions, colors) = ribbon(7.5, 0.4);
        assert_eq!(positions.len(), 2 * (RIBBON_SEGMENTS + 1));
        assert_eq!(colors.len(), positions.len());
        assert!(positions.iter().all(|p| p[0] >= 0.0 && p[0] <= 7.5 + 1e-4));
        assert!(positions.iter().all(|p| p[1].abs() <= RIBBON_HALF_WIDTH + RIBBON_SWAY + 1e-4));
        assert!(colors.iter().all(|c| c[3] <= 0.6 + 1e-6));
        let (first, last) = (colors[0], colors[colors.len() - 1]);
        assert!(first[1] > first[0] && first[1] > first[2], "starts green {first:?}");
        assert!(last[0] > 0.8 * last[1] && last[2] > 0.5 * last[1], "ends white {last:?}");
        let mid = colors[RIBBON_SEGMENTS];
        assert!(mid[0] > mid[2] && mid[1] > mid[2], "gold in the middle {mid:?}");
    }

    #[test]
    fn ribbon_sways_in_time() {
        assert_ne!(ribbon(10.0, 0.0).0, ribbon(10.0, 0.3).0);
    }
}

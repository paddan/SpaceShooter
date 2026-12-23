//! AURORA's laser: one shared mesh, rewritten every frame.
//!
//! A white-hot core runs dead straight inside a green glow, from a flare at
//! the ship's nose to the glare where it burns into something. When nothing
//! is in the way it leaves the picture. It thins out where it burns weaker.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::combat::modules::aurora::{AuroraBeam, BEAM_LENGTH, FULL_BURN};

/// Steps along the laser.
const STEPS: usize = 96;
/// From the middle out: distance from the line, whiteness and strength.
const PROFILE: [(f32, f32, f32); 5] =
    [(0., 1., 1.), (0.04, 1., 1.), (0.085, 0.2, 0.6), (0.21, 0., 0.17), (0.52, 0., 0.)];
const GREEN: Vec3 = Vec3::new(0.10, 1., 0.42);
const WHITE: Vec3 = Vec3::new(0.86, 1., 0.92);
/// Corners around a flare.
const FLARE_SIDES: u32 = 28;
const MUZZLE_FLARE: f32 = 0.42;
const IMPACT_FLARE: f32 = 0.85;

/// Points, colours and triangles of the laser, in the ship's plane.
#[derive(Default)]
struct Light {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Light {
    fn point(&mut self, at: Vec2, white: f32, strength: f32) {
        let c = GREEN.lerp(WHITE, white);
        self.positions.push([at.x, at.y, 0.]);
        self.colors.push([c.x, c.y, c.z, strength]);
    }

    /// The straight part, `reach` long.
    fn shaft(&mut self, reach: f32, time: f32) {
        let across: Vec<(f32, f32, f32)> = PROFILE[1..]
            .iter()
            .rev()
            .map(|&(y, white, strength)| (-y, white, strength))
            .chain(PROFILE)
            .collect();
        let rows = across.len() as u32;
        let flicker = 0.93 + 0.07 * (time * 53.).sin() * (time * 31.).sin();
        for i in 0..=STEPS {
            let x = reach * i as f32 / STEPS as f32;
            let weak = ((x - FULL_BURN) / 3.).clamp(0., 1.);
            // It leaves the nose as a point.
            let width = (0.25 + x * 2.).min(1.) * (1. - 0.4 * weak);
            // Surges race outwards in the glow.
            let surge = (0.5 + 0.5 * (x * 0.9 - time * 40.).sin()).powi(8);
            for &(y, white, strength) in &across {
                let glow = 1. + 0.7 * surge * (1. - white);
                self.point(Vec2::new(x, y * width), white, (strength * glow * flicker * (1. - 0.4 * weak)).min(1.));
            }
        }
        for i in 0..STEPS as u32 {
            for j in 0..rows - 1 {
                let a = i * rows + j;
                let b = a + rows;
                self.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }

    /// A glare at `x` with a ragged, restless edge.
    fn flare(&mut self, x: f32, radius: f32, time: f32) {
        let middle = self.positions.len() as u32;
        self.point(Vec2::new(x, 0.), 1., 1.);
        for i in 0..FLARE_SIDES {
            let a = TAU * i as f32 / FLARE_SIDES as f32;
            let ragged = 0.72 + 0.16 * (a * 5. + time * 37.).sin() + 0.12 * (a * 9. - time * 61.).sin();
            let out = Vec2::from_angle(a) * radius;
            self.point(Vec2::new(x, 0.) + out * 0.24, 0.55, 0.62);
            self.point(Vec2::new(x, 0.) + out * ragged, 0., 0.);
        }
        for i in 0..FLARE_SIDES {
            let (a, b) = (middle + 1 + 2 * i, middle + 1 + 2 * ((i + 1) % FLARE_SIDES));
            self.indices.extend([middle, a, b, a, a + 1, b, b, a + 1, b + 1]);
        }
    }
}

fn laser(reach: f32, time: f32) -> Light {
    let mut light = Light::default();
    light.shaft(reach, time);
    light.flare(0.05, MUZZLE_FLARE, time);
    if reach < BEAM_LENGTH {
        light.flare(reach, IMPACT_FLARE, time);
    }
    light
}

fn laser_mesh(reach: f32, time: f32) -> Mesh {
    let light = laser(reach, time);
    let n = light.positions.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, light.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, light.colors)
        .with_inserted_indices(Indices::U32(light.indices))
}

/// The one laser mesh and its glowing material.
#[derive(Resource, Debug, Default)]
struct LaserLight {
    mesh: Option<Handle<Mesh>>,
    material: Option<Handle<StandardMaterial>>,
}

fn setup_laser(
    mut assets: ResMut<LaserLight>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    assets.mesh = Some(meshes.add(laser_mesh(0.0, 0.0)));
    assets.material = Some(materials.add(StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(3.0, 3.0, 3.0, 1.0)),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }));
}

/// Draws the beam: gives it the shared mesh and stretches that to its reach.
fn draw_laser(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<LaserLight>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    beams: Query<(Entity, &AuroraBeam, Has<Mesh3d>)>,
) {
    let (Some(mesh), Some(material), Some(mut meshes)) = (assets.mesh.clone(), assets.material.clone(), meshes) else {
        return;
    };
    for (entity, beam, drawn) in &beams {
        if !drawn {
            commands.entity(entity).insert((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                NotShadowCaster,
                NoFrustumCulling,
            ));
        }
        if let Some(mut shared) = meshes.get_mut(&mesh) {
            *shared = laser_mesh(beam.reach, time.elapsed_secs());
        }
    }
}

/// Draws AURORA's beam.
pub struct AuroraBeamPlugin;

impl Plugin for AuroraBeamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LaserLight>()
            .add_systems(Startup, setup_laser)
            .add_systems(Update, draw_laser);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::modules::aurora::BEAM_HALF_WIDTH;

    #[test]
    fn the_laser_is_straight_and_its_core_is_no_wider_than_its_hit() {
        for time in [0., 0.37, 4.1] {
            let light = laser(20., time);
            let shaft = &light.positions[..(STEPS + 1) * (2 * PROFILE.len() - 1)];
            for column in shaft.chunks(2 * PROFILE.len() - 1) {
                let sum: f32 = column.iter().map(|p| p[1]).sum();
                assert!(sum.abs() < 1e-4, "it bends at {}", column[0][0]);
            }
            for (p, c) in shaft.iter().zip(&light.colors) {
                assert!(p[1].abs() <= BEAM_HALF_WIDTH || c[3] < 0.35, "bright at {} from the line", p[1]);
            }
        }
    }

    #[test]
    fn only_a_laser_that_hits_something_ends_in_a_glare() {
        let bright_end = |reach: f32| {
            let light = laser(reach, 0.2);
            let beyond = light.positions.iter().filter(|p| p[0] > reach + 0.1).count();
            assert!(light.indices.iter().all(|&i| (i as usize) < light.positions.len()));
            beyond > 0
        };
        assert!(bright_end(7.));
        assert!(!bright_end(BEAM_LENGTH));
    }

    #[test]
    fn the_laser_thins_out_where_it_burns_weaker() {
        let light = laser(BEAM_LENGTH, 0.2);
        let edge = |from: f32, to: f32| {
            light.positions.iter().filter(|p| (from..to).contains(&p[0])).map(|p| p[1]).fold(0., f32::max)
        };
        assert!(edge(20., 40.) < 0.7 * edge(4., FULL_BURN));
    }
}

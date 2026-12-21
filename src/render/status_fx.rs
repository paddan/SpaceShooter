//! How statuses look: small flames on a burning enemy, a green dashed ring
//! around a marked one.

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy_hanabi::prelude::*;

use super::vfx::{Fx, VfxAssets, setup_vfx};
use crate::combat::status::{Burning, Lit};
use crate::core::Collider;

/// Dashes around the mark ring.
pub const RING_DASHES: usize = 12;
/// Share of each dash's slot that is drawn.
const DASH_FILL: f32 = 0.55;
const RING_WIDTH: f32 = 0.07;
/// The ring sits this far outside the enemy's edge.
const RING_GAP: f32 = 0.25;
/// Radians per second the ring turns.
const RING_SPIN: f32 = 1.6;

/// What a status child shows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StatusBadge {
    Flames,
    Ring,
}

/// The mark ring around a unit circle: `RING_DASHES` flat quads.
pub fn dashed_ring() -> Mesh {
    let mut positions = Vec::with_capacity(RING_DASHES * 4);
    let mut indices = Vec::with_capacity(RING_DASHES * 6);
    let slot = std::f32::consts::TAU / RING_DASHES as f32;
    for dash in 0..RING_DASHES {
        let (a, b) = (dash as f32 * slot, (dash as f32 + DASH_FILL) * slot);
        let base = positions.len() as u32;
        for (angle, radius) in [(a, 1.0 - RING_WIDTH), (a, 1.0 + RING_WIDTH), (b, 1.0 - RING_WIDTH), (b, 1.0 + RING_WIDTH)] {
            positions.push([angle.cos() * radius, angle.sin() * radius, 0.0]);
        }
        indices.extend([base, base + 2, base + 1, base + 1, base + 2, base + 3]);
    }
    let n = positions.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; n])
        .with_inserted_indices(Indices::U32(indices))
}

/// Licks of flame rising off a burning enemy.
fn flame_effect() -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetPositionSphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        radius: writer.lit(0.35).expr(),
        dimension: ShapeDimension::Volume,
    };
    let jitter = writer.rand(VectorType::VEC3F) * writer.lit(0.6) - writer.lit(Vec3::splat(0.3));
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, (writer.lit(Vec3::new(-0.6, 1.6, 0.0)) + jitter).expr());
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, writer.lit(0.25).uniform(writer.lit(0.4)).expr());
    let mut colors = bevy_hanabi::Gradient::new();
    colors.add_key(0.0, Vec4::new(4.0, 3.2, 1.6, 1.0));
    colors.add_key(0.4, Vec4::new(3.6, 1.4, 0.3, 0.9));
    colors.add_key(1.0, Vec4::new(1.2, 0.2, 0.05, 0.0));
    let mut size = bevy_hanabi::Gradient::new();
    size.add_key(0.0, Vec3::new(0.22, 0.32, 1.0));
    size.add_key(1.0, Vec3::new(0.06, 0.12, 1.0));
    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    EffectAsset::new(48, SpawnerSettings::rate(36.0.into()), module)
        .with_name("burning")
        .with_simulation_space(SimulationSpace::Global)
        .with_alpha_mode(bevy_hanabi::AlphaMode::Add)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .render(OrientModifier::new(OrientMode::AlongVelocity))
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(colors))
        .render(SizeOverLifetimeModifier { gradient: size, screen_space_size: false })
}

#[derive(Resource, Debug, Default)]
struct StatusAssets {
    flames: Option<Fx>,
    ring: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
}

fn setup_status_fx(
    vfx: Res<VfxAssets>,
    mut assets: ResMut<StatusAssets>,
    effects: Option<ResMut<Assets<EffectAsset>>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if let (Some(mut effects), Some(image)) = (effects, vfx.spark_sprite.clone()) {
        assets.flames = Some(Fx { effect: effects.add(flame_effect()), image });
    }
    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        let green = materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(1.4, 3.4, 0.9, 1.0)),
            unlit: true,
            alpha_mode: bevy::prelude::AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        });
        assets.ring = Some((meshes.add(dashed_ring()), green));
    }
}

/// Gives each new status its badge.
fn show_statuses(
    mut commands: Commands,
    assets: Res<StatusAssets>,
    burning: Query<(Entity, &Transform), Added<Burning>>,
    lit: Query<(Entity, &Transform, Option<&Collider>), Added<Lit>>,
) {
    for (entity, transform) in &burning {
        let mut badge = commands.spawn((
            StatusBadge::Flames,
            Transform::from_xyz(0.0, 0.0, 0.2).with_scale(transform.scale.recip()),
            ChildOf(entity),
        ));
        if let Some(fx) = assets.flames.as_ref() {
            badge.insert((ParticleEffect::new(fx.effect.clone()), EffectMaterial { images: vec![fx.image.clone()] }));
        }
    }
    for (entity, transform, collider) in &lit {
        let radius = collider.map_or(0.5, |collider| collider.radius) + RING_GAP;
        let mut badge = commands.spawn((
            StatusBadge::Ring,
            Transform::from_xyz(0.0, 0.0, 0.25).with_scale(transform.scale.recip() * radius),
            Visibility::default(),
            ChildOf(entity),
        ));
        if let Some((mesh, material)) = assets.ring.clone() {
            badge.insert((Mesh3d(mesh), MeshMaterial3d(material), NotShadowCaster));
        }
    }
}

/// Takes badges away when their status ends.
fn hide_statuses(
    mut commands: Commands,
    mut burnt: RemovedComponents<Burning>,
    mut unlit: RemovedComponents<Lit>,
    badges: Query<(Entity, &StatusBadge, &ChildOf)>,
) {
    let burnt: Vec<Entity> = burnt.read().collect();
    let unlit: Vec<Entity> = unlit.read().collect();
    for (entity, badge, parent) in &badges {
        let ended = match badge {
            StatusBadge::Flames => &burnt,
            StatusBadge::Ring => &unlit,
        };
        if ended.contains(&parent.parent()) {
            commands.entity(entity).despawn();
        }
    }
}

fn spin_rings(time: Res<Time>, mut rings: Query<(&StatusBadge, &mut Transform)>) {
    for (badge, mut transform) in &mut rings {
        if *badge == StatusBadge::Ring {
            transform.rotate_z(RING_SPIN * time.delta_secs());
        }
    }
}

/// Draws statuses.
pub struct StatusFxPlugin;

impl Plugin for StatusFxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StatusAssets>()
            .add_systems(Startup, setup_status_fx.after(setup_vfx))
            .add_systems(Update, (show_statuses, hide_statuses, spin_rings));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::status::{BURN_SECS, Burning, Lit};
    use crate::combat::testkit;

    fn badges(app: &mut App, target: Entity) -> Vec<StatusBadge> {
        let world = app.world_mut();
        world
            .query::<(&StatusBadge, &ChildOf)>()
            .iter(world)
            .filter(|(_, parent)| parent.parent() == target)
            .map(|(badge, _)| *badge)
            .collect()
    }

    #[test]
    fn statuses_show_while_they_last() {
        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, Vec2::new(2., 0.), 99, 0.5);
        app.world_mut().entity_mut(target).insert((Burning { left: BURN_SECS, tick: 0. }, Lit { left: 0.5 }));
        app.update();
        let mut shown = badges(&mut app, target);
        shown.sort_by_key(|badge| *badge as u8);
        assert_eq!(shown, [StatusBadge::Flames, StatusBadge::Ring]);
        testkit::step(&mut app, 240);
        app.update();
        assert!(badges(&mut app, target).is_empty());
    }

    #[test]
    fn ring_is_dashed() {
        let mesh = dashed_ring();
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().len();
        assert_eq!(positions, RING_DASHES * 4);
    }
}

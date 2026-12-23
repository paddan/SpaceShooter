//! How machines arrive where the picture has no edge to come in from.
//!
//! The same enemies burst out of the ground in the classic style. A war
//! machine is not a mole: here it stands on the ground and is beamed in and
//! out, block by block, in a column of light. The one thing that does pass
//! through the ground, the great worm, does so through a gate.
//!
//! Only the picture differs. What can be hit, and when, is the same.

use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::time::Fixed;
use bevy::transform::TransformSystems;

use super::hull::Hull;
use super::surface::{Kit, MachineMaterial, Stuff};
use super::units::{HOT, RED};
use super::{Machine, Presence};
use crate::boss::sandworm::Sandworm;
use crate::core::{Collider, interpolate_transforms};
use crate::enemies::{Enemy, PopsUp};
use crate::hunters::{Locust, Lurk, Poacher};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::{LevelClock, render_distance};

/// Seconds it takes to beam in what does not say so itself.
const ARRIVE_SECS: f32 = 0.35;
/// Seconds a column of light stands.
const COLUMN_SECS: f32 = 0.5;
/// Half the width of the worm's gate along the level, and across it. The
/// ground is flat that far from the play plane.
const GATE: Vec2 = Vec2::new(1.9, 0.95);
/// Keeps light on the ground clear of it.
const LIFT: f32 = 0.05;

/// What a machine's parts hang on.
#[derive(Component, Default)]
pub(super) struct Frame {
    /// How much of the machine is there, from 0 to 1.
    here: f32,
}

/// Light where a machine comes or goes.
#[derive(Component)]
struct Column {
    /// Level x of light that scrolls with the ground. A machine in the
    /// distance keeps its place in the picture, and so does its light.
    ground: Option<f32>,
    size: f32,
    age: f32,
}

#[derive(Component)]
struct Gate {
    open: f32,
}

#[derive(Component)]
struct GateRing;

#[derive(Resource)]
struct Lights {
    column: Handle<Mesh>,
    ring: Handle<Mesh>,
    pit: Handle<Mesh>,
    dark: Handle<StandardMaterial>,
}

/// How much of an ambusher is there. `None` for those that come in over the
/// edge of the picture.
fn here(enemy: &Enemy, poacher: Option<&Poacher>, locust: Option<&Locust>, pops_up: bool) -> Option<f32> {
    if let Some(poacher) = poacher {
        return Some(1. - poacher.sunk());
    }
    let age = match locust.filter(|locust| locust.def.lurk.is_some()) {
        Some(locust) if locust.lurk != Lurk::Out => return Some(0.),
        Some(locust) => locust.age,
        None if pops_up => enemy.age,
        None => return None,
    };
    Some((age / ARRIVE_SECS).clamp(0., 1.))
}

/// The tag that tells the shader how much of a machine is missing.
fn missing(here: f32) -> MeshTag {
    MeshTag::new(((1. - here.clamp(0., 1.)) * 255.).round() as u32)
}

fn tone(light: [f32; 4], alpha: f32) -> [f32; 4] {
    [light[0], light[1], light[2], alpha]
}

/// A hull lying on the ground instead of standing in the picture.
fn flat() -> Transform {
    Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
}

fn column() -> Hull {
    let mut h = Hull::default();
    h.with(flat(), |h| {
        h.ring(1., 0.06, 0.01, 0., std::f32::consts::TAU, tone(HOT, 0.9));
    });
    h.beam(Vec3::ZERO, Vec3::Y * 2.6, 1., 0.7, tone(RED, 1.), 0.16, 0.);
    for (x, z, tall) in [(-0.95, 0., 1.9), (-0.45, 0.4, 2.7), (0.1, -0.5, 2.3), (0.55, 0.35, 2.9), (0.95, 0., 2.)] {
        h.beam(Vec3::new(x, 0., z), Vec3::new(x, tall, z), 0.05, 0.02, tone(HOT, 1.), 0.8, 0.);
    }
    h
}

/// The gate's rim, broken so that its turning shows.
fn ring() -> Hull {
    let mut h = Hull::default();
    h.with(flat(), |h| {
        for i in 0..6 {
            let start = i as f32 * std::f32::consts::TAU / 6.;
            h.ring(1., 0.05, 0.01, start, 0.82, tone(HOT, 0.95));
            h.ring(0.86, 0.025, 0.01, start + 0.5, 0.5, tone(RED, 0.8));
        }
    });
    h
}

fn setup(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    c.insert_resource(Lights {
        column: meshes.add(column().mesh()),
        ring: meshes.add(ring().mesh()),
        pit: meshes.add(Circle::new(0.98).mesh().resolution(48)),
        dark: materials.add(StandardMaterial {
            base_color: Color::linear_rgb(0.012, 0.004, 0.003),
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            ..default()
        }),
    });
}

/// Stands every ambusher on the ground and shows as much of it as is there.
fn beam_ambushers(
    mut c: Commands,
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    terrain: Option<Res<TerrainProfile>>,
    lights: Res<Lights>,
    kit: Res<Kit>,
    enemies: Query<
        (&Machine, &Transform, &Enemy, &Collider, Option<&Poacher>, Option<&Locust>, Has<PopsUp>),
        Without<Frame>,
    >,
    mut frames: Query<(&mut Frame, &mut Transform, &mut Visibility, &Children)>,
    mut plates: Query<(&mut MeshTag, &mut MeshMaterial3d<MachineMaterial>)>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);
    for (machine, root, enemy, collider, poacher, locust, pops_up) in &enemies {
        let Some(now) = here(enemy, poacher, locust, pops_up) else {
            continue;
        };
        let Ok((mut frame, mut place, mut visibility, parts)) = frames.get_mut(machine.frame) else {
            continue;
        };
        let at = root.translation;
        let ground = terrain.as_ref().map(|terrain| terrain.ground_y(distance + at.x));
        let feet = match ground {
            Some(ground) if !pops_up => ground,
            _ => at.y - collider.radius,
        };
        if poacher.is_some() {
            let up = Vec3::Y * (feet + collider.radius - at.y);
            place.translation = root.rotation.inverse() * up;
        }
        if now == frame.here {
            // A machine starts out unseen, and stays so until it moves.
            visibility.set_if_neq(if now > 0. { Visibility::Inherited } else { Visibility::Hidden });
            continue;
        }
        if frame.here == 0. || frame.here == 1. {
            let mut column = c.spawn((
                Column { ground: (!pops_up).then_some(distance + at.x), size: collider.radius * 1.5, age: 0. },
                Transform::from_xyz(at.x, feet + LIFT, at.z).with_scale(Vec3::ZERO),
                Visibility::Inherited,
            ));
            kit.dress(&mut column, Stuff::Beam, lights.column.clone(), false);
        }
        frame.here = now;
        visibility.set_if_neq(if now > 0. { Visibility::Inherited } else { Visibility::Hidden });
        for part in parts {
            if let Ok((mut tag, mut material)) = plates.get_mut(*part) {
                *tag = missing(now);
                let wanted = kit.beamed(tag.value);
                if material.0 != *wanted {
                    material.0 = wanted.clone();
                }
            }
        }
    }
}

/// How wide and tall a column is after `age` seconds: it snaps open, then
/// thins to a line.
fn column_shape(age: f32) -> (f32, f32) {
    let k = (age / COLUMN_SECS).clamp(0., 1.);
    let open = (k * 7.).min(1.);
    (open * (1. - k).powf(1.4), open * (1. - 0.35 * k))
}

fn fade_columns(
    mut c: Commands,
    time: Res<Time>,
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    mut columns: Query<(Entity, &mut Column, &mut Transform)>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);
    for (entity, mut column, mut place) in &mut columns {
        column.age += time.delta_secs();
        let x = column.ground.map_or(place.translation.x, |x| x - distance);
        // Too far off when the level was left or wound back.
        if column.age >= COLUMN_SECS || x.abs() > 60. {
            c.entity(entity).despawn();
            continue;
        }
        let (wide, tall) = column_shape(column.age);
        place.translation.x = x;
        place.scale = Vec3::new(wide, tall, wide) * column.size;
    }
}

/// Holds a gate open where the worm goes through the ground.
fn open_gate(
    mut c: Commands,
    time: Res<Time>,
    presence: Res<Presence>,
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    terrain: Option<Res<TerrainProfile>>,
    lights: Res<Lights>,
    kit: Res<Kit>,
    worms: Query<&Sandworm>,
    mut gates: Query<(Entity, &mut Gate, &mut Transform), Without<GateRing>>,
    mut rings: Query<&mut Transform, With<GateRing>>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);
    let ground = |x: f32| terrain.as_ref().map_or(f32::MIN, |terrain| terrain.ground_y(distance + x));
    let breach = worms.iter().next().filter(|_| presence.0 > 0.).and_then(|worm| worm.breach(ground));
    let Some((entity, mut gate, mut place)) = gates.iter_mut().next() else {
        if let Some(x) = breach {
            let gate = c
                .spawn((
                    Gate { open: 0. },
                    Transform::from_xyz(x, ground(x) + LIFT, 0.).with_scale(Vec3::ZERO),
                    Visibility::Inherited,
                ))
                .id();
            c.spawn((
                Mesh3d(lights.pit.clone()),
                MeshMaterial3d(lights.dark.clone()),
                bevy::light::NotShadowCaster,
                flat(),
                ChildOf(gate),
            ));
            let mut ring = c.spawn((GateRing, Transform::from_xyz(0., 0.02, 0.), ChildOf(gate)));
            kit.dress(&mut ring, Stuff::Beam, lights.ring.clone(), false);
        }
        return;
    };
    let dt = time.delta_secs();
    let wanted = f32::from(breach.is_some());
    gate.open += (wanted - gate.open).clamp(-dt * 2.5, dt * 4.);
    if gate.open <= 0. && breach.is_none() {
        c.entity(entity).despawn();
        return;
    }
    let x = breach.unwrap_or(place.translation.x);
    let slope = (ground(x + GATE.x) - ground(x - GATE.x)) / (2. * GATE.x);
    let size = gate.open * gate.open * (3. - 2. * gate.open);
    // The middle of a crest or a hollow is not where its ends are.
    let height = ground(x).max((ground(x + GATE.x) + ground(x - GATE.x)) / 2.);
    *place = Transform::from_xyz(x, height + LIFT, 0.)
        .with_rotation(Quat::from_rotation_z(slope.atan()))
        .with_scale(Vec3::new(GATE.x * size, 1., GATE.y * size));
    for mut ring in &mut rings {
        ring.rotate_y(dt * 1.9);
    }
}

pub fn register(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        PostUpdate,
        // This frame's place of every machine, in time for its picture.
        (beam_ambushers, fade_columns, open_gate)
            .after(interpolate_transforms)
            .before(TransformSystems::Propagate),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hunters::{LocustDef, SnipeDef, SnipeState};

    fn enemy(age: f32) -> Enemy {
        Enemy { def_id: String::new(), age, spawn: Vec2::ZERO, shots: 0, next_fire: None }
    }

    #[test]
    fn an_ambusher_is_gone_while_it_hides_and_whole_while_it_aims() {
        let def = SnipeDef { hide: 1., aim: 1., beam: 0.4, sink: 1.4 };
        let mut poacher = Poacher { def, state: SnipeState::Hidden { left: 0.5 } };
        let mut last = 0.;
        let mut steps = 0;
        assert_eq!(here(&enemy(3.), Some(&poacher), None, false), Some(0.));
        while !matches!(poacher.state, SnipeState::Aiming { .. }) {
            poacher.step(1. / 120., None, Vec2::ZERO);
            let now = here(&enemy(3.), Some(&poacher), None, false).unwrap();
            assert!(now >= last, "it flickers");
            (last, steps) = (now, steps + 1);
        }
        assert_eq!(last, 1.);
        assert!(steps < 120);
    }

    #[test]
    fn drones_in_the_crop_are_unseen_until_they_fly() {
        let def = LocustDef { speed: 5., turn: 2., chase: 6., cloud: 2., lurk: Some(10.) };
        let mut locust = Locust { def, vel: Vec2::ZERO, age: 0., seed: 1., placed: true, lurk: Lurk::Hiding };
        assert_eq!(here(&enemy(0.), None, Some(&locust), false), Some(0.));
        locust.lurk = Lurk::Waking { left: 0.2 };
        assert_eq!(here(&enemy(0.), None, Some(&locust), false), Some(0.));
        (locust.lurk, locust.age) = (Lurk::Out, 1.);
        assert_eq!(here(&enemy(0.), None, Some(&locust), false), Some(1.));
        // A swarm that flies in over the edge is never beamed.
        locust.def.lurk = None;
        assert_eq!(here(&enemy(0.), None, Some(&locust), false), None);
    }

    #[test]
    fn only_what_pops_up_is_beamed_in() {
        assert_eq!(here(&enemy(0.1), None, None, false), None);
        assert_eq!(here(&enemy(0.), None, None, true), Some(0.));
        assert_eq!(here(&enemy(9.), None, None, true), Some(1.));
    }

    #[test]
    fn a_whole_machine_has_the_tag_every_other_mesh_has() {
        assert_eq!(missing(1.), MeshTag::default());
        assert_eq!(missing(0.).value, 255);
    }

    #[test]
    fn a_column_opens_at_once_and_closes_to_nothing() {
        assert_eq!(column_shape(0.).0, 0.);
        assert!(column_shape(COLUMN_SECS * 0.15).0 > 0.7);
        assert!(column_shape(COLUMN_SECS).0 < 1e-5);
    }
}

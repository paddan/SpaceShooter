//! Laser beams and the sight lines before them.
//!
//! A [`Laser`] is drawn from its [`LaserAim`], which the owner sets every
//! frame (or clears to hide it). While tracking it is a faint red line,
//! locked a brighter, blinking one. Firing, it is a white-hot core inside a
//! wide red glow that flickers, with arcs crackling along it and a flare at
//! the muzzle. Every part is unlit HDR colour drawn additively, so the
//! camera's bloom makes it glow.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// What a sight line or beam shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SightPhase {
    /// A thin line following the target.
    Tracking,
    /// A brighter line that no longer moves: the warning.
    Locked,
    /// The laser itself.
    Firing,
}

/// Where a laser points, relative to the entity it hangs under.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaserAim {
    pub from: Vec2,
    pub dir: Vec2,
    pub phase: SightPhase,
    /// Half the width of the burning beam.
    pub half_width: f32,
    pub length: f32,
}

/// Crackling arcs along a firing beam.
pub const LASER_ARCS: usize = 18;
/// How many times a second the arcs jump to new places.
const ARC_RATE: f32 = 32.0;

/// A laser and its parts.
#[derive(Component, Debug, Clone)]
pub struct Laser {
    pub aim: Option<LaserAim>,
    sight: Entity,
    lock: Entity,
    glow: Entity,
    core: Entity,
    flare: Entity,
    arcs: [Entity; LASER_ARCS],
}

/// Meshes and materials of lasers.
#[derive(Resource, Debug, Clone, Default)]
pub struct LaserAssets {
    bar: Handle<Mesh>,
    ball: Handle<Mesh>,
    tracking: Handle<StandardMaterial>,
    locked: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    core: Handle<StandardMaterial>,
    arc: Handle<StandardMaterial>,
    flare: Handle<StandardMaterial>,
}

fn setup_laser_assets(
    mut commands: Commands,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_mut()) else {
        return;
    };
    let mut light = |r: f32, g: f32, b: f32, a: f32| {
        materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(r, g, b, a)),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            fog_enabled: false,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    let assets = LaserAssets {
        bar: Handle::default(),
        ball: Handle::default(),
        tracking: light(1.8, 0.08, 0.04, 0.55),
        locked: light(6.0, 0.35, 0.15, 1.0),
        glow: light(4.5, 0.18, 0.03, 0.6),
        core: light(16.0, 9.0, 6.0, 1.0),
        arc: light(12.0, 8.0, 3.0, 1.0),
        flare: light(18.0, 6.0, 2.5, 1.0),
    };
    commands.insert_resource(LaserAssets {
        bar: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        ball: meshes.add(Sphere::new(1.0).mesh().ico(2).expect("valid sphere")),
        ..assets
    });
}

/// Spawns a hidden laser under `parent`. Does nothing without assets.
pub fn spawn_laser(commands: &mut Commands, assets: &LaserAssets, parent: Entity) -> Option<Entity> {
    if assets.bar == Handle::default() {
        return None;
    }
    let mut part = |mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>| {
        commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .id()
    };
    let sight = part(&assets.bar, &assets.tracking);
    let lock = part(&assets.bar, &assets.locked);
    let glow = part(&assets.bar, &assets.glow);
    let core = part(&assets.bar, &assets.core);
    let flare = part(&assets.ball, &assets.flare);
    let arcs = std::array::from_fn(|_| part(&assets.bar, &assets.arc));
    let root = commands
        .spawn((
            Laser { aim: None, sight, lock, glow, core, flare, arcs },
            Transform::default(),
            Visibility::Hidden,
            ChildOf(parent),
        ))
        .id();
    commands.entity(root).add_children(&[sight, lock, glow, core, flare]);
    commands.entity(root).add_children(&arcs);
    Some(root)
}

fn hash(a: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65_535.0
}

/// Arc `index` of a beam `length` long and `half_width` wide at `time`:
/// its middle along the beam, its length and its tilt.
pub fn arc_pose(index: usize, time: f32, length: f32, half_width: f32) -> (Vec2, f32, f32) {
    let tick = (time * ARC_RATE) as u32;
    let key = tick.wrapping_mul(977) ^ (index as u32).wrapping_mul(0x51ED);
    // Most arcs crackle near the muzzle, where the beam is fiercest.
    let along = hash(key).powf(1.6) * length.min(32.0);
    let side = (hash(key ^ 0xA1) - 0.5) * half_width * 3.4;
    let size = 0.35 + hash(key ^ 0xB2) * 1.2;
    let tilt = (hash(key ^ 0xC3) - 0.5) * 1.9;
    (Vec2::new(along, side), size, tilt)
}

/// Pulse `index` of a machine's beam: bright collars that race out along it at
/// even distances, where a beast's beam crackles. The same three numbers as
/// [`arc_pose`].
fn pulse_pose(index: usize, time: f32, length: f32, half_width: f32) -> (Vec2, f32, f32) {
    let run = (index as f32 / LASER_ARCS as f32 + time * 1.4).fract();
    (Vec2::new(run * length.min(32.0), 0.0), half_width * (3.0 - 1.2 * run), std::f32::consts::FRAC_PI_2)
}

fn draw_lasers(
    time: Res<Time>,
    vfx: Option<Res<super::vfx::VfxAssets>>,
    mut lasers: Query<(&Laser, &mut Transform, &mut Visibility)>,
    mut parts: Query<(&mut Transform, &mut Visibility), Without<Laser>>,
) {
    let t = time.elapsed_secs();
    let machines = vfx.is_some_and(|vfx| vfx.machines);
    for (laser, mut transform, mut visibility) in &mut lasers {
        let Some(aim) = laser.aim else {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
            continue;
        };
        *visibility = Visibility::Inherited;
        *transform = Transform::from_translation(aim.from.extend(0.25)).with_rotation(Quat::from_rotation_z(aim.dir.to_angle()));
        let length = aim.length;
        let mut set = |entity: Entity, shown: bool, pose: Transform| {
            if let Ok((mut transform, mut visibility)) = parts.get_mut(entity) {
                let wanted = if shown { Visibility::Inherited } else { Visibility::Hidden };
                if *visibility != wanted {
                    *visibility = wanted;
                }
                if shown {
                    *transform = pose;
                }
            }
        };
        let bar = |width: f32| Transform::from_xyz(length * 0.5, 0.0, 0.0).with_scale(Vec3::new(length, width, width));
        let firing = aim.phase == SightPhase::Firing;
        let hw = aim.half_width;
        set(laser.sight, aim.phase == SightPhase::Tracking, bar(hw * 0.14));
        // The locked line blinks: the shot is coming.
        let blink = if (t * 16.0).sin() > -0.3 { 1.0 } else { 0.45 };
        set(laser.lock, aim.phase == SightPhase::Locked, bar(hw * 0.4 * blink));
        let flicker = 1.0 + 0.18 * (t * 61.0).sin() + 0.12 * (t * 143.0).sin();
        // A machine's beam is as wide but steady, with a thin, straight core.
        let (glow, core) = if machines { (2.6, 0.42) } else { (2.6 * flicker, 0.75 * (2.0 - flicker)) };
        set(laser.glow, firing, bar(hw * glow));
        set(laser.core, firing, bar(hw * core));
        let flare = match aim.phase {
            SightPhase::Tracking => hw * 0.5,
            SightPhase::Locked => hw * (0.9 + 0.3 * (t * 16.0).sin()),
            SightPhase::Firing => hw * 2.2 * flicker,
        };
        set(laser.flare, true, Transform::from_scale(Vec3::splat(flare)));
        for (i, &arc) in laser.arcs.iter().enumerate() {
            let (at, size, tilt) = if machines { pulse_pose(i, t, length, hw) } else { arc_pose(i, t, length, hw) };
            let pose = Transform::from_translation(at.extend(0.0))
                .with_rotation(Quat::from_rotation_z(tilt))
                .with_scale(Vec3::new(size, 0.07, 0.07));
            set(arc, firing, pose);
        }
    }
}

/// Sets up laser assets and draws every laser.
pub struct LaserPlugin;

impl Plugin for LaserPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LaserAssets>()
            .add_systems(Startup, setup_laser_assets)
            .add_systems(PostUpdate, draw_lasers.before(bevy::transform::TransformSystems::Propagate));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arcs_crackle_along_the_beam_and_jump_about() {
        let poses: Vec<_> = (0..LASER_ARCS).map(|i| arc_pose(i, 1.0, 40.0, 0.3)).collect();
        assert!(poses.iter().all(|(at, size, _)| (0.0..=32.0).contains(&at.x) && at.y.abs() <= 0.3 * 1.7 + 1e-4 && *size > 0.3));
        let near = poses.iter().filter(|(at, ..)| at.x < 12.0).count();
        assert!(near > LASER_ARCS / 2, "mostly near the muzzle: {near}");
        let later = arc_pose(0, 1.0 + 1.0 / ARC_RATE, 40.0, 0.3);
        assert_ne!(poses[0], later, "they jump each tick");
    }

    #[test]
    fn a_machines_pulses_keep_their_distance_and_race_outwards() {
        let mut at: Vec<f32> = (0..LASER_ARCS).map(|i| pulse_pose(i, 0.3, 40.0, 0.3).0.x).collect();
        at.sort_by(f32::total_cmp);
        let gap = 32.0 / LASER_ARCS as f32;
        assert!(at.windows(2).all(|pair| (pair[1] - pair[0] - gap).abs() < 1e-3), "{at:?}");
        assert!(pulse_pose(0, 0.02, 40.0, 0.3).0.x > pulse_pose(0, 0.0, 40.0, 0.3).0.x);
    }
}

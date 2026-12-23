//! Living enemies: body language, moving parts, damage and death collapse.
//!
//! The enemy models are exported with named parts (see
//! `art/blender/export_enemy_parts.py`). When a model's scene is ready the
//! parts are collected into an [`EnemyRig`] on the enemy, and the systems
//! here move them from pure functions of speed, time, shots and health.

use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use crate::core::{FIXED_HZ, PlanePos};
use std::f32::consts::{PI, TAU};

use bevy_hanabi::{EffectMaterial, ParticleEffect};

use crate::combat::Health;
use crate::enemies::{Enemy, EnemyBehaviour, Leaper, LEAP_WINDUP, PathDef};
use crate::core::Collider;
use crate::render::dirt::Ground;
use crate::render::models::{ModelLibrary, spawn_model};
use crate::audio::SoundCue;
use crate::render::vfx::{
    Fx, LARGE_EXPLOSION_RADIUS, LARGE_KILL_SHAKE_AMPLITUDE, LARGE_KILL_SHAKE_SECS, ScreenShake,
    SAND_SPLASH_HEIGHT, VfxAssets, spawn_explosion,
};
use crate::level::timeline::LevelClock;
use crate::player::Player;

/// Which side of the body a paired part is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    L,
    R,
}

/// Fin positions on the gunship.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FinSlot {
    Top,
    Bottom,
    L,
    R,
}

/// A named, animatable part of an enemy model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Body,
    Elytron(Side),
    Mandible(Side),
    /// A leg; `side` is `None` for the drone, whose legs are numbered only.
    Leg { side: Option<Side>, index: u8 },
    Turret,
    Barrel,
    Fin(FinSlot),
    Cannon(Side),
    Claw { index: u8, side: Side },
    /// Any glowing part: engines, vents, the carrier's dome, spore cores.
    Glow,
    /// One of the spore pod's petals, numbered round the core.
    Petal(u8),
    /// A creature's membrane wing.
    Wing(Side),
    WingTip(Side),
    Shin { side: Side, index: u8 },
    /// The stinger glider's tail.
    Tail,
    /// A grazer's neck, which lowers to graze; the head hangs from it.
    Neck,
    /// A grazer's head.
    Head,
    /// A savanna tree's crown, swaying in the wind.
    Canopy,
    /// One blade of a grass tuft, numbered.
    Blade(u8),
}

fn side_of(text: &str) -> Option<Side> {
    match text {
        "L" => Some(Side::L),
        "R" => Some(Side::R),
        _ => None,
    }
}

/// Maps a model node name to its part. Names the export does not produce
/// map to `None`.
pub fn part_for_name(name: &str) -> Option<Part> {
    if name == "Body" {
        return Some(Part::Body);
    }
    if name == "Turret" {
        return Some(Part::Turret);
    }
    if name == "Barrel" {
        return Some(Part::Barrel);
    }
    match name {
        "Neck" => return Some(Part::Neck),
        "Head" => return Some(Part::Head),
        "Canopy" => return Some(Part::Canopy),
        _ => {}
    }
    if let Some(rest) = name.strip_prefix("Blade_") {
        return rest.parse().ok().map(Part::Blade);
    }
    if name == "Glow"
        || name == "RearGlow"
        || name == "Dome_Glow"
        || name == "Core_Glow"
        || name.starts_with("Vent_Glow_")
    {
        return Some(Part::Glow);
    }
    if name == "Tail" {
        return Some(Part::Tail);
    }
    if let Some(rest) = name.strip_prefix("Petal_") {
        return rest.parse().ok().map(Part::Petal);
    }
    if let Some(rest) = name.strip_prefix("Wing_") {
        return side_of(rest).map(Part::Wing);
    }
    if let Some(rest) = name.strip_prefix("Tip_") {
        return side_of(rest).map(Part::WingTip);
    }
    if let Some(rest) = name.strip_prefix("Shin_") {
        let (side, index) = rest.split_at_checked(1)?;
        return Some(Part::Shin { side: side_of(side)?, index: index.parse().ok()? });
    }
    if let Some(rest) = name.strip_prefix("Leg_") {
        let (side, digits) = match rest.split_at_checked(1) {
            Some((first, tail)) if side_of(first).is_some() => (side_of(first), tail),
            _ => (None, rest),
        };
        return digits.parse().ok().map(|index| Part::Leg { side, index });
    }
    if let Some(rest) = name.strip_prefix("Elytron_") {
        return side_of(rest).map(Part::Elytron);
    }
    if let Some(rest) = name.strip_prefix("Mandible_") {
        return side_of(rest).map(Part::Mandible);
    }
    if let Some(rest) = name.strip_prefix("Cannon_") {
        return side_of(rest).map(Part::Cannon);
    }
    if let Some(rest) = name.strip_prefix("Fin_") {
        let slot = match rest {
            "Top" => FinSlot::Top,
            "Bottom" => FinSlot::Bottom,
            "L" => FinSlot::L,
            "R" => FinSlot::R,
            _ => return None,
        };
        return Some(Part::Fin(slot));
    }
    if let Some(rest) = name.strip_prefix("Claw_") {
        let (digits, side) = rest.split_at_checked(rest.len().checked_sub(1)?)?;
        return Some(Part::Claw {
            index: digits.parse().ok()?,
            side: side_of(side)?,
        });
    }
    None
}

/// Largest roll into a turn, in radians.
pub const MAX_BANK: f32 = 0.35;
/// Largest nose-up or nose-down angle, in radians.
pub const MAX_PITCH: f32 = 0.25;
/// Height of the hover bob, in world units.
pub const BOB_AMPLITUDE: f32 = 0.06;
/// How quickly the bank follows its target, per second.
const BANK_RATE: f32 = 6.0;
/// Period of the hover bob, in seconds.
const BOB_PERIOD: f32 = 1.6;

/// Roll into a vertical turn: grows with the vertical speed and, more, with
/// the vertical acceleration, capped at ±[`MAX_BANK`].
pub fn bank_angle(vertical_velocity: f32, vertical_accel: f32) -> f32 {
    (vertical_velocity * 0.02 + vertical_accel * 0.04).clamp(-MAX_BANK, MAX_BANK)
}

/// Nose angle along the path, positive nose-up. Enemies fly towards −x, so
/// the forward speed is `-velocity.x`.
pub fn pitch_angle(velocity: Vec2) -> f32 {
    if velocity == Vec2::ZERO {
        return 0.0;
    }
    (velocity.y.atan2(velocity.x.abs()) * 0.5).clamp(-MAX_PITCH, MAX_PITCH)
}

/// Gentle hover bob at time `t`; `phase` keeps enemies out of step.
pub fn bob(t: f32, phase: f32) -> f32 {
    BOB_AMPLITUDE * (std::f32::consts::TAU * t / BOB_PERIOD + phase).sin()
}

/// Per-enemy state of the body motion, on the enemy root.
#[derive(Component, Debug, Clone, Copy)]
pub struct BodyMotion {
    /// The model child that is tilted and bobbed.
    pub model: Entity,
    phase: f32,
    bank: f32,
    last_velocity: Vec2,
    target_bank: f32,
}

impl BodyMotion {
    pub fn new(model: Entity, seed: u32) -> Self {
        Self {
            model,
            phase: (seed % 97) as f32 * 0.37,
            bank: 0.0,
            last_velocity: Vec2::ZERO,
            target_bank: 0.0,
        }
    }
}

/// Tilts and bobs each flying enemy's model; ground walkers stay level.
fn animate_bodies(
    time: Res<Time>,
    mut enemies: Query<(&PlanePos, &mut BodyMotion, &EnemyBehaviour)>,
    mut models: Query<&mut Transform, With<EnemyModel>>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (pos, mut body, behaviour) in &mut enemies {
        let Ok(mut model) = models.get_mut(body.model) else {
            continue;
        };
        if matches!(behaviour.path, PathDef::Ground { .. }) {
            continue;
        }
        let velocity = (pos.curr - pos.prev) * FIXED_HZ as f32;
        if velocity != body.last_velocity {
            let accel = (velocity.y - body.last_velocity.y) * FIXED_HZ as f32;
            body.target_bank = bank_angle(velocity.y, accel);
            body.last_velocity = velocity;
        }
        let follow = 1.0 - (-BANK_RATE * dt).exp();
        body.bank += (body.target_bank - body.bank) * follow;
        model.translation.y = bob(t, body.phase);
        model.rotation = Quat::from_rotation_z(-pitch_angle(velocity)) * Quat::from_rotation_x(body.bank);
    }
}

/// Ground covered per full stride of the walker's legs.
const STRIDE: f32 = 1.8;
/// Leg swing amplitude, in radians.
const LEG_SWING: f32 = 0.45;
/// Recoil lasts this long after a shot.
const RECOIL_SECS: f32 = 0.25;
/// Mandibles snap shut this long after a shot.
const SNAP_SECS: f32 = 0.2;
/// How far a barrel or cannon kicks back, in model units.
const RECOIL_DISTANCE: f32 = 0.15;

/// Gait phase after moving `distance_moved` along the ground (signed).
pub fn gait_phase(phase: f32, distance_moved: f32) -> f32 {
    phase + TAU * distance_moved / STRIDE
}

/// Forward/back swing of one walker leg. A tripod gait: left 0 and 2 move
/// with right 1, the other three in opposition.
pub fn leg_swing(gait_phase: f32, leg_index: u8, side: Side) -> f32 {
    let group = (leg_index as u32 + if side == Side::R { 1 } else { 0 }) % 2;
    LEG_SWING * (gait_phase + group as f32 * PI).sin()
}

/// Opening angle of a wing case: a light flutter, wider in a turn
/// (`turning` 0..1).
pub fn flutter(t: f32, turning: f32) -> f32 {
    0.15 + 0.5 * turning.clamp(0.0, 1.0) + 0.04 * (TAU * 7.0 * t).sin()
}

/// Restless twitch of a drone leg; `seed` sets the leg's own rhythm.
pub fn twitch(t: f32, seed: f32) -> f32 {
    0.3 * (TAU * 9.0 * t + seed).sin() * 0.5 * (1.0 + (1.7 * t + seed).sin())
}

/// Recoil after a shot: 1 at the shot, easing to 0 at [`RECOIL_SECS`].
pub fn recoil(since_shot: f32) -> f32 {
    let left = (1.0 - since_shot / RECOIL_SECS).clamp(0.0, 1.0);
    left * left
}

/// Rotation of a mandible opened by `open` radians: the jaw (reaching
/// towards −x from its base) swings outward, away from the other jaw, and
/// drops a little so the snap reads from the side camera.
pub fn mandible_rotation(side: Side, open: f32) -> Quat {
    let outward = if side == Side::L { -1.0 } else { 1.0 };
    Quat::from_rotation_y(outward * open) * Quat::from_rotation_z(0.6 * open)
}

/// Mandible opening angle after a shot, closing by [`SNAP_SECS`].
pub fn mandible_snap(since_shot: f32) -> f32 {
    0.4 * (1.0 - since_shot / SNAP_SECS).clamp(0.0, 1.0)
}

/// Slow open-and-close of a carrier claw, 0..0.6 rad over about 3 s.
pub fn claw_open(t: f32, phase: f32) -> f32 {
    0.3 * (1.0 - (TAU * t / 3.0 + phase).cos())
}

/// Scale of a glowing part: a breathing 0.9..1.15 pulse, flashing brighter
/// right after a shot (`flash` 0..1).
pub fn glow_pulse(t: f32, phase: f32, flash: f32) -> f32 {
    1.025 + 0.125 * (TAU * t / 1.3 + phase).sin() + 0.3 * flash
}

/// Barrel elevation towards `target`, measured from straight ahead (−x),
/// positive upwards, limited to ±0.9 rad.
pub fn turret_aim(turret: Vec2, target: Vec2) -> f32 {
    let to = target - turret;
    to.y.atan2(-to.x).clamp(-0.9, 0.9)
}

/// How far the spore pod's petals are open, 0..1: they open in the last
/// moments before a volley and close again after it.
pub fn petal_open(until_shot: f32, since_shot: f32) -> f32 {
    let before = 1.0 - smoothstep(0.2, 0.8, until_shot);
    let after = 1.0 - smoothstep(0.3, 0.9, since_shot);
    before.max(after)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Rotation of petal `index` opened by `open` (0..1): it tips outward,
/// away from the core. Petal `i` sits at angle `i · 2π/5` round the core,
/// which in glTF axes is the direction `(cos a, 0, −sin a)`.
pub fn petal_rotation(index: u8, open: f32) -> Quat {
    if open <= 0.0 {
        return Quat::IDENTITY;
    }
    let a = index as f32 * TAU / 5.0;
    let radial = Vec3::new(a.cos(), 0.0, -a.sin());
    Quat::from_axis_angle(Vec3::Y.cross(radial).normalize(), 0.9 * open)
}

/// Rotation of a membrane wing raised by `flap` radians: both wing tips go
/// up together. The left wing points along −z, the right along +z.
pub fn wing_rotation(side: Side, flap: f32) -> Quat {
    let sign = if side == Side::L { 1.0 } else { -1.0 };
    Quat::from_rotation_x(sign * flap)
}

/// A loaded stance before takeoff, then a tuck that eases out before landing.
fn leap_pose(leaper: Option<&Leaper>) -> (f32, f32) {
    let Some(beast) = leaper else { return (0.0, 0.0) };
    let Some(t) = beast.since else { return (0.0, 0.0) };
    let air = ((t - LEAP_WINDUP) / beast.def.secs.max(0.001)).clamp(0.0, 1.0);
    let load = smoothstep(0.0, LEAP_WINDUP, t) * (1.0 - smoothstep(0.0, 0.14, air));
    (load, (PI * air).sin().max(0.0))
}

/// Paired legs alternate support. Flex the lower joint on the return stroke
/// and counter-rotate the thigh so the foot lifts under the hip.
pub(crate) fn stride_angles(gait: f32, index: u8, side: Side, load: f32, tuck: f32) -> (f32, f32) {
    let phase = gait + index as f32 * (PI + 0.19) + if side == Side::R { PI } else { 0.0 };
    let stride = (1.0 - tuck) * (1.0 - load);
    let flex = 0.68 * phase.cos().max(0.0).powi(2) * stride + 0.57 * load + 0.89 * tuck;
    let knee = if index == 2 { flex } else { -flex };
    (LEG_SWING * phase.sin() * stride - knee * 0.46, knee)
}

fn wing_stroke(t: f32, seed: f32, turning: f32) -> (f32, f32) {
    let phase = TAU * (2.18 + 0.19 * seed.sin()) * t + seed;
    let glide = smoothstep(0.44, 0.91, (2.65 * t + seed).sin()) * (1.0 - turning.min(1.0));
    let beat = 1.0 - 0.86 * glide;
    let arm = beat * (0.62 * phase.sin() - 0.105 * (2.0 * phase).sin());
    let tip = beat * (0.37 * (phase - 1.15).sin() - 0.16);
    (arm, tip)
}

/// Per-enemy state of the part animation, on the enemy root.
#[derive(Component, Debug, Clone, Copy)]
pub struct PartMotion {
    gait: f32,
    last_shots: u32,
    since_shot: f32,
    aim: f32,
    seed: f32,
}

impl Default for PartMotion {
    fn default() -> Self {
        Self {
            gait: 0.0,
            last_shots: 0,
            since_shot: 10.0,
            aim: 0.0,
            seed: 0.0,
        }
    }
}

impl PartMotion {
    pub fn new(seed: u32) -> Self {
        Self {
            gait: (seed % 53) as f32 * 0.71,
            seed: (seed % 89) as f32 * 0.61,
            ..default()
        }
    }
}

/// Moves every rigged part from its rest pose.
fn animate_parts(
    time: Res<Time>,
    clock: Option<Res<LevelClock>>,
    players: Query<&PlanePos, With<Player>>,
    mut enemies: Query<(&Enemy, &PlanePos, &mut PartMotion, Option<&EnemyRig>, Option<&Leaper>)>,
    mut transforms: Query<&mut Transform>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let scroll = clock.map_or(0.0, |clock| clock.speed);
    let player = players.iter().next().map(|pos| pos.curr);
    for (enemy, pos, mut motion, rig, leaper) in &mut enemies {
        motion.since_shot += dt;
        if enemy.shots != motion.last_shots {
            motion.last_shots = enemy.shots;
            motion.since_shot = 0.0;
        }
        // Walking speed over the ground, which scrolls towards −x.
        let ground_speed = (pos.curr.x - pos.prev.x) * FIXED_HZ as f32 + scroll;
        motion.gait = gait_phase(motion.gait, -ground_speed * dt);
        if let Some(player) = player {
            motion.aim = turret_aim(pos.curr, player);
        }
        let Some(rig) = rig else {
            continue;
        };
        let climb = ((pos.curr.y - pos.prev.y) * FIXED_HZ as f32 / 4.0).clamp(-1.0, 1.0);
        let turning = climb.abs();
        let kick = recoil(motion.since_shot);
        let (load, tuck) = leap_pose(leaper);
        let (arm, tip) = wing_stroke(t, motion.seed, turning);
        let herd = rig.parts.iter().any(|(p, ..)| matches!(p, Part::Shin { .. }));
        let breath = (t * 4.1 + motion.seed).sin();
        let stride = (motion.gait * 2.0).sin() * (1.0 - tuck);
        for (i, (part, entity, rest)) in rig.parts.iter().enumerate() {
            let Ok(mut transform) = transforms.get_mut(*entity) else {
                continue;
            };
            let phase = motion.seed + i as f32 * 0.9;
            let (rotation, offset, scale) = match *part {
                Part::Body if herd => (
                    Quat::from_rotation_z(0.03 * stride - 0.11 * tuck),
                    Vec3::Y * (0.021 * stride + 0.009 * breath - 0.102 * load),
                    1.0,
                ),
                Part::Head => {
                    let nod = if herd { 0.06 * stride + 0.22 * load } else { -0.07 * arm };
                    (Quat::from_rotation_z(nod - motion.aim * 0.28 + 0.04 * breath), Vec3::ZERO, 1.0)
                }
                Part::Shin { side, index } => {
                    let (_, knee) = stride_angles(motion.gait, index, side, load, tuck);
                    (Quat::from_rotation_z(knee), Vec3::ZERO, 1.0)
                }
                Part::Leg { side: Some(side), index } if herd => {
                    let (hip, _) = stride_angles(motion.gait, index, side, load, tuck);
                    (Quat::from_rotation_z(hip), Vec3::ZERO, 1.0)
                }
                Part::Body | Part::Neck | Part::Canopy | Part::Blade(_) => continue,
                Part::Leg { side: Some(side), index } => {
                    (Quat::from_rotation_z(leg_swing(motion.gait, index, side)), Vec3::ZERO, 1.0)
                }
                Part::Leg { side: None, .. } => {
                    (Quat::from_rotation_z(twitch(t, phase) - 0.31 * climb + 0.19 * kick), Vec3::ZERO, 1.0)
                }
                Part::Elytron(side) => {
                    let sign = if side == Side::L { 1.0 } else { -1.0 };
                    (Quat::from_rotation_x(sign * (flutter(t + motion.seed, turning) + 0.12 * kick)), Vec3::ZERO, 1.0)
                }
                Part::Mandible(side) => {
                    let open = mandible_snap(motion.since_shot)
                        + 0.05 * (1.0 + (TAU * 1.1 * t + phase).sin());
                    (mandible_rotation(side, open), Vec3::ZERO, 1.0)
                }
                Part::Turret => (Quat::IDENTITY, Vec3::ZERO, 1.0),
                Part::Barrel => (
                    Quat::from_rotation_z(-motion.aim),
                    Vec3::X * kick * RECOIL_DISTANCE,
                    1.0,
                ),
                Part::Fin(slot) => {
                    let shiver = 0.04 * (TAU * 9.0 * t + phase).sin() + 0.19 * climb;
                    let rotation = match slot {
                        FinSlot::Top | FinSlot::Bottom => Quat::from_rotation_x(shiver),
                        FinSlot::L | FinSlot::R => Quat::from_rotation_y(shiver),
                    };
                    (rotation, Vec3::ZERO, 1.0)
                }
                Part::Cannon(_) => (Quat::IDENTITY, Vec3::X * kick * RECOIL_DISTANCE, 1.0),
                Part::Claw { side, index } => {
                    let sign = if side == Side::L { 1.0 } else { -1.0 };
                    (Quat::from_rotation_x(sign * claw_open(t, motion.seed + index as f32 * 0.74)), Vec3::ZERO, 1.0)
                }
                Part::Glow if herd => continue,
                Part::Glow => (Quat::IDENTITY, Vec3::ZERO, glow_pulse(t, phase, kick)),
                Part::Petal(index) => {
                    let until = enemy.next_fire.map_or(9.0, |next| next - enemy.age);
                    let open = petal_open(until, motion.since_shot);
                    (petal_rotation(index, open), Vec3::ZERO, 1.0)
                }
                Part::Wing(side) => (wing_rotation(side, arm), Vec3::ZERO, 1.0),
                Part::WingTip(side) => (wing_rotation(side, tip), Vec3::ZERO, 1.0),
                Part::Tail => (
                    Quat::from_rotation_z(0.13 * (TAU * 0.9 * t + phase).sin() - 0.12 * tuck - 0.09 * arm),
                    Vec3::ZERO,
                    1.0,
                ),
            };
            transform.rotation = rest.rotation * rotation;
            transform.translation = rest.translation + rest.rotation * offset;
            transform.scale = rest.scale * scale;
        }
    }
}

/// 0 above half health, 1 (smoke) from half, 2 (smoke and sparks) from a
/// quarter.
pub fn damage_stage(hp: i32, max: i32) -> u8 {
    if max <= 0 {
        return 0;
    }
    if hp * 4 <= max {
        2
    } else if hp * 2 <= max {
        1
    } else {
        0
    }
}

/// Smoke streaming from a damaged enemy.
#[derive(Component, Debug, Clone, Copy)]
pub struct DamageSmoke;
/// Sparks from a badly damaged enemy.
#[derive(Component, Debug, Clone, Copy)]
pub struct DamageSparks;

/// The highest damage stage whose effects an enemy already shows.
#[derive(Component, Debug, Default, Clone, Copy)]
struct DamageShown(u8);

fn spawn_effect_child(commands: &mut Commands, parent: Entity, fx: &Option<Fx>, marker: impl Bundle) {
    let mut child = commands.spawn((marker, Transform::default(), ChildOf(parent)));
    if let Some(fx) = fx {
        child.insert((
            ParticleEffect::new(fx.effect.clone()),
            EffectMaterial {
                images: vec![fx.image.clone()],
            },
        ));
    }
}

/// Adds smoke and then sparks as an enemy's health drops.
fn update_damage_effects(
    mut commands: Commands,
    vfx: Option<Res<VfxAssets>>,
    mut enemies: Query<(Entity, &Health, Option<&mut DamageShown>), With<Enemy>>,
) {
    let none = None;
    for (enemy, health, shown) in &mut enemies {
        let stage = damage_stage(health.hp, health.max);
        let already = shown.as_ref().map_or(0, |shown| shown.0);
        if stage <= already {
            continue;
        }
        if already < 1 {
            let fx = vfx.as_ref().map_or(&none, |vfx| &vfx.damage_smoke);
            spawn_effect_child(&mut commands, enemy, fx, DamageSmoke);
        }
        if stage >= 2 {
            let fx = vfx.as_ref().map_or(&none, |vfx| &vfx.damage_sparks);
            spawn_effect_child(&mut commands, enemy, fx, DamageSparks);
        }
        match shown {
            Some(mut shown) => shown.0 = stage,
            None => {
                commands.entity(enemy).insert(DamageShown(stage));
            }
        }
    }
}

/// Engine flames on the rear and vent glows of flying enemies, once their rig
/// is known. Ground walkers and the dome glow get none.
fn attach_enemy_engines(
    mut commands: Commands,
    vfx: Option<Res<VfxAssets>>,
    rigs: Query<(&EnemyRig, &EnemyBehaviour), Added<EnemyRig>>,
    names: Query<&Name>,
) {
    let Some(flame) = vfx.as_ref().and_then(|vfx| vfx.engine_flame.as_ref()) else {
        return;
    };
    for (rig, behaviour) in &rigs {
        if matches!(behaviour.path, PathDef::Ground { .. }) {
            continue;
        }
        for (part, entity, _) in &rig.parts {
            let is_engine = names.get(*entity).is_ok_and(|name| {
                name.as_str() == "RearGlow" || name.as_str().starts_with("Vent_Glow_")
            });
            if *part != Part::Glow || !is_engine {
                continue;
            }
            // The flame blows towards local −x; enemies fly towards −x, so
            // turn it round to trail behind them.
            commands.spawn((
                ParticleEffect::new(flame.effect.clone()),
                EffectMaterial {
                    images: vec![flame.image.clone()],
                },
                Transform::from_rotation(Quat::from_rotation_y(PI)).with_scale(Vec3::splat(0.6)),
                ChildOf(*entity),
            ));
        }
    }
}

/// How long a dying enemy collapses before it explodes.
pub const COLLAPSE_SECS: f32 = 0.4;
/// Downward pull on a tumbling wreck.
const COLLAPSE_GRAVITY: f32 = 12.0;
/// A falling wreck hits the ground when its centre is this much of its radius
/// above it.
const WRECK_BELLY: f32 = 0.6;
/// How far a walker sinks onto its legs.
const SINK_DEPTH: f32 = 0.6;

/// Enemies whose death is shown by a collapse; their explosion waits for it.
#[derive(Resource, Debug, Default)]
pub struct CollapsingEnemies(pub std::collections::HashSet<Entity>);

/// How a dead enemy collapses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollapseStyle {
    /// Flyers tumble and dive.
    Tumble,
    /// Walkers sink onto their legs.
    Sink,
}

/// A purely visual wreck playing the death collapse. It has no gameplay
/// components: it cannot be hit and cannot hurt.
#[derive(Component, Debug, Clone, Copy)]
pub struct Collapse {
    pub age: f32,
    pub style: CollapseStyle,
    pub velocity: Vec2,
    pub radius: f32,
    /// Where the enemy died.
    pub start: Vec3,
    /// How it lay on the ground.
    pub lie: Quat,
    /// The dead enemy, whose explosion this wreck stands in for.
    pub enemy: Entity,
}

/// Offset and roll of a collapsing wreck `age` seconds after death.
pub fn collapse_offset(style: CollapseStyle, age: f32, velocity: Vec2) -> (Vec2, f32) {
    match style {
        CollapseStyle::Tumble => (
            velocity * age - Vec2::Y * 0.5 * COLLAPSE_GRAVITY * age * age,
            3.0 * age,
        ),
        CollapseStyle::Sink => {
            let done = (age / COLLAPSE_SECS).clamp(0.0, 1.0);
            (-Vec2::Y * SINK_DEPTH * done * (2.0 - done), 0.15 * done)
        }
    }
}

/// Starts the collapse when an enemy is removed after dying. Enemies removed
/// for other reasons (off screen, checkpoint restart) still have health and
/// get none.
fn start_collapse(
    remove: On<Remove<Enemy>>,
    mut commands: Commands,
    enemies: Query<(
        &Health,
        &EnemyBehaviour,
        &PlanePos,
        Option<&Collider>,
        Option<&Transform>,
        Option<&DamageShown>,
    )>,
    library: Option<Res<ModelLibrary>>,
    defenders: Option<Res<crate::veyra::DefenderModels>>,
    vfx: Option<Res<VfxAssets>>,
    mut collapsing: ResMut<CollapsingEnemies>,
) {
    let Ok((health, behaviour, pos, collider, transform, damage)) = enemies.get(remove.entity) else {
        return;
    };
    if health.hp > 0 {
        return;
    }
    let style = if matches!(behaviour.path, PathDef::Ground { .. }) {
        CollapseStyle::Sink
    } else {
        CollapseStyle::Tumble
    };
    let start = transform.map_or(pos.curr.extend(0.0), |t| t.translation);
    let wreck = commands
        .spawn((
            Collapse {
                age: 0.0,
                style,
                velocity: (pos.curr - pos.prev) * FIXED_HZ as f32,
                radius: collider.map_or(0.5, |c| c.radius),
                start,
                lie: match style {
                    CollapseStyle::Sink => transform.map_or(Quat::IDENTITY, |t| t.rotation),
                    CollapseStyle::Tumble => Quat::IDENTITY,
                },
                enemy: remove.entity,
            },
            Transform::from_translation(start),
            Visibility::default(),
        ))
        .id();
    // A damaged enemy keeps smoking as it goes down.
    let stage = damage.map_or(0, |shown| shown.0);
    let none = None;
    if stage >= 1 {
        let fx = vfx.as_ref().map_or(&none, |vfx| &vfx.damage_smoke);
        spawn_effect_child(&mut commands, wreck, fx, DamageSmoke);
    }
    if stage >= 2 {
        let fx = vfx.as_ref().map_or(&none, |vfx| &vfx.damage_sparks);
        spawn_effect_child(&mut commands, wreck, fx, DamageSparks);
    }
    if let Some(bank) = defenders.as_deref() {
        bank.attach(&mut commands, wreck, &behaviour.model, collider.map_or(0.5, |c| c.radius));
    }
    if let Some(library) = library.filter(|lib| lib.has(&behaviour.model)) {
        let model = spawn_model(&mut commands, &library, &behaviour.model);
        commands.entity(model).insert(ChildOf(wreck));
    }
    collapsing.0.insert(remove.entity);
}

/// Plays the collapse, then explodes the wreck: in the air, or when it
/// crashes into the ground.
fn tick_collapses(
    mut commands: Commands,
    time: Res<Time>,
    vfx: Option<Res<VfxAssets>>,
    mut shake: Option<ResMut<ScreenShake>>,
    mut collapsing: ResMut<CollapsingEnemies>,
    mut sound: MessageWriter<SoundCue>,
    ground: Ground,
    mut wrecks: Query<(Entity, &mut Collapse, &mut Transform, Option<&crate::machines::Machine>)>,
) {
    for (entity, mut collapse, mut transform, machine) in &mut wrecks {
        collapse.age += time.delta_secs();
        let (mut offset, mut roll) = collapse_offset(collapse.style, collapse.age, collapse.velocity);
        if let Some(machine) = machine {
            if collapse.style == CollapseStyle::Sink {
                // A vehicle has no legs to sink onto: it blows up where it
                // stands instead of going down through the ground.
                offset = Vec2::ZERO;
                roll = 0.0;
            } else if machine.level {
                // A winged machine drops flat, as it flew.
                roll = 0.0;
            }
        }
        transform.translation = collapse.start + offset.extend(0.0);
        transform.rotation = collapse.lie * Quat::from_rotation_z(roll);
        let mut crashed = false;
        if collapse.style == CollapseStyle::Tumble
            && let Some(surface) = ground.height(transform.translation.x)
        {
            let lowest = surface + collapse.radius * WRECK_BELLY;
            crashed = transform.translation.y <= lowest;
            transform.translation.y = transform.translation.y.max(lowest);
        }
        if crashed || collapse.age >= COLLAPSE_SECS {
            // The boom, the shake and the fireball all come now, not at the
            // moment of death.
            let large = collapse.radius >= LARGE_EXPLOSION_RADIUS;
            if let Some(vfx) = vfx.as_deref() {
                let at = transform.translation.truncate();
                spawn_explosion(&mut commands, vfx, at, large);
                let reach = if crashed { collapse.radius + SAND_SPLASH_HEIGHT } else { SAND_SPLASH_HEIGHT };
                ground.blast(&mut commands, vfx, at, reach, large);
            }
            sound.write(if large { SoundCue::HeavyImpact } else { SoundCue::Explosion });
            if large && let Some(shake) = shake.as_mut() {
                shake.trigger(LARGE_KILL_SHAKE_SECS, LARGE_KILL_SHAKE_AMPLITUDE);
            }
            collapsing.0.remove(&collapse.enemy);
            commands.entity(entity).despawn();
        }
    }
}

/// Marks the model root spawned as a child of an enemy.
#[derive(Component, Debug, Clone, Copy)]
pub struct EnemyModel;

/// The enemy's animatable parts with their rest poses, on the enemy root.
#[derive(Component, Debug, Clone)]
pub struct EnemyRig {
    /// The model root (the [`EnemyModel`] child).
    pub model: Entity,
    pub parts: Vec<(Part, Entity, Transform)>,
}

impl Default for EnemyRig {
    fn default() -> Self {
        Self {
            model: Entity::PLACEHOLDER,
            parts: Vec::new(),
        }
    }
}

/// Collects the named parts below `model`. Models without named parts, such
/// as placeholders, give an empty rig.
pub fn build_rig(
    model: Entity,
    children: &Query<&Children>,
    named: &Query<(&Name, &Transform)>,
) -> EnemyRig {
    let parts = children
        .iter_descendants(model)
        .filter_map(|entity| {
            let (name, transform) = named.get(entity).ok()?;
            Some((part_for_name(name.as_str())?, entity, *transform))
        })
        .collect();
    EnemyRig { model, parts }
}

/// Builds the rig once an enemy model's scene has spawned.
fn rig_enemy_model(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    models: Query<&ChildOf, With<EnemyModel>>,
    children: Query<&Children>,
    named: Query<(&Name, &Transform)>,
) {
    let Ok(parent) = models.get(ready.entity) else {
        return;
    };
    let rig = build_rig(ready.entity, &children, &named);
    commands.entity(parent.parent()).try_insert(rig);
}

/// Wires up the living-enemy systems.
pub struct EnemyMotionPlugin;

impl Plugin for EnemyMotionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CollapsingEnemies>()
            .add_observer(rig_enemy_model)
            .add_observer(start_collapse)
            .add_systems(
                Update,
                (update_damage_effects, attach_enemy_engines, tick_collapses),
            )
            .add_systems(
            PostUpdate,
            (animate_bodies, animate_parts).before(bevy::transform::TransformSystems::Propagate),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn return_stroke_flexes_one_knee_while_the_other_supports() {
        let (_, left) = stride_angles(0.0, 0, Side::L, 0.0, 0.0);
        let (_, right) = stride_angles(0.0, 0, Side::R, 0.0, 0.0);
        assert!(left < -0.5 && right.abs() < 1e-5);
        for side in [Side::L, Side::R] {
            let (hip, knee) = stride_angles(1.0, 0, side, 0.0, 1.0);
            assert!(hip > 0.0 && knee < left);
        }
    }

    #[test]
    fn wingtips_lag_the_arm_at_midstroke() {
        let (arm, tip) = wing_stroke(0.0, 0.0, 0.0);
        assert!(arm.abs() < 1e-5 && tip < -0.35);
    }

    #[test]
    fn legs_stand_still_without_motion() {
        assert_eq!(gait_phase(1.25, 0.0), 1.25);
        assert!(gait_phase(0.0, 0.9) > 0.0);
    }

    #[test]
    fn tripod_gait_alternates() {
        let left = leg_swing(FRAC_PI_2, 0, Side::L);
        let right = leg_swing(FRAC_PI_2, 0, Side::R);
        assert!(left * right < 0.0, "left {left}, right {right}");
        assert!(left.abs() <= 0.45 + 1e-6);
    }

    #[test]
    fn recoil_returns() {
        assert_eq!(recoil(0.0), 1.0);
        assert_eq!(recoil(0.25), 0.0);
        assert_eq!(recoil(3.0), 0.0);
        assert_eq!(mandible_snap(0.2), 0.0);
        assert!(mandible_snap(0.0) > 0.0);
    }

    #[test]
    fn turret_points_at_the_player() {
        assert!(turret_aim(Vec2::ZERO, Vec2::new(-10.0, 0.0)).abs() < 1e-5);
        assert!(turret_aim(Vec2::ZERO, Vec2::new(-10.0, 4.0)) > 0.0);
        assert!((turret_aim(Vec2::ZERO, Vec2::new(10.0, 0.1)).abs() - 0.9).abs() < 1e-5);
    }

    #[test]
    fn glow_pulse_differs_per_phase() {
        let a = glow_pulse(1.0, 0.0, 0.0);
        let b = glow_pulse(1.0, 1.7, 0.0);
        assert!(a != b);
        for v in [a, b] {
            assert!((0.9..=1.15).contains(&v), "{v}");
        }
        assert!(glow_pulse(1.0, 0.0, 1.0) > a, "a shot flashes the glow");
    }

    #[test]
    fn claws_and_flutter_stay_in_range() {
        for i in 0..100 {
            let t = i as f32 * 0.07;
            assert!((0.0..=0.6 + 1e-6).contains(&claw_open(t, 0.4)));
            assert!(flutter(t, 1.0) > flutter(t, 0.0));
            assert!(twitch(t, 2.0).abs() <= 0.3 + 1e-6);
        }
    }

    fn game_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::state::app::StatesPlugin,
            crate::GamePlugin,
        ));
        app.update();
        app.update();
        app
    }

    fn test_enemy() -> crate::enemies::Enemy {
        crate::enemies::Enemy {
            def_id: "test".into(),
            age: 0.0,
            spawn: Vec2::ZERO,
            shots: 0,
            next_fire: None,
        }
    }

    #[test]
    fn shooting_before_the_rig_loads_does_not_panic() {
        let mut app = game_app();
        let enemy = app
            .world_mut()
            .spawn((test_enemy(), PartMotion::default(), PlanePos::new(Vec2::ZERO)))
            .id();
        app.update();
        app.world_mut()
            .get_mut::<crate::enemies::Enemy>(enemy)
            .unwrap()
            .shots = 3;
        app.update();
        assert_eq!(app.world().get::<PartMotion>(enemy).unwrap().last_shots, 3);
    }

    #[test]
    fn turret_keeps_its_aim_while_the_player_is_down() {
        let mut app = game_app();
        let turret = app.world_mut().spawn(Transform::default()).id();
        let enemy = app
            .world_mut()
            .spawn((
                test_enemy(),
                PartMotion { aim: 0.4, ..default() },
                PlanePos::new(Vec2::ZERO),
                EnemyRig {
                    model: Entity::PLACEHOLDER,
                    parts: vec![(Part::Turret, turret, Transform::default())],
                },
            ))
            .id();
        app.update();
        app.update();
        assert_eq!(app.world().get::<PartMotion>(enemy).unwrap().aim, 0.4);
    }

    #[test]
    fn damage_stages() {
        assert_eq!(damage_stage(10, 10), 0);
        assert_eq!(damage_stage(6, 10), 0);
        assert_eq!(damage_stage(5, 10), 1);
        assert_eq!(damage_stage(3, 10), 1);
        assert_eq!(damage_stage(2, 10), 2);
        assert_eq!(damage_stage(0, 10), 2);
        assert_eq!(damage_stage(1, 0), 0, "no max means no damage stage");
    }

    #[test]
    fn damage_effects_spawn_once() {
        use crate::combat::Health;
        let mut app = game_app();
        let enemy = app
            .world_mut()
            .spawn((test_enemy(), Health { hp: 4, max: 10 }, PlanePos::new(Vec2::ZERO)))
            .id();
        app.update();
        app.update();
        let count = |app: &mut App, enemy: Entity| {
            let world = app.world_mut();
            world
                .query_filtered::<&ChildOf, With<DamageSmoke>>()
                .iter(world)
                .filter(|parent| parent.parent() == enemy)
                .count()
        };
        assert_eq!(count(&mut app, enemy), 1);
        app.world_mut().get_mut::<Health>(enemy).unwrap().hp = 2;
        app.update();
        app.update();
        assert_eq!(count(&mut app, enemy), 1, "smoke is not duplicated");
        let world = app.world_mut();
        let sparks = world
            .query_filtered::<&ChildOf, With<DamageSparks>>()
            .iter(world)
            .filter(|parent| parent.parent() == enemy)
            .count();
        assert_eq!(sparks, 1);
    }

    #[test]
    fn tumble_falls_and_sink_sinks() {
        let (tumble, _) = collapse_offset(CollapseStyle::Tumble, 0.4, Vec2::new(-3.0, 0.0));
        assert!(tumble.y < 0.0 && tumble.x < 0.0);
        let (sink, _) = collapse_offset(CollapseStyle::Sink, 0.4, Vec2::ZERO);
        assert!((-0.6..0.0).contains(&sink.y), "sink {}", sink.y);
    }

    fn playing_app() -> App {
        let mut app = game_app();
        app.world_mut()
            .resource_mut::<NextState<crate::state::AppState>>()
            .set(crate::state::AppState::Playing);
        app.update();
        app
    }

    fn spawn_test_enemy(app: &mut App, pos: Vec2, hp: i32) -> Entity {
        use crate::combat::{Hostile, ScoreValue};
        use crate::core::{Collider, Depth, InPlane};
        app.world_mut()
            .spawn((
                crate::enemies::Enemy { spawn: pos, ..test_enemy() },
                EnemyBehaviour {
                    path: PathDef::Ground { speed: 0.0 },
                    fire: None,
                    model: "enemy_drone".into(),
                    scale: 1.0,
                    tint: None,
                },
                Health { hp, max: hp },
                Hostile,
                ScoreValue(100),
                PlanePos::new(pos),
                Collider { radius: 0.5 },
                Depth(0.0),
                InPlane,
                Transform::from_xyz(pos.x, pos.y, 0.0),
            ))
            .id()
    }

    fn collapses(app: &mut App) -> Vec<Entity> {
        let world = app.world_mut();
        world.query_filtered::<Entity, With<Collapse>>().iter(world).collect()
    }

    #[test]
    fn collapse_ends_within_limit() {
        use crate::combat::{Bullet, Faction, Hostile};
        use crate::core::{Collider, Depth, InPlane};
        use std::time::Duration;

        let mut app = playing_app();
        let pos = Vec2::new(8.0, 3.0);
        let enemy = spawn_test_enemy(&mut app, pos, 1);
        app.world_mut().spawn((
            Bullet { faction: Faction::Player, vel: Vec2::ZERO, damage: 1 },
            PlanePos::new(pos - Vec2::X * 0.3),
            Collider { radius: 0.12 },
            Depth(0.0),
            InPlane,
            Transform::default(),
        ));
        app.world_mut()
            .resource_mut::<Time<bevy::time::Fixed>>()
            .advance_by(Duration::from_secs_f32(1.0 / 120.0));
        app.world_mut().run_schedule(FixedUpdate);

        assert!(app.world().get_entity(enemy).is_err(), "the enemy dies at once");
        assert_eq!(app.world().resource::<crate::mechanics::score::Score>().points, 100);
        let copies = collapses(&mut app);
        assert_eq!(copies.len(), 1);
        assert!(app.world().get::<Hostile>(copies[0]).is_none());
        assert!(app.world().get::<Collider>(copies[0]).is_none());
        assert!(app.world().resource::<CollapsingEnemies>().0.contains(&enemy));

        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(50));
            app.update();
        }
        assert!(collapses(&mut app).is_empty(), "the collapse ends within 0.4 s");
        assert!(!app.world().resource::<CollapsingEnemies>().0.contains(&enemy));
    }

    fn kill_with_bullet(app: &mut App, pos: Vec2) {
        use crate::combat::{Bullet, Faction};
        use crate::core::{Collider, Depth, InPlane};
        app.world_mut().spawn((
            Bullet { faction: Faction::Player, vel: Vec2::ZERO, damage: 1 },
            PlanePos::new(pos - Vec2::X * 0.3),
            Collider { radius: 0.12 },
            Depth(0.0),
            InPlane,
            Transform::default(),
        ));
        app.world_mut()
            .resource_mut::<Time<bevy::time::Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(1.0 / 120.0));
        app.world_mut().run_schedule(FixedUpdate);
    }

    fn sound_cues(app: &mut App) -> Vec<crate::audio::SoundCue> {
        app.world_mut()
            .resource_mut::<Messages<crate::audio::SoundCue>>()
            .drain()
            .collect()
    }

    #[test]
    fn only_organic_kills_spray_blood_before_the_collapse_ends() {
        for (model, expected) in [("flock_flyer", 1), ("herd_runner", 1), ("enemy_drone", 0)] {
            let mut app = playing_app();
            app.world_mut().resource_mut::<VfxAssets>().blood_small = Some(Fx {
                effect: default(),
                image: default(),
            });
            let pos = Vec2::new(8.0, 3.0);
            let enemy = spawn_test_enemy(&mut app, pos, 1);
            app.world_mut().get_mut::<EnemyBehaviour>(enemy).unwrap().model = model.into();
            kill_with_bullet(&mut app, pos);
            app.update();
            assert_eq!(collapses(&mut app).len(), 1);
            let world = app.world_mut();
            let mut bursts = world.query_filtered::<&Transform, With<crate::render::vfx::VfxLifetime>>();
            assert_eq!(bursts.iter(world).count(), expected, "{model}");
            for transform in bursts.iter(world) {
                assert_eq!(transform.translation.truncate(), pos);
            }
        }
    }

    #[test]
    fn boom_and_shake_wait_for_the_collapse() {
        use crate::audio::SoundCue;
        use crate::core::Collider;
        use crate::render::vfx::ScreenShake;
        let mut app = playing_app();
        let pos = Vec2::new(8.0, 3.0);
        let enemy = spawn_test_enemy(&mut app, pos, 1);
        app.world_mut().get_mut::<Collider>(enemy).unwrap().radius = 1.0;
        kill_with_bullet(&mut app, pos);
        app.update();
        assert_eq!(app.world().resource::<ScreenShake>().remaining, 0.0, "no shake yet");
        assert!(!sound_cues(&mut app).contains(&SoundCue::HeavyImpact));
        let mut boomed = false;
        for _ in 0..12 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            app.update();
            boomed |= sound_cues(&mut app).contains(&SoundCue::HeavyImpact);
        }
        assert!(boomed, "the wreck booms when it explodes");
        assert!(app.world().resource::<ScreenShake>().duration > 0.0, "and shakes the screen");
    }

    #[test]
    fn damaged_wreck_keeps_smoking() {
        let mut app = playing_app();
        let pos = Vec2::new(8.0, 3.0);
        let enemy = spawn_test_enemy(&mut app, pos, 1);
        app.world_mut().get_mut::<Health>(enemy).unwrap().max = 10;
        app.update();
        kill_with_bullet(&mut app, pos);
        app.update();
        let world = app.world_mut();
        let wreck = world
            .query_filtered::<Entity, With<Collapse>>()
            .single(world)
            .unwrap();
        let smoking = world
            .query_filtered::<&ChildOf, With<DamageSmoke>>()
            .iter(world)
            .any(|parent| parent.parent() == wreck);
        assert!(smoking);
    }

    /// Seconds a wreck lasts after dying `height` above flat ground, and how
    /// low it got.
    fn fall(height: f32, path: PathDef, machine: bool) -> (f32, f32) {
        let mut world = World::new();
        world.insert_resource(crate::level::terrain::TerrainProfile::from_def(&crate::level::data::TerrainDef {
            ground: vec![(-100.0, -5.0), (100.0, -5.0)],
            ceiling: vec![],
        }));
        world.insert_resource(LevelClock::default());
        world.init_resource::<Time>();
        world.init_resource::<CollapsingEnemies>();
        world.init_resource::<Messages<SoundCue>>();
        let wreck = world
            .spawn((
                Collapse {
                    age: 0.0,
                    style: match path {
                        PathDef::Ground { .. } => CollapseStyle::Sink,
                        _ => CollapseStyle::Tumble,
                    },
                    velocity: Vec2::ZERO,
                    radius: 0.5,
                    start: Vec3::Y * (height - 5.0),
                    lie: Quat::IDENTITY,
                    enemy: Entity::PLACEHOLDER,
                },
                Transform::default(),
            ))
            .id();
        if machine {
            world.entity_mut(wreck).insert(crate::machines::Machine { level: false, frame: Entity::PLACEHOLDER });
        }
        let step = world.register_system(tick_collapses);
        let (mut secs, mut lowest) = (0.0, height);
        while world.get_entity(wreck).is_ok() {
            world.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(10));
            world.run_system(step).unwrap();
            secs += 0.01;
            if let Some(place) = world.get::<Transform>(wreck) {
                lowest = lowest.min(place.translation.y + 5.0);
            }
        }
        (secs, lowest)
    }

    #[test]
    fn a_wreck_crashes_into_the_ground_instead_of_falling_through() {
        let flying = || PathDef::Straight { vel: Vec2::ZERO };
        let (secs, _) = fall(4.0, flying(), false);
        assert!((secs - COLLAPSE_SECS).abs() < 0.02, "in the air it blows up after {secs}");
        for machine in [false, true] {
            let (secs, lowest) = fall(0.6, flying(), machine);
            assert!(secs < COLLAPSE_SECS * 0.7 && lowest >= 0.29, "after {secs} at {lowest}");
        }
        // Beasts sink onto their legs; a tank stays on its tracks.
        let walking = || PathDef::Ground { speed: 1.0 };
        assert!(fall(0.5, walking(), false).1 < 0.0);
        assert_eq!(fall(0.5, walking(), true).1, 0.5);
    }

    #[test]
    fn mandibles_open_outward_and_down() {
        let tip = Vec3::new(-1.0, 0.0, 0.0);
        // Mandible_L sits at −z, Mandible_R at +z.
        let left = mandible_rotation(Side::L, 0.4) * tip;
        let right = mandible_rotation(Side::R, 0.4) * tip;
        assert!(left.z < 0.0 && right.z > 0.0, "left {left}, right {right}");
        assert!(left.y < 0.0 && right.y < 0.0, "the jaws drop");
        assert_eq!(mandible_rotation(Side::L, 0.0), Quat::IDENTITY);
    }

    #[test]
    fn cleanup_does_not_collapse() {
        let mut app = playing_app();
        let enemy = spawn_test_enemy(&mut app, Vec2::new(30.0, 0.0), 5);
        app.update();
        app.world_mut().despawn(enemy);
        app.update();
        assert!(collapses(&mut app).is_empty());
    }

    #[test]
    fn creature_parts_map_to_parts() {
        assert_eq!(part_for_name("Petal_3"), Some(Part::Petal(3)));
        assert_eq!(part_for_name("Wing_L"), Some(Part::Wing(Side::L)));
        assert_eq!(part_for_name("Tail"), Some(Part::Tail));
        assert_eq!(part_for_name("Core_Glow"), Some(Part::Glow));
    }

    #[test]
    fn petals_open_around_each_volley() {
        assert_eq!(petal_open(5.0, 5.0), 0.0, "closed between volleys");
        assert!(petal_open(0.1, 5.0) > 0.9, "open just before a shot");
        assert!(petal_open(5.0, 0.1) > 0.9, "still open right after");
        let mid = petal_open(0.5, 5.0);
        assert!(mid > 0.0 && mid < 1.0, "eases open, {mid}");
    }

    #[test]
    fn petals_open_outward() {
        for index in 0..5u8 {
            let a = index as f32 * TAU / 5.0;
            // Blender (cos, sin, 0) is glTF (cos, 0, −sin).
            let radial = Vec3::new(a.cos(), 0.0, -a.sin());
            let tip = petal_rotation(index, 1.0) * Vec3::Y;
            assert!(tip.dot(radial) > 0.3, "petal {index} tip {tip}");
            assert_eq!(petal_rotation(index, 0.0), Quat::IDENTITY);
        }
    }

    #[test]
    fn wings_flap_up_together() {
        let left = wing_rotation(Side::L, 0.4) * Vec3::new(0.0, 0.0, -1.0);
        let right = wing_rotation(Side::R, 0.4) * Vec3::new(0.0, 0.0, 1.0);
        assert!(left.y > 0.0 && right.y > 0.0, "left {left}, right {right}");
    }

    #[test]
    fn creature_waves_spawn_off_screen_and_apart() {
        use crate::level::data::EventKind;
        let level = crate::level::data::parse_level(include_str!("../../assets/levels/desert.ron"))
            .expect("desert.ron should parse");
        for event in &level.events {
            let EventKind::Spawn { enemy, at, count, spacing, interval } = &event.kind else {
                continue;
            };
            if enemy != "spore_pod" && enemy != "stinger_glider" {
                continue;
            }
            let def = &level.enemies[enemy];
            // Every member appears beyond the right edge (half-width 16 plus
            // the model's reach).
            for i in 0..*count {
                let x = at.x + spacing.x * i as f32;
                assert!(x >= 17.5, "{enemy} at t={} member {i} pops in at x {x}", event.t);
            }
            // Rooted pods move with the ground: when the last one appears,
            // no two may overlap.
            if let PathDef::Ground { speed } = def.path {
                let last = (*count - 1) as f32 * interval;
                let xs: Vec<f32> = (0..*count)
                    .map(|i| at.x + spacing.x * i as f32 - speed * (last - i as f32 * interval))
                    .collect();
                for a in 0..xs.len() {
                    for b in a + 1..xs.len() {
                        assert!(
                            (xs[a] - xs[b]).abs() >= 2.0 * def.radius + 1.0,
                            "{enemy} at t={} stacks: {xs:?}",
                            event.t
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn desert_level_has_creature_enemies() {
        let level = crate::level::data::parse_level(include_str!("../../assets/levels/desert.ron"))
            .expect("desert.ron should parse");
        for (id, model) in [("spore_pod", "ember_cyst"), ("stinger_glider", "amber_sail")] {
            let def = level.enemies.get(id).unwrap_or_else(|| panic!("no enemy {id}"));
            assert_eq!(def.model, model);
            let spawns = level
                .events
                .iter()
                .filter(|event| format!("{:?}", event.kind).contains(&format!("\"{id}\"")))
                .count();
            assert!(spawns >= 2, "{id} spawns {spawns} times");
        }
        assert!(matches!(
            level.enemies["spore_pod"].path,
            PathDef::Ground { speed } if (speed - level.scroll_speed).abs() < 1e-6
        ), "the spore pod is rooted: it moves with the ground");
    }

    #[test]
    fn bank_leans_into_the_turn() {
        assert!(bank_angle(0.0, 5.0) > 0.0);
        assert!(bank_angle(0.0, -5.0) < 0.0);
        assert_eq!(bank_angle(0.0, 0.0), 0.0);
    }

    #[test]
    fn bank_is_capped() {
        assert!(bank_angle(50.0, 500.0).abs() <= MAX_BANK);
        assert!(bank_angle(-50.0, -500.0).abs() <= MAX_BANK);
    }

    #[test]
    fn pitch_follows_the_path() {
        let up = pitch_angle(Vec2::new(-5.0, 2.0));
        let down = pitch_angle(Vec2::new(-5.0, -2.0));
        assert!(up > 0.0 && down < 0.0);
        assert!(up.abs() <= MAX_PITCH && down.abs() <= MAX_PITCH);
        assert!(pitch_angle(Vec2::new(-1.0, 30.0)).abs() <= MAX_PITCH);
        assert_eq!(pitch_angle(Vec2::ZERO), 0.0);
    }

    #[test]
    fn bob_stays_small() {
        for i in 0..200 {
            for p in [0.0, 1.3, 4.0] {
                assert!(bob(i as f32 * 0.037, p).abs() <= BOB_AMPLITUDE + 1e-6);
            }
        }
        assert!(bob(0.4, 0.0) != bob(0.4, 1.3), "phase spreads enemies apart");
    }

    #[test]
    fn part_names_map_to_parts() {
        assert_eq!(
            part_for_name("Leg_R2"),
            Some(Part::Leg { side: Some(Side::R), index: 2 })
        );
        assert_eq!(part_for_name("Leg_1"), Some(Part::Leg { side: None, index: 1 }));
        assert_eq!(part_for_name("Turret"), Some(Part::Turret));
        assert_eq!(part_for_name("Barrel"), Some(Part::Barrel));
        assert_eq!(part_for_name("Vent_Glow_0"), Some(Part::Glow));
        assert_eq!(part_for_name("RearGlow"), Some(Part::Glow));
        assert_eq!(part_for_name("Dome_Glow"), Some(Part::Glow));
        assert_eq!(part_for_name("Body"), Some(Part::Body));
        assert_eq!(part_for_name("Elytron_L"), Some(Part::Elytron(Side::L)));
        assert_eq!(part_for_name("Mandible_R"), Some(Part::Mandible(Side::R)));
        assert_eq!(part_for_name("Fin_Top"), Some(Part::Fin(FinSlot::Top)));
        assert_eq!(part_for_name("Cannon_L"), Some(Part::Cannon(Side::L)));
        assert_eq!(
            part_for_name("Claw_2R"),
            Some(Part::Claw { index: 2, side: Side::R })
        );
        assert_eq!(part_for_name("Plate0_1"), None);
    }

    fn rig_for(world: &mut World, model: Entity) -> EnemyRig {
        world
            .run_system_once(move |children: Query<&Children>, named: Query<(&Name, &Transform)>| {
                build_rig(model, &children, &named)
            })
            .unwrap()
    }

    #[test]
    fn rig_collects_named_descendants() {
        let mut world = World::new();
        let model = world.spawn((EnemyModel, Transform::default())).id();
        let scene = world.spawn(Transform::default()).insert(ChildOf(model)).id();
        world.spawn((Name::new("Turret"), Transform::from_xyz(0.0, 1.0, 0.0), ChildOf(scene)));
        world.spawn((Name::new("Leg_L0"), Transform::default(), ChildOf(scene)));
        world.spawn((Name::new("Plate0_1"), Transform::default(), ChildOf(scene)));
        let rig = rig_for(&mut world, model);
        assert_eq!(rig.parts.len(), 2);
        let turret = rig.parts.iter().find(|(part, ..)| *part == Part::Turret).unwrap();
        assert_eq!(turret.2.translation, Vec3::Y, "rest pose is kept");
    }

    #[test]
    fn placeholder_model_gives_empty_rig_without_panic() {
        let mut world = World::new();
        let model = world.spawn((EnemyModel, Transform::default())).id();
        assert!(rig_for(&mut world, model).parts.is_empty());
    }
    /// Node names in a `.glb` file, read from its JSON chunk.
    #[test]
    fn savanna_models_have_named_parts() {
        let has = |model: &str, wanted: &[&str]| {
            let names = glb_node_names(model);
            for name in wanted {
                assert!(names.iter().any(|n| n == name), "{model} lacks {name}: {names:?}");
            }
            names
        };
        has("canopy_tree", &["Body", "Canopy", "Glow"]);
        let grazer = has("grazer", &["Body", "Neck", "Head"]);
        assert_eq!(grazer.iter().filter(|n| n.starts_with("Leg_")).count(), 6);
        has("grass_tuft", &["Blade_0", "Blade_1", "Blade_2", "Blade_3", "Blade_4", "Blade_5", "Blade_6"]);
        has("grass_bird", &["Body", "Wing_L", "Wing_R"]);
        has("hive_spire", &["Body", "Glow"]);
    }

    #[test]
    fn savanna_herd_models_have_named_parts() {
        use crate::render::models::ALL_MODELS;
        for model in ["herd_runner", "herd_bull", "herd_leader"] {
            assert!(ALL_MODELS.contains(&model), "{model} is not loaded");
            let parts: Vec<Part> = glb_node_names(model).iter().filter_map(|n| part_for_name(n)).collect();
            let legs = parts.iter().filter(|p| matches!(p, Part::Leg { side: Some(_), .. })).count();
            assert_eq!(parts.iter().filter(|p| matches!(p, Part::Shin { .. })).count(), 6);
            assert_eq!(legs, 6, "{model} needs six paired legs: {parts:?}");
            for wanted in [Part::Body, Part::Head, Part::Tail, Part::Glow] {
                assert!(parts.contains(&wanted), "{model} lacks {wanted:?}");
            }
        }
        assert!(glb_node_names("herd_leader").iter().any(|n| n == "Neck"));
        let elephant = glb_node_names("war_elephant");
        for part in ["Body", "Head", "Barrel", "Tail", "Leg_L0", "Leg_R1", "Shin_L0", "Shin_R1", "Core_Glow"] {
            assert!(elephant.iter().any(|n| n == part), "war_elephant lacks {part}: {elephant:?}");
        }
        for model in ["flock_flyer", "flock_matriarch"] {
            assert!(ALL_MODELS.contains(&model), "{model} is not loaded");
            let parts: Vec<Part> = glb_node_names(model).iter().filter_map(|n| part_for_name(n)).collect();
            for wanted in [Part::Body, Part::Wing(Side::L), Part::Wing(Side::R), Part::WingTip(Side::L), Part::WingTip(Side::R), Part::Tail, Part::Glow] {
                assert!(parts.contains(&wanted), "{model} lacks {wanted:?}");
            }
        }
    }

    #[test]
    fn part_names_for_savanna_life() {
        assert_eq!(part_for_name("Neck"), Some(Part::Neck));
        assert_eq!(part_for_name("Head"), Some(Part::Head));
        assert_eq!(part_for_name("Canopy"), Some(Part::Canopy));
        assert_eq!(part_for_name("Blade_3"), Some(Part::Blade(3)));
        assert_eq!(part_for_name("Glow"), Some(Part::Glow));
    }

    fn glb_node_names(name: &str) -> Vec<String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/models")
            .join(format!("{name}.glb"));
        let bytes = std::fs::read(path).unwrap();
        let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + len]).unwrap();
        json["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|node| node["name"].as_str().map(str::to_owned))
            .collect()
    }

    #[test]
    fn enemy_models_have_named_parts() {
        let expected: [(&str, &[&str]); 4] = [
            (
                "enemy_drone",
                &[
                    "Body", "Elytron_L", "Elytron_R", "Mandible_L", "Mandible_R", "Leg_0",
                    "Leg_1", "Leg_2", "Leg_3",
                ],
            ),
            (
                "ground_tank",
                &[
                    "Body", "Turret", "Barrel", "Leg_L0", "Leg_L1", "Leg_L2", "Leg_R0", "Leg_R1",
                    "Leg_R2", "Mandible_L", "Mandible_R", "RearGlow",
                ],
            ),
            (
                "enemy_gunship",
                &[
                    "Body", "Fin_Top", "Fin_Bottom", "Fin_L", "Fin_R", "Cannon_L", "Cannon_R",
                    "RearGlow",
                ],
            ),
            (
                "enemy_carrier",
                &[
                    "Body", "Dome_Glow", "Claw_0L", "Claw_0R", "Claw_1L", "Claw_1R", "Claw_2L",
                    "Claw_2R", "Vent_Glow_0", "Vent_Glow_1", "Vent_Glow_2",
                ],
            ),
        ];
        for (model, parts) in expected {
            let names = glb_node_names(model);
            for part in parts {
                assert!(names.iter().any(|n| n == part), "{model} lacks node {part}: {names:?}");
            }
        }
    }
}

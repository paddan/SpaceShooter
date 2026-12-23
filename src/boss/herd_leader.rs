//! The savanna's boss: a giant herd leader running at the head of an
//! endless stampede. The savanna level dresses it as a war elephant whose
//! trunk fires a laser ([`trunk_laser`](super::trunk_laser)).
//!
//! The leader strolls back and forth on the right of the screen while the
//! herd it leads stampedes past on the ground. Phase 1 fires salvos over the
//! herd; phase 2 opens with a roar and calls in flying flocks; phase 3 adds
//! the charge towards the camera ([`charge_step`]). Herd and flocks are
//! ordinary enemies tagged [`BossHerd`], so a checkpoint restart removes them
//! with the boss, and they flee when the leader falls.

use std::f32::consts::TAU;

use bevy::prelude::*;
use serde::Deserialize;

use crate::audio::SoundCue;
use crate::boss::sandworm::{BossPart, FireClock, clear_enemy_bullets};
use crate::boss::trunk_laser::{TRUNK_BEAM_HALF_WIDTH, TrunkBeam, TrunkLaser, TrunkLaserDef, TrunkState, trunk_aim};
use crate::hunters::beam_hits;
use crate::render::laser::{Laser, LaserAssets, spawn_laser};
use crate::boss::{Boss, BossHealth};
use crate::combat::patterns::Pattern;
use crate::combat::{Bullet, BulletAssets, BulletKind, DropKind, Health, Hostile, Invulnerable, PlayerHit, ScriptedDeath};
use crate::core::{Collider, Depth, GameSet, InPlane, PLAY_HALF_W, PlanePos};
use crate::enemies::{Enemy, EnemyBehaviour, FireDef, Leaper, Rams, fire_pattern, spawn_enemy};
use crate::flock::{FlockIds, FlockLeader, FlockMember, Scattered, formation_offset, scatter_member};
use crate::level::campaign::LevelComplete;
use crate::level::data::{Formation, LevelData};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::mechanics::{
    lives::Lives,
    score::{Score, add_score},
};
use crate::player::Player;
use crate::render::dirt::Ground;
use crate::render::enemy_motion::{EnemyModel, EnemyRig, Part, gait_phase, glow_pulse, stride_angles};
use crate::render::models::{ModelLibrary, spawn_model};
use crate::render::vfx::{self, ScreenShake, VfxAssets};

/// Most boss-spawned beasts and flyers alive at once.
pub const MAX_BOSS_HERD: usize = 24;
/// Where the herd and flocks enter, just past the right edge.
pub const HERD_ENTRY_X: f32 = PLAY_HALF_W + 1.5;
/// Heights the called flocks enter at, in turn.
const FLOCK_LANES: [f32; 3] = [4.5, 2.0, 6.0];
const ENTRY_X: f32 = 20.0;
const ENTRY_SECS: f32 = 2.0;
const INVULNERABLE_SECS: f32 = 1.5;
const ROAR_SECS: f32 = 1.2;
const DEATH_SECS: f32 = 3.0;
const DEATH_SCORE: u32 = 12_000;
/// The herd leader's level data.
#[derive(Deserialize, Clone, Debug)]
pub struct HerdLeaderDef {
    /// The name on the boss health bar.
    #[serde(default)]
    pub name: Option<String>,
    pub hp: i32,
    pub radius: f32,
    pub model: String,
    pub phases: Vec<LeaderPhaseDef>,
}

/// One phase of the fight, entered at `hp_below` of full health.
#[derive(Deserialize, Clone, Debug)]
pub struct LeaderPhaseDef {
    pub hp_below: f32,
    pub patterns: Vec<FireDef>,
    /// The stampede running past during this phase.
    #[serde(default)]
    pub herd: Option<HerdCall>,
    /// Flying flocks called in during this phase.
    #[serde(default)]
    pub flock: Option<FlockCall>,
    /// Whether the leader charges out towards the camera (phase 3).
    #[serde(default)]
    pub charge: bool,
    /// The trunk laser fired during this phase.
    #[serde(default)]
    pub trunk_laser: Option<TrunkLaserDef>,
}

/// One `enemy` beast enters on the ground every `interval` seconds.
#[derive(Deserialize, Clone, Debug)]
pub struct HerdCall {
    pub enemy: String,
    pub interval: f32,
}

/// One flock enters from the right every `interval` seconds.
#[derive(Deserialize, Clone, Debug)]
pub struct FlockCall {
    pub member: String,
    #[serde(default)]
    pub leader: Option<String>,
    pub count: u32,
    pub formation: Formation,
    pub spacing: Vec2,
    pub interval: f32,
}

/// A beast or flyer the herd leader called in.
#[derive(Component, Debug, Clone, Copy)]
pub struct BossHerd;

/// The herd leader's fight state, on its root.
#[derive(Component)]
pub struct HerdLeader {
    pub phase: usize,
    /// Seconds since the leader appeared.
    pub t: f32,
    /// Seconds left of the phase-2 roar.
    pub roar: f32,
    def: HerdLeaderDef,
    phase_elapsed: f32,
    fire: Vec<FireClock>,
    herd_clock: f32,
    flock_clock: f32,
    flocks_called: u32,
    gait: f32,
    dying: Option<f32>,
    /// Seconds into the phase-3 charge cycle.
    pub charge_t: f32,
    step: ChargeStep,
    leap_from: Vec2,
    target_x: f32,
    /// Where the leader last landed and how long ago, while it walks home.
    landed: Option<(f32, f32)>,
    /// The trunk laser and the trunk's pose.
    pub trunk: TrunkLaser,
}

/// The steps of the phase-3 charge, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeStep {
    /// Strolling on the ground, hittable and firing.
    Run,
    /// Leaping out of the plane towards the camera.
    Leap,
    /// Gone past the camera, out of reach.
    Away,
    /// A warning marks where it will come down.
    Warn,
    /// Crashing back into the plane.
    Crash,
}

/// Length of one charge cycle.
pub const CHARGE_CYCLE: f32 = 9.0;
/// Depth towards the camera at the top of the leap (the camera is on +Z).
pub const CHARGE_DEPTH: f32 = 14.0;
/// Half width of the landing zone.
pub const LANDING_RADIUS: f32 = 2.4;
const LEAP_RISE: f32 = 4.0;
const CRASH_DROP: f32 = 6.0;
const RETURN_SECS: f32 = 1.5;
/// How far above the ground the landing still reaches the player.
const LANDING_REACH_UP: f32 = 3.0;

const CHARGE_STEPS: [(ChargeStep, f32, f32); 6] = [
    (ChargeStep::Run, 0.0, 4.0),
    (ChargeStep::Leap, 4.0, 5.0),
    (ChargeStep::Away, 5.0, 6.2),
    (ChargeStep::Warn, 6.2, 7.5),
    (ChargeStep::Crash, 7.5, 8.1),
    (ChargeStep::Run, 8.1, CHARGE_CYCLE),
];

/// The charge step at `t` seconds into the charge, and its progress 0..1.
pub fn charge_step(t: f32) -> (ChargeStep, f32) {
    let cycle = t.rem_euclid(CHARGE_CYCLE);
    for (step, start, end) in CHARGE_STEPS {
        if cycle < end {
            return (step, (cycle - start) / (end - start));
        }
    }
    (ChargeStep::Run, 1.0)
}

/// Position and depth `progress` into the leap from `from`: up and out
/// towards the camera.
pub fn leap_pose(from: Vec2, progress: f32) -> (Vec2, f32) {
    let p = progress.clamp(0.0, 1.0);
    let out = 1.0 - (1.0 - p) * (1.0 - p);
    (from + Vec2::Y * LEAP_RISE * 4.0 * p * (1.0 - p), CHARGE_DEPTH * out)
}

/// Position and depth `progress` into the crash onto `target_x`, ending on
/// the ground.
pub fn crash_pose(target_x: f32, ground_y: f32, radius: f32, progress: f32) -> (Vec2, f32) {
    let p = progress.clamp(0.0, 1.0);
    let fall = 1.0 - p * p;
    (
        Vec2::new(target_x, ground_y + radius + CRASH_DROP * fall),
        CHARGE_DEPTH * fall,
    )
}

/// Marks where the charging leader will come down.
#[derive(Component, Debug, Clone, Copy)]
pub struct LandingWarning {
    pub x: f32,
    pub age: f32,
}

/// The warning's pulsing width, 0.6..1.0.
pub fn warning_pulse(age: f32) -> f32 {
    0.8 + 0.2 * (TAU * 3.0 * age).sin()
}

/// Mesh and material of the landing warning; empty in headless tests.
#[derive(Resource, Debug, Default)]
struct WarningAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

fn setup_warning_assets(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    commands.insert_resource(WarningAssets {
        // A glowing curtain from the ground up, the landing zone wide.
        mesh: meshes.add(Cuboid::new(LANDING_RADIUS * 2.0, 14.0, 0.3)),
        material: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.35, 0.1, 0.22),
            emissive: LinearRgba::rgb(3.0, 0.7, 0.15),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            fog_enabled: false,
            ..default()
        }),
    });
}

fn pulse_warnings(time: Res<Time>, mut warnings: Query<(&mut LandingWarning, &mut Transform)>) {
    for (mut warning, mut transform) in &mut warnings {
        warning.age += time.delta_secs();
        transform.scale.x = warning_pulse(warning.age);
    }
}

/// Screen x the leader strolls around: between 6 and 12, every 14 s.
pub fn leader_home_x(t: f32) -> f32 {
    9.0 + 3.0 * (TAU * t / 14.0).sin()
}

/// Index of the last phase whose threshold `hp_frac` has fallen to.
fn leader_phase(hp_frac: f32, phases: &[LeaderPhaseDef]) -> usize {
    phases.iter().rposition(|p| hp_frac <= p.hp_below).unwrap_or(0)
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A beam from one point to another: how it looks, half its width and how
/// long until it burns.
#[cfg(test)]
pub(crate) type Beam = (Vec2, Vec2, crate::render::laser::SightPhase, f32, f32);

/// What the player sees coming besides bullets and bodies: the trunk laser,
/// and where the leader is about to land, as (centre, radius).
#[cfg(test)]
pub(crate) fn dangers(world: &mut World) -> (Vec<Beam>, Option<(Vec2, f32)>) {
    let mut leaders = world.query::<(&HerdLeader, &PlanePos)>();
    let Some((leader, pos)) = leaders.iter(world).next().filter(|(leader, _)| leader.dying.is_none()) else {
        return default();
    };
    let def = leader.def.phases.get(leader.phase).and_then(|phase| phase.trunk_laser.as_ref());
    let beam = leader.trunk.beam(pos.curr, def).map(|(from, dir, phase)| {
        let left = match (leader.trunk.state, def) {
            (TrunkState::Aiming { since, .. }, Some(def)) => def.aim - since,
            _ => 0.0,
        };
        // The beam sweeps from one side of the sight line to the other.
        let sweep = def.map_or(0.0, |def| def.sweep_deg.to_radians());
        let turns = match (leader.trunk.state, def) {
            (TrunkState::Aiming { .. }, _) => [-0.5, -0.25, 0.0],
            (TrunkState::Firing { since, .. }, Some(def)) => {
                let end = 1.0 - since / def.beam;
                [0.0, end * 0.5, end]
            }
            _ => [0.0; 3],
        };
        turns.map(|turn| {
            let dir = Vec2::from_angle(sweep * turn).rotate(dir);
            (from, from + dir * crate::hunters::SIGHT_LENGTH, phase, TRUNK_BEAM_HALF_WIDTH, left)
        })
    });
    let beam = beam.into_iter().flatten().collect();
    let mut warnings = world.query::<&LandingWarning>();
    let x = warnings.iter(world).next().map(|warning| warning.x);
    let landing = x.map(|x| {
        let ground = world.resource::<TerrainProfile>().ground_y(world.resource::<LevelClock>().distance + x);
        (Vec2::new(x, ground + 0.8), LANDING_RADIUS + 0.4)
    });
    (beam, landing)
}

/// Spawns the leader just off the right edge; it runs in over two seconds.
pub(crate) fn spawn_herd_leader(
    commands: &mut Commands,
    def: &HerdLeaderDef,
    terrain: &TerrainProfile,
    clock: &LevelClock,
    models: &ModelLibrary,
    beams: Option<&LaserAssets>,
) {
    let start = Vec2::new(ENTRY_X, terrain.ground_y(clock.distance + ENTRY_X) + def.radius);
    let root = commands
        .spawn((
            BossPart,
            Boss,
            HerdLeader {
                phase: 0,
                t: 0.0,
                roar: 0.0,
                def: def.clone(),
                phase_elapsed: 0.0,
                fire: vec![FireClock::default(); def.phases.first().map_or(0, |p| p.patterns.len())],
                herd_clock: 0.0,
                flock_clock: 0.0,
                flocks_called: 0,
                gait: 0.0,
                dying: None,
                charge_t: 0.0,
                step: ChargeStep::Run,
                leap_from: start,
                target_x: 0.0,
                landed: None,
                trunk: TrunkLaser::default(),
            },
            Health { hp: def.hp, max: def.hp },
            Hostile,
            ScriptedDeath,
            Collider { radius: def.radius },
            PlanePos::new(start),
            Depth(0.0),
            InPlane,
            Transform::from_translation(start.extend(0.0)),
            Visibility::default(),
        ))
        .id();
    if def.model == "choir_titan" {
        use crate::veyra::frontier::Shape;
        for (shape, offset) in [
            (Shape::Chorus, Vec3::ZERO),
            (Shape::Crown, Vec3::new(0., 0.48, -0.15)),
            (Shape::Tendril, super::trunk_laser::TRUNK_ROOT.extend(1.38)),
        ] {
            commands.spawn((shape, Transform::from_translation(offset), Visibility::Inherited, ChildOf(root)));
        }
    } else if models.has(&def.model) {
        let model = spawn_model(commands, models, &def.model);
        commands
            .entity(model)
            .insert((Transform::default(), EnemyModel, ChildOf(root)));
    }
    if let Some(beams) = beams
        && def.phases.iter().any(|phase| phase.trunk_laser.is_some())
        && let Some(laser) = spawn_laser(commands, beams, root)
    {
        commands.entity(root).insert(TrunkBeam(laser));
    }
    let name = def.name.clone().map_or("HERD LEADER".into(), Into::into);
    commands.insert_resource(BossHealth { frac: 1.0, name });
}

fn move_leader(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    terrain: Res<TerrainProfile>,
    clock: Res<LevelClock>,
    assets: Res<BulletAssets>,
    warning_assets: Res<WarningAssets>,
    vfx: Res<VfxAssets>,
    mut shake: ResMut<ScreenShake>,
    mut leaders: Query<(Entity, &mut HerdLeader, &mut PlanePos, &mut Depth, &mut Visibility)>,
    players: Query<(&PlanePos, &Collider, Has<Invulnerable>), (With<Player>, Without<HerdLeader>)>,
    warnings: Query<Entity, With<LandingWarning>>,
    mut hit: MessageWriter<PlayerHit>,
    mut sound: MessageWriter<SoundCue>,
    soil: Ground,
) {
    let dt = time.delta_secs();
    let ground = |x: f32| terrain.ground_y(clock.distance + x);
    for (root, mut leader, mut pos, mut depth, mut visibility) in &mut leaders {
        if leader.dying.is_some() {
            // Sinks to its knees as it dies.
            let sunk = pos.curr - Vec2::Y * 0.5 * dt;
            pos.set(sunk);
            continue;
        }
        leader.t += dt;
        leader.roar = (leader.roar - dt).max(0.0);
        let radius = leader.def.radius;
        let charging = leader.def.phases.get(leader.phase).is_some_and(|p| p.charge);
        if charging {
            leader.charge_t += dt;
        }
        let (step, progress) = if charging {
            charge_step(leader.charge_t)
        } else {
            (ChargeStep::Run, 0.0)
        };
        let previous = std::mem::replace(&mut leader.step, step);
        let entered = step != previous;

        if previous == ChargeStep::Crash && step == ChargeStep::Run {
            // Touchdown: back in the plane with a shockwave.
            let landing = Vec2::new(leader.target_x, ground(leader.target_x) + radius);
            commands.entity(root).insert(InPlane);
            *visibility = Visibility::Inherited;
            for warning in &warnings {
                commands.entity(warning).despawn();
            }
            let ring = FireDef {
                pattern: Pattern::Ring {
                    count: 14,
                    speed: 5.0,
                    rotation_deg: 0.0,
                },
                interval: 0.0,
                start_delay: 0.0,
                bullet: BulletKind::Orb,
                fuse: None,
            };
            fire_pattern(&mut commands, &assets, &ring, landing, landing - Vec2::X, 0);
            soil.throw_up(&mut commands, &vfx, Vec2::new(landing.x, landing.y - radius), 0.0, true);
            shake.trigger(vfx::BOSS_PHASE_SHAKE_SECS, vfx::MAX_SHAKE_AMPLITUDE);
            sound.write(SoundCue::HeavyImpact);
            for (player, collider, invulnerable) in &players {
                let under = (player.curr.x - landing.x).abs() <= LANDING_RADIUS + collider.radius
                    && player.curr.y <= landing.y - radius + LANDING_REACH_UP;
                if under && !invulnerable {
                    hit.write(PlayerHit { pos: player.curr });
                }
            }
            leader.landed = Some((landing.x, 0.0));
        }

        match step {
            ChargeStep::Run => {
                let home = leader_home_x(leader.t);
                let mut x = ENTRY_X + (home - ENTRY_X) * smoothstep(leader.t / ENTRY_SECS);
                if let Some((from, since)) = leader.landed {
                    let since = since + dt;
                    x = from + (home - from) * smoothstep(since / RETURN_SECS);
                    leader.landed = (since < RETURN_SECS).then_some((from, since));
                }
                let ground_speed = (x - pos.curr.x) / dt.max(1e-6) + clock.speed;
                leader.gait = gait_phase(leader.gait, -ground_speed * dt / 2.5);
                pos.set(Vec2::new(x, ground(x) + radius));
                depth.0 = 0.0;
            }
            ChargeStep::Leap => {
                if entered {
                    leader.leap_from = pos.curr;
                    commands.entity(root).remove::<InPlane>();
                    sound.write(SoundCue::BossEmerge);
                }
                let (at, z) = leap_pose(leader.leap_from, progress);
                pos.set(at);
                depth.0 = z;
            }
            ChargeStep::Away => {
                if entered {
                    *visibility = Visibility::Hidden;
                }
                let (at, z) = leap_pose(leader.leap_from, 1.0);
                pos.set(at);
                depth.0 = z;
            }
            ChargeStep::Warn => {
                if entered {
                    let target = players.iter().next().map_or(0.0, |(p, ..)| p.curr.x);
                    leader.target_x = target.clamp(-12.0, 12.0);
                    let x = leader.target_x;
                    let mut warning = commands.spawn((
                        BossPart,
                        LandingWarning { x, age: 0.0 },
                        Transform::from_xyz(x, ground(x) + 7.0, 0.0),
                        Visibility::default(),
                    ));
                    if warning_assets.mesh != Handle::default() {
                        warning.insert((
                            Mesh3d(warning_assets.mesh.clone()),
                            MeshMaterial3d(warning_assets.material.clone()),
                        ));
                    }
                }
                let here = pos.curr;
                pos.set(here);
            }
            ChargeStep::Crash => {
                if entered {
                    *visibility = Visibility::Inherited;
                }
                let x = leader.target_x;
                let (at, z) = crash_pose(x, ground(x), radius, progress);
                pos.set(at);
                depth.0 = z;
            }
        }
    }
}

fn fire_leader(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    assets: Res<BulletAssets>,
    mut leaders: Query<(&mut HerdLeader, &PlanePos, Has<InPlane>, Has<Invulnerable>)>,
    player: Query<&PlanePos, (With<Player>, Without<HerdLeader>)>,
) {
    let target = player.iter().next().map(|p| p.curr);
    for (mut leader, pos, in_plane, invulnerable) in &mut leaders {
        if !in_plane || invulnerable || leader.dying.is_some() || leader.roar > 0.0 {
            continue;
        }
        let leader = &mut *leader;
        let Some(phase) = leader.def.phases.get(leader.phase) else {
            continue;
        };
        // The leader fires from its raised head, over the herd.
        let muzzle = pos.curr + Vec2::new(-1.6, 1.4);
        let target = target.unwrap_or(muzzle - Vec2::X);
        leader.phase_elapsed += time.delta_secs();
        for (fire, clock) in phase.patterns.iter().zip(&mut leader.fire) {
            let due = clock.next.max(fire.start_delay);
            if leader.phase_elapsed + 1e-4 >= due && fire.interval > 0.0 {
                fire_pattern(&mut commands, &assets, fire, muzzle, target, clock.shots);
                clock.shots += 1;
                clock.next = due + fire.interval;
            }
        }
    }
}

/// Aims and fires the trunk laser of the current phase, and burns the ship
/// in its path.
fn fire_trunk(
    time: Res<Time<Fixed>>,
    mut leaders: Query<(&mut HerdLeader, &PlanePos, Has<InPlane>, Has<Invulnerable>)>,
    players: Query<(&PlanePos, &Collider, Has<Invulnerable>), (With<Player>, With<InPlane>, Without<HerdLeader>)>,
    mut hits: MessageWriter<PlayerHit>,
    mut sound: MessageWriter<SoundCue>,
) {
    let ship = players.iter().next();
    for (mut leader, pos, in_plane, invulnerable) in &mut leaders {
        let leader = &mut *leader;
        let def = leader.def.phases.get(leader.phase).and_then(|phase| phase.trunk_laser);
        let ready = in_plane && !invulnerable && leader.dying.is_none() && leader.roar <= 0.0 && leader.step == ChargeStep::Run;
        if leader.trunk.step(time.delta_secs(), def.as_ref(), ready, pos.curr, ship.map(|(p, ..)| p.curr)) {
            sound.write(SoundCue::HeavyImpact);
        }
        if let TrunkState::Firing { since, dir, hit: false } = leader.trunk.state
            && let Some((from, beam_dir, _)) = leader.trunk.beam(pos.curr, def.as_ref())
            && let Some((ship_pos, collider, ship_invulnerable)) = ship
            && !ship_invulnerable
            && beam_hits(from, from + beam_dir, ship_pos.curr, TRUNK_BEAM_HALF_WIDTH + collider.radius)
        {
            hits.write(PlayerHit { pos: ship_pos.curr });
            leader.trunk.state = TrunkState::Firing { since, dir, hit: true };
        }
    }
}

/// Points the trunk laser's sight line and beam.
fn aim_trunk_beam(leaders: Query<(&HerdLeader, &PlanePos, &TrunkBeam)>, mut lasers: Query<&mut Laser>) {
    for (leader, pos, beam) in &leaders {
        let Ok(mut laser) = lasers.get_mut(beam.0) else {
            continue;
        };
        let def = leader.def.phases.get(leader.phase).and_then(|phase| phase.trunk_laser);
        laser.aim = trunk_aim(leader.trunk.beam(pos.curr, def.as_ref()), pos.curr);
    }
}

/// Calls in the herd and the flocks of the current phase.
fn call_herd(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    level: Option<Res<LevelData>>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    mut ids: ResMut<FlockIds>,
    mut leaders: Query<&mut HerdLeader>,
    herd: Query<(), With<BossHerd>>,
) {
    let Some(level) = level else {
        return;
    };
    let dt = time.delta_secs();
    let mut alive = herd.iter().count();
    for mut leader in &mut leaders {
        if leader.dying.is_some() {
            continue;
        }
        let leader = &mut *leader;
        let Some(phase) = leader.def.phases.get(leader.phase) else {
            continue;
        };
        if let Some(call) = &phase.herd {
            leader.herd_clock += dt;
            if call.interval > 0.0 && leader.herd_clock >= call.interval {
                leader.herd_clock -= call.interval;
                if alive < MAX_BOSS_HERD
                    && let Some(def) = level.enemies.get(&call.enemy)
                {
                    let ground = match (&terrain, &clock) {
                        (Some(terrain), Some(clock)) => terrain.ground_y(clock.distance + HERD_ENTRY_X),
                        _ => -5.0,
                    };
                    let at = Vec2::new(HERD_ENTRY_X, ground + def.radius);
                    let beast = spawn_enemy(&mut commands, &call.enemy, def, at);
                    commands.entity(beast).insert((BossHerd, BossPart, DropKind(None)));
                    alive += 1;
                }
            }
        }
        if let Some(call) = &phase.flock {
            leader.flock_clock += dt;
            if call.interval > 0.0 && leader.flock_clock >= call.interval {
                leader.flock_clock -= call.interval;
                let size = call.count as usize + usize::from(call.leader.is_some());
                if alive + size <= MAX_BOSS_HERD {
                    let lane = FLOCK_LANES[leader.flocks_called as usize % FLOCK_LANES.len()];
                    leader.flocks_called += 1;
                    let anchor = Vec2::new(HERD_ENTRY_X, lane);
                    let flock = ids.allocate();
                    let led = u32::from(call.leader.is_some());
                    if let Some(id) = &call.leader
                        && let Some(def) = level.enemies.get(id)
                    {
                        let entity = spawn_enemy(&mut commands, id, def, anchor);
                        commands.entity(entity).insert((FlockLeader(flock), BossHerd, BossPart, DropKind(None)));
                    }
                    if let Some(def) = level.enemies.get(&call.member) {
                        for i in 0..call.count {
                            let slot = i + led;
                            let at = anchor + formation_offset(call.formation, slot, call.spacing);
                            let entity = spawn_enemy(&mut commands, &call.member, def, at);
                            commands.entity(entity).insert((
                                FlockMember { flock, seed: slot as f32 * 1.37 },
                                BossHerd,
                                BossPart,
                                DropKind(None),
                            ));
                        }
                    }
                    alive += size;
                }
            }
        }
    }
}

fn resolve_leader(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    hud: Option<ResMut<BossHealth>>,
    mut leaders: Query<(Entity, &mut HerdLeader, &Health, &PlanePos)>,
    mut herd: Query<(Entity, &mut Enemy, &mut EnemyBehaviour, &PlanePos), (With<BossHerd>, Without<Scattered>)>,
    bullets: Query<(Entity, &Bullet)>,
    vfx: Res<VfxAssets>,
    mut shake: ResMut<ScreenShake>,
    mut score: ResMut<Score>,
    lives: Res<Lives>,
    mut done: MessageWriter<LevelComplete>,
    mut sound: MessageWriter<SoundCue>,
) {
    let Ok((root, mut leader, health, pos)) = leaders.single_mut() else {
        return;
    };
    let frac = (health.hp as f32 / health.max.max(1) as f32).clamp(0.0, 1.0);
    if let Some(mut hud) = hud
        && hud.frac != frac
    {
        hud.frac = frac;
    }

    if let Some(elapsed) = leader.dying.as_mut() {
        let before = *elapsed;
        *elapsed += time.delta_secs();
        let now = *elapsed;
        // A blast every 0.4 s along the body while it goes down.
        if (now / 0.4).floor() > (before / 0.4).floor() {
            let k = (now / 0.4).floor();
            let offset = Vec2::new((k * 1.7).sin() * 2.2, (k * 2.3).cos() * 1.2);
            vfx::spawn_explosion(&mut commands, &vfx, pos.curr + offset, (k as u32).is_multiple_of(3));
            sound.write(SoundCue::Explosion);
        }
        if now + 1e-4 >= DEATH_SECS && lives.0 > 0 {
            vfx::spawn_explosion(&mut commands, &vfx, pos.curr, true);
            sound.write(SoundCue::HeavyImpact);
            commands.entity(root).despawn();
            commands.remove_resource::<BossHealth>();
            add_score(&mut score, DEATH_SCORE);
            done.write(LevelComplete);
        }
        return;
    }

    if health.hp <= 0 {
        leader.dying = Some(0.0);
        commands.entity(root).remove::<InPlane>();
        clear_enemy_bullets(&mut commands, &bullets);
        vfx::spawn_blood(&mut commands, &vfx, pos.curr, true);
        vfx::spawn_explosion(&mut commands, &vfx, pos.curr, true);
        shake.trigger(vfx::BOSS_PHASE_SHAKE_SECS, vfx::MAX_SHAKE_AMPLITUDE);
        sound.write(SoundCue::HeavyImpact);
        // Leaderless, the whole herd flees.
        // It is no longer a threat: fleeing beasts cannot ram.
        for (entity, mut enemy, mut behaviour, at) in &mut herd {
            scatter_member(&mut commands, entity, &mut enemy, &mut behaviour, at.curr, pos.curr);
            commands.entity(entity).remove::<(Rams, Leaper)>();
        }
        return;
    }

    let phase = leader_phase(frac, &leader.def.phases);
    if phase <= leader.phase {
        return;
    }
    leader.phase = phase;
    leader.phase_elapsed = 0.0;
    leader.herd_clock = 0.0;
    leader.flock_clock = 0.0;
    leader.fire = vec![FireClock::default(); leader.def.phases[phase].patterns.len()];
    if phase == 1 {
        leader.roar = ROAR_SECS;
    }
    commands.entity(root).insert(Invulnerable {
        secs: INVULNERABLE_SECS,
    });
    clear_enemy_bullets(&mut commands, &bullets);
    shake.trigger(vfx::BOSS_PHASE_SHAKE_SECS, vfx::MAX_SHAKE_AMPLITUDE);
    sound.write(SoundCue::BossPhase);
}

/// Walks the leader's legs, bobs its neck and rears its head in the roar.
fn animate_leader(
    time: Res<Time>,
    leaders: Query<(&HerdLeader, &EnemyRig)>,
    mut transforms: Query<&mut Transform>,
) {
    let t = time.elapsed_secs();
    for (leader, rig) in &leaders {
        let roar = smoothstep(leader.roar / ROAR_SECS * 3.0).min(smoothstep((ROAR_SECS - leader.roar) * 4.0));
        let roar = if leader.roar > 0.0 { roar } else { 0.0 };
        for (i, (part, entity, rest)) in rig.parts.iter().enumerate() {
            let Ok(mut transform) = transforms.get_mut(*entity) else {
                continue;
            };
            let rotation = match *part {
                Part::Leg { side: Some(side), index } | Part::Shin { side, index } => {
                    let (hip, knee) = stride_angles(leader.gait, index, side, 0.0, 0.0);
                    let angle = if matches!(part, Part::Shin { .. }) { knee } else { hip };
                    Quat::from_rotation_z(angle * 0.7)
                }
                Part::Neck => Quat::from_rotation_z(0.06 * (leader.gait * 2.0).sin() - 0.35 * roar),
                Part::Head => Quat::from_rotation_z(-0.5 * roar),
                Part::Tail => Quat::from_rotation_z(0.15 * (TAU * 0.7 * t).sin()),
                Part::Barrel => Quat::from_rotation_z(leader.trunk.angle),
                Part::Glow => {
                    let scale = glow_pulse(t, i as f32 * 0.9, roar);
                    transform.scale = rest.scale * scale;
                    continue;
                }
                _ => continue,
            };
            transform.rotation = rest.rotation * rotation;
        }
    }
}

/// Wires up the herd leader's fixed-step fight and its animation.
pub struct HerdLeaderPlugin;

impl Plugin for HerdLeaderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WarningAssets>()
            .add_systems(Startup, setup_warning_assets)
            .add_systems(Update, (pulse_warnings, aim_trunk_beam))
            .add_systems(
            FixedUpdate,
            (
                move_leader
                    .run_if(resource_exists::<TerrainProfile>)
                    .run_if(resource_exists::<LevelClock>)
                    .in_set(GameSet::Movement),
                (fire_leader, fire_trunk, call_herd).in_set(GameSet::Spawn),
                resolve_leader
                    .before(crate::combat::collision::despawn_offscreen_bullets)
                    .in_set(GameSet::Cleanup),
            ),
        )
        .add_systems(
            PostUpdate,
            animate_leader.before(bevy::transform::TransformSystems::Propagate),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boss::{Boss, BossHealth, sandworm::Sandworm};
    use crate::combat::{Bullet, Faction, Health, Invulnerable, PlayerHit};
    use crate::core::InPlane;
    use crate::player::Player;
    use crate::core::{Collider, PlanePos};
    use crate::enemies::{Enemy, EnemyBehaviour, PathDef};
    use crate::flock::{FlockMember, Scattered};
    use crate::level::data::{LevelData, parse_level};
    use crate::level::terrain::TerrainProfile;
    use crate::level::timeline::restart_from_section;
    use crate::level::LevelPlugin;
    use crate::mechanics::score::Score;
    use crate::state::AppState;
    use bevy::state::app::StatesPlugin;

    const STEP: f32 = 1.0 / 120.0;

    fn level(herd_interval: f32) -> LevelData {
        let text = format!(
            r#"(name: "Herd test", scroll_speed: 5.4, terrain: (ground: [(-1000.0, -5.0), (5000.0, -5.0)]),
                sections: [(name: "Boss", start: 0.0, sun_elevation_deg: 30.0, sun_color: (1.0, 1.0, 1.0),
                    fog_density: 0.0, sandstorm: false)],
                events: [(t: 0.0, kind: Boss)],
                enemies: {{
                    "runner": (hp: 1, radius: 0.6, score: 50, path: Ground(speed: 3.0), fire: None,
                        drop: None, model: "herd_runner", captive: None),
                    "flyer": (hp: 1, radius: 0.5, score: 50, path: Straight(vel: (-5.0, 0.0)), fire: None,
                        drop: None, model: "flock_flyer", captive: None),
                }},
                herd_leader: Some((hp: 1000, radius: 1.8, model: "herd_leader", phases: [
                    (hp_below: 1.0, herd: Some((enemy: "runner", interval: {herd_interval})),
                        patterns: [(pattern: Aimed(count: 3, spread_deg: 20.0, speed: 7.0), interval: 1.4, start_delay: 1.0)]),
                    (hp_below: 0.66, herd: Some((enemy: "runner", interval: {herd_interval})),
                        flock: Some((member: "flyer", count: 6, formation: Vee, spacing: (1.0, 0.7), interval: 4.0)),
                        patterns: [(pattern: Ring(count: 12, speed: 5.0, rotation_deg: 0.0), interval: 2.0, start_delay: 0.5)]),
                    (hp_below: 0.33, charge: true, herd: Some((enemy: "runner", interval: {herd_interval})),
                        patterns: [(pattern: Aimed(count: 3, spread_deg: 20.0, speed: 8.0), interval: 1.2, start_delay: 0.5)]),
                ])),
            )"#
        );
        parse_level(&text).expect("herd test level parses")
    }

    pub(super) fn encounter_with(herd_interval: f32) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin, LevelPlugin));
        app.update();
        app.update();
        let data = level(herd_interval);
        app.insert_resource(TerrainProfile::from_def(&data.terrain));
        app.insert_resource(data);
        restart_from_section(app.world_mut(), 0);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        tick(&mut app, 1);
        let leader = app
            .world_mut()
            .query_filtered::<Entity, With<HerdLeader>>()
            .single(app.world())
            .expect("the boss event spawns one herd leader");
        (app, leader)
    }

    pub(super) fn encounter() -> (App, Entity) {
        encounter_with(0.9)
    }

    pub(super) fn tick(app: &mut App, count: usize) {
        for _ in 0..count {
            let world = app.world_mut();
            world
                .resource_mut::<Time<Fixed>>()
                .advance_by(std::time::Duration::from_secs_f32(STEP));
            world.run_schedule(FixedUpdate);
        }
    }

    pub(super) fn secs(s: f32) -> usize {
        (s * 120.0).round() as usize
    }

    pub(super) fn player_shot(app: &mut App, pos: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                Bullet {
                    faction: Faction::Player,
                    vel: Vec2::ZERO,
                    damage: 1,
                },
                PlanePos::new(pos),
                Collider { radius: 0.12 },
            ))
            .id()
    }

    fn count<F: bevy::ecs::query::QueryFilter>(app: &mut App) -> usize {
        app.world_mut().query_filtered::<(), F>().iter(app.world()).count()
    }

    #[test]
    fn boss_event_spawns_the_herd_leader_not_the_worm() {
        let (mut app, leader) = encounter();
        assert!(app.world().get::<Boss>(leader).is_some());
        assert_eq!(count::<With<Sandworm>>(&mut app), 0);
        assert_eq!(app.world().resource::<BossHealth>().frac, 1.0);
    }

    #[test]
    fn leader_strolls_on_screen() {
        for step in 0..600 {
            let x = leader_home_x(step as f32 * 0.05);
            assert!((6.0..=12.0).contains(&x), "home x {x}");
        }
        let (mut app, leader) = encounter();
        tick(&mut app, secs(3.0));
        let t = app.world().get::<HerdLeader>(leader).unwrap().t;
        let x = app.world().get::<PlanePos>(leader).unwrap().curr.x;
        assert!((x - leader_home_x(t)).abs() < 0.5, "leader at {x}, home {}", leader_home_x(t));
    }

    #[test]
    fn phase_one_herd_stampedes_past() {
        let (mut app, _) = encounter();
        tick(&mut app, secs(6.0));
        let world = app.world_mut();
        let herd: Vec<(Vec2, bool)> = world
            .query_filtered::<(&Enemy, &EnemyBehaviour), With<BossHerd>>()
            .iter(world)
            .map(|(enemy, behaviour)| (enemy.spawn, matches!(behaviour.path, PathDef::Ground { .. })))
            .collect();
        assert!(herd.len() as f32 >= 6.0 / 0.9 - 1.0, "only {} beasts", herd.len());
        for (spawn, grounded) in herd {
            assert!(grounded);
            assert!(spawn.x >= 17.0, "a beast popped in at {spawn}");
        }
    }

    #[test]
    fn boss_herd_is_capped() {
        let (mut app, _) = encounter_with(0.05);
        let mut most = 0;
        for _ in 0..secs(10.0) {
            tick(&mut app, 1);
            most = most.max(count::<With<BossHerd>>(&mut app));
        }
        assert!(most <= MAX_BOSS_HERD, "{most} beasts alive at once");
        assert!(most >= MAX_BOSS_HERD - 2, "the cap is reached, got {most}");
    }

    #[test]
    fn phase_two_roars_and_calls_flocks() {
        let (mut app, leader) = encounter();
        tick(&mut app, secs(1.0));
        app.world_mut().get_mut::<Health>(leader).unwrap().hp = 660;
        tick(&mut app, 1);
        assert_eq!(app.world().get::<HerdLeader>(leader).unwrap().phase, 1);
        assert!(app.world().get::<Invulnerable>(leader).is_some());
        assert!(app.world().get::<HerdLeader>(leader).unwrap().roar > 0.0);
        tick(&mut app, secs(4.1));
        assert!(count::<(With<FlockMember>, With<BossHerd>)>(&mut app) > 0, "no flock was called");
    }

    #[test]
    fn boss_herd_drops_nothing_alone() {
        let (mut app, _) = encounter();
        app.world_mut().resource_mut::<LevelData>().enemies.get_mut("runner").unwrap().drop =
            Some(crate::mechanics::powerups::PowerupKind::Graze);
        tick(&mut app, secs(4.0));
        let world = app.world_mut();
        let drops: Vec<bool> = world
            .query_filtered::<&crate::combat::DropKind, With<BossHerd>>()
            .iter(world)
            .map(|drop| drop.0.is_some())
            .collect();
        assert!(!drops.is_empty());
        assert!(drops.iter().all(|has| !has), "boss-herd kills must not shower pickups");
    }

    #[test]
    fn fleeing_herd_cannot_ram_after_the_leader_falls() {
        let (mut app, leader) = encounter();
        let world = app.world_mut();
        let mut level = world.resource_mut::<LevelData>();
        level.enemies.get_mut("runner").unwrap().leap = Some(crate::enemies::LeapDef {
            reach: 2.5,
            height: 3.0,
            secs: 0.9,
            cooldown: 1.6,
        });
        tick(&mut app, secs(4.0));
        assert!(count::<(With<BossHerd>, With<crate::enemies::Rams>)>(&mut app) > 0);
        let pos = app.world().get::<PlanePos>(leader).unwrap().curr;
        app.world_mut().get_mut::<Health>(leader).unwrap().hp = 1;
        player_shot(&mut app, pos);
        tick(&mut app, 2);
        assert_eq!(count::<(With<BossHerd>, With<crate::enemies::Rams>)>(&mut app), 0);
    }

    #[test]
    fn herd_leader_death_scatters_herd_and_completes_level() {
        let (mut app, leader) = encounter();
        tick(&mut app, secs(4.0));
        let pos = app.world().get::<PlanePos>(leader).unwrap().curr;
        app.world_mut().get_mut::<Health>(leader).unwrap().hp = 1;
        player_shot(&mut app, pos);
        tick(&mut app, 1);
        assert_eq!(app.world().get::<Health>(leader).unwrap().hp, 0);
        tick(&mut app, secs(3.0));
        assert!(app.world().get_entity(leader).is_err());
        let world = app.world_mut();
        let unscattered = world
            .query_filtered::<(), (With<BossHerd>, Without<Scattered>)>()
            .iter(world)
            .count();
        assert_eq!(unscattered, 0, "the herd flees when its leader falls");
        assert!(!app.world().contains_resource::<BossHealth>());
        assert!(app.world().resource::<Score>().points >= 12_000);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Victory);
    }

    #[test]
    fn charge_cycle_timing() {
        let steps = [0.0, 4.5, 5.5, 7.0, 7.8, 8.5, 9.2].map(|t| charge_step(t).0);
        use ChargeStep::*;
        assert_eq!(steps, [Run, Leap, Away, Warn, Crash, Run, Run]);
    }

    #[test]
    fn leap_goes_towards_camera_and_crash_returns() {
        let from = Vec2::new(9.0, -3.2);
        assert_eq!(leap_pose(from, 0.0), (from, 0.0));
        assert!((leap_pose(from, 1.0).1 - CHARGE_DEPTH).abs() < 1e-4);
        assert!((leap_pose(from, 0.5).0.y - (from.y + 4.0)).abs() < 1e-4);
        let depths: Vec<f32> = (0..=20).map(|i| leap_pose(from, i as f32 / 20.0).1).collect();
        assert!(depths.windows(2).all(|w| w[1] >= w[0]), "{depths:?}");
        assert_eq!(crash_pose(-4.0, -5.0, 1.8, 1.0), (Vec2::new(-4.0, -3.2), 0.0));
        assert!((crash_pose(-4.0, -5.0, 1.8, 0.0).1 - CHARGE_DEPTH).abs() < 1e-4);
    }

    fn player(app: &mut App) -> Entity {
        app.world_mut()
            .query_filtered::<Entity, With<Player>>()
            .single(app.world())
            .unwrap()
    }

    /// Holds the player at `at`; a player the landing just knocked out is
    /// left alone.
    fn place_player(app: &mut App, at: Vec2) {
        let world = app.world_mut();
        if let Some(mut pos) = world.query_filtered::<&mut PlanePos, With<Player>>().iter_mut(world).next() {
            pos.set(at);
        }
    }

    /// Enters phase 3 and returns once its charge clock has reached `t`.
    fn charge_until(app: &mut App, leader: Entity, t: f32, player_at: Vec2) {
        while app.world().get::<HerdLeader>(leader).unwrap().charge_t < t {
            place_player(app, player_at);
            tick(app, 1);
        }
    }

    fn phase_three(invulnerable_player: bool) -> (App, Entity) {
        let (mut app, leader) = encounter();
        tick(&mut app, secs(2.5));
        if invulnerable_player {
            let player = player(&mut app);
            app.world_mut().entity_mut(player).insert(Invulnerable { secs: 1000.0 });
        }
        app.world_mut().get_mut::<Health>(leader).unwrap().hp = 300;
        tick(&mut app, 1);
        assert_eq!(app.world().get::<HerdLeader>(leader).unwrap().phase, 2);
        (app, leader)
    }

    #[test]
    fn phase_three_charge_is_untouchable_and_warned() {
        let (mut app, leader) = phase_three(true);
        let spot = Vec2::new(-3.0, 0.0);
        charge_until(&mut app, leader, 5.5, spot);
        assert!(app.world().get::<InPlane>(leader).is_none());
        let pos = app.world().get::<PlanePos>(leader).unwrap().curr;
        app.world_mut().entity_mut(leader).remove::<Invulnerable>();
        player_shot(&mut app, pos);
        tick(&mut app, 1);
        assert_eq!(app.world().get::<Health>(leader).unwrap().hp, 300, "out of reach while charging");

        charge_until(&mut app, leader, 7.0, spot);
        let world = app.world_mut();
        let warnings: Vec<f32> = world.query::<&LandingWarning>().iter(world).map(|w| w.x).collect();
        assert_eq!(warnings, vec![spot.x]);

        charge_until(&mut app, leader, 8.3, spot);
        assert!(app.world().get::<InPlane>(leader).is_some());
        assert_eq!(count::<With<LandingWarning>>(&mut app), 0);
        let landed = app.world().get::<PlanePos>(leader).unwrap().curr;
        assert!((landed.x - spot.x).abs() < 1.5, "landed at {landed}, warned at {}", spot.x);
        let world = app.world_mut();
        let enemy_shots = world
            .query::<&Bullet>()
            .iter(world)
            .filter(|b| b.faction == Faction::Enemy)
            .count();
        assert!(enemy_shots >= 10, "the landing throws out a ring, got {enemy_shots}");
    }

    fn landing_hits(player_moves_away: bool) -> usize {
        let (mut app, leader) = phase_three(true);
        let spot = Vec2::new(-2.0, -3.5);
        charge_until(&mut app, leader, 7.0, spot);
        let stand = if player_moves_away { spot + Vec2::X * 6.0 } else { spot };
        charge_until(&mut app, leader, 7.95, stand);
        // Only the landing may hurt now: no stray shots, no shield.
        let world = app.world_mut();
        let shots: Vec<Entity> = world.query_filtered::<Entity, With<Bullet>>().iter(world).collect();
        for shot in shots {
            world.despawn(shot);
        }
        let player = player(&mut app);
        app.world_mut().entity_mut(player).remove::<Invulnerable>();
        app.world_mut().resource_mut::<Messages<PlayerHit>>().clear();
        charge_until(&mut app, leader, 8.12, stand);
        app.world_mut().resource_mut::<Messages<PlayerHit>>().drain().count()
    }

    #[test]
    fn trunk_laser_burns_a_ship_that_holds_still() {
        let (mut app, leader) = encounter();
        {
            let mut boss = app.world_mut().get_mut::<HerdLeader>(leader).unwrap();
            let phase = &mut boss.def.phases[0];
            phase.patterns.clear();
            phase.herd = None;
            phase.trunk_laser = Some(TrunkLaserDef { interval: 0.5, aim: 0.6, beam: 0.6, sweep_deg: 0.0 });
            boss.trunk.state = TrunkState::Resting { left: 0.2 };
        }
        tick(&mut app, secs(2.5));
        let player = player(&mut app);
        app.world_mut().entity_mut(player).remove::<Invulnerable>();
        app.world_mut().resource_mut::<Messages<PlayerHit>>().clear();
        let mut hits = 0;
        let mut fired = false;
        for _ in 0..secs(2.0) {
            tick(&mut app, 1);
            hits += app.world_mut().resource_mut::<Messages<PlayerHit>>().drain().count();
            let boss = app.world().get::<HerdLeader>(leader).unwrap();
            fired |= matches!(boss.trunk.state, TrunkState::Firing { .. });
            if hits > 0 {
                break;
            }
        }
        assert!(fired, "the trunk fires");
        assert!(hits >= 1, "the beam hits the ship in its line");
    }

    #[test]
    fn landing_hits_player_under_it() {
        assert!(landing_hits(false) >= 1);
        assert_eq!(landing_hits(true), 0);
    }

    #[test]
    fn checkpoint_mid_charge_resets_the_fight() {
        let (mut app, leader) = phase_three(true);
        charge_until(&mut app, leader, 7.0, Vec2::new(0.0, 0.0));
        assert_eq!(count::<With<LandingWarning>>(&mut app), 1);
        restart_from_section(app.world_mut(), 0);
        app.world_mut().flush();
        assert_eq!(count::<With<HerdLeader>>(&mut app), 0);
        assert_eq!(count::<With<BossHerd>>(&mut app), 0);
        assert_eq!(count::<With<LandingWarning>>(&mut app), 0);
        tick(&mut app, 2);
        let world = app.world_mut();
        let phases: Vec<usize> = world.query::<&HerdLeader>().iter(world).map(|l| l.phase).collect();
        assert_eq!(phases, vec![0]);
        assert_eq!(app.world().resource::<BossHealth>().frac, 1.0);
    }
}

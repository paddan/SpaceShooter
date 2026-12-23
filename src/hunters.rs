//! The savanna's hunters: enemy behaviours that go after the ship.
//!
//! * **Locusts** ([`LocustDef`]) lurk in the grass until the ship comes
//!   near, then pour out of it one after another and fly as one big, unruly
//!   cloud: the swarm as a whole drifts after the ship while each locust
//!   jitters, crowds its neighbours and darts about inside it, and stings
//!   the ship on contact.
//! * **Vultures** ([`StoopDef`]) circle at the top of the screen, shudder,
//!   and stoop on a curve down through where the ship was, then climb away.
//! * **Poachers** ([`SnipeDef`]) creep through the tall grass out of reach,
//!   rise, track the ship with a red sight line that locks, then fire a
//!   laser beam along it that cuts the whole screen, and duck again.
//!
//! Each is opt-in data on an [`EnemyDef`], so a level file can mix them
//! into any enemy.

use std::f32::consts::TAU;

use bevy::ecs::system::EntityCommands;
use bevy::prelude::*;
use bevy::time::Fixed;
use serde::Deserialize;

use bevy::platform::collections::HashMap;

use crate::combat::{EnemyKilled, Hostile, Invulnerable, PlayerHit};
use crate::core::{Collider, GameSet, InPlane, PLAY_HALF_H, PLAY_HALF_W, PlanePos};
use crate::enemies::DESPAWN_MARGIN_RIGHT;
use crate::enemies::{Enemy, EnemyBehaviour, EnemyDef, PathDef, SwarmMember};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::player::Player;
use crate::render::dirt::Burrows;
use crate::render::laser::{Laser, LaserAim, LaserAssets, LaserPlugin, spawn_laser};
use crate::tactics::shudder;

/// A locust in a swarm: the swarm drifts after the ship at `speed` for
/// `chase` seconds, then flies off to the left. `turn` is how quickly each
/// locust follows its urges (higher is twitchier) and `cloud` how far the
/// swarm is spread when it arrives. With `lurk`, the swarm instead sits in
/// the grass, out of reach, until the ship is within `lurk` units to its
/// left, and then pours out of it.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct LocustDef {
    pub speed: f32,
    pub turn: f32,
    pub chase: f32,
    #[serde(default = "default_cloud")]
    pub cloud: f32,
    #[serde(default)]
    pub lurk: Option<f32>,
}

/// Seconds over which a woken swarm pours out of the grass.
pub const LOCUST_POUR_SECS: f32 = 1.1;

fn default_cloud() -> f32 {
    2.5
}

/// A vulture: `after` seconds from spawning it shudders for `windup`, then
/// stoops through the ship's position at `speed`.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct StoopDef {
    pub after: f32,
    pub windup: f32,
    pub speed: f32,
}

/// A poacher: hidden `hide` seconds between shots, aims for `aim` seconds
/// (the last [`SNIPE_LOCK`] of it locked), then fires a laser beam along the
/// locked line for `beam` seconds. Hidden, it sits `sink` below the grass
/// and cannot be hit.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct SnipeDef {
    pub hide: f32,
    pub aim: f32,
    #[serde(default = "default_beam")]
    pub beam: f32,
    #[serde(default = "default_sink")]
    pub sink: f32,
}

fn default_beam() -> f32 {
    0.45
}

fn default_sink() -> f32 {
    1.4
}

/// Seconds at the end of a poacher's aim when the sight stops tracking.
pub const SNIPE_LOCK: f32 = 0.3;
/// Seconds a poacher takes to rise out of or duck back into the grass.
pub const SNIPE_RISE: f32 = 0.35;
/// How far ahead of the poacher's muzzle the sight line and beam reach.
pub const SIGHT_LENGTH: f32 = 45.0;
/// Half the width of a poacher's laser beam, for hitting the ship.
pub const BEAM_HALF_WIDTH: f32 = 0.22;
/// Where the climbing vulture leaves the screen, above the top edge.
pub const STOOP_EXIT_Y: f32 = PLAY_HALF_H + 5.0;

/// Adds the hunter components an enemy definition asks for.
pub fn insert_hunter(entity: &mut EntityCommands, def: &EnemyDef) {
    let seed = entity.id().index_u32();
    if let Some(locust) = def.locust {
        entity.insert((
            Locust {
                def: locust,
                vel: Vec2::NEG_X * locust.speed,
                age: 0.0,
                seed: unit_hash(seed) * TAU,
                placed: false,
                lurk: if locust.lurk.is_some() { Lurk::Hiding } else { Lurk::Out },
            },
        ));
        if locust.lurk.is_some() {
            // In the grass it neither stings nor can be shot.
            entity.insert(Burrows::new(def.radius)).remove::<Hostile>();
        } else {
            entity.insert(Stings);
        }
    }
    if let Some(stoop) = def.stoop {
        entity.insert(Stooper {
            def: stoop,
            state: StoopState::Circling,
        });
    }
    if let Some(snipe) = def.snipe {
        // Starts hidden: out of reach until it first rises.
        entity.insert(Poacher {
            def: snipe,
            state: SnipeState::Hidden { left: snipe.hide * (0.5 + 0.5 * unit_hash(seed ^ 0x51)) },
        });
        entity.insert(Burrows::new(def.radius));
        entity.remove::<Hostile>();
    }
}

pub(crate) fn unit_hash(a: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65_535.0
}

/// An enemy that hurts the ship by touching it, and dies doing so.
#[derive(Component, Debug, Clone, Copy)]
pub struct Stings;

/// A locust's flight inside its swarm.
#[derive(Component, Debug, Clone, Copy)]
pub struct Locust {
    pub def: LocustDef,
    pub vel: Vec2,
    pub age: f32,
    /// Phase of its own wandering, so no two locusts fly alike.
    pub seed: f32,
    /// Already scattered into the cloud it arrives in.
    pub placed: bool,
    pub lurk: Lurk,
}

/// Whether a locust is still down in the grass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lurk {
    /// Hidden in the grass, scrolling with the ground.
    Hiding,
    /// Woken, `left` seconds before it bursts out.
    Waking { left: f32 },
    /// Out of the grass and flying with the swarm.
    Out,
}

/// The velocity a locust bursts out of the grass with: up and a little
/// ahead or behind, each its own way.
pub fn burst_velocity(seed: f32, speed: f32, scroll: f32) -> Vec2 {
    let a = unit_hash((seed * 1000.0) as u32 ^ 0xB0B5);
    let b = unit_hash((seed * 1000.0) as u32 ^ 0x7A11);
    Vec2::new((a - 0.6) * speed * 0.9 - scroll * 0.4, speed * (1.1 + b * 0.7))
}

/// Where a locust sits in the arriving cloud, relative to its spawn: ahead
/// of the screen edge and spread up and down.
pub fn cloud_offset(seed: f32, cloud: f32) -> Vec2 {
    cloud_point(seed) * cloud
}

/// A point of the arriving cloud for `seed`, in [0, 2] × [-1, 1].
fn cloud_point(seed: f32) -> Vec2 {
    let a = unit_hash((seed * 1000.0) as u32 ^ 0xC10D);
    let b = unit_hash((seed * 1000.0) as u32 ^ 0x5EED);
    Vec2::new(a * 2.0, b * 2.0 - 1.0)
}

/// The farthest right a locust is scattered to: inside the bound past which
/// enemies are removed, so no locust of a wave is lost before it shows.
pub const LOCUST_FARTHEST_X: f32 = PLAY_HALF_W + DESPAWN_MARGIN_RIGHT - 1.0;

/// Where in its patch of grass a lurking locust spawned at `x` sits: up to
/// `cloud * 3.2` to the right, squeezed to stay within [`LOCUST_FARTHEST_X`].
pub fn lurk_x(x: f32, seed: f32, cloud: f32) -> f32 {
    let room = (LOCUST_FARTHEST_X - x).max(0.0);
    x + cloud_point(seed).x * 0.5 * (cloud * 3.2).min(room)
}

/// How high above the ground a lurking locust sits: down among the stems.
fn lurk_height(seed: f32) -> f32 {
    0.2 + 0.4 * unit_hash((seed * 1000.0) as u32 ^ 0x6A55)
}

/// What the rest of a swarm looks like to one of its locusts.
#[derive(Debug, Clone, Copy, Default)]
pub struct SwarmView {
    /// Centre of the swarm.
    pub centre: Vec2,
    /// Average velocity of the swarm.
    pub drift: Vec2,
    /// Push away from neighbours that are too close.
    pub crowding: Vec2,
}

/// The velocity a locust wants: the swarm drifting after the ship (or off
/// to the left once its chase is over), pulled back into the cloud, pushed
/// off its neighbours, and a restless wander of its own on top.
pub fn swarm_heading(locust: &Locust, pos: Vec2, view: SwarmView, ship: Option<Vec2>) -> Vec2 {
    let speed = locust.def.speed;
    let chasing = locust.age < locust.def.chase;
    let goal = match ship.filter(|_| chasing) {
        Some(ship) => (ship - view.centre).try_normalize().unwrap_or(Vec2::NEG_X),
        None => Vec2::NEG_X * 1.4,
    };
    let cohesion = (view.centre - pos).clamp_length_max(3.0) * 0.9;
    let align = (view.drift - locust.vel) * 0.25;
    // Two incommensurate turns make the wander look random, not periodic.
    let wander_angle = locust.seed + locust.age * (1.7 + locust.seed * 0.3) + (locust.age * 4.3 + locust.seed).sin() * 2.2;
    let wander = Vec2::from_angle(wander_angle) * speed * 0.9;
    let wanted = goal * speed * 0.75 + cohesion + align + view.crowding * 3.0 + wander;
    wanted.clamp_length_max(speed * 1.6)
}

/// Locusts closer than this push each other apart.
pub const LOCUST_SPACING: f32 = 0.8;

/// Scatters new locusts into their cloud (or the grass), wakes lurking
/// swarms as the ship nears and pours them out, then steers each flying
/// locust by its swarm after the path step and sets the next step.
#[allow(clippy::type_complexity)]
fn steer_locusts(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    players: Query<&PlanePos, (With<Player>, Without<Locust>)>,
    mut locusts: Query<(Entity, &mut Locust, &mut Enemy, &mut EnemyBehaviour, &mut PlanePos, Option<&SwarmMember>)>,
) {
    let dt = time.delta_secs();
    let ship = players.iter().next().map(|pos| pos.curr);
    let scroll = clock.as_ref().map_or(0.0, |clock| clock.speed);
    let ground = |x: f32, fallback: f32| match (&terrain, &clock) {
        (Some(terrain), Some(clock)) => terrain.ground_y(clock.distance + x),
        _ => fallback,
    };
    // Every member of one spawn wave flies as one swarm.
    let group = |entity: Entity, member: Option<&SwarmMember>| member.map_or(u64::from(entity.index_u32()) | 1 << 40, |m| u64::from(m.0));

    // Swarms where a locust has woken: the rest of the swarm wakes with it.
    let mut woken: Vec<u64> = Vec::new();
    for (entity, mut locust, mut enemy, mut behaviour, mut pos, member) in &mut locusts {
        let Some(reach) = locust.def.lurk else {
            if !locust.placed {
                locust.placed = true;
                let mut at = pos.curr + cloud_offset(locust.seed, locust.def.cloud);
                at.x = at.x.min(LOCUST_FARTHEST_X.max(pos.curr.x));
                pos.curr = at;
                pos.prev = at;
            }
            continue;
        };
        if locust.lurk == Lurk::Out {
            continue;
        }
        // Down among the stems, a long patch of grass, riding the ground.
        let x = if locust.placed { pos.curr.x } else { lurk_x(pos.curr.x, locust.seed, locust.def.cloud) };
        let at = Vec2::new(x, ground(x, pos.curr.y) + lurk_height(locust.seed));
        if !locust.placed {
            locust.placed = true;
            pos.prev = at;
        }
        pos.curr = at;
        locust.vel = Vec2::NEG_X * scroll;
        enemy.spawn = at;
        enemy.age = 0.0;
        behaviour.path = PathDef::Straight { vel: locust.vel };
        let near = ship.map_or(at.x < 0.0, |ship| at.x - ship.x < reach);
        if locust.lurk == Lurk::Hiding && near {
            woken.push(group(entity, member));
        }
    }
    for (entity, mut locust, mut enemy, mut behaviour, pos, member) in &mut locusts {
        match locust.lurk {
            Lurk::Hiding if woken.contains(&group(entity, member)) => {
                // One after another, nearest the ship first.
                let order = ((pos.curr.x - ship.map_or(0.0, |s| s.x)) / 8.0).clamp(0.0, 1.0);
                let left = LOCUST_POUR_SECS * (0.6 * order + 0.4 * unit_hash((locust.seed * 1000.0) as u32 ^ 0xF00D));
                locust.lurk = Lurk::Waking { left };
            }
            Lurk::Waking { left } if left - dt <= 0.0 => {
                locust.lurk = Lurk::Out;
                locust.age = 0.0;
                locust.vel = burst_velocity(locust.seed, locust.def.speed, scroll);
                enemy.spawn = pos.curr;
                enemy.age = 0.0;
                behaviour.path = PathDef::Straight { vel: locust.vel };
                commands.entity(entity).insert((Stings, Hostile));
            }
            Lurk::Waking { left } => locust.lurk = Lurk::Waking { left: left - dt },
            _ => {}
        }
    }

    let members: Vec<(Entity, u64, Vec2, Vec2)> = locusts
        .iter()
        .filter(|(_, locust, ..)| locust.lurk == Lurk::Out)
        .map(|(entity, locust, _, _, pos, member)| (entity, group(entity, member), pos.curr, locust.vel))
        .collect();
    let mut swarms: HashMap<u64, (Vec2, Vec2, f32)> = HashMap::default();
    for &(_, id, pos, vel) in &members {
        let entry = swarms.entry(id).or_default();
        entry.0 += pos;
        entry.1 += vel;
        entry.2 += 1.0;
    }

    for (entity, mut locust, mut enemy, mut behaviour, pos, member) in &mut locusts {
        if locust.lurk != Lurk::Out {
            continue;
        }
        let id = group(entity, member);
        let Some(&(sum_pos, sum_vel, count)) = swarms.get(&id) else {
            continue;
        };
        let mut crowding = Vec2::ZERO;
        for &(other, other_id, other_pos, _) in &members {
            if other == entity || other_id != id {
                continue;
            }
            let away = pos.curr - other_pos;
            let distance = away.length();
            if distance < LOCUST_SPACING && distance > 1e-4 {
                crowding += away / distance * (1.0 - distance / LOCUST_SPACING);
            }
        }
        let view = SwarmView { centre: sum_pos / count, drift: sum_vel / count, crowding };
        locust.age += dt;
        let wanted = swarm_heading(&locust, pos.curr, view, ship);
        // Fresh out of the grass it keeps climbing a moment before it
        // listens to the swarm.
        let turn = if locust.age < 0.35 { locust.def.turn * 0.25 } else { locust.def.turn };
        let blend = 1.0 - (-turn * dt).exp();
        locust.vel = locust.vel.lerp(wanted, blend);
        enemy.spawn = pos.curr;
        enemy.age = 0.0;
        behaviour.path = PathDef::Straight { vel: locust.vel };
    }
}

/// Where a vulture is in its attack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StoopState {
    /// Following its path along the top of the screen.
    Circling,
    /// Shuddering in place before the dive; `since` seconds in.
    Winding { since: f32 },
    /// On its curve down through the ship's position and away.
    Stooping,
}

/// A vulture's attack state.
#[derive(Component, Debug, Clone, Copy)]
pub struct Stooper {
    pub def: StoopDef,
    pub state: StoopState,
}

/// The curve of a stoop from `from` down through `target` and up out of the
/// top of the screen, as a [`PathDef::Curve`] relative to `from`.
pub fn stoop_curve(from: Vec2, target: Vec2, speed: f32) -> PathDef {
    let run = (from.x - target.x).abs().max(5.0);
    let exit = Vec2::new(target.x - run, STOOP_EXIT_Y);
    // The control point that makes the curve pass through the target halfway.
    let via = 2.0 * target - 0.5 * (from + exit);
    let length = from.distance(target) + target.distance(exit);
    PathDef::Curve {
        via: via - from,
        to: exit - from,
        secs: length / speed.max(1e-3),
    }
}

fn advance_stoopers(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    players: Query<&PlanePos, (With<Player>, Without<Stooper>)>,
    mut vultures: Query<(Entity, &mut Stooper, &mut Enemy, &mut EnemyBehaviour, &mut PlanePos), With<InPlane>>,
) {
    let dt = time.delta_secs();
    let ship = players.iter().next().map(|pos| pos.curr);
    for (entity, mut vulture, mut enemy, mut behaviour, mut pos) in &mut vultures {
        match vulture.state {
            StoopState::Circling => {
                if enemy.age >= vulture.def.after {
                    vulture.state = StoopState::Winding { since: 0.0 };
                }
            }
            StoopState::Winding { since } => {
                let since = since + dt;
                if since >= vulture.def.windup {
                    let target = ship.unwrap_or(pos.curr + Vec2::new(-6.0, -8.0));
                    behaviour.path = stoop_curve(pos.curr, target, vulture.def.speed);
                    behaviour.fire = None;
                    enemy.spawn = pos.curr;
                    enemy.age = 0.0;
                    vulture.state = StoopState::Stooping;
                    commands.entity(entity).insert(Stings);
                } else {
                    // Hold still against the path while it shudders.
                    vulture.state = StoopState::Winding { since };
                    enemy.age -= dt;
                    pos.curr += shudder(since, vulture.def.windup) * 0.5;
                }
            }
            StoopState::Stooping => {}
        }
    }
}

/// Where a poacher is in its cycle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SnipeState {
    /// Down in the grass, out of reach, `left` seconds before it rises.
    Hidden { left: f32 },
    /// Rising out of the grass.
    Rising { since: f32 },
    /// Aiming at `target`; tracking until the last [`SNIPE_LOCK`].
    Aiming { since: f32, target: Vec2 },
    /// The laser burns along the line to `target`; `hit` once it has hurt
    /// the ship.
    Firing { since: f32, target: Vec2, hit: bool },
    /// Ducking back down after the shot.
    Ducking { since: f32 },
}

pub use crate::render::laser::SightPhase;

/// A poacher's hunt.
#[derive(Component, Debug, Clone, Copy)]
pub struct Poacher {
    pub def: SnipeDef,
    pub state: SnipeState,
}

impl Poacher {
    /// How far down in the grass it is: 1 hidden, 0 standing.
    pub fn sunk(&self) -> f32 {
        match self.state {
            SnipeState::Hidden { .. } => 1.0,
            SnipeState::Rising { since } => 1.0 - (since / SNIPE_RISE).clamp(0.0, 1.0),
            SnipeState::Aiming { .. } | SnipeState::Firing { .. } => 0.0,
            SnipeState::Ducking { since } => (since / SNIPE_RISE).clamp(0.0, 1.0),
        }
    }

    /// The sight line's target and what it shows, while aiming or firing.
    pub fn sight(&self) -> Option<(Vec2, SightPhase)> {
        match self.state {
            SnipeState::Aiming { since, target } if since >= self.def.aim - SNIPE_LOCK => Some((target, SightPhase::Locked)),
            SnipeState::Aiming { target, .. } => Some((target, SightPhase::Tracking)),
            SnipeState::Firing { target, .. } => Some((target, SightPhase::Firing)),
            _ => None,
        }
    }

    /// Seconds until the beam burns: zero while firing, `None` when not aiming.
    pub fn fires_in(&self) -> Option<f32> {
        match self.state {
            SnipeState::Aiming { since, .. } => Some((self.def.aim - since).max(0.0)),
            SnipeState::Firing { .. } => Some(0.0),
            _ => None,
        }
    }

    /// Steps the cycle by `dt`.
    pub fn step(&mut self, dt: f32, ship: Option<Vec2>, muzzle: Vec2) {
        let def = self.def;
        self.state = match self.state {
            SnipeState::Hidden { left } if left - dt <= 0.0 => SnipeState::Rising { since: 0.0 },
            SnipeState::Hidden { left } => SnipeState::Hidden { left: left - dt },
            SnipeState::Rising { since } if since + dt >= SNIPE_RISE => SnipeState::Aiming {
                since: 0.0,
                target: ship.unwrap_or(muzzle + Vec2::new(-10.0, 4.0)),
            },
            SnipeState::Rising { since } => SnipeState::Rising { since: since + dt },
            SnipeState::Aiming { since, target } => {
                let since = since + dt;
                if since >= def.aim {
                    SnipeState::Firing { since: 0.0, target, hit: false }
                } else if since < def.aim - SNIPE_LOCK {
                    SnipeState::Aiming { since, target: ship.unwrap_or(target) }
                } else {
                    SnipeState::Aiming { since, target }
                }
            }
            SnipeState::Firing { since, .. } if since + dt >= def.beam => SnipeState::Ducking { since: 0.0 },
            SnipeState::Firing { since, target, hit } => SnipeState::Firing { since: since + dt, target, hit },
            SnipeState::Ducking { since } if since + dt >= SNIPE_RISE => SnipeState::Hidden { left: def.hide },
            SnipeState::Ducking { since } => SnipeState::Ducking { since: since + dt },
        };
    }
}

/// Where a poacher's beam leaves from: the top of its body.
pub fn muzzle(pos: Vec2, collider: &Collider) -> Vec2 {
    pos + Vec2::new(-0.2, collider.radius * 0.6)
}

/// Whether a beam from `from` towards `target`, [`SIGHT_LENGTH`] long,
/// passes within `reach` of `point`.
pub fn beam_hits(from: Vec2, target: Vec2, point: Vec2, reach: f32) -> bool {
    let direction = (target - from).normalize_or(Vec2::NEG_X);
    let along = (point - from).dot(direction).clamp(0.0, SIGHT_LENGTH);
    (from + direction * along).distance(point) <= reach
}

/// Runs each poacher's cycle after the ground path has placed it, burns the
/// ship with its beam, and sinks it into the grass.
fn hunt_with_poachers(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    players: Query<(&PlanePos, &Collider, Has<Invulnerable>), (With<Player>, With<InPlane>, Without<Poacher>)>,
    mut poachers: Query<(Entity, &mut Poacher, &mut PlanePos, &Collider, Has<Hostile>)>,
    mut hits: MessageWriter<PlayerHit>,
) {
    let dt = time.delta_secs();
    let ship = players.iter().next();
    for (entity, mut poacher, mut pos, collider, hostile) in &mut poachers {
        let standing = muzzle(pos.curr, collider);
        poacher.step(dt, ship.map(|(pos, ..)| pos.curr), standing);
        if let SnipeState::Firing { since, target, hit: false } = poacher.state
            && let Some((ship_pos, ship_collider, invulnerable)) = ship
            && !invulnerable
            && beam_hits(standing, target, ship_pos.curr, BEAM_HALF_WIDTH + ship_collider.radius)
        {
            hits.write(PlayerHit { pos: ship_pos.curr });
            poacher.state = SnipeState::Firing { since, target, hit: true };
        }
        let sunk = poacher.sunk();
        pos.curr.y -= poacher.def.sink * sunk;
        // Bullets pass over a poacher deep in the grass.
        let reachable = sunk < 0.6;
        if reachable != hostile {
            if reachable {
                commands.entity(entity).insert(Hostile);
            } else {
                commands.entity(entity).remove::<Hostile>();
            }
        }
    }
}

/// Stinging enemies that touch the ship hurt it and die.
fn stings_hit_player(
    mut commands: Commands,
    stingers: Query<(Entity, &PlanePos, &Collider, Option<&EnemyBehaviour>), (With<Stings>, With<InPlane>)>,
    players: Query<(&PlanePos, &Collider, Has<Invulnerable>), (With<Player>, With<InPlane>)>,
    mut hit: MessageWriter<PlayerHit>,
    mut killed: MessageWriter<EnemyKilled>,
) {
    let mut hurt = false;
    for (entity, pos, collider, behaviour) in &stingers {
        for (ship, ship_collider, invulnerable) in &players {
            if pos.curr.distance(ship.curr) >= collider.radius * 0.75 + ship_collider.radius {
                continue;
            }
            if !invulnerable && !hurt {
                hit.write(PlayerHit { pos: ship.curr });
                hurt = true;
            }
            killed.write(EnemyKilled {
                entity,
                pos: pos.curr,
                score: 0,
                drop: None,
                captive: None,
                swarm: None,
                organic: behaviour.is_some_and(EnemyBehaviour::is_organic),
                radius: collider.radius,
            });
            commands.entity(entity).despawn();
            break;
        }
    }
}

/// The laser a poacher aims and fires with.
#[derive(Component, Debug, Clone, Copy)]
pub struct PoacherLaser(pub Entity);

/// Gives every new poacher its (hidden) laser.
fn attach_lasers(mut commands: Commands, assets: Res<LaserAssets>, poachers: Query<Entity, Added<Poacher>>) {
    for entity in &poachers {
        if let Some(laser) = spawn_laser(&mut commands, &assets, entity) {
            commands.entity(entity).insert(PoacherLaser(laser));
        }
    }
}

/// Points each poacher's laser from its muzzle past its target.
fn aim_lasers(poachers: Query<(&Poacher, &PlanePos, &Collider, &PoacherLaser)>, mut lasers: Query<&mut Laser>) {
    for (poacher, pos, collider, laser) in &poachers {
        let Ok(mut laser) = lasers.get_mut(laser.0) else {
            continue;
        };
        let muzzle = muzzle(pos.curr, collider);
        laser.aim = poacher.sight().map(|(target, phase)| LaserAim {
            from: muzzle - pos.curr,
            dir: (target - muzzle).normalize_or(Vec2::NEG_X),
            phase,
            half_width: BEAM_HALF_WIDTH,
            length: SIGHT_LENGTH,
        });
    }
}

/// Wires up the hunters' behaviours and sight lines.
pub struct HuntersPlugin;

impl Plugin for HuntersPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(LaserPlugin)
            .add_systems(Update, (attach_lasers, aim_lasers).chain())
            .add_systems(
                FixedUpdate,
                (
                    (steer_locusts, advance_stoopers, hunt_with_poachers)
                        .in_set(GameSet::Movement)
                        .after(crate::enemies::advance_enemies),
                    stings_hit_player.in_set(GameSet::Collision),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemies::{curve_point, path_pos};

    fn snipe() -> SnipeDef {
        SnipeDef { hide: 1.0, aim: 1.0, beam: 0.4, sink: 1.4 }
    }

    #[test]
    fn stoop_passes_through_the_target_and_climbs_out() {
        let from = Vec2::new(8.0, 7.5);
        let target = Vec2::new(-4.0, -3.0);
        let path = stoop_curve(from, target, 14.0);
        let PathDef::Curve { secs, .. } = path else { panic!("a curve") };
        let mid = path_pos(&path, from, secs * 0.5).0;
        assert!(mid.distance(target) < 1e-3, "{mid}");
        assert!(path_pos(&path, from, secs).0.y > PLAY_HALF_H, "climbs out of the top");
        assert!(path_pos(&path, from, 0.0).0.distance(from) < 1e-5);
    }

    #[test]
    fn curve_continues_straight_past_its_end() {
        let (via, to) = (Vec2::new(2.0, -4.0), Vec2::new(4.0, 0.0));
        let end = curve_point(via, to, 2.0, 2.0);
        let later = curve_point(via, to, 2.0, 3.0);
        assert!(end.distance(to) < 1e-5);
        assert!((later - end).normalize().distance((to - via).normalize()) < 1e-4);
    }

    fn locust(age: f32) -> Locust {
        Locust {
            def: LocustDef { speed: 6.0, turn: 3.0, chase: 2.0, cloud: 2.5, lurk: None },
            vel: Vec2::NEG_X,
            age,
            seed: 0.7,
            placed: true,
            lurk: Lurk::Out,
        }
    }

    #[test]
    fn a_swarm_drifts_after_the_ship_then_leaves() {
        let view = SwarmView { centre: Vec2::new(0.0, -5.0), drift: Vec2::ZERO, crowding: Vec2::ZERO };
        let ship = Some(Vec2::new(0.0, 5.0));
        // Averaged over a locust's wander, the swarm heads for the ship.
        let mean = |age: f32| (0..400).map(|i| swarm_heading(&locust(age + i as f32 * 0.01), view.centre, view, ship)).sum::<Vec2>() / 400.0;
        assert!(mean(0.0).y > 1.0, "chases: {}", mean(0.0));
        let leaving = mean(3.0);
        assert!(leaving.x < -2.0 && leaving.x.abs() > leaving.y.abs(), "leaves left: {leaving}");
    }

    #[test]
    fn locusts_are_pulled_into_the_cloud_and_jitter() {
        let view = SwarmView { centre: Vec2::ZERO, drift: Vec2::ZERO, crowding: Vec2::ZERO };
        let far = (0..200)
            .map(|i| swarm_heading(&locust(i as f32 * 0.01), Vec2::new(6.0, 0.0), view, None))
            .sum::<Vec2>()
            / 200.0;
        assert!(far.x < -2.0, "a straggler heads back to the swarm: {far}");
        let headings: Vec<f32> = (0..50).map(|i| swarm_heading(&locust(i as f32 * 0.1), Vec2::ZERO, view, None).to_angle()).collect();
        let spread = headings.iter().fold(f32::MIN, |a, b| a.max(*b)) - headings.iter().fold(f32::MAX, |a, b| a.min(*b));
        assert!(spread > 1.0, "each locust wanders: {spread}");
        let cloud: Vec<Vec2> = (0..30).map(|i| cloud_offset(i as f32 * 0.37, 2.5)).collect();
        assert!(cloud.iter().all(|p| (0.0..=5.0).contains(&p.x) && p.y.abs() <= 2.5));
        assert!(cloud.iter().any(|p| p.y > 1.0) && cloud.iter().any(|p| p.y < -1.0), "spread up and down");
    }

    #[test]
    fn a_whole_lurking_swarm_stays_inside_the_playfield() {
        for i in 0..200 {
            let seed = i as f32 * 0.137;
            let x = lurk_x(18.0, seed, 2.5);
            assert!((18.0..=LOCUST_FARTHEST_X).contains(&x), "{x}");
            assert!(!crate::enemies::enemy_out_of_bounds(Vec2::new(x, -4.5)));
        }
        let spread: Vec<f32> = (0..50).map(|i| lurk_x(18.0, i as f32 * 0.37, 2.5)).collect();
        assert!(spread.iter().cloned().fold(0.0, f32::max) - 18.0 > 3.0, "still a long patch");
    }

    #[test]
    fn a_beam_hits_along_its_line_only() {
        let from = Vec2::new(5.0, -4.0);
        let target = Vec2::new(-5.0, 1.0);
        assert!(beam_hits(from, target, target, 0.3));
        let past = from + (target - from).normalize() * 20.0;
        assert!(beam_hits(from, target, past, 0.3), "the beam carries on past the target");
        assert!(!beam_hits(from, target, target + Vec2::new(0.0, 1.0), 0.3));
        assert!(!beam_hits(from, target, from - (target - from).normalize() * 3.0, 0.3), "nothing behind the muzzle");
    }

    #[test]
    fn poacher_hides_rises_aims_locks_fires_and_ducks() {
        let mut poacher = Poacher { def: snipe(), state: SnipeState::Hidden { left: 0.5 } };
        let dt = 0.05;
        let mut ship = Vec2::new(-5.0, 0.0);
        let mut locked_at = None;
        let mut fired_at = Vec::new();
        let mut phases = Vec::new();
        for step in 0..120 {
            poacher.step(dt, Some(ship), Vec2::ZERO);
            if let Some((target, phase)) = poacher.sight() {
                if phases.last() != Some(&phase) {
                    phases.push(phase);
                }
                if phase == SightPhase::Locked && locked_at.is_none() {
                    locked_at = Some(target);
                }
                if phase == SightPhase::Firing {
                    fired_at.push(target);
                }
            }
            if step == 30 {
                assert_eq!(poacher.sunk(), 0.0, "standing while it aims");
            }
            ship.y += 0.05;
        }
        assert_eq!(&phases[..3], &[SightPhase::Tracking, SightPhase::Locked, SightPhase::Firing]);
        assert_eq!(fired_at.first().copied(), locked_at, "burns where the sight locked, not where the ship went");
        let hidden = Poacher { def: snipe(), state: SnipeState::Hidden { left: 1.0 } };
        assert_eq!(hidden.sunk(), 1.0);
        assert!(hidden.sight().is_none());
    }

    mod app {
        use super::super::*;
        use crate::level::data::parse_level;
        use crate::state::AppState;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::state::app::StatesPlugin;
        use std::time::Duration;

        const LEVEL: &str = r#"(name: "T", scroll_speed: 4.0, sections: [], events: [], terrain: (),
            enemies: {
                "poacher": (hp: 5, radius: 0.6, score: 10, path: Ground(speed: 0.0), fire: None,
                    drop: None, model: "ground_tank", captive: None,
                    snipe: Some((hide: 0.5, aim: 1.0, beam: 0.5))),
                "locust": (hp: 1, radius: 0.35, score: 5, path: Straight(vel: (-6.0, 0.0)), fire: None,
                    drop: None, model: "flock_flyer", captive: None,
                    locust: Some((speed: 6.0, turn: 3.0, chase: 4.0))),
                "lurker": (hp: 1, radius: 0.35, score: 5, path: Straight(vel: (-6.0, 0.0)), fire: None,
                    drop: None, model: "flock_flyer", captive: None,
                    locust: Some((speed: 6.0, turn: 3.0, chase: 4.0, lurk: Some(6.0)))),
            })"#;

        fn test_app() -> App {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
            app.update();
            app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
            app.update();
            app
        }

        fn tick(app: &mut App) {
            app.world_mut()
                .resource_mut::<Time<Fixed>>()
                .advance_by(Duration::from_secs_f32(1.0 / 120.0));
            app.world_mut().run_schedule(FixedUpdate);
        }

        fn spawn(app: &mut App, id: &'static str, at: Vec2) -> Entity {
            let level = parse_level(LEVEL).expect("test level parses");
            let def = level.enemies[id].clone();
            let entity = app
                .world_mut()
                .run_system_once(move |mut commands: Commands| crate::enemies::spawn_enemy(&mut commands, id, &def, at))
                .expect("spawns");
            app.world_mut().flush();
            entity
        }

        #[test]
        fn a_hidden_poacher_cannot_be_shot_until_it_rises() {
            let mut app = test_app();
            let poacher = spawn(&mut app, "poacher", Vec2::new(8.0, -4.0));
            tick(&mut app);
            assert!(app.world().get::<Hostile>(poacher).is_none(), "hidden in the grass");
            let mut rose = false;
            for _ in 0..240 {
                tick(&mut app);
                if app.world().get::<Hostile>(poacher).is_some() {
                    rose = true;
                    break;
                }
            }
            assert!(rose, "rises within two seconds");
        }

        #[test]
        fn a_locust_closes_in_on_the_ship() {
            let mut app = test_app();
            let ship = {
                let world = app.world_mut();
                world.query_filtered::<&PlanePos, With<Player>>().single(world).expect("a ship").curr
            };
            let locust = spawn(&mut app, "locust", ship + Vec2::new(8.0, 4.0));
            tick(&mut app);
            let start = app.world().get::<PlanePos>(locust).unwrap().curr.distance(ship);
            for _ in 0..120 {
                tick(&mut app);
            }
            let now = app.world().get::<PlanePos>(locust).map(|pos| pos.curr.distance(ship));
            assert!(now.is_none_or(|now| now < start - 2.0), "closes in: {start} -> {now:?}");
        }

        #[test]
        fn lurking_locusts_hide_until_the_ship_nears_then_pour_out() {
            let mut app = test_app();
            let ship = {
                let world = app.world_mut();
                let mut query = world.query_filtered::<&PlanePos, With<Player>>();
                query.single(world).expect("a ship").curr
            };
            let far = spawn(&mut app, "lurker", Vec2::new(ship.x + 14.0, -4.0));
            for _ in 0..30 {
                tick(&mut app);
            }
            let locust = *app.world().get::<Locust>(far).unwrap();
            assert_eq!(locust.lurk, Lurk::Hiding, "far from the ship it stays down");
            assert!(!app.world().entity(far).contains::<Hostile>(), "out of reach in the grass");
            assert!(!app.world().entity(far).contains::<Stings>());

            let near = spawn(&mut app, "lurker", Vec2::new(ship.x + 3.0, -4.0));
            let low = app.world().get::<PlanePos>(near).unwrap().curr.y;
            for _ in 0..240 {
                tick(&mut app);
            }
            let world = app.world();
            let Some(locust) = world.get::<Locust>(near) else {
                return; // it already stung the ship
            };
            assert_eq!(locust.lurk, Lurk::Out, "the ship close by wakes it");
            assert!(world.entity(near).contains::<Hostile>() && world.entity(near).contains::<Stings>());
            assert!(world.get::<PlanePos>(near).unwrap().curr.y > low + 1.0, "it climbs out of the grass");
        }

        #[test]
        fn a_poacher_beam_burns_a_ship_in_its_line() {
            let mut app = test_app();
            let ship = {
                let world = app.world_mut();
                let mut query = world.query_filtered::<(Entity, &PlanePos), With<Player>>();
                let (entity, pos) = query.single(world).expect("a ship");
                (entity, pos.curr)
            };
            app.world_mut().entity_mut(ship.0).remove::<Invulnerable>();
            spawn(&mut app, "poacher", ship.1 + Vec2::new(8.0, -2.0));
            let mut burnt = 0;
            for _ in 0..360 {
                tick(&mut app);
                burnt += app.world_mut().resource_mut::<Messages<PlayerHit>>().drain().count();
            }
            assert!(burnt >= 1, "the beam hit the ship that held still");
        }
    }
}

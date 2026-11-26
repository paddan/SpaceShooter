//! The savanna's boss: a giant herd leader running at the head of an
//! endless stampede.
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
use crate::boss::{Boss, BossHealth};
use crate::combat::{Bullet, BulletAssets, Health, Hostile, Invulnerable, ScriptedDeath};
use crate::core::{Collider, Depth, GameSet, InPlane, PLAY_HALF_W, PlanePos};
use crate::enemies::{Enemy, EnemyBehaviour, FireDef, fire_pattern, spawn_enemy};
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
use crate::render::enemy_motion::{EnemyModel, EnemyRig, Part, gait_phase, glow_pulse, leg_swing};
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

/// Spawns the leader just off the right edge; it runs in over two seconds.
pub(crate) fn spawn_herd_leader(
    commands: &mut Commands,
    def: &HerdLeaderDef,
    terrain: &TerrainProfile,
    clock: &LevelClock,
    models: &ModelLibrary,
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
    if models.has(&def.model) {
        let model = spawn_model(commands, models, &def.model);
        commands
            .entity(model)
            .insert((Transform::default(), EnemyModel, ChildOf(root)));
    }
    commands.insert_resource(BossHealth { frac: 1.0 });
}

fn move_leader(
    time: Res<Time<Fixed>>,
    terrain: Res<TerrainProfile>,
    clock: Res<LevelClock>,
    mut leaders: Query<(&mut HerdLeader, &mut PlanePos)>,
) {
    let dt = time.delta_secs();
    for (mut leader, mut pos) in &mut leaders {
        if leader.dying.is_some() {
            // Sinks to its knees as it dies.
            let sunk = pos.curr - Vec2::Y * 0.5 * dt;
            pos.set(sunk);
            continue;
        }
        leader.t += dt;
        leader.roar = (leader.roar - dt).max(0.0);
        let home = leader_home_x(leader.t);
        let x = ENTRY_X + (home - ENTRY_X) * smoothstep(leader.t / ENTRY_SECS);
        let y = terrain.ground_y(clock.distance + x) + leader.def.radius;
        let ground_speed = (x - pos.curr.x) / dt.max(1e-6) + clock.speed;
        leader.gait = gait_phase(leader.gait, -ground_speed * dt / 2.5);
        pos.set(Vec2::new(x, y));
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
                    commands.entity(beast).insert((BossHerd, BossPart));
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
                        commands.entity(entity).insert((FlockLeader(flock), BossHerd, BossPart));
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
        vfx::spawn_explosion(&mut commands, &vfx, pos.curr, true);
        shake.trigger(vfx::BOSS_PHASE_SHAKE_SECS, vfx::MAX_SHAKE_AMPLITUDE);
        sound.write(SoundCue::HeavyImpact);
        // Leaderless, the whole herd flees.
        for (entity, mut enemy, mut behaviour, at) in &mut herd {
            scatter_member(&mut commands, entity, &mut enemy, &mut behaviour, at.curr, pos.curr);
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
                Part::Leg { side: Some(side), index } => Quat::from_rotation_z(leg_swing(leader.gait, index, side) * 0.7),
                Part::Neck => Quat::from_rotation_z(0.06 * (leader.gait * 2.0).sin() - 0.35 * roar),
                Part::Head => Quat::from_rotation_z(-0.5 * roar),
                Part::Tail => Quat::from_rotation_z(0.15 * (TAU * 0.7 * t).sin()),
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
        app.add_systems(
            FixedUpdate,
            (
                move_leader
                    .run_if(resource_exists::<TerrainProfile>)
                    .run_if(resource_exists::<LevelClock>)
                    .in_set(GameSet::Movement),
                (fire_leader, call_herd).in_set(GameSet::Spawn),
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
    use crate::combat::{Bullet, Faction, Health, Invulnerable};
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
}

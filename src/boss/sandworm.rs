//! The desert's mechanical sandworm encounter.

use std::collections::VecDeque;
use std::f32::consts::TAU;

use bevy::prelude::*;
use serde::Deserialize;

use crate::audio::SoundCue;
use crate::combat::{
    Bullet, BulletAssets, Faction, Health, Hostile, Invulnerable, ScriptedDeath, ShotBlocker,
};
use crate::core::{Collider, Depth, GameSet, InPlane, PlanePos};
use crate::enemies::{FireDef, fire_pattern};
use crate::level::{campaign::LevelComplete, terrain::TerrainProfile, timeline::LevelClock};
use crate::mechanics::{
    lives::Lives,
    score::{Score, add_score},
};
use crate::player::Player;
use crate::render::{
    dirt::Burrows,
    vfx::{self, ScreenShake, VfxAssets},
};

const CYCLE_SECS: f32 = 12.0;
const RISE_SECS: f32 = 2.0;
const DIVE_START: f32 = 9.5;
const INVULNERABLE_SECS: f32 = 1.5;
const DEATH_SECS: f32 = 3.0;
const HEAD_RADIUS: f32 = 1.15;
const ARMOR_RADIUS: f32 = 0.68;
const WORM_DEPTH: f32 = 0.08;
/// The ground opens when the head is this close below it.
const BREACH_WARNING: f32 = 1.6;

#[derive(Deserialize, Clone, Debug)]
pub struct BossDef {
    pub hp: i32,
    pub segments: u32,
    pub spacing: f32,
    pub phases: Vec<PhaseDef>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct PhaseDef {
    /// Inclusive health fraction at which this phase begins.
    pub hp_below: f32,
    pub patterns: Vec<FireDef>,
    /// Relative movement speed through the figure eight.
    pub speed: f32,
}

/// The boss meter: health fraction and the name shown above it.
#[derive(Resource, Debug)]
pub struct BossHealth {
    pub frac: f32,
    pub name: std::borrow::Cow<'static, str>,
}

/// Roots removed when the level rewinds to a checkpoint.
#[derive(Component)]
pub(crate) struct BossPart;

#[derive(Component)]
pub struct Sandworm {
    pub phase: usize,
    /// Newest position first.
    pub history: VecDeque<Vec2>,
    pub t: f32,
    def: BossDef,
    phase_elapsed: f32,
    fire: Vec<FireClock>,
    motion_speed: f32,
    above_ground: bool,
    dying: Option<f32>,
}

impl Sandworm {
    /// Screen x where its body passes through the ground, or is about to.
    pub(crate) fn breach(&self, ground: impl Fn(f32) -> f32) -> Option<f32> {
        if self.dying.is_some() {
            return None;
        }
        let head = self.history.front()?;
        if head.y <= ground(head.x) && head.y > ground(head.x) - BREACH_WARNING {
            return Some(head.x);
        }
        let above = |p: &Vec2| p.y > ground(p.x);
        self.history.iter().zip(self.history.iter().skip(1)).find(|(a, b)| above(a) != above(b)).map(|(a, _)| a.x)
    }
}

/// When a boss's fire pattern is next due, and how often it has fired.
#[derive(Clone, Default)]
pub(crate) struct FireClock {
    pub(crate) next: f32,
    pub(crate) shots: u32,
}

#[derive(Component)]
struct Segment {
    index: u32,
    armor: Option<Entity>,
}

#[derive(Component)]
struct FallingArmor {
    velocity: Vec2,
    spin: f32,
    remaining: f32,
}

pub fn phase_for(hp_frac: f32, phases: &[PhaseDef]) -> usize {
    phases
        .iter()
        .rposition(|p| hp_frac <= p.hp_below)
        .unwrap_or(0)
}

/// Samples by distance travelled, so segments stay spaced as the head slows.
pub fn trail_sample(history: &VecDeque<Vec2>, spacing: f32, index: u32) -> Vec2 {
    let mut path = history.iter().copied();
    let Some(mut prev) = path.next() else {
        return Vec2::ZERO;
    };
    let mut remaining = spacing * index as f32;
    for point in path {
        let length = prev.distance(point);
        if remaining <= length && length > 0.0 {
            return prev.lerp(point, remaining / length);
        }
        remaining -= length;
        prev = point;
    }
    prev
}

fn ground(terrain: &TerrainProfile, clock: &LevelClock, x: f32) -> f32 {
    terrain.ground_y(clock.distance + x)
}

fn path_position(t: f32, speed: f32, terrain: &TerrainProfile, clock: &LevelClock) -> Vec2 {
    let cycle = t.rem_euclid(CYCLE_SECS);
    let u = ((cycle - RISE_SECS) / (DIVE_START - RISE_SECS)).clamp(0.0, 1.0);
    // Traverse the centre faster in later phases and still return to the
    // breach point on the same 12-second cycle.
    let extra_speed = (speed - 1.0).clamp(0.0, 0.8);
    let angle = TAU * u + extra_speed * (2.0 * TAU * u).sin() * 0.5;
    let x = 8.0 + 6.0 * angle.cos();
    let airborne_y = 3.5 * (2.0 * angle).sin();
    let emergence = (cycle / RISE_SECS).min((DIVE_START + RISE_SECS - cycle) / RISE_SECS);
    let rise = emergence.clamp(0.0, 1.0);
    let blend = rise * rise * (3.0 - 2.0 * rise);
    let buried_y = ground(terrain, clock, x) - 2.2;
    Vec2::new(x, buried_y + (airborne_y - buried_y) * blend)
}

fn facing(direction: Vec2) -> Quat {
    Quat::from_rotation_z((-direction).to_angle())
}

pub(crate) fn spawn_sandworm(
    commands: &mut Commands,
    def: &BossDef,
    terrain: &TerrainProfile,
    clock: &LevelClock,
) {
    let start = path_position(0.0, 1.0, terrain, clock);
    let spacing = def.spacing.max(0.1);
    let history = (0..=def.segments)
        .map(|i| start - Vec2::Y * spacing * i as f32)
        .collect();
    let head = commands
        .spawn((
            BossPart,
            super::Boss,
            Sandworm {
                phase: 0,
                history,
                t: 0.0,
                def: def.clone(),
                phase_elapsed: 0.0,
                fire: vec![
                    FireClock::default();
                    def.phases.first().map_or(0, |p| p.patterns.len())
                ],
                motion_speed: 1.0,
                above_ground: false,
                dying: None,
            },
            Health {
                hp: def.hp,
                max: def.hp,
            },
            Hostile,
            ScriptedDeath,
            Collider {
                radius: HEAD_RADIUS,
            },
            PlanePos::new(start),
            Depth(WORM_DEPTH),
            Burrows::new(HEAD_RADIUS),
            Transform::from_translation(start.extend(WORM_DEPTH)).with_rotation(facing(Vec2::Y)),
            Visibility::default(),
        ))
        .id();
    use crate::veyra::frontier::Shape;
    let model = commands.spawn((Shape::Maw, Visibility::Inherited)).id();
    commands
        .entity(model)
        .insert((Transform::default(), ChildOf(head)));

    for index in 1..=def.segments {
        let pos = start - Vec2::Y * spacing * index as f32;
        let segment = commands.spawn(Shape::Scale).id();
        let armor = commands.spawn((Shape::Plate, Visibility::Inherited)).id();
        commands
            .entity(armor)
            .insert((armor_mount(), ChildOf(segment)));
        commands.entity(segment).insert((
            BossPart,
            Segment {
                index,
                armor: Some(armor),
            },
            ShotBlocker,
            Collider {
                radius: ARMOR_RADIUS,
            },
            PlanePos::new(pos),
            Depth(WORM_DEPTH),
            Burrows::following(HEAD_RADIUS),
            Transform::from_translation(pos.extend(WORM_DEPTH)).with_rotation(facing(Vec2::Y)),
            Visibility::default(),
        ));
    }

    commands.insert_resource(BossHealth { frac: 1.0, name: "THE SUN EATER".into() });
}

fn armor_mount() -> Transform {
    Transform::from_xyz(0.0, 0.2, 0.64)
        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
        .with_scale(Vec3::splat(1.2))
}

fn move_worm(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    terrain: Res<TerrainProfile>,
    clock: Res<LevelClock>,
    mut heads: Query<(Entity, &mut Sandworm, &mut PlanePos, &mut Transform), Without<Segment>>,
    mut segments: Query<
        (
            Entity,
            &Segment,
            &mut PlanePos,
            &mut Transform,
            Has<InPlane>,
        ),
        Without<Sandworm>,
    >,
    mut sound: MessageWriter<SoundCue>,
) {
    let Ok((head, mut worm, mut head_pos, mut head_transform)) = heads.single_mut() else {
        return;
    };
    if worm.dying.is_some() {
        head_pos.prev = head_pos.curr;
        for (_, _, mut pos, _, _) in &mut segments {
            pos.prev = pos.curr;
        }
        return;
    }

    let dt = time.delta_secs();
    worm.t += dt;
    let speed = worm.def.phases.get(worm.phase).map_or(1.0, |p| p.speed);
    worm.motion_speed += (speed - worm.motion_speed).clamp(-dt, dt);
    let new_pos = path_position(worm.t, worm.motion_speed, &terrain, &clock);
    let spacing = worm.def.spacing.max(0.1);
    let trail_length = spacing * (worm.def.segments as f32 + 1.0);

    let direction = new_pos - head_pos.curr;
    if direction.length_squared() > 1e-7 {
        head_transform.rotation = facing(direction);
    }
    head_pos.set(new_pos);
    worm.history.push_front(new_pos);
    let mut length = 0.0;
    let mut older = new_pos;
    let tail = worm.history.iter().skip(1).position(|&point| {
        length += older.distance(point);
        older = point;
        length >= trail_length
    });
    if let Some(tail) = tail {
        worm.history.truncate(tail + 2);
    }

    let ground_y = ground(&terrain, &clock, new_pos.x);
    let above_ground = new_pos.y > ground_y + HEAD_RADIUS * 0.5;
    if above_ground != worm.above_ground {
        if above_ground {
            commands.entity(head).insert(InPlane);
            sound.write(SoundCue::BossEmerge);
        } else {
            commands.entity(head).remove::<InPlane>();
        }
        worm.above_ground = above_ground;
    }

    for (entity, segment, mut pos, mut transform, in_plane) in &mut segments {
        let sample = trail_sample(&worm.history, spacing, segment.index);
        let preceding = trail_sample(&worm.history, spacing, segment.index - 1);
        pos.set(sample);
        if preceding.distance_squared(sample) > 1e-7 {
            transform.rotation = facing(preceding - sample);
        }
        let blocks = segment.armor.is_some()
            && above_ground
            && sample.y > ground(&terrain, &clock, sample.x) + ARMOR_RADIUS * 0.5;
        if blocks && !in_plane {
            commands.entity(entity).insert(InPlane);
        } else if !blocks && in_plane {
            commands.entity(entity).remove::<InPlane>();
        }
    }
}

fn fire_worm(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    assets: Res<BulletAssets>,
    mut heads: Query<(&mut Sandworm, &PlanePos, Has<InPlane>, Has<Invulnerable>)>,
    player: Query<&PlanePos, With<Player>>,
) {
    let Ok((mut worm, pos, in_plane, invulnerable)) = heads.single_mut() else {
        return;
    };
    if !in_plane || invulnerable || worm.dying.is_some() {
        return;
    }

    let worm = &mut *worm;
    let Some(phase) = worm.def.phases.get(worm.phase) else {
        return;
    };
    let target = player.single().map_or(pos.curr - Vec2::X, |p| p.curr);
    worm.phase_elapsed += time.delta_secs();
    for (fire, clock) in phase.patterns.iter().zip(&mut worm.fire) {
        let due = clock.next.max(fire.start_delay);
        if worm.phase_elapsed + 1e-4 >= due && fire.interval > 0.0 {
            fire_pattern(&mut commands, &assets, fire, pos.curr, target, clock.shots);
            clock.shots += 1;
            clock.next = due + fire.interval;
        }
    }
}

pub(crate) fn clear_enemy_bullets(commands: &mut Commands, bullets: &Query<(Entity, &Bullet)>) {
    for (entity, bullet) in bullets {
        if bullet.faction == Faction::Enemy {
            commands.entity(entity).despawn();
        }
    }
}

fn resolve_worm(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    hud: Option<ResMut<BossHealth>>,
    mut heads: Query<(Entity, &mut Sandworm, &Health, &PlanePos)>,
    mut segments: Query<(Entity, &mut Segment, &PlanePos, &Transform)>,
    bullets: Query<(Entity, &Bullet)>,
    vfx: Res<VfxAssets>,
    mut shake: ResMut<ScreenShake>,
    mut score: ResMut<Score>,
    lives: Res<Lives>,
    mut done: MessageWriter<LevelComplete>,
    mut sound: MessageWriter<SoundCue>,
) {
    let Ok((head, mut worm, health, pos)) = heads.single_mut() else {
        return;
    };
    let frac = (health.hp as f32 / health.max.max(1) as f32).clamp(0.0, 1.0);
    if let Some(mut hud) = hud
        && hud.frac != frac
    {
        hud.frac = frac;
    }

    if let Some(elapsed) = worm.dying.as_mut() {
        *elapsed += time.delta_secs();
        let duration = *elapsed;
        let count = worm.def.segments as f32;
        for (entity, segment, pos, _) in &segments {
            let order = worm.def.segments - segment.index;
            if duration >= (order as f32 + 1.0) / (count + 1.0) * DEATH_SECS {
                vfx::spawn_explosion(&mut commands, &vfx, pos.curr, order.is_multiple_of(3));
                sound.write(if order.is_multiple_of(3) {
                    SoundCue::HeavyImpact
                } else {
                    SoundCue::Explosion
                });
                commands.entity(entity).despawn();
            }
        }
        if duration + 1e-4 >= DEATH_SECS && lives.0 > 0 {
            vfx::spawn_explosion(&mut commands, &vfx, pos.curr, true);
            sound.write(SoundCue::HeavyImpact);
            commands.entity(head).despawn();
            commands.remove_resource::<BossHealth>();
            add_score(&mut score, 10_000);
            done.write(LevelComplete);
        }
        return;
    }

    if health.hp <= 0 {
        worm.dying = Some(0.0);
        commands.entity(head).remove::<InPlane>();
        for (entity, _, _, _) in &segments {
            commands.entity(entity).remove::<InPlane>();
        }
        clear_enemy_bullets(&mut commands, &bullets);
        vfx::spawn_blood(&mut commands, &vfx, pos.curr, true);
        vfx::spawn_explosion(&mut commands, &vfx, pos.curr, true);
        sound.write(SoundCue::HeavyImpact);
        return;
    }

    let phase = phase_for(frac, &worm.def.phases);
    if phase <= worm.phase {
        return;
    }
    worm.phase = phase;
    worm.phase_elapsed = 0.0;
    worm.fire = vec![FireClock::default(); worm.def.phases[phase].patterns.len()];
    commands.entity(head).insert(Invulnerable {
        secs: INVULNERABLE_SECS,
    });
    clear_enemy_bullets(&mut commands, &bullets);
    shake.trigger(vfx::BOSS_PHASE_SHAKE_SECS, vfx::MAX_SHAKE_AMPLITUDE);
    sound.write(SoundCue::BossPhase);

    for (entity, mut segment, pos, transform) in &mut segments {
        if phase == 1 && segment.index % 2 != 0 {
            continue;
        }
        let Some(armor) = segment.armor.take() else {
            continue;
        };
        commands.entity(entity).remove::<InPlane>();
        let segment_pose = Transform::from_translation(pos.curr.extend(WORM_DEPTH))
            .with_rotation(transform.rotation);
        let sign = if segment.index % 2 == 0 { 1.0 } else { -1.0 };
        commands.entity(armor).remove::<ChildOf>().insert((
            BossPart,
            segment_pose.mul_transform(armor_mount()),
            FallingArmor {
                velocity: Vec2::new(sign * 2.5, 3.5),
                spin: sign * 4.5,
                remaining: 1.8,
            },
        ));
    }
}

fn move_armor(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    mut plates: Query<(Entity, &mut FallingArmor, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut plate, mut transform) in &mut plates {
        plate.remaining -= dt;
        if plate.remaining <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        plate.velocity.y -= 11.0 * dt;
        transform.translation += plate.velocity.extend(0.0) * dt;
        transform.rotate_z(plate.spin * dt);
    }
}

pub struct BossPlugin;

impl Plugin for BossPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(super::herd_leader::HerdLeaderPlugin);
        app.add_message::<LevelComplete>().add_systems(
            FixedUpdate,
            (
                move_worm
                    .run_if(resource_exists::<TerrainProfile>)
                    .run_if(resource_exists::<LevelClock>)
                    .in_set(GameSet::Movement),
                fire_worm.in_set(GameSet::Spawn),
                (resolve_worm, move_armor)
                    .chain()
                    .before(crate::combat::collision::despawn_offscreen_bullets)
                    .in_set(GameSet::Cleanup),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;
    use bevy::state::app::StatesPlugin;
    use leafwing_input_manager::prelude::ActionState;

    use crate::combat::{BulletSpawn, Damaged, PlayerHit, spawn_bullet};
    use crate::input::Action;
    use crate::level::{LevelPlugin, timeline::restart_from_section};
    use crate::mechanics::graze::GrazeMeter;

    const STEP: f32 = 1.0 / 120.0;

    fn encounter() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin, LevelPlugin));
        app.update();
        app.update();
        restart_from_section(app.world_mut(), 4);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        tick(&mut app, 1);
        let head = app
            .world_mut()
            .query_filtered::<Entity, With<Sandworm>>()
            .single(app.world())
            .unwrap();
        (app, head)
    }

    fn tick(app: &mut App, count: usize) {
        for _ in 0..count {
            let world = app.world_mut();
            world
                .resource_mut::<Time<Fixed>>()
                .advance_by(std::time::Duration::from_secs_f32(STEP));
            world.run_schedule(FixedUpdate);
        }
    }

    fn player_shot(app: &mut App, pos: Vec2) -> Entity {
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

    #[test]
    fn trail_sample_spacing() {
        let history = (0..50)
            .map(|i| Vec2::new(10.0 - i as f32 * 0.1, 0.0))
            .collect();
        assert!(trail_sample(&history, 1.2, 3).distance(Vec2::new(6.4, 0.0)) < 1e-5);

        let bend = VecDeque::from([Vec2::X, Vec2::ZERO, Vec2::Y]);
        assert_eq!(trail_sample(&bend, 0.75, 2), Vec2::Y * 0.5);
    }

    #[test]
    fn phase_thresholds() {
        let (app, head) = encounter();
        let phases = &app.world().get::<Sandworm>(head).unwrap().def.phases;
        assert_eq!(
            [1.0, 0.6601, 0.66, 0.5, 0.33, 0.01].map(|hp| phase_for(hp, phases)),
            [0, 0, 1, 1, 2, 2]
        );
    }

    #[test]
    fn phase_change_grants_invuln_and_clears_bullets() {
        let (mut app, head) = encounter();
        tick(&mut app, 250);
        let pos = app.world().get::<PlanePos>(head).unwrap().curr;
        let hurt = {
            let mut health = app.world_mut().get_mut::<Health>(head).unwrap();
            health.hp = health.max * 66 / 100;
            health.hp
        };
        let enemy_shot = app
            .world_mut()
            .spawn(Bullet {
                faction: Faction::Enemy,
                vel: Vec2::ZERO,
                damage: 1,
            })
            .id();
        let player_shot_away = player_shot(&mut app, Vec2::ZERO);
        tick(&mut app, 1);
        assert_eq!(app.world().get::<Sandworm>(head).unwrap().phase, 1);
        assert_eq!(
            app.world().get::<Invulnerable>(head).unwrap().secs,
            INVULNERABLE_SECS
        );
        assert_eq!(app.world().resource::<BossHealth>().frac, 0.66);
        assert!(app.world().resource::<ScreenShake>().remaining > 0.0);
        assert!(app.world().get_entity(enemy_shot).is_err());
        assert!(app.world().get_entity(player_shot_away).is_ok());
        let plates = app
            .world_mut()
            .query::<&FallingArmor>()
            .iter(app.world())
            .count();
        assert_eq!(plates, 6);

        let shot = player_shot(&mut app, pos);
        tick(&mut app, 1);
        assert!(app.world().get_entity(shot).is_err());
        assert_eq!(app.world().get::<Health>(head).unwrap().hp, hurt);
    }

    #[test]
    fn only_head_takes_damage() {
        let (mut app, head) = encounter();
        let full = app.world().get::<Health>(head).unwrap().max;
        tick(&mut app, 420);
        let head_pos = app.world().get::<PlanePos>(head).unwrap().curr;
        let segment = app
            .world_mut()
            .query_filtered::<&PlanePos, (With<Segment>, With<InPlane>)>()
            .iter(app.world())
            .find(|p| p.curr.distance(head_pos) > 2.0)
            .unwrap()
            .curr;
        let blocked = player_shot(&mut app, segment);
        tick(&mut app, 1);
        assert!(app.world().get_entity(blocked).is_err());
        assert_eq!(app.world().get::<Health>(head).unwrap().hp, full);
        assert!(app.world().resource::<Messages<Damaged>>().is_empty());

        player_shot(&mut app, head_pos);
        tick(&mut app, 1);
        assert_eq!(app.world().get::<Health>(head).unwrap().hp, full - 1);
        assert_eq!(app.world().resource::<Messages<Damaged>>().len(), 1);
    }

    #[test]
    fn the_breach_is_where_the_body_crosses_the_ground() {
        let (mut app, head) = encounter();
        let (mut open, mut shut) = (0, 0);
        for _ in 0..1500 {
            tick(&mut app, 1);
            let worm = app.world().get::<Sandworm>(head).unwrap();
            let terrain = app.world().resource::<TerrainProfile>();
            let clock = app.world().resource::<LevelClock>();
            let breach = worm.breach(|x| ground(terrain, clock, x));
            let up = app.world().get::<InPlane>(head).is_some();
            match breach {
                Some(x) => {
                    assert!((x - 14.).abs() < 1.5, "at {x}");
                    open += 1;
                }
                None => shut += 1,
            }
            // Nothing sticks out of closed ground when the head comes up.
            if up && !worm.above_ground {
                assert!(breach.is_some());
            }
        }
        assert!(open > 300 && shut > 60, "{open} open, {shut} shut");
    }

    #[test]
    fn submerged_boss_leaves_the_plane_and_emerges_again() {
        let (mut app, head) = encounter();
        assert!(app.world().get::<InPlane>(head).is_none());
        tick(&mut app, 270);
        assert!(app.world().get::<InPlane>(head).is_some());
        tick(&mut app, 1100);
        assert!(app.world().get::<InPlane>(head).is_none());
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, (With<Segment>, With<InPlane>)>()
                .iter(app.world())
                .count(),
            0
        );
        tick(&mut app, 220);
        assert!(app.world().get::<InPlane>(head).is_some());
    }

    #[test]
    fn boss_death_completes_level() {
        let (mut app, head) = encounter();
        tick(&mut app, 250);
        let pos = app.world().get::<PlanePos>(head).unwrap().curr;
        app.world_mut().get_mut::<Health>(head).unwrap().hp = 1;
        player_shot(&mut app, pos);
        tick(&mut app, 1);
        assert_eq!(app.world().get::<Health>(head).unwrap().hp, 0);
        assert_eq!(app.world().resource::<BossHealth>().frac, 0.0);
        assert!(app.world().get::<InPlane>(head).is_none());

        tick(&mut app, 359);
        assert!(app.world().get_entity(head).is_ok());
        tick(&mut app, 1);
        app.update();
        app.world_mut().run_schedule(StateTransition);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing,
            "the desert flies on into the savanna"
        );
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Savanna");
        assert!(app.world().get_entity(head).is_err());
        assert!(!app.world().contains_resource::<BossHealth>());
        assert!(app.world().resource::<Score>().points >= 10_000);
    }

    #[test]
    fn opening_sickles_hit_a_stationary_pilot_across_the_arena() {
        let (mut app, head) = encounter();
        let player = app.world_mut().query_filtered::<Entity, With<Player>>()
            .single(app.world()).unwrap();
        app.world_mut().get_mut::<PlanePos>(player).unwrap().set(Vec2::new(-14., 1.));
        for _ in 0..540 {
            tick(&mut app, 1);
            if !app.world().resource::<Messages<PlayerHit>>().is_empty() {
                assert_eq!(app.world().get::<Sandworm>(head).unwrap().phase, 0);
                return;
            }
        }
        panic!("the opening salvo never reached the pilot");
    }

    #[test]
    fn phase_two_wall_can_be_reflected_with_parry() {
        for parry in [false, true] {
            let (mut app, head) = encounter();
            let fire = app.world().get::<Sandworm>(head).unwrap().def.phases[1].patterns[0].clone();
            let player = app
                .world_mut()
                .query_filtered::<Entity, With<Player>>()
                .single(app.world())
                .unwrap();
            let pos = app.world().get::<PlanePos>(player).unwrap().curr;
            let origin = pos + Vec2::new(2.5, 0.7);
            let wall: Vec<BulletSpawn> =
                crate::combat::patterns::emit(&fire.pattern, origin, pos, 0);
            let assets = app.world().resource::<BulletAssets>().clone();
            let row = wall
                .iter()
                .find(|shot| (shot.pos.y - pos.y).abs() < 1e-5)
                .unwrap();
            let mut commands = app.world_mut().commands();
            let bullet = spawn_bullet(&mut commands, row, &assets);
            app.world_mut().flush();

            if parry {
                app.world_mut().resource_mut::<GrazeMeter>().value = 100.0;
                app.world_mut()
                    .get_mut::<ActionState<Action>>(player)
                    .unwrap()
                    .press(&Action::Parry);
            }
            tick(&mut app, 1);
            if parry {
                assert_eq!(
                    app.world().get::<Bullet>(bullet).unwrap().faction,
                    Faction::Player
                );
            }
            tick(&mut app, 72);
            assert_eq!(
                !app.world().resource::<Messages<PlayerHit>>().is_empty(),
                !parry
            );
        }
    }

    #[test]
    fn boss_checkpoint_respawns_encounter_and_removes_debris() {
        let (mut app, original) = encounter();
        let mut health = app.world_mut().get_mut::<Health>(original).unwrap();
        health.hp = health.max * 33 / 100;
        tick(&mut app, 1);
        assert_eq!(
            app.world_mut()
                .query::<&FallingArmor>()
                .iter(app.world())
                .count(),
            12
        );

        restart_from_section(app.world_mut(), 4);
        assert!(app.world().get_entity(original).is_err());
        assert_eq!(
            app.world_mut()
                .query::<&BossPart>()
                .iter(app.world())
                .count(),
            0
        );

        tick(&mut app, 2);
        assert_eq!(app.world().resource::<BossHealth>().frac, 1.0);
        assert_eq!(
            app.world_mut()
                .query::<&Sandworm>()
                .iter(app.world())
                .count(),
            1
        );
        assert_eq!(
            app.world_mut()
                .query::<&Segment>()
                .iter(app.world())
                .count(),
            12
        );
    }
}

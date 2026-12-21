//! Rescuable wingmen.
//!
//! Rescued pilots hunt enemies and collect weapon drops independently.
//! Each has a local parry pulse and shares the squad's weapon upgrades.

use crate::ai::pilot::{clearance, lane};
use crate::mechanics::powerups::{Powerup, PowerupKind};
use bevy::prelude::*;
use bevy::time::Fixed;
use leafwing_input_manager::prelude::ActionState;
use serde::Deserialize;

use crate::combat::weapons::{BULLET_DAMAGE, BULLET_RADIUS, BULLET_SPEED};
use crate::combat::{
    Bullet, BulletAssets, BulletKind, BulletSpawn, EnemyKilled, Faction, Health, Homing, Hostile,
    spawn_player_shot,
};
use crate::combat::hits::ShotLook;
use crate::render::projectiles::ShotStyle;
use crate::core::{Collider, Depth, GameSet, InPlane, PLAY_HALF_H, PlanePos, geom};
use crate::input::Action;
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::mechanics::parry::{ParryFired, nearest_hostile, reflect_bullets_in_radius};
use crate::mechanics::score::{Score, add_score};
use crate::player::Player;

/// The ability a rescued wingman brings.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WingmanKind {
    /// Fires a three-way spread.
    Spread,
    /// Fires homing missiles.
    Missile,
}

const SLOTS: u8 = 2;
pub const WINGMAN_MODEL_SCALE: f32 = 0.55;

/// Hit points of a wingman.
pub const WINGMAN_HP: i32 = 3;
/// Collision radius of a wingman.
pub const WINGMAN_RADIUS: f32 = 0.4;
const FLIGHT_SPEED: f32 = 11.;
const PARRY_RECHARGE: f32 = 3.;
/// Minimum clearance kept from ground and ceiling.
pub const TERRAIN_MARGIN: f32 = 0.6;
/// Seconds between spread volleys.
pub const SPREAD_INTERVAL: f32 = 0.3;
/// Seconds between homing missiles.
pub const MISSILE_INTERVAL: f32 = 1.0;
/// Damage of one homing missile.
pub const MISSILE_DAMAGE: i32 = 3;
/// Speed of a homing missile.
pub const MISSILE_SPEED: f32 = 18.0;
/// Default turn rate of a homing missile, in radians per second.
pub const MISSILE_TURN_RATE: f32 = 4.0;
/// Score awarded for a captive when both wingman slots are full.
pub const WINGMAN_FULL_SCORE: u32 = 5000;
/// Radius of a wingman's parry pulse.
pub const WINGMAN_PULSE_RADIUS: f32 = 2.0;

/// An independent rescued pilot.
#[derive(Component, Debug, Clone, Copy)]
pub struct Wingman {
    /// Ability carried by the rescued pilot.
    pub kind: WingmanKind,
    /// Patrol slot, upper or lower.
    pub slot: u8,
    /// Seconds until the next shot.
    pub fire_timer: f32,
    pub parry_timer: f32,
}

/// Sent when a captive is rescued into a free wingman slot.
#[derive(Message, Debug, Clone, Copy)]
pub struct WingmanRescued {
    pub kind: WingmanKind,
}

/// Sent when a wingman's health reaches zero.
#[derive(Message, Debug, Clone, Copy)]
pub struct WingmanLost {
    pub kind: WingmanKind,
    pub pos: Vec2,
}

/// Spawns a wingman of `kind` in `slot` at `at` with all gameplay components.
pub fn spawn_wingman(commands: &mut Commands, kind: WingmanKind, slot: u8, at: Vec2) -> Entity {
    commands
        .spawn((
            Wingman {
                kind,
                slot,
                fire_timer: 0.0,
                parry_timer: 0.0,
            },
            Health {
                hp: WINGMAN_HP,
                max: WINGMAN_HP,
            },
            Collider {
                radius: WINGMAN_RADIUS,
            },
            InPlane,
            Depth(0.0),
            PlanePos::new(at),
            crate::render::ground_dust::KicksUpDust::new(
                crate::render::ground_dust::DustMode::Hover,
            ),
            Transform::from_xyz(at.x, at.y, 0.0),
        ))
        .id()
}

/// Patrol separate lanes and intercept drifting upgrades before they pass.
fn fly_wingmen(
    time: Res<Time<Fixed>>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    enemies: Query<&PlanePos, (With<Hostile>, With<InPlane>, Without<Wingman>)>,
    items: Query<(&Powerup, &PlanePos), Without<Wingman>>,
    bullets: Query<(&Bullet, &PlanePos, &Collider), Without<Wingman>>,
    mut wingmen: Query<(&Wingman, &mut PlanePos)>,
) {
    let dt = time.delta_secs();
    let scroll = clock.as_ref().map_or(0., |clock| clock.speed);
    let distance = clock.as_ref().map_or(0., |clock| clock.distance);
    let safe_y = |x: f32, y: f32| {
        let (floor, roof, island) = terrain
            .as_ref()
            .map_or((-PLAY_HALF_H, None, None), |t| t.band(distance + x));
        let limit = PLAY_HALF_H - TERRAIN_MARGIN;
        lane((x, floor, roof, island), y, TERRAIN_MARGIN).clamp(-limit, limit)
    };
    // Assign each drop to the closer pilot before either ship moves.
    let mut positions = [None; SLOTS as usize];
    for (wingman, pos) in &wingmen {
        positions[wingman.slot as usize] = Some(pos.curr);
    }
    for (wingman, mut pos) in &mut wingmen {
        let here = pos.curr;
        let mut goal = if wingman.slot == 0 {
            Vec2::new(-8., 3.)
        } else {
            Vec2::new(-12., -3.)
        };
        let rank = |p: Vec2| p.distance(here) + (p.y - goal.y).abs();
        if let Some(enemy) = enemies
            .iter()
            .filter(|p| p.curr.x > here.x)
            .min_by(|a, b| rank(a.curr).total_cmp(&rank(b.curr)))
        {
            goal.y = enemy.curr.y;
        }
        let intercept = |at: Vec2| {
            let time = (at - here).length() / FLIGHT_SPEED;
            Vec2::new(at.x - scroll * time, at.y)
        };
        if let Some(drop) = items
            .iter()
            .filter(|(item, _)| item.0 == PowerupKind::Weapon)
            .filter(|(_, p)| {
                let other = 1 - wingman.slot as usize;
                positions[other].is_none_or(|ally| {
                    let ours = here.distance_squared(p.curr);
                    let theirs = ally.distance_squared(p.curr);
                    ours < theirs || (ours == theirs && wingman.slot == 0)
                })
            })
            .map(|(_, p)| intercept(p.curr))
            .filter(|p| p.x >= -15.5 && p.x <= 15.5)
            .min_by(|a, b| {
                a.distance_squared(here)
                    .total_cmp(&b.distance_squared(here))
            })
        {
            goal = drop;
        }
        // Dodge oncoming shots while the pulse recharges.
        if wingman.parry_timer > 0. {
            for (bullet, p, collider) in &bullets {
                let d = p.curr - here;
                if bullet.faction == Faction::Enemy
                    && clearance(d.x, d.y, bullet.vel.x, bullet.vel.y, 0.3)
                        < WINGMAN_RADIUS + collider.radius + 0.2
                {
                    let side = if d.y > 0. { -1. } else { 1. };
                    let dodge = safe_y(here.x, here.y + side * 2.);
                    goal = Vec2::new(
                        here.x,
                        if (dodge - here.y).abs() > 0.8 {
                            dodge
                        } else {
                            here.y - side * 2.
                        },
                    );
                    break;
                }
            }
        }
        let mut next = here + (goal - here).clamp_length_max(FLIGHT_SPEED * dt);
        next.x = next.x.clamp(-15.5, 15.5);
        next.y = safe_y(next.x, next.y);
        pos.set(next);
    }
}

/// Fire independently at targets ahead, or join the player's volley.
/// Spread wingmen fire their ship's shots at this scale.
const WINGMAN_SHOT_SCALE: f32 = 0.7;

fn wingman_fire(
    time: Res<Time<Fixed>>,
    assets: Res<BulletAssets>,
    mut commands: Commands,
    players: Query<&ActionState<Action>, With<Player>>,
    triggers: Res<crate::input::TriggerState>,
    enemies: Query<&PlanePos, (With<Hostile>, With<InPlane>)>,
    weapon: Res<crate::combat::weapons::WeaponLevel>,
    ship: Option<Res<crate::fleet::Ship>>,
    mut wingmen: Query<(&mut Wingman, &PlanePos)>,
) {
    // Spread wingmen fly smaller copies of the ship and fire its look.
    let style = ShotStyle::for_ship(ship.as_deref().copied().unwrap_or_default());
    let player_firing = triggers.fire_held || players.iter().any(|a| a.pressed(&Action::Fire));
    let rate = 1. + 0.1 * (weapon.clamped_level() - 1) as f32;
    let dt = time.delta_secs();
    for (mut wingman, pos) in &mut wingmen {
        if !player_firing && !enemies.iter().any(|p| p.curr.x > pos.curr.x) {
            wingman.fire_timer = 0.;
            continue;
        }
        wingman.fire_timer -= dt;
        if wingman.fire_timer > 0.0 {
            continue;
        }

        let origin = pos.curr + Vec2::new(0.5, 0.0);
        match wingman.kind {
            WingmanKind::Spread => {
                wingman.fire_timer = SPREAD_INTERVAL / rate;
                for deg in [0.0_f32, 10.0, -10.0] {
                    let angle = deg.to_radians();
                    let shot = spawn_player_shot(
                        &mut commands,
                        &BulletSpawn {
                            pos: origin,
                            vel: Vec2::from_angle(angle) * BULLET_SPEED,
                            radius: BULLET_RADIUS * WINGMAN_SHOT_SCALE,
                            damage: BULLET_DAMAGE,
                            faction: Faction::Player,
                            kind: BulletKind::Player,
                        },
                        &assets,
                        style,
                    );
                    commands.entity(shot).insert(ShotLook(style));
                }
            }
            WingmanKind::Missile => {
                wingman.fire_timer = MISSILE_INTERVAL / rate;
                let entity = spawn_player_shot(
                    &mut commands,
                    &BulletSpawn {
                        pos: origin,
                        vel: Vec2::X * MISSILE_SPEED,
                        radius: BULLET_RADIUS * 1.5,
                        damage: MISSILE_DAMAGE,
                        faction: Faction::Player,
                        kind: BulletKind::Player,
                    },
                    &assets,
                    ShotStyle::Seeker,
                );
                commands.entity(entity).insert((
                    Homing {
                        turn_rate: MISSILE_TURN_RATE,
                    },
                    ShotLook(ShotStyle::Seeker),
                ));
            }
        }
    }
}

/// Enemy bullets damage wingmen and send [`WingmanLost`] at zero health.
///
/// Health is set to zero immediately, so several bullets in the same tick only
/// produce a single loss.
fn enemy_bullets_hit_wingmen(
    mut commands: Commands,
    bullets: Query<(Entity, &Bullet, &PlanePos, &Collider)>,
    mut wingmen: Query<(Entity, &mut Health, &PlanePos, &Collider, &Wingman)>,
    mut lost: MessageWriter<WingmanLost>,
) {
    for (bullet_entity, bullet, pos, collider) in &bullets {
        if bullet.faction != Faction::Enemy {
            continue;
        }

        for (entity, mut health, wingman_pos, wingman_collider, wingman) in &mut wingmen {
            if health.hp <= 0 {
                continue;
            }

            if geom::swept_hit(
                pos.prev,
                pos.curr,
                collider.radius,
                wingman_pos.curr,
                wingman_collider.radius,
            ) {
                health.hp -= bullet.damage;
                commands.entity(bullet_entity).despawn();

                if health.hp <= 0 {
                    lost.write(WingmanLost {
                        kind: wingman.kind,
                        pos: wingman_pos.curr,
                    });
                    commands.entity(entity).despawn();
                }

                // A bullet only ever hits one wingman.
                break;
            }
        }
    }
}

/// Rescues captives carried by killed enemies into free wingman slots.
///
/// Slots claimed this tick are tracked locally so several captures in one tick
/// cannot both take slot 0. With both slots full a rescue awards
/// [`WINGMAN_FULL_SCORE`] instead.
fn rescue_wingmen(
    mut commands: Commands,
    mut killed: MessageReader<EnemyKilled>,
    wingmen: Query<&Wingman>,
    mut score: ResMut<Score>,
    mut rescued: MessageWriter<WingmanRescued>,
) {
    let mut occupied: Vec<u8> = wingmen.iter().map(|wingman| wingman.slot).collect();

    for event in killed.read() {
        let Some(kind) = event.captive else {
            continue;
        };

        let Some(slot) = (0..SLOTS).find(|slot| !occupied.contains(slot)) else {
            add_score(&mut score, WINGMAN_FULL_SCORE);
            continue;
        };

        occupied.push(slot);
        spawn_wingman(&mut commands, kind, slot, event.pos);
        rescued.write(WingmanRescued { kind });
    }
}

/// Player pulses still cover the squad. Independent pulses need no player meter.
fn wingmen_parry_pulse(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    mut fired: MessageReader<ParryFired>,
    mut wingmen: Query<(&mut Wingman, &PlanePos)>,
    hostiles: Query<&PlanePos, (With<Hostile>, With<InPlane>)>,
    mut bullets: Query<(Entity, &mut Bullet, &PlanePos)>,
) {
    let squad_pulse = fired.read().count() > 0;
    for (mut wingman, pos) in &mut wingmen {
        wingman.parry_timer = (wingman.parry_timer - time.delta_secs()).max(0.);
        if !squad_pulse
            && (wingman.parry_timer > 0.
                || !bullets.iter().any(|(_, bullet, p)| {
                    let d = p.curr - pos.curr;
                    bullet.faction == Faction::Enemy
                        && d.length_squared() <= WINGMAN_PULSE_RADIUS.powi(2)
                        && clearance(d.x, d.y, bullet.vel.x, bullet.vel.y, 0.2) < 1.
                }))
        {
            continue;
        }
        let target = nearest_hostile(pos.curr, hostiles.iter().map(|pos| pos.curr));
        reflect_bullets_in_radius(
            pos.curr,
            WINGMAN_PULSE_RADIUS,
            target,
            &mut bullets,
            &mut commands,
        );
        if !squad_pulse {
            wingman.parry_timer = PARRY_RECHARGE;
        }
    }
}

/// Wires up wingman flight, abilities and the rescue flow.
pub struct WingmanPlugin;

impl Plugin for WingmanPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<WingmanRescued>()
            .add_message::<WingmanLost>()
            .add_systems(
                FixedUpdate,
                (
                    // Homing missiles are steered by `CombatPlugin`'s
                    // `steer_homing` before bullet movement.
                    // After the player's parry wrote `ParryFired`, before
                    // collision resolves the bullets this tick.
                    (fly_wingmen, wingmen_parry_pulse)
                        .chain()
                        .in_set(GameSet::Movement),
                    wingman_fire.in_set(GameSet::Spawn),
                    // After the player check, so one bullet never hits both.
                    enemy_bullets_hit_wingmen
                        .after(crate::combat::collision::enemy_bullets_hit_player)
                        .in_set(GameSet::Collision),
                    rescue_wingmen.in_set(GameSet::Resolve),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::data::TerrainDef;
    use crate::mechanics::graze::GrazeMeter;
    use crate::state::AppState;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::state::app::StatesPlugin;
    use bevy::time::Fixed;
    use std::time::Duration;

    const STEP: f32 = 1.0 / 120.0;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        app
    }

    /// Advances the fixed clock by one tick and runs the gameplay schedule.
    fn tick(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(STEP));
        app.world_mut().run_schedule(FixedUpdate);
    }

    fn player_entity(app: &mut App) -> Entity {
        let mut players = app.world_mut().query_filtered::<Entity, With<Player>>();
        players
            .single(app.world())
            .expect("the player is spawned on entering Playing")
    }

    fn set_player_pos(app: &mut App, pos: Vec2) {
        let player = player_entity(app);
        *app.world_mut()
            .entity_mut(player)
            .get_mut::<PlanePos>()
            .expect("the player has a plane position") = PlanePos::new(pos);
    }

    fn spawn_wingman_at(app: &mut App, kind: WingmanKind, slot: u8, pos: Vec2) -> Entity {
        app.world_mut()
            .run_system_once(move |mut commands: Commands| {
                spawn_wingman(&mut commands, kind, slot, pos)
            })
            .expect("spawning a wingman should succeed")
    }

    fn spawn_enemy_bullet(app: &mut App, pos: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                Bullet {
                    faction: Faction::Enemy,
                    vel: Vec2::ZERO,
                    damage: 1,
                },
                PlanePos::new(pos),
                Collider { radius: 0.25 },
                Depth(0.0),
                InPlane,
                Transform::from_xyz(pos.x, pos.y, 0.0),
            ))
            .id()
    }

    fn wingmen(app: &mut App) -> Vec<(Entity, Wingman)> {
        let mut query = app.world_mut().query::<(Entity, &Wingman)>();
        let mut found: Vec<(Entity, Wingman)> = query
            .iter(app.world())
            .map(|(entity, wingman)| (entity, *wingman))
            .collect();
        found.sort_by_key(|(_, wingman)| wingman.slot);
        found
    }

    fn captive_killed(app: &mut App, pos: Vec2, kind: WingmanKind) {
        app.world_mut()
            .resource_mut::<Messages<EnemyKilled>>()
            .write(EnemyKilled {
                entity: Entity::PLACEHOLDER,
                pos,
                score: 0,
                drop: None,
                captive: Some(kind),
                swarm: None,
                organic: false,
                radius: 0.5,
            });
    }

    fn press_fire(app: &mut App) {
        let mut players = app
            .world_mut()
            .query_filtered::<&mut ActionState<Action>, With<Player>>();
        players
            .single_mut(app.world_mut())
            .expect("the player is spawned on entering Playing")
            .press(&Action::Fire);
    }

    fn press_parry(app: &mut App) {
        let mut players = app
            .world_mut()
            .query_filtered::<&mut ActionState<Action>, With<Player>>();
        players
            .single_mut(app.world_mut())
            .expect("the player is spawned on entering Playing")
            .press(&Action::Parry);
    }

    #[test]
    fn rescue_spawns_wingman_in_first_free_slot() {
        let mut app = test_app();

        captive_killed(&mut app, Vec2::new(2.0, 0.0), WingmanKind::Spread);
        tick(&mut app);

        let first = wingmen(&mut app);
        assert_eq!(first.len(), 1, "one captive becomes one wingman");
        assert_eq!(first[0].1.slot, 0, "the first rescue takes slot 0");
        assert_eq!(first[0].1.kind, WingmanKind::Spread);
        assert_eq!(
            app.world().resource::<Messages<WingmanRescued>>().len(),
            1,
            "a rescue is announced"
        );

        captive_killed(&mut app, Vec2::new(3.0, 0.0), WingmanKind::Missile);
        tick(&mut app);

        let both = wingmen(&mut app);
        assert_eq!(both.len(), 2);
        assert_eq!(both[0].1.slot, 0);
        assert_eq!(both[1].1.slot, 1, "the second rescue takes slot 1");
        assert_eq!(both[1].1.kind, WingmanKind::Missile);

        captive_killed(&mut app, Vec2::new(4.0, 0.0), WingmanKind::Spread);
        tick(&mut app);

        assert_eq!(wingmen(&mut app).len(), 2, "only two wingmen fit");
        assert_eq!(
            app.world().resource::<Score>().points,
            WINGMAN_FULL_SCORE as u64,
            "a rescue with both slots full awards 5000 points"
        );
    }

    #[test]
    fn hunts_and_fires_without_player_input() {
        let mut app = test_app();
        set_player_pos(&mut app, Vec2::new(-14., -3.));
        let pilot = spawn_wingman_at(&mut app, WingmanKind::Spread, 1, Vec2::new(-12., 0.));
        app.world_mut()
            .spawn((Hostile, InPlane, PlanePos::new(Vec2::new(4., 5.))));
        tick(&mut app);
        assert!(app.world().get::<PlanePos>(pilot).unwrap().curr.y > 0.);
        assert!(app.world().get::<Wingman>(pilot).unwrap().fire_timer > 0.);
    }

    #[test]
    fn only_the_nearest_wingman_breaks_patrol_for_a_drop() {
        let mut app = test_app();
        let upper = spawn_wingman_at(&mut app, WingmanKind::Spread, 0, Vec2::new(-8., 3.));
        let lower = spawn_wingman_at(&mut app, WingmanKind::Missile, 1, Vec2::new(-12., -3.));
        app.world_mut().spawn((
            Powerup(PowerupKind::Weapon),
            PlanePos::new(Vec2::new(-4., 5.)),
        ));
        tick(&mut app);
        assert!(app.world().get::<PlanePos>(upper).unwrap().curr.y > 3.);
        assert_eq!(
            app.world().get::<PlanePos>(lower).unwrap().curr,
            Vec2::new(-12., -3.)
        );
    }

    #[test]
    fn collects_only_weapons_while_player_is_respawning() {
        let mut app = test_app();
        let player = player_entity(&mut app);
        app.world_mut().despawn(player);
        let at = Vec2::new(-8., 3.);
        spawn_wingman_at(&mut app, WingmanKind::Spread, 0, at);
        let mut drop = |kind| {
            app.world_mut()
                .spawn((Powerup(kind), PlanePos::new(at)))
                .id()
        };
        let weapon = drop(PowerupKind::Weapon);
        let life = drop(PowerupKind::ExtraLife);
        let graze = drop(PowerupKind::Graze);
        tick(&mut app);
        assert!(app.world().get_entity(weapon).is_err());
        assert!(app.world().get_entity(life).is_ok());
        assert!(app.world().get_entity(graze).is_ok());
    }

    #[test]
    fn flies_to_weapon_and_upgrades_the_squad() {
        let mut app = test_app();
        set_player_pos(&mut app, Vec2::new(-14., -3.));
        let pilot = spawn_wingman_at(&mut app, WingmanKind::Spread, 0, Vec2::new(-8., 0.));
        let drop = app
            .world_mut()
            .spawn((
                Powerup(PowerupKind::Weapon),
                PlanePos::new(Vec2::new(-4., 5.)),
            ))
            .id();
        for _ in 0..90 {
            tick(&mut app);
        }
        assert!(app.world().get_entity(drop).is_err());
        assert!(app.world().get::<PlanePos>(pilot).unwrap().curr.y > 2.);
        assert_eq!(
            app.world()
                .resource::<crate::combat::weapons::WeaponLevel>()
                .clamped_level(),
            2
        );
    }

    #[test]
    fn parries_without_player_input_then_recharges() {
        let mut app = test_app();
        let at = Vec2::new(-8., 3.);
        let pilot = spawn_wingman_at(&mut app, WingmanKind::Missile, 0, at);
        let bullet = spawn_enemy_bullet(&mut app, at + Vec2::X * 1.5);
        app.world_mut().get_mut::<Bullet>(bullet).unwrap().vel = Vec2::NEG_X * 10.;
        tick(&mut app);
        assert_eq!(
            app.world().get::<Bullet>(bullet).unwrap().faction,
            Faction::Player
        );
        assert!(app.world().get::<Wingman>(pilot).unwrap().parry_timer > 0.);
        spawn_enemy_bullet(&mut app, at);
        tick(&mut app);
        assert_eq!(app.world().get::<Health>(pilot).unwrap().hp, WINGMAN_HP - 1);
    }

    #[test]
    fn wingman_never_below_ground() {
        let mut app = test_app();
        app.insert_resource(TerrainProfile::from_def(&TerrainDef {
            ground: vec![(0.0, -6.5), (100.0, -6.5)],
            ceiling: Vec::new(),
        }));
        app.insert_resource(LevelClock::default());

        set_player_pos(&mut app, Vec2::new(-10.0, -5.5));
        let wingman = spawn_wingman_at(&mut app, WingmanKind::Spread, 1, Vec2::new(-11.6, -7.3));

        tick(&mut app);

        let y = app
            .world()
            .entity(wingman)
            .get::<PlanePos>()
            .unwrap()
            .curr
            .y;
        let ground = app.world().resource::<TerrainProfile>().ground_y(-11.6);
        assert!(
            y >= ground + TERRAIN_MARGIN - 1e-4,
            "wingman at y={y} must stay above {} (ground {ground})",
            ground + TERRAIN_MARGIN
        );
        assert_eq!(
            app.world().resource::<Messages<WingmanLost>>().len(),
            0,
            "terrain never kills a wingman"
        );
    }

    #[test]
    fn wingman_lost_after_three_hits() {
        let mut app = test_app();

        let wingman = spawn_wingman_at(&mut app, WingmanKind::Spread, 0, Vec2::new(-11.6, 1.8));
        app.world_mut()
            .get_mut::<Wingman>(wingman)
            .unwrap()
            .parry_timer = PARRY_RECHARGE;

        for _ in 0..WINGMAN_HP {
            let pos = app.world().entity(wingman).get::<PlanePos>().unwrap().curr;
            spawn_enemy_bullet(&mut app, pos);
            tick(&mut app);
        }

        assert_eq!(
            app.world().resource::<Messages<WingmanLost>>().len(),
            1,
            "three hits send exactly one WingmanLost"
        );
        assert!(
            app.world().get_entity(wingman).is_err(),
            "the wingman is despawned at zero health"
        );
        assert!(wingmen(&mut app).is_empty());

        // The freed slot is reused by the next rescue.
        captive_killed(&mut app, Vec2::ZERO, WingmanKind::Missile);
        tick(&mut app);
        let rescued = wingmen(&mut app);
        assert_eq!(rescued.len(), 1);
        assert_eq!(rescued[0].1.slot, 0, "the lost slot is free again");
    }

    #[test]
    fn wingmen_pulse_on_parry() {
        let mut app = test_app();
        app.insert_resource(GrazeMeter { value: 100.0 });

        set_player_pos(&mut app, Vec2::new(-14., 0.));
        let wingman = spawn_wingman_at(&mut app, WingmanKind::Spread, 0, Vec2::new(-2.5, 0.0));
        let bullet = spawn_enemy_bullet(&mut app, Vec2::new(-4.0, 0.0));

        press_parry(&mut app);
        tick(&mut app);

        assert_eq!(app.world().get::<Wingman>(wingman).unwrap().parry_timer, 0.);
        assert_eq!(
            app.world().entity(bullet).get::<Bullet>().unwrap().faction,
            Faction::Player,
            "the wingman's pulse reflects its own nearby bullet"
        );
    }

    #[test]
    fn wingmen_hold_fire_without_targets_or_input() {
        let mut app = test_app();
        spawn_wingman_at(&mut app, WingmanKind::Spread, 0, Vec2::new(-11.6, 1.8));

        // More than two spread intervals.
        for _ in 0..80 {
            tick(&mut app);
        }

        let mut bullets = app.world_mut().query_filtered::<Entity, With<Bullet>>();
        assert_eq!(
            bullets.iter(app.world()).count(),
            0,
            "no target or player input"
        );
    }

    #[test]
    fn wingmen_fire_spread_while_player_fires() {
        let mut app = test_app();
        spawn_wingman_at(&mut app, WingmanKind::Spread, 0, Vec2::new(-11.6, 1.8));
        press_fire(&mut app);

        tick(&mut app);

        let mut bullets = app.world_mut().query::<(&Bullet, &PlanePos)>();
        let mut angles: Vec<i32> = bullets
            .iter(app.world())
            .filter(|(bullet, pos)| bullet.faction == Faction::Player && pos.curr.y > 1.0)
            .map(|(bullet, _)| bullet.vel.to_angle().to_degrees().round() as i32)
            .collect();
        angles.sort();
        assert_eq!(
            angles,
            vec![-10, 0, 10],
            "a spread wingman fires a three-way volley"
        );
    }

    fn wingman_shots(app: &mut App) -> Vec<(crate::render::projectiles::ShotStyle, f32, i32, bool)> {
        let world = app.world_mut();
        world
            .query::<(&Bullet, &PlanePos, &Collider, Option<&crate::combat::hits::ShotLook>, Has<crate::combat::hits::OnHit>)>()
            .iter(world)
            .filter(|(bullet, pos, ..)| bullet.faction == Faction::Player && pos.curr.y > 1.0)
            .map(|(bullet, _, collider, look, on_hit)| (look.expect("styled").0, collider.radius, bullet.damage, on_hit))
            .collect()
    }

    #[test]
    fn wingman_spread_wears_the_ship_style() {
        use crate::render::projectiles::ShotStyle;
        let mut app = test_app();
        app.insert_resource(crate::fleet::Ship::Manta);
        spawn_wingman_at(&mut app, WingmanKind::Spread, 0, Vec2::new(-11.6, 1.8));
        press_fire(&mut app);
        tick(&mut app);
        let shots = wingman_shots(&mut app);
        assert_eq!(shots.len(), 3);
        for (style, radius, _, on_hit) in shots {
            assert_eq!(style, ShotStyle::Crescent);
            assert!((radius - 0.7 * BULLET_RADIUS).abs() < 1e-5);
            assert!(!on_hit, "looks only, no effects");
        }
    }

    #[test]
    fn wingman_missile_wears_the_seeker_style() {
        use crate::render::projectiles::ShotStyle;
        let mut app = test_app();
        spawn_wingman_at(&mut app, WingmanKind::Missile, 0, Vec2::new(-11.6, 1.8));
        press_fire(&mut app);
        tick(&mut app);
        let shots = wingman_shots(&mut app);
        assert_eq!(shots.len(), 1);
        assert_eq!((shots[0].0, shots[0].2), (ShotStyle::Seeker, MISSILE_DAMAGE));
        assert_eq!(MISSILE_DAMAGE, 3);
    }
}

//! Rescuable wingmen.
//!
//! A captive enemy carries a [`WingmanKind`] in its definition. When that enemy
//! dies, [`rescue_wingmen`] spawns a wingman in the first free formation slot
//! (or awards points when both slots are taken). Wingmen follow the player in a
//! two-slot formation, fire alongside the player and can pulse the parry
//! reflection around themselves.
//!
//! Wingmen never crash into terrain: their formation position is clamped to the
//! free gap, so the only way to lose one is by letting enemy bullets hit it.

use std::f32::consts::PI;

use bevy::prelude::*;
use bevy::time::Fixed;
use leafwing_input_manager::prelude::ActionState;
use serde::Deserialize;

use crate::combat::weapons::{BULLET_DAMAGE, BULLET_RADIUS, BULLET_SPEED};
use crate::combat::{
    Bullet, BulletAssets, BulletKind, BulletSpawn, EnemyKilled, Faction, Health, Homing, Hostile,
    spawn_bullet,
};
use crate::core::{Collider, Depth, GameSet, InPlane, PLAY_HALF_H, PlanePos, geom};
use crate::input::Action;
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::mechanics::parry::{ParryFired, nearest_hostile, reflect_bullets_in_radius};
use crate::mechanics::score::{Score, add_score};
use crate::player::Player;
use crate::render::materials::GameplayMaterials;
use crate::render::models::{ModelLibrary, PLAYER_MODEL, spawn_model};

/// The ability a rescued wingman brings.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WingmanKind {
    /// Fires a three-way spread.
    Spread,
    /// Fires homing missiles.
    Missile,
}

/// Formation offsets from the player, one per wingman slot.
pub const SLOT_OFFSETS: [Vec2; 2] = [Vec2::new(-1.6, 1.8), Vec2::new(-1.6, -1.8)];

/// Hit points of a wingman.
pub const WINGMAN_HP: i32 = 3;
/// Collision radius of a wingman.
pub const WINGMAN_RADIUS: f32 = 0.4;
/// How fast a wingman converges on its formation target.
pub const FOLLOW_RATE: f32 = 10.0;
/// Amplitude of the wingmen's living sway, in world units.
pub const SWAY_AMPLITUDE: f32 = 0.15;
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

/// A live wingman following the player.
#[derive(Component, Debug, Clone, Copy)]
pub struct Wingman {
    /// Ability carried by the rescued pilot.
    pub kind: WingmanKind,
    /// Formation slot, an index into [`SLOT_OFFSETS`].
    pub slot: u8,
    /// Seconds until the next shot.
    pub fire_timer: f32,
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

/// Shared placeholder visuals for wingmen.
///
/// Mirrors [`BulletAssets`]: the default holds empty handles so headless test
/// apps need no asset resources. Task 12 replaces the placeholders with real
/// models.
#[derive(Resource, Debug, Clone, Default)]
pub struct WingmanAssets {
    /// Unit cube, scaled to the wingman size.
    pub mesh: Handle<Mesh>,
    /// Warm blue for spread wingmen.
    pub spread_material: Handle<StandardMaterial>,
    /// Orange for missile wingmen.
    pub missile_material: Handle<StandardMaterial>,
}

impl WingmanAssets {
    fn material(&self, kind: WingmanKind) -> Handle<StandardMaterial> {
        match kind {
            WingmanKind::Spread => self.spread_material.clone(),
            WingmanKind::Missile => self.missile_material.clone(),
        }
    }
}

/// Spawns a wingman of `kind` in `slot` at `at` with all gameplay components.
pub fn spawn_wingman(commands: &mut Commands, kind: WingmanKind, slot: u8, at: Vec2) -> Entity {
    commands
        .spawn((
            Wingman {
                kind,
                slot,
                fire_timer: 0.0,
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

/// Creates the shared placeholder wingman mesh and materials.
fn setup_wingman_assets(
    mut commands: Commands,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_mut()) else {
        return;
    };

    let spread_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.35, 0.7, 1.0),
        emissive: LinearRgba::rgb(0.4, 2.4, 6.0),
        metallic: 0.3,
        perceptual_roughness: 0.4,
        fog_enabled: false,
        ..default()
    });
    let missile_material = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.6, 0.2),
        emissive: LinearRgba::rgb(6.0, 2.0, 0.2),
        metallic: 0.3,
        perceptual_roughness: 0.4,
        fog_enabled: false,
        ..default()
    });

    commands.insert_resource(WingmanAssets {
        mesh: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        spread_material,
        missile_material,
    });
}

/// Scale of the wingman's player_ship child. The smaller silhouette and the
/// formation offset distinguish them; they share the player's glb materials.
pub const WINGMAN_MODEL_SCALE: f32 = 0.55;

/// Attaches a scaled player_ship (or the shared cube fallback) to newly
/// spawned wingmen.
fn attach_wingman_visuals(
    mut commands: Commands,
    assets: Res<WingmanAssets>,
    models: Option<Res<ModelLibrary>>,
    materials: Option<Res<GameplayMaterials>>,
    wingmen: Query<(Entity, &Wingman), Added<Wingman>>,
) {
    for (entity, wingman) in &wingmen {
        if let Some(lib) = models.as_deref().filter(|lib| lib.has(PLAYER_MODEL)) {
            let model = spawn_model(&mut commands, lib, PLAYER_MODEL);
            commands.entity(model).insert(Transform::from_scale(Vec3::splat(
                WINGMAN_MODEL_SCALE,
            )));
            commands.entity(entity).add_child(model);
            continue;
        }

        if assets.mesh == Handle::default() {
            continue;
        }

        let material = materials.as_ref().map_or_else(
            || assets.material(wingman.kind),
            |materials| match wingman.kind {
                WingmanKind::Spread => materials.wingman_spread.clone(),
                WingmanKind::Missile => materials.wingman_missile.clone(),
            },
        );
        let cube = commands
            .spawn((
                Mesh3d(assets.mesh.clone()),
                MeshMaterial3d(material),
                Transform::from_scale(Vec3::splat(WINGMAN_RADIUS * 1.5)),
            ))
            .id();
        commands.entity(entity).add_child(cube);
    }
}

/// Exponential smoothing towards `target`; monotone and never overshoots.
pub fn follow(curr: Vec2, target: Vec2, dt: f32) -> Vec2 {
    curr + (target - curr) * (1.0 - (-FOLLOW_RATE * dt).exp())
}

/// Where a wingman in `slot` wants to be at time `t`: its formation offset plus
/// a slow living sway, out of phase between the two slots.
///
/// The sway is part of the target, not added to the position each tick, so it
/// stays at [`SWAY_AMPLITUDE`] instead of accumulating.
pub fn formation_target(player: Vec2, slot: u8, t: f32) -> Vec2 {
    let offset = SLOT_OFFSETS[slot as usize % SLOT_OFFSETS.len()];
    let sway = SWAY_AMPLITUDE * (2.0 * t + slot as f32 * PI).sin();
    player + offset + Vec2::Y * sway
}

/// Moves wingmen towards their formation slot and keeps them clear of terrain.
fn follow_wingmen(
    time: Res<Time<Fixed>>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    players: Query<&PlanePos, With<Player>>,
    mut wingmen: Query<(&Wingman, &mut PlanePos), Without<Player>>,
) {
    let Some(player_pos) = players.iter().next().map(|pos| pos.curr) else {
        return;
    };

    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let min_y = -PLAY_HALF_H + TERRAIN_MARGIN;
    let max_y = PLAY_HALF_H - TERRAIN_MARGIN;

    for (wingman, mut pos) in &mut wingmen {
        let target = formation_target(player_pos, wingman.slot, t);
        let mut next = follow(pos.curr, target, dt);

        let level_x = clock
            .as_ref()
            .map_or(next.x, |clock| clock.distance + next.x);
        let ground = terrain
            .as_ref()
            .map_or(-PLAY_HALF_H, |terrain| terrain.ground_y(level_x));
        let ceiling = terrain
            .as_ref()
            .and_then(|terrain| terrain.ceiling_y(level_x))
            .unwrap_or(PLAY_HALF_H);

        let lower = (ground + TERRAIN_MARGIN).max(min_y);
        let upper = (ceiling - TERRAIN_MARGIN).min(max_y).max(lower);
        next.y = next.y.clamp(lower, upper);

        pos.set(next);
    }
}

/// Fires wingman volleys while the player holds `Action::Fire`.
fn wingman_fire(
    time: Res<Time<Fixed>>,
    assets: Res<BulletAssets>,
    mut commands: Commands,
    players: Query<&ActionState<Action>, With<Player>>,
    triggers: Res<crate::input::TriggerState>,
    mut wingmen: Query<(&mut Wingman, &PlanePos)>,
) {
    let Some(actions) = players.iter().next() else {
        return;
    };

    if !actions.pressed(&Action::Fire) && !triggers.fire_held {
        // Fire as soon as the trigger is pulled again.
        for (mut wingman, _) in &mut wingmen {
            wingman.fire_timer = 0.0;
        }
        return;
    }

    let dt = time.delta_secs();
    for (mut wingman, pos) in &mut wingmen {
        wingman.fire_timer -= dt;
        if wingman.fire_timer > 0.0 {
            continue;
        }

        let origin = pos.curr + Vec2::new(0.5, 0.0);
        match wingman.kind {
            WingmanKind::Spread => {
                wingman.fire_timer = SPREAD_INTERVAL;
                for deg in [0.0_f32, 10.0, -10.0] {
                    let angle = deg.to_radians();
                    spawn_bullet(
                        &mut commands,
                        &BulletSpawn {
                            pos: origin,
                            vel: Vec2::from_angle(angle) * BULLET_SPEED,
                            radius: BULLET_RADIUS,
                            damage: BULLET_DAMAGE,
                            faction: Faction::Player,
                            kind: BulletKind::Player,
                        },
                        &assets,
                    );
                }
            }
            WingmanKind::Missile => {
                wingman.fire_timer = MISSILE_INTERVAL;
                let entity = spawn_bullet(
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
                );
                commands.entity(entity).insert(Homing {
                    turn_rate: MISSILE_TURN_RATE,
                });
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

        let Some(slot) = (0..SLOT_OFFSETS.len() as u8).find(|slot| !occupied.contains(slot)) else {
            add_score(&mut score, WINGMAN_FULL_SCORE);
            continue;
        };

        occupied.push(slot);
        spawn_wingman(&mut commands, kind, slot, event.pos);
        rescued.write(WingmanRescued { kind });
    }
}

/// Reflects enemy bullets around every wingman when the player parries.
fn wingmen_parry_pulse(
    mut commands: Commands,
    mut fired: MessageReader<ParryFired>,
    wingmen: Query<&PlanePos, With<Wingman>>,
    hostiles: Query<&PlanePos, (With<Hostile>, With<InPlane>)>,
    mut bullets: Query<(Entity, &mut Bullet, &PlanePos)>,
) {
    for _ in fired.read() {
        for wingman_pos in &wingmen {
            let target = nearest_hostile(wingman_pos.curr, hostiles.iter().map(|pos| pos.curr));
            reflect_bullets_in_radius(
                wingman_pos.curr,
                WINGMAN_PULSE_RADIUS,
                target,
                &mut bullets,
                &mut commands,
            );
        }
    }
}

/// Wires up wingman assets, formation, abilities and the rescue flow.
pub struct WingmanPlugin;

impl Plugin for WingmanPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WingmanAssets>()
            .add_message::<WingmanRescued>()
            .add_message::<WingmanLost>()
            .add_systems(Startup, setup_wingman_assets)
            .add_systems(Update, attach_wingman_visuals)
            .add_systems(
                FixedUpdate,
                (
                    // Homing missiles are steered by `CombatPlugin`'s
                    // `steer_homing` before bullet movement.
                    // After the player's parry wrote `ParryFired`, before
                    // collision resolves the bullets this tick.
                    (follow_wingmen, wingmen_parry_pulse).in_set(GameSet::Movement),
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
    fn follow_converges_without_overshoot() {
        let mut p = Vec2::ZERO;
        for _ in 0..240 {
            p = follow(p, Vec2::X, 1.0 / 120.0);
            assert!(p.x <= 1.0, "follow overshot: {p:?}");
        }
        assert!((p.x - 1.0).abs() < 1e-3, "follow did not converge: {p:?}");
    }

    #[test]
    fn sway_stays_within_amplitude() {
        let dt = 1.0 / 120.0;
        let player = Vec2::ZERO;
        let mut p = player + SLOT_OFFSETS[0];
        let mut max_dev: f32 = 0.0;
        for i in 0..(120 * 20) {
            let t = i as f32 * dt;
            p = follow(p, formation_target(player, 0, t), dt);
            if t > 5.0 {
                max_dev = max_dev.max((p - (player + SLOT_OFFSETS[0])).length());
            }
        }
        assert!(
            max_dev <= SWAY_AMPLITUDE + 1e-3,
            "sway drifted {max_dev} from the slot"
        );
    }

    #[test]
    fn wingman_never_below_ground() {
        let mut app = test_app();
        app.insert_resource(TerrainProfile::from_def(&TerrainDef {
            ground: vec![(0.0, -6.5), (100.0, -6.5)],
            ceiling: Vec::new(),
        }));
        app.insert_resource(LevelClock::default());

        // The player is just above the ground; slot 1's offset would put the
        // wingman well below it.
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

        // Slot 0's formation target, so following does not move it far.
        let wingman = spawn_wingman_at(&mut app, WingmanKind::Spread, 0, Vec2::new(-11.6, 1.8));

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

        // The bullet is 6 from the player (outside the player's 3.0 pulse) and
        // 1.5 from the wingman.
        let wingman = spawn_wingman_at(&mut app, WingmanKind::Spread, 0, Vec2::new(-2.5, 0.0));
        let bullet = spawn_enemy_bullet(&mut app, Vec2::new(-4.0, 0.0));

        press_parry(&mut app);
        tick(&mut app);

        assert!(
            app.world()
                .entity(wingman)
                .get::<PlanePos>()
                .unwrap()
                .curr
                .x
                < -2.5,
            "sanity: the wingman follows the player"
        );
        assert_eq!(
            app.world().entity(bullet).get::<Bullet>().unwrap().faction,
            Faction::Player,
            "the wingman's pulse reflects its own nearby bullet"
        );
    }

    #[test]
    fn wingmen_hold_fire_when_player_not_firing() {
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
            "wingmen only fire while the player holds Fire"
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
}

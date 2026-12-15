//! Powerups dropped by enemies.
//!
//! Powerups appear from enemy kills (through [`DropKind`](crate::combat::DropKind)
//! and [`EnemyKilled`]) and from timeline events. They drift left with the level
//! scroll and are collected when they pass within [`PICKUP_RADIUS`] of the
//! player's ship centre (not the smaller hitbox). Their effect is applied
//! through [`apply_powerup`].

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::time::Fixed;
use serde::Deserialize;

use crate::combat::weapons::{MAX_WEAPON_LEVEL, WeaponLevel, WeaponSurplus, upgrade_weapon};
use crate::combat::EnemyKilled;
use crate::core::{Depth, GameSet, PLAY_HALF_W, PlanePos};
use crate::enemies::SwarmRegistry;
use crate::level::timeline::LevelClock;
use crate::mechanics::graze::{GRAZE_METER_MAX, GrazeMeter};
use crate::mechanics::lives::Lives;
use crate::mechanics::score::{Score, add_score};
use crate::player::Player;
use crate::render::materials::powerup_material;

/// What a dropped powerup grants when collected.
#[derive(Deserialize, Clone, Copy, Debug, Component, PartialEq, Eq)]
pub enum PowerupKind {
    /// Raises the weapon level.
    Weapon,
    /// Refills the graze meter.
    Graze,
    /// Grants an extra life.
    ExtraLife,
}

/// A live powerup entity on the field.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Powerup(pub PowerupKind);

/// Sent when the player picks a powerup up.
#[derive(Message, Debug, Clone, Copy)]
pub struct PowerupCollected(pub PowerupKind);

/// Distance from the player's ship centre at which a powerup is collected.
///
/// Measured against the ship centre, not the smaller hitbox.
pub const PICKUP_RADIUS: f32 = 0.8;
/// Graze meter energy restored by a graze powerup.
pub const GRAZE_POWERUP_GAIN: f32 = 25.0;
/// Score awarded by a weapon powerup when the weapon is already at max level.
pub const WEAPON_FULL_SCORE: u32 = 1000;
/// Drift speed used when no level data is loaded (matches the desert level).
pub const FALLBACK_SCROLL_SPEED: f32 = 4.0;

/// Shared badge, outline and icons for the world-space powerups.
#[derive(Resource, Debug, Clone, Default)]
pub struct PowerupAssets {
    plate: Handle<Mesh>,
    rim: Handle<Mesh>,
    backdrop: Handle<StandardMaterial>,
    icons: [(Handle<Mesh>, Handle<StandardMaterial>); 3],
}

/// Spawns a powerup of `kind` at `at` with all gameplay components and visuals.
pub fn spawn_powerup(
    commands: &mut Commands,
    kind: PowerupKind,
    at: Vec2,
    assets: &PowerupAssets,
) -> Entity {
    let mut pickup = commands.spawn((
        Powerup(kind),
        PlanePos::new(at),
        Depth(0.0),
        Transform::from_xyz(at.x, at.y, 0.0),
        Visibility::default(),
    ));
    if assets.plate != Handle::default() {
        let (icon, ink) = &assets.icons[match kind {
            PowerupKind::Weapon => 0,
            PowerupKind::Graze => 1,
            PowerupKind::ExtraLife => 2,
        }];
        pickup.with_children(|badge| {
            badge.spawn((
                Mesh3d(assets.plate.clone()),
                MeshMaterial3d(assets.backdrop.clone()),
                Transform::from_xyz(0.0, 0.0, 0.12),
                NotShadowCaster,
            ));
            for mesh in [&assets.rim, icon] {
                badge.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(ink.clone()),
                    Transform::from_xyz(0.0, 0.0, 0.14),
                    NotShadowCaster,
                ));
            }
        });
    }
    pickup.id()
}

/// Grants the effect of a collected powerup.
///
/// * `Weapon` raises the weapon level by one up to [`MAX_WEAPON_LEVEL`]; at the
///   cap it banks [`WeaponSurplus`] (overdrive and a surplus stack) and awards
///   [`WEAPON_FULL_SCORE`].
/// * `Graze` restores [`GRAZE_POWERUP_GAIN`] meter energy, capped at
///   [`GRAZE_METER_MAX`].
/// * `ExtraLife` grants one life, capped at [`Lives::MAX`](crate::mechanics::lives::MAX_LIVES).
pub fn apply_powerup(
    kind: PowerupKind,
    weapon: &mut WeaponLevel,
    surplus: &mut WeaponSurplus,
    graze: &mut GrazeMeter,
    lives: &mut Lives,
    score: &mut Score,
) {
    match kind {
        PowerupKind::Weapon => {
            if weapon.clamped_level() >= MAX_WEAPON_LEVEL {
                add_score(score, WEAPON_FULL_SCORE);
            }
            upgrade_weapon(weapon, surplus);
        }
        PowerupKind::Graze => {
            graze.value = (graze.value + GRAZE_POWERUP_GAIN).min(GRAZE_METER_MAX);
        }
        PowerupKind::ExtraLife => lives.gain(),
    }
}

/// Draws thick polyline strokes in the camera-facing XY plane.
pub(crate) fn icon_mesh(strokes: &[&[[f32; 2]]]) -> Mesh {
    let mut vertices = Vec::new();
    for stroke in strokes {
        for edge in stroke.windows(2) {
            let a = Vec2::from_array(edge[0]);
            let b = Vec2::from_array(edge[1]);
            let along = (b - a).normalize() * 0.043;
            let half = along.perp();
            let start = a - along;
            let end = b + along;
            vertices.extend(
                [start - half, end - half, end + half, start - half, end + half, start + half]
                    .map(|point| point.extend(0.0).to_array()),
            );
        }
    }
    let normals = vec![Vec3::Z.to_array(); vertices.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

fn setup_powerup_assets(
    mut commands: Commands,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_mut()) else {
        return;
    };

    let designs: [(PowerupKind, &[&[[f32; 2]]]); 3] = [
        (PowerupKind::Weapon, &[
            &[[-0.29, -0.11], [0.0, 0.14], [0.29, -0.11]],
            &[[-0.29, 0.11], [0.0, 0.36], [0.29, 0.11]],
        ]),
        (PowerupKind::Graze, &[&[[0.11, 0.34], [-0.19, 0.02], [0.16, 0.02], [-0.12, -0.33]]]),
        (PowerupKind::ExtraLife, &[&[[-0.28, 0.0], [0.28, 0.0]], &[[0.0, -0.28], [0.0, 0.28]]]),
    ];
    let icons = designs.map(|(kind, strokes)| {
        let mut ink = powerup_material(kind);
        ink.emissive *= 0.17; // Bloom leaves the symbols' edges distinct.
        (meshes.add(icon_mesh(strokes)), materials.add(ink))
    });
    commands.insert_resource(PowerupAssets {
        plate: meshes.add(Circle::new(0.58)),
        rim: meshes.add(Annulus::new(0.51, 0.58)),
        backdrop: materials.add(StandardMaterial {
            base_color: Color::srgb(0.07, 0.065, 0.09),
            unlit: true,
            fog_enabled: false,
            ..default()
        }),
        icons,
    });
}

/// Drifts every powerup left with the level scroll.
fn drift_powerups(
    terrain: Option<Res<crate::level::terrain::TerrainProfile>>,
    time: Res<Time<Fixed>>,
    clock: Option<Res<LevelClock>>,
    mut powerups: Query<&mut PlanePos, (With<Powerup>, Without<Player>)>,
    perks: Option<Res<crate::mechanics::perks::Perks>>,
    players: Query<&PlanePos, With<Player>>,
) {
    use crate::mechanics::perks::{MAGNET_PULL_RADIUS, MAGNET_PULL_SPEED, Perk};
    let magnet = perks
        .is_some_and(|perks| perks.has(Perk::Magnet))
        .then(|| players.iter().next().map(|pos| pos.curr))
        .flatten();
    let distance = clock.as_ref().map_or(0., |clock| clock.distance);
    let speed = clock
        .map(|clock| clock.speed)
        .filter(|speed| *speed > 0.0)
        .unwrap_or(FALLBACK_SCROLL_SPEED);
    let step = speed * time.delta_secs();

    for mut pos in &mut powerups {
        let mut next = pos.curr - Vec2::X * step;
        if let Some(ship) = magnet
            && next.distance(ship) < MAGNET_PULL_RADIUS
        {
            let pull = (ship - next).clamp_length_max(MAGNET_PULL_SPEED * time.delta_secs());
            next += pull;
            // Keep magnetised rewards on the reachable side of the divider.
            if let Some(path) = terrain.as_ref().and_then(|t| t.corridor(distance + next.x)) {
                next.y = path.lane(next.y, pos.curr.y, 0.35);
            }
        }
        pos.set(next);
    }
}

/// Removes powerups that have flown well past the left edge.
fn despawn_offscreen_powerups(
    mut commands: Commands,
    powerups: Query<(Entity, &PlanePos), With<Powerup>>,
) {
    for (entity, pos) in &powerups {
        if pos.curr.x < -PLAY_HALF_W - 3.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Spawns a powerup for every kill that carries a drop.
///
/// The killed entity is already despawned, so the drop kind travels in the
/// [`EnemyKilled`] message from the [`DropKind`](crate::combat::DropKind)
/// component stamped at spawn time.
///
/// Swarm members (`EnemyKilled::swarm`) are skipped: their drop is awarded once
/// by [`swarm_kill_rewards`] when the whole wave is cleared.
fn spawn_drops(
    mut commands: Commands,
    assets: Res<PowerupAssets>,
    mut killed: MessageReader<EnemyKilled>,
) {
    for event in killed.read() {
        if event.swarm.is_some() {
            continue;
        }
        if let Some(kind) = event.drop {
            spawn_powerup(&mut commands, kind, event.pos, &assets);
        }
    }
}

/// Counts kills per swarm wave and awards one powerup when it is cleared.
///
/// The reward is the drop of the enemy definition the wave spawned, stored in
/// [`SwarmRegistry`] when the timeline event was enqueued. The last kill's
/// position is used, exactly like a normal drop.
fn swarm_kill_rewards(
    mut commands: Commands,
    assets: Res<PowerupAssets>,
    mut registry: ResMut<SwarmRegistry>,
    mut killed: MessageReader<EnemyKilled>,
) {
    for event in killed.read() {
        let Some(swarm) = event.swarm else { continue };

        let mut completed = None;
        if let Some(state) = registry.waves.get_mut(&swarm) {
            state.remaining = state.remaining.saturating_sub(1);
            if state.remaining == 0 {
                completed = Some(state.reward);
            }
        }

        if let Some(reward) = completed {
            registry.waves.remove(&swarm);
            if let Some(kind) = reward {
                spawn_powerup(&mut commands, kind, event.pos, &assets);
            }
        }
    }
}

/// Collects powerups that come within [`PICKUP_RADIUS`] of the ship centre.
fn collect_powerups(
    hull: Option<Res<crate::fleet::Ship>>,
    terrain: Option<Res<crate::level::terrain::TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    mut commands: Commands,
    mut weapon: ResMut<WeaponLevel>,
    mut surplus: ResMut<WeaponSurplus>,
    mut graze: ResMut<GrazeMeter>,
    mut lives: ResMut<Lives>,
    mut score: ResMut<Score>,
    mut collected: MessageWriter<PowerupCollected>,
    players: Query<&PlanePos, With<Player>>,
    wingmen: Query<&PlanePos, With<super::wingmen::Wingman>>,
    powerups: Query<(Entity, &Powerup, &PlanePos)>,
    perks: Option<Res<crate::mechanics::perks::Perks>>,
) {
    let ship = players.iter().next();
    let reach = perks.map_or(PICKUP_RADIUS, |perks| perks.pickup_radius())
        * if hull.as_deref() == Some(&crate::fleet::Ship::Dragonfly) { 1.35 } else { 1. };

    let maze_distance = terrain.and_then(|t| t.maze_origin)
        .zip(clock).map(|(origin, clock)| clock.distance - origin);
    for (entity, powerup, pos) in &powerups {
        let can_collect = |pilot: &PlanePos| {
            pos.curr.distance(pilot.curr) <= reach
                && !maze_distance.is_some_and(|d| crate::veyra::maze::divider_blocks(d, pilot.curr, pos.curr))
        };
        let picked_up = ship.is_some_and(can_collect)
            || (powerup.0 == PowerupKind::Weapon && wingmen.iter().any(can_collect));
        if !picked_up {
            continue;
        }

        apply_powerup(powerup.0, &mut weapon, &mut surplus, &mut graze, &mut lives, &mut score);
        collected.write(PowerupCollected(powerup.0));
        commands.entity(entity).despawn();
    }
}

/// Wires up powerup assets, drift, drops and collection.
pub struct PowerupPlugin;

impl Plugin for PowerupPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PowerupAssets>()
            .add_message::<PowerupCollected>()
            .add_systems(Startup, setup_powerup_assets)
            .add_systems(
                FixedUpdate,
                (
                    drift_powerups.in_set(GameSet::Movement),
                    (spawn_drops, swarm_kill_rewards, collect_powerups)
                        .chain()
                        .in_set(GameSet::Resolve),
                    despawn_offscreen_powerups.in_set(GameSet::Cleanup),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::weapons::WeaponLevel;
    use crate::combat::{Bullet, Faction};
    use crate::core::{Collider, Depth, InPlane, PlanePos};
    use crate::enemies::{EnemyDef, PathDef, SwarmMember, SwarmRegistry, spawn_enemy};
    use crate::mechanics::graze::GrazeMeter;
    use crate::mechanics::lives::Lives;
    use crate::mechanics::score::Score;
    use crate::player::Player;
    use crate::state::AppState;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::state::app::StatesPlugin;

    #[test]
    fn powerups_drift_with_current_scroll_speed() {
        use crate::level::timeline::LevelClock;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(LevelClock { speed: 5.4, ..default() })
            .insert_resource(Time::<Fixed>::from_hz(crate::core::FIXED_HZ));
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(1.0));
        let id = app
            .world_mut()
            .spawn((Powerup(PowerupKind::Weapon), PlanePos::new(Vec2::ZERO)))
            .id();
        app.world_mut().run_system_once(drift_powerups).expect("drift runs");
        let x = app.world().get::<PlanePos>(id).unwrap().curr.x;
        assert!((x + 5.4).abs() < 1e-3, "{x}");
    }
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

    fn player_center(app: &mut App) -> Vec2 {
        let mut players = app
            .world_mut()
            .query_filtered::<&PlanePos, With<Player>>();
        players
            .single(app.world())
            .expect("the player is spawned on entering Playing")
            .curr
    }

    #[test]
    fn magnet_requires_a_clear_path_at_a_divider_tip() {
        use crate::level::terrain::TerrainProfile;
        use crate::mechanics::perks::{Perk, Perks};

        let mut app = test_app();
        let world = app.world_mut();
        let mut terrain = TerrainProfile::default();
        terrain.maze_origin = Some(1200.);
        let distance = 1444.5;
        let (lo, hi) = terrain.corridor(distance).unwrap().island.unwrap();
        world.insert_resource(terrain);
        world.insert_resource(LevelClock { distance, ..default() });
        world.resource_mut::<Perks>().take(Perk::Magnet);
        let ship = world.query_filtered::<Entity, With<Player>>().single(world).unwrap();
        for (y, other) in [(lo - 0.55, hi + 0.55), (hi + 0.55, lo - 0.55)] {
            let at = Vec2::new(0., y);
            world.entity_mut(ship).insert(PlanePos::new(at));
            let mut pickup = |p| world.spawn((Powerup(PowerupKind::Graze), PlanePos::new(p))).id();
            let blocked = pickup(Vec2::new(0., other));
            let clear = pickup(at - Vec2::X);
            assert!(at.distance(Vec2::new(0., other)) < world.resource::<Perks>().pickup_radius());
            world.run_system_once(collect_powerups).unwrap();
            assert!(world.get_entity(clear).is_err());
            assert!(world.get_entity(blocked).is_ok());
            // Just outside the first rib the same vertical path is open.
            world.resource_mut::<LevelClock>().distance = distance - 1.;
            world.run_system_once(collect_powerups).unwrap();
            assert!(world.get_entity(blocked).is_err());
            world.resource_mut::<LevelClock>().distance = distance;
        }
    }

    fn powerup_count(app: &mut App) -> usize {
        let mut powerups = app.world_mut().query_filtered::<Entity, With<Powerup>>();
        powerups.iter(app.world()).count()
    }

    #[test]
    fn weapon_powerup_levels_up_and_caps_with_score() {
        let mut weapon = WeaponLevel::new(MAX_WEAPON_LEVEL - 1);
        let mut surplus = WeaponSurplus::default();
        let mut graze = GrazeMeter::default();
        let mut lives = Lives(3);
        let mut score = Score {
            points: 0,
            multiplier: 2.0,
            ..default()
        };

        apply_powerup(
            PowerupKind::Weapon,
            &mut weapon,
            &mut surplus,
            &mut graze,
            &mut lives,
            &mut score,
        );
        assert_eq!(weapon.clamped_level(), MAX_WEAPON_LEVEL);
        assert_eq!(score.points, 0, "no score while the weapon can still grow");

        apply_powerup(
            PowerupKind::Weapon,
            &mut weapon,
            &mut surplus,
            &mut graze,
            &mut lives,
            &mut score,
        );
        assert_eq!(weapon.clamped_level(), MAX_WEAPON_LEVEL);
        assert_eq!(
            score.points, 2000,
            "a weapon powerup at max level awards 1000 times the multiplier"
        );
        assert_eq!(surplus.stacks, 1, "and banks a surplus stack");
        assert!(surplus.overdrive_active(), "and starts overdrive");
    }

    #[test]
    fn graze_powerup_caps_at_100() {
        let mut weapon = WeaponLevel::new(1);
        let mut graze = GrazeMeter { value: 90.0 };
        let mut lives = Lives(3);
        let mut score = Score::default();

        apply_powerup(
            PowerupKind::Graze,
            &mut weapon,
            &mut WeaponSurplus::default(),
            &mut graze,
            &mut lives,
            &mut score,
        );

        assert_eq!(graze.value, 100.0);
    }

    #[test]
    fn extra_life_caps_at_5() {
        let mut weapon = WeaponLevel::new(1);
        let mut graze = GrazeMeter::default();
        let mut lives = Lives(5);
        let mut score = Score::default();

        apply_powerup(
            PowerupKind::ExtraLife,
            &mut weapon,
            &mut WeaponSurplus::default(),
            &mut graze,
            &mut lives,
            &mut score,
        );

        assert_eq!(lives.0, 5);
    }

    #[test]
    fn drop_spawns_on_kill() {
        let mut app = test_app();

        let def = EnemyDef {
            hp: 1,
            radius: 0.5,
            score: 100,
            path: PathDef::Straight { vel: Vec2::ZERO },
            fire: None,
            drop: Some(PowerupKind::Weapon),
            model: "enemy_drone".to_string(),
            captive: None,
            leap: None,
            dash: None,
            split: None,
            scale: 1.0,
            tint: None,
            locust: None,
            stoop: None,
            snipe: None,
        };
        let enemy = app
            .world_mut()
            .run_system_once(move |mut commands: Commands| {
                spawn_enemy(&mut commands, "test", &def, Vec2::new(5.0, 0.0))
            })
            .expect("spawning an enemy should succeed");

        let bullet_pos = Vec2::new(4.6, 0.0);
        app.world_mut().spawn((
            Bullet {
                faction: Faction::Player,
                vel: Vec2::ZERO,
                damage: 1,
            },
            PlanePos::new(bullet_pos),
            Collider { radius: 0.12 },
            Depth(0.0),
            InPlane,
            Transform::from_xyz(bullet_pos.x, bullet_pos.y, 0.0),
        ));

        tick(&mut app);

        assert!(
            app.world().get_entity(enemy).is_err(),
            "the enemy should die from the bullet"
        );
        assert_eq!(
            powerup_count(&mut app),
            1,
            "an enemy with a drop spawns exactly one powerup"
        );
    }

    /// Spawns a killable swarm member at `pos` belonging to `swarm`.
    fn spawn_swarm_member(app: &mut App, swarm: u32, pos: Vec2) {
        app.world_mut().spawn((
            crate::combat::Health { hp: 1, max: 1 },
            crate::combat::Hostile,
            SwarmMember(swarm),
            PlanePos::new(pos),
            Collider { radius: 0.5 },
            Depth(0.0),
            InPlane,
            Transform::from_xyz(pos.x, pos.y, 0.0),
        ));
    }

    fn spawn_player_bullet(app: &mut App, pos: Vec2) {
        app.world_mut().spawn((
            Bullet {
                faction: Faction::Player,
                vel: Vec2::ZERO,
                damage: 1,
            },
            PlanePos::new(pos),
            Collider { radius: 0.12 },
            Depth(0.0),
            InPlane,
            Transform::from_xyz(pos.x, pos.y, 0.0),
        ));
    }

    #[test]
    fn swarm_powerup_only_after_last_kill() {
        let mut app = test_app();

        let swarm = app
            .world_mut()
            .resource_mut::<SwarmRegistry>()
            .register(3, Some(PowerupKind::Weapon));

        let positions = [
            Vec2::new(5.0, 0.0),
            Vec2::new(5.0, 2.0),
            Vec2::new(5.0, -2.0),
        ];
        for pos in positions {
            spawn_swarm_member(&mut app, swarm, pos);
        }

        // Kill two members: the wave is not cleared yet, so no powerup.
        for pos in &positions[..2] {
            spawn_player_bullet(&mut app, *pos + Vec2::new(-0.4, 0.0));
        }
        tick(&mut app);

        assert_eq!(
            powerup_count(&mut app),
            0,
            "two kills out of three must not award the swarm powerup"
        );
        assert!(
            app.world().resource::<SwarmRegistry>().waves.contains_key(&swarm),
            "the wave stays alive while a member is left"
        );

        // Kill the last member: exactly one powerup of the wave's reward.
        spawn_player_bullet(&mut app, positions[2] + Vec2::new(-0.4, 0.0));
        tick(&mut app);

        assert_eq!(
            powerup_count(&mut app),
            1,
            "clearing the swarm awards exactly one powerup"
        );
        assert!(
            !app.world().resource::<SwarmRegistry>().waves.contains_key(&swarm),
            "a cleared wave is removed from the registry"
        );
    }

    #[test]
    fn offscreen_swarm_members_do_not_award_powerup() {
        let mut app = test_app();

        let swarm = app
            .world_mut()
            .resource_mut::<SwarmRegistry>()
            .register(2, Some(PowerupKind::Weapon));

        // Members that leave the playfield are despawned without an
        // `EnemyKilled`, which is exactly what this mimics.
        for pos in [Vec2::new(-20.0, 0.0), Vec2::new(-21.0, 1.0)] {
            spawn_swarm_member(&mut app, swarm, pos);
        }
        let members: Vec<Entity> = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<SwarmMember>>();
            query.iter(app.world()).collect()
        };
        for member in members {
            app.world_mut().despawn(member);
        }

        // The stale-wave cleanup lives in `Update`.
        app.update();

        assert_eq!(
            powerup_count(&mut app),
            0,
            "members lost offscreen must not award the swarm powerup"
        );
        assert!(
            !app.world().resource::<SwarmRegistry>().waves.contains_key(&swarm),
            "an uncompletable wave is pruned from the registry"
        );
    }

    #[test]
    fn pickup_uses_ship_radius_not_hitbox() {
        let mut app = test_app();
        let center = player_center(&mut app);

        // 0.7 from the ship centre: outside the 0.15 hitbox, inside the 0.8
        // pickup radius.
        let powerup = app
            .world_mut()
            .run_system_once(move |mut commands: Commands, assets: Res<PowerupAssets>| {
                spawn_powerup(
                    &mut commands,
                    PowerupKind::Graze,
                    center + Vec2::new(0.7, 0.0),
                    &assets,
                )
            })
            .expect("spawning a powerup should succeed");

        tick(&mut app);

        assert!(
            app.world().get_entity(powerup).is_err(),
            "the powerup within the ship radius is collected"
        );
        assert_eq!(powerup_count(&mut app), 0);
        assert_eq!(
            app.world().resource::<GrazeMeter>().value,
            super::GRAZE_POWERUP_GAIN,
            "collecting the powerup applies its effect"
        );
        assert_eq!(
            app.world().resource::<Messages<PowerupCollected>>().len(),
            1,
            "a pickup sends PowerupCollected"
        );
    }
}

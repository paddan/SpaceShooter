//! Lives, player hits, respawning and the game-over/continue loop.
//!
//! A hit is resolved after collision detection. The first hit in a tick costs a
//! life, clears nearby enemy bullets and takes the ship off the field; only the
//! first hit of a down window counts. After a short delay the ship comes back
//! at a safe spot with temporary invulnerability. Losing the last life ends the
//! run, and [`continue_game`] restarts from the current section checkpoint.

use bevy::prelude::*;
use bevy::time::Fixed;

use crate::combat::weapons::{WeaponHeat, WeaponLevel, WeaponSurplus};
use crate::combat::{Bullet, Faction, Invulnerable, PlayerHit};
use crate::core::{GameSet, PLAY_HALF_H, PlanePos};
use crate::level::terrain::{SPAWN_MARGIN, TERRAIN_CRASH_RADIUS, TerrainProfile};
use crate::level::timeline::{CurrentSection, LevelClock, restart_from_section};
use crate::mechanics::graze::GrazeMeter;
use crate::mechanics::parry::ParryState;
use crate::mechanics::wingmen::Wingman;
use crate::mechanics::score::Score;
use crate::player::{Player, spawn_player};
use crate::state::AppState;

/// Invulnerability granted when the player respawns, in seconds.
pub const RESPAWN_INVULN_SECS: f32 = 2.0;
/// Enemy bullets within this distance of the hit are removed.
pub const HIT_CLEAR_RADIUS: f32 = 6.0;
/// How long the player stays off the field before respawning, in seconds.
pub const RESPAWN_DELAY_SECS: f32 = 0.4;
/// Lives at the start of a run.
pub const STARTING_LIVES: u8 = 3;
/// The most lives a run can hold.
pub const MAX_LIVES: u8 = 5;

/// Remaining lives in the current run. Starts at three, capped at five.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lives(pub u8);

impl Default for Lives {
    fn default() -> Self {
        Self(STARTING_LIVES)
    }
}

impl Lives {
    /// Grants an extra life, up to [`MAX_LIVES`].
    pub fn gain(&mut self) {
        self.0 = (self.0 + 1).min(MAX_LIVES);
    }
}

/// The player is down and coming back after `remaining` seconds.
///
/// Kept as a resource because the player entity is despawned during the
/// window. A `Some` value also means further hits are ignored, so a burst of
/// bullets in the same tick cannot drain several lives.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct RespawnState {
    pub remaining: Option<f32>,
}

/// Consumes player hits that collision detection produced this tick.
fn handle_player_hits(
    mut commands: Commands,
    mut hits: MessageReader<PlayerHit>,
    mut lives: ResMut<Lives>,
    mut weapon: ResMut<WeaponLevel>,
    mut surplus: ResMut<WeaponSurplus>,
    mut graze: ResMut<GrazeMeter>,
    mut score: ResMut<Score>,
    mut respawn: ResMut<RespawnState>,
    bullets: Query<(Entity, &Bullet, &PlanePos)>,
    players: Query<Entity, With<Player>>,
    mut next: ResMut<NextState<AppState>>,
    mut perks: Option<ResMut<crate::mechanics::perks::Perks>>,
    mut broken: MessageWriter<crate::mechanics::perks::ShieldBroken>,
    mut sound: MessageWriter<crate::audio::SoundCue>,
) {
    // Read every hit so no stale message is processed later, but only the
    // first one while the ship is on the field counts.
    let mut first_hit = None;
    for hit in hits.read() {
        if first_hit.is_none() && respawn.remaining.is_none() && lives.0 > 0 {
            first_hit = Some(hit.pos);
        }
    }

    let Some(hit_pos) = first_hit else {
        return;
    };

    if let Some(perks) = perks.as_deref_mut()
        && crate::mechanics::perks::shield_absorbs_hit(
            &mut commands,
            perks,
            hit_pos,
            bullets.iter().map(|(entity, bullet, pos)| (entity, bullet.faction, pos.curr)),
            players.iter(),
        )
    {
        broken.write(crate::mechanics::perks::ShieldBroken { pos: hit_pos });
        sound.write(crate::audio::SoundCue::Parry);
        return;
    }

    lives.0 = lives.0.saturating_sub(1);
    // Surplus stacks banked at max level are spent before a weapon level.
    if !surplus.absorb_hit() {
        weapon.downgrade();
    }
    graze.value = 0.0;
    score.multiplier = 1.0;

    // Clear the bullet rain around the hit so the respawn is not immediate
    // death for a full-gap spawn.
    let clear_sq = HIT_CLEAR_RADIUS * HIT_CLEAR_RADIUS;
    for (entity, bullet, pos) in &bullets {
        if bullet.faction == Faction::Enemy && pos.curr.distance_squared(hit_pos) <= clear_sq {
            commands.entity(entity).despawn();
        }
    }

    for entity in &players {
        commands.entity(entity).despawn();
    }

    if lives.0 == 0 {
        respawn.remaining = None;
        next.set(AppState::GameOver);
    } else {
        respawn.remaining = Some(RESPAWN_DELAY_SECS);
    }
}

/// Counts the respawn delay down and brings the player back at a safe spot.
fn tick_respawn(
    time: Res<Time<Fixed>>,
    clock: Option<Res<LevelClock>>,
    terrain: Option<Res<TerrainProfile>>,
    mut respawn: ResMut<RespawnState>,
    mut commands: Commands,
) {
    let Some(remaining) = respawn.remaining.as_mut() else {
        return;
    };

    *remaining -= time.delta_secs();
    if *remaining > 0.0 {
        return;
    }
    respawn.remaining = None;

    let level_x = clock.as_ref().map_or(-10.0, |clock| clock.distance - 10.0);
    let y = respawn_y(terrain.as_deref(), level_x, TERRAIN_CRASH_RADIUS);
    let entity = spawn_player(&mut commands, Vec2::new(-10.0, y));
    commands
        .entity(entity)
        .insert(Invulnerable { secs: RESPAWN_INVULN_SECS });

    // `player::attach_player_visuals` gives the new ship its model.
}

/// A non-colliding y at level `x`, preferring the middle of the free gap.
///
/// Without a terrain profile the player comes back on the centre line. If the
/// gap is degenerate, the nearest free height inside the playfield is used.
fn respawn_y(terrain: Option<&TerrainProfile>, level_x: f32, radius: f32) -> f32 {
    let Some(terrain) = terrain else {
        return 0.0;
    };

    let preferred = terrain.safe_spawn_y(level_x);
    if !terrain.collides(level_x, preferred, radius) {
        return preferred;
    }

    let limit = PLAY_HALF_H - SPAWN_MARGIN;
    let mut offset = 0.25;
    while offset <= limit * 2.0 {
        for candidate in [preferred + offset, preferred - offset] {
            if candidate.abs() <= limit && !terrain.collides(level_x, candidate, radius) {
                return candidate;
            }
        }
        offset += 0.25;
    }

    preferred
}

/// Restarts the current run from the section checkpoint.
///
/// Used by the game-over screen. Restores lives and score, clears the field
/// through [`restart_from_section`] and returns to [`AppState::Playing`].
pub fn continue_game(world: &mut World) {
    let section = world
        .get_resource::<CurrentSection>()
        .map_or(0, |current| current.0);
    restart_from_section(world, section);
    reset_run_resources(world);

    if let Some(mut next) = world.get_resource_mut::<NextState<AppState>>() {
        next.set(AppState::Playing);
    } else {
        world.insert_resource(NextState::<AppState>::Pending(AppState::Playing));
    }
}

/// Puts the level back at its start for a fresh run from the title screen.
///
/// Clears the field, the ship and any wingmen, and resets every run-scoped
/// resource, including the weapon level. The ship is spawned again when
/// gameplay starts.
pub fn reset_run(world: &mut World) {
    crate::level::campaign::restart_campaign(world);
    let leftovers: Vec<Entity> = world
        .query_filtered::<Entity, Or<(With<Player>, With<Wingman>)>>()
        .iter(world)
        .collect();
    for entity in leftovers {
        world.despawn(entity);
    }
    reset_run_resources(world);
    world.insert_resource(WeaponLevel::default());
    world.insert_resource(WeaponSurplus::default());
    world.insert_resource(ParryState::default());
    world.insert_resource(crate::mechanics::perks::Perks::default());
    let badges: Vec<Entity> = world
        .query_filtered::<Entity, With<crate::mechanics::perks::PerkPickup>>()
        .iter(world)
        .collect();
    for entity in badges {
        world.despawn(entity);
    }
}

/// Restores lives, score, graze and the respawn window.
fn reset_run_resources(world: &mut World) {
    world.insert_resource(Lives::default());
    world.insert_resource(Score::default());
    match world.get_resource_mut::<GrazeMeter>() {
        Some(mut graze) => graze.value = 0.0,
        None => {
            world.insert_resource(GrazeMeter::default());
        }
    }
    world.insert_resource(RespawnState::default());
    world.insert_resource(WeaponHeat::default());
    crate::mechanics::difficulty::apply_to_run(world);
}

/// Wires up lives, hit resolution and respawning.
pub struct LivesPlugin;

impl Plugin for LivesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lives>()
            .init_resource::<GrazeMeter>()
            .init_resource::<RespawnState>()
            .add_systems(
                FixedUpdate,
                (handle_player_hits, tick_respawn)
                    .chain()
                    .in_set(GameSet::Resolve),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::data::{TerrainDef, parse_level};
    use bevy::state::app::StatesPlugin;
    use std::time::Duration;

    const STEP: f32 = 1.0 / 120.0;
    const DESERT: &str = include_str!("../../assets/levels/desert.ron");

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

    fn hit(app: &mut App, pos: Vec2) {
        app.world_mut()
            .resource_mut::<Messages<PlayerHit>>()
            .write(PlayerHit { pos });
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
                crate::core::Collider { radius: 0.12 },
                crate::core::Depth(0.0),
                crate::core::InPlane,
                Transform::from_xyz(pos.x, pos.y, 0.0),
            ))
            .id()
    }

    fn current(app: &App) -> AppState {
        *app.world().resource::<State<AppState>>().get()
    }

    // The ship must not stay hidden for long; checked at compile time.
    const _: () = assert!(RESPAWN_DELAY_SECS <= 0.5);

    #[test]
    fn hit_costs_life_and_weapon_level() {
        let mut app = test_app();
        app.insert_resource(Lives(3));
        app.insert_resource(WeaponLevel::new(3));

        hit(&mut app, Vec2::ZERO);
        tick(&mut app);

        assert_eq!(app.world().resource::<Lives>().0, 2);
        assert_eq!(app.world().resource::<WeaponLevel>().clamped_level(), 2);
    }

    #[test]
    fn plating_shield_absorbs_a_hit_once() {
        use crate::mechanics::perks::{Perk, Perks};
        let mut app = test_app();
        app.insert_resource(Lives(3));
        app.world_mut().resource_mut::<Perks>().take(Perk::Plating);
        let near = spawn_enemy_bullet(&mut app, Vec2::new(1.0, 0.0));

        hit(&mut app, Vec2::ZERO);
        tick(&mut app);
        assert_eq!(app.world().resource::<Lives>().0, 3, "the shield took the hit");
        assert!(!app.world().resource::<Perks>().shield_up);
        assert!(app.world().get_entity(near).is_err(), "bullets around the hit are cleared");

        hit(&mut app, Vec2::ZERO);
        tick(&mut app);
        assert_eq!(app.world().resource::<Lives>().0, 2, "the next hit costs a life");
    }

    #[test]
    fn surplus_stacks_shield_the_weapon_level() {
        use crate::combat::weapons::MAX_WEAPON_LEVEL;
        let mut app = test_app();
        app.insert_resource(Lives(3));
        app.insert_resource(WeaponLevel::new(MAX_WEAPON_LEVEL));
        app.insert_resource(WeaponSurplus { stacks: 1, overdrive: 3.0 });

        hit(&mut app, Vec2::ZERO);
        tick(&mut app);

        assert_eq!(app.world().resource::<Lives>().0, 2);
        assert_eq!(app.world().resource::<WeaponLevel>().clamped_level(), MAX_WEAPON_LEVEL);
        assert_eq!(*app.world().resource::<WeaponSurplus>(), WeaponSurplus::default());
    }

    #[test]
    fn weapon_level_floor_is_one() {
        let mut app = test_app();
        app.insert_resource(Lives(3));
        app.insert_resource(WeaponLevel::new(1));

        hit(&mut app, Vec2::ZERO);
        tick(&mut app);

        assert_eq!(app.world().resource::<WeaponLevel>().clamped_level(), 1);
        assert_eq!(app.world().resource::<Lives>().0, 2);
    }

    #[test]
    fn respawn_clears_bullets_and_is_safe() {
        let mut app = test_app();

        let terrain = TerrainProfile::from_def(&TerrainDef {
            ground: vec![(0.0, -5.0), (100.0, -5.0)],
            ceiling: Vec::new(),
        });
        app.insert_resource(terrain.clone());
        app.insert_resource(LevelClock {
            t: 10.0,
            distance: 40.0,
            prev_t: 10.0,
            prev_distance: 40.0,
            speed: 4.0,
        });

        for i in 0..5 {
            spawn_enemy_bullet(&mut app, Vec2::new(i as f32, 0.0));
        }
        let far = spawn_enemy_bullet(&mut app, Vec2::new(8.0, 0.0));

        hit(&mut app, Vec2::ZERO);
        tick(&mut app);

        {
            let mut bullets = app.world_mut().query_filtered::<Entity, With<Bullet>>();
            let remaining: Vec<Entity> = bullets.iter(app.world()).collect();
            assert_eq!(remaining.len(), 1, "only the bullet outside 6.0 survives");
            assert_eq!(remaining[0], far);
        }

        // 0.8 s at 120 Hz, plus a couple of spare ticks.
        for _ in 0..100 {
            tick(&mut app);
        }

        let player = {
            let mut players = app.world_mut().query_filtered::<Entity, With<Player>>();
            players
                .single(app.world())
                .expect("the player respawns after the delay")
        };
        let pos = *app.world().entity(player).get::<PlanePos>().unwrap();
        assert!((pos.curr.x + 10.0).abs() < 1e-4, "respawn x is -10");
        let invulnerable = app.world().entity(player).get::<Invulnerable>().unwrap();
        assert!(invulnerable.secs > 0.0, "respawn grants invulnerability");

        let level_x = app.world().resource::<LevelClock>().distance - 10.0;
        assert!(
            !terrain.collides(level_x, pos.curr.y, TERRAIN_CRASH_RADIUS),
            "respawn at {pos:?} collides"
        );
    }

    #[test]
    fn last_life_game_over() {
        let mut app = test_app();
        app.insert_resource(Lives(1));

        hit(&mut app, Vec2::ZERO);
        tick(&mut app);
        app.update();

        assert_eq!(current(&app), AppState::GameOver);
        assert_eq!(app.world().resource::<Lives>().0, 0);
    }

    #[test]
    fn continue_resets_to_section() {
        let mut app = test_app();
        app.insert_resource(parse_level(DESERT).expect("desert.ron should parse"));
        app.insert_resource(LevelClock {
            t: 200.0,
            distance: 800.0,
            prev_t: 200.0,
            prev_distance: 800.0,
            speed: 4.0,
        });
        app.insert_resource(CurrentSection(3));

        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::GameOver);
        app.update();
        assert_eq!(current(&app), AppState::GameOver);

        app.insert_resource(Lives(1));
        app.insert_resource(Score {
            points: 999,
            multiplier: 4.0,
            ..default()
        });

        continue_game(app.world_mut());
        app.update();

        assert_eq!(current(&app), AppState::Playing);
        assert_eq!(app.world().resource::<Lives>().0, STARTING_LIVES);
        assert_eq!(app.world().resource::<Score>().points, 0);
        assert!((app.world().resource::<LevelClock>().t - 175.0).abs() < 1e-4);
    }

    fn player_count(app: &mut App) -> usize {
        app.world_mut()
            .query_filtered::<(), With<Player>>()
            .iter(app.world())
            .count()
    }

    #[test]
    fn pause_during_respawn_keeps_one_player() {
        let mut app = test_app();
        assert_eq!(player_count(&mut app), 1);

        hit(&mut app, Vec2::ZERO);
        tick(&mut app);
        app.update();
        assert_eq!(player_count(&mut app), 0, "the ship is down");

        // Pause and resume inside the respawn window (e.g. focus lost).
        for state in [AppState::Paused, AppState::Playing] {
            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(state);
            app.update();
        }

        for _ in 0..120 {
            tick(&mut app);
        }
        app.update();
        assert_eq!(player_count(&mut app), 1, "exactly one ship after respawn");
    }
}

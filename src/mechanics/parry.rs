//! The parry pulse: spend graze energy to turn nearby enemy bullets around.
//!
//! A parry is a short, costly defensive burst. Pressing `Action::Parry` with
//! enough [`GrazeMeter`] energy reflects every enemy bullet inside
//! [`PARRY_RADIUS`] back towards the nearest hostile, grants a brief
//! invulnerability window and starts a cooldown. The pulse keeps reflecting
//! bullets that enter the radius for the whole active window. Because the pulse runs in
//! [`GameSet::Input`], it resolves before collision in the same tick: a parry
//! pressed as a bullet arrives turns that bullet around instead of taking the
//! hit.
//!
//! [`reflect_bullets_in_radius`] is deliberately independent of the player so
//! the wingmen pulse in Task 11 can reuse the same reflection.

use bevy::prelude::*;
use bevy::time::Fixed;
use leafwing_input_manager::prelude::ActionState;

use crate::combat::{Bullet, Faction, Grazed, Hostile, Invulnerable};
use crate::core::{GameSet, InPlane, PlanePos};
use crate::input::Action;
use crate::mechanics::graze::GrazeMeter;
use crate::player::Player;

/// Graze energy consumed by one parry.
pub const PARRY_COST: f32 = 50.0;
/// Enemy bullets within this distance of the pulse centre are reflected.
pub const PARRY_RADIUS: f32 = 7.0;
/// How long the pulse stays active, in seconds.
pub const PARRY_ACTIVE_SECS: f32 = 3.0;
/// Invulnerability granted by a parry. Shorter than the active window: the
/// pulse turns bullets away, but rams and terrain still hurt.
pub const PARRY_INVULN_SECS: f32 = 0.3;
/// Cooldown after the active window ends, in seconds.
pub const PARRY_COOLDOWN_SECS: f32 = 0.6;
/// Reflected bullets travel this many times their incoming speed.
pub const REFLECT_SPEED_MULT: f32 = 1.5;
/// Damage a reflected bullet deals to hostiles.
pub const REFLECT_DAMAGE: i32 = 2;

/// Timing state of the parry pulse, counted down each fixed tick.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct ParryState {
    /// Seconds left in the active pulse window.
    pub active: f32,
    /// Seconds left before another parry may start.
    pub cooldown: f32,
}

/// Sent when a parry pulse fires successfully.
#[derive(Message, Debug, Clone, Copy)]
pub struct ParryFired {
    /// Centre of the pulse, for effects later.
    pub pos: Vec2,
}

/// Advances the parry timers by one fixed step.
pub fn tick_parry(st: &mut ParryState, dt: f32) {
    st.active = (st.active - dt).max(0.0);
    st.cooldown = (st.cooldown - dt).max(0.0);
}

/// Tries to spend a parry charge.
///
/// Returns `false` without touching `meter` or `st` when the meter holds less
/// than [`PARRY_COST`] or the cooldown is still running. On success the meter
/// is charged, the active window opens and the cooldown is set to the active
/// window plus [`PARRY_COOLDOWN_SECS`].
pub fn try_parry(meter: &mut GrazeMeter, st: &mut ParryState) -> bool {
    try_parry_costing(meter, st, PARRY_COST)
}

/// [`try_parry`] with a different meter cost.
pub fn try_parry_costing(meter: &mut GrazeMeter, st: &mut ParryState, cost: f32) -> bool {
    if meter.value < cost || st.cooldown > 0.0 {
        return false;
    }

    meter.value -= cost;
    st.active = PARRY_ACTIVE_SECS;
    st.cooldown = PARRY_ACTIVE_SECS + PARRY_COOLDOWN_SECS;
    true
}

/// Direction and speed for a reflected bullet.
///
/// A bullet with `nearest_enemy` set is aimed at that point; otherwise it is
/// sent straight back along `-vel`. The speed is always `|vel| ·
/// REFLECT_SPEED_MULT`, and a stationary bullet stays stationary.
pub fn reflect(bullet_pos: Vec2, vel: Vec2, nearest_enemy: Option<Vec2>) -> Vec2 {
    let speed = vel.length() * REFLECT_SPEED_MULT;
    if speed == 0.0 {
        return Vec2::ZERO;
    }

    let direction = match nearest_enemy {
        Some(target) if target.distance_squared(bullet_pos) > f32::EPSILON => {
            (target - bullet_pos).normalize()
        }
        // No enemy, or an enemy exactly on the bullet: bounce straight back.
        _ => -vel.normalize(),
    };

    direction * speed
}

/// The closest hostile position to `from`, if any.
pub fn nearest_hostile(from: Vec2, hostiles: impl IntoIterator<Item = Vec2>) -> Option<Vec2> {
    hostiles
        .into_iter()
        .min_by(|a, b| {
            a.distance_squared(from)
                .partial_cmp(&b.distance_squared(from))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// Reflects every enemy bullet within `radius` of `center`.
///
/// Reflected bullets become [`Faction::Player`] bullets with
/// [`REFLECT_DAMAGE`], lose their [`Grazed`] marker and are aimed at
/// `nearest_enemy` (falling back to bouncing them straight back). Returns the
/// number of bullets reflected.
///
/// `bullets` is a normal query over all bullets. The wingmen pulse in Task 11
/// calls this with its own centre and radius, so the reflection rules stay in
/// one place.
pub fn reflect_bullets_in_radius(
    center: Vec2,
    radius: f32,
    nearest_enemy: Option<Vec2>,
    bullets: &mut Query<(Entity, &mut Bullet, &PlanePos)>,
    commands: &mut Commands,
) -> usize {
    let radius_sq = radius * radius;
    let mut reflected = 0;

    for (entity, mut bullet, pos) in bullets.iter_mut() {
        if bullet.faction != Faction::Enemy {
            continue;
        }
        if pos.curr.distance_squared(center) > radius_sq {
            continue;
        }

        bullet.faction = Faction::Player;
        bullet.damage = REFLECT_DAMAGE;
        bullet.vel = reflect(pos.curr, bullet.vel, nearest_enemy);
        // A reflected mine is defused, or it would still burst into enemy
        // shots wherever it ends up.
        commands.entity(entity).remove::<(Grazed, crate::tactics::Fuse)>();
        reflected += 1;
    }

    reflected
}

/// Handles the player's parry input, reflection and invulnerability.
fn player_parry(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    mut meter: ResMut<GrazeMeter>,
    mut state: ResMut<ParryState>,
    mut fired: MessageWriter<ParryFired>,
    mut triggers: ResMut<crate::input::TriggerState>,
    mut bullets: Query<(Entity, &mut Bullet, &PlanePos)>,
    players: Query<
        (Entity, &ActionState<Action>, &PlanePos, Option<&Invulnerable>),
        With<Player>,
    >,
    hostiles: Query<&PlanePos, (With<Hostile>, With<InPlane>)>,
    perks: Option<Res<crate::mechanics::perks::Perks>>,
) {
    tick_parry(&mut state, time.delta_secs());
    let cost = perks.map_or(PARRY_COST, |perks| perks.parry_cost());

    let Some((entity, actions, pos, invulnerable)) = players.iter().next() else {
        return;
    };
    let pressed = actions.just_pressed(&Action::Parry) || std::mem::take(&mut triggers.parry_tapped);
    if pressed && try_parry_costing(&mut meter, &mut state, cost) {
        fired.write(ParryFired { pos: pos.curr });

        // Keep a longer existing invulnerability window; never shorten it.
        let secs =
            invulnerable.map_or(PARRY_INVULN_SECS, |inv| inv.secs.max(PARRY_INVULN_SECS));
        commands.entity(entity).insert(Invulnerable { secs });
    }
    if state.active <= 0.0 {
        return;
    }

    // While the pulse is active, every enemy shot that enters it is returned,
    // including missiles that were still outside the radius at the press.
    let target = nearest_hostile(pos.curr, hostiles.iter().map(|pos| pos.curr));
    reflect_bullets_in_radius(pos.curr, PARRY_RADIUS, target, &mut bullets, &mut commands);
}

/// Wires up the parry timers, input handling and reflection.
pub struct ParryPlugin;

impl Plugin for ParryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ParryState>()
            .add_message::<ParryFired>()
            .add_systems(FixedUpdate, player_parry.in_set(GameSet::Input));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::PlayerHit;
    use crate::core::{Collider, Depth};
    use crate::state::AppState;
    use bevy::state::app::StatesPlugin;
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

    fn player_pos(app: &mut App) -> Vec2 {
        let mut players = app.world_mut().query_filtered::<&PlanePos, With<Player>>();
        players
            .single(app.world())
            .expect("the player is spawned on entering Playing")
            .curr
    }

    fn press_parry(app: &mut App) {
        let mut players =
            app.world_mut()
                .query_filtered::<&mut ActionState<Action>, With<Player>>();
        let mut actions = players
            .single_mut(app.world_mut())
            .expect("the player is spawned on entering Playing");
        actions.press(&Action::Parry);
    }

    fn spawn_enemy_bullet(app: &mut App, pos: Vec2, vel: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                Bullet {
                    faction: Faction::Enemy,
                    vel,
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

    #[test]
    fn parry_defuses_a_reflected_mine() {
        use crate::tactics::{Fuse, FuseDef};
        let mut app = test_app();
        app.insert_resource(GrazeMeter { value: 100.0 });
        let at = player_pos(&mut app) + Vec2::new(2.0, 0.0);
        let mine = spawn_enemy_bullet(&mut app, at, Vec2::new(-1.0, 0.0));
        app.world_mut().entity_mut(mine).insert(Fuse::new(&FuseDef {
            secs: 0.3,
            burst: crate::combat::patterns::Pattern::Ring { count: 8, speed: 4.0, rotation_deg: 0.0 },
            bullet: crate::combat::BulletKind::Orb,
        }));

        press_parry(&mut app);
        tick(&mut app);
        assert_eq!(app.world().get::<Bullet>(mine).expect("reflected").faction, Faction::Player);
        assert!(app.world().get::<Fuse>(mine).is_none(), "the mine is defused");

        for _ in 0..60 {
            tick(&mut app);
        }
        let world = app.world_mut();
        let enemy_shots = world.query::<&Bullet>().iter(world).filter(|b| b.faction == Faction::Enemy).count();
        assert_eq!(enemy_shots, 0, "no burst of enemy shots");
    }

    #[test]
    fn parry_rejected_below_cost() {
        let mut meter = GrazeMeter { value: 49.9 };
        let mut state = ParryState::default();

        assert!(!try_parry(&mut meter, &mut state));
        assert_eq!(meter.value, 49.9);
        assert_eq!(state.active, 0.0);
        assert_eq!(state.cooldown, 0.0);
    }

    #[test]
    fn parry_spends_and_cools_down() {
        let mut meter = GrazeMeter { value: 100.0 };
        let mut state = ParryState::default();

        assert!(try_parry(&mut meter, &mut state));
        assert!(!try_parry(&mut meter, &mut state));
        assert_eq!(meter.value, 50.0);
        assert_eq!(state.active, PARRY_ACTIVE_SECS);
        assert_eq!(state.cooldown, PARRY_ACTIVE_SECS + PARRY_COOLDOWN_SECS);
    }

    #[test]
    fn two_charges_stored() {
        let mut meter = GrazeMeter { value: 100.0 };
        let mut state = ParryState::default();

        assert!(try_parry(&mut meter, &mut state));

        // Slightly more than the full active window plus cooldown.
        let steps = ((PARRY_ACTIVE_SECS + PARRY_COOLDOWN_SECS) / STEP).ceil() as usize + 2;
        for _ in 0..steps {
            tick_parry(&mut state, STEP);
        }
        assert_eq!(state.cooldown, 0.0);

        assert!(try_parry(&mut meter, &mut state));
        assert_eq!(meter.value, 0.0);
        assert!(!try_parry(&mut meter, &mut state), "only two charges");
    }

    #[test]
    fn reflect_aims_at_enemy() {
        let v = reflect(Vec2::ZERO, Vec2::new(-4.0, 0.0), Some(Vec2::new(0.0, 10.0)));
        assert!((v - Vec2::new(0.0, 6.0)).length() < 1e-4, "got {v:?}");
    }

    #[test]
    fn reflect_stationary_stays_stationary() {
        assert_eq!(reflect(Vec2::ZERO, Vec2::ZERO, Some(Vec2::new(0.0, 10.0))), Vec2::ZERO);
    }

    #[test]
    fn reflects_only_inside_radius() {
        let mut app = test_app();
        app.insert_resource(GrazeMeter { value: 100.0 });
        let center = player_pos(&mut app);

        let inside = spawn_enemy_bullet(
            &mut app,
            center + Vec2::new(PARRY_RADIUS - 0.1, 0.0),
            Vec2::ZERO,
        );
        let outside = spawn_enemy_bullet(
            &mut app,
            center + Vec2::new(PARRY_RADIUS + 0.5, 0.0),
            Vec2::ZERO,
        );

        press_parry(&mut app);
        tick(&mut app);

        assert_eq!(
            app.world().entity(inside).get::<Bullet>().unwrap().faction,
            Faction::Player
        );
        assert_eq!(
            app.world().entity(inside).get::<Bullet>().unwrap().damage,
            REFLECT_DAMAGE
        );
        assert_eq!(
            app.world().entity(outside).get::<Bullet>().unwrap().faction,
            Faction::Enemy
        );
    }

    #[test]
    fn active_pulse_catches_bullets_that_enter_later() {
        let mut app = test_app();
        app.insert_resource(GrazeMeter { value: 100.0 });
        let center = player_pos(&mut app);

        press_parry(&mut app);
        tick(&mut app);
        let late = spawn_enemy_bullet(&mut app, center + Vec2::new(PARRY_RADIUS - 0.5, 0.0), Vec2::ZERO);
        tick(&mut app);
        assert_eq!(
            app.world().entity(late).get::<Bullet>().unwrap().faction,
            Faction::Player,
            "a bullet entering during the active window is reflected"
        );

        let steps = (PARRY_ACTIVE_SECS / STEP).ceil() as usize + 1;
        for _ in 0..steps {
            tick(&mut app);
        }
        let after = spawn_enemy_bullet(&mut app, center + Vec2::new(PARRY_RADIUS - 0.5, 0.0), Vec2::ZERO);
        tick(&mut app);
        assert_eq!(
            app.world().entity(after).get::<Bullet>().unwrap().faction,
            Faction::Enemy,
            "the pulse ends with its active window"
        );
    }

    #[test]
    fn parry_same_tick_beats_hit() {
        let mut app = test_app();
        app.insert_resource(GrazeMeter { value: 100.0 });
        let center = player_pos(&mut app);

        // Fast enough to reach the player on the very next tick.
        let bullet = spawn_enemy_bullet(
            &mut app,
            center + Vec2::new(1.0, 0.0),
            Vec2::new(-120.0, 0.0),
        );

        press_parry(&mut app);
        tick(&mut app);

        assert_eq!(
            app.world().resource::<Messages<PlayerHit>>().len(),
            0,
            "the reflected bullet must not hit the player"
        );
        assert_eq!(
            app.world().entity(bullet).get::<Bullet>().unwrap().faction,
            Faction::Player,
            "the bullet is turned around before collision"
        );

        let player = {
            let mut players = app.world_mut().query_filtered::<Entity, With<Player>>();
            players.single(app.world()).expect("player still alive")
        };
        assert!(
            app.world().entity(player).get::<Invulnerable>().is_some(),
            "a successful parry grants invulnerability"
        );
    }
}

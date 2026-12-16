//! Fire control for commanded enemies: shots are only ever delayed (so that
//! a volley leaves on one beat), and may lead the target.
use super::VOLLEY_BEAT;
use crate::core::PLAY_HALF_W;
use bevy::prelude::*;

/// Time since the commander started, and whether this tick crossed a beat.
#[derive(Resource, Default)]
pub struct VolleyClock {
    pub t: f32,
    pub beat: bool,
}

/// Advances the clock; `beat` is true on the tick `t` crosses a multiple of
/// `VOLLEY_BEAT`.
pub(crate) fn tick_clock(mut commands: Commands, clock: Option<ResMut<VolleyClock>>, time: Res<Time<Fixed>>) {
    let Some(mut clock) = clock else {
        commands.insert_resource(VolleyClock::default());
        return;
    };
    let before = (clock.t / VOLLEY_BEAT).floor();
    clock.t += time.delta_secs();
    clock.beat = (clock.t / VOLLEY_BEAT).floor() > before;
}

/// Without orders the clock goes, so a new run starts at zero.
pub(crate) fn drop_clock(mut commands: Commands, clock: Option<Res<VolleyClock>>) {
    if clock.is_some() {
        commands.remove_resource::<VolleyClock>();
    }
}

/// True while a due shot should wait for the next beat: never longer than
/// `VOLLEY_BEAT` past its due time, and never when the enemy is at the left
/// edge of the field (a held shot could leave from outside it).
pub(crate) fn hold_shot(age: f32, due: f32, volley: bool, beat: bool, x: f32, radius: f32) -> bool {
    volley && !beat && age < due + VOLLEY_BEAT && x >= -PLAY_HALF_W + radius
}

/// Where to aim so that a shot of `shot_speed` meets a target moving at
/// `target_vel`; `lead` 0 aims at the target, 1 fully ahead of it.
pub(crate) fn aim_point(origin: Vec2, target: Vec2, target_vel: Vec2, shot_speed: f32, lead: f32) -> Vec2 {
    target + target_vel * lead * origin.distance(target) / shot_speed.max(0.1)
}

#[cfg(test)]
mod tests {
    use super::super::EnemyOrders;
    use super::*;
    use crate::ai::orders::{Order, Orders};
    use crate::combat::patterns::Pattern;
    use crate::combat::BulletKind;
    use crate::core::PlanePos;
    use crate::enemies::{Enemy, EnemyDef, FireDef, PathDef, spawn_enemy};
    use crate::player::Player;
    use crate::state::AppState;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::state::app::StatesPlugin;
    use std::time::Duration;

    #[test]
    fn volleys_hold_a_shot_at_most_one_beat() {
        assert!(hold_shot(2.0, 2.0, true, false, 5., 0.5));
        assert!(!hold_shot(2.0, 2.0, true, true, 5., 0.5));
        assert!(!hold_shot(3.0, 2.0, true, false, 5., 0.5), "never longer than VOLLEY_BEAT");
        assert!(!hold_shot(2.0, 2.0, false, false, 5., 0.5));
        assert!(!hold_shot(2.0, 2.0, true, false, -PLAY_HALF_W + 0.4, 0.5), "left of the field: on time");
        assert!(hold_shot(2.0, 2.0, true, false, -PLAY_HALF_W + 0.5, 0.5));
    }

    #[test]
    fn lead_aims_ahead_and_zero_lead_is_todays_aim() {
        let (o, t, v) = (Vec2::new(10., 0.), Vec2::new(-10., 0.), Vec2::new(0., 5.));
        assert_eq!(aim_point(o, t, v, 10., 0.), t);
        assert_eq!(aim_point(o, t, v, 10., 1.), Vec2::new(-10., 10.));
    }

    const STEP: f32 = 1. / 120.;

    fn tick(app: &mut App) {
        app.world_mut().resource_mut::<Time<Fixed>>().advance_by(Duration::from_secs_f32(STEP));
        app.world_mut().run_schedule(FixedUpdate);
    }

    fn drone(start_delay: f32) -> EnemyDef {
        EnemyDef {
            hp: 1,
            radius: 0.5,
            score: 100,
            path: PathDef::Straight { vel: Vec2::new(-0.1, 0.) },
            fire: Some(FireDef {
                pattern: Pattern::Aimed { count: 1, spread_deg: 0., speed: 5. },
                interval: 1.0,
                start_delay,
                bullet: BulletKind::Orb,
                fuse: None,
            }),
            drop: None,
            model: "enemy_drone".to_string(),
            captive: None,
            leap: None,
            dash: None,
            split: None,
            scale: 1.,
            tint: None,
            locust: None,
            stoop: None,
            snipe: None,
        }
    }

    /// Runs 3 s with two firing enemies; returns each one's shot ticks and totals.
    fn run(orders: Option<Orders>) -> (Vec<Vec<usize>>, Vec<u32>) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
        app.update();
        let ship = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
        app.world_mut().entity_mut(ship).insert(crate::combat::Invulnerable { secs: 100. });
        app.world_mut().get_mut::<PlanePos>(ship).unwrap().set(Vec2::new(-10., 0.));
        if let Some(orders) = orders {
            app.insert_resource(EnemyOrders(orders));
        }
        let spawn = |app: &mut App, delay: f32, y: f32| {
            let def = drone(delay);
            app.world_mut()
                .run_system_once(move |mut commands: Commands| spawn_enemy(&mut commands, "test", &def, Vec2::new(8., y)))
                .unwrap()
        };
        let ents = [spawn(&mut app, 0.2, 1.), spawn(&mut app, 0.6, -1.)];
        let mut fired = vec![vec![], vec![]];
        let mut last = [0u32; 2];
        for n in 0..(3. / STEP) as usize {
            tick(&mut app);
            for (i, e) in ents.iter().enumerate() {
                let shots = app.world().get::<Enemy>(*e).unwrap().shots;
                if shots > last[i] {
                    fired[i].push(n);
                    last[i] = shots;
                }
            }
        }
        (fired, last.to_vec())
    }

    #[test]
    fn an_enemy_at_the_left_edge_fires_on_time_despite_volleys() {
        use crate::core::PLAY_HALF_W;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
        app.update();
        let ship = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
        app.world_mut().entity_mut(ship).insert(crate::combat::Invulnerable { secs: 100. });
        app.world_mut().get_mut::<PlanePos>(ship).unwrap().set(Vec2::new(0., 8.));
        app.insert_resource(EnemyOrders(Orders { volley: true, ..Orders::default() }));
        let def = drone(0.2);
        let at = Vec2::new(-PLAY_HALF_W + 0.1, -3.);
        let enemy = app
            .world_mut()
            .run_system_once(move |mut commands: Commands| spawn_enemy(&mut commands, "test", &def, at))
            .unwrap();
        // Inside the field the shot waits for the beat; here it leaves on time.
        for _ in 0..(0.3 / STEP) as usize {
            tick(&mut app);
        }
        assert_eq!(app.world().get::<Enemy>(enemy).unwrap().shots, 1, "fired on time, not held");
    }

    #[test]
    fn commanded_enemies_never_fire_early_and_volley_together() {
        let (free, free_shots) = run(None);
        let orders = Orders { default: Order::Follow, volley: true, ..Orders::default() };
        let (held, held_shots) = run(Some(orders));
        let tick_of = |secs: f32| (secs / STEP) as usize;
        assert!(held[0][0] + 2 >= tick_of(0.2), "never before its scripted due time");
        assert!(held[1][0] + 2 >= tick_of(0.6));
        assert!(held[0][0] >= free[0][0] && held[1][0] >= free[1][0]);
        assert_eq!(held[0][0], held[1][0], "both first shots leave on the same tick: {held:?}");
        assert!(held_shots[0] <= free_shots[0] && held_shots[1] <= free_shots[1]);
    }
}

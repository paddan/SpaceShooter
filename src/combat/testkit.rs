//! Shared test helpers for combat: a running game, targets and damage totals.

use std::time::Duration;

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::Fixed;

use super::damage::{Dealt, Harm};
use super::hits::{HitMemory, OnHit, ShotHit, ShotLook};
use super::{Bullet, Damaged, EnemyKilled, Faction, Health, Hostile, ShotBlocker};
use crate::render::projectiles::ShotStyle;
use crate::core::{Collider, Depth, InPlane, PlanePos};
use crate::state::AppState;

/// One fixed tick.
pub(crate) const STEP: f32 = 1.0 / 120.0;

/// The whole game, in `Playing`.
pub(crate) fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
    app.init_resource::<super::BulletAssets>();
    app.update();
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
    app.update();
    app
}

/// Runs `ticks` fixed ticks of 1/120 s.
pub(crate) fn step(app: &mut App, ticks: u32) {
    for _ in 0..ticks {
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(STEP));
        app.world_mut().run_schedule(FixedUpdate);
    }
}

/// An in-plane hostile with `hp` and a hit radius.
pub(crate) fn hostile(app: &mut App, pos: Vec2, hp: i32, radius: f32) -> Entity {
    app.world_mut()
        .spawn((
            Health { hp, max: hp },
            Hostile,
            PlanePos::new(pos),
            Collider { radius },
            Depth(0.0),
            InPlane,
            Transform::from_xyz(pos.x, pos.y, 0.0),
        ))
        .id()
}

/// An in-plane shot blocker.
pub(crate) fn blocker(app: &mut App, pos: Vec2, radius: f32) -> Entity {
    app.world_mut()
        .spawn((
            ShotBlocker,
            PlanePos::new(pos),
            Collider { radius },
            Depth(0.0),
            InPlane,
            Transform::from_xyz(pos.x, pos.y, 0.0),
        ))
        .id()
}

/// A player shot (radius 0.12) that hits as `on_hit` says.
pub(crate) fn shot(app: &mut App, pos: Vec2, vel: Vec2, damage: i32, on_hit: OnHit) -> Entity {
    app.world_mut()
        .spawn((
            Bullet { faction: Faction::Player, vel, damage },
            PlanePos::new(pos),
            Collider { radius: 0.12 },
            Depth(0.0),
            InPlane,
            Transform::from_xyz(pos.x, pos.y, 0.0),
            ShotLook(ShotStyle::Feather),
            on_hit,
            HitMemory::default(),
        ))
        .id()
}

/// Shot hits written since the last call.
pub(crate) fn hits(app: &mut App) -> Vec<ShotHit> {
    app.world_mut().resource_mut::<Messages<ShotHit>>().drain().collect()
}

/// Deals `amount` to `target` through [`Harm`], as a weapon would.
pub(crate) fn harm(app: &mut App, target: Entity, amount: i32) -> Dealt {
    app.world_mut()
        .run_system_once_with(
            |In((target, amount)): In<(Entity, i32)>, mut harm: Harm| harm.deal(target, amount),
            (target, amount),
        )
        .expect("Harm runs")
}

/// Damage written since the last call.
pub(crate) fn damage(app: &mut App) -> i32 {
    app.world_mut()
        .resource_mut::<Messages<Damaged>>()
        .drain()
        .map(|hit| hit.amount)
        .sum()
}

/// Kills written since the last call.
pub(crate) fn kills(app: &mut App) -> Vec<EnemyKilled> {
    app.world_mut().resource_mut::<Messages<EnemyKilled>>().drain().collect()
}

/// Fires one volley of `ship`'s primary from the origin.
pub(crate) fn fire_ship(app: &mut App, ship: crate::fleet::Ship, overdrive: bool) {
    fire_volley(app, ship, 1, 1, overdrive);
}

/// Fires volley `number` of `ship`'s primary at weapon `level` from the
/// origin, and returns whether its muzzle flash is the strong one.
pub(crate) fn fire_volley(app: &mut App, ship: crate::fleet::Ship, level: u8, number: u32, overdrive: bool) -> bool {
    let trigger = super::fleet::Trigger {
        tier: crate::fleet::Ship::tier(level),
        number,
        overdrive,
        ..super::fleet::Trigger::at(Vec2::ZERO)
    };
    fire_trigger(app, ship, level, &trigger)
}

/// Fires `ship`'s primary at weapon `level` as `trigger` says.
pub(crate) fn fire_trigger(app: &mut App, ship: crate::fleet::Ship, level: u8, trigger: &super::fleet::Trigger) -> bool {
    let assets = app.world().resource::<super::BulletAssets>().clone();
    let guns = ship.guns(level, trigger.focused);
    let trigger = *trigger;
    let mut commands = app.world_mut().commands();
    let strong = super::fleet::emit(&mut commands, &assets, ship, &guns, &trigger);
    app.world_mut().flush();
    strong
}

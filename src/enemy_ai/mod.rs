//! The game side of the enemy commander: a leash of bounded freedom around
//! each controllable enemy's scripted path, moved every fixed tick towards
//! what the active orders want. The model side lives in `ai`.
use crate::ai::orders::Orders;
use crate::core::GameSet;
use crate::enemies::advance_enemies;
use bevy::prelude::*;

pub(crate) mod fire;
pub(crate) mod steer;

/// Longest distance an enemy may stray from its path, at aggression 1.
pub const LEASH: f32 = 3.0;
/// Fastest an offset may change, in units per second (the ship flies at 11).
pub const LEASH_SPEED: f32 = 6.0;
/// Longest a due shot may be held back so that volleys leave together.
pub const VOLLEY_BEAT: f32 = 1.0;
/// Height above or below the target that the flank orders hold.
pub const FLANK: f32 = 3.0;
/// Shots passing within this many units (plus the radius) are dodged...
pub const DODGE_RADIUS: f32 = 1.2;
/// ...when they get that close within this many seconds.
pub const DODGE_LOOKAHEAD: f32 = 0.4;

/// How far an enemy has strayed from its scripted path.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Leash {
    pub offset: Vec2,
}

/// Marks a set piece the commander must leave alone.
#[derive(Component, Debug, Clone, Copy)]
pub struct Scripted;

/// The orders in force. Its presence means a commander runs.
#[derive(Resource, Default, Clone)]
pub(crate) struct EnemyOrders(pub(crate) Orders);

/// Enemies that move as one under an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Group {
    Flock(u32),
    Swarm(u32),
    Solo(Entity),
}

impl Group {
    /// Even groups flank high and odd ones low under `pincer`.
    pub(crate) fn high(self) -> bool {
        match self {
            Group::Flock(id) | Group::Swarm(id) => id % 2 == 0,
            Group::Solo(entity) => entity.index_u32() % 2 == 0,
        }
    }
}

pub struct EnemyAiPlugin;

impl Plugin for EnemyAiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            (
                (steer::leash_enemies, steer::steer)
                    .chain()
                    .run_if(resource_exists::<EnemyOrders>),
                steer::release_leashes.run_if(resource_removed::<EnemyOrders>),
            )
                .in_set(GameSet::Movement)
                .before(advance_enemies),
        )
        .add_systems(
            FixedUpdate,
            (
                fire::tick_clock.run_if(resource_exists::<EnemyOrders>),
                fire::drop_clock.run_if(not(resource_exists::<EnemyOrders>)),
            )
                .in_set(GameSet::Input),
        );
    }
}

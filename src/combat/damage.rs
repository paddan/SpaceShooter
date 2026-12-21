//! One damage path for everything the player's weapons do.
//!
//! Bullets, chains, pops, wells, beams and burns all go through [`Harm`], so
//! shields, scripted deaths and kills behave the same whichever weapon lands.

use super::status::{Burning, Smoldered};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::{
    CaptiveKind, Damaged, DropKind, EnemyKilled, Health, Hostile, Invulnerable, ScoreValue,
    ScriptedDeath, ShotBlocker,
};
use crate::boss::Boss;
use crate::core::{Collider, InPlane, PlanePos, geom};
use crate::enemies::{EnemyBehaviour, SwarmMember};
use crate::enemy_ai::Scripted;

/// Largest radius a hostile can have and still be pulled or pushed around.
pub const LIGHT_RADIUS: f32 = 0.7;

/// What one call to [`Harm::deal`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dealt {
    /// No live, in-plane hostile to hurt.
    Ignored,
    /// The target is invulnerable: the hit lands but does no damage.
    Shielded,
    Wounded { left: i32 },
    /// The target reached 0 hp; `overkill` is the damage left over.
    Killed { overkill: i32 },
}

impl Dealt {
    /// Whether the hit landed on something, shield or not.
    pub fn landed(self) -> bool {
        self != Dealt::Ignored
    }
}

/// A live, in-plane hostile a weapon may aim at.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    pub entity: Entity,
    pub pos: Vec2,
    pub radius: f32,
    /// Small and free: no boss, no scripted path, so it may be pulled or pushed.
    pub light: bool,
}

type TargetData = (
    Entity,
    &'static PlanePos,
    &'static Collider,
    &'static mut Health,
    Has<Invulnerable>,
    Has<ScriptedDeath>,
    Has<InPlane>,
    Has<Boss>,
    Has<Scripted>,
);

type KillData = (
    Option<&'static DropKind>,
    Option<&'static CaptiveKind>,
    Option<&'static SwarmMember>,
    Option<&'static EnemyBehaviour>,
    Option<&'static ScoreValue>,
);

/// Damages hostiles the way the player's bullets always have.
#[derive(SystemParam)]
pub struct Harm<'w, 's> {
    commands: Commands<'w, 's>,
    hostiles: Query<'w, 's, TargetData, With<Hostile>>,
    loot: Query<'w, 's, KillData, With<Hostile>>,
    blockers: Query<'w, 's, (&'static PlanePos, &'static Collider), (With<ShotBlocker>, With<InPlane>)>,
    damaged: MessageWriter<'w, Damaged>,
    killed: MessageWriter<'w, EnemyKilled>,
    burning: Query<'w, 's, (), (With<Burning>, With<Hostile>)>,
    smoldered: MessageWriter<'w, Smoldered>,
}

impl Harm<'_, '_> {
    /// Takes `amount` hp from `target`. Writes [`Damaged`]; a kill also
    /// writes [`EnemyKilled`] and despawns the target, unless it dies on a
    /// script ([`ScriptedDeath`]), which then plays out its own ending.
    pub fn deal(&mut self, target: Entity, amount: i32) -> Dealt {
        let Ok((entity, pos, collider, mut health, invulnerable, scripted, in_plane, _, _)) =
            self.hostiles.get_mut(target)
        else {
            return Dealt::Ignored;
        };
        if !in_plane || health.hp <= 0 || amount <= 0 {
            return Dealt::Ignored;
        }
        if invulnerable {
            return Dealt::Shielded;
        }
        health.hp -= amount;
        self.damaged.write(Damaged { entity, amount });
        if health.hp > 0 {
            return Dealt::Wounded { left: health.hp };
        }
        let overkill = -health.hp;
        if !scripted {
            let (drop, captive, swarm, behaviour, score) = self.loot.get(entity).unwrap_or_default();
            self.killed.write(EnemyKilled {
                entity,
                pos: pos.curr,
                score: score.map_or(0, |value| value.0),
                drop: drop.and_then(|drop| drop.0),
                captive: captive.and_then(|captive| captive.0),
                swarm: swarm.map(|member| member.0),
                organic: behaviour.is_some_and(EnemyBehaviour::is_organic),
                radius: collider.radius,
            });
            if self.burning.contains(entity) {
                self.smoldered.write(Smoldered { pos: pos.curr });
            }
            self.commands.entity(entity).despawn();
        }
        Dealt::Killed { overkill }
    }

    /// Every live, in-plane hostile.
    pub fn targets(&self) -> Vec<Target> {
        self.hostiles
            .iter()
            .filter(|(_, _, _, health, _, _, in_plane, _, _)| *in_plane && health.hp > 0)
            .map(|(entity, pos, collider, _, _, scripted_death, _, boss, scripted)| Target {
                entity,
                pos: pos.curr,
                radius: collider.radius,
                light: collider.radius <= LIGHT_RADIUS && !boss && !scripted && !scripted_death,
            })
            .collect()
    }

    /// Whether the line from `from` to `to` crosses an in-plane shot blocker.
    pub fn blocked(&self, from: Vec2, to: Vec2) -> bool {
        self.blockers
            .iter()
            .any(|(pos, collider)| geom::swept_hit(from, to, 0.0, pos.curr, collider.radius))
    }

    /// Where along a sweep (0..=1) the first blocker is met, and its centre.
    pub fn first_block(&self, from: Vec2, to: Vec2, radius: f32) -> Option<(f32, Vec2)> {
        self.blockers
            .iter()
            .filter_map(|(pos, collider)| {
                geom::swept_contact(from, to, radius, pos.curr, collider.radius).map(|t| (t, pos.curr))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::testkit;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn harm_wounds_kills_once_and_reports_overkill() {
        let mut app = testkit::app();
        let a = testkit::hostile(&mut app, Vec2::new(5., 0.), 3, 0.5);
        assert_eq!(testkit::harm(&mut app, a, 2), Dealt::Wounded { left: 1 });
        assert_eq!(testkit::harm(&mut app, a, 4), Dealt::Killed { overkill: 3 });
        assert_eq!(testkit::harm(&mut app, a, 1), Dealt::Ignored);
        assert_eq!(testkit::kills(&mut app).len(), 1);
    }

    #[test]
    fn harm_respects_shields_scripted_deaths_and_the_plane() {
        let mut app = testkit::app();
        let shielded = testkit::hostile(&mut app, Vec2::ZERO, 3, 0.5);
        app.world_mut().entity_mut(shielded).insert(Invulnerable { secs: 1. });
        assert_eq!(testkit::harm(&mut app, shielded, 1), Dealt::Shielded);
        let scripted = testkit::hostile(&mut app, Vec2::X, 1, 0.5);
        app.world_mut().entity_mut(scripted).insert(ScriptedDeath);
        assert_eq!(testkit::harm(&mut app, scripted, 5), Dealt::Killed { overkill: 4 });
        assert!(testkit::kills(&mut app).is_empty());
        assert!(app.world().get_entity(scripted).is_ok());
        let away = testkit::hostile(&mut app, Vec2::Y, 3, 0.5);
        app.world_mut().entity_mut(away).remove::<InPlane>();
        assert_eq!(testkit::harm(&mut app, away, 1), Dealt::Ignored);
    }

    #[test]
    fn harm_sees_blockers_between_two_points() {
        let mut app = testkit::app();
        testkit::blocker(&mut app, Vec2::new(3., 0.), 0.5);
        let blocked = |app: &mut App, a, b| {
            app.world_mut()
                .run_system_once_with(|In((a, b)): In<(Vec2, Vec2)>, harm: Harm| harm.blocked(a, b), (a, b))
                .unwrap()
        };
        assert!(blocked(&mut app, Vec2::ZERO, Vec2::new(6., 0.)));
        assert!(!blocked(&mut app, Vec2::new(0., 2.), Vec2::new(6., 2.)));
    }
}

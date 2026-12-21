//! ARC: a lightning bolt that jumps from its target to the nearest others.

use bevy::prelude::*;

use super::{ModuleId, Volley};
use crate::audio::SoundCue;
use crate::combat::damage::{Dealt, Harm};
use crate::combat::hits::{OnHit, Range, ShotHit, spawn_styled_shot};
use crate::combat::{BulletAssets, BulletKind, BulletSpawn, Faction};
use crate::render::projectiles::ShotStyle;

pub const ARC_SPEED: f32 = 36.;
/// How far a bolt flies before it fizzles.
pub const ARC_RANGE: f32 = 14.;
pub const ARC_DAMAGE: i32 = 2;
/// Jumps from the struck target, 1 damage each.
pub const ARC_JUMPS: u8 = 3;
/// Longest jump, centre to centre.
pub const ARC_REACH: f32 = 5.5;
/// How long a jump's lightning stays drawn.
pub const ARC_LINK_SECS: f32 = 0.12;
const ARC_RADIUS: f32 = 0.14;
const JUMP_DAMAGE: i32 = 1;

/// One jump of lightning between two points, drawn while `secs` lasts.
#[derive(Component, Debug, Clone, Copy)]
pub struct ArcLink {
    pub from: Vec2,
    pub to: Vec2,
    pub secs: f32,
}

pub(super) fn fire(mut commands: Commands, assets: Res<BulletAssets>, mut volleys: MessageReader<Volley>) {
    for volley in volleys.read() {
        if !volley.fires(ModuleId::Arc) {
            continue;
        }
        let spawn = BulletSpawn {
            pos: volley.origin,
            vel: Vec2::X * ARC_SPEED,
            radius: ARC_RADIUS,
            damage: ARC_DAMAGE + volley.bonus,
            faction: Faction::Player,
            kind: BulletKind::Player,
        };
        let on_hit = OnHit { chain: ARC_JUMPS, ..default() };
        let id = spawn_styled_shot(&mut commands, &spawn, &assets, ShotStyle::ArcBolt, on_hit);
        commands.entity(id).insert(Range { left: ARC_RANGE });
    }
}

/// Each chaining hit jumps on to the nearest live hostile within reach that
/// the chain has not touched yet and no blocker hides, again and again.
pub(crate) fn chain_arcs(
    mut commands: Commands,
    mut hits: MessageReader<ShotHit>,
    mut harm: Harm,
    mut sound: MessageWriter<SoundCue>,
) {
    for hit in hits.read() {
        if hit.on_hit.chain == 0 || !matches!(hit.dealt, Dealt::Wounded { .. } | Dealt::Killed { .. }) {
            continue;
        }
        let mut touched = vec![hit.target];
        let mut at = harm.targets().iter().find(|t| t.entity == hit.target).map_or(hit.pos, |t| t.pos);
        let mut jumped = false;
        for _ in 0..hit.on_hit.chain {
            let next = harm
                .targets()
                .into_iter()
                .filter(|target| !touched.contains(&target.entity))
                .filter(|target| target.pos.distance(at) <= ARC_REACH)
                .filter(|target| !harm.blocked(at, target.pos))
                .min_by(|a, b| a.pos.distance_squared(at).total_cmp(&b.pos.distance_squared(at)));
            let Some(next) = next else {
                break;
            };
            harm.deal(next.entity, JUMP_DAMAGE);
            commands.spawn(ArcLink { from: at, to: next.pos, secs: ARC_LINK_SECS });
            touched.push(next.entity);
            at = next.pos;
            jumped = true;
        }
        if jumped {
            sound.write(SoundCue::ArcCrackle);
        }
    }
}

/// Fades the drawn jumps.
pub(crate) fn fade_links(mut commands: Commands, time: Res<Time>, mut links: Query<(Entity, &mut ArcLink)>) {
    for (entity, mut link) in &mut links {
        link.secs -= time.delta_secs();
        if link.secs <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{Damaged, testkit};
    use crate::core::InPlane;
    use crate::fleet::Ship;

    fn fire_arc(app: &mut App, origin: Vec2) {
        app.world_mut().write_message(Volley {
            number: 1,
            origin,
            modules: [Some(ModuleId::Arc), None],
            bonus: 0,
            ship: Ship::Phoenix,
            overdrive: false,
        });
    }

    fn damage_to(app: &mut App, targets: &[Entity]) -> Vec<i32> {
        let hits: Vec<Damaged> = app.world_mut().resource_mut::<Messages<Damaged>>().drain().collect();
        targets
            .iter()
            .map(|target| hits.iter().filter(|hit| hit.entity == *target).map(|hit| hit.amount).sum())
            .collect()
    }

    #[test]
    fn arc_jumps_to_the_three_nearest_unhit_hostiles_within_reach() {
        let mut app = testkit::app();
        let targets: Vec<Entity> = [(6., 0.), (8., 1.), (9., -1.), (10., 0.), (15., 0.)]
            .map(|(x, y)| testkit::hostile(&mut app, Vec2::new(x, y), 9, 0.5))
            .to_vec();
        fire_arc(&mut app, Vec2::ZERO);
        testkit::step(&mut app, 30);
        assert_eq!(damage_to(&mut app, &targets), [2, 1, 1, 1, 0]);
    }

    #[test]
    fn arc_never_jumps_through_a_blocker_or_out_of_plane() {
        let mut app = testkit::app();
        let first = testkit::hostile(&mut app, Vec2::new(6., 0.), 9, 0.5);
        let behind = testkit::hostile(&mut app, Vec2::new(8.5, 0.), 9, 0.5);
        testkit::blocker(&mut app, Vec2::new(7.3, 0.), 0.3);
        let away = testkit::hostile(&mut app, Vec2::new(6., 2.), 9, 0.5);
        app.world_mut().entity_mut(away).remove::<InPlane>();
        fire_arc(&mut app, Vec2::ZERO);
        testkit::step(&mut app, 30);
        assert_eq!(damage_to(&mut app, &[first, behind, away]), [2, 0, 0]);
    }

    #[test]
    fn arc_bolt_fizzles_after_fourteen_units() {
        let mut app = testkit::app();
        fire_arc(&mut app, Vec2::new(-12., 5.));
        let ticks = (ARC_RANGE / ARC_SPEED / testkit::STEP).ceil() as u32;
        let bolts = |app: &mut App| {
            let world = app.world_mut();
            world.query::<&crate::combat::hits::ShotLook>().iter(world).count()
        };
        testkit::step(&mut app, ticks - 3);
        assert_eq!(bolts(&mut app), 1);
        testkit::step(&mut app, 4);
        assert_eq!(bolts(&mut app), 0);
    }
}

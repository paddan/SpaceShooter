//! BLOOM: a slow seed that grows as it flies and bursts in a ring.

use bevy::prelude::*;
use bevy::time::Fixed;

use super::{ModuleId, Volley};
use crate::audio::SoundCue;
use crate::combat::damage::{Dealt, Harm};
use crate::combat::hits::{OnHit, ShotHit, spawn_styled_shot};
use crate::combat::{Bullet, BulletAssets, BulletKind, BulletSpawn, Faction};
use crate::core::Collider;
use crate::render::projectiles::ShotStyle;

pub const BLOOM_SPEED: f32 = 10.;
/// Seconds to grow from seed to full bloom.
pub const BLOOM_GROW_SECS: f32 = 1.0;
/// Hit radius as a seed and in full bloom.
pub const BLOOM_RADIUS: (f32, f32) = (0.15, 0.6);
/// Damage as a seed and in full bloom.
pub const BLOOM_DAMAGE: (i32, i32) = (2, 8);
/// The burst reaches this many times the bloom's radius.
pub const BLOOM_RING: f32 = 3.;
pub const BLOOM_RING_DAMAGE: i32 = 2;

/// A seed's age, and the HEAVY ROUNDS bonus it carries.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Growth {
    pub age: f32,
    pub bonus: i32,
}

pub(super) fn fire(mut commands: Commands, assets: Res<BulletAssets>, mut volleys: MessageReader<Volley>) {
    for volley in volleys.read() {
        if !volley.fires(ModuleId::Bloom) {
            continue;
        }
        let spawn = BulletSpawn {
            pos: volley.origin,
            vel: Vec2::X * BLOOM_SPEED,
            radius: BLOOM_RADIUS.0,
            damage: BLOOM_DAMAGE.0 + volley.bonus,
            faction: Faction::Player,
            kind: BulletKind::Player,
        };
        let on_hit = OnHit { pop: true, ..default() };
        let id = spawn_styled_shot(&mut commands, &spawn, &assets, ShotStyle::BloomSeed, on_hit);
        commands.entity(id).insert(Growth { age: 0.0, bonus: volley.bonus });
    }
}

/// Grows each seed: its hit radius, its look and its damage.
pub(crate) fn grow_seeds(time: Res<Time<Fixed>>, mut seeds: Query<(&mut Growth, &mut Bullet, &mut Collider, &mut Transform)>) {
    let dt = time.delta_secs();
    for (mut growth, mut bullet, mut collider, mut transform) in &mut seeds {
        growth.age += dt;
        let k = (growth.age / BLOOM_GROW_SECS).min(1.0);
        collider.radius = BLOOM_RADIUS.0 + (BLOOM_RADIUS.1 - BLOOM_RADIUS.0) * k;
        transform.scale = Vec3::splat(collider.radius);
        let damage = BLOOM_DAMAGE.0 as f32 + (BLOOM_DAMAGE.1 - BLOOM_DAMAGE.0) as f32 * k;
        bullet.damage = damage.round() as i32 + growth.bonus;
    }
}

/// A bloom that lands bursts: every other hostile the ring touches, with no
/// blocker in between, takes ring damage.
pub(crate) fn pop_blooms(mut hits: MessageReader<ShotHit>, mut harm: Harm, mut sound: MessageWriter<SoundCue>) {
    for hit in hits.read() {
        if !hit.on_hit.pop || hit.dealt == Dealt::Ignored {
            continue;
        }
        let ring = BLOOM_RING * hit.radius;
        for target in harm.targets() {
            if target.entity != hit.target
                && target.pos.distance(hit.pos) - target.radius <= ring
                && !harm.blocked(hit.pos, target.pos)
            {
                harm.deal(target.entity, BLOOM_RING_DAMAGE);
            }
        }
        sound.write(SoundCue::BloomPop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::hits::ShotLook;
    use crate::combat::{Bullet, Damaged, testkit};
    use crate::core::Collider;
    use crate::fleet::Ship;
    use crate::render::projectiles::ShotStyle;

    fn volley(number: u32, origin: Vec2) -> Volley {
        Volley { number, origin, modules: [Some(ModuleId::Bloom), None], bonus: 0, ship: Ship::Phoenix, overdrive: false }
    }

    fn seeds(app: &mut App) -> Vec<(f32, i32)> {
        let world = app.world_mut();
        world
            .query::<(&Bullet, &Collider, &ShotLook)>()
            .iter(world)
            .filter(|(_, _, look)| look.0 == ShotStyle::BloomSeed)
            .map(|(bullet, collider, _)| (collider.radius, bullet.damage))
            .collect()
    }

    fn damage_to(app: &mut App, targets: &[Entity]) -> Vec<i32> {
        let hits: Vec<Damaged> = app.world_mut().resource_mut::<Messages<Damaged>>().drain().collect();
        targets
            .iter()
            .map(|target| hits.iter().filter(|hit| hit.entity == *target).map(|hit| hit.amount).sum())
            .collect()
    }

    #[test]
    fn bloom_seed_grows_from_two_to_eight_damage_in_one_second() {
        let mut app = testkit::app();
        app.world_mut().write_message(volley(1, Vec2::new(-12., 5.)));
        testkit::step(&mut app, 1);
        let close = |(r, d): (f32, i32), (er, ed): (f32, i32)| (r - er).abs() < 0.01 && d == ed;
        assert!(close(seeds(&mut app)[0], (0.15, 2)), "{:?}", seeds(&mut app));
        testkit::step(&mut app, 60);
        assert!(close(seeds(&mut app)[0], (0.375, 5)), "{:?}", seeds(&mut app));
        testkit::step(&mut app, 84);
        assert!(close(seeds(&mut app)[0], (0.6, 8)), "{:?}", seeds(&mut app));
    }

    #[test]
    fn bloom_pops_on_first_hit_and_hurts_neighbours_in_the_ring() {
        let mut app = testkit::app();
        let a = testkit::hostile(&mut app, Vec2::new(10.5, 0.), 20, 0.5);
        let b = testkit::hostile(&mut app, Vec2::new(10.5, 1.2), 5, 0.5);
        let c = testkit::hostile(&mut app, Vec2::new(10.5, 2.5), 5, 0.5);
        app.world_mut().write_message(volley(1, Vec2::ZERO));
        testkit::step(&mut app, 150);
        assert_eq!(damage_to(&mut app, &[a, b, c]), [8, 2, 0]);
        assert!(seeds(&mut app).is_empty());
    }

    #[test]
    fn bloom_ring_stops_at_blockers() {
        let mut app = testkit::app();
        let a = testkit::hostile(&mut app, Vec2::new(10.5, 0.), 20, 0.5);
        let b = testkit::hostile(&mut app, Vec2::new(10.5, 1.4), 5, 0.5);
        testkit::blocker(&mut app, Vec2::new(10.0, 0.75), 0.2);
        app.world_mut().write_message(volley(1, Vec2::ZERO));
        testkit::step(&mut app, 150);
        assert_eq!(damage_to(&mut app, &[a, b]), [8, 0]);
    }

    #[test]
    fn bloom_fires_every_third_volley() {
        let mut app = testkit::app();
        let mut counts = Vec::new();
        for number in 1..=6 {
            app.world_mut().write_message(volley(number, Vec2::new(-12., 5.)));
            testkit::step(&mut app, 1);
            counts.push(seeds(&mut app).len());
        }
        assert_eq!(counts, [1, 1, 1, 2, 2, 2]);
    }
}

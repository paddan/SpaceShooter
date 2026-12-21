//! What happens to a player shot when it meets something: it stops, flies
//! on through, carries its leftover damage, or bounces.

use bevy::prelude::*;

use super::damage::Dealt;
use super::{BulletAssets, BulletSpawn, spawn_player_shot};
use crate::render::projectiles::ShotStyle;

/// How a player shot is drawn and which effects its hits set off.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShotLook(pub ShotStyle);

/// What a player shot does when it hits. The default stops at the first hit.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct OnHit {
    /// Hostiles it may still fly through.
    pub pierce: u8,
    /// A kill hands the leftover damage on to the next target.
    pub carry: bool,
    /// Times it may still bounce off a hull or a blocker.
    pub bounces: u8,
    /// Arc hops from the struck target.
    pub chain: u8,
    /// Bursts into a damaging ring.
    pub pop: bool,
    /// Sets the target burning.
    pub ignite: bool,
    /// Lights the target up for homing shots.
    pub mark: bool,
    /// Sprays shrapnel behind the target.
    pub shrapnel: bool,
    /// Knocks a light target back.
    pub stagger: bool,
    /// Extra damage against lit targets.
    pub lit_bonus: i32,
}

/// Targets this shot has already hit: a shot never hits the same one twice.
#[derive(Component, Debug, Default)]
pub struct HitMemory(pub Vec<Entity>);

/// What a shot does after one hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    Despawn,
    Continue,
    Reflect,
}

/// Decides a shot's fate after a hit dealt `dealt`, using up pierces and
/// bounces. A carried kill passes its overkill on as the new `damage`.
pub fn fate(on_hit: &mut OnHit, dealt: Dealt, damage: &mut i32) -> Fate {
    match dealt {
        Dealt::Ignored => Fate::Continue,
        Dealt::Shielded if on_hit.bounces > 0 => {
            on_hit.bounces -= 1;
            Fate::Reflect
        }
        Dealt::Shielded => Fate::Despawn,
        Dealt::Killed { overkill } if on_hit.carry && overkill > 0 => {
            *damage = overkill;
            Fate::Continue
        }
        _ if on_hit.pierce > 0 => {
            on_hit.pierce -= 1;
            Fate::Continue
        }
        _ if on_hit.bounces > 0 => {
            on_hit.bounces -= 1;
            Fate::Reflect
        }
        _ => Fate::Despawn,
    }
}

/// A player shot struck a hostile.
#[derive(Message, Debug, Clone, Copy)]
pub struct ShotHit {
    pub pos: Vec2,
    pub dir: Vec2,
    pub target: Entity,
    pub style: Option<ShotStyle>,
    pub dealt: Dealt,
    pub damage: i32,
    /// The shot's effects as they were when it hit.
    pub on_hit: OnHit,
    pub radius: f32,
}

/// The player fired a shot of `style` (the muzzle flash and its sound).
#[derive(Message, Debug, Clone, Copy)]
pub struct ShotFired {
    pub style: ShotStyle,
    pub pos: Vec2,
    pub dir: Vec2,
    pub strong: bool,
}

/// A player shot bounced at `pos` off a surface facing `normal`.
#[derive(Message, Debug, Clone, Copy)]
pub struct Bounced {
    pub pos: Vec2,
    pub normal: Vec2,
    pub style: ShotStyle,
}

/// Distance a shot may still fly.
#[derive(Component, Debug, Clone, Copy)]
pub struct Range {
    pub left: f32,
}

/// Removes shots that have flown their range.
pub fn expire_ranges(
    mut commands: Commands,
    mut shots: Query<(Entity, &mut Range, &crate::core::PlanePos)>,
) {
    for (entity, mut range, pos) in &mut shots {
        range.left -= pos.curr.distance(pos.prev);
        if range.left <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// A shot fired during Overdrive: it runs hotter.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Overdriven;

/// Spawns a player shot drawn in `style` that hits as `on_hit` says.
pub fn spawn_styled_shot(
    commands: &mut Commands,
    spawn: &BulletSpawn,
    assets: &BulletAssets,
    style: ShotStyle,
    on_hit: OnHit,
) -> Entity {
    let entity = spawn_player_shot(commands, spawn, assets, style);
    commands.entity(entity).insert((ShotLook(style), on_hit, HitMemory::default()));
    entity
}

#[cfg(test)]
mod tests {

    #[test]
    fn final_review_disc_bounces_off_a_blocker_once_and_flies_away() {
        use crate::combat::testkit;
        for i in 0..24 {
            let mut app = testkit::app();
            let angle = -0.6 + 0.05 * i as f32;
            let centre = Vec2::new(3.1 + 0.013 * i as f32, 0.07 * i as f32 - 0.8);
            testkit::blocker(&mut app, centre, 0.5);
            let dir = Vec2::from_angle(angle);
            let start = centre - dir * 3.0;
            let id = testkit::shot(&mut app, start, dir * 30.0, 1, OnHit { bounces: 3, ..default() });
            testkit::step(&mut app, 20);
            let bounces = app.world_mut().resource_mut::<Messages<Bounced>>().drain().count();
            assert!(app.world().get_entity(id).is_ok(), "case {i}: the disc survives its bounce");
            assert_eq!(bounces, 1, "case {i}: one bounce, not a stutter");
        }
    }

    #[test]
    fn final_review_range_reaches_its_full_length() {
        use crate::combat::testkit;
        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, Vec2::new(2.5 + 0.12 + 0.3 - 0.02, 0.), 9, 0.3);
        let id = testkit::shot(&mut app, Vec2::ZERO, Vec2::new(30., 0.), 1, OnHit::default());
        app.world_mut().entity_mut(id).insert(Range { left: 2.5 });
        testkit::step(&mut app, 20);
        assert_eq!(testkit::damage(&mut app), 1, "a shot hits within its last step");
        let _ = target;
    }

    #[test]
    fn final_review_shields_stop_statuses_and_splinters() {
        use crate::combat::{Invulnerable, testkit};
        for on_hit in [OnHit { ignite: true, ..default() }, OnHit { mark: true, ..default() }, OnHit { shrapnel: true, ..default() }] {
            let mut app = testkit::app();
            let target = testkit::hostile(&mut app, Vec2::new(2., 0.), 9, 0.5);
            app.world_mut().entity_mut(target).insert(Invulnerable { secs: 0.3 });
            testkit::shot(&mut app, Vec2::ZERO, Vec2::new(30., 0.), 1, on_hit);
            testkit::step(&mut app, 120);
            assert!(app.world().get::<crate::combat::status::Burning>(target).is_none(), "{on_hit:?}");
            assert!(app.world().get::<crate::combat::status::Lit>(target).is_none(), "{on_hit:?}");
            assert_eq!(testkit::damage(&mut app), 0, "{on_hit:?}: a shield lets nothing through");
            let world = app.world_mut();
            let splinters = world.query::<&ShotLook>().iter(world).filter(|l| l.0 == ShotStyle::Shrapnel).count();
            assert_eq!(splinters, 0, "{on_hit:?}");
        }
    }
    use super::*;
    use crate::combat::{Bullet, testkit};

    #[test]
    fn fate_follows_carry_then_pierce_then_bounce() {
        let (mut on, mut d) = (OnHit { pierce: 1, ..default() }, 1);
        assert_eq!(fate(&mut on, Dealt::Wounded { left: 2 }, &mut d), Fate::Continue);
        assert_eq!(fate(&mut on, Dealt::Wounded { left: 2 }, &mut d), Fate::Despawn);
        let (mut on, mut d) = (OnHit { carry: true, ..default() }, 4);
        assert_eq!(fate(&mut on, Dealt::Killed { overkill: 3 }, &mut d), Fate::Continue);
        assert_eq!(d, 3);
        assert_eq!(fate(&mut on, Dealt::Killed { overkill: 0 }, &mut d), Fate::Despawn);
        let (mut on, mut d) = (OnHit { bounces: 1, ..default() }, 1);
        assert_eq!(fate(&mut on, Dealt::Shielded, &mut d), Fate::Reflect);
        assert_eq!(fate(&mut OnHit::default(), Dealt::Ignored, &mut d), Fate::Continue);
    }

    #[test]
    fn piercing_shot_hits_targets_in_path_order_and_never_twice() {
        let mut app = testkit::app();
        let far = testkit::hostile(&mut app, Vec2::new(4., 0.), 5, 0.5);
        let near = testkit::hostile(&mut app, Vec2::new(2., 0.), 5, 0.5);
        testkit::shot(&mut app, Vec2::ZERO, Vec2::new(600., 0.), 1, OnHit { pierce: 3, ..default() });
        testkit::step(&mut app, 2);
        let hits: Vec<_> = testkit::hits(&mut app).iter().map(|h| h.target).collect();
        assert_eq!(hits, vec![near, far]);
    }

    #[test]
    fn reflected_shot_turns_away_from_the_hull() {
        let mut app = testkit::app();
        testkit::hostile(&mut app, Vec2::new(2., 0.), 5, 0.5);
        let s = testkit::shot(&mut app, Vec2::new(1.2, 0.), Vec2::new(40., 0.), 1, OnHit { bounces: 1, ..default() });
        testkit::step(&mut app, 3);
        assert!(app.world().get::<Bullet>(s).unwrap().vel.x < 0.);
    }

    #[test]
    fn shots_without_on_hit_still_hit_once() {
        let mut app = testkit::app();
        testkit::hostile(&mut app, Vec2::new(2., 0.), 5, 0.5);
        testkit::hostile(&mut app, Vec2::new(3., 0.), 5, 0.5);
        let id = testkit::shot(&mut app, Vec2::ZERO, Vec2::new(600., 0.), 1, OnHit::default());
        app.world_mut().entity_mut(id).remove::<(OnHit, HitMemory, ShotLook)>();
        testkit::step(&mut app, 2);
        assert_eq!(testkit::damage(&mut app), 1);
        assert!(app.world().get_entity(id).is_err());
    }

    #[test]
    fn range_runs_out() {
        let mut app = testkit::app();
        let id = testkit::shot(&mut app, Vec2::new(-8., 5.), Vec2::new(40., 0.), 1, OnHit::default());
        app.world_mut().entity_mut(id).insert(Range { left: 1.0 });
        testkit::step(&mut app, 4);
        assert!(app.world().get_entity(id).is_err());
    }
}

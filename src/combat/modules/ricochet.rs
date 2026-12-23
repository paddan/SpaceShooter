//! RICOCHET: spinning star discs that bounce off the ground, cave roofs and
//! hulls.

use bevy::prelude::*;
use bevy::time::Fixed;

use super::{ModuleId, Volley};
use crate::combat::hits::{Bounced, OnHit, ShotLook, spawn_styled_shot};
use crate::combat::{Bullet, BulletAssets, BulletKind, BulletSpawn, Faction};
use crate::core::{Collider, PLAY_HALF_H, PlanePos};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::render::projectiles::ShotStyle;

/// Each disc leaves this far above or below straight ahead.
pub const RICOCHET_ANGLE_DEG: f32 = 40.;
pub const RICOCHET_SPEED: f32 = 30.;
pub const RICOCHET_RADIUS: f32 = 0.16;
/// Bounces a disc has before the next touch ends it.
pub const RICOCHET_BOUNCES: u8 = 3;
/// How fast a disc spins, in radians per second.
pub const RICOCHET_SPIN: f32 = 14.;

/// A disc's spin angle about the view axis.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Spin(pub f32);

pub(super) fn fire(mut commands: Commands, assets: Res<BulletAssets>, mut volleys: MessageReader<Volley>) {
    for volley in volleys.read() {
        if !volley.fires(ModuleId::Ricochet) {
            continue;
        }
        for sign in [1.0, -1.0] {
            let spawn = BulletSpawn {
                pos: volley.origin,
                vel: Vec2::from_angle(sign * RICOCHET_ANGLE_DEG.to_radians()) * RICOCHET_SPEED,
                radius: RICOCHET_RADIUS,
                damage: 1 + volley.bonus,
                faction: Faction::Player,
                kind: BulletKind::Player,
            };
            let on_hit = OnHit { bounces: RICOCHET_BOUNCES, ..default() };
            let id = spawn_styled_shot(&mut commands, &spawn, &assets, ShotStyle::StarDisc, on_hit);
            commands.entity(id).insert(Spin(0.0));
        }
    }
}

/// Discs touching terrain bounce back, out of the contact, while they have
/// bounces left; otherwise they stop. The edge of the picture is no wall: a
/// disc that reaches it flies on out. Bounces are silent, since a volley makes
/// many of them.
#[allow(clippy::type_complexity)]
pub(crate) fn bounce_off_world(
    mut commands: Commands,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    mut discs: Query<(Entity, &mut Bullet, &mut PlanePos, &Collider, &mut OnHit, &ShotLook)>,
    mut bounced: MessageWriter<Bounced>,
) {
    let Some(terrain) = terrain else {
        return;
    };
    let distance = clock.map_or(0.0, |clock| clock.distance);
    for (entity, mut bullet, mut pos, collider, mut on_hit, look) in &mut discs {
        if look.0 != ShotStyle::StarDisc {
            continue;
        }
        let r = collider.radius;
        let level_x = distance + pos.curr.x;
        // Rock outside the picture would look like a bounce off the sky.
        if pos.curr.y.abs() > PLAY_HALF_H - r || !terrain.collides(level_x, pos.curr.y, r) {
            continue;
        }
        // Ground below frees the disc when it rises; a ceiling when it sinks.
        let normal = if terrain.collides(level_x, pos.curr.y + 2.0 * r, r) { Vec2::NEG_Y } else { Vec2::Y };
        if on_hit.bounces == 0 {
            commands.entity(entity).despawn();
            continue;
        }
        on_hit.bounces -= 1;
        bullet.vel.y = normal.y * bullet.vel.y.abs().max(0.25 * bullet.vel.length());
        for _ in 0..40 {
            if !terrain.collides(level_x, pos.curr.y, r) {
                break;
            }
            pos.curr.y += normal.y * 0.05;
        }
        bounced.write(Bounced { pos: pos.curr, normal, style: look.0 });
    }
}

/// Turns each disc about the view axis; runs after the shots face their flight.
pub(crate) fn spin_discs(time: Res<Time<Fixed>>, mut discs: Query<(&mut Spin, &mut Transform)>) {
    let dt = time.delta_secs();
    for (mut spin, mut transform) in &mut discs {
        spin.0 = (spin.0 + RICOCHET_SPIN * dt) % std::f32::consts::TAU;
        transform.rotation = Quat::from_rotation_z(spin.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::hits::{OnHit, ShotLook};
    use crate::combat::modules::Volley;
    use crate::combat::{Bullet, testkit};
    use crate::core::PlanePos;
    use crate::fleet::Ship;
    use crate::level::data::{CeilingSpan, TerrainDef};
    use crate::level::terrain::TerrainProfile;
    use crate::level::timeline::LevelClock;
    use crate::render::projectiles::ShotStyle;

    fn volley(number: u32) -> Volley {
        Volley {
            number,
            origin: Vec2::new(-10.0, 0.0),
            modules: [Some(ModuleId::Ricochet), None],
            bonus: 0,
            ship: Ship::Phoenix,
            overdrive: false,
        }
    }

    fn discs(app: &mut App) -> Vec<Vec2> {
        let world = app.world_mut();
        world
            .query::<(&Bullet, &ShotLook)>()
            .iter(world)
            .filter(|(_, look)| look.0 == ShotStyle::StarDisc)
            .map(|(bullet, _)| bullet.vel)
            .collect()
    }

    fn disc(app: &mut App, pos: Vec2, vel: Vec2) -> Entity {
        let id = testkit::shot(app, pos, vel, 1, OnHit { bounces: RICOCHET_BOUNCES, ..default() });
        app.world_mut().entity_mut(id).insert(ShotLook(ShotStyle::StarDisc));
        id
    }

    #[test]
    fn ricochet_fires_two_discs_at_its_angle_every_second_volley() {
        let mut app = testkit::app();
        app.world_mut().write_message(volley(1));
        testkit::step(&mut app, 1);
        let mut angles: Vec<f32> = discs(&mut app).iter().map(|v| v.to_angle().to_degrees()).collect();
        angles.sort_by(f32::total_cmp);
        assert_eq!(angles.len(), 2);
        assert!((angles[0] + RICOCHET_ANGLE_DEG).abs() < 0.01 && (angles[1] - RICOCHET_ANGLE_DEG).abs() < 0.01);
        app.world_mut().write_message(volley(2));
        testkit::step(&mut app, 1);
        assert_eq!(discs(&mut app).len(), 2);
    }

    /// Flat ground at y -8, with a cave roof at `roof` if there is one.
    fn cave(app: &mut App, roof: Option<f32>) {
        let ceiling = roof.map(|y| CeilingSpan { points: vec![(-100.0, y), (100.0, y)] });
        app.insert_resource(TerrainProfile::from_def(&TerrainDef {
            ground: vec![(-100.0, -8.0), (100.0, -8.0)],
            ceiling: ceiling.into_iter().collect(),
        }));
        app.insert_resource(LevelClock::default());
    }

    /// Steps until the disc is gone and counts how often it turned.
    fn turns(app: &mut App, id: Entity) -> usize {
        let mut turns = 0;
        let mut last = app.world().get::<Bullet>(id).unwrap().vel.y;
        for _ in 0..400 {
            testkit::step(app, 1);
            let Some(bullet) = app.world().get::<Bullet>(id) else {
                return turns;
            };
            turns += usize::from(bullet.vel.y.signum() != last.signum());
            last = bullet.vel.y;
        }
        panic!("the disc never left");
    }

    #[test]
    fn ricochet_flies_out_through_the_sky() {
        let mut app = testkit::app();
        cave(&mut app, None);
        let id = disc(&mut app, Vec2::new(0.0, 6.0), Vec2::new(0.0, 30.0));
        assert_eq!(turns(&mut app, id), 0);
        // A roof above the picture is still sky to the player.
        cave(&mut app, Some(9.4));
        let id = disc(&mut app, Vec2::new(0.0, 6.0), Vec2::new(0.0, 30.0));
        assert_eq!(turns(&mut app, id), 0);
    }

    #[test]
    fn ricochet_flies_out_below_where_there_is_no_ground() {
        let mut app = testkit::app();
        let id = disc(&mut app, Vec2::new(0.0, -6.0), Vec2::new(0.0, -30.0));
        assert_eq!(turns(&mut app, id), 0);
    }

    #[test]
    fn ricochet_bounces_once_off_the_ground_under_an_open_sky() {
        let mut app = testkit::app();
        cave(&mut app, None);
        let id = disc(&mut app, Vec2::new(0.0, -6.0), Vec2::new(0.0, -30.0));
        assert_eq!(turns(&mut app, id), 1);
    }

    #[test]
    fn ricochet_bounces_three_times_in_a_cave_then_dies() {
        let mut app = testkit::app();
        cave(&mut app, Some(3.0));
        let id = disc(&mut app, Vec2::new(0.0, 2.0), Vec2::new(0.0, 30.0));
        testkit::step(&mut app, 5);
        assert!(app.world().get::<Bullet>(id).unwrap().vel.y < 0.0);
        assert_eq!(app.world().get::<OnHit>(id).unwrap().bounces, 2);
        let y = app.world().get::<PlanePos>(id).unwrap().curr.y;
        assert!(y < 3.0 - RICOCHET_RADIUS * 0.5 && y > 2.0, "{y}");
        assert_eq!(turns(&mut app, id), 2, "the next touch ends it");
    }

    #[test]
    fn ricochet_glances_off_a_hull_into_a_second_target() {
        let mut app = testkit::app();
        let a = testkit::hostile(&mut app, Vec2::new(2.0, 0.3), 5, 0.5);
        let b = testkit::hostile(&mut app, Vec2::new(0.24, -1.62), 5, 0.5);
        disc(&mut app, Vec2::ZERO, Vec2::new(30.0, 0.0));
        testkit::step(&mut app, 30);
        let hit: Vec<Entity> = testkit::hits(&mut app).iter().map(|h| h.target).collect();
        assert_eq!(hit, vec![a, b]);
    }
}

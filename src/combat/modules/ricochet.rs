//! RICOCHET: spinning star discs that bounce off terrain, the field's edges
//! and hulls.

use bevy::prelude::*;
use bevy::time::Fixed;

use super::{ModuleId, Volley};
use crate::audio::SoundCue;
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

/// Discs touching terrain or the top or bottom of the field bounce back,
/// out of the contact, while they have bounces left; otherwise they stop.
#[allow(clippy::type_complexity)]
pub(crate) fn bounce_off_world(
    mut commands: Commands,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    mut discs: Query<(Entity, &mut Bullet, &mut PlanePos, &Collider, &mut OnHit, &ShotLook)>,
    mut bounced: MessageWriter<Bounced>,
    mut sound: MessageWriter<SoundCue>,
) {
    let distance = clock.map_or(0.0, |clock| clock.distance);
    for (entity, mut bullet, mut pos, collider, mut on_hit, look) in &mut discs {
        if look.0 != ShotStyle::StarDisc {
            continue;
        }
        let r = collider.radius;
        let edge = PLAY_HALF_H - r;
        let level_x = distance + pos.curr.x;
        let rock = terrain.as_ref().is_some_and(|terrain| terrain.collides(level_x, pos.curr.y, r));
        let normal = if pos.curr.y > edge {
            Vec2::NEG_Y
        } else if pos.curr.y < -edge {
            Vec2::Y
        } else if rock {
            let terrain = terrain.as_ref().expect("rock implies terrain");
            // Ground below frees the disc when it rises; a ceiling when it sinks.
            if !terrain.collides(level_x, pos.curr.y + 2.0 * r, r) {
                Vec2::Y
            } else {
                Vec2::NEG_Y
            }
        } else {
            continue;
        };
        if on_hit.bounces == 0 {
            commands.entity(entity).despawn();
            continue;
        }
        on_hit.bounces -= 1;
        bullet.vel.y = normal.y * bullet.vel.y.abs().max(0.25 * bullet.vel.length());
        let mut y = pos.curr.y.clamp(-edge, edge);
        if let Some(terrain) = terrain.as_ref() {
            for _ in 0..40 {
                if !terrain.collides(level_x, y, r) {
                    break;
                }
                y += normal.y * 0.05;
            }
        }
        pos.curr.y = y;
        bounced.write(Bounced { pos: pos.curr, normal, style: look.0 });
        sound.write(SoundCue::RicochetPing);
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

    #[test]
    fn ricochet_bounces_off_the_field_edge_three_times_then_dies() {
        let mut app = testkit::app();
        let id = disc(&mut app, Vec2::new(0.0, 8.5), Vec2::new(0.0, 30.0));
        testkit::step(&mut app, 3);
        assert!(app.world().get::<Bullet>(id).unwrap().vel.y < 0.0);
        assert_eq!(app.world().get::<OnHit>(id).unwrap().bounces, 2);
        let mut touches = 1;
        let mut last = -1.0_f32;
        for _ in 0..400 {
            testkit::step(&mut app, 1);
            let Some(bullet) = app.world().get::<Bullet>(id) else {
                touches += 1;
                break;
            };
            if bullet.vel.y.signum() != last.signum() {
                touches += 1;
                last = bullet.vel.y;
            }
        }
        assert_eq!(touches, 4, "three bounces, then the fourth touch ends it");
        assert!(app.world().get_entity(id).is_err());
    }

    #[test]
    fn ricochet_bounces_off_terrain() {
        let mut app = testkit::app();
        app.insert_resource(TerrainProfile::from_def(&TerrainDef {
            ground: vec![(-100.0, -8.0), (100.0, -8.0)],
            ceiling: vec![CeilingSpan { points: vec![(-100.0, 3.0), (100.0, 3.0)] }],
        }));
        app.insert_resource(LevelClock::default());
        let id = disc(&mut app, Vec2::new(0.0, 2.0), Vec2::new(0.0, 30.0));
        testkit::step(&mut app, 5);
        assert!(app.world().get::<Bullet>(id).unwrap().vel.y < 0.0);
        let y = app.world().get::<PlanePos>(id).unwrap().curr.y;
        assert!(y < 3.0 - RICOCHET_RADIUS * 0.5 && y > 2.0, "{y}");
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

//! Primary emitters replace Pulse. The two optional modules still follow
//! their own spread patterns and share the selected ship's projectile design.
use super::*;
use crate::{fleet::Ship, render::projectiles::ShotStyle};

#[derive(Component)]
pub(super) struct Wave {
    phase: f32,
    side: f32,
}

pub(super) fn oscillate(time: Res<Time<Fixed>>, mut waves: Query<(&mut Wave, &mut Bullet)>) {
    let dt = time.delta_secs();
    if dt == 0. {
        return;
    }
    for (mut wave, mut bullet) in &mut waves {
        let start = wave.phase;
        wave.phase += dt * 16.;
        bullet.vel.y = wave.side * 0.88 * (wave.phase.sin() - start.sin()) / dt;
    }
}

pub(super) fn emit(
    commands: &mut Commands,
    assets: &BulletAssets,
    ship: Ship,
    level: &weapons::WeaponLevel,
    origin: Vec2,
    guns: &crate::fleet::Guns,
    bonus: i32,
    side: f32,
) {
    let style = ShotStyle::for_ship(ship);
    for (module, mut shot) in weapons::player_volley(level, origin) {
        shot.vel *= guns.speed;
        shot.damage += bonus;
        if bonus > 0 {
            shot.radius *= 1.2;
        }
        if module != 1 {
            spawn_player_shot(commands, &shot, assets, style);
            continue;
        }
        shot.damage += guns.pulse_bonus;
        match ship {
            Ship::Phoenix => {
                for sign in [-1., 1.] {
                    let mut flare = shot;
                    flare.pos.y += sign * 0.43;
                    flare.vel.y = -sign * 1.52;
                    spawn_player_shot(commands, &flare, assets, style);
                }
            }
            Ship::Manta => {
                for sign in [-1., 1.] {
                    let id = spawn_player_shot(commands, &shot, assets, style);
                    commands.entity(id).insert(Wave {
                        phase: 0.,
                        side: sign,
                    });
                }
            }
            Ship::Peregrine => {
                shot.pos.y += side * 0.18;
                spawn_player_shot(commands, &shot, assets, style);
            }
            Ship::Valkyrie => {
                shot.radius *= 1.85;
                spawn_player_shot(commands, &shot, assets, style);
            }
            Ship::Dragonfly => {
                shot.vel.y = side * 5.;
                let id = spawn_player_shot(commands, &shot, assets, style);
                commands.entity(id).insert(Homing {
                    turn_rate: guns.tracking,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primary_shots_are_distinct_before_any_pickups() {
        for ship in Ship::ALL {
            let mut world = World::new();
            emit(
                &mut world.commands(),
                &BulletAssets::default(),
                ship,
                &weapons::WeaponLevel::default(),
                Vec2::ZERO,
                &ship.guns(1, false),
                0,
                -1.,
            );
            world.flush();
            let mut q = world.query::<(&Bullet, &PlanePos, Has<Wave>, Has<Homing>, &Collider)>();
            let shots: Vec<_> = q.iter(&world).collect();
            let (bullet, p, wave, homing, r) = shots[0];
            assert_eq!(
                shots.len(),
                if matches!(ship, Ship::Phoenix | Ship::Manta) {
                    2
                } else {
                    1
                }
            );
            assert_eq!(homing, ship == Ship::Dragonfly);
            assert_eq!(wave, ship == Ship::Manta);
            match ship {
                Ship::Phoenix => {
                    assert!(p.curr.y * bullet.vel.y < 0.);
                    assert_eq!(bullet.vel.y, -shots[1].0.vel.y);
                }
                Ship::Peregrine => assert!(bullet.vel.x > weapons::BULLET_SPEED && p.curr.y < 0.),
                Ship::Valkyrie => assert!(bullet.damage == 2 && r.radius > weapons::BULLET_RADIUS),
                Ship::Dragonfly => assert!(bullet.vel.y < 0.),
                Ship::Manta => {
                    let mut time = Time::<Fixed>::default();
                    time.advance_by(std::time::Duration::from_secs_f32(1. / 120.));
                    world.insert_resource(time);
                    use bevy::ecs::system::RunSystemOnce;
                    world.run_system_once(oscillate).unwrap();
                    let mut ys = q.iter(&world).map(|row| row.0.vel.y);
                    assert!(ys.next().unwrap() * ys.next().unwrap() < 0.);
                }
            }
        }
    }
}

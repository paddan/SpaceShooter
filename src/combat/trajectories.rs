//! Special boss shots own their flight until parried. All still use the
//! ordinary projectile collision, cleanup, scoring and reflection systems.
use super::*;

#[derive(Component)]
pub(crate) struct Flight {
    age: f32,
    launch: Vec2,
    motion: Motion,
}
#[derive(Clone, Copy)]
pub(crate) enum Motion {
    Return,
    Seed,
    Ambush,
    Weave(f32),
    Corner(f32),
    Spout,
    Whirlpool(f32),
}
impl Flight {
    pub(crate) fn new(motion: Motion, launch: Vec2) -> Self {
        Self {
            age: 0.,
            launch,
            motion,
        }
    }
    fn velocity(&self, position: Vec2, target: Vec2, current: Vec2, dt: f32) -> Vec2 {
        let t = self.age;
        let v = self.launch;
        match self.motion {
            // The sickle returns on an offset track, not through its own wake.
            Motion::Return => v * (1. - t * 0.91) + v.perp() * 0.32 * (t * 2.7).sin(),
            Motion::Seed => Vec2::new(v.x * (1. - 0.68 * (t / 1.1).min(1.)), v.y - 10. * t),
            // Stop, take one bearing, then commit. Never track after release.
            Motion::Ambush if t < 0.7 => v * (1. - t / 0.7),
            Motion::Ambush if t < 1.22 => Vec2::ZERO,
            Motion::Ambush if t - dt < 1.22 => (target - position).normalize_or(Vec2::NEG_X) * 11.5,
            Motion::Ambush => current,
            Motion::Weave(sign) => Vec2::new(v.x, sign * 6.4 * (t * 4.4).cos()),
            Motion::Corner(sign) if (0.72..1.07).contains(&t) => Vec2::Y * sign * v.length(),
            Motion::Corner(_) if t >= 1.07 && t - dt < 1.07 => v,
            Motion::Corner(_) => current,
            Motion::Spout => Vec2::new(v.x, v.y - 13.5 * t),
            Motion::Whirlpool(sign) => {
                let angle = sign * (t * 4.6).min(std::f32::consts::TAU);
                Vec2::from_angle(angle).rotate(v) * if t < 1.37 { 0.72 } else { 1.38 }
            }
        }
    }
}

pub(crate) fn launch(
    c: &mut Commands,
    assets: &BulletAssets,
    pos: Vec2,
    vel: Vec2,
    kind: BulletKind,
    motion: Motion,
) {
    let shot = BulletSpawn {
        pos,
        vel,
        kind,
        radius: kind.radius(),
        damage: 1,
        faction: Faction::Enemy,
    };
    let entity = spawn_bullet(c, &shot, assets);
    c.entity(entity).insert(assets.flight(motion, &shot));
}

pub(super) fn fly(
    mut c: Commands,
    time: Res<Time<Fixed>>,
    players: Query<&PlanePos, With<Player>>,
    mut shots: Query<(Entity, &mut Flight, &mut Bullet, &PlanePos)>,
) {
    let dt = time.delta_secs();
    let target = players.iter().next().map_or(Vec2::ZERO, |p| p.curr);
    for (id, mut flight, mut bullet, pos) in &mut shots {
        if bullet.faction != Faction::Enemy {
            // The Watcher can be parried during the stationary part of its attack.
            if bullet.vel.length_squared() < 0.01 {
                bullet.vel = -flight.launch;
            }
            c.entity(id).remove::<Flight>();
            continue;
        }
        flight.age += dt;
        bullet.vel = flight.velocity(pos.curr, target, bullet.vel, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boss_shots_change_direction_and_commit() {
        let at = |motion, age| {
            Flight {
                motion,
                age,
                launch: Vec2::new(-8., 6.),
            }
            .velocity(Vec2::ZERO, Vec2::Y, Vec2::X, 0.01)
        };
        assert!(at(Motion::Return, 1.5).x > 0.);
        assert!(at(Motion::Seed, 1.).y < 0.);
        assert_eq!(at(Motion::Ambush, 1.), Vec2::ZERO);
        assert_eq!(at(Motion::Ambush, 1.225), Vec2::Y * 11.5);
        assert_eq!(at(Motion::Ambush, 1.4), Vec2::X);
        assert!(at(Motion::Weave(1.), 0.7).y < 0.);
        assert_eq!(at(Motion::Corner(-1.), 0.9), Vec2::NEG_Y * 10.);
        assert!(at(Motion::Spout, 0.6).y < 0.);
        assert!(at(Motion::Whirlpool(1.), 0.7).x > 0.);
    }
}

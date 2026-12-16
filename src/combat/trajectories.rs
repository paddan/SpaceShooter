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
    Return { range: f32 },
    Seed,
    Ambush,
    Weave(f32),
    Corner(f32),
    Spout,
    Whirlpool(f32),
    /// Hang as a warning, then fly at the launch velocity.
    Lance,
    /// Circle a centre that drifts at the launch velocity. The circle
    /// widens by `grow` units a second.
    Halo { radius: f32, phase: f32, spin: f32, grow: f32 },
    /// Ride a wave that travels along the sheet.
    Curtain { phase: f32, amp: f32 },
    /// Pulled towards `anchor` until the pull ends, then straight on.
    Slingshot { anchor: Vec2 },
    /// Leaves `bend` radians off the line to a point `reach` away and turns
    /// at a steady rate to cross that point, then flies straight on.
    Infall { bend: f32, reach: f32 },
    /// Leans sideways by `lean` of its speed once the tail has formed.
    Comet { lean: f32 },
    /// Flies with the cluster until it has passed the pilot, then turns by
    /// `turn` and speeds up by `gain`.
    Shatter { turn: f32, gain: f32 },
    /// Hangs as a warning, then closes in at the launch velocity.
    Eclipse,
}

/// Seconds a lance hangs before it fires.
pub(crate) const LANCE_HANG: f32 = 0.8;
/// Share of the launch speed a hanging lance drifts at.
const LANCE_DRIFT: f32 = 0.03;
/// Angular speed of the wave along a curtain.
const CURTAIN_WAVE: f32 = 3.1;
/// Seconds an eclipse ring hangs before it closes.
pub(crate) const ECLIPSE_HANG: f32 = 0.6;
/// A shatter cluster splits after this long even if it never passes the pilot.
const SHATTER_FUSE: f32 = 2.6;
/// Closest an infall fan is told to meet, so a point-blank throw still bows.
const INFALL_REACH: f32 = 3.;
/// Seconds a slingshot is pulled and how hard.
pub(crate) const SLING_PULL: (f32, f32) = (1.5, 27.);
impl Motion {
    /// The motion a pattern's shot follows, if it is not a straight line.
    pub(crate) fn for_pattern(
        pattern: &crate::combat::patterns::Pattern,
        origin: Vec2,
        target: Vec2,
        shot: &BulletSpawn,
        index: usize,
    ) -> Option<Self> {
        use crate::combat::patterns::Pattern;
        Some(match *pattern {
            Pattern::Sickle { .. } => Self::sickle(origin, target, shot.vel),
            Pattern::SeedRain { .. } => Self::Seed,
            Pattern::Lance { .. } => Self::Lance,
            Pattern::Halo { spin, .. } => {
                let offset = shot.pos - origin;
                Self::Halo { radius: offset.length(), phase: offset.to_angle(), spin, grow: 0. }
            }
            Pattern::Curtain { amp, .. } => Self::Curtain { phase: shot.pos.y * 0.9, amp },
            Pattern::Slingshot { .. } => Self::Slingshot { anchor: target },
            Pattern::Infall { .. } => Self::Infall {
                bend: (target - origin).normalize_or(Vec2::NEG_X).angle_to(shot.vel),
                reach: origin.distance(target).max(INFALL_REACH),
            },
            Pattern::Comet { tail, spread, .. } => {
                let side = if index % 2 == 1 { 1. } else { -1. };
                Self::Comet { lean: side * spread * index as f32 / tail.max(1) as f32 }
            }
            Pattern::Shatter { shards, spread_deg, .. } => {
                let side = if index.is_multiple_of(2) { 1. } else { -1. };
                let rows = shards.div_ceil(2).saturating_sub(1).max(1) as f32;
                let fan = 0.5 + spread_deg.to_radians() * (index / 2) as f32 / rows;
                Self::Shatter { turn: side * fan, gain: 1.15 }
            }
            Pattern::Eclipse { .. } => Self::Eclipse,
            _ => return None,
        })
    }

    /// Velocity on the spawn tick, before the first flight update.
    pub(crate) fn initial(self, launch: Vec2) -> Vec2 {
        match self {
            Self::Lance => launch * LANCE_DRIFT,
            Self::Eclipse => Vec2::ZERO,
            Self::Halo { radius, phase, spin, grow } => {
                let dir = Vec2::from_angle(phase);
                launch + dir * grow + dir.perp() * radius * spin
            }
            _ => launch,
        }
    }


    pub(crate) fn sickle(origin: Vec2, target: Vec2, velocity: Vec2) -> Self {
        // Aim the whole fan past the pilot. Leave room for the curve inside
        // the two-unit cleanup margin, even when the pilot hugs the edge.
        let axis = velocity.normalize_or(Vec2::NEG_X);
        let edge = Vec2::new(crate::core::PLAY_HALF_W, crate::core::PLAY_HALF_H) + 0.6;
        let to_edge =
            ((edge - origin * axis.signum()) / axis.abs().max(Vec2::splat(0.001))).min_element();
        let through = (target - origin).dot(axis);
        let behind = ((target.x - origin.x).abs() + 3.8) / axis.x.abs().max(0.001);
        Self::Return {
            range: behind
                .clamp(through + 3.8, through + 7.)
                .min(to_edge.max(0.)),
        }
    }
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
            // Slow into a visible hook behind the pilot. Take one new
            // bearing on exit, leaving the pilot free to dodge the return.
            Motion::Return { range } => {
                let turn = t - range / v.length().max(0.001);
                let duration = 0.32;
                if turn < 0. {
                    v
                } else if turn < duration {
                    let rate = std::f32::consts::PI / duration;
                    Vec2::from_angle(rate * turn).rotate(v.normalize_or(Vec2::NEG_X))
                        * (0.65 * rate)
                } else if turn - dt < duration {
                    (target - position).normalize_or(Vec2::X) * (v.length() * 0.62)
                } else {
                    current
                }
            }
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
            Motion::Lance if t < LANCE_HANG => v * LANCE_DRIFT,
            Motion::Lance => v,
            Motion::Halo { radius, phase, spin, grow } => {
                let dir = Vec2::from_angle(phase + spin * t);
                v + dir * grow + dir.perp() * (radius + grow * t) * spin
            }
            Motion::Curtain { phase, amp } => Vec2::new(
                v.x + amp * CURTAIN_WAVE * (phase + CURTAIN_WAVE * t).cos(),
                v.y,
            ),
            Motion::Slingshot { anchor } if t < SLING_PULL.0 => {
                current + (anchor - position).normalize_or(Vec2::NEG_X) * SLING_PULL.1 * dt
            }
            Motion::Slingshot { .. } => current,
            Motion::Infall { bend, reach } => {
                // A circle through both ends of the chord: it turns by twice
                // the bend, at a rate set by the shot's actual speed.
                if bend.abs() < 1e-4 {
                    return v;
                }
                let rate = 2. * v.length() * bend.abs().sin() / reach;
                let turned = (rate * t).min(2. * bend.abs());
                Vec2::from_angle(-bend.signum() * turned).rotate(v)
            }
            Motion::Comet { lean } => {
                let form = ((t - 0.15) / 0.45).clamp(0., 1.);
                v + v.perp() * lean * form * form * (3. - 2. * form)
            }
            Motion::Shatter { turn, gain } => {
                let split = (current - v).length_squared() > 1e-4 * v.length_squared();
                if split {
                    current
                } else if t < SHATTER_FUSE && (target - position).dot(v) > 0. {
                    v
                } else {
                    Vec2::from_angle(turn).rotate(v) * gain
                }
            }
            Motion::Eclipse if t < ECLIPSE_HANG => Vec2::ZERO,
            Motion::Eclipse => v,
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
    let flight = assets.flight(motion, &shot);
    let entity = spawn_bullet(c, &BulletSpawn { vel: motion.initial(vel), ..shot }, assets);
    c.entity(entity).insert(flight);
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
    use crate::combat::patterns::{CURTAIN_OFFSET, Pattern, emit};
    use std::f32::consts::TAU;

    /// Flies every shot of one volley; returns each shot's track.
    fn volley(pattern: &Pattern, origin: Vec2, pilot: Vec2, index: u32, secs: f32) -> Vec<Vec<Vec2>> {
        let dt = 1. / 120.;
        emit(pattern, origin, pilot, index)
            .iter()
            .enumerate()
            .map(|(i, shot)| {
                let motion = Motion::for_pattern(pattern, origin, pilot, shot, i).unwrap();
                let mut flight = Flight::new(motion, shot.vel);
                let (mut pos, mut vel) = (shot.pos, motion.initial(shot.vel));
                let mut track = vec![pos];
                for _ in 0..(secs / dt).round() as usize {
                    pos += vel * dt;
                    flight.age += dt;
                    vel = flight.velocity(pos, pilot, vel, dt);
                    track.push(pos);
                }
                track
            })
            .collect()
    }

    const ORBIT_WEAPONS: [Pattern; 4] = [
        Pattern::Lance { beads: 6, speed: 16., length: 2.5 },
        Pattern::Halo { count: 6, radius: 1.2, speed: 5., spin: 2.4 },
        Pattern::Curtain { rows: 18, gap: 0.95, speed: 5.6, amp: 1.1 },
        Pattern::Slingshot { count: 3, speed: 9. },
    ];


    const MOON_WEAPONS: [Pattern; 4] = [
        Pattern::Infall { count: 7, speed: 9., bow: 0.85 },
        Pattern::Comet { tail: 7, speed: 10.5, spread: 0.32 },
        Pattern::Shatter { shards: 10, speed: 8., spread_deg: 55. },
        Pattern::Eclipse { count: 18, radius: 4.8, speed: 6.6, gap: 3 },
    ];

    #[test]
    fn infall_fan_closes_on_the_marked_point() {
        let (origin, pilot) = (Vec2::new(9., 3.), Vec2::new(-5., -2.));
        let tracks = volley(&MOON_WEAPONS[0], origin, pilot, 0, 3.);
        let axis = (pilot - origin).normalize();
        for track in &tracks {
            let closest = track.iter().map(|p| p.distance(pilot)).fold(f32::MAX, f32::min);
            assert!(closest < 0.15, "missed the mark by {closest}");
        }
        // The outer shots bow well away from the straight line on the way.
        let bulge = tracks.iter().flatten().map(|p| (*p - origin).perp_dot(axis).abs()).fold(0., f32::max);
        assert!(bulge > 2.5, "bulge {bulge}");
        // A pilot on top of the shooter still gives finite, sane shots.
        for track in volley(&MOON_WEAPONS[0], origin, origin + Vec2::new(-0.2, 0.), 0, 1.) {
            assert!(track.iter().all(|p| p.is_finite()));
        }
    }

    #[test]
    fn comet_tail_opens_into_a_v_behind_the_head() {
        let (origin, pilot) = (Vec2::new(10., 0.), Vec2::new(-8., 0.));
        let tracks = volley(&MOON_WEAPONS[1], origin, pilot, 0, 1.2);
        let at = |k: usize| tracks[k][144];
        assert!(at(0).y.abs() < 1e-3, "the head flies straight");
        for k in 1..tracks.len() {
            assert!(at(k).x > at(k - 1).x, "shot {k} is not behind the one before");
            assert!(at(k).y.signum() != at(k - 1).y.signum() || k == 1);
        }
        assert!(at(7).y.abs() > at(1).y.abs() * 3., "the tail widens");
    }

    #[test]
    fn shatter_splits_sideways_when_it_passes_the_pilot() {
        let (origin, pilot) = (Vec2::new(10., 1.), Vec2::new(-3., -1.));
        let tracks = volley(&MOON_WEAPONS[2], origin, pilot, 0, 3.);
        let axis = (pilot - origin).normalize();
        let centre = |step: usize| tracks.iter().map(|t| t[step]).sum::<Vec2>() / tracks.len() as f32;
        // Together while closing in: every shard keeps its place in the cluster.
        for step in [30, 120] {
            let c = centre(step);
            assert!((pilot - c).dot(axis) > 0.);
            assert!(tracks.iter().all(|t| t[step].distance(c) < 0.35));
        }
        // Past the pilot: two sheaves, one either side of the aim line.
        let late = tracks.iter().map(|t| (t[360] - pilot).perp_dot(axis)).collect::<Vec<_>>();
        assert_eq!(late.iter().filter(|d| **d > 1.5).count(), 5);
        assert_eq!(late.iter().filter(|d| **d < -1.5).count(), 5);
    }

    #[test]
    fn eclipse_closes_on_the_pilot_and_leaves_a_gap() {
        let (origin, pilot) = (Vec2::new(11., 2.), Vec2::new(-4., -1.));
        let shots = emit(&MOON_WEAPONS[3], origin, pilot, 0);
        assert_eq!(shots.len(), 15);
        for s in &shots {
            assert!((s.pos.distance(pilot) - 4.8).abs() < 1e-3);
        }
        let tracks = volley(&MOON_WEAPONS[3], origin, pilot, 0, 1.5);
        for track in &tracks {
            assert!(track[60].distance(track[0]) < 1e-4, "hangs as a warning");
            assert!(track[150].distance(pilot) < 4.8 - 6.6 * 0.6, "closes in");
        }
    }

    #[test]
    fn eclipse_gap_stays_open_near_edges() {
        for pilot in [Vec2::new(-15.5, 8.5), Vec2::new(-15.5, -8.5), Vec2::new(15., 0.), Vec2::new(0., -8.8)] {
            for index in 0..3 {
                let shots = emit(&MOON_WEAPONS[3], Vec2::new(12., 0.), pilot, index);
                // The widest empty arc points into the field.
                let mut angles: Vec<f32> = shots.iter().map(|s| (s.pos - pilot).to_angle()).collect();
                angles.sort_by(f32::total_cmp);
                let (mut widest, mut mid) = (0., 0.);
                for (i, a) in angles.iter().enumerate() {
                    let next = if i + 1 < angles.len() { angles[i + 1] } else { angles[0] + TAU };
                    if next - a > widest {
                        widest = next - a;
                        mid = a + widest * 0.5;
                    }
                }
                let exit = pilot + Vec2::from_angle(mid) * 4.8;
                assert!(crate::core::geom::in_playfield(exit, -0.5), "gap at {exit} for {pilot}");
            }
        }
    }

    #[test]
    fn every_moon_weapon_leaves_the_field_from_any_corner() {
        for pattern in &MOON_WEAPONS {
            for pilot in [Vec2::new(-15.5, 8.5), Vec2::new(-15.5, -8.5), Vec2::new(15., 8.5), Vec2::new(0., -8.5)] {
                for origin in [Vec2::new(10., 6.), Vec2::new(12., -6.), Vec2::new(15., 8.6)] {
                    for track in volley(pattern, origin, pilot, 1, 9.) {
                        assert!(!crate::core::geom::in_playfield(*track.last().unwrap(), 2.));
                    }
                }
            }
        }
    }

    #[test]
    fn lance_beads_hang_on_the_aim_line_then_fire_along_it() {
        let (origin, pilot) = (Vec2::new(8., 2.), Vec2::new(-6., -3.));
        let axis = (pilot - origin).normalize();
        for track in volley(&ORBIT_WEAPONS[0], origin, pilot, 0, 1.2) {
            assert!((track[0] - origin).perp_dot(axis).abs() < 1e-4);
            let hang = track[90].distance(track[0]);
            assert!(hang < 0.8 * 16. * 0.05, "drifted {hang}");
            let burst = track[144].distance(track[120]) / 0.2;
            assert!((burst - 16.).abs() < 0.2, "fired at {burst}");
            assert!((track[144] - origin).perp_dot(axis).abs() < 1e-3);
        }
    }

    #[test]
    fn halo_keeps_its_radius_around_a_drifting_centre() {
        let (origin, pilot) = (Vec2::new(8., 0.), Vec2::new(-8., 0.));
        let tracks = volley(&ORBIT_WEAPONS[1], origin, pilot, 3, 2.);
        for step in [0, 60, 120, 240] {
            let centre = origin + Vec2::NEG_X * 5. * step as f32 / 120.;
            for track in &tracks {
                assert!((track[step].distance(centre) - 1.2).abs() < 0.05);
            }
        }
    }

    #[test]
    fn curtain_opening_alternates_around_the_pilot_inside_the_field() {
        for pilot_y in [-8.6, -2., 0., 5., 8.6] {
            for index in 0..2 {
                let shots = emit(&ORBIT_WEAPONS[2], Vec2::new(17., 0.), Vec2::new(-5., pilot_y), index);
                assert_eq!(shots.len(), 16);
                let side = if index == 0 { 1. } else { -1. };
                let opening = (pilot_y + side * CURTAIN_OFFSET).clamp(-7.4, 7.4);
                let nearest = shots.iter().map(|s| (s.pos.y - opening).abs()).fold(f32::MAX, f32::min);
                assert!(nearest > 0.45, "opening at {opening} is blocked");
            }
        }
    }

    #[test]
    fn slingshot_leaves_the_pilot_then_returns_to_the_marked_point() {
        let (origin, pilot) = (Vec2::new(9., 3.), Vec2::new(-7., -2.));
        for track in volley(&ORBIT_WEAPONS[3], origin, pilot, 0, 3.) {
            assert!(track[12].distance(pilot) > origin.distance(pilot));
            let closest = track.iter().map(|p| p.distance(pilot)).fold(f32::MAX, f32::min);
            assert!(closest < 2.6, "passed {closest} from the mark");
        }
    }

    #[test]
    fn every_orbit_weapon_leaves_the_field_from_any_corner() {
        for pattern in &ORBIT_WEAPONS {
            for pilot in [Vec2::new(-15.5, 8.5), Vec2::new(-15.5, -8.5), Vec2::new(15., 8.5), Vec2::new(0., -8.5)] {
                for origin in [Vec2::new(10., 6.), Vec2::new(12., -6.)] {
                    for track in volley(pattern, origin, pilot, 1, 9.) {
                        assert!(!crate::core::geom::in_playfield(*track.last().unwrap(), 2.));
                    }
                }
            }
        }
    }
    #[test]
    fn sickles_hook_behind_the_pilot_then_commit_to_the_new_position() {
        let dt = 1. / 120.;
        let origin = Vec2::new(14., 3.);
        for speed in [12.5, 14., 15.] {
            for target in [
                Vec2::new(-15., -4.),
                Vec2::new(-10., -8.5),
                Vec2::new(-10., 3.),
                Vec2::new(11., 2.),
            ] {
                let launch =
                    (target - origin).normalize() * speed * BulletKind::Orb.speed_multiplier();
                let mut flight = Flight::new(Motion::sickle(origin, target, launch), launch);
                let mut pos = origin;
                let mut velocity = launch;
                let mut closest = origin.distance(target);
                let mut rear_x = origin.x;
                let moved = target + Vec2::Y * 1.6;
                let mut returning = false;
                let mut hit = false;
                for _ in 0..360 {
                    flight.age += dt;
                    let pilot = if returning { Vec2::Y * 7. } else { moved };
                    velocity = flight.velocity(pos, pilot, velocity, dt);
                    returning |= velocity.x > 0. && velocity.length() > 8.;
                    pos += velocity * dt;
                    rear_x = rear_x.min(pos.x);
                    assert!(crate::core::geom::in_playfield(pos, 2.));
                    if returning && pos.distance(moved) < 0.1 {
                        hit = true;
                        break;
                    }
                    closest = closest.min(pos.distance(target));
                }
                assert!(closest < 0.1 && hit);
                if target.y > -8. {
                    assert!(rear_x < (target.x - 3.5).max(-crate::core::PLAY_HALF_W - 0.6));
                } else {
                    assert!(rear_x < target.x - 1.);
                }
            }
        }
    }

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

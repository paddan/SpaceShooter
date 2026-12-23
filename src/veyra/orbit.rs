//! The Orrery guards the way to the moon. Three rings of mirror nodes swing
//! into line, a sightline marks the bearing and a lance of light follows it.
//! The renderer samples the same clock-driven geometry as the fire control.
use super::*;
use crate::combat::{
    BulletAssets, BulletKind,
    trajectories::{LANCE_HANG, Motion, launch},
};
use std::f32::consts::TAU;

/// Radius of each ring and how many mirror nodes it carries.
pub(super) const RINGS: [f32; 3] = [2.0, 3.1, 4.2];
pub(super) const NODES: [usize; 3] = [2, 3, 4];
/// Free spin of each ring, radians a second.
const RATES: [f32; 3] = [0.9, -1.4, 2.1];
/// Cycle times: the bearing is taken, the sightline shows, the rings meet,
/// the first lance leaves.
const TAKE: f32 = 0.2;
const SIGHT: f32 = 0.6;
const ALIGN: f32 = 1.6;
pub(super) const FIRE: f32 = 1.9;
/// The second lance in later phases.
pub(super) const RETAKE: f32 = FIRE + 0.05;
pub(super) const REFIRE: f32 = FIRE + 0.85;
/// The outer ring leaves as a sweeping ring of shots in the last phase.
const SWEEP_AT: f32 = 2.5;
pub(super) const SWEEP_SECS: f32 = 6.;
const SWEEP_DRIFT: Vec2 = Vec2::new(-3.4, 0.);
const SWEEP_SPIN: f32 = 0.5;
const SWEEP_GROW: f32 = 1.5;
const SWEEP_SHOTS: usize = 40;
/// How far the flanking lances point from the marked bearing.
const FLANK: f32 = 0.28;
const BEAM_BEADS: usize = 14;
const BEAM_SPEED: f32 = 17.;

#[derive(Default, Clone, Copy)]
pub(super) struct Rig {
    /// Bearings of the first and second lance.
    pub bearings: [f32; 2],
    /// Position, time and absolute angle at detachment.
    pub sweep: Option<(Vec2, f32, f32)>,
}

impl Rig {
    /// Centre, radius and turn of the detached outer ring `now` seconds
    /// into the level.
    pub fn sweep_at(&self, now: f32) -> Option<(Vec2, f32, f32)> {
        let (origin, start, turn) = self.sweep?;
        let age = now - start;
        (0. ..SWEEP_SECS)
            .contains(&age)
            .then(|| (origin + SWEEP_DRIFT * age, RINGS[2] + SWEEP_GROW * age, turn + SWEEP_SPIN * age))
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The shortest turn from `a` to `b` in steps of `period`.
fn wrap(d: f32, period: f32) -> f32 {
    (d + period * 0.5).rem_euclid(period) - period * 0.5
}

/// How strongly the rings hold the bearing at cycle time `t`.
pub(super) fn grip(t: f32, phase: usize) -> f32 {
    let release = if phase >= 1 { REFIRE } else { FIRE };
    smooth(TAKE, ALIGN, t) * (1. - smooth(release + 0.35, release + 1.2, t))
}

/// The bearing the rings follow at cycle time `t`.
pub(super) fn bearing(rig: &Rig, t: f32, phase: usize) -> f32 {
    let [a, b] = rig.bearings;
    if phase == 0 {
        return a;
    }
    a + wrap(b - a, TAU) * smooth(RETAKE, RETAKE + 0.45, t)
}

/// Angle of the first node on ring `k`. At full grip one node of every ring
/// lies exactly on `bearing`.
pub(super) fn ring_angle(k: usize, now: f32, bearing: f32, grip: f32) -> f32 {
    let free = RATES[k] * now + k as f32 * 1.3;
    free + wrap(bearing - free, TAU / NODES[k] as f32) * grip
}

/// The marked bearing, while the sightline shows.
pub(super) fn sightline(eye: &Guardian, t: f32) -> Option<f32> {
    if (SIGHT..FIRE).contains(&t) {
        Some(eye.rig.bearings[0])
    } else if eye.phase >= 1 && (RETAKE..REFIRE).contains(&t) {
        Some(eye.rig.bearings[1])
    } else {
        None
    }
}

fn lance(c: &mut Commands, ammo: &BulletAssets, core: Vec2, bearing: f32) {
    let dir = Vec2::from_angle(bearing);
    for i in 0..BEAM_BEADS {
        let at = core + dir * (1.6 + i as f32 * 0.55);
        launch(c, ammo, at, dir * BEAM_SPEED, BulletKind::Echo, Motion::Lance);
    }
}

pub(super) fn orrery(
    c: &mut Commands,
    root: Entity,
    eye: &mut Guardian,
    pos: &mut PlanePos,
    pilot: Vec2,
    now: f32,
    dt: f32,
    sound: &mut MessageWriter<SoundCue>,
    ammo: &BulletAssets,
) {
    let t = eye.cycle;
    let phase = eye.phase;
    let crossed = |at: f32| t < at && t + dt >= at;
    let aim = (pilot - pos.curr).to_angle();
    if crossed(TAKE) || t == 0. && eye.elapsed == 0. {
        eye.rig.bearings = [aim; 2];
        sound.write(SoundCue::Lock);
    }
    // Beads hang along the sightline before the lance fires.
    if crossed(FIRE - LANCE_HANG) {
        lance(c, ammo, pos.curr, eye.rig.bearings[0]);
        // Later the first lance comes with one on either side.
        if phase >= 1 {
            for side in [-FLANK, FLANK] {
                lance(c, ammo, pos.curr, eye.rig.bearings[0] + side);
            }
        }
    }
    if crossed(FIRE) {
        sound.write(SoundCue::HeavyImpact);
    }
    if phase >= 1 {
        if crossed(RETAKE) {
            eye.rig.bearings[1] = aim;
            sound.write(SoundCue::Lock);
        }
        if crossed(REFIRE - LANCE_HANG) {
            lance(c, ammo, pos.curr, eye.rig.bearings[1]);
        }
    }
    // Nodes release small halos around the lances: the outer ring as the rings
    // line up and again after the shot, unless it is about to leave whole.
    // From the second phase the middle ring joins in.
    for (at, k) in [(1.1, 2), (3.1, if phase == 2 { 1 } else { 2 }), (4., 1)] {
        if !crossed(at) || at == 4. && phase == 0 {
            continue;
        }
        let turn = ring_angle(k, now, bearing(&eye.rig, t, phase), grip(t, phase));
        for n in 0..NODES[k] {
            let node = pos.curr + Vec2::from_angle(turn + TAU * n as f32 / NODES[k] as f32) * RINGS[k];
            let drift = (pilot - node).normalize_or(Vec2::NEG_X) * 5.;
            for j in 0..4 {
                let a = j as f32 * TAU / 4.;
                launch(
                    c,
                    ammo,
                    node + Vec2::from_angle(a) * 0.7,
                    drift,
                    BulletKind::Prism,
                    Motion::Halo { radius: 0.7, phase: a, spin: 3., grow: 0. },
                );
            }
        }
    }
    // While the core is bare its nodes fling shots away, which then fall back
    // on where the pilot was.
    for at in [2.3, 3.3, 4.2].into_iter().take(1 + phase) {
        if !crossed(at) {
            continue;
        }
        let turn = ring_angle(2, now, bearing(&eye.rig, t, phase), grip(t, phase));
        for n in 0..NODES[2] {
            let out = Vec2::from_angle(turn + TAU * n as f32 / NODES[2] as f32);
            let motion = Motion::Slingshot { anchor: pilot };
            launch(c, ammo, pos.curr + out * RINGS[2], out * 8.6, BulletKind::Orb, motion);
        }
    }
    if phase == 2 && crossed(SWEEP_AT) {
        sound.write(SoundCue::Shield);
        let turn = ring_angle(2, now, bearing(&eye.rig, t, phase), grip(t, phase));
        eye.rig.sweep = Some((pos.curr, now, turn));
        // Two openings on opposite sides of the ring, each centred on a
        // mirror node so the pilot can follow it. The world's shot pace
        // scales the launch, so author the drift the rendered ring follows.
        let drift = SWEEP_DRIFT / ammo.pace(BulletKind::Fork);
        for i in 0..SWEEP_SHOTS {
            let k = i % (SWEEP_SHOTS / 2);
            if k == 0 || k == 1 || k == SWEEP_SHOTS / 2 - 1 {
                continue;
            }
            let a = turn + TAU * i as f32 / SWEEP_SHOTS as f32;
            launch(
                c,
                ammo,
                pos.curr + Vec2::from_angle(a) * RINGS[2],
                drift,
                BulletKind::Fork,
                Motion::Halo { radius: RINGS[2], phase: a, spin: SWEEP_SPIN, grow: SWEEP_GROW },
            );
        }
    }
    let start = FIRE + 0.1;
    let end = start + 2.6;
    let open = (start..end).contains(&t);
    if open != eye.open {
        eye.open = open;
        if open {
            c.entity(root).insert(InPlane);
            sound.write(SoundCue::BossEmerge);
        } else {
            c.entity(root).remove::<InPlane>();
        }
    }
    let target = Vec2::new(10.6 + 0.5 * (now * 0.9).sin(), 2.3 * (now * 0.33).sin());
    pos.set(pos.curr.lerp(target, 1. - (-dt * 1.6).exp()));
    eye.elapsed += dt;
    eye.cycle += dt;
    if eye.cycle >= end + 0.9 {
        eye.turns += 1;
        eye.cycle = 0.;
    }
}

pub(super) fn label(eye: &Guardian, now: f32) -> &'static str {
    if eye.open {
        "ORRERY / FIRE"
    } else if eye.rig.sweep_at(now).is_some() {
        "ORRERY / THREAD THE RING"
    } else if (TAKE..FIRE).contains(&eye.cycle) {
        "ORRERY / ALIGNING"
    } else {
        "THE ORRERY"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;
    use crate::level::{
        LEVELS,
        data::{EventKind, load_level},
        level_file_for,
    };

    #[test]
    fn every_ring_puts_a_node_on_the_bearing_when_aligned() {
        for now in [0., 3.7, 120.4, 251.9] {
            for bearing in [-2.9, -0.4, PI, 2.2] {
                for (k, nodes) in NODES.iter().enumerate() {
                    let a = ring_angle(k, now, bearing, grip(ALIGN + 0.1, 0));
                    let step = TAU / *nodes as f32;
                    assert!(wrap(a - bearing, step).abs() < 1e-3, "ring {k} misses by {}", wrap(a - bearing, step));
                }
            }
        }
        assert_eq!(grip(0., 0), 0.);
        assert_eq!(grip(FIRE + 1.3, 0), 0.);
        assert!(grip(REFIRE, 1) > 0.999);
    }

    #[test]
    fn the_sightline_shows_before_every_lance() {
        let mut eye = Guardian { rig: Rig { bearings: [1., 2.], sweep: None }, ..default() };
        for phase in 0..3 {
            eye.phase = phase;
            assert_eq!(sightline(&eye, FIRE - LANCE_HANG), Some(1.));
            assert_eq!(sightline(&eye, RETAKE + 0.01), (phase >= 1).then_some(2.));
            assert_eq!(sightline(&eye, REFIRE - LANCE_HANG).is_some(), phase >= 1);
        }
    }

    #[test]
    fn detached_nodes_follow_both_gaps_even_after_the_station_retargets() {
        let start = 252.5;
        let turn = ring_angle(2, start, -2.37, grip(SWEEP_AT, 2));
        let mut rig = Rig {
            bearings: [-2.37; 2],
            sweep: Some((Vec2::new(10., 1.), start, turn)),
        };
        for age in [0., 0.75, 2.5, 4., 5.75] {
            rig.bearings = [age, -age];
            let (_, radius, angle) = rig.sweep_at(start + age).unwrap();
            for node in [0, 2] {
                let mark = angle + TAU * node as f32 / NODES[2] as f32;
                // The two nearest live shots flank three omitted slots.
                for side in [-1., 1.] {
                    let slot = node as f32 * SWEEP_SHOTS as f32 / NODES[2] as f32 + side * 2.;
                    let shot = turn + TAU * slot / SWEEP_SHOTS as f32 + SWEEP_SPIN * age;
                    let delta = wrap(shot - mark, TAU);
                    assert!((delta - side * 2. * TAU / SWEEP_SHOTS as f32).abs() * radius < 0.001);
                }
            }
        }
    }

    #[test]
    fn the_sweep_crosses_the_arena_with_room_to_spare() {
        let rig = Rig { bearings: [0.; 2], sweep: Some((Vec2::new(10.6, 0.), 250., 0.)) };
        let (centre, radius, _) = rig.sweep_at(250. + SWEEP_SECS - 0.01).unwrap();
        assert!(centre.x - radius < -crate::core::PLAY_HALF_W);
        assert!(radius > crate::core::PLAY_HALF_H);
        assert!(rig.sweep_at(250. + SWEEP_SECS).is_none());
        // Each opening spans three missing shots and stays wide enough to fly
        // through as soon as the ring leaves the station.
        let spacing = TAU * RINGS[2] / SWEEP_SHOTS as f32;
        assert!(spacing * 4. > 2.4);
    }

    #[test]
    fn seven_new_models_and_only_the_four_new_weapons() {
        use crate::combat::patterns::Pattern;
        let level = load_level(level_file_for("orbit")).unwrap();
        let caldera = load_level(level_file_for("caldera")).unwrap();
        let waves = |level: &LevelData| {
            let mut counts = [0u32; 4];
            for e in &level.events {
                if let EventKind::Spawn { enemy, count, .. } = &e.kind {
                    assert!(level.enemies.contains_key(enemy));
                    counts[(e.t / 60.) as usize] += count;
                }
            }
            counts
        };
        for (old, new) in waves(&caldera).into_iter().zip(waves(&level)) {
            assert!(new > old && new * 100 <= old * 106);
        }
        let models: std::collections::HashSet<_> =
            level.enemies.values().map(|e| e.model.as_str()).collect();
        assert_eq!(models.len(), 7);
        for (id, _) in LEVELS.into_iter().take_while(|(id, _)| *id != "orbit") {
            let prev = load_level(level_file_for(id)).unwrap();
            assert!(prev.enemies.values().all(|e| !models.contains(e.model.as_str())));
            assert!(prev.enemies.values().filter_map(|e| e.fire.as_ref()).all(|f| !matches!(
                f.pattern,
                Pattern::Lance { .. } | Pattern::Halo { .. } | Pattern::Curtain { .. } | Pattern::Slingshot { .. }
            )));
        }
        for fire in level.enemies.values().filter_map(|e| e.fire.as_ref()) {
            assert!(matches!(
                fire.pattern,
                Pattern::Lance { .. } | Pattern::Halo { .. } | Pattern::Curtain { .. } | Pattern::Slingshot { .. }
            ));
        }
        assert_eq!(level.events.iter().filter(|e| matches!(e.kind, EventKind::PerkGate)).count(), 4);
    }
}

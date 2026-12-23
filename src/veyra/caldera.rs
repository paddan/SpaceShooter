//! The Worldsmith forges a passage between two banks of moving basalt.
//! The renderer and hit tests both sample these clock-driven surfaces.
use super::*;

pub(super) const N: usize = 8;
pub(super) const FLOOR: f32 = -7.5;
pub(super) const ROOF: f32 = 9.5;
/// When in its cycle the forge throws embers: just before the presses move,
/// and again once they have drawn back.
const EMBERS: [f32; 4] = [0.9, 4.4, 5.4, 6.];

#[derive(Clone, Copy)]
pub(super) struct Passage {
    pub bottom: f32,
    pub top: f32,
    pub warning: Option<f32>,
}
pub(super) fn column(i: usize) -> f32 {
    -14. + 4. * i as f32
}

fn stroke(t: f32) -> f32 {
    (t / 0.42).clamp(0., 1.).powi(3) * ((1.85 - t) / 0.88).clamp(0., 1.)
}

fn pattern(eye: &Guardian, i: usize) -> (f32, f32) {
    let reverse = eye.turns % 2 == 1;
    let k = if reverse { N - 1 - i } else { i };
    let side = if reverse { -1. } else { 1. };
    let height = match eye.phase {
        0 => 2.65 * side,
        1 => side * (3.25 - 0.91 * k as f32),
        _ => side * 3.25 * (k as f32 * 0.68).cos(),
    };
    (1.95 + k as f32 * 0.17, height)
}
pub(super) fn passage(i: usize, t: f32, boss: Option<&Guardian>) -> Passage {
    let mut gap = Passage {
        bottom: FLOOR,
        top: ROOF,
        warning: None,
    };
    if let Some(eye) = boss {
        if eye.dying > 0. {
            return gap;
        }
        let (when, y) = pattern(eye, i);
        let age = eye.cycle - when;
        let force = stroke(age);
        let half = 2.3 - 0.19 * eye.phase as f32;
        gap.bottom += (y - half - FLOOR) * force;
        gap.top -= (ROOF - y - half) * force;
        if (-1.6..0.42).contains(&age) {
            gap.warning = Some(y);
        }
    } else if (0.0..236.).contains(&t) {
        // Cracks travel across the lake in alternating directions. Each
        // eruption is preceded by a glowing seam and a column of sparks.
        let section = (t / 60.).floor();
        // Only start complete waves. Leave a quiet approach to the forge.
        let period = [12., 10., 10., 9.][section as usize];
        let beat = ((t % 60.) / period).floor();
        let order = if beat % 2. == 0. { i } else { N - 1 - i };
        if section == 3. && beat >= 6. {
            return gap;
        }
        let age = (t % 60.) % period
            - (if section == 0. && beat == 0. {
                6.5
            } else {
                3.1
            } + order as f32 * 0.51);
        let peak = 0.6 + section * 0.52 + 1.6 * (beat * 1.6 + i as f32 * 1.3).sin();
        gap.bottom += (peak - FLOOR) * stroke(age);
        if (-1.42..0.4).contains(&age) {
            gap.warning = Some(peak);
        }
    }
    gap
}

pub(super) fn forge(
    c: &mut Commands,
    root: Entity,
    eye: &mut Guardian,
    pos: &mut PlanePos,
    pilot: Vec2,
    dt: f32,
    sound: &mut MessageWriter<SoundCue>,
    ammo: &crate::combat::BulletAssets,
) {
    let t = eye.cycle;
    let (when, y) = pattern(eye, 6);
    let open = t >= 1.55;
    if t < 0.38 && t + dt >= 0.38 {
        sound.write(SoundCue::Lock);
    }
    if t < 2.35 && t + dt >= 2.35 {
        sound.write(SoundCue::HeavyImpact);
    }
    // Once the presses have drawn back, the core throws fans of embers.
    for (i, beat) in EMBERS.into_iter().enumerate() {
        if t < beat && t + dt >= beat {
            let bearing = (pilot - pos.curr).normalize_or(Vec2::NEG_X);
            let count = 5 + i % 2 + eye.phase;
            for k in 0..count {
                let kind = crate::combat::BulletKind::Orb;
                let turn = (k as f32 - (count - 1) as f32 * 0.5) * 0.2;
                crate::combat::spawn_bullet(
                    c,
                    &crate::combat::BulletSpawn {
                        pos: pos.curr + bearing * 1.3,
                        vel: Vec2::from_angle(turn).rotate(bearing) * (9. + 0.5 * eye.phase as f32),
                        radius: kind.radius(),
                        damage: 1,
                        faction: crate::combat::Faction::Enemy,
                        kind,
                    },
                    ammo,
                );
            }
        }
    }
    if open != eye.open {
        eye.open = open;
        if open {
            c.entity(root).insert(InPlane);
            sound.write(SoundCue::BossEmerge);
        } else {
            c.entity(root).remove::<InPlane>();
        }
    }
    let lift = (t - when - 1.4).max(0.);
    let target = Vec2::new(10.0 + 0.58 * (t * 2.).sin(), y + 0.95 * (lift * 2.7).sin());
    pos.set(pos.curr.lerp(target, 1. - (-dt * 5.).exp()));
    eye.elapsed += dt;
    eye.cycle += dt;
    if eye.cycle >= 6.8 - eye.phase as f32 * 0.32 {
        eye.turns += 1;
        eye.cycle = 0.;
    }
}

fn crush(
    clock: Res<LevelClock>,
    level: Res<LevelData>,
    boss: Query<&Guardian>,
    pilot: Query<(&PlanePos, &Collider), (With<Player>, Without<Invulnerable>)>,
    mut hits: MessageWriter<PlayerHit>,
    mut sound: MessageWriter<SoundCue>,
) {
    if level.biome != Biome::Caldera {
        return;
    }
    let eye = boss.iter().next();
    let Ok((pos, r)) = pilot.single() else { return };
    for i in 0..N {
        let p = passage(i, clock.t, eye);
        if eye.is_none()
            && p.warning.is_some()
            && passage(i, clock.prev_t, None).warning.is_none()
            && (pos.curr.x - column(i)).abs() < 2.
        {
            sound.write(SoundCue::Breath);
        }
        if (pos.curr.x - column(i)).abs() <= 2. + r.radius
            && ((p.bottom > FLOOR && pos.curr.y - r.radius <= p.bottom)
                || (p.top < ROOF && pos.curr.y + r.radius >= p.top))
        {
            hits.write(PlayerHit { pos: pos.curr });
            break;
        }
    }
}

pub(super) fn build(app: &mut App) {
    app.add_systems(
        FixedUpdate,
        crush
            .in_set(GameSet::Collision)
            .run_if(resource_exists::<LevelData>)
            .run_if(resource_exists::<LevelClock>),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{
        LEVELS,
        data::{EventKind, load_level},
        level_file_for,
    };

    #[test]
    fn every_column_warns_before_each_eruption() {
        for i in 0..N {
            let mut active = false;
            let mut count = 0;
            for frame in 0..240 * 60 {
                let t = frame as f32 / 60.;
                let rising = passage(i, t, None).bottom > FLOOR;
                if rising && !active {
                    assert!(passage(i, t - 1.3, None).warning.is_some());
                    count += 1;
                }
                active = rising;
            }
            assert_eq!(count, 23);
            assert!(!active);
        }
    }

    #[test]
    fn forge_marks_a_continuous_route_in_both_directions() {
        for phase in 0..3 {
            for turns in 0..2 {
                let mut eye = Guardian {
                    phase,
                    turns,
                    ..default()
                };
                let mut last = (FLOOR, ROOF);
                for i in 0..N {
                    let (when, y) = pattern(&eye, i);
                    eye.cycle = when - 1.5;
                    assert_eq!(passage(i, 245., Some(&eye)).warning, Some(y));
                    eye.cycle = when + 0.6;
                    let p = passage(i, 245., Some(&eye));
                    assert!(((p.bottom + p.top) * 0.5 - y).abs() < 0.001);
                    assert!(last.1.min(p.top) - last.0.max(p.bottom) > 1.5);
                    last = (p.bottom, p.top);
                }
                eye.dying = 0.1;
                let p = passage(N - 1, 245., Some(&eye));
                assert_eq!((p.bottom, p.top), (FLOOR, ROOF));
            }
        }
    }

    #[test]
    fn seven_new_models_and_a_small_increase_each_minute() {
        let level = load_level(level_file_for("caldera")).unwrap();
        let abyss = load_level(level_file_for("abyss")).unwrap();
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
        for (old, new) in waves(&abyss).into_iter().zip(waves(&level)) {
            assert!(new > old && new * 100 <= old * 106);
        }
        let models: std::collections::HashSet<_> =
            level.enemies.values().map(|e| e.model.as_str()).collect();
        assert_eq!(models.len(), 7);
        for (id, _) in LEVELS.into_iter().take_while(|(id, _)| *id != "caldera") {
            let prev = load_level(level_file_for(id)).unwrap();
            assert!(
                prev.enemies
                    .values()
                    .all(|e| !models.contains(e.model.as_str()))
            );
        }
    }
}

//! Leviathan tides, breaching serpents and their articulated tails.
use super::*;
use crate::combat::{
    BulletAssets, BulletKind,
    trajectories::{Motion, launch},
};

#[derive(Component)]
pub(crate) struct Spine(pub [Vec2; 13]);

pub(super) fn coil(
    mut heads: Query<(&PlanePos, &mut Spine)>,
    pilot: Query<(&PlanePos, &Collider), (With<Player>, Without<Invulnerable>)>,
    mut hits: MessageWriter<PlayerHit>,
) {
    for (pos, mut spine) in &mut heads {
        let mut joint = pos.curr;
        let mut touched = false;
        for (i, link) in spine.0.iter_mut().enumerate() {
            let radius = segment_size(i);
            *link = joint + (*link - joint).normalize_or(Vec2::X) * radius * 1.18;
            joint = *link;
            if !touched
                && let Ok((pilot, hull)) = pilot.single()
                && pilot.curr.distance(joint) < radius + hull.radius
            {
                hits.write(PlayerHit { pos: pilot.curr });
                touched = true;
            }
        }
    }
}

pub(super) fn segment_size(i: usize) -> f32 {
    0.74 - 0.038 * i as f32
}

pub(super) fn leviathan(
    c: &mut Commands,
    root: Entity,
    eye: &mut Guardian,
    pos: &mut PlanePos,
    pilot: Vec2,
    level: &LevelData,
    ammo: &BulletAssets,
    dt: f32,
) {
    let t = eye.cycle;
    let phase = eye.phase;
    let duration = 6.4 - phase as f32 * 0.55;
    let high = eye.turns.is_multiple_of(2);
    let rise = (std::f32::consts::PI * t / duration).sin();
    let target = Vec2::new(
        11.5 - (2. + phase as f32) * rise,
        -5.3 + rise * if high { 10.8 } else { 6.1 },
    );
    pos.set(pos.curr.lerp(target, 1. - (-dt * 6.).exp()));
    let open = t >= 0.85 && t < duration - 0.55;
    if open != eye.open {
        eye.open = open;
        if open {
            c.entity(root).insert(InPlane);
        } else {
            c.entity(root).remove::<InPlane>();
        }
    }
    // High breaches drive successive columns out of the water. In a low
    // breach the pearls loop around the eye once, then leave on a tangent.
    if high {
        for i in 0..(4 + phase.min(1)) {
            let beat = 0.96 + i as f32 * 0.68;
            if t < beat && t + dt >= beat {
                let x = 7. - 5.1 * i as f32;
                for k in -3..=3 {
                    let n = k as f32;
                    launch(
                        c,
                        ammo,
                        Vec2::new(x + n * 0.25, -6.8),
                        Vec2::new(-1.3 + n * 0.91, 13.7 - 0.8 * n.abs()),
                        BulletKind::Fork,
                        Motion::Spout,
                    );
                }
            }
        }
    }
    {
        for i in 0..if high { phase + 1 } else { phase + 2 } {
            let beat = 1.1 + i as f32 * 1.13;
            if t < beat && t + dt >= beat {
                let spin = if i % 2 == 0 { 1. } else { -1. };
                for k in 0..14 {
                    let dir = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 14.);
                    launch(
                        c,
                        ammo,
                        pos.curr + dir * 1.6,
                        dir * 7.5,
                        BulletKind::Echo,
                        Motion::Whirlpool(spin),
                    );
                }
            }
        }
    }
    // The eye spits at the pilot while it is open.
    for i in 0..phase + 2 {
        let beat = 1.7 + i as f32 * 0.9;
        if t < beat && t + dt >= beat {
            let bearing = (pilot - pos.curr).normalize_or(Vec2::NEG_X);
            for k in -1..=1 {
                let kind = BulletKind::Echo;
                crate::combat::spawn_bullet(
                    c,
                    &crate::combat::BulletSpawn {
                        pos: pos.curr + bearing * 1.6,
                        vel: Vec2::from_angle(k as f32 * 0.16).rotate(bearing) * 8.5,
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
    if phase > 0 && t < 2.1 && t + dt >= 2.1 {
        let id = if high { "submarine" } else { "serpent" };
        if let Some(def) = level.enemies.get(id) {
            spawn_enemy(c, id, def, Vec2::new(17., -4.5));
        }
    }
    if phase > 0 && t < 0.6 && t + dt >= 0.6 {
        let (id, y) = if high {
            ("cutter", -4.91)
        } else {
            ("tern", 6.6)
        };
        if let Some(def) = level.enemies.get(id) {
            spawn_enemy(c, id, def, Vec2::new(17., y));
        }
    }
    eye.elapsed += dt;
    eye.cycle += dt;
    if eye.cycle >= duration {
        eye.cycle = 0.;
        eye.turns += 1;
    }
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
    fn swells_match_mesh_and_allow_a_safe_spawn() {
        use crate::level::terrain::{TERRAIN_CRASH_RADIUS, TerrainProfile};
        let sea = load_level(level_file_for("ocean")).unwrap();
        let mut profile = TerrainProfile::from_level(&sea);
        profile.ocean_origin = Some(7123.625);
        let mut high = f32::MIN;
        let mut low = f32::MAX;
        for i in 0..1600 {
            let x = 7124. + i as f32;
            let y = profile.ground_y(x);
            high = high.max(y);
            low = low.min(y);
            assert!(
                (profile.ground_y(x + 0.5) - (y + profile.ground_y(x + 1.)) * 0.5).abs() < 0.001
            );
            assert!(profile.collides(x, y + 0.35, TERRAIN_CRASH_RADIUS));
            assert!(!profile.collides(x, profile.safe_spawn_y(x), TERRAIN_CRASH_RADIUS));
        }
        assert!(high - low > 4. && high < 0.);
    }

    #[test]
    fn fleet_has_new_models_and_four_patrols() {
        let sea = load_level(level_file_for("ocean")).unwrap();
        let mut totals = [0; 4];
        for e in &sea.events {
            if let EventKind::Spawn { enemy, count, .. } = &e.kind {
                let model = &sea.enemies[enemy].model;
                assert!(forms::ocean::NAMES.contains(&model.as_str()));
                totals[(e.t / 60.) as usize] += count;
            }
        }
        assert!(totals.windows(2).all(|p| p[0] < p[1]), "{totals:?}");
        for (id, _) in LEVELS.into_iter().take_while(|(id, _)| *id != "ocean") {
            let previous = load_level(level_file_for(id)).unwrap();
            assert!(
                sea.enemies
                    .values()
                    .all(|new| previous.enemies.values().all(|old| old.model != new.model))
            );
        }
    }
}

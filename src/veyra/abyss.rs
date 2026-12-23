//! The Archivist records the pilot's path. Its open pearl follows the
//! inverted depth of the recording while an echo retraces the original.
use super::*;
use crate::{
    combat::{BulletAssets, BulletKind, BulletSpawn, Faction, spawn_bullet},
    level::terrain::TerrainProfile,
};

const RECORD: f32 = 2.4;
const INTERVAL: f32 = 0.1;
pub(super) const SAMPLES: usize = 25;
pub(super) const RADIUS: f32 = 0.68;

#[derive(Default)]
pub(super) struct Memory {
    pub trail: Vec<Vec2>,
    pub ghosts: [Option<Vec2>; 2],
    pub warning: bool,
}

impl Memory {
    pub fn label(&self) -> &'static str {
        if self.ghosts[0].is_some() {
            "ARCHIVIST / FIRE"
        } else if self.warning {
            "ARCHIVIST / EVADE"
        } else {
            "THE ARCHIVIST"
        }
    }
    fn sample(&self, u: f32) -> Vec2 {
        let n = self.trail.len().saturating_sub(1);
        let x = u.clamp(0., 1.) * n as f32;
        let i = x as usize;
        self.trail[i].lerp(self.trail[(i + 1).min(n)], x.fract())
    }
}

pub(super) fn archive(
    c: &mut Commands,
    root: Entity,
    eye: &mut Guardian,
    pos: &mut PlanePos,
    pilot: Vec2,
    dt: f32,
    sound: &mut MessageWriter<SoundCue>,
    ammo: &BulletAssets,
) {
    let t = eye.cycle;
    let release = RECORD + 0.9 - eye.phase as f32 * 0.1;
    let duration = 4.2 - eye.phase as f32 * 0.24;
    let memory = &mut eye.memory;
    if t == 0. {
        memory.trail.clear();
        memory.ghosts = [None; 2];
    }
    if memory.trail.len() < SAMPLES && t >= memory.trail.len() as f32 * INTERVAL {
        memory.trail.push(pilot);
    }
    memory.warning = t >= RECORD && t < release;
    if t < RECORD && t + dt >= RECORD {
        sound.write(SoundCue::Lock);
    }
    let open = t >= release;
    if open != eye.open {
        eye.open = open;
        if open {
            c.entity(root).insert(InPlane);
            sound.write(SoundCue::BossEmerge);
        } else {
            c.entity(root).remove::<InPlane>();
        }
    }
    let mut depth = -0.55 * pilot.y;
    if open {
        let u = ((t - release) / duration).clamp(0., 1.);
        let trace = memory.sample(1. - u);
        depth = -0.55 * trace.y;
        memory.ghosts[0] = Some(trace);
        // The second echo reads the same route forwards, reflected across
        // the centreline. Its dots are shown during recording as well.
        if eye.phase >= 1 {
            memory.ghosts[1] = Some(memory.sample(u) * Vec2::new(1., -1.));
        }
        // Fire outwards from the recorded path. Leave a small safe pocket
        // around the echo and never materialise a shot on top of the pilot.
        for beat in 0..(4 + eye.phase) {
            let when = release + 0.32 + beat as f32 * 0.72;
            if t < when && t + dt >= when {
                let origin = memory.ghosts[beat % 2].unwrap_or(trace);
                let angle = if eye.phase == 2 {
                    beat as f32 * 0.73
                } else {
                    0.
                };
                // Two shots at first, a cross once the second echo has joined.
                let ways = if eye.phase == 0 { 2 } else { 4 };
                for way in 0..ways {
                    let dir = Vec2::from_angle(angle + way as f32 * std::f32::consts::TAU / ways as f32);
                    let p = origin + dir * 0.75;
                    if p.distance(pilot) < 1.1 {
                        continue;
                    }
                    let kind = BulletKind::Orb;
                    spawn_bullet(
                        c,
                        &BulletSpawn {
                            pos: p,
                            vel: dir * 6.5,
                            radius: kind.radius(),
                            damage: 1,
                            faction: Faction::Enemy,
                            kind,
                        },
                        ammo,
                    );
                }
            }
        }
    }
    let target = Vec2::new(
        9.8 + 0.8 * (eye.elapsed * 1.3).cos(),
        depth.clamp(-3.7, 4.2),
    );
    pos.set(pos.curr.lerp(target, 1. - (-dt * 5.).exp()));
    eye.elapsed += dt;
    eye.cycle += dt;
    if eye.cycle >= release + duration {
        eye.cycle = 0.;
    }
}

/// Where the echoes are and will be over the next second. The player sees the
/// recorded route as dots.
#[cfg(test)]
pub(super) fn ahead(eye: &Guardian) -> Vec<(Vec2, f32)> {
    let release = RECORD + 0.9 - eye.phase as f32 * 0.1;
    let duration = 4.2 - eye.phase as f32 * 0.24;
    if eye.cycle < RECORD {
        return Vec::new();
    }
    (0..=5)
        .map(|i| (eye.cycle + i as f32 * 0.2 - release) / duration)
        .filter(|u| (0.0..=1.).contains(u))
        .flat_map(|u| {
            let second = (eye.phase >= 1).then(|| eye.memory.sample(u) * Vec2::new(1., -1.));
            [Some(eye.memory.sample(1. - u)), second]
        })
        .flatten()
        .map(|at| (at, RADIUS))
        .collect()
}

fn touch_echo(
    eyes: Query<&Guardian>,
    players: Query<(&PlanePos, &Collider), (With<Player>, Without<Invulnerable>)>,
    mut hit: MessageWriter<PlayerHit>,
) {
    let Ok((pilot, r)) = players.single() else {
        return;
    };
    for eye in &eyes {
        if eye.open
            && eye.dying == 0.
            && eye
                .memory
                .ghosts
                .iter()
                .flatten()
                .any(|q| q.distance(pilot.curr) < RADIUS + r.radius)
        {
            hit.write(PlayerHit { pos: pilot.curr });
        }
    }
}

// Keep the ship and clock alive as the camera passes through the surface.
// Take over only vertical movement for the short, hazard-free dive.
fn dive(
    mut terrain: ResMut<TerrainProfile>,
    eyes: Query<&Guardian>,
    mut players: Query<&mut PlanePos, With<Player>>,
    time: Res<Time<Fixed>>,
) {
    if terrain.ocean_origin.is_none() {
        return;
    }
    let Some(dying) = eyes.iter().next().map(|g| g.dying) else {
        return;
    };
    if dying <= 0. {
        if terrain.dive != 0. {
            terrain.dive = 0.;
        }
        return;
    }
    let d = (dying / 4.85).clamp(0., 1.);
    terrain.dive = d;
    for mut pos in &mut players {
        let y = -6.4 * (std::f32::consts::PI * d).sin();
        pos.curr.y = pos.prev.y.lerp(y, 1. - (-time.delta_secs() * 5.).exp());
    }
}

pub(super) fn build(app: &mut App) {
    app.add_systems(
        FixedUpdate,
        (
            dive.after(GameSet::Movement)
                .before(GameSet::Spawn)
                .run_if(resource_exists::<TerrainProfile>)
                .run_if(in_state(crate::state::AppState::Playing)),
            touch_echo.in_set(GameSet::Collision),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{
        LEVELS,
        data::{EventKind, load_level},
        level_file_for,
        timeline::CurrentLevel,
    };

    #[test]
    fn repeat_fire_steps_up_gently_throughout_the_campaign() {
        let intervals = LEVELS.map(|(id, _)| {
            CurrentLevel {
                id: id.into(),
                origin: 0.,
            }
            .repeat_interval()
        });
        assert_eq!(intervals[0], 1.);
        for pair in intervals.windows(2) {
            assert!(pair[1] < pair[0] && pair[1] > pair[0] * 0.98);
        }
    }

    #[test]
    fn returning_patrols_stay_within_budget_and_each_minute_steps_up() {
        let level = load_level(level_file_for("abyss")).unwrap();
        let count = |data: &LevelData| {
            let mut waves = [0u32; 4];
            for event in &data.events {
                if let EventKind::Spawn { enemy, count, .. } = &event.kind {
                    assert!(data.enemies.contains_key(enemy));
                    waves[(event.t / 60.) as usize] += count;
                }
            }
            waves
        };
        let ocean = load_level(level_file_for("ocean")).unwrap();
        for (old, new) in count(&ocean).into_iter().zip(count(&level)) {
            assert!(new > old && new * 100 <= old * 106);
        }
        let mut previous = std::collections::HashSet::new();
        for (id, _) in LEVELS.into_iter().take_while(|(id, _)| *id != "abyss") {
            let data = load_level(level_file_for(id)).unwrap();
            previous.extend(data.enemies.into_values().map(|u| u.model));
        }
        let mut models = std::collections::HashSet::new();
        let mut patrols = [[0u32; 2]; 4];
        for event in &level.events {
            if let EventKind::Spawn { enemy, count, .. } = &event.kind {
                let model = level.enemies[enemy].model.as_str();
                models.insert(model);
                if previous.contains(model) {
                    let i = match model {
                        "submarine" => 0,
                        "serpent" => 1,
                        _ => panic!("unexpected returning model {model}"),
                    };
                    patrols[(event.t / 60.) as usize][i] += count;
                } else {
                    assert!(forms::abyss::NAMES.contains(&model));
                }
            }
        }
        assert!(models.iter().filter(|m| previous.contains(**m)).count() * 5 <= models.len());
        for ([subs, snakes], total) in patrols.into_iter().zip(count(&level)) {
            assert!(subs > 0 && snakes > 0 && (subs + snakes) * 5 <= total);
        }
    }
}

//! The city communicates each attack before releasing its defenders.
//! Warnings and combat share the fixed level clock, including on continue.
mod bastion;
pub(crate) mod ocean;
mod abyss;
mod caldera;
mod orbit;
pub(crate) mod moon;
pub(crate) mod maze;
mod forms;
pub(crate) use forms::{DefenderModels, frontier};
mod scenery;

use crate::{
    audio::SoundCue,
    boss::{
        Boss, BossHealth,
        sandworm::{BossPart, clear_enemy_bullets},
    },
    combat::{Bullet, Health, Hostile, Invulnerable, PlayerHit, ScriptedDeath},
    core::{Collider, Depth, GameSet, InPlane, PlanePos},
    enemies::{Enemy, PathDef, SwarmMember, SwarmRegistry, spawn_enemy},
    flock::{FlockIds, FlockLeader, FlockMember, Scattered},
    level::{biome::Biome, campaign::LevelComplete, data::LevelData, timeline::LevelClock},
    mechanics::{
        lives::Lives,
        score::{Score, add_score},
    },
    player::Player,
};
use bevy::prelude::*;
use serde::Deserialize;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Attack {
    Roots,
    Wings,
    Divers,
    Portcullis,
}

// Omit three consecutive ranks. Both the beacon and the formation use
// the authored height as the exact midpoint of the opening.
fn shutter_y(i: u32, height: f32) -> f32 {
    let below = ((height + 5.) / 0.75).round() as i32 - 1;
    let rank = i as i32 - below;
    height + 0.75 * (if rank < 0 { rank - 1 } else { rank + 2 }) as f32
}
impl Attack {
    fn windup(self) -> f32 {
        match self {
            Self::Wings => 1.2,
            _ => 1.5,
        }
    }
}
#[derive(Component)]
struct Warning {
    attack: Attack,
    count: u32,
    height: f32,
    start: f32,
}
pub(crate) fn warn_wave(c: &mut Commands, attack: Attack, count: u32, height: f32, start: f32) {
    c.spawn((
        Warning {
            attack,
            count,
            height,
            start,
        },
        BossPart,
    ));
}

/// A carriage passes the launch point as the third note sounds. Project
/// its centre onto the play plane from the 30-degree camera.
fn launch_point(t: f32) -> Vec2 {
    if t >= 240. {
        return Vec2::new(11., 6.8);
    }
    let s = t - 105.;
    let x = 19.6 - (19.6 + s * 6.).rem_euclid(5.6);
    let p = scenery::train_position(x, s);
    p.truncate() * 34. / (34. - p.z)
}

fn release(
    mut c: Commands,
    clock: Res<LevelClock>,
    level: Res<LevelData>,
    waves: Query<(Entity, &Warning)>,
    player: Query<&PlanePos, With<Player>>,
    mut swarms: ResMut<SwarmRegistry>,
    mut flocks: ResMut<FlockIds>,
    mut guardian: Query<&mut Guardian>,
    mut sound: MessageWriter<SoundCue>,
) {
    for (entity, w) in &waves {
        if clock.t < w.start + w.attack.windup() {
            continue;
        }
        c.entity(entity).despawn();
        let aim = player
            .iter()
            .next()
            .map_or(0., |p| p.curr.y)
            .clamp(-4.3, 8.);
        let city = level.biome == Biome::City;
        let key = match w.attack {
            Attack::Portcullis => "shutter",
            Attack::Roots => "root",
            Attack::Divers => "diver",
            Attack::Wings => "sentinel",
        };
        let Some(base) = level.enemies.get(key) else {
            continue;
        };
        let swarm = swarms.register(w.count, base.drop);
        let flock = flocks.allocate();
        if w.attack == Attack::Divers {
            sound.write(SoundCue::Lock);
        }
        for i in 0..w.count {
            let k = i as f32;
            let side = if i % 2 == 0 { 1. } else { -1. };
            let id = if w.attack == Attack::Wings && i > 0 {
                "wing"
            } else {
                key
            };
            let Some(mut def) = level.enemies.get(id).cloned() else {
                continue;
            };
            let pos = match w.attack {
                Attack::Portcullis => Vec2::new(17., shutter_y(i, w.height)),
                Attack::Roots if city => {
                    // Paired augers climb in two helices around the beacon.
                    let lane = (w.height + side * 1.65).clamp(-3., 6.5);
                    def.path = PathDef::FromDepth {
                        start_z: -8.,
                        arrive_secs: 0.48 + (i / 2) as f32 * 0.17,
                        then: Box::new(PathDef::Curve {
                            via: Vec2::new(1.7 * side, lane + 4.),
                            to: Vec2::new(-6., lane + 4.),
                            secs: 1.18,
                        }),
                    };
                    Vec2::new(9.5 + side * 0.9, -4.)
                }
                Attack::Roots => {
                    // Curl up out of the socket, then skim along the tangent.
                    let rise = if guardian.is_empty() {
                        (3.2 + 0.56 * w.height + 0.54 * (aim + 1.)).clamp(2.2, 10.4)
                    } else {
                        w.height + 4.2
                    };
                    let rise = rise + 1.06 * side + 0.58 * (k * 1.7).sin();
                    def.path = PathDef::FromDepth {
                        start_z: -9.,
                        arrive_secs: 0.56 + k * 0.095,
                        then: Box::new(PathDef::Curve {
                            via: Vec2::new(-1., rise),
                            to: Vec2::new(-7., rise),
                            secs: 1.0,
                        }),
                    };
                    Vec2::new(7.7 + k * 0.26, -4.1 + side * 0.36)
                }
                Attack::Divers => {
                    let start = launch_point(w.start + w.attack.windup())
                        + Vec2::new((k - 4.) * 0.38, side * 0.29);
                    // The rear pair peels away to catch an early dodge.
                    let lane = if city {
                        // Successive pairs fan out from the locked altitude.
                        (aim + side * (i / 2) as f32 * 0.73).clamp(-4., 8.)
                    } else if i + 2 >= w.count {
                        (aim + side * 2.35).clamp(-4., 8.)
                    } else {
                        aim
                    };
                    def.path = PathDef::FromDepth {
                        start_z: -12.,
                        arrive_secs: 0.62 + k * 0.113,
                        then: Box::new(PathDef::Curve {
                            via: Vec2::new(-2., lane - start.y),
                            to: Vec2::new(-10., lane - start.y),
                            secs: 1.24,
                        }),
                    };
                    start
                }
                Attack::Wings => {
                    if i == 0 {
                        Vec2::new(17., w.height - 1.6)
                    } else {
                        let rank = ((i - 1) / 2) as f32;
                        Vec2::new(
                            17.95 + rank * 0.78,
                            w.height + side * (1.65 + 0.23 * (rank * 0.7).sin()),
                        )
                    }
                }
            };
            // Only spaced members of a swarm shoot. Their delay starts
            // after the individual emergence, so the volley travels in waves.
            if let PathDef::FromDepth { arrive_secs, .. } = &def.path {
                let stride = if w.attack == Attack::Roots { 5 } else { 3 };
                if i % stride != 0 {
                    def.fire = None;
                } else if let Some(fire) = def.fire.as_mut() {
                    fire.start_delay += *arrive_secs;
                }
            }
            let unit = spawn_enemy(&mut c, id, &def, pos);
            c.entity(unit).insert((SwarmMember(swarm), crate::enemy_ai::Scripted));
            if w.attack == Attack::Roots {
                c.entity(unit).insert(crate::enemies::PopsUp);
            }
            if w.attack == Attack::Wings {
                if i == 0 {
                    c.entity(unit).insert(FlockLeader(flock));
                    if let Ok(mut eye) = guardian.single_mut() {
                        eye.leader = Some(unit);
                    }
                } else {
                    c.entity(unit).insert(FlockMember {
                        flock,
                        seed: k * 1.37,
                    });
                }
            }
        }
    }
}

fn contact(
    level: Res<LevelData>,
    units: Query<(&PlanePos, &Collider), (With<Enemy>, With<InPlane>, Without<Scattered>)>,
    mut bosses: Query<(&PlanePos, &Collider, &mut Guardian), With<InPlane>>,
    player: Query<(&PlanePos, &Collider), (With<Player>, Without<Invulnerable>)>,
    moon: Res<moon::MoonSky>,
    mut hit: MessageWriter<PlayerHit>,
) {
    if !level.biome.is_veyra() && !matches!(level.biome, Biome::Ocean | Biome::Abyss | Biome::Caldera | Biome::Orbit | Biome::Moon) {
        return;
    }
    let Ok((p, r)) = player.single() else { return };
    let touches = |(q, s): (&PlanePos, &Collider)| p.curr.distance(q.curr) < r.radius + s.radius;
    // The Pulse exposes its core during the rush. A shield can absorb
    // the impact without a second hit from the same pass.
    let ram = level.biome == Biome::City
        && bosses.iter_mut().any(|(q, s, mut eye)| {
            if eye.phase != 2 || eye.ram_hit || !touches((q, s)) {
                return false;
            }
            eye.ram_hit = true;
            true
        });
    // The moon's body is as hard as any hull until it breaks.
    let crash = level.biome == Biome::Moon && moon.solid() && p.curr.distance(moon.centre) < moon.radius + r.radius;
    if ram || crash || units.iter().any(touches) {
        hit.write(PlayerHit { pos: p.curr });
    }
}

#[derive(Component, Default)]
pub(crate) struct Guardian {
    phase: usize,
    elapsed: f32,
    cycle: f32,
    turns: u32,
    open: bool,
    dying: f32,
    leader: Option<Entity>,
    bonus: bool,
    ram_hit: bool,
    memory: abyss::Memory,
    rig: orbit::Rig,
    /// Seconds since the guardian appeared.
    age: f32,
}
/// What the player sees coming besides bullets and bodies: echoes to keep
/// away from, as (centre, radius), and gaps to fly through, as (left, right,
/// bottom, top).
#[cfg(test)]
pub(crate) fn dangers(world: &mut World) -> (Vec<(Vec2, f32)>, Vec<[f32; 4]>) {
    let biome = world.resource::<LevelData>().biome;
    let mut eyes = world.query::<&Guardian>();
    let Some(eye) = eyes.iter(world).next().filter(|eye| eye.dying == 0.) else {
        return default();
    };
    let echoes = if biome == Biome::Abyss { abyss::ahead(eye) } else { Vec::new() };
    let gaps = (0..caldera::N)
        .filter(|_| biome == Biome::Caldera)
        .filter_map(|i| {
            let gap = caldera::passage(i, 245., Some(eye));
            let half = 2.3 - 0.19 * eye.phase as f32;
            let (bottom, top) = match gap.warning {
                Some(y) => (y - half, y + half),
                None if gap.bottom > caldera::FLOOR => (gap.bottom, gap.top),
                None => return None,
            };
            let x = caldera::column(i);
            Some([x - 2.3, x + 2.3, bottom, top])
        })
        .collect();
    (echoes, gaps)
}

pub(crate) fn spawn_guardian(c: &mut Commands, biome: Biome) {
    let (name, hp) = if biome == Biome::Moon {
        ("THE HOLLOW MOON", 1300)
    } else if biome == Biome::Orbit {
        ("THE ORRERY", 1000)
    } else if biome == Biome::Caldera {
        ("THE WORLDSMITH", 1200)
    } else if biome == Biome::Abyss {
        ("THE ARCHIVIST", 1030)
    } else if biome == Biome::Ocean {
        ("THE LEVIATHAN", 1000)
    } else if biome == Biome::Maze {
        ("THE CARTOGRAPHER", 1150)
    } else if biome == Biome::City {
        ("THE PULSE", 600)
    } else {
        ("THE WATCHER", 520)
    };
    let p = Vec2::new(20., 1.);
    c.spawn((
        Boss,
        BossPart,
        Guardian::default(),
        Health { hp, max: hp },
        Hostile,
        ScriptedDeath,
        Collider { radius: 1.46 },
        PlanePos::new(p),
        Depth(0.),
        Transform::from_translation(p.extend(0.)),
        Visibility::Inherited,
    ));
    c.insert_resource(BossHealth {
        name: name.into(),
        frac: 1.,
    });
}

fn guard(
    mut c: Commands,
    time: Res<Time<Fixed>>,
    clock: Res<LevelClock>,
    mut eyes: Query<(Entity, &mut Guardian, &Health, &mut PlanePos), Without<Player>>,
    mut player: Query<&mut PlanePos, With<Player>>,
    ammo: Res<crate::combat::BulletAssets>,
    level: Res<LevelData>,
    mut hud: Option<ResMut<BossHealth>>,
    mut sound: MessageWriter<SoundCue>,
    bullets: Query<(Entity, &Bullet)>,
    units: Query<Entity, Or<(With<Enemy>, With<Warning>)>>,
    mut kills: MessageReader<crate::combat::EnemyKilled>,
    mut score: ResMut<Score>,
    lives: Res<Lives>,
    mut done: MessageWriter<LevelComplete>,
) {
    let Ok((root, mut eye, hp, mut pos)) = eyes.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    eye.age += dt;
    let frac = (hp.hp as f32 / hp.max as f32).max(0.);
    if let Some(hud) = hud.as_mut() {
        hud.frac = frac;
    }
    if hp.hp <= 0 {
        if eye.dying == 0. {
            c.entity(root).remove::<InPlane>();
            clear_enemy_bullets(&mut c, &bullets);
            for unit in &units {
                c.entity(unit).try_despawn();
            }
            sound.write(SoundCue::Breath);
        }
        eye.dying += dt;
        eye.open = false;
        let finale = if level.biome == Biome::Moon { moon::FINALE } else { 5. };
        if level.biome == Biome::Moon
            && let Some(hud) = hud.as_mut()
        {
            hud.name = moon::label(&eye).into();
        }
        if eye.dying >= finale && lives.0 > 0 {
            c.entity(root).despawn();
            c.remove_resource::<BossHealth>();
            add_score(&mut score, 25000);
            done.write(LevelComplete);
        }
        return;
    }
    let phase = if frac <= 0.35 {
        2
    } else if frac <= 0.7 {
        1
    } else {
        0
    };
    if phase != eye.phase {
        eye.phase = phase;
        eye.elapsed = 0.;
        eye.cycle = 0.;
        eye.bonus = false;
        eye.leader = None;
        sound.write(SoundCue::BossPhase);
    }
    if level.biome == Biome::Moon {
        let pilot = player.iter().next().map_or(Vec2::ZERO, |p| p.curr);
        moon::hollow_moon(&mut c, root, &mut eye, &mut pos, pilot, dt, &mut sound, &ammo);
        let drift = moon::pull(&eye, pilot);
        if drift != Vec2::ZERO
            && let Some(mut ship) = player.iter_mut().next()
        {
            let limit = Vec2::new(crate::core::PLAY_HALF_W - 0.6, crate::core::PLAY_HALF_H - 0.6);
            ship.curr = (ship.curr + drift * dt).clamp(-limit, limit);
        }
        if let Some(hud) = hud.as_mut() {
            hud.name = moon::label(&eye).into();
        }
        return;
    }
    if level.biome == Biome::Orbit {
        let pilot = player.iter().next().map_or(Vec2::ZERO, |p| p.curr);
        orbit::orrery(&mut c, root, &mut eye, &mut pos, pilot, clock.t, dt, &mut sound, &ammo);
        if let Some(hud) = hud.as_mut() {
            hud.name = orbit::label(&eye, clock.t).into();
        }
        return;
    }
    if level.biome == Biome::Caldera {
        let pilot = player.iter().next().map_or(Vec2::ZERO, |p| p.curr);
        caldera::forge(&mut c, root, &mut eye, &mut pos, pilot, dt, &mut sound, &ammo);
        if let Some(hud) = hud.as_mut() {
            hud.name = if eye.open {
                "WORLDSMITH / FIRE"
            } else if eye.cycle > 0.25 {
                "WORLDSMITH / FIND THE GAP"
            } else {
                "THE WORLDSMITH"
            }.into();
        }
        return;
    }
    if level.biome == Biome::Abyss {
        let pilot = player.iter().next().map_or(Vec2::ZERO, |p| p.curr);
        abyss::archive(&mut c, root, &mut eye, &mut pos, pilot, dt, &mut sound, &ammo);
        if let Some(hud) = hud.as_mut() {
            hud.name = eye.memory.label().into();
        }
        return;
    }
    if level.biome == Biome::Ocean {
        let pilot = player.iter().next().map_or(Vec2::ZERO, |p| p.curr);
        ocean::leviathan(&mut c, root, &mut eye, &mut pos, pilot, &level, &ammo, dt);
        return;
    }
    if level.biome == Biome::Maze {
        let pilot = player.iter().next().map_or(Vec2::ZERO, |p| p.curr);
        maze::cartographer(&mut c, root, &mut eye, &mut pos, pilot, &level, &ammo, dt);
        return;
    }
    if kills.read().any(|k| Some(k.entity) == eye.leader) {
        eye.bonus = true;
    }
    let side = if eye.turns.is_multiple_of(2) { 1. } else { -1. };
    let y = 1.5 + side * 2.35;
    let pulse = level.biome == Biome::City;
    let target = if pulse {
        // Follow the opening, then sweep forward through it on the last beat.
        let surge = if phase == 2 {
            (eye.cycle * 0.62).sin().powi(4)
        } else {
            0.
        };
        Vec2::new(10.5 - 8. * surge, y + 0.85 * (eye.elapsed * 2.).sin())
    } else {
        Vec2::new(10.5, if phase == 1 { y } else { 1.5 + side * 1.8 })
    };
    let p = pos.curr.lerp(target, 1. - (-dt * 3.).exp());
    pos.set(p);
    let t = eye.cycle;
    if pulse && t == 0. {
        warn_wave(&mut c, Attack::Portcullis, 16, y, clock.t);
    } else if t == 0. {
        let a = [Attack::Roots, Attack::Wings, Attack::Divers][phase];
        warn_wave(&mut c, a, [14, 17, 8][phase], y, clock.t);
    }
    if pulse && phase >= 1 && t < 2.5 && t + dt >= 2.5 {
        warn_wave(&mut c, Attack::Divers, 6, y, clock.t);
    } else if !pulse && phase == 2 && t < 2. && t + dt >= 2. {
        warn_wave(&mut c, Attack::Roots, 10, 0., clock.t);
    }
    use crate::combat::{BulletKind, trajectories::{Motion, launch}};
    for burst in 0..=phase {
        let when = 0.76 + burst as f32 * 1.52;
        if t < when && t + dt >= when {
            if pulse {
                // Pairs of intertwined rails exchange lanes every half-period.
                for side in [-1., 1.] {
                    for i in 0..3 {
                        launch(&mut c, &ammo, p + Vec2::new(i as f32 * 0.88, side * 0.46),
                            Vec2::NEG_X * (7.6 + phase as f32), BulletKind::Fork, Motion::Weave(side));
                    }
                }
            } else {
                // Satellites pause around the iris before taking one bearing.
                let count = 4 + phase;
                for i in 0..count {
                    let dir = Vec2::from_angle((i as f32 - (count - 1) as f32 * 0.5) * 0.6);
                    launch(&mut c, &ammo, p, -dir * 13., BulletKind::Orb, Motion::Ambush);
                }
            }
        }
    }
    let start = if pulse { 1.55 } else { [3., 1.2, 2.4][phase] };
    let end = start + [2.55, 2.1, 1.9][phase] + if eye.bonus { 1.25 } else { 0. };
    let open = t >= start && t < end;
    if open != eye.open {
        if open {
            // The iris opens with one parryable fan, then stays exposed.
            if let (Ok(pilot), Some(fire)) = (
                player.single(),
                level.enemies.get("scout").and_then(|d| d.fire.as_ref()),
            ) {
                crate::enemies::fire_pattern(&mut c, &ammo, fire, p, pilot.curr, eye.turns);
            }
            c.entity(root).insert(InPlane);
        } else {
            c.entity(root).remove::<InPlane>();
        }
        eye.open = open;
    }
    eye.elapsed += dt;
    eye.cycle += dt;
    if eye.cycle >= end + 1. {
        eye.turns += 1;
        eye.ram_hit = false;
        eye.cycle = 0.;
        eye.bonus = false;
        eye.leader = None;
    }
}

fn tones(
    clock: Res<LevelClock>,
    level: Res<LevelData>,
    waves: Query<&Warning, Added<Warning>>,
    mut sound: MessageWriter<SoundCue>,
) {
    if !level.biome.is_veyra() {
        return;
    }
    for wave in &waves {
        sound.write(match wave.attack {
            Attack::Roots => SoundCue::Breath,
            Attack::Portcullis | Attack::Wings => SoundCue::Shield,
            Attack::Divers => SoundCue::Train,
        });
    }
    if clock.prev_t < 240. && clock.t >= 240. || clock.prev_t == 240. && clock.t == 240. {
        sound.write(SoundCue::Watcher);
    }
}
pub(crate) fn build(app: &mut App) {
    app.add_systems(
        FixedUpdate,
        (
            guard.in_set(GameSet::Movement),
            bastion::defend.in_set(GameSet::Movement),
            (tones, release)
                .chain()
                .after(crate::level::enqueue_level_events)
                .in_set(GameSet::Spawn),
            contact.in_set(GameSet::Collision),
        )
            .run_if(resource_exists::<LevelData>),
    );
    app.add_systems(FixedUpdate, ocean::coil.in_set(GameSet::Movement).after(crate::enemies::advance_enemies));
    app.init_resource::<moon::MoonSky>().add_systems(
        FixedUpdate,
        moon::chart
            .after(guard)
            .run_if(resource_exists::<LevelData>)
            .run_if(resource_exists::<LevelClock>),
    );
    abyss::build(app);
    caldera::build(app);
    maze::build(app);
    scenery::build(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        GamePlugin,
        level::{
            LevelPlugin,
            biome::{Biome, BiomeMap},
            campaign::start_level,
            data::{EventKind, parse_level},
            timeline::{restart_from_section, section_at},
        },
        state::AppState,
    };
    use bevy::state::app::StatesPlugin;

    fn app_at(section: usize) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, GamePlugin, LevelPlugin));
        app.update();
        app.update();
        start_level(app.world_mut(), "suburbs");
        restart_from_section(app.world_mut(), section);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.world_mut().run_schedule(StateTransition);
        app
    }
    fn ticks(world: &mut World, n: usize) {
        for _ in 0..n {
            world
                .resource_mut::<Time<Fixed>>()
                .advance_by(std::time::Duration::from_secs_f32(1. / 120.));
            world.run_schedule(FixedUpdate);
        }
    }
    #[test]
    fn inner_city_has_its_own_models_and_ammunition() {
        let city = parse_level(include_str!("../../assets/levels/city.ron")).unwrap();
        let mut models = std::collections::HashSet::new();
        let mut ammo = Vec::new();
        for unit in city.enemies.values() {
            assert!(models.insert(unit.model.as_str()));
            assert!(forms::DEFENDERS.contains(&unit.model.as_str()));
            if let Some(fire) = &unit.fire {
                ammo.push(fire.bullet);
            }
        }
        for kind in [
            crate::combat::BulletKind::Echo,
            crate::combat::BulletKind::Fork,
            crate::combat::BulletKind::Comet,
        ] {
            assert!(ammo.contains(&kind));
        }
        for id in ["desert", "savanna", "suburbs"] {
            let old = crate::level::data::load_level(crate::level::level_file_for(id)).unwrap();
            for unit in old.enemies.values() {
                assert!(!models.contains(unit.model.as_str()));
                if let Some(fire) = &unit.fire {
                    assert!(!ammo.contains(&fire.bullet));
                }
            }
        }
    }

    #[test]
    fn city_walls_leave_the_marked_lane_open() {
        let level = parse_level(include_str!("../../assets/levels/city.ron")).unwrap();
        assert_eq!(level.biome, Biome::City);
        assert_eq!(level.next.as_deref(), Some("maze"));
        let mut walls = [0; 5];
        for event in &level.events {
            if let EventKind::Defence {
                attack: Attack::Portcullis,
                count,
                height,
            } = event.kind
            {
                walls[section_at(&level.sections, event.t)] += 1;
                let rows: Vec<_> = (0..count).map(|i| shutter_y(i, height)).collect();
                assert!(rows[0] <= -4.5 && rows.last().unwrap() >= &8.);
                assert!(rows.iter().all(|y| (y - height).abs() >= 1.5));
                assert_eq!(rows.windows(2).filter(|r| r[1] - r[0] > 0.8).count(), 1);
            }
        }
        assert!(walls[..4].iter().all(|n| *n > 0));
    }

    #[test]
    fn only_a_live_pulse_rush_hits_once_per_pass() {
        let mut world = World::new();
        let data = parse_level(include_str!("../../assets/levels/city.ron")).unwrap();
        world.insert_resource(data);
        world.init_resource::<Messages<PlayerHit>>();
        world.init_resource::<moon::MoonSky>();
        let player = world
            .spawn((Player, PlanePos::new(Vec2::ZERO), Collider { radius: 0.1 }))
            .id();
        let boss = world
            .spawn((
                Guardian::default(),
                PlanePos::new(Vec2::X),
                Collider { radius: 1.46 },
                InPlane,
            ))
            .id();
        let mut schedule = Schedule::default();
        schedule.add_systems(contact);
        let mut hits = |world: &mut World| {
            schedule.run(world);
            world.resource_mut::<Messages<PlayerHit>>().drain().count()
        };
        assert_eq!(hits(&mut world), 0);
        world.get_mut::<Guardian>(boss).unwrap().phase = 2;
        world.resource_mut::<LevelData>().biome = Biome::Suburbs;
        assert_eq!(hits(&mut world), 0);
        world.resource_mut::<LevelData>().biome = Biome::City;
        world.entity_mut(boss).remove::<InPlane>();
        assert_eq!(hits(&mut world), 0);
        world.entity_mut(boss).insert(InPlane);
        world.entity_mut(player).insert(Invulnerable { secs: 1. });
        assert_eq!(hits(&mut world), 0);
        world.entity_mut(player).remove::<Invulnerable>();
        assert_eq!(hits(&mut world), 1);
        assert_eq!(hits(&mut world), 0);
    }

    #[test]
    fn the_moon_is_solid_until_it_breaks() {
        let mut world = World::new();
        world.insert_resource(parse_level(include_str!("../../assets/levels/moon.ron")).unwrap());
        world.init_resource::<Messages<PlayerHit>>();
        world.insert_resource(moon::MoonSky { arrive: 1., centre: moon::CENTRE, radius: moon::RADIUS, ..default() });
        let player = world
            .spawn((Player, PlanePos::new(moon::limb(moon::IRIS, -0.5)), Collider { radius: 0.1 }))
            .id();
        let mut schedule = Schedule::default();
        schedule.add_systems(contact);
        let mut hits = |world: &mut World| {
            schedule.run(world);
            world.resource_mut::<Messages<PlayerHit>>().drain().count()
        };
        assert_eq!(hits(&mut world), 1);
        world.resource_mut::<moon::MoonSky>().burst = 0.5;
        assert_eq!(hits(&mut world), 0, "a broken moon is debris, not a wall");
        world.resource_mut::<moon::MoonSky>().burst = 0.;
        world.resource_mut::<moon::MoonSky>().arrive = 0.6;
        assert_eq!(hits(&mut world), 0, "the moon is still rolling in");
        world.resource_mut::<moon::MoonSky>().arrive = 1.;
        world.get_mut::<PlanePos>(player).unwrap().curr = moon::limb(moon::IRIS, 1.);
        assert_eq!(hits(&mut world), 0, "above the surface");
    }

    #[test]
    fn cartographer_restarts_armoured_and_clears_its_escorts() {
        let mut app = app_at(0);
        let w = app.world_mut();
        start_level(w, "maze");
        for _ in 0..2 {
            restart_from_section(w, 4);
            ticks(w, 10);
            assert!(w.query::<&Enemy>().iter(w).next().is_none());
            assert!(w.query::<&Bullet>().iter(w).next().is_none());
            let (id, g) = w.query::<(Entity, &Guardian)>().single(w).unwrap();
            assert!(!g.open && w.get::<InPlane>(id).is_none());
            w.get_mut::<Health>(id).unwrap().hp = 300;
            ticks(w, 150);
            assert!(w.get::<InPlane>(id).is_some());
            assert!(w.query::<&Enemy>().iter(w).any(|e| e.def_id == "driller"));
        }
    }

    #[test]
    fn submarine_surfaces_fires_a_mixed_pair_and_dives() {
        use crate::combat::{BulletKind, BulletVisual, Homing};
        let mut app = app_at(0);
        let w = app.world_mut();
        start_level(w, "ocean");
        let def = w.resource::<LevelData>().enemies["submarine"].clone();
        let sub = spawn_enemy(&mut w.commands(), "submarine", &def, Vec2::new(17., -4.5));
        w.flush();
        ticks(w, 45);
        assert!(w.get::<InPlane>(sub).is_none());
        ticks(w, 120);
        assert!(w.get::<InPlane>(sub).is_some());
        let mut shots = w.query::<(Entity, &BulletVisual, &Bullet, &PlanePos, Has<Homing>)>();
        let pair: Vec<_> = shots.iter(w).filter(|(_, _, b, _, _)| b.faction == crate::combat::Faction::Enemy).collect();
        assert_eq!(pair.len(), 2);
        let seeker = pair.iter().find(|(_, v, _, _, h)| v.0 == BulletKind::Missile && *h).unwrap();
        let &(rocket, _, bullet, pos, _) = pair.iter().find(|(_, v, _, _, h)| v.0 == BulletKind::Shell && !*h).unwrap();
        assert_eq!(bullet.vel.x, 0.);
        assert!(bullet.vel.y > 2. * seeker.2.vel.length());
        let start = pos.curr;
        w.query_filtered::<&mut PlanePos, With<Player>>()
            .single_mut(w).unwrap().set(Vec2::new(-8., 4.));
        ticks(w, 24);
        let after = w.get::<PlanePos>(rocket).unwrap().curr;
        assert_eq!(after.x, start.x);
        assert!(after.y > start.y + 3.);
        ticks(w, 221);
        assert!(w.get::<InPlane>(sub).is_none());
        assert!(w.get::<Enemy>(sub).is_some());
    }

    #[test]
    fn submerged_submarine_alternates_straight_and_tracking_torpedoes() {
        use crate::combat::{BulletKind, BulletVisual, Homing};
        let mut app = app_at(0);
        let w = app.world_mut();
        start_level(w, "abyss");
        let def = w.resource::<LevelData>().enemies["submarine"].clone();
        spawn_enemy(&mut w.commands(), "submarine", &def, Vec2::new(17., -3.1));
        w.flush();
        ticks(w, 210);
        let mut shots = w.query_filtered::<(&BulletVisual, &Bullet, Has<Homing>), With<crate::combat::Torpedo>>();
        let (_, fast, homing) = shots.iter(w).find(|(v, _, _)| v.0 == BulletKind::Comet).unwrap();
        assert!(!homing && fast.vel.y == 0. && fast.vel.x < 0.);
        let speed = fast.vel.length();
        ticks(w, 105);
        let (_, slow, homing) = shots.iter(w).find(|(v, _, _)| v.0 == BulletKind::Drill).unwrap();
        assert!(homing && slow.vel.x < 0. && slow.vel.length() < speed);
    }

    #[test]
    fn archivist_rewinds_and_mirrors_the_pilot_then_forgets_on_restart() {
        let mut app = app_at(0);
        let w = app.world_mut();
        start_level(w, "abyss");
        restart_from_section(w, 4);
        ticks(w, 4);
        let boss = w.query_filtered::<Entity, With<Guardian>>().single(w).unwrap();
        w.get_mut::<Health>(boss).unwrap().hp = 300;
        let pilot = w.query_filtered::<Entity, With<Player>>().single(w).unwrap();
        w.get_mut::<PlanePos>(pilot).unwrap().set(Vec2::new(-8., 2.));
        ticks(w, 140);
        w.get_mut::<PlanePos>(pilot).unwrap().set(Vec2::new(-4., 4.));
        ticks(w, 170);
        let g = w.get::<Guardian>(boss).unwrap();
        assert!(g.memory.warning && !g.open);
        assert!(w.get::<InPlane>(boss).is_none());
        w.get_mut::<PlanePos>(pilot).unwrap().set(Vec2::new(-12., 0.));
        ticks(w, 90);
        let g = w.get::<Guardian>(boss).unwrap();
        assert!(g.open && w.get::<InPlane>(boss).is_some());
        assert_eq!(g.memory.ghosts, [Some(Vec2::new(-4., 4.)), Some(Vec2::new(-8., -2.))]);
        ticks(w, 270);
        let g = w.get::<Guardian>(boss).unwrap();
        assert_eq!(g.memory.ghosts, [Some(Vec2::new(-8., 2.)), Some(Vec2::new(-4., -4.))]);
        restart_from_section(w, 4);
        ticks(w, 4);
        let g = w.query::<&Guardian>().single(w).unwrap();
        assert!(!g.open && g.memory.trail.len() == 1 && g.memory.ghosts == [None; 2]);
    }

    #[test]
    fn leviathan_dives_between_breaches_and_calls_escorts() {
        let mut app = app_at(0);
        let w = app.world_mut();
        start_level(w, "ocean");
        restart_from_section(w, 4);
        ticks(w, 10);
        let (id, g) = w.query::<(Entity, &Guardian)>().single(w).unwrap();
        assert!(!g.open && w.get::<InPlane>(id).is_none());
        w.get_mut::<Health>(id).unwrap().hp = 300;
        ticks(w, 170);
        assert!(w.get::<InPlane>(id).is_some());
        assert!(w.query::<&Enemy>().iter(w).any(|e| e.def_id == "cutter"));
        assert!(w.query::<&Bullet>().iter(w).count() >= 7);
        ticks(w, 445);
        assert!(w.get::<InPlane>(id).is_none());
        ticks(w, 110);
        assert!(w.query::<&Enemy>().iter(w).any(|e| e.def_id == "tern"));
    }

    #[test]
    fn pulse_opens_after_the_wall_and_restarts_closed() {
        let mut app = app_at(0);
        let w = app.world_mut();
        start_level(w, "city");
        for _ in 0..2 {
            restart_from_section(w, 4);
            ticks(w, 100);
            assert_eq!(
                w.query::<&Warning>().single(w).unwrap().attack,
                Attack::Portcullis
            );
            assert!(!w.query::<&Guardian>().single(w).unwrap().open);
            ticks(w, 100);
            assert_eq!(
                w.query::<&Enemy>()
                    .iter(w)
                    .filter(|e| e.def_id == "shutter")
                    .count(),
                16
            );
            assert!(
                w.query_filtered::<&Guardian, With<InPlane>>()
                    .single(w)
                    .unwrap()
                    .open
            );
        }
    }

    #[test]
    fn veyra_timeline_has_four_escalating_districts() {
        let level = parse_level(include_str!("../../assets/levels/suburbs.ron")).unwrap();
        let mut totals = [0; 5];
        let mut gates = Vec::new();
        for e in &level.events {
            let i = section_at(&level.sections, e.t);
            totals[i] += match &e.kind {
                EventKind::Flock {
                    leader,
                    member,
                    count,
                    ..
                } => {
                    assert!(level.enemies.contains_key(member));
                    assert!(level.enemies[leader.as_ref().unwrap()].drop.is_some());
                    count + 1
                }
                EventKind::Defence { attack, count, .. } => {
                    assert!(e.t + attack.windup() < level.sections[i + 1].start);
                    *count
                }
                EventKind::PerkGate => {
                    gates.push(e.t);
                    0
                }
                EventKind::Boss => {
                    assert_eq!(e.t, 240.);
                    0
                }
                _ => panic!("unexpected event"),
            };
        }
        assert_eq!(totals, [110, 210, 280, 360, 0]);
        assert_eq!(gates, [2.5, 100., 165.]);
        assert!(level.sections.iter().all(|s| s.sun_elevation_deg < 0.));
        assert_eq!(level.next.as_deref(), Some("city"));
    }
    #[test]
    fn warnings_replay_once_and_launch_out_of_plane() {
        let mut app = app_at(3);
        let w = app.world_mut();
        assert_eq!(w.resource::<BiomeMap>().amount(0., Biome::Suburbs), 1.);
        for _ in 0..2 {
            restart_from_section(w, 3);
            ticks(w, 120);
            assert_eq!(w.query::<&Warning>().iter(w).count(), 1);
            assert_eq!(w.query::<&Enemy>().iter(w).count(), 0);
            ticks(w, 65);
            assert_eq!(w.query::<&Warning>().iter(w).count(), 0);
            assert_eq!(w.query::<&Enemy>().iter(w).count(), 12);
            assert_eq!(
                w.query_filtered::<&Enemy, With<InPlane>>().iter(w).count(),
                0
            );
        }
    }
    #[test]
    fn all_city_defenders_use_unique_new_models() {
        let city = parse_level(include_str!("../../assets/levels/suburbs.ron")).unwrap();
        let mut models = std::collections::HashSet::new();
        for fighter in city.enemies.values() {
            assert!(models.insert(&fighter.model));
            assert!(forms::DEFENDERS.contains(&fighter.model.as_str()));
        }
        assert_eq!(models.len(), 7);
        for text in [
            include_str!("../../assets/levels/desert.ron"),
            include_str!("../../assets/levels/savanna.ron"),
        ] {
            for old in parse_level(text).unwrap().enemies.values() {
                assert!(!models.contains(&old.model));
            }
        }
    }

    #[test]
    fn disabling_a_lifting_house_cancels_its_volley() {
        for destroy in [false, true] {
            let mut app = app_at(0);
            let world = app.world_mut();
            // Isolate the first house from its accompanying swarm.
            world.resource_mut::<LevelData>().events.clear();
            let mut clock = world.resource_mut::<LevelClock>();
            clock.t = 19.29;
            clock.prev_t = 19.28;
            ticks(world, 10);
            let pos = *world
                .query_filtered::<&PlanePos, With<bastion::Core>>()
                .single(world)
                .unwrap();
            if destroy {
                world.spawn((
                    Bullet {
                        faction: crate::combat::Faction::Player,
                        vel: Vec2::ZERO,
                        damage: 12,
                    },
                    pos,
                    Collider { radius: 0.1 },
                ));
            }
            ticks(world, 130);
            let bullets = world
                .query::<&Bullet>()
                .iter(world)
                .filter(|b| b.faction == crate::combat::Faction::Enemy)
                .count();
            if destroy {
                assert_eq!(bullets, 0);
                assert_eq!(world.query::<&bastion::Core>().iter(world).count(), 0);
                assert!(world.resource::<Score>().points >= 325);
            } else {
                assert_eq!(bullets, 3);
                let next = world
                    .query_filtered::<&PlanePos, With<bastion::Core>>()
                    .single(world)
                    .unwrap();
                assert!(next.curr.y > pos.curr.y + 1.);
            }
            restart_from_section(world, 0);
            assert_eq!(world.query::<&bastion::Core>().iter(world).count(), 0);
        }
    }

    #[test]
    fn giant_house_opens_three_independent_ports() {
        let mut app = app_at(3);
        let world = app.world_mut();
        let mut clock = world.resource_mut::<LevelClock>();
        clock.t = 207.79;
        clock.prev_t = 207.78;
        ticks(world, 6);
        let mut xs: Vec<_> = world
            .query_filtered::<&PlanePos, With<bastion::Core>>()
            .iter(world)
            .map(|p| p.curr.x)
            .collect();
        xs.sort_by(f32::total_cmp);
        assert!(
            xs.windows(2).filter(|p| p[1] - p[0] > 3.).count() >= 2,
            "{xs:?}"
        );
        ticks(world, 212);
        let fired = world
            .query::<&bastion::Core>()
            .iter(world)
            .filter(|core| core.next_shot > 210.2)
            .count();
        assert_eq!(
            fired, 3,
            "all three ports have advanced to their second volley"
        );
    }
    #[test]
    fn guardian_only_takes_hits_while_open_and_resets_on_continue() {
        let mut app = app_at(4);
        let w = app.world_mut();
        ticks(w, 60);
        let root = w
            .query_filtered::<Entity, With<Guardian>>()
            .single(w)
            .unwrap();
        // Two hits stay above the last phase, a third reaches it.
        let full = w.get::<Health>(root).unwrap().max;
        let hit = full * 31 / 100;
        let shoot = |w: &mut World| {
            let p = *w.get::<PlanePos>(root).unwrap();
            let shot = w
                .spawn((
                    Bullet {
                        faction: crate::combat::Faction::Player,
                        vel: Vec2::ZERO,
                        damage: hit,
                    },
                    p,
                    Collider { radius: 0.1 },
                ))
                .id();
            ticks(w, 2);
            if w.get_entity(shot).is_ok() {
                w.despawn(shot);
            }
        };
        shoot(w);
        assert_eq!(w.get::<Health>(root).unwrap().hp, full);
        ticks(w, 320);
        shoot(w);
        assert_eq!(w.get::<Guardian>(root).unwrap().phase, 1);
        ticks(w, 160);
        shoot(w);
        assert_eq!(w.get::<Health>(root).unwrap().hp, full - 2 * hit);
        shoot(w);
        assert_eq!(w.get::<Guardian>(root).unwrap().phase, 2);
        restart_from_section(w, 4);
        ticks(w, 2);
        assert!(w.get::<Guardian>(root).is_none());
        assert_eq!(w.query::<&Guardian>().single(w).unwrap().phase, 0);
        assert_eq!(w.query::<&Warning>().iter(w).count(), 1);
    }
}

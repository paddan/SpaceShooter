//! The Hollow Moon. The moon is the shell of a war-moon: batteries rise
//! from its craters, an iris on the limb opens on a burning core, and when
//! the core gives way the whole moon blows apart. The sky draws the moon's
//! disc; the parts that fight sit on its limb in the play plane.
use super::*;
use crate::combat::{
    BulletAssets, BulletKind,
    patterns::{Pattern, emit},
    trajectories::{Motion, launch},
};
use std::f32::consts::PI;

/// The moon's body in the play plane. Its limb reaches x = 9.5.
pub(crate) const CENTRE: Vec2 = Vec2::new(25.5, 0.);
pub(crate) const RADIUS: f32 = 16.;
/// Seconds the moon takes to roll into place when the fight starts.
pub(crate) const ARRIVE: f32 = 4.;
/// Bearings from the centre of the three battery craters, the iris and
/// the two mass-driver rails at the poles.
pub(super) const BATTERIES: [f32; 3] = [PI - 0.42, PI, PI + 0.42];
pub(super) const IRIS: f32 = PI;
pub(super) const POLES: [f32; 2] = [PI - 0.56, PI + 0.56];
/// Seconds from the killing blow to the end of the level, and when in
/// that time the moon breaks apart.
pub(crate) const FINALE: f32 = 10.;
pub(crate) const BREAK: f32 = 3.2;
/// Length of one attack cycle in each phase.
const CYCLE: [f32; 3] = [4.4, 5., 4.6];
/// How a battery rises, stands open and sinks within its cycle.
const RISE: (f32, f32) = (0., 0.6);
const SINK: (f32, f32) = (3.6, 4.2);
/// Hittable windows: a raised battery, then the open iris.
const BATTERY_OPEN: (f32, f32) = (0.6, 3.6);
const IRIS_OPEN: [(f32, f32); 2] = [(1., 3.6), (0.8, 3.4)];
/// Speed of the collapsing core's pull on the ship, and how close to the
/// limb it lets go.
const PULL: f32 = 1.3;
const PULL_CLEARANCE: f32 = 3.5;

const COMET: Pattern = Pattern::Comet { tail: 7, speed: 10.5, spread: 0.32 };
const ECLIPSE: Pattern = Pattern::Eclipse { count: 18, radius: 4.8, speed: 6.6, gap: 3 };
const SHATTER: Pattern = Pattern::Shatter { shards: 10, speed: 8., spread_deg: 55. };
const RAILS: Pattern = Pattern::Infall { count: 7, speed: 9., bow: 0.85 };
const IRIS_RING: Pattern = Pattern::Eclipse { count: 20, radius: 5.2, speed: 7., gap: 3 };
const CRUST: Pattern = Pattern::Shatter { shards: 12, speed: 8.6, spread_deg: 60. };
const COLLAPSE: Pattern = Pattern::Infall { count: 9, speed: 9.4, bow: 1. };

/// The moon as the sky draws it, and as hard as the ship finds it.
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub(crate) struct MoonSky {
    /// 0 before the fight, 1 once the moon has rolled into its place.
    pub arrive: f32,
    /// The body in the play plane.
    pub centre: Vec2,
    pub radius: f32,
    /// Glow of the cracks across the surface, 0 to 1.
    pub crack: f32,
    /// Seconds since the killing blow; 0 while the moon holds.
    pub burst: f32,
}

impl MoonSky {
    /// Whether the body is in place and whole.
    pub fn solid(&self) -> bool {
        self.arrive >= 1. && self.burst == 0.
    }
}

/// Keeps [`MoonSky`] in step with the fight. Once the guardian is gone the
/// explosion plays on until the level is left.
pub(super) fn chart(
    time: Res<Time<Fixed>>,
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    eyes: Query<&Guardian>,
    mut sky: ResMut<MoonSky>,
) {
    let mut next = *sky;
    let boss_at = level
        .events
        .iter()
        .find(|e| matches!(e.kind, crate::level::data::EventKind::Boss))
        .map_or(f32::INFINITY, |e| e.t);
    match eyes.iter().next() {
        _ if level.biome != Biome::Moon => next = MoonSky::default(),
        Some(eye) => {
            next.arrive = smooth(0., ARRIVE, eye.age);
            next.burst = eye.dying;
            next.crack = if eye.dying > 0. {
                0.45 + 0.55 * smooth(0., BREAK, eye.dying)
            } else {
                [0., 0.12, 0.42][eye.phase]
            };
            next.centre = CENTRE;
            next.radius = RADIUS;
        }
        None if clock.t >= boss_at && sky.burst > 0. => next.burst += time.delta_secs(),
        None => next = MoonSky::default(),
    }
    if next != *sky {
        *sky = next;
    }
}

/// A point on the limb at `bearing`, `out` units above the surface.
pub(crate) fn limb(bearing: f32, out: f32) -> Vec2 {
    CENTRE + Vec2::from_angle(bearing) * (RADIUS + out)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// How far the battery of this cycle has risen out of its crater.
pub(super) fn rise(t: f32) -> f32 {
    smooth(RISE.0, RISE.1, t) * (1. - smooth(SINK.0, SINK.1, t))
}

/// The battery that stands in the current cycle.
pub(super) fn battery(eye: &Guardian) -> usize {
    eye.turns as usize % BATTERIES.len()
}

/// How far the iris has opened, 0 shut to 1 open.
pub(super) fn iris(eye: &Guardian) -> f32 {
    if eye.phase == 0 {
        return 0.;
    }
    let (a, b) = IRIS_OPEN[eye.phase - 1];
    smooth(a - 0.35, a, eye.cycle) * (1. - smooth(b, b + 0.35, eye.cycle))
}

/// Where the boss can be hit: the raised battery's turret or the core
/// behind the iris.
fn hit_zone(eye: &Guardian) -> Vec2 {
    if eye.phase == 0 {
        limb(BATTERIES[battery(eye)], 0.4 + 0.9 * rise(eye.cycle))
    } else {
        limb(IRIS, 0.2)
    }
}

/// The weapon each battery fires.
fn battery_weapon(k: usize) -> (Pattern, BulletKind) {
    match k {
        0 => (COMET, BulletKind::Dart),
        1 => (ECLIPSE, BulletKind::Orb),
        _ => (SHATTER, BulletKind::Prism),
    }
}

fn volley(c: &mut Commands, ammo: &BulletAssets, pattern: &Pattern, from: Vec2, pilot: Vec2, turn: u32, kind: BulletKind) {
    for (index, shot) in emit(pattern, from, pilot, turn).into_iter().enumerate() {
        if let Some(motion) = Motion::for_pattern(pattern, from, pilot, &shot, index) {
            launch(c, ammo, shot.pos, shot.vel, kind, motion);
        }
    }
}

/// The ship's drift towards the core while it collapses.
pub(super) fn pull(eye: &Guardian, pilot: Vec2) -> Vec2 {
    if eye.phase < 2 || eye.dying > 0. || pilot.distance(CENTRE) < RADIUS + PULL_CLEARANCE {
        return Vec2::ZERO;
    }
    (limb(IRIS, 0.) - pilot).normalize_or_zero() * PULL
}

pub(super) fn hollow_moon(
    c: &mut Commands,
    root: Entity,
    eye: &mut Guardian,
    pos: &mut PlanePos,
    pilot: Vec2,
    dt: f32,
    sound: &mut MessageWriter<SoundCue>,
    ammo: &BulletAssets,
) {
    if eye.age < ARRIVE {
        pos.set(limb(IRIS, 0.2));
        eye.cycle = 0.;
        return;
    }
    let t = eye.cycle;
    let phase = eye.phase;
    let crossed = |at: f32| t < at && t + dt >= at;
    let fire = |c: &mut Commands, pattern: &Pattern, from: Vec2, kind: BulletKind| {
        volley(c, ammo, pattern, from, pilot, eye.turns, kind);
    };
    match phase {
        0 => {
            let k = battery(eye);
            let tip = limb(BATTERIES[k], 1.3);
            if crossed(RISE.0 + 0.01) {
                sound.write(SoundCue::BossEmerge);
            }
            for at in [0.9, 2.3] {
                if crossed(at) {
                    let (pattern, kind) = battery_weapon(k);
                    fire(c, &pattern, tip, kind);
                    sound.write(SoundCue::Lock);
                }
            }
        }
        1 => {
            if crossed(0.3) {
                for pole in POLES {
                    fire(c, &RAILS, limb(pole, 1.6), BulletKind::Echo);
                }
                sound.write(SoundCue::HeavyImpact);
            }
            if crossed(IRIS_OPEN[0].0) {
                sound.write(SoundCue::Shield);
            }
            if crossed(3.7) {
                fire(c, &IRIS_RING, limb(IRIS, 0.5), BulletKind::Orb);
                sound.write(SoundCue::Lock);
            }
        }
        _ => {
            for at in [0.4, 1.8, 3.2] {
                if crossed(at) {
                    let bearing = IRIS + 0.95 * (eye.turns as f32 * 2.3 + at * 1.7).sin();
                    fire(c, &CRUST, limb(bearing, 0.6), BulletKind::Prism);
                    sound.write(SoundCue::Explosion);
                }
            }
            for (at, pole) in [(1.1, eye.turns as usize % 2), (2.9, (eye.turns as usize + 1) % 2)] {
                if crossed(at) {
                    fire(c, &COLLAPSE, limb(POLES[pole], 1.6), BulletKind::Echo);
                }
            }
        }
    }
    let (start, end) = if phase == 0 { BATTERY_OPEN } else { IRIS_OPEN[phase - 1] };
    let open = (start..end).contains(&t);
    if open != eye.open {
        eye.open = open;
        if open {
            c.entity(root).insert(InPlane);
        } else {
            c.entity(root).remove::<InPlane>();
        }
    }
    pos.set(hit_zone(eye));
    eye.elapsed += dt;
    eye.cycle += dt;
    if eye.cycle >= CYCLE[phase] {
        eye.turns += 1;
        eye.cycle = 0.;
    }
}

pub(super) fn label(eye: &Guardian) -> &'static str {
    match eye.phase {
        _ if eye.dying > 0. => "MOON / CRITICAL",
        _ if eye.age < ARRIVE => "THE HOLLOW MOON",
        0 if eye.open => "MOON / BATTERY",
        0 => "THE HOLLOW MOON",
        _ if eye.open => "MOON / CORE EXPOSED",
        1 => "MOON / IRIS",
        _ => "MOON / GRAVITY COLLAPSE",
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

    fn moon_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<SoundCue>()
            .insert_resource(BulletAssets::default());
        app
    }

    /// Runs the moon for `secs` at a fixed step. Returns the enemy shots
    /// fired and whether the boss could be hit on each step.
    fn run(eye: &mut Guardian, secs: f32) -> (usize, Vec<bool>) {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = moon_app();
        let root = app.world_mut().spawn((PlanePos::new(limb(IRIS, 0.)), std::mem::take(eye))).id();
        let dt = 1. / 60.;
        let mut opens = vec![];
        for _ in 0..(secs / dt).round() as usize {
            app.world_mut()
                .run_system_once(
                    move |mut c: Commands,
                          mut sound: MessageWriter<SoundCue>,
                          ammo: Res<BulletAssets>,
                          mut q: Query<(&mut Guardian, &mut PlanePos)>| {
                        let (mut g, mut p) = q.get_mut(root).unwrap();
                        g.age += dt;
                        hollow_moon(&mut c, root, &mut g, &mut p, Vec2::new(-8., 1.), dt, &mut sound, &ammo);
                    },
                )
                .unwrap();
            opens.push(app.world().get::<Guardian>(root).unwrap().open);
        }
        let shots = app.world_mut().query::<&crate::combat::Bullet>().iter(app.world()).count();
        *eye = app.world_mut().entity_mut(root).take::<Guardian>().unwrap();
        (shots, opens)
    }

    #[test]
    fn nothing_fires_before_the_moon_arrives() {
        let mut eye = Guardian::default();
        let (shots, opens) = run(&mut eye, ARRIVE - 0.1);
        assert_eq!(shots, 0);
        assert!(opens.iter().all(|o| !o));
    }

    #[test]
    fn batteries_take_turns_and_each_fires_its_own_weapon() {
        let mut eye = Guardian { age: ARRIVE, ..default() };
        let mut seen = vec![];
        for _ in 0..3 {
            let k = battery(&eye);
            let (shots, opens) = run(&mut eye, CYCLE[0]);
            let (pattern, _) = battery_weapon(k);
            let per_volley = emit(&pattern, limb(BATTERIES[k], 1.3), Vec2::new(-8., 1.), 0).len();
            assert_eq!(shots, 2 * per_volley, "battery {k}");
            assert!(opens.iter().any(|o| *o) && !opens[0] && !opens[opens.len() - 1]);
            seen.push(k);
        }
        assert_eq!(seen, [0, 1, 2]);
        assert!(matches!(battery_weapon(0).0, Pattern::Comet { .. }));
        assert!(matches!(battery_weapon(1).0, Pattern::Eclipse { .. }));
        assert!(matches!(battery_weapon(2).0, Pattern::Shatter { .. }));
    }

    #[test]
    fn iris_is_the_only_hit_zone_after_the_batteries() {
        for phase in 1..3 {
            let mut eye = Guardian { age: ARRIVE, phase, ..default() };
            for t in [0., 0.5, 1.5, 3., 4.] {
                eye.cycle = t;
                assert_eq!(hit_zone(&eye), limb(IRIS, 0.2));
            }
            let (_, opens) = run(&mut eye, CYCLE[phase] - 0.05);
            let open = opens.iter().filter(|o| **o).count() as f32 / 60.;
            let (a, b) = IRIS_OPEN[phase - 1];
            assert!((open - (b - a)).abs() < 0.05, "open {open}s");
        }
        // Batteries stand on the visible limb, inside the field.
        for bearing in BATTERIES {
            assert!(crate::core::geom::in_playfield(limb(bearing, 1.3), 0.));
        }
    }

    #[test]
    fn a_restart_puts_the_broken_moon_back_together() {
        let mut world = World::new();
        world.insert_resource(load_level(level_file_for("moon")).unwrap());
        world.insert_resource(MoonSky { arrive: 1., crack: 1., burst: 6., ..default() });
        crate::level::timeline::restart_from_section(&mut world, 4);
        assert_eq!(*world.resource::<MoonSky>(), MoonSky::default());
    }

    #[test]
    fn the_blast_outlives_the_guardian_only_after_the_boss_arrives() {
        use bevy::ecs::system::RunSystemOnce;
        let mut level = load_level(level_file_for("moon")).unwrap();
        for event in &mut level.events {
            if matches!(event.kind, EventKind::Boss) {
                event.t = 200.;
            }
        }
        let mut world = World::new();
        world.insert_resource(level);
        world.init_resource::<Time<Fixed>>();
        let blast = MoonSky { arrive: 1., burst: 5., ..default() };
        for (t, kept) in [(210., true), (190., false)] {
            world.insert_resource(LevelClock { t, ..default() });
            world.insert_resource(blast);
            world.run_system_once(chart).unwrap();
            assert_eq!(world.resource::<MoonSky>().burst == 5., kept, "at t = {t}");
        }
    }

    #[test]
    fn pull_stops_short_of_the_limb() {
        let eye = Guardian { phase: 2, age: 30., ..default() };
        for start in [Vec2::new(-15., 8.), Vec2::new(-15., -8.), Vec2::new(0., 0.), Vec2::new(8., 8.5)] {
            let mut pilot = start;
            for _ in 0..3600 {
                pilot += pull(&eye, pilot) / 60.;
                assert!(crate::core::geom::in_playfield(pilot, 0.));
            }
            assert!(pilot.distance(CENTRE) > RADIUS + PULL_CLEARANCE - 0.1);
            assert!(pilot.distance(start) > 1. || start.distance(CENTRE) < RADIUS + PULL_CLEARANCE + 1.);
        }
        assert_eq!(pull(&Guardian { phase: 1, ..default() }, Vec2::new(-8., 0.)), Vec2::ZERO);
        assert_eq!(pull(&Guardian { phase: 2, dying: 0.1, ..default() }, Vec2::new(-8., 0.)), Vec2::ZERO);
    }

    #[test]
    fn seven_new_models_and_only_the_four_new_weapons() {
        let level = load_level(level_file_for("moon")).unwrap();
        let orbit = load_level(level_file_for("orbit")).unwrap();
        assert_eq!(orbit.next.as_deref(), Some("moon"));
        assert!(level.next.is_none());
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
        for (old, new) in waves(&orbit).into_iter().zip(waves(&level)) {
            assert!(new > old && new * 100 <= old * 106, "{old} -> {new}");
        }
        let models: std::collections::HashSet<_> = level.enemies.values().map(|e| e.model.as_str()).collect();
        assert_eq!(models.len(), 7);
        let new_weapon = |p: &Pattern| {
            matches!(p, Pattern::Infall { .. } | Pattern::Comet { .. } | Pattern::Shatter { .. } | Pattern::Eclipse { .. })
        };
        for (id, _) in LEVELS.into_iter().take_while(|(id, _)| *id != "moon") {
            let prev = load_level(level_file_for(id)).unwrap();
            assert!(prev.enemies.values().all(|e| !models.contains(e.model.as_str())));
            assert!(prev.enemies.values().filter_map(|e| e.fire.as_ref()).all(|f| !new_weapon(&f.pattern)));
        }
        for fire in level.enemies.values().filter_map(|e| e.fire.as_ref()) {
            assert!(new_weapon(&fire.pattern));
        }
        assert_eq!(level.events.iter().filter(|e| matches!(e.kind, EventKind::PerkGate)).count(), 4);
    }
}

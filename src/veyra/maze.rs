//! The tunnel is made of one-unit ribs. Sample the same rib for the mesh,
//! flight paths, terrain hits, respawns and ammunition.
use super::*;
use crate::{
    combat::{BulletAssets, BulletKind, BulletVisual},
    level::terrain::TerrainProfile,
};

pub(crate) const ENTRANCE: f32 = 35.;

pub(crate) struct Passage {
    pub floor: f32,
    pub roof: f32,
    pub island: Option<(f32, f32)>,
}
impl Passage {
    pub fn hits(&self, y: f32, r: f32) -> bool {
        y - r <= self.floor
            || y + r >= self.roof
            || self
                .island
                .is_some_and(|(lo, hi)| y + r >= lo && y - r <= hi)
    }
    pub fn safe_y(&self) -> f32 {
        (self.floor + self.island.map_or(self.roof, |i| i.0)) * 0.5
    }
    pub fn lane(&self, y: f32, spawn: f32, r: f32) -> f32 {
        let (lo, hi) = match self.island {
            Some((_, b)) if spawn > 1.5 => (b, self.roof),
            Some((a, _)) => (self.floor, a),
            None => (self.floor, self.roof),
        };
        let margin = r + 0.18;
        y.clamp(lo + margin, hi - margin)
    }
}

pub(crate) fn passage(x: f32) -> Passage {
    let x = x.floor() + 0.5;
    let room = (x / 150.) as usize;
    let u = x % 150.;
    let mut path = Passage {
        floor: -5.,
        roof: 8.,
        island: None,
    };
    if room >= 8 {
        return path;
    }
    let sign = if room.is_multiple_of(2) { 1. } else { -1. };
    let wave = |a: f32, b: f32| ((u - a) / (b - a)).clamp(0., 1.) * std::f32::consts::PI;
    // Open stretches at the three badge gates and at each checkpoint.
    let start = match room {
        4 | 7 => 48.,
        0 => 60.,
        3 | 6 => 36.,
        _ => 10.,
    };
    let turn = wave(start, 90.);
    let cycles = [1., 2., 3., 2., 2., 4., 3., 2.][room];
    let lean = sign * (turn * cycles).sin();
    let squeeze = turn.sin() * (2.2 + room as f32 * 0.18);
    path.floor += (squeeze + lean * 3.65).max(0.);
    path.roof -= (squeeze - lean * 3.65).max(0.);
    // The second half adds short forks just before the switchbacks.
    if matches!(room, 4 | 7) && (8.0..42.0).contains(&u) {
        let v = wave(8., 42.);
        // Centre both tips so either route can merge without clipping the last rib.
        let mid = 1.5 + sign * 1.55 * (2. * v).sin();
        let width = (v.sin() * 3.).min(1.55);
        path.island = Some((mid - width, mid + width));
    }
    if room > 0 && u > 94. && u < 140. {
        let v = wave(94., 140.);
        let mid = 1.5 + sign * (v * if room < 4 { 2. } else { 4. }).sin() * 1.25;
        let width = (v.sin() * 4.).min(1.3 + room as f32 * 0.08);
        path.island = Some((mid - width, mid + width));
    }
    path
}

/// Clip the pickup segment to each one-unit rib it crosses. Testing just
/// the endpoints misses diagonals across a corner of the divider.
pub(crate) fn divider_blocks(distance: f32, from: Vec2, to: Vec2) -> bool {
    let (a, b) = if from.x <= to.x {
        (from, to)
    } else {
        (to, from)
    };
    let left = distance + a.x;
    let right = distance + b.x;
    let height = |x: f32| a.y + (b.y - a.y) * ((x - left) / (right - left)).clamp(0., 1.);
    (left.floor() as i32..=right.floor() as i32).any(|column| {
        let x = column as f32;
        let Some((lo, hi)) = passage(x).island else {
            return false;
        };
        let (y0, y1) = if left == right {
            (a.y, b.y)
        } else {
            (height(x), height(x + 1.))
        };
        y0.min(y1) <= hi && y0.max(y1) >= lo
    })
}

fn intercept(
    mut commands: Commands,
    terrain: Res<TerrainProfile>,
    clock: Res<LevelClock>,
    mut shots: Query<(Entity, &mut Bullet, &BulletVisual, &mut PlanePos, &Collider)>,
) {
    if terrain.maze_origin.is_none() {
        return;
    }
    for (entity, mut shot, visual, mut pos, r) in &mut shots {
        let Some(path) = terrain.corridor(clock.distance + pos.curr.x) else {
            continue;
        };
        if !path.hits(pos.curr.y, r.radius) {
            continue;
        }
        // Crosses reflect off either outer rail. The solid divider absorbs
        // them, so taking the opposite branch still gives cover.
        if visual.0 == BulletKind::Prism && pos.curr.y - r.radius <= path.floor {
            pos.curr.y = path.floor + r.radius + 0.01;
            shot.vel.y = shot.vel.y.abs().max(2.);
        } else if visual.0 == BulletKind::Prism && pos.curr.y + r.radius >= path.roof {
            pos.curr.y = path.roof - r.radius - 0.01;
            shot.vel.y = -shot.vel.y.abs().max(2.);
        } else {
            commands.entity(entity).try_despawn();
        }
    }
}

pub(super) fn cartographer(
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
    let side = if eye.turns.is_multiple_of(2) { 1. } else { -1. };
    let lane = 1.5 + side * 2.6;
    let target = Vec2::new(9.5 + 1.6 * eye.elapsed.cos(), lane);
    pos.set(pos.curr.lerp(target, 1. - (-dt * 3.).exp()));
    // Change altitude behind closed armour. Each volley leaves a wider
    // slot at the height of the exposed heart.
    for i in 0..phase + 2 {
        let beat = 0.85 + i as f32 * 0.86;
        if t < beat && t + dt >= beat {
            for rank in -4..=4 {
                let y = 1.5 + rank as f32 * 1.3;
                if (y - lane).abs() < 1.5 {
                    continue;
                }
                let p = Vec2::new(pos.curr.x, y);
                use crate::combat::trajectories::{Motion, launch};
                // Turn away from the safe lane, then fold back onto a horizontal rail.
                let sign = (y - lane).signum();
                launch(c, ammo, p, Vec2::NEG_X * (8. + phase as f32),
                    BulletKind::Prism, Motion::Corner(sign));
            }
            let escort = if phase == 2 && i == 0 {
                "driller"
            } else {
                "mite"
            };
            if phase > 0
                && let Some(def) = level.enemies.get(escort)
            {
                spawn_enemy(c, escort, def, Vec2::new(16., 1.5 - side * 3.));
            }
        }
    }
    // The bared heart answers with pairs that close in on either side of the
    // pilot's line, so the slot is no place to rest.
    for i in 0..=phase {
        let beat = 1.7 + i as f32 * 0.8;
        if t < beat && t + dt >= beat {
            let bearing = (pilot - pos.curr).normalize_or(Vec2::NEG_X);
            for side in [-1., 0., 1.] {
                let kind = BulletKind::Prism;
                let vel = Vec2::from_angle(side * 0.12).rotate(bearing) * (8.5 + phase as f32);
                crate::combat::spawn_bullet(
                    c,
                    &crate::combat::BulletSpawn {
                        pos: pos.curr + bearing * 1.2,
                        vel,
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
    let open = t >= 1.1;
    if open != eye.open {
        if open {
            c.entity(root).insert(InPlane);
        } else {
            c.entity(root).remove::<InPlane>();
        }
        eye.open = open;
    }
    eye.elapsed += dt;
    eye.cycle += dt;
    if eye.cycle >= 4.4 - phase as f32 * 0.42 {
        eye.turns += 1;
        eye.cycle = 0.;
    }
}

// Retract collision and visible rails together, including after a checkpoint restart.
fn open_exit(
    mut terrain: ResMut<TerrainProfile>,
    clock: Res<LevelClock>,
    eyes: Query<&Guardian>,
) {
    let exit = terrain.maze_origin.and_then(|_| {
        eyes.iter().next().filter(|g| g.dying > 0.)
            .map(|g| clock.distance + 26. - 12. * g.dying)
    });
    if terrain.maze_exit != exit {
        terrain.maze_exit = exit;
    }
}

pub(super) fn build(app: &mut App) {
    app.add_systems(
        FixedUpdate,
        open_exit.in_set(GameSet::Movement).after(super::guard)
            .run_if(resource_exists::<TerrainProfile>)
            .run_if(resource_exists::<LevelClock>),
    );
    app.add_systems(
        FixedUpdate,
        intercept
            .in_set(GameSet::Movement)
            .after(crate::combat::move_bullets)
            .run_if(resource_exists::<TerrainProfile>)
            .run_if(resource_exists::<LevelClock>),
    );
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        super::forms::labyrinth::build(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::data::{EventKind, parse_level};
    use crate::level::terrain::TERRAIN_CRASH_RADIUS;

    fn level() -> LevelData {
        parse_level(include_str!("../../assets/levels/maze.ron")).unwrap()
    }

    #[test]
    fn diagonal_pickup_checks_the_corner_in_both_directions() {
        let (lo, hi) = passage(244.).island.unwrap();
        let outside = Vec2::new(-0.2, hi + 0.1);
        let below = Vec2::new(0.7, lo - 0.55);
        assert!(divider_blocks(244., outside, below));
        assert!(divider_blocks(244., below, outside));
        assert!(!divider_blocks(244., outside - Vec2::X, below));
    }

    #[test]
    fn both_routes_and_respawns_are_clear_at_every_rib() {
        let mut terrain = TerrainProfile::from_level(&level());
        for origin in [0., 5321.75] {
            terrain.maze_origin = Some(origin);
            let mut forks = 0;
            let mut split = false;
            for x in 35..1230 {
                let world = origin + x as f32 + 0.5;
                let path = terrain.corridor(world).unwrap();
                assert!(!terrain.collides(world, terrain.safe_spawn_y(world), 1.));
                assert!(terrain.collides(world, path.floor + 0.1, TERRAIN_CRASH_RADIUS));
                assert!(terrain.collides(world, path.roof - 0.1, TERRAIN_CRASH_RADIUS));
                if let Some((lo, hi)) = path.island {
                    if !split {
                        forks += 1;
                    }
                    assert!(terrain.collides(world, (lo + hi) * 0.5, TERRAIN_CRASH_RADIUS));
                    assert!(lo - path.floor > 3. && path.roof - hi > 3.);
                }
                split = path.island.is_some();
                for y in [-4., 0., 3., 7.] {
                    assert!(!path.hits(path.lane(y, y, 0.72), 0.72));
                }
            }
            assert_eq!(forks, 9);
        }
    }

    #[test]
    fn keyboard_can_follow_either_route_at_scroll_speed() {
        use crate::player::{PlayerConfig, step_player};
        let cfg = PlayerConfig::default();
        let speed = level().scroll_speed;
        let dt = 1. / 120.;
        for upper in [false, true] {
            let mut ship = Vec2::new(-10., 0.);
            for tick in 0..(240 * 120) {
                let x = ship.x + tick as f32 * dt * speed;
                if x < ENTRANCE {
                    continue;
                }
                let ahead = passage(x + 1.);
                let target = match ahead.island {
                    Some((_, hi)) if upper => (hi + ahead.roof) * 0.5,
                    _ => ahead.safe_y(),
                };
                let input = Vec2::Y * (target - ship.y).signum();
                ship = step_player(ship, input, false, dt, &cfg);
                assert!(
                    !passage(x).hits(ship.y, TERRAIN_CRASH_RADIUS),
                    "x={x}, upper={upper}"
                );
            }
        }
    }

    #[test]
    fn waves_rewards_and_gates_fit_the_level() {
        let level = level();
        let terrain = TerrainProfile::from_level(&level);
        let mut count = 0;
        let mut gates = 0;
        let mut rewards = 0;
        for event in &level.events {
            let d = level.scroll_speed * event.t;
            match &event.kind {
                EventKind::Spawn {
                    enemy, count: n, ..
                } => {
                    let def = &level.enemies[enemy];
                    assert!(super::super::forms::labyrinth::NAMES.contains(&def.model.as_str()));
                    count += n;
                }
                EventKind::Powerup { at, .. } => {
                    let path = terrain.corridor(d + at.x).unwrap();
                    assert!(path.island.is_some() && !path.hits(at.y, 0.5));
                    rewards += 1;
                }
                EventKind::PerkGate => {
                    gates += 1;
                    for dx in 17..=46 {
                        if let Some(path) = terrain.corridor(d + dx as f32) {
                            assert!(path.island.is_none() && path.roof - path.floor > 12.9);
                        }
                    }
                }
                _ => {}
            }
        }
        assert!(count >= 450);
        assert_eq!((gates, rewards), (3, 14));
    }

    #[test]
    fn rails_reflect_prisms_and_dividers_stop_both_sides() {
        use crate::combat::Faction;
        let mut app = App::new();
        app.insert_resource(TerrainProfile::from_level(&level()))
            .insert_resource(LevelClock {
                distance: 267.,
                ..default()
            })
            .add_systems(Update, intercept);
        let mut shot = |kind, y, faction| {
            app.world_mut()
                .spawn((
                    Bullet {
                        faction,
                        vel: Vec2::new(-8., 4.),
                        damage: 1,
                    },
                    BulletVisual(kind),
                    PlanePos::new(Vec2::new(0., y)),
                    Collider {
                        radius: kind.radius(),
                    },
                ))
                .id()
        };
        let bounce = shot(BulletKind::Prism, 7.99, Faction::Enemy);
        let drill = shot(BulletKind::Drill, 7.99, Faction::Enemy);
        let enemy = shot(BulletKind::Prism, 1.5, Faction::Enemy);
        let player = shot(BulletKind::Player, 1.5, Faction::Player);
        app.update();
        assert_eq!(
            app.world().get::<Bullet>(bounce).unwrap().vel,
            Vec2::new(-8., -4.)
        );
        for entity in [drill, enemy, player] {
            assert!(app.world().get_entity(entity).is_err());
        }
    }
}

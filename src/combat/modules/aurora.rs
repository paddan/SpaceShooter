//! AURORA: a steady laser that burns the first enemy in line.

use bevy::prelude::*;
use bevy::time::Fixed;

use super::{ModuleId, Volley};
use crate::audio::{Loop, LoopSound};
use crate::combat::damage::{Harm, Target};
use crate::combat::weapons::{WeaponHeat, WeaponLevel, WeaponStripped};
use crate::combat::{Hostile, ShotBlocker};
use crate::core::geom::in_playfield;
use crate::core::{Collider, InPlane, PlanePos};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::player::Player;

/// From the left edge of the field past the right edge of the widest screen.
pub const BEAM_LENGTH: f32 = 48.;
/// The laser burns at full strength this far out and at half beyond.
pub const FULL_BURN: f32 = 12.;
/// Enemies this far outside the field are out of reach, as for other shots.
const FIELD_MARGIN: f32 = 2.;
pub const BEAM_HALF_WIDTH: f32 = 0.14;
/// Damage per volley to the first enemy in line, up close.
pub const BEAM_DAMAGE: i32 = 2;
/// The beam outlives the last volley by this many fire intervals.
pub const BEAM_LINGER: f32 = 1.5;
/// Terrain is probed this often along the beam.
const TERRAIN_STEP: f32 = 0.25;
/// The beam starts at the ship's nose, like the guns.
const NOSE: Vec2 = Vec2::new(1.1, 0.0);

/// The beam: how far it reaches and how long since a volley fed it.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct AuroraBeam {
    pub reach: f32,
    pub idle: f32,
}

/// How far a beam from `origin` along +x reaches before it meets a target,
/// a blocker (centre, radius) or terrain, and which target it meets first.
pub fn beam_reach(
    origin: Vec2,
    targets: &[Target],
    blockers: &[(Vec2, f32)],
    terrain: impl Fn(Vec2) -> bool,
) -> (f32, Option<Entity>) {
    let contact = |centre: Vec2, radius: f32| {
        let reach = radius + BEAM_HALF_WIDTH;
        let dy = (centre.y - origin.y).abs();
        if dy > reach || centre.x + radius < origin.x {
            return None;
        }
        Some((centre.x - (reach * reach - dy * dy).sqrt() - origin.x).max(0.0))
    };
    let mut best = (BEAM_LENGTH, None);
    for target in targets {
        if let Some(d) = contact(target.pos, target.radius)
            && d < best.0
        {
            best = (d, Some(target.entity));
        }
    }
    for &(centre, radius) in blockers {
        if let Some(d) = contact(centre, radius)
            && d < best.0
        {
            best = (d, None);
        }
    }
    let mut d = 0.0;
    while d < best.0 {
        if terrain(origin + Vec2::X * d) {
            return (d, None);
        }
        d += TERRAIN_STEP;
    }
    best
}

/// Damage per volley to an enemy met after `reach`.
fn burn(reach: f32, bonus: i32) -> i32 {
    let full = BEAM_DAMAGE + bonus;
    if reach <= FULL_BURN { full } else { (full + 1) / 2 }
}

/// `beam_reach` against the live world.
fn reach_from(
    origin: Vec2,
    harm: &Harm,
    blockers: &Query<(&PlanePos, &Collider), (With<ShotBlocker>, With<InPlane>, Without<AuroraBeam>)>,
    terrain: Option<&TerrainProfile>,
    distance: f32,
) -> (f32, Option<Entity>) {
    let near = |pos: Vec2| in_playfield(pos, FIELD_MARGIN);
    let blockers: Vec<(Vec2, f32)> =
        blockers.iter().map(|(pos, collider)| (pos.curr, collider.radius)).filter(|(pos, _)| near(*pos)).collect();
    let mut targets = harm.targets();
    targets.retain(|target| near(target.pos));
    beam_reach(origin, &targets, &blockers, |p| {
        terrain.is_some_and(|terrain| terrain.collides(distance + p.x, p.y, BEAM_HALF_WIDTH))
    })
}

/// Each volley with AURORA feeds the beam (making it if needed) and burns
/// the first enemy in line.
#[allow(clippy::too_many_arguments)]
pub(super) fn fire(
    mut commands: Commands,
    mut volleys: MessageReader<Volley>,
    mut beams: Query<&mut AuroraBeam>,
    mut harm: Harm,
    blockers: Query<(&PlanePos, &Collider), (With<ShotBlocker>, With<InPlane>, Without<AuroraBeam>)>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
) {
    let mut made = false;
    for volley in volleys.read() {
        if !volley.fires(ModuleId::Aurora) {
            continue;
        }
        let distance = clock.as_ref().map_or(0.0, |clock| clock.distance);
        let (reach, first) = reach_from(volley.origin, &harm, &blockers, terrain.as_deref(), distance);
        match beams.iter_mut().next() {
            Some(mut beam) => {
                beam.idle = 0.0;
                beam.reach = reach;
            }
            None if !made => {
                made = true;
                commands.spawn((
                    AuroraBeam { reach, idle: 0.0 },
                    Loop(LoopSound::BeamHum),
                    Transform::from_translation(volley.origin.extend(0.2)),
                    Visibility::default(),
                ));
            }
            None => {}
        }
        if let Some(first) = first {
            harm.deal(first, burn(reach, volley.bonus));
        }
    }
}

/// Keeps the beam on the ship's nose and its reach current, and lets it go
/// once the guns have been quiet for a while.
#[allow(clippy::too_many_arguments)]
pub(crate) fn track_beam(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    mut beams: Query<(Entity, &mut AuroraBeam, &mut Transform), Without<Player>>,
    players: Query<&PlanePos, (With<Player>, Without<Hostile>)>,
    harm: Harm,
    blockers: Query<(&PlanePos, &Collider), (With<ShotBlocker>, With<InPlane>, Without<AuroraBeam>)>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    level: Res<WeaponLevel>,
    heat: Res<WeaponHeat>,
    ship: Option<Res<crate::fleet::Ship>>,
) {
    let dt = time.delta_secs();
    let ship = ship.as_deref().copied().unwrap_or_default();
    let interval = level.fire_interval() * heat.interval_multiplier() * ship.guns(level.clamped_level(), false).interval;
    for (entity, mut beam, mut transform) in &mut beams {
        beam.idle += dt;
        let Some(player) = players.iter().next().filter(|_| beam.idle <= BEAM_LINGER * interval) else {
            commands.entity(entity).despawn();
            continue;
        };
        let origin = player.curr + NOSE;
        let distance = clock.as_ref().map_or(0.0, |clock| clock.distance);
        beam.reach = reach_from(origin, &harm, &blockers, terrain.as_deref(), distance).0;
        transform.translation = origin.extend(0.2);
    }
}

/// Removes the beam at once.
pub(crate) fn clear_beams(mut commands: Commands, beams: Query<Entity, With<AuroraBeam>>) {
    for entity in &beams {
        commands.entity(entity).despawn();
    }
}

pub(crate) fn clear_beams_on_strip(
    commands: Commands,
    mut stripped: MessageReader<WeaponStripped>,
    beams: Query<Entity, With<AuroraBeam>>,
) {
    if stripped.read().count() > 0 {
        clear_beams(commands, beams);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::LoopPaused;
    use crate::combat::damage::Target;
    use crate::combat::weapons::{WeaponLevel, strip_weapon};
    use crate::combat::{Damaged, testkit};
    use crate::fleet::Ship;
    use crate::input::Action;
    use crate::player::Player;
    use crate::state::AppState;
    use leafwing_input_manager::prelude::ActionState;

    fn target(x: f32) -> Target {
        Target { entity: Entity::from_raw_u32(7).unwrap(), pos: Vec2::new(x, 0.), radius: 0.5, light: true }
    }

    #[test]
    fn beam_reach_stops_at_the_first_hostile_blocker_or_terrain() {
        let none = |_: Vec2| false;
        let (reach, hit) = beam_reach(Vec2::ZERO, &[target(6.)], &[], none);
        assert!((reach - 5.5).abs() < 0.2 && hit.is_some(), "{reach}");
        let (reach, hit) = beam_reach(Vec2::ZERO, &[target(6.)], &[(Vec2::new(4., 0.), 0.5)], none);
        assert!((reach - 3.5).abs() < 0.2 && hit.is_none(), "{reach}");
        let (reach, hit) = beam_reach(Vec2::ZERO, &[target(6.)], &[], |p: Vec2| p.x >= 2.);
        assert!((reach - 2.).abs() < 0.26 && hit.is_none(), "{reach}");
        let (reach, hit) = beam_reach(Vec2::ZERO, &[], &[], none);
        assert_eq!((reach, hit), (BEAM_LENGTH, None));
        let (_, hit) = beam_reach(Vec2::ZERO, &[Target { pos: Vec2::new(5., 2.), ..target(5.) }], &[], none);
        assert!(hit.is_none(), "off the line");
    }

    fn volley(number: u32) -> Volley {
        Volley { number, origin: Vec2::ZERO, modules: [Some(ModuleId::Aurora), None], bonus: 0, ship: Ship::Phoenix, overdrive: false }
    }

    fn damage_to(app: &mut App, targets: &[Entity]) -> Vec<i32> {
        let hits: Vec<Damaged> = app.world_mut().resource_mut::<Messages<Damaged>>().drain().collect();
        targets
            .iter()
            .map(|target| hits.iter().filter(|hit| hit.entity == *target).map(|hit| hit.amount).sum())
            .collect()
    }

    fn beams(app: &mut App) -> Vec<Entity> {
        let world = app.world_mut();
        world.query_filtered::<Entity, With<AuroraBeam>>().iter(world).collect()
    }

    #[test]
    fn beam_deals_two_per_volley_to_the_first_target_only() {
        let mut app = testkit::app();
        let a = testkit::hostile(&mut app, Vec2::new(5., 0.), 99, 0.5);
        let b = testkit::hostile(&mut app, Vec2::new(8., 0.), 99, 0.5);
        for number in 1..=5 {
            app.world_mut().write_message(volley(number));
            testkit::step(&mut app, 1);
        }
        assert_eq!(damage_to(&mut app, &[a, b]), [10, 0]);
        assert_eq!(beams(&mut app).len(), 1);
    }

    #[test]
    fn beam_burns_half_as_hard_far_away_and_not_at_all_off_the_field() {
        for (x, bonus, dealt) in [(11., 0, 2), (15., 0, 1), (15., 1, 2), (11., 1, 3), (19., 0, 0)] {
            let mut app = testkit::app();
            let far = testkit::hostile(&mut app, Vec2::new(x, 0.), 99, 0.5);
            app.world_mut().write_message(Volley { bonus, ..volley(1) });
            testkit::step(&mut app, 1);
            assert_eq!(damage_to(&mut app, &[far]), [dealt], "at {x} with bonus {bonus}");
        }
    }

    #[test]
    fn a_beam_that_meets_nothing_leaves_the_picture() {
        // Half the view of a 21:9 screen where the camera stands farthest off.
        let edge = 46. * 0.268 * 2.4;
        assert!(-crate::core::PLAY_HALF_W + NOSE.x + BEAM_LENGTH > edge);
    }

    fn hold_fire(app: &mut App, ticks: u32, held: bool) {
        for _ in 0..ticks {
            let world = app.world_mut();
            let mut actions = world.query_filtered::<&mut ActionState<Action>, With<Player>>().single_mut(world).unwrap();
            if held {
                actions.press(&Action::Fire);
            } else {
                actions.release(&Action::Fire);
            }
            testkit::step(app, 1);
        }
    }

    fn equip_aurora(app: &mut App) {
        let mut level = WeaponLevel::new(6);
        assert!(level.select(9));
        app.insert_resource(level);
    }

    #[test]
    fn beam_ends_on_release_strip_and_run_end() {
        let mut app = testkit::app();
        equip_aurora(&mut app);
        hold_fire(&mut app, 30, true);
        assert_eq!(beams(&mut app).len(), 1);
        let interval = app.world().resource::<WeaponLevel>().fire_interval();
        hold_fire(&mut app, 2, false);
        assert_eq!(beams(&mut app).len(), 1, "a short gap keeps the beam");
        hold_fire(&mut app, (2.0 * interval / testkit::STEP) as u32 + 2, false);
        assert!(beams(&mut app).is_empty(), "gone soon after release");

        hold_fire(&mut app, 10, true);
        assert_eq!(beams(&mut app).len(), 1);
        strip_weapon(app.world_mut());
        app.update();
        assert!(beams(&mut app).is_empty(), "gone on strip");

        equip_aurora(&mut app);
        hold_fire(&mut app, 10, true);
        assert_eq!(beams(&mut app).len(), 1);
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::GameOver);
        app.update();
        assert!(beams(&mut app).is_empty(), "gone when the run ends");
    }

    #[test]
    fn beam_deals_nothing_while_paused() {
        let mut app = testkit::app();
        let a = testkit::hostile(&mut app, Vec2::new(5., 0.), 99, 0.5);
        app.world_mut().write_message(volley(1));
        testkit::step(&mut app, 1);
        damage_to(&mut app, &[a]);
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Paused);
        app.update();
        app.world_mut().write_message(volley(2));
        testkit::step(&mut app, 120);
        assert_eq!(damage_to(&mut app, &[a]), [0]);
        let beam = beams(&mut app);
        assert_eq!(beam.len(), 1);
        assert!(app.world().get::<LoopPaused>(beam[0]).is_some());
    }
}

//! Each ship's primary weapon. The modules fire on their own, from
//! [`super::modules`], when they read the volley.
use std::f32::consts::FRAC_PI_2;

use super::damage::{Dealt, Harm};
use super::*;
use crate::{fleet::Ship, render::projectiles::ShotStyle};

/// A shot that weaves about its line: `side × amp × sin(phase)`, with the
/// phase running at `rate` radians per second.
#[derive(Component)]
pub(super) struct Wave {
    phase: f32,
    side: f32,
    amp: f32,
    rate: f32,
}

/// How far SOLAR FLARE's plumes swing off the line.
pub const FLARE_AMP: f32 = 0.43;
/// How fast they braid, in radians per second.
pub const FLARE_RATE: f32 = 10.5;
/// Reach of the corona where a flaring pair crosses.
pub const CORONA_RADIUS: f32 = 1.0;
/// Every this many volleys a tier 2 Phoenix pair flares.
pub const CORONA_EVERY: u32 = 3;
/// The rebirth spark.
pub const SPARK_RADIUS: f32 = 0.09;
pub const SPARK_TURN_RATE: f32 = 6.;
pub const SPARK_RANGE: f32 = 12.;
const MANTA_AMP: f32 = 0.88;
const MANTA_RATE: f32 = 16.;
/// TIDAL WAVE's crest where the waves cross, by tier (the second from 1).
pub const CREST_RADIUS: [f32; 2] = [0.8, 1.2];
pub const CREST_DAMAGE: i32 = 1;
/// In Focus at tier 2 the waves press into a jet: this amplitude, and this
/// much faster.
pub const JET_AMP: f32 = 0.2;
pub const JET_SPEED: f32 = 1.25;

/// A TIDAL WAVE shot: where its waves cross, a crest of `radius` rises.
#[derive(Component, Debug, Clone, Copy)]
pub struct Tidal {
    pub radius: f32,
}

/// A wave crest broke here.
#[derive(Message, Debug, Clone, Copy)]
pub struct Crested {
    pub pos: Vec2,
    pub radius: f32,
}

/// TWIN RAILS: targets a rail passes through, by tier.
pub const RAIL_PIERCE: [u8; 2] = [1, 2];
/// From tier 2 every this many volleys a rail cracks the sound barrier.
pub const CRACK_EVERY: u32 = 4;

/// HEAVY SLUG: a slug that kills keeps going this much smaller.
pub const SLUG_CARRY_SCALE: f32 = 0.75;
/// From tier 1 a slug hit throws this many splinters.
pub const SHRAPNEL_COUNT: usize = 3;
/// Radians between neighbouring splinters.
pub const SHRAPNEL_SPREAD: f32 = 0.45;
pub const SHRAPNEL_RADIUS: f32 = 0.06;
pub const SHRAPNEL_SPEED: f32 = 30.;
pub const SHRAPNEL_RANGE: f32 = 2.5;
/// From tier 2 a slug knocks light enemies back this far.
pub const STAGGER: f32 = 0.4;

/// FIREFLIES: steering in radians per second, on every tier.
pub const FIREFLY_TURN_RATE: f32 = 3.;
/// The flit: a sideways zigzag of this many radians, at this rate.
pub const FLIT_ANGLE: f32 = 0.35;
pub const FLIT_RATE: f32 = 23.;
/// From tier 2 a firefly splits in two after this long.
pub const BROOD_SECS: f32 = 0.35;
/// The two young fly this far off the parent's heading, this much smaller.
pub const BROOD_SPREAD: f32 = 0.25;
pub const BROOD_SCALE: f32 = 0.72;

/// A firefly's zigzag on top of its steering.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Flit {
    pub phase: f32,
}

/// A firefly that will split in two.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Brood {
    pub age: f32,
}

/// Where a firefly steers: the nearest marked enemy if there is one, else
/// the nearest enemy. Candidates are (position, marked).
pub(crate) fn swarm_target(from: Vec2, candidates: impl Iterator<Item = (Vec2, bool)>) -> Option<Vec2> {
    let candidates: Vec<(Vec2, bool)> = candidates.collect();
    let lit = candidates.iter().any(|(_, lit)| *lit);
    candidates
        .into_iter()
        .filter(|(_, marked)| *marked || !lit)
        .map(|(pos, _)| pos)
        .min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from)))
}

/// Zigzags each firefly about its heading.
pub(super) fn flit(time: Res<Time<Fixed>>, mut fireflies: Query<(&mut Flit, &mut Bullet)>) {
    let dt = time.delta_secs();
    for (mut flit, mut bullet) in &mut fireflies {
        let before = flit.phase.sin();
        flit.phase += FLIT_RATE * dt;
        let turn = FLIT_ANGLE * (flit.phase.sin() - before);
        bullet.vel = Vec2::from_angle(turn).rotate(bullet.vel);
    }
}

/// Splits each brooding firefly in two once it is old enough.
#[allow(clippy::type_complexity)]
pub(super) fn brood(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    assets: Res<BulletAssets>,
    mut parents: Query<(
        Entity,
        &mut Brood,
        &Bullet,
        &PlanePos,
        &Collider,
        &Flit,
        &hits::OnHit,
        &hits::HitMemory,
        &Homing,
        Has<hits::Overdriven>,
    )>,
) {
    for (entity, mut brood, bullet, pos, collider, flit, on_hit, memory, homing, hot) in &mut parents {
        brood.age += time.delta_secs();
        if brood.age < BROOD_SECS - 1e-4 {
            continue;
        }
        commands.entity(entity).despawn();
        for sign in [-1., 1.] {
            let mut young = weapons::primary_shot(pos.curr);
            young.vel = Vec2::from_angle(sign * BROOD_SPREAD).rotate(bullet.vel);
            young.radius = collider.radius * BROOD_SCALE;
            young.damage = bullet.damage;
            let id = hits::spawn_styled_shot(&mut commands, &young, &assets, ShotStyle::Firefly, *on_hit);
            commands.entity(id).insert((*flit, Homing { turn_rate: homing.turn_rate }, hits::HitMemory(memory.0.clone())));
            if hot {
                let material = assets.style(ShotStyle::Firefly).overdrive_material.clone();
                commands.entity(id).insert((hits::Overdriven, MeshMaterial3d(material)));
            }
        }
    }
}

/// The HEAVY ROUNDS tip on a shot's nose.
#[derive(Component, Debug, Clone, Copy)]
pub struct TungstenTip;

/// A rail that breaks the sound barrier: through everything, +1 damage.
#[derive(Component, Debug, Clone, Copy)]
pub struct Crack;

/// Marks a SOLAR FLARE pair that flares up where it first crosses.
#[derive(Component, Debug, Clone, Copy)]
pub struct Corona;

/// What one pull of the trigger fires with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Trigger {
    pub origin: Vec2,
    /// Extra damage per shot (HEAVY ROUNDS).
    pub bonus: i32,
    /// Which rail fires, for ships that alternate: -1 or 1.
    pub side: f32,
    /// The ship's upgrade tier, 0–2.
    pub tier: u8,
    /// The volley's number, from 1.
    pub number: u32,
    pub overdrive: bool,
    /// Focus held.
    pub focused: bool,
}

impl Trigger {
    pub(crate) fn at(origin: Vec2) -> Self {
        Self { origin, bonus: 0, side: 1., tier: 0, number: 1, overdrive: false, focused: false }
    }
}

/// Weaves each wave shot, and raises a crest where a TIDAL WAVE pair crosses
/// (the upper shot reports it, at the exact point of crossing).
pub(super) fn oscillate(
    time: Res<Time<Fixed>>,
    mut waves: Query<(&mut Wave, &mut Bullet, &PlanePos, Option<&Tidal>)>,
    mut crested: MessageWriter<Crested>,
) {
    let dt = time.delta_secs();
    if dt == 0. {
        return;
    }
    for (mut wave, mut bullet, pos, tidal) in &mut waves {
        let start = wave.phase;
        wave.phase += dt * wave.rate;
        bullet.vel.y = wave.side * wave.amp * (wave.phase.sin() - start.sin()) / dt;
        let crossing = (wave.phase / PI).floor() * PI;
        if let Some(tidal) = tidal
            && wave.side > 0.
            && crossing > start
        {
            let along = (crossing - start) / (wave.phase - start);
            let at = pos.curr + Vec2::new(bullet.vel.x * dt * along, -wave.side * wave.amp * start.sin());
            crested.write(Crested { pos: at, radius: tidal.radius });
        }
    }
}

/// Each crest deals its damage to everything within reach that no blocker
/// hides.
pub(super) fn crests(mut crested: MessageReader<Crested>, mut harm: Harm) {
    for crest in crested.read() {
        for target in harm.targets() {
            if target.pos.distance(crest.pos) - target.radius <= crest.radius && !harm.blocked(crest.pos, target.pos) {
                harm.deal(target.entity, CREST_DAMAGE);
            }
        }
    }
}

/// Flares a corona where a marked pair first crosses: 1 damage to, and fire
/// on, everything within reach that no blocker hides.
pub(super) fn corona(
    mut commands: Commands,
    pairs: Query<(Entity, &Wave, &PlanePos), With<Corona>>,
    mut burning: Query<&mut status::Burning>,
    mut harm: Harm,
    mut fired: MessageWriter<hits::ShotFired>,
) {
    for (entity, wave, pos) in &pairs {
        if wave.phase < PI {
            continue;
        }
        commands.entity(entity).remove::<Corona>();
        if wave.side < 0. {
            continue;
        }
        let centre = pos.curr;
        for target in harm.targets() {
            if target.pos.distance(centre) - target.radius > CORONA_RADIUS || harm.blocked(centre, target.pos) {
                continue;
            }
            if let Dealt::Wounded { .. } = harm.deal(target.entity, 1) {
                status::ignite(&mut commands, &mut burning, target.entity);
            }
        }
        fired.write(hits::ShotFired { style: ShotStyle::Feather, pos: centre, dir: Vec2::X, strong: true });
    }
}

/// Splinters fly on from each slug hit that calls for them, never back into
/// the enemy the slug struck.
pub(super) fn shrapnel(mut commands: Commands, assets: Res<BulletAssets>, mut hits_in: MessageReader<hits::ShotHit>) {
    for hit in hits_in.read() {
        // A shield stops the slug whole: no splinters fly on.
        if !hit.on_hit.shrapnel || !matches!(hit.dealt, Dealt::Wounded { .. } | Dealt::Killed { .. }) {
            continue;
        }
        let half = (SHRAPNEL_COUNT as f32 - 1.) / 2.;
        for i in 0..SHRAPNEL_COUNT {
            let dir = Vec2::from_angle((i as f32 - half) * SHRAPNEL_SPREAD).rotate(hit.dir);
            let mut splinter = weapons::primary_shot(hit.pos);
            splinter.vel = dir * SHRAPNEL_SPEED;
            splinter.radius = SHRAPNEL_RADIUS;
            splinter.damage = 1;
            let id = hits::spawn_styled_shot(&mut commands, &splinter, &assets, ShotStyle::Shrapnel, hits::OnHit::default());
            commands.entity(id).insert((hits::HitMemory(vec![hit.target]), hits::Range { left: SHRAPNEL_RANGE }));
        }
    }
}

/// A staggering slug knocks light enemies back along its flight and shakes
/// the screen a little.
pub(super) fn stagger(
    mut commands: Commands,
    mut hits_in: MessageReader<hits::ShotHit>,
    harm: Harm,
    mut displaced: Query<&mut crate::enemies::Displaced>,
    mut shake: Option<ResMut<crate::render::vfx::ScreenShake>>,
) {
    for hit in hits_in.read() {
        if !hit.on_hit.stagger || !matches!(hit.dealt, Dealt::Wounded { .. }) {
            continue;
        }
        if let Some(shake) = shake.as_mut() {
            shake.trigger(0.08, 0.05);
        }
        if !harm.targets().iter().any(|target| target.entity == hit.target && target.light) {
            continue;
        }
        let push = hit.dir * STAGGER;
        match displaced.get_mut(hit.target) {
            Ok(mut d) => d.offset += push,
            Err(_) => {
                commands.entity(hit.target).try_insert(crate::enemies::Displaced { offset: push });
            }
        }
    }
}

/// From tier 1 a burning enemy that dies sends a homing spark at the
/// nearest other enemy.
pub(super) fn rebirth(
    mut commands: Commands,
    assets: Res<BulletAssets>,
    ship: Option<Res<Ship>>,
    level: Res<weapons::WeaponLevel>,
    mut smoldered: MessageReader<status::Smoldered>,
    hostiles: Query<&PlanePos, (With<Hostile>, With<InPlane>)>,
) {
    let phoenix = ship.is_some_and(|ship| *ship == Ship::Phoenix);
    if !phoenix || Ship::tier(level.clamped_level()) < 1 {
        smoldered.clear();
        return;
    }
    for ember in smoldered.read() {
        let Some(nearest) = hostiles
            .iter()
            .map(|pos| pos.curr)
            .filter(|pos| pos.distance(ember.pos) > 0.05)
            .min_by(|a, b| a.distance_squared(ember.pos).total_cmp(&b.distance_squared(ember.pos)))
        else {
            continue;
        };
        let mut spark = weapons::primary_shot(ember.pos);
        spark.vel = (nearest - ember.pos).normalize_or(Vec2::X) * weapons::BULLET_SPEED * 0.8;
        spark.radius = SPARK_RADIUS;
        spark.damage = 1;
        let id = hits::spawn_styled_shot(&mut commands, &spark, &assets, ShotStyle::Feather, hits::OnHit { ignite: true, ..default() });
        commands.entity(id).insert((Homing { turn_rate: SPARK_TURN_RATE }, hits::Range { left: SPARK_RANGE }));
    }
}

/// Fires `ship`'s primary. Returns whether the muzzle flash is the strong
/// one (a rail cracking the sound barrier).
pub(crate) fn emit(
    commands: &mut Commands,
    assets: &BulletAssets,
    ship: Ship,
    guns: &crate::fleet::Guns,
    trigger: &Trigger,
) -> bool {
    let style = ShotStyle::for_ship(ship);
    let side = trigger.side;
    let mut shot = weapons::primary_shot(trigger.origin);
    shot.vel *= guns.speed;
    shot.damage += trigger.bonus + guns.pulse_bonus;
    if trigger.bonus > 0 {
        shot.radius *= 1.2;
    }
    let mut fired = Vec::with_capacity(2);
    let mut strong = false;
    match ship {
        Ship::Phoenix => {
            let flares = trigger.tier >= 2 && trigger.number.is_multiple_of(CORONA_EVERY);
            for sign in [-1., 1.] {
                let mut plume = shot;
                plume.pos.y += sign * FLARE_AMP;
                let id = hits::spawn_styled_shot(commands, &plume, assets, style, hits::OnHit { ignite: true, ..default() });
                commands.entity(id).insert(Wave { phase: FRAC_PI_2, side: sign, amp: FLARE_AMP, rate: FLARE_RATE });
                if flares {
                    commands.entity(id).insert(Corona);
                }
                fired.push(id);
            }
        }
        Ship::Manta => {
            let jet = trigger.focused && trigger.tier >= 2;
            if jet {
                shot.vel *= JET_SPEED;
            }
            let amp = if jet { JET_AMP } else { MANTA_AMP };
            let radius = CREST_RADIUS[usize::from(trigger.tier.min(1))];
            for sign in [-1., 1.] {
                let id = hits::spawn_styled_shot(commands, &shot, assets, style, hits::OnHit::default());
                commands.entity(id).insert((Wave { phase: 0., side: sign, amp, rate: MANTA_RATE }, Tidal { radius }));
                fired.push(id);
            }
        }
        Ship::Peregrine => {
            shot.pos.y += side * 0.18;
            strong = trigger.tier >= 2 && trigger.number.is_multiple_of(CRACK_EVERY);
            let pierce = if strong { u8::MAX } else { RAIL_PIERCE[usize::from(trigger.tier.min(1))] };
            if strong {
                shot.damage += 1;
            }
            let id = hits::spawn_styled_shot(commands, &shot, assets, style, hits::OnHit { pierce, ..default() });
            if strong {
                commands.entity(id).insert(Crack);
            }
            fired.push(id);
        }
        Ship::Valkyrie => {
            shot.radius *= 1.85;
            let on_hit = hits::OnHit { carry: true, shrapnel: trigger.tier >= 1, stagger: trigger.tier >= 2, ..default() };
            fired.push(hits::spawn_styled_shot(commands, &shot, assets, style, on_hit));
        }
        Ship::Dragonfly => {
            shot.vel.y = side * 5.;
            let on_hit = hits::OnHit { mark: true, lit_bonus: i32::from(trigger.tier >= 1), ..default() };
            let id = hits::spawn_styled_shot(commands, &shot, assets, style, on_hit);
            commands.entity(id).insert((Homing { turn_rate: guns.tracking }, Flit::default()));
            if trigger.tier >= 2 {
                commands.entity(id).insert(Brood::default());
            }
            fired.push(id);
        }
    }
    let handles = assets.style(style);
    for id in fired {
        if trigger.overdrive {
            // Hotter core, and a fainter afterimage trailing it.
            commands.entity(id).insert((hits::Overdriven, MeshMaterial3d(handles.overdrive_material.clone())));
            commands.entity(id).with_child((
                Mesh3d(assets.glow_mesh.clone()),
                MeshMaterial3d(handles.glow_material.clone()),
                Transform::from_xyz(-2.2, 0., -0.02).with_scale(handles.glow_transform.scale * 0.7),
                NotShadowCaster,
            ));
        }
        if trigger.bonus > 0 {
            let (mesh, material) = assets.tungsten_tip.clone();
            commands.entity(id).with_child((
                TungstenTip,
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_xyz(handles.nose - 0.3, 0., 0.05),
            ));
        }
    }
    strong
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primary_shots_are_distinct_before_any_pickups() {
        for ship in Ship::ALL {
            let mut world = World::new();
            emit(&mut world.commands(), &BulletAssets::default(), ship, &ship.guns(1, false), &Trigger { side: -1., ..Trigger::at(Vec2::ZERO) });
            world.flush();
            let mut q = world.query::<(&Bullet, &PlanePos, Has<Wave>, Has<Homing>, &Collider)>();
            let shots: Vec<_> = q.iter(&world).collect();
            let (bullet, p, wave, homing, r) = shots[0];
            assert_eq!(
                shots.len(),
                if matches!(ship, Ship::Phoenix | Ship::Manta) {
                    2
                } else {
                    1
                }
            );
            assert_eq!(homing, ship == Ship::Dragonfly);
            assert_eq!(wave, matches!(ship, Ship::Manta | Ship::Phoenix));
            match ship {
                Ship::Phoenix => assert!(p.curr.y.abs() > 0.4),
                Ship::Peregrine => assert!(bullet.vel.x > weapons::BULLET_SPEED && p.curr.y < 0.),
                Ship::Valkyrie => assert!(bullet.damage == 2 && r.radius > weapons::BULLET_RADIUS),
                Ship::Dragonfly => assert!(bullet.vel.y < 0.),
                Ship::Manta => {
                    let mut time = Time::<Fixed>::default();
                    time.advance_by(std::time::Duration::from_secs_f32(1. / 120.));
                    world.insert_resource(time);
                    world.init_resource::<Messages<Crested>>();
                    use bevy::ecs::system::RunSystemOnce;
                    world.run_system_once(oscillate).unwrap();
                    let mut ys = q.iter(&world).map(|row| row.0.vel.y);
                    assert!(ys.next().unwrap() * ys.next().unwrap() < 0.);
                }
            }
        }
    }

    use crate::combat::hits::{HitMemory, Range, ShotLook};
    use crate::combat::status::{BURN_SECS, Burning};
    use crate::combat::testkit;
    use crate::combat::weapons::WeaponLevel;

    /// Where the braid first crosses, ahead of the muzzle.
    fn crossing() -> f32 {
        weapons::BULLET_SPEED * std::f32::consts::FRAC_PI_2 / FLARE_RATE
    }

    fn flare(app: &mut App, tier: u8, number: u32) {
        let assets = app.world().resource::<BulletAssets>().clone();
        let guns = Ship::Phoenix.guns(1, false);
        let mut commands = app.world_mut().commands();
        emit(&mut commands, &assets, Ship::Phoenix, &guns, &Trigger { tier, number, ..Trigger::at(Vec2::ZERO) });
        app.world_mut().flush();
    }

    #[test]
    fn flare_feathers_braid_and_first_cross_after_about_six_units() {
        let mut app = testkit::app();
        flare(&mut app, 0, 1);
        let world = app.world_mut();
        let upper = world
            .query::<(Entity, &PlanePos, &Wave)>()
            .iter(world)
            .find(|(_, pos, _)| pos.curr.y > 0.)
            .map(|(entity, _, _)| entity)
            .unwrap();
        let mut last = app.world().get::<PlanePos>(upper).unwrap().curr;
        assert!((last.y - FLARE_AMP).abs() < 1e-4);
        let mut crossed = None;
        for _ in 0..60 {
            testkit::step(&mut app, 1);
            let now = app.world().get::<PlanePos>(upper).unwrap().curr;
            if last.y > 0. && now.y <= 0. {
                crossed = Some(now.x);
                break;
            }
            last = now;
        }
        let x = crossed.expect("the feathers cross");
        assert!((5.0..=7.0).contains(&x), "first crossing at x = {x}");
    }

    #[test]
    fn flare_hit_ignites() {
        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, Vec2::new(8., 0.), 9, 0.5);
        flare(&mut app, 0, 1);
        testkit::step(&mut app, 30);
        let fire = app.world().get::<Burning>(target).copied().expect("burning");
        assert!(fire.left > BURN_SECS - 0.3, "{fire:?}");
    }

    fn sparks(app: &mut App) -> usize {
        let world = app.world_mut();
        world
            .query_filtered::<&ShotLook, (With<Homing>, With<Range>)>()
            .iter(world)
            .filter(|look| look.0 == ShotStyle::Feather)
            .count()
    }

    #[test]
    fn rebirth_spark_rises_from_a_burning_kill_at_tier_one() {
        for (level, expected) in [(1, 0), (3, 1)] {
            let mut app = testkit::app();
            app.insert_resource(Ship::Phoenix);
            app.insert_resource(WeaponLevel::new(level));
            let dying = testkit::hostile(&mut app, Vec2::new(5., 0.), 1, 0.5);
            app.world_mut().entity_mut(dying).insert(Burning { left: BURN_SECS, tick: 0. });
            testkit::hostile(&mut app, Vec2::new(9., 2.), 9, 0.5);
            testkit::step(&mut app, 62);
            assert_eq!(sparks(&mut app), expected, "LV {level}");
        }
    }

    #[test]
    fn corona_flares_every_third_volley_at_tier_two() {
        for (tier, expected) in [(1, 0), (2, 6)] {
            let mut app = testkit::app();
            for number in 1..=9 {
                flare(&mut app, tier, number);
            }
            let world = app.world_mut();
            assert_eq!(world.query::<&Corona>().iter(world).count(), expected, "tier {tier}");
        }

        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, Vec2::new(crossing(), 0.8), 9, 0.2);
        flare(&mut app, 2, 3);
        testkit::step(&mut app, 40);
        assert_eq!(testkit::damage(&mut app), 1);
        assert!(app.world().get::<Burning>(target).is_some());
    }

    #[test]
    fn corona_never_reaches_past_a_blocker() {
        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, Vec2::new(crossing(), 0.8), 9, 0.2);
        testkit::blocker(&mut app, Vec2::new(crossing(), 0.45), 0.1);
        flare(&mut app, 2, 3);
        testkit::step(&mut app, 40);
        assert_eq!(testkit::damage(&mut app), 0);
        assert!(app.world().get::<Burning>(target).is_none());
    }

    /// Damage each target in `targets` has taken.
    fn taken(app: &mut App, targets: &[Entity]) -> Vec<i32> {
        let hits: Vec<Damaged> = app.world_mut().resource_mut::<Messages<Damaged>>().drain().collect();
        targets.iter().map(|t| hits.iter().filter(|h| h.entity == *t).map(|h| h.amount).sum()).collect()
    }

    fn row(app: &mut App, count: usize) -> Vec<Entity> {
        (0..count).map(|i| testkit::hostile(app, Vec2::new(4. + 2. * i as f32, 0.18), 9, 0.4)).collect()
    }

    #[test]
    fn rail_pierces_one_target_at_base() {
        let mut app = testkit::app();
        let targets = row(&mut app, 3);
        assert!(!testkit::fire_volley(&mut app, Ship::Peregrine, 1, 1, false));
        testkit::step(&mut app, 60);
        assert_eq!(taken(&mut app, &targets), [1, 1, 0]);
    }

    #[test]
    fn rail_pierces_two_and_flies_faster_at_tier_one() {
        let mut app = testkit::app();
        let targets = row(&mut app, 4);
        testkit::fire_volley(&mut app, Ship::Peregrine, 3, 1, false);
        testkit::step(&mut app, 60);
        assert_eq!(taken(&mut app, &targets), [1, 1, 1, 0]);
        for level in [3, 5] {
            let mut app = testkit::app();
            testkit::fire_volley(&mut app, Ship::Peregrine, level, 1, false);
            let world = app.world_mut();
            let speed = world.query::<&Bullet>().single(world).unwrap().vel.x;
            assert!((speed - 60.).abs() < 1e-3, "LV {level}: {speed}");
        }
    }

    #[test]
    fn every_fourth_rail_cracks_through_everything_at_tier_two() {
        let mut app = testkit::app();
        let targets = row(&mut app, 5);
        assert!(testkit::fire_volley(&mut app, Ship::Peregrine, 5, 4, false), "a strong muzzle");
        testkit::step(&mut app, 60);
        assert_eq!(taken(&mut app, &targets), [2; 5]);
        let world = app.world_mut();
        assert_eq!(world.query::<&Crack>().iter(world).count(), 0, "the shot has flown");

        let mut app = testkit::app();
        let targets = row(&mut app, 5);
        assert!(!testkit::fire_volley(&mut app, Ship::Peregrine, 5, 3, false));
        testkit::step(&mut app, 60);
        assert_eq!(taken(&mut app, &targets), [1, 1, 1, 0, 0]);
    }

    /// Where Manta's waves first cross, ahead of the muzzle.
    fn tide_crossing() -> f32 {
        weapons::BULLET_SPEED * Ship::Manta.guns(1, false).speed * PI / MANTA_RATE
    }

    #[test]
    fn waves_raise_a_crest_where_they_cross() {
        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, Vec2::new(tide_crossing(), 0.5), 9, 0.1);
        testkit::fire_volley(&mut app, Ship::Manta, 1, 1, false);
        testkit::step(&mut app, 50);
        assert_eq!(taken(&mut app, &[target]), [CREST_DAMAGE]);
    }

    #[test]
    fn crest_grows_at_tier_one() {
        for (level, expected) in [(1, 0), (3, CREST_DAMAGE)] {
            let mut app = testkit::app();
            let target = testkit::hostile(&mut app, Vec2::new(tide_crossing(), 1.0), 9, 0.1);
            testkit::fire_volley(&mut app, Ship::Manta, level, 1, false);
            testkit::step(&mut app, 50);
            assert_eq!(taken(&mut app, &[target]), [expected], "LV {level}");
        }
    }

    #[test]
    fn focus_tightens_waves_into_a_jet_at_tier_two() {
        let base = weapons::BULLET_SPEED * Ship::Manta.guns(5, true).speed;
        for (level, focused, amp, speed) in [(5, true, JET_AMP, base * JET_SPEED), (5, false, MANTA_AMP, base), (3, true, MANTA_AMP, base)] {
            let mut app = testkit::app();
            testkit::fire_trigger(&mut app, Ship::Manta, level, &Trigger { tier: Ship::tier(level), focused, ..Trigger::at(Vec2::ZERO) });
            let mut widest: f32 = 0.;
            for _ in 0..60 {
                testkit::step(&mut app, 1);
                let world = app.world_mut();
                for (pos, bullet) in world.query::<(&PlanePos, &Bullet)>().iter(world) {
                    widest = widest.max(pos.curr.y.abs());
                    assert!((bullet.vel.x - speed).abs() < 1e-3, "LV {level} focus {focused}: {}", bullet.vel.x);
                }
            }
            assert!(widest <= amp + 1e-3 && widest > amp * 0.9, "LV {level} focus {focused}: {widest}");
        }
    }

    #[test]
    fn crest_never_reaches_past_a_blocker() {
        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, Vec2::new(tide_crossing(), 0.5), 9, 0.1);
        testkit::blocker(&mut app, Vec2::new(tide_crossing(), 0.3), 0.05);
        testkit::fire_volley(&mut app, Ship::Manta, 1, 1, false);
        testkit::step(&mut app, 50);
        assert_eq!(taken(&mut app, &[target]), [0]);
    }

    #[test]
    fn slug_carries_overkill_into_the_next_target() {
        let mut app = testkit::app();
        let first = testkit::hostile(&mut app, Vec2::new(4., 0.), 1, 0.4);
        let second = testkit::hostile(&mut app, Vec2::new(7., 0.), 5, 0.4);
        testkit::fire_volley(&mut app, Ship::Valkyrie, 1, 1, false);
        testkit::step(&mut app, 60);
        // The first takes the whole slug (2 on 1 hp); the overkill carries.
        assert_eq!(taken(&mut app, &[first, second]), [2, 1]);
    }

    #[test]
    fn slug_shrinks_as_it_punches_through() {
        let mut app = testkit::app();
        testkit::hostile(&mut app, Vec2::new(4., 0.), 1, 0.4);
        testkit::fire_volley(&mut app, Ship::Valkyrie, 1, 1, false);
        let world = app.world_mut();
        let before = world.query_filtered::<&Collider, With<Bullet>>().single(world).unwrap().radius;
        testkit::step(&mut app, 20);
        let world = app.world_mut();
        let after = world.query_filtered::<&Collider, With<Bullet>>().single(world).unwrap().radius;
        assert!((after - before * SLUG_CARRY_SCALE).abs() < 1e-4, "{before} → {after}");
    }

    #[test]
    fn shrapnel_at_tier_one_spares_the_struck_target() {
        for (behind, expected) in [(2., 1), (3., 0)] {
            let mut app = testkit::app();
            let struck = testkit::hostile(&mut app, Vec2::new(4., 0.), 9, 0.5);
            let other = testkit::hostile(&mut app, Vec2::new(4. + behind, 0.), 9, 0.5);
            testkit::fire_volley(&mut app, Ship::Valkyrie, 3, 1, false);
            let mut fragments = Vec::new();
            for _ in 0..40 {
                testkit::step(&mut app, 1);
                let world = app.world_mut();
                fragments = world
                    .query::<(&ShotLook, &HitMemory)>()
                    .iter(world)
                    .filter(|(look, _)| look.0 == ShotStyle::Shrapnel)
                    .map(|(_, memory)| memory.0.clone())
                    .collect();
                if !fragments.is_empty() {
                    break;
                }
            }
            assert_eq!(fragments.len(), SHRAPNEL_COUNT, "{behind} u behind");
            assert!(fragments.iter().all(|memory| memory.contains(&struck)));
            testkit::step(&mut app, 60);
            assert_eq!(taken(&mut app, &[struck, other]), [3, expected], "{behind} u behind");
        }
    }

    #[test]
    fn slug_staggers_light_enemies_at_tier_two_but_not_bosses() {
        let mut app = testkit::app();
        let light = testkit::hostile(&mut app, Vec2::new(4., 0.), 9, 0.5);
        testkit::fire_volley(&mut app, Ship::Valkyrie, 5, 1, false);
        let mut pushed = None;
        for _ in 0..30 {
            testkit::step(&mut app, 1);
            if let Some(d) = app.world().get::<crate::enemies::Displaced>(light) {
                pushed = Some(d.offset);
                break;
            }
        }
        let offset = pushed.expect("the light enemy is knocked back");
        assert!(offset.x > 0. && offset.y.abs() < 1e-3 && (offset.length() - STAGGER).abs() < 0.04, "{offset}");
        assert!(app.world().resource::<crate::render::vfx::ScreenShake>().remaining > 0.);

        let mut app = testkit::app();
        let boss = testkit::hostile(&mut app, Vec2::new(4., 0.), 99, 0.5);
        app.world_mut().entity_mut(boss).insert(crate::boss::Boss);
        testkit::fire_volley(&mut app, Ship::Valkyrie, 5, 1, false);
        testkit::step(&mut app, 30);
        assert!(app.world().get::<crate::enemies::Displaced>(boss).is_none());
        assert_eq!(taken(&mut app, &[boss]), [4]);
    }

    #[test]
    fn firefly_marks_its_target_and_the_swarm_prefers_it() {
        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, Vec2::new(3., 0.3), 9, 0.8);
        testkit::fire_volley(&mut app, Ship::Dragonfly, 1, 1, false);
        let mut mark = None;
        for _ in 0..40 {
            testkit::step(&mut app, 1);
            if let Some(lit) = app.world().get::<status::Lit>(target) {
                mark = Some(lit.left);
                break;
            }
        }
        let left = mark.expect("the firefly marks what it hits");
        assert!(left > status::LIT_SECS - 0.05 && left <= status::LIT_SECS, "{left}");

        assert_eq!(swarm_target(Vec2::ZERO, [(Vec2::new(2., 0.), false), (Vec2::new(5., 0.), true)].into_iter()), Some(Vec2::new(5., 0.)));
        assert_eq!(swarm_target(Vec2::ZERO, [(Vec2::new(2., 0.), false), (Vec2::new(5., 0.), false)].into_iter()), Some(Vec2::new(2., 0.)));

        // In flight: the same shot bends further towards a marked enemy.
        let mut heights = Vec::new();
        for marked in [false, true] {
            let mut app = testkit::app();
            testkit::hostile(&mut app, Vec2::new(5., 3.), 9, 0.3);
            let far = testkit::hostile(&mut app, Vec2::new(9., -4.), 9, 0.3);
            if marked {
                app.world_mut().entity_mut(far).insert(status::Lit { left: 2. });
            }
            testkit::fire_volley(&mut app, Ship::Dragonfly, 1, 1, false);
            testkit::step(&mut app, 8);
            let world = app.world_mut();
            heights.push(world.query_filtered::<&PlanePos, With<Flit>>().single(world).unwrap().curr.y);
        }
        assert!(heights[1] < heights[0] - 0.05, "{heights:?}");
    }

    #[test]
    fn lit_targets_take_one_more_at_tier_one() {
        for (level, marked, expected) in [(3, true, 2), (3, false, 1), (1, true, 1), (1, false, 1)] {
            let mut app = testkit::app();
            let target = testkit::hostile(&mut app, Vec2::new(3., 0.3), 9, 0.8);
            if marked {
                app.world_mut().entity_mut(target).insert(status::Lit { left: 2. });
            }
            testkit::fire_volley(&mut app, Ship::Dragonfly, level, 1, false);
            testkit::step(&mut app, 30);
            assert_eq!(taken(&mut app, &[target]), [expected], "LV {level} marked {marked}");
        }
    }

    #[test]
    fn fireflies_split_in_two_at_tier_two() {
        for (level, expected) in [(5, 2), (3, 1)] {
            let mut app = testkit::app();
            testkit::fire_volley(&mut app, Ship::Dragonfly, level, 1, false);
            let world = app.world_mut();
            let parent = world.query_filtered::<&Collider, With<Flit>>().single(world).unwrap().radius;
            testkit::step(&mut app, 43);
            let world = app.world_mut();
            let shots: Vec<(Vec2, f32)> = world
                .query_filtered::<(&Bullet, &Collider), With<Flit>>()
                .iter(world)
                .map(|(bullet, collider)| (bullet.vel, collider.radius))
                .collect();
            assert_eq!(shots.len(), expected, "LV {level}");
            if expected == 2 {
                assert!(shots.iter().all(|(_, r)| (r - parent * BROOD_SCALE).abs() < 1e-4));
                let between = shots[0].0.angle_to(shots[1].0).abs();
                assert!((between - 2. * BROOD_SPREAD).abs() < 0.05, "{between}");
            }
        }
    }

    #[test]
    fn brood_young_keep_running_hot_in_overdrive() {
        let mut app = testkit::app();
        testkit::fire_volley(&mut app, Ship::Dragonfly, 5, 1, true);
        testkit::step(&mut app, 43);
        let world = app.world_mut();
        let young = world.query_filtered::<(), (With<Flit>, With<hits::Overdriven>)>().iter(world).count();
        assert_eq!(young, 2);
    }

    fn tips(app: &mut App) -> usize {
        let world = app.world_mut();
        world.query::<(&TungstenTip, &ChildOf)>().iter(world).count()
    }

    #[test]
    fn heavy_rounds_shots_carry_a_tungsten_tip() {
        for (bonus, expected) in [(0, 0), (1, 2)] {
            let mut app = testkit::app();
            testkit::fire_trigger(&mut app, Ship::Phoenix, 1, &Trigger { bonus, ..Trigger::at(Vec2::ZERO) });
            assert_eq!(tips(&mut app), expected, "bonus {bonus}");
        }
    }

    #[test]
    fn final_review_corona_never_burns_a_shielded_target() {
        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, Vec2::new(crossing(), 0.8), 9, 0.2);
        app.world_mut().entity_mut(target).insert(Invulnerable { secs: 5. });
        flare(&mut app, 2, 3);
        testkit::step(&mut app, 40);
        assert!(app.world().get::<Burning>(target).is_none());
    }
}

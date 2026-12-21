//! SINGULARITY: a gravity well that flies a short way, holds, pulls light
//! enemies in, burns what crosses its horizon and collapses.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::time::Fixed;

use super::{ModuleId, Volley};
use crate::audio::{Loop, LoopSound, SoundCue};
use crate::combat::{BulletAssets, Hostile, ShotBlocker};
use crate::combat::damage::Harm;
use crate::combat::hits::ShotLook;
use crate::core::{Depth, InPlane, PlanePos};
use crate::enemies::Displaced;
use crate::render::projectiles::ShotStyle;
use crate::render::vfx::ScreenShake;

pub const WELL_SPEED: f32 = 16.;
pub const WELL_TRAVEL_SECS: f32 = 0.6;
pub const WELL_HOLD_SECS: f32 = 1.6;
/// Light enemies this close (centre to centre) are pulled in.
pub const WELL_PULL_RADIUS: f32 = 4.5;
/// Fastest pull, in units per second.
pub const WELL_PULL_SPEED: f32 = 4.;
/// Enemies whose edge is this close burn.
pub const WELL_HORIZON: f32 = 1.2;
pub const WELL_TICK_SECS: f32 = 0.2;
pub const WELL_COLLAPSE_RADIUS: f32 = 2.5;
pub const WELL_COLLAPSE_DAMAGE: i32 = 4;
/// How fast a pulled enemy drifts back to its path once nothing pulls.
pub const WELL_RELAX_SPEED: f32 = 4.;
const HORIZON_DAMAGE: i32 = 1;
/// Slack for timers summed from fixed steps.
const EPSILON: f32 = 1e-4;

/// A gravity well: `age` since launch, `tick` towards the next horizon burn.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Well {
    pub age: f32,
    pub tick: f32,
}

/// A collapse, for the effects.
#[derive(Message, Debug, Clone, Copy)]
pub struct WellCollapsed {
    pub pos: Vec2,
}

pub(super) fn fire(
    mut commands: Commands,
    assets: Res<BulletAssets>,
    mut volleys: MessageReader<Volley>,
    wells: Query<(), With<Well>>,
) {
    let mut open = wells.is_empty();
    for volley in volleys.read() {
        if !open || !volley.fires(ModuleId::Singularity) {
            continue;
        }
        open = false;
        let handles = assets.style(ShotStyle::WellCore);
        let scale = Vec3::splat(WELL_HORIZON * 0.6);
        commands
            .spawn((
                Well::default(),
                PlanePos::new(volley.origin),
                Depth(0.0),
                InPlane,
                ShotLook(ShotStyle::WellCore),
                Transform::from_translation(volley.origin.extend(0.0)).with_scale(scale),
                Visibility::default(),
                Mesh3d(handles.core_mesh.clone()),
                MeshMaterial3d(handles.core_material.clone()),
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(assets.glow_mesh.clone()),
                MeshMaterial3d(handles.glow_material.clone()),
                handles.glow_transform,
                NotShadowCaster,
            ));
    }
}

/// Flies each well, then holds it: it pulls, burns its horizon and finally
/// collapses. Pulled enemies drift back once no well holds them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_wells(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    mut wells: Query<(Entity, &mut Well, &mut PlanePos), (Without<Hostile>, Without<ShotBlocker>)>,
    mut displaced: Query<(Entity, &mut Displaced)>,
    mut harm: Harm,
    mut shake: Option<ResMut<ScreenShake>>,
    mut sound: MessageWriter<SoundCue>,
    mut collapsed: MessageWriter<WellCollapsed>,
) {
    let dt = time.delta_secs();
    let mut pulled = Vec::new();
    for (entity, mut well, mut pos) in &mut wells {
        let before = well.age;
        well.age += dt;
        if before < WELL_TRAVEL_SECS {
            let flown = well.age.min(WELL_TRAVEL_SECS) - before;
            let next = pos.curr + Vec2::X * WELL_SPEED * flown;
            pos.set(next);
        } else {
            let here = pos.curr;
            pos.set(here);
        }
        let held = (well.age - WELL_TRAVEL_SECS).max(0.0) - (before - WELL_TRAVEL_SECS).max(0.0);
        if held <= 0.0 {
            continue;
        }
        let centre = pos.curr;
        if before <= WELL_TRAVEL_SECS {
            commands.entity(entity).insert(Loop(LoopSound::WellHum));
        }

        let targets = harm.targets();
        for target in targets.iter().filter(|t| t.light && t.pos.distance(centre) <= WELL_PULL_RADIUS) {
            let step = (centre - target.pos).clamp_length_max(WELL_PULL_SPEED * held);
            match displaced.get_mut(target.entity) {
                Ok((_, mut d)) => d.offset += step,
                Err(_) => {
                    commands.entity(target.entity).try_insert(Displaced { offset: step });
                }
            }
            pulled.push(target.entity);
        }

        well.tick += held;
        while well.tick >= WELL_TICK_SECS - EPSILON {
            well.tick -= WELL_TICK_SECS;
            for target in &targets {
                if target.pos.distance(centre) - target.radius <= WELL_HORIZON && !harm.blocked(centre, target.pos) {
                    harm.deal(target.entity, HORIZON_DAMAGE);
                }
            }
        }

        if well.age >= WELL_TRAVEL_SECS + WELL_HOLD_SECS - EPSILON {
            for target in harm.targets() {
                if target.pos.distance(centre) - target.radius <= WELL_COLLAPSE_RADIUS
                    && !harm.blocked(centre, target.pos)
                {
                    harm.deal(target.entity, WELL_COLLAPSE_DAMAGE);
                }
            }
            if let Some(shake) = shake.as_mut() {
                shake.trigger(0.12, 0.08);
            }
            sound.write(SoundCue::WellCollapse);
            collapsed.write(WellCollapsed { pos: centre });
            commands.entity(entity).despawn();
        }
    }
    relax(&mut commands, &mut displaced, &pulled, dt);
}

/// Lets go of every pull not renewed this tick.
fn relax(commands: &mut Commands, displaced: &mut Query<(Entity, &mut Displaced)>, pulled: &[Entity], dt: f32) {
    for (entity, mut d) in displaced.iter_mut() {
        if pulled.contains(&entity) {
            continue;
        }
        let back = d.offset.length().min(WELL_RELAX_SPEED * dt);
        let offset = d.offset;
        d.offset = offset - offset.normalize_or_zero() * back;
        if d.offset.length() <= EPSILON {
            commands.entity(entity).remove::<Displaced>();
        }
    }
}

/// Removes every well when the weapon is stripped or the run ends.
pub(crate) fn clear_wells(mut commands: Commands, wells: Query<Entity, With<Well>>) {
    for entity in &wells {
        commands.entity(entity).despawn();
    }
}

pub(crate) fn clear_wells_on_strip(
    commands: Commands,
    mut stripped: MessageReader<crate::combat::weapons::WeaponStripped>,
    wells: Query<Entity, With<Well>>,
) {
    if stripped.read().count() > 0 {
        clear_wells(commands, wells);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boss::Boss;
    use crate::combat::weapons::{WeaponLevel, WeaponSurplus, strip_weapon};
    use crate::combat::{ScriptedDeath, testkit};
    use crate::core::PlanePos;
    use crate::enemies::Displaced;
    use crate::enemy_ai::Scripted;
    use crate::fleet::Ship;
    use crate::input::Action;
    use crate::player::Player;
    use crate::state::AppState;
    use leafwing_input_manager::prelude::ActionState;

    const ORIGIN: Vec2 = Vec2::new(-12., 0.);
    /// Where a well fired from `ORIGIN` stops.
    const STOP: Vec2 = Vec2::new(ORIGIN.x + WELL_SPEED * WELL_TRAVEL_SECS, 0.);
    const TRAVEL_TICKS: u32 = (WELL_TRAVEL_SECS / testkit::STEP + 0.5) as u32;

    fn fire_well(app: &mut App, origin: Vec2) {
        app.world_mut().write_message(Volley {
            number: 1,
            origin,
            modules: [Some(ModuleId::Singularity), None],
            bonus: 0,
            ship: Ship::Phoenix,
            overdrive: false,
        });
    }

    fn wells(app: &mut App) -> Vec<(Entity, Vec2)> {
        let world = app.world_mut();
        world.query_filtered::<(Entity, &PlanePos), With<Well>>().iter(world).map(|(e, p)| (e, p.curr)).collect()
    }

    fn displaced(app: &App, entity: Entity) -> Option<Vec2> {
        app.world().get::<Displaced>(entity).map(|d| d.offset)
    }

    #[test]
    fn only_one_well_at_a_time() {
        let mut app = testkit::app();
        let mut level = WeaponLevel::new(6);
        assert!(level.select(9));
        app.insert_resource(level);
        app.insert_resource(WeaponSurplus { stacks: 0, overdrive: 60.0 });
        let mut seen = Vec::new();
        for tick in 0..360 {
            let world = app.world_mut();
            world.query_filtered::<&mut ActionState<Action>, With<Player>>().single_mut(world).unwrap().press(&Action::Fire);
            testkit::step(&mut app, 1);
            let now = wells(&mut app);
            assert!(now.len() <= 1, "tick {tick}: {} wells", now.len());
            if tick > 10 && tick < 120 {
                assert_eq!(now.len(), 1, "tick {tick}");
            }
            for (entity, _) in now {
                if !seen.iter().any(|(e, _)| *e == entity) {
                    seen.push((entity, tick));
                }
            }
        }
        assert!(seen.len() >= 2, "a new well follows the collapse");
        let gap = (seen[1].1 - seen[0].1) as f32 * testkit::STEP;
        assert!(gap >= WELL_TRAVEL_SECS + WELL_HOLD_SECS - 0.02, "next well after {gap} s");
    }

    #[test]
    fn well_travels_its_distance_then_holds() {
        let mut app = testkit::app();
        fire_well(&mut app, Vec2::new(-12., 5.));
        testkit::step(&mut app, TRAVEL_TICKS + 1);
        let at = wells(&mut app)[0].1;
        assert!((at.x - (-12. + WELL_SPEED * WELL_TRAVEL_SECS)).abs() < 0.1, "{at}");
        testkit::step(&mut app, 60);
        assert!((wells(&mut app)[0].1 - at).length() < 1e-4);
    }

    #[test]
    fn well_pulls_light_hostiles_but_never_bosses_or_scripted() {
        let mut app = testkit::app();
        let light = testkit::hostile(&mut app, STOP + Vec2::new(3., 0.), 99, 0.5);
        let boss = testkit::hostile(&mut app, STOP + Vec2::new(0., 3.), 99, 0.5);
        app.world_mut().entity_mut(boss).insert(Boss);
        let scripted = testkit::hostile(&mut app, STOP + Vec2::new(0., -3.), 99, 0.5);
        app.world_mut().entity_mut(scripted).insert(Scripted);
        let ending = testkit::hostile(&mut app, STOP + Vec2::new(-3., 0.), 99, 0.5);
        app.world_mut().entity_mut(ending).insert(ScriptedDeath);
        let big = testkit::hostile(&mut app, STOP + Vec2::new(2., 2.), 99, 0.8);
        fire_well(&mut app, ORIGIN);
        testkit::step(&mut app, TRAVEL_TICKS + 1 + 60);
        let pull = displaced(&app, light).expect("the light hostile is pulled");
        assert!(pull.x < -0.5 && pull.length() <= WELL_PULL_SPEED * 0.5 + 0.05, "{pull}");
        for heavy in [boss, scripted, ending, big] {
            assert!(displaced(&app, heavy).is_none());
        }
    }

    #[test]
    fn horizon_ticks_and_collapse_deals_four() {
        let mut app = testkit::app();
        testkit::hostile(&mut app, STOP + Vec2::new(1., 0.), 99, 0.5);
        fire_well(&mut app, ORIGIN);
        testkit::step(&mut app, TRAVEL_TICKS + 1);
        assert_eq!(testkit::damage(&mut app), 0, "no harm in flight");
        // A tick every 0.2 s of the 1.6 s hold: seven before the last...
        testkit::step(&mut app, 190);
        assert_eq!(testkit::damage(&mut app), 7);
        // ...and the eighth lands with the collapse.
        testkit::step(&mut app, 5);
        assert_eq!(testkit::damage(&mut app), 1 + WELL_COLLAPSE_DAMAGE);
        assert!(wells(&mut app).is_empty());
    }

    #[test]
    fn scripted_death_hostile_is_not_killed_by_the_horizon() {
        let mut app = testkit::app();
        let ending = testkit::hostile(&mut app, STOP + Vec2::new(1., 0.), 3, 0.5);
        app.world_mut().entity_mut(ending).insert(ScriptedDeath);
        fire_well(&mut app, ORIGIN);
        testkit::step(&mut app, 300);
        assert!(testkit::kills(&mut app).is_empty());
        assert!(app.world().get_entity(ending).is_ok());
    }

    #[test]
    fn collapse_never_reaches_past_a_blocker() {
        let mut app = testkit::app();
        let hidden = testkit::hostile(&mut app, STOP + Vec2::new(2., 0.), 99, 0.5);
        testkit::blocker(&mut app, STOP + Vec2::new(1., 0.), 0.3);
        fire_well(&mut app, ORIGIN);
        testkit::step(&mut app, 300);
        let hits: Vec<_> = app.world_mut().resource_mut::<Messages<crate::combat::Damaged>>().drain().collect();
        assert!(hits.iter().all(|hit| hit.entity != hidden));
    }

    #[test]
    fn wells_and_pulls_clear_on_strip_and_run_end() {
        let mut app = testkit::app();
        let light = testkit::hostile(&mut app, STOP + Vec2::new(3., 0.), 99, 0.5);
        fire_well(&mut app, ORIGIN);
        testkit::step(&mut app, TRAVEL_TICKS + 30);
        assert!(displaced(&app, light).is_some());
        strip_weapon(app.world_mut());
        app.update();
        assert!(wells(&mut app).is_empty());
        testkit::step(&mut app, 60);
        assert!(displaced(&app, light).is_none(), "the pull fades and is removed");

        fire_well(&mut app, ORIGIN);
        testkit::step(&mut app, 10);
        assert_eq!(wells(&mut app).len(), 1);
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::GameOver);
        app.update();
        assert!(wells(&mut app).is_empty());
    }
}

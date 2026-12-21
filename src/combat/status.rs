//! Lasting effects a hit leaves on an enemy: `Burning` and `Lit`.

use bevy::prelude::*;
use bevy::time::Fixed;

use super::damage::Harm;
use super::hits::ShotHit;

/// How long a fire burns after the latest igniting hit.
pub const BURN_SECS: f32 = 1.5;
/// A burning enemy takes 1 damage this often.
pub const BURN_TICK: f32 = 0.5;
/// How long a mark lasts.
pub const LIT_SECS: f32 = 2.0;
/// Slack for timers summed from fixed steps.
const EPSILON: f32 = 1e-4;

/// On fire: `left` seconds still to burn, `tick` towards the next damage. A
/// new igniting hit renews `left` and keeps `tick`; fires never stack.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Burning {
    pub left: f32,
    pub tick: f32,
}

/// Marked for the swarm, with `left` seconds to go.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Lit {
    pub left: f32,
}

/// A burning enemy died here.
#[derive(Message, Debug, Clone, Copy)]
pub struct Smoldered {
    pub pos: Vec2,
}

/// Sets fire to and marks what the player's shots hit.
pub(crate) fn apply_statuses(
    mut commands: Commands,
    mut hits: MessageReader<ShotHit>,
    mut burning: Query<&mut Burning>,
) {
    for hit in hits.read() {
        // Only a wound takes: a shield stops statuses too, and the dead need none.
        if !matches!(hit.dealt, super::damage::Dealt::Wounded { .. }) {
            continue;
        }
        if hit.on_hit.ignite {
            ignite(&mut commands, &mut burning, hit.target);
        }
        if hit.on_hit.mark {
            commands.entity(hit.target).try_insert(Lit { left: LIT_SECS });
        }
    }
}

/// Sets `target` on fire, or renews its fire.
pub(crate) fn ignite(commands: &mut Commands, burning: &mut Query<&mut Burning>, target: Entity) {
    match burning.get_mut(target) {
        Ok(mut fire) => fire.left = BURN_SECS,
        Err(_) => {
            commands.entity(target).try_insert(Burning { left: BURN_SECS, tick: 0.0 });
        }
    }
}

/// Burns, and puts out fires that have run their course.
pub(crate) fn burn(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    mut fires: Query<(Entity, &mut Burning)>,
    mut harm: Harm,
) {
    let dt = time.delta_secs();
    for (entity, mut fire) in &mut fires {
        fire.tick += dt;
        fire.left -= dt;
        if fire.tick >= BURN_TICK - EPSILON {
            fire.tick -= BURN_TICK;
            if matches!(harm.deal(entity, 1), super::damage::Dealt::Killed { .. }) {
                continue;
            }
        }
        if fire.left <= EPSILON {
            commands.entity(entity).try_remove::<Burning>();
        }
    }
}

/// Lets marks fade.
pub(crate) fn fade_marks(mut commands: Commands, time: Res<Time<Fixed>>, mut marks: Query<(Entity, &mut Lit)>) {
    for (entity, mut mark) in &mut marks {
        mark.left -= time.delta_secs();
        if mark.left <= 0.0 {
            commands.entity(entity).try_remove::<Lit>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::hits::OnHit;
    use crate::combat::testkit;

    const AT: Vec2 = Vec2::new(2., 0.);

    fn igniting_shot(app: &mut App) {
        testkit::shot(app, AT, Vec2::new(1., 0.), 1, OnHit { ignite: true, ..default() });
    }

    #[test]
    fn burning_deals_one_every_half_second_for_one_and_a_half() {
        let mut app = testkit::app();
        testkit::hostile(&mut app, AT, 99, 0.5);
        igniting_shot(&mut app);
        testkit::step(&mut app, 2);
        assert_eq!(testkit::damage(&mut app), 1, "the shot itself");
        testkit::step(&mut app, 240);
        assert_eq!(testkit::damage(&mut app), 3, "1 every 0.5 s for 1.5 s");

        let mut app = testkit::app();
        testkit::hostile(&mut app, AT, 99, 0.5);
        igniting_shot(&mut app);
        testkit::step(&mut app, 120);
        igniting_shot(&mut app);
        testkit::step(&mut app, 360);
        assert_eq!(testkit::damage(&mut app), 2 + 5, "renewed, not stacked");
    }

    #[test]
    fn lit_fades_after_two_seconds() {
        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, AT, 99, 0.5);
        testkit::shot(&mut app, AT, Vec2::new(1., 0.), 1, OnHit { mark: true, ..default() });
        testkit::step(&mut app, 2);
        testkit::step(&mut app, 226);
        assert!(app.world().get::<Lit>(target).is_some(), "still lit at 1.9 s");
        testkit::step(&mut app, 24);
        assert!(app.world().get::<Lit>(target).is_none(), "gone at 2.1 s");
    }

    #[test]
    fn burning_kill_smolders() {
        let mut app = testkit::app();
        let target = testkit::hostile(&mut app, AT, 1, 0.5);
        app.world_mut().entity_mut(target).insert(Burning { left: BURN_SECS, tick: 0. });
        testkit::step(&mut app, 70);
        let smoke: Vec<Smoldered> = app.world_mut().resource_mut::<Messages<Smoldered>>().drain().collect();
        assert_eq!(smoke.len(), 1);
        assert!((smoke[0].pos - AT).length() < 1e-3);
        assert_eq!(testkit::kills(&mut app).len(), 1);
    }

    #[test]
    fn unburnt_kill_does_not_smolder() {
        let mut app = testkit::app();
        testkit::hostile(&mut app, AT, 1, 0.5);
        testkit::shot(&mut app, AT, Vec2::new(1., 0.), 1, OnHit::default());
        testkit::step(&mut app, 4);
        assert_eq!(testkit::kills(&mut app).len(), 1);
        assert!(app.world_mut().resource_mut::<Messages<Smoldered>>().drain().next().is_none());
    }
}

//! The graze meter and the score multiplier it feeds.
//!
//! A graze is a near miss: an enemy bullet that passes close to the player's
//! hitbox without touching it. Each such bullet counts once, filling the meter
//! and nudging the score multiplier up. The combo count in [`GrazeEvent`] is
//! consumed by the audio in a later task.

use bevy::prelude::*;
use bevy::time::Fixed;

use crate::combat::{Bullet, Faction, Grazed, Invulnerable};
use crate::core::{Collider, GameSet, PlanePos};
use crate::mechanics::score::Score;
use crate::player::{Player, PlayerConfig};

/// Enemies contribute a graze while their bullet passes within this distance
/// of the player's hitbox centre, plus the bullet's own radius.
pub const GRAZE_RADIUS: f32 = 1.0;
/// How much meter energy one graze adds.
pub const GRAZE_GAIN: f32 = 4.0;
/// How much the score multiplier grows per graze.
pub const MULT_PER_GRAZE: f32 = 0.05;
/// Upper bound of the score multiplier.
pub const MULT_MAX: f32 = 8.0;
/// The meter never holds more than this.
pub const GRAZE_METER_MAX: f32 = 100.0;
/// Grazes closer together than this count as one combo.
pub const GRAZE_COMBO_WINDOW: f32 = 0.5;

/// How much graze energy the player has stored, in `0..=100`.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct GrazeMeter {
    pub value: f32,
}

/// Sent once per grazed bullet.
#[derive(Message, Debug, Clone, Copy)]
pub struct GrazeEvent {
    pub gained: f32,
    /// Where the graze happened, for a spark effect later.
    pub pos: Vec2,
    /// Grazes in the current combo window; the first one is `1`.
    pub combo: u32,
}

/// A bullet passing close enough to count as a graze, but not close enough to hit.
pub fn is_graze(player: Vec2, hitbox_r: f32, bullet: Vec2, bullet_r: f32) -> bool {
    let distance = player.distance(bullet);
    distance <= GRAZE_RADIUS + bullet_r && distance > hitbox_r + bullet_r
}

/// Tracks how long ago the last graze happened, for [`GrazeEvent::combo`].
#[derive(Default)]
struct ComboState {
    since_last: f32,
    combo: u32,
}

/// Counts each enemy bullet that passes through the graze ring once.
///
/// Runs after the hit systems, so a bullet that hits the player has already
/// been removed. Bullets are marked with [`Grazed`] so a bullet that lingers in
/// the ring for many ticks still only counts once.
fn graze_system(
    ship: Option<Res<crate::fleet::Ship>>,
    time: Res<Time<Fixed>>,
    cfg: Res<PlayerConfig>,
    mut commands: Commands,
    mut meter: ResMut<GrazeMeter>,
    mut score: ResMut<Score>,
    mut events: MessageWriter<GrazeEvent>,
    mut combo: Local<ComboState>,
    players: Query<(&PlanePos, Option<&Invulnerable>), With<Player>>,
    bullets: Query<(Entity, &Bullet, &PlanePos, &Collider), Without<Grazed>>,
    perks: Option<Res<crate::mechanics::perks::Perks>>,
) {
    let charge = if ship.as_deref() == Some(&crate::fleet::Ship::Manta) { 1.25 } else { 1. };
    let amp = perks.map_or(1.0, |perks| perks.graze_factor());
    combo.since_last += time.delta_secs();
    if combo.since_last > GRAZE_COMBO_WINDOW {
        combo.combo = 0;
    }

    let Some((player_pos, invulnerable)) = players.iter().next() else {
        return;
    };
    if invulnerable.is_some() {
        return;
    }

    for (entity, bullet, pos, collider) in &bullets {
        if bullet.faction != Faction::Enemy {
            continue;
        }
        if !is_graze(player_pos.curr, cfg.hitbox_radius, pos.curr, collider.radius) {
            continue;
        }

        commands.entity(entity).insert(Grazed);
        let before = meter.value;
        meter.value = (meter.value + GRAZE_GAIN * amp * charge).min(GRAZE_METER_MAX);
        score.multiplier = (score.multiplier + MULT_PER_GRAZE * amp).min(MULT_MAX);

        combo.combo += 1;
        combo.since_last = 0.0;
        events.write(GrazeEvent {
            gained: meter.value - before,
            pos: pos.curr,
            combo: combo.combo,
        });
    }
}

/// Wires up graze detection and the meter.
pub struct GrazePlugin;

impl Plugin for GrazePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GrazeMeter>()
            .add_message::<GrazeEvent>()
            .add_systems(
                FixedUpdate,
                graze_system
                    .after(crate::combat::collision::enemy_bullets_hit_player)
                    .in_set(GameSet::Collision),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;
    use bevy::state::app::StatesPlugin;
    use std::time::Duration;

    const STEP: f32 = 1.0 / 120.0;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        app
    }

    /// Advances the fixed clock by one tick and runs the gameplay schedule.
    fn tick(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(STEP));
        app.world_mut().run_schedule(FixedUpdate);
    }

    fn player_pos(app: &mut App) -> Vec2 {
        let mut players = app
            .world_mut()
            .query_filtered::<&PlanePos, With<Player>>();
        players
            .single(app.world())
            .expect("the player is spawned on entering Playing")
            .curr
    }

    /// Spawns a stationary enemy bullet at `pos` with the standard enemy radius.
    fn spawn_enemy_bullet(app: &mut App, pos: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                Bullet {
                    faction: Faction::Enemy,
                    vel: Vec2::ZERO,
                    damage: 1,
                },
                PlanePos::new(pos),
                Collider { radius: 0.25 },
                crate::core::Depth(0.0),
                crate::core::InPlane,
                Transform::from_xyz(pos.x, pos.y, 0.0),
            ))
            .id()
    }

    #[test]
    fn graze_ring() {
        assert!(is_graze(Vec2::ZERO, 0.15, Vec2::new(0.9, 0.0), 0.25));
        assert!(!is_graze(Vec2::ZERO, 0.15, Vec2::new(0.3, 0.0), 0.25));
        assert!(!is_graze(Vec2::ZERO, 0.15, Vec2::new(1.3, 0.0), 0.25));
    }

    #[test]
    fn bullet_grazes_once() {
        let mut app = test_app();
        let center = player_pos(&mut app);
        spawn_enemy_bullet(&mut app, center + Vec2::new(0.9, 0.0));

        for _ in 0..10 {
            tick(&mut app);
        }

        assert_eq!(app.world().resource::<GrazeMeter>().value, 4.0);
    }

    #[test]
    fn meter_caps_at_100() {
        let mut app = test_app();
        let center = player_pos(&mut app);
        for i in 0..30 {
            let angle = i as f32 * 0.2;
            spawn_enemy_bullet(&mut app, center + Vec2::from_angle(angle) * 0.9);
        }

        tick(&mut app);

        assert_eq!(app.world().resource::<GrazeMeter>().value, 100.0);
    }

    #[test]
    fn multiplier_caps() {
        let mut app = test_app();
        let center = player_pos(&mut app);
        for i in 0..200 {
            let angle = i as f32 * 0.1;
            spawn_enemy_bullet(&mut app, center + Vec2::from_angle(angle) * 0.9);
        }

        tick(&mut app);

        assert_eq!(app.world().resource::<Score>().multiplier, 8.0);
    }

    #[test]
    fn no_graze_while_invulnerable() {
        let mut app = test_app();
        let player = {
            let mut players = app.world_mut().query_filtered::<Entity, With<Player>>();
            players.single(app.world()).expect("player spawned")
        };
        app.world_mut()
            .entity_mut(player)
            .insert(Invulnerable { secs: 1.0 });

        let center = player_pos(&mut app);
        spawn_enemy_bullet(&mut app, center + Vec2::new(0.9, 0.0));

        tick(&mut app);

        assert_eq!(app.world().resource::<GrazeMeter>().value, 0.0);
        assert_eq!(app.world().resource::<Score>().multiplier, 1.0);
    }
}

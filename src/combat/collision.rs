//! Hit detection between bullets, hostiles and the player.

use bevy::prelude::*;

use super::{
    Bullet, CaptiveKind, Damaged, DropKind, EnemyKilled, Faction, Health, Hostile, Invulnerable,
    PlayerHit, ScoreValue, ScriptedDeath, Shootable, ShotBlocker,
};
use crate::core::{Collider, InPlane, PlanePos, geom};
use crate::enemies::{EnemyBehaviour, LEAP_WINDUP, Leaper, Rams, SwarmMember};
use crate::player::Player;

/// Player bullets damage in-plane hostiles and are absorbed by blockers or
/// invulnerable hostiles.
///
/// A bullet is removed on its first hit, and a target dies at most once per
/// tick: several bullets landing in the same step only produce one
/// [`EnemyKilled`].
pub fn player_bullets_hit_hostiles(
    mut commands: Commands,
    bullets: Query<(Entity, &Bullet, &PlanePos, &Collider)>,
    mut targets: Query<
        (
            Entity,
            &PlanePos,
            &Collider,
            &mut Health,
            Option<&DropKind>,
            Option<&CaptiveKind>,
            Option<&SwarmMember>,
            Option<&EnemyBehaviour>,
            Has<Invulnerable>,
            Has<ScriptedDeath>,
        ),
        (With<Hostile>, With<InPlane>),
    >,
    blockers: Query<(&PlanePos, &Collider), (With<ShotBlocker>, With<InPlane>)>,
    scores: Query<&ScoreValue>,
    mut damaged: MessageWriter<Damaged>,
    mut killed: MessageWriter<EnemyKilled>,
) {
    'shots: for (bullet_entity, bullet, pos, collider) in &bullets {
        if bullet.faction != Faction::Player {
            continue;
        }

        let first_block = blockers
            .iter()
            .filter_map(|(block_pos, block_collider)| {
                geom::swept_contact(
                    pos.prev,
                    pos.curr,
                    collider.radius,
                    block_pos.curr,
                    block_collider.radius,
                )
            })
            .min_by(f32::total_cmp);

        for (
            target_entity,
            target_pos,
            target_collider,
            mut health,
            drop,
            captive,
            swarm,
            behaviour,
            invulnerable,
            scripted,
        ) in &mut targets
        {
            // Already killed by an earlier bullet in this same tick.
            if health.hp <= 0 {
                continue;
            }

            if geom::swept_hit(
                pos.prev,
                pos.curr,
                collider.radius,
                target_pos.curr,
                target_collider.radius,
            ) {
                if let Some(block) = first_block
                    && !geom::swept_contact(
                        pos.prev,
                        pos.curr,
                        collider.radius,
                        target_pos.curr,
                        target_collider.radius,
                    )
                    .is_some_and(|hit| hit <= block)
                {
                    continue;
                }
                commands.entity(bullet_entity).despawn();
                if invulnerable {
                    continue 'shots;
                }
                health.hp -= bullet.damage;
                damaged.write(Damaged {
                    entity: target_entity,
                    amount: bullet.damage,
                });
                if health.hp <= 0 && !scripted {
                    let score = scores.get(target_entity).map_or(0, |value| value.0);
                    killed.write(EnemyKilled {
                        entity: target_entity,
                        pos: target_pos.curr,
                        score,
                        drop: drop.and_then(|drop| drop.0),
                        captive: captive.and_then(|captive| captive.0),
                        swarm: swarm.map(|member| member.0),
                        organic: behaviour.is_some_and(EnemyBehaviour::is_organic),
                        radius: target_collider.radius,
                    });
                    commands.entity(target_entity).despawn();
                }

                // A bullet only ever hits one target.
                continue 'shots;
            }
        }
        if first_block.is_some() {
            commands.entity(bullet_entity).despawn();
        }
    }
}

/// Score for shooting down an enemy rocket.
pub const MISSILE_SHOOT_DOWN_SCORE: u32 = 25;
/// A player shot destroys a missile within this distance of its centre. Wider
/// than the missile's own collider so it is a fair target to hit.
pub const MISSILE_SHOOT_DOWN_RADIUS: f32 = 0.45;

/// Player shots destroy enemy rockets: homing missiles and tank rockets.
///
/// Both the shot and the missile are removed. The missile is reported as a
/// small [`EnemyKilled`] so the score, explosion and sound follow the usual
/// kill path. Runs before [`player_bullets_hit_hostiles`], so a shot that
/// stops a missile never also damages the enemy behind it.
pub fn player_bullets_hit_missiles(
    mut commands: Commands,
    shots: Query<(Entity, &Bullet, &PlanePos, &Collider)>,
    missiles: Query<(Entity, &Bullet, &PlanePos, &Collider), With<Shootable>>,
    mut killed: MessageWriter<EnemyKilled>,
) {
    let mut destroyed: Vec<Entity> = Vec::new();
    for (shot_entity, shot, shot_pos, shot_collider) in &shots {
        if shot.faction != Faction::Player {
            continue;
        }
        for (missile_entity, missile, missile_pos, missile_collider) in &missiles {
            if missile.faction != Faction::Enemy || destroyed.contains(&missile_entity) {
                continue;
            }
            if geom::swept_hit(
                shot_pos.prev,
                shot_pos.curr,
                shot_collider.radius,
                missile_pos.curr,
                missile_collider.radius.max(MISSILE_SHOOT_DOWN_RADIUS),
            ) {
                destroyed.push(missile_entity);
                commands.entity(shot_entity).despawn();
                commands.entity(missile_entity).despawn();
                killed.write(EnemyKilled {
                    entity: missile_entity,
                    pos: missile_pos.curr,
                    score: MISSILE_SHOOT_DOWN_SCORE,
                    drop: None,
                    captive: None,
                    swarm: None,
                    organic: false,
                    radius: missile_collider.radius,
                });
                break;
            }
        }
    }
}

/// Enemy bullets hit the player unless the player is invulnerable.
pub fn enemy_bullets_hit_player(
    mut commands: Commands,
    bullets: Query<(Entity, &Bullet, &PlanePos, &Collider)>,
    players: Query<(&PlanePos, &Collider, Option<&Invulnerable>), (With<Player>, With<InPlane>)>,
    mut hit: MessageWriter<PlayerHit>,
) {
    for (bullet_entity, bullet, pos, collider) in &bullets {
        if bullet.faction != Faction::Enemy {
            continue;
        }

        for (player_pos, player_collider, invulnerable) in &players {
            if invulnerable.is_some() {
                continue;
            }

            if geom::swept_hit(
                pos.prev,
                pos.curr,
                collider.radius,
                player_pos.curr,
                player_collider.radius,
            ) {
                hit.write(PlayerHit { pos: player_pos.curr });
                commands.entity(bullet_entity).despawn();
                break;
            }
        }
    }
}

/// A leaping beast that crashes into the player hurts it, once per leap.
pub fn rams_hit_player(
    mut rams: Query<(&mut Leaper, &PlanePos, &Collider), (With<Rams>, With<InPlane>)>,
    players: Query<(&PlanePos, &Collider, Has<Invulnerable>), (With<Player>, With<InPlane>)>,
    mut hit: MessageWriter<PlayerHit>,
) {
    for (mut leaper, pos, collider) in &mut rams {
        if leaper.hit || !leaper.since.is_some_and(|since| since > LEAP_WINDUP) {
            continue;
        }
        for (player_pos, player_collider, invulnerable) in &players {
            if !invulnerable && pos.curr.distance(player_pos.curr) < collider.radius + player_collider.radius {
                hit.write(PlayerHit { pos: player_pos.curr });
                leaper.hit = true;
                break;
            }
        }
    }
}

/// Removes bullets that have left the playfield.
pub fn despawn_offscreen_bullets(
    mut commands: Commands,
    bullets: Query<(Entity, &PlanePos), With<Bullet>>,
) {
    for (entity, pos) in &bullets {
        if !geom::in_playfield(pos.curr, 2.0) {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;
    use bevy::state::app::StatesPlugin;
    use bevy::time::Fixed;
    use std::time::Duration;

    const STEP: f32 = 1.0 / 120.0;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.init_resource::<super::super::BulletAssets>();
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

    fn spawn_bullet_at(app: &mut App, pos: Vec2, faction: Faction, damage: i32) -> Entity {
        app.world_mut()
            .spawn((
                Bullet {
                    faction,
                    vel: Vec2::ZERO,
                    damage,
                },
                PlanePos::new(pos),
                Collider { radius: 0.12 },
                crate::core::Depth(0.0),
                InPlane,
                Transform::from_xyz(pos.x, pos.y, 0.0),
            ))
            .id()
    }

    fn spawn_enemy(app: &mut App, pos: Vec2, hp: i32, in_plane: bool) -> Entity {
        let mut entity = app.world_mut().spawn((
            Health { hp, max: hp },
            Hostile,
            PlanePos::new(pos),
            Collider { radius: 0.5 },
            crate::core::Depth(0.0),
            Transform::from_xyz(pos.x, pos.y, 0.0),
        ));
        if in_plane {
            entity.insert(InPlane);
        }
        entity.id()
    }

    fn player_entity(app: &mut App) -> Entity {
        let mut query = app.world_mut().query_filtered::<Entity, With<Player>>();
        query
            .single(app.world())
            .expect("the player is spawned on entering Playing")
    }

    fn spawn_missile(app: &mut App, pos: Vec2) -> Entity {
        let missile = spawn_bullet_at(app, pos, Faction::Enemy, 1);
        app.world_mut()
            .entity_mut(missile)
            .insert(Shootable);
        missile
    }

    fn kills(app: &mut App) -> Vec<EnemyKilled> {
        app.world_mut()
            .resource_mut::<Messages<EnemyKilled>>()
            .drain()
            .collect()
    }

    fn ram_at(app: &mut App, pos: Vec2, since: Option<f32>) -> Entity {
        use crate::enemies::{LeapDef, Leaper, Rams};
        let def = LeapDef { reach: 2.5, height: 3.0, secs: 0.9, cooldown: 1.6 };
        let ram = spawn_enemy(app, pos, 1, true);
        app.world_mut().entity_mut(ram).insert((
            Rams,
            Leaper { def, since, cooldown: 0.0, hit: false, wild: false },
        ));
        ram
    }

    fn hits(app: &mut App) -> usize {
        app.world_mut().resource_mut::<Messages<PlayerHit>>().drain().count()
    }

    #[test]
    fn leaping_ram_hits_player_once() {
        let mut app = test_app();
        let player = player_entity(&mut app);
        let pos = app.world().get::<PlanePos>(player).unwrap().curr;
        let ram = ram_at(&mut app, pos, Some(0.5));
        let mut total = 0;
        for _ in 0..20 {
            app.world_mut().get_mut::<PlanePos>(ram).unwrap().set(pos);
            app.world_mut().get_mut::<crate::enemies::Leaper>(ram).unwrap().since = Some(0.5);
            tick(&mut app);
            total += hits(&mut app);
        }
        assert_eq!(total, 1);
    }

    #[test]
    fn ram_spares_invulnerable_player() {
        let mut app = test_app();
        let player = player_entity(&mut app);
        app.world_mut().entity_mut(player).insert(Invulnerable { secs: 5.0 });
        let pos = app.world().get::<PlanePos>(player).unwrap().curr;
        ram_at(&mut app, pos, Some(0.5));
        tick(&mut app);
        assert_eq!(hits(&mut app), 0);
    }

    #[test]
    fn grounded_beast_does_not_ram() {
        let mut app = test_app();
        let player = player_entity(&mut app);
        let pos = app.world().get::<PlanePos>(player).unwrap().curr;
        ram_at(&mut app, pos, None);
        tick(&mut app);
        assert_eq!(hits(&mut app), 0);
    }

    #[test]
    fn player_shot_destroys_missile() {
        let mut app = test_app();
        let missile = spawn_missile(&mut app, Vec2::new(5.0, 3.0));
        let shot = spawn_bullet_at(&mut app, Vec2::new(5.3, 3.0), Faction::Player, 1);

        tick(&mut app);

        assert!(app.world().get_entity(missile).is_err(), "missile destroyed");
        assert!(app.world().get_entity(shot).is_err(), "shot consumed");
        let kills = kills(&mut app);
        assert_eq!(kills.len(), 1);
        assert_eq!(kills[0].score, MISSILE_SHOOT_DOWN_SCORE);
        assert_eq!(kills[0].drop, None);
    }

    #[test]
    fn shots_ignore_plain_enemy_bullets() {
        let mut app = test_app();
        let orb = spawn_bullet_at(&mut app, Vec2::new(5.0, 3.0), Faction::Enemy, 1);
        let shot = spawn_bullet_at(&mut app, Vec2::new(5.0, 3.0), Faction::Player, 1);

        tick(&mut app);

        assert!(app.world().get_entity(orb).is_ok());
        assert!(app.world().get_entity(shot).is_ok());
    }

    #[test]
    fn one_shot_stops_one_missile_and_spares_the_enemy_behind() {
        let mut app = test_app();
        let enemy = spawn_enemy(&mut app, Vec2::new(5.0, 3.0), 1, true);
        let first = spawn_missile(&mut app, Vec2::new(5.0, 3.0));
        let second = spawn_missile(&mut app, Vec2::new(5.1, 3.0));
        spawn_bullet_at(&mut app, Vec2::new(5.0, 3.0), Faction::Player, 1);

        tick(&mut app);

        let alive = [first, second]
            .iter()
            .filter(|missile| app.world().get_entity(**missile).is_ok())
            .count();
        assert_eq!(alive, 1);
        assert!(app.world().get_entity(enemy).is_ok());
    }

    #[test]
    fn player_bullet_damages_enemy_and_kills() {
        let mut app = test_app();
        let enemy = spawn_enemy(&mut app, Vec2::new(5.0, 0.0), 2, true);
        spawn_bullet_at(&mut app, Vec2::new(4.5, 0.0), Faction::Player, 1);
        spawn_bullet_at(&mut app, Vec2::new(4.5, 0.0), Faction::Player, 1);

        tick(&mut app);

        assert!(app.world().get_entity(enemy).is_err(), "enemy should die");
        assert_eq!(
            app.world().resource::<Messages<EnemyKilled>>().len(),
            1,
            "exactly one EnemyKilled for two bullets"
        );
    }

    #[test]
    fn two_bullets_same_tick_single_kill() {
        let mut app = test_app();
        let enemy = spawn_enemy(&mut app, Vec2::new(5.0, 0.0), 1, true);
        spawn_bullet_at(&mut app, Vec2::new(4.5, 0.0), Faction::Player, 1);
        spawn_bullet_at(&mut app, Vec2::new(4.5, 0.0), Faction::Player, 1);

        tick(&mut app);

        assert!(app.world().get_entity(enemy).is_err());
        assert_eq!(
            app.world().resource::<Messages<EnemyKilled>>().len(),
            1,
            "two bullets in one tick must not send EnemyKilled twice"
        );
    }

    #[test]
    fn bullet_out_of_plane_target_ignored() {
        let mut app = test_app();
        let enemy = spawn_enemy(&mut app, Vec2::new(5.0, 0.0), 2, false);
        spawn_bullet_at(&mut app, Vec2::new(4.5, 0.0), Faction::Player, 1);

        tick(&mut app);

        let health = app.world().entity(enemy).get::<Health>().unwrap();
        assert_eq!(health.hp, 2, "targets outside the plane take no damage");
    }

    #[test]
    fn armor_only_blocks_targets_behind_it_along_the_sweep() {
        let mut app = test_app();
        let target = spawn_enemy(&mut app, Vec2::new(7.0, 0.0), 2, true);
        app.world_mut().spawn((
            ShotBlocker,
            InPlane,
            PlanePos::new(Vec2::new(5.0, 0.0)),
            Collider { radius: 0.5 },
        ));

        for (start, direction, hp) in [(3.0, 1.0, 2), (9.0, -1.0, 1)] {
            let shot = spawn_bullet_at(&mut app, Vec2::new(start, 0.0), Faction::Player, 1);
            app.world_mut().get_mut::<Bullet>(shot).unwrap().vel = Vec2::X * direction * 6.0 / STEP;
            tick(&mut app);
            assert!(app.world().get_entity(shot).is_err());
            assert_eq!(app.world().get::<Health>(target).unwrap().hp, hp);
        }
    }

    #[test]
    fn enemy_bullet_ignored_while_invulnerable() {
        let mut app = test_app();
        let player = player_entity(&mut app);
        app.world_mut()
            .entity_mut(player)
            .insert(Invulnerable { secs: 1.0 });

        let player_pos = app.world().entity(player).get::<PlanePos>().unwrap().curr;
        spawn_bullet_at(&mut app, player_pos, Faction::Enemy, 1);

        tick(&mut app);

        assert_eq!(
            app.world().resource::<Messages<PlayerHit>>().len(),
            0,
            "an invulnerable player is not hit"
        );
    }

    #[test]
    fn offscreen_bullet_despawned() {
        let mut app = test_app();
        let bullet = spawn_bullet_at(&mut app, Vec2::new(19.0, 0.0), Faction::Player, 1);

        tick(&mut app);

        assert!(
            app.world().get_entity(bullet).is_err(),
            "bullets outside the playfield are cleaned up"
        );
    }
}

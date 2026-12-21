//! Hit detection between bullets, hostiles and the player.

use bevy::prelude::*;

use super::{Bullet, EnemyKilled, Faction, Hostile, Invulnerable, PlayerHit, Shootable, ShotBlocker};
use super::damage::{Dealt, Harm, Target};
use super::hits::{Bounced, Fate, HitMemory, OnHit, ShotHit, ShotLook, fate};
use crate::core::{Collider, InPlane, PlanePos, geom};
use crate::enemies::{LEAP_WINDUP, Leaper, Rams};
use crate::player::Player;

/// Player bullets damage in-plane hostiles and are absorbed by blockers or
/// invulnerable hostiles.
///
/// Each shot meets what lies along its sweep in order: a blocker stops (or
/// bounces) it, a hostile takes damage and the shot's [`OnHit`] decides
/// whether it stops, flies on, carries its overkill or bounces. A shot never
/// hits the same target twice, and a target dies at most once per tick:
/// several bullets landing in the same step only produce one
/// [`EnemyKilled`]. Shots without [`OnHit`] stop at their first hit.
#[allow(clippy::type_complexity)]
pub fn player_bullets_hit_hostiles(
    mut commands: Commands,
    mut bullets: Query<
        (
            Entity,
            &mut Bullet,
            &mut PlanePos,
            &mut Collider,
            Option<&mut Transform>,
            Option<&mut OnHit>,
            Option<&mut HitMemory>,
            Option<&ShotLook>,
        ),
        (Without<Hostile>, Without<ShotBlocker>),
    >,
    mut harm: Harm,
    lit: Query<(), (With<super::status::Lit>, With<Hostile>)>,
    mut hits: MessageWriter<ShotHit>,
    mut bounced: MessageWriter<Bounced>,
) {
    let targets = harm.targets();
    for (entity, mut bullet, mut pos, mut collider, mut transform, mut on_hit, mut memory, look) in &mut bullets {
        if bullet.faction != Faction::Player {
            continue;
        }
        let (from, to, radius) = (pos.prev, pos.curr, collider.radius);
        let remembered = |target: Entity| memory.as_ref().is_some_and(|memory| memory.0.contains(&target));

        // Everything along the sweep, nearest first; `None` is the blocker.
        let block = harm.first_block(from, to, radius);
        let mut contacts: Vec<(f32, Option<&Target>, Vec2)> = targets
            .iter()
            .filter(|target| !remembered(target.entity))
            .filter_map(|target| {
                geom::swept_contact(from, to, radius, target.pos, target.radius)
                    .map(|t| (t, Some(target), target.pos))
            })
            .collect();
        if let Some((t, centre)) = block {
            contacts.push((t, None, centre));
        }
        contacts.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut effects = on_hit.as_deref().copied().unwrap_or_default();
        let mut damage = bullet.damage;
        let dir = bullet.vel.normalize_or_zero();
        for (t, target, centre) in contacts {
            let at = from + (to - from) * t;
            let fate = match target {
                None if effects.bounces > 0 => {
                    effects.bounces -= 1;
                    Fate::Reflect
                }
                None => Fate::Despawn,
                Some(target) => {
                    // FIREFLIES hit marked enemies harder.
                    let bonus = if lit.contains(target.entity) { effects.lit_bonus } else { 0 };
                    let dealt = harm.deal(target.entity, damage + bonus);
                    if dealt == Dealt::Ignored {
                        // Already killed by an earlier bullet in this same tick.
                        continue;
                    }
                    if let Some(memory) = memory.as_mut() {
                        memory.0.push(target.entity);
                    }
                    hits.write(ShotHit {
                        pos: at,
                        dir,
                        target: target.entity,
                        style: look.map(|look| look.0),
                        dealt,
                        damage,
                        on_hit: effects,
                        radius,
                    });
                    let carried = effects.carry && matches!(dealt, Dealt::Killed { overkill } if overkill > 0);
                    let fate = fate(&mut effects, dealt, &mut damage);
                    if carried && fate == Fate::Continue {
                        // A slug that punches through comes out smaller.
                        collider.radius *= super::fleet::SLUG_CARRY_SCALE;
                        if let Some(transform) = transform.as_mut() {
                            transform.scale *= super::fleet::SLUG_CARRY_SCALE;
                        }
                    }
                    fate
                }
            };
            match fate {
                Fate::Continue => continue,
                Fate::Despawn => commands.entity(entity).despawn(),
                Fate::Reflect => {
                    let normal = (at - centre).normalize_or(-dir);
                    let vel = bullet.vel;
                    bullet.vel = vel - 2.0 * vel.dot(normal) * normal;
                    // Just off the surface, so the next sweep starts clear of it.
                    pos.curr = at + normal * 1e-3;
                    if let Some(look) = look {
                        bounced.write(Bounced { pos: at, normal, style: look.0 });
                    }
                }
            }
            break;
        }
        bullet.damage = damage;
        if let Some(on_hit) = on_hit.as_mut() {
            **on_hit = effects;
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
    use crate::combat::Health;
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

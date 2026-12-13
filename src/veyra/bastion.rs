//! Only the luminous organ mounted on the inhabited shell is vulnerable.
//! Crossing a launch threshold creates it once. Killing it cannot cause it
//! to respawn on the next frame, even when the house remains on screen.
use super::{DefenderModels, scenery};
use crate::{
    boss::sandworm::BossPart,
    combat::{
        BulletAssets, Health, Hostile, ScoreValue,
        patterns::{Pattern, emit},
        spawn_bullet,
    },
    core::{Collider, Depth, InPlane, PlanePos},
    level::{biome::Biome, data::LevelData, timeline::LevelClock},
    player::Player,
};
use bevy::prelude::*;

#[derive(Component)]
pub(super) struct Core {
    house: usize,
    port: i32,
    expires: f32,
    round: u32,
    pub(super) next_shot: f32,
}

fn arm(c: &mut Commands, bank: Option<&DefenderModels>, house: usize, port: i32, t: f32, d: f32) {
    let Some(p) = scenery::socket(house, port, t, d) else {
        return;
    };
    let flagship = house == 1;
    let hp = if flagship {
        16
    } else if t < 45. {
        4
    } else if t < 105. {
        7
    } else {
        10
    };
    let radius = if flagship { 0.9 } else { 0.68 };
    let core = c
        .spawn((
            Core {
                house,
                port,
                expires: t + if flagship { 5.4 } else { 3.65 },
                round: 0,
                next_shot: t + if flagship {
                    1.34 + 0.32 * port as f32
                } else {
                    1.06
                },
            },
            BossPart,
            Hostile,
            InPlane,
            Health { hp, max: hp },
            ScoreValue(if flagship { 850 } else { 325 }),
            PlanePos::new(p),
            Depth(0.),
            Collider { radius },
            Transform::from_translation(p.extend(0.)),
            Visibility::Inherited,
        ))
        .id();
    if let Some(bank) = bank {
        bank.attach(c, core, "house_heart", radius);
    }
}

pub(super) fn defend(
    mut c: Commands,
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    camera: Res<crate::render::CameraRig>,
    bank: Option<Res<DefenderModels>>,
    mut nodes: Query<(Entity, &mut Core, &mut PlanePos), Without<Player>>,
    players: Query<&PlanePos, With<Player>>,
    ammo: Res<BulletAssets>,
) {
    if level.biome != Biome::Suburbs {
        return;
    }
    let t = clock.t;
    let d = camera.base_distance;
    let crossed = |at: f32| clock.prev_t < at && at <= t;
    if crossed(19.3) {
        arm(&mut c, bank.as_deref(), 0, 0, t, d);
    }
    if crossed(207.8) {
        for port in -1..=1 {
            arm(&mut c, bank.as_deref(), 1, port, t, d);
        }
    }
    if (46.3..231.).contains(&t) {
        for i in 2..9 {
            if !scenery::front_active(i, t) {
                continue;
            }
            let was = scenery::front_age(i, clock.prev_t);
            let now = scenery::front_age(i, t);
            if was < 1.3 && now >= 1.3 && now - was < 0.1 {
                arm(&mut c, bank.as_deref(), i, 0, t, d);
            }
        }
    }
    for (e, mut core, mut pos) in &mut nodes {
        let Some(p) = scenery::socket(core.house, core.port, t, d) else {
            c.entity(e).despawn();
            continue;
        };
        // The outermost port of the flagship enters from beyond the right edge.
        if t >= core.expires || p.x < -15.9 || p.y > 8.5 {
            c.entity(e).despawn();
            continue;
        }
        pos.set(p);
        if t < core.next_shot || p.x > 15.9 {
            continue;
        }
        let Ok(player) = players.single() else {
            continue;
        };
        // Don't fire unavoidable point-blank shots from a crossing socket.
        if p.distance(player.curr) < 3.2 {
            continue;
        }
        let flagship = core.house == 1;
        let pattern =
            if flagship && core.port == 0 || core.house.is_multiple_of(3) && core.round == 1 {
                Pattern::Spiral {
                    arms: 12,
                    step_deg: 14.,
                    speed: 6.4,
                }
            } else {
                Pattern::Aimed {
                    count: if t < 105. || flagship { 3 } else { 5 },
                    spread_deg: if t < 105. || flagship { 36. } else { 63. },
                    speed: if t < 105. { 8.3 } else { 9.6 },
                }
            };
        for mut shot in emit(&pattern, p, player.curr, core.round) {
            shot.radius = shot.kind.radius();
            spawn_bullet(&mut c, &shot, &ammo);
        }
        core.round += 1;
        core.next_shot = t + if flagship {
            1.48
        } else if t < 105. {
            1.42
        } else {
            1.15
        };
    }
}

//! Balance bench: how much damage each weapon deals in five fixed scenes.
//!
//! The real game runs headless with the ship parked at `(-12, 0)`, the
//! trigger held and nothing but the scene's targets in the plane. Targets
//! stand still; a killed one comes back at its place after 1.0 s. Damage
//! counts up to a target's health: overkill scores nothing.

use std::collections::HashMap;

use bevy::prelude::*;
use leafwing_input_manager::prelude::ActionState;

use super::weapons::WeaponLevel;
use super::{Bullet, Damaged, EnemyKilled, Faction, Hostile, Invulnerable, testkit};
use crate::core::PlanePos;
use crate::enemies::Displaced;
use crate::fleet::Ship;
use crate::input::Action;
use crate::player::Player;

/// Where the ship sits.
const SHIP: Vec2 = Vec2::new(-12.0, 0.0);
/// Seconds before a killed target returns.
const RESPAWN: f32 = 1.0;

/// The five scenes every weapon is measured in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scenario {
    /// One huge target 12 u ahead.
    Duel,
    /// Twelve small, weak targets in a clump 10–14 u ahead.
    Swarm,
    /// One huge target 24 u ahead.
    Far,
    /// Six targets above and below, out of the straight line.
    Flank,
    /// Ten weak targets spread over the screen.
    Scatter,
}

impl Scenario {
    pub(crate) const ALL: [Scenario; 5] = [Self::Duel, Self::Swarm, Self::Far, Self::Flank, Self::Scatter];

    fn name(self) -> &'static str {
        match self {
            Self::Duel => "DUEL",
            Self::Swarm => "SWARM",
            Self::Far => "FAR",
            Self::Flank => "FLANK",
            Self::Scatter => "SCATTER",
        }
    }

    /// Each target as (offset from the ship, hp, radius).
    fn targets(self) -> Vec<(Vec2, i32, f32)> {
        match self {
            Self::Duel => vec![(Vec2::new(12.0, 0.0), 100_000, 1.2)],
            Self::Far => vec![(Vec2::new(24.0, 0.0), 100_000, 1.2)],
            // Four columns, three rows, the middle row on the ship's line.
            Self::Swarm => (0..12)
                .map(|i| {
                    let (col, row) = ((i % 4) as f32, (i / 4) as f32);
                    (Vec2::new(10.0 + col * 4.0 / 3.0, (row - 1.0) * 1.2), 3, 0.4)
                })
                .collect(),
            Self::Flank => [8.0, 9.0, 10.0]
                .into_iter()
                .flat_map(|x| [6.5, -6.5].map(|y| (Vec2::new(x, y), 3, 0.5)))
                .collect(),
            Self::Scatter => [
                (6.5, 3.1),
                (8.0, -2.2),
                (9.5, 0.6),
                (11.0, -3.8),
                (12.0, 2.4),
                (13.5, -0.9),
                (14.5, 3.7),
                (15.5, -2.9),
                (17.0, 1.2),
                (18.0, -1.6),
            ]
            .map(|(x, y)| (Vec2::new(x, y), 2, 0.4))
            .to_vec(),
        }
    }
}

/// A ship and the weapon it carries.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Loadout {
    pub ship: Ship,
    pub level: u8,
    /// Index into [`WeaponLevel::loadouts`].
    pub pair: usize,
}

/// What one run achieved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Score {
    pub damage: i32,
    pub kills: u32,
}

/// Fires `loadout` at `scenario` for `secs` and adds up the damage and kills
/// on the scene's targets.
pub(crate) fn measure(loadout: Loadout, scenario: Scenario, secs: f32) -> Score {
    let mut app = testkit::app();
    app.insert_resource(loadout.ship);
    let mut weapon = WeaponLevel::new(loadout.level);
    assert!(weapon.select(loadout.pair), "no pair {} at level {}", loadout.pair, loadout.level);
    app.insert_resource(weapon);

    let spots = scenario.targets();
    let mut live: HashMap<Entity, usize> = HashMap::new();
    // Health left on each live target: damage past it is overkill and
    // does not count.
    let mut left: HashMap<Entity, i32> = HashMap::new();
    let mut down: Vec<(usize, f32)> = Vec::new();
    for (index, &(offset, hp, radius)) in spots.iter().enumerate() {
        let target = testkit::hostile(&mut app, SHIP + offset, hp, radius);
        live.insert(target, index);
        left.insert(target, hp);
    }

    let mut score = Score::default();
    let ticks = (secs / testkit::STEP).round() as u32;
    for tick in 0..ticks {
        let now = tick as f32 * testkit::STEP;
        hold_the_line(&mut app, &live, &spots);
        down.retain(|&(index, at)| {
            if now - at < RESPAWN {
                return true;
            }
            let (offset, hp, radius) = spots[index];
            let target = testkit::hostile(&mut app, SHIP + offset, hp, radius);
            live.insert(target, index);
            left.insert(target, hp);
            false
        });
        testkit::step(&mut app, 1);

        let world = app.world_mut();
        for hit in world.resource_mut::<Messages<Damaged>>().drain() {
            if live.contains_key(&hit.entity)
                && let Some(hp) = left.get_mut(&hit.entity)
            {
                let dealt = hit.amount.min(*hp);
                *hp -= dealt;
                score.damage += dealt;
            }
        }
        for kill in world.resource_mut::<Messages<EnemyKilled>>().drain().collect::<Vec<_>>() {
            if let Some(index) = live.remove(&kill.entity) {
                score.kills += 1;
                down.push((index, now));
            }
        }
    }
    score
}

/// Parks the ship with the trigger held and clears out everything that is
/// not part of the scene: the level's own enemies and their bullets.
fn hold_the_line(app: &mut App, live: &HashMap<Entity, usize>, spots: &[(Vec2, i32, f32)]) {
    let world = app.world_mut();
    // A pulled target rides its pull on top of its spot, as an enemy rides
    // it on top of its path.
    let mut pulled = world.query::<(Entity, &mut PlanePos, &Displaced)>();
    for (entity, mut pos, displaced) in pulled.iter_mut(world) {
        if let Some(&index) = live.get(&entity) {
            pos.prev = pos.curr;
            pos.curr = SHIP + spots[index].0 + displaced.offset;
        }
    }
    let mut players = world.query_filtered::<(Entity, &mut PlanePos, &mut ActionState<Action>), With<Player>>();
    if let Ok((player, mut pos, mut actions)) = players.single_mut(world) {
        pos.curr = SHIP;
        pos.prev = SHIP;
        actions.press(&Action::Fire);
        world.entity_mut(player).insert(Invulnerable { secs: 999.0 });
    }
    let mut strays: Vec<Entity> = world
        .query_filtered::<Entity, With<Hostile>>()
        .iter(world)
        .filter(|entity| !live.contains_key(entity))
        .collect();
    strays.extend(
        world
            .query::<(Entity, &Bullet)>()
            .iter(world)
            .filter(|(_, bullet)| bullet.faction == Faction::Enemy)
            .map(|(entity, _)| entity),
    );
    for entity in strays {
        world.despawn(entity);
    }
}

/// Damage (and kills) per scenario: the ten LV 6 pairs on Phoenix, then each
/// ship's LV 1 primary.
pub(crate) fn table(secs: f32) -> String {
    let mut rows: Vec<(String, Loadout)> = WeaponLevel::new(6)
        .loadouts()
        .into_iter()
        .enumerate()
        .map(|(pair, name)| (format!("LV6 {name}"), Loadout { ship: Ship::Phoenix, level: 6, pair }))
        .collect();
    rows.extend(
        Ship::ALL.map(|ship| (format!("LV1 {}", ship.name()), Loadout { ship, level: 1, pair: 0 })),
    );
    let mut out = format!("{:<34}", format!("{secs} s"));
    for scenario in Scenario::ALL {
        out += &format!("{:>14}", scenario.name());
    }
    out.push('\n');
    for (name, loadout) in rows {
        out += &format!("{name:<34}");
        for scenario in Scenario::ALL {
            let score = measure(loadout, scenario, secs);
            out += &format!("{:>14}", format!("{} ({})", score.damage, score.kills));
        }
        out.push('\n');
    }
    out
}

#[test]
fn bench_counts_damage_from_the_primary() {
    let s = measure(Loadout { ship: Ship::Phoenix, level: 1, pair: 0 }, Scenario::Duel, 1.0);
    assert!(s.damage > 0);
    assert_eq!(s.kills, 0);
}

#[test]
#[ignore]
fn print_bench_table() {
    println!("{}", table(6.0));
}

/// Phoenix LV 6 over every pair and scene, measured once per test run.
fn pair_scores() -> &'static Vec<([u8; 2], [i32; 5])> {
    static SCORES: std::sync::OnceLock<Vec<([u8; 2], [i32; 5])>> = std::sync::OnceLock::new();
    SCORES.get_or_init(|| {
        let level = WeaponLevel::new(6);
        (0..level.pair_count())
            .map(|pair| {
                let mut weapon = level;
                weapon.select(pair);
                let ids = weapon.module_ids().map(|id| id.map_or(0, |id| id.id()));
                let loadout = Loadout { ship: Ship::Phoenix, level: 6, pair };
                (ids, Scenario::ALL.map(|scenario| measure(loadout, scenario, 6.0).damage))
            })
            .collect()
    })
}

/// A module's score in each scene: the mean over the four pairs it is in.
fn module_scores() -> Vec<(super::modules::ModuleId, [f32; 5])> {
    super::modules::ModuleId::ALL
        .into_iter()
        .map(|module| {
            let mine: Vec<_> = pair_scores().iter().filter(|(ids, _)| ids.contains(&module.id())).collect();
            assert_eq!(mine.len(), 4, "{module:?}");
            let mut score = [0.0; 5];
            for (_, damage) in &mine {
                for (sum, d) in score.iter_mut().zip(damage) {
                    *sum += *d as f32 / mine.len() as f32;
                }
            }
            (module, score)
        })
        .collect()
}

fn niche(module: super::modules::ModuleId) -> Scenario {
    use super::modules::ModuleId;
    match module {
        ModuleId::Ricochet => Scenario::Flank,
        ModuleId::Arc => Scenario::Swarm,
        ModuleId::Bloom => Scenario::Far,
        ModuleId::Singularity => Scenario::Scatter,
        ModuleId::Aurora => Scenario::Duel,
    }
}

fn print_modules(scores: &[(super::modules::ModuleId, [f32; 5])]) {
    for (module, score) in scores {
        println!("{:<12} {:?}", module.name(), score.map(|s| s.round() as i32));
    }
}

#[test]
#[ignore]
fn modules_each_win_their_niche() {
    let scores = module_scores();
    print_modules(&scores);
    for (module, _) in &scores {
        let scene = Scenario::ALL.iter().position(|s| *s == niche(*module)).unwrap();
        let mut ranked: Vec<_> = scores.iter().map(|(m, s)| (*m, s[scene])).collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let place = ranked.iter().position(|(m, _)| m == module).unwrap();
        assert!(ranked[place].1 > 0.0, "{module:?} deals nothing in {:?}", niche(*module));
        assert!(place < 2, "{module:?} is #{} in {:?}: {ranked:?}", place + 1, niche(*module));
    }
}

#[test]
#[ignore]
fn no_module_wins_everywhere() {
    let scores = module_scores();
    print_modules(&scores);
    for (module, _) in &scores {
        let wins = (0..5)
            .filter(|&scene| scores.iter().all(|(m, s)| m == module || s[scene] < scores.iter().find(|(x, _)| x == module).unwrap().1[scene]))
            .count();
        assert!(wins <= 2, "{module:?} is best in {wins} scenes");
    }
}

#[test]
#[ignore]
fn pairs_stay_within_band_in_duel() {
    let mut duel: Vec<i32> = pair_scores().iter().map(|(_, d)| d[0]).collect();
    duel.sort_unstable();
    let median = (duel[4] + duel[5]) as f32 / 2.0;
    for (ids, damage) in pair_scores() {
        let ratio = damage[0] as f32 / median;
        assert!((0.6..=1.5).contains(&ratio), "pair {ids:?} DUEL {} is {ratio:.2} × median {median}", damage[0]);
    }
}

#[test]
#[ignore]
fn ships_stay_within_band_at_level_one() {
    let duel: Vec<(Ship, i32)> = Ship::ALL
        .map(|ship| (ship, measure(Loadout { ship, level: 1, pair: 0 }, Scenario::Duel, 6.0).damage))
        .to_vec();
    println!("{duel:?}");
    let mut sorted: Vec<i32> = duel.iter().map(|(_, d)| *d).collect();
    sorted.sort_unstable();
    let median = sorted[sorted.len() / 2] as f32;
    for (ship, damage) in duel {
        let ratio = damage as f32 / median;
        assert!((0.75..=1.33).contains(&ratio), "{ship:?} DUEL {damage} is {ratio:.2} × median {median}");
    }
}

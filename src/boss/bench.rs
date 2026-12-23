//! How hard each boss is: the game's own pilot fights all ten, headless.
//!
//! Three pilots fly: a quick one that acts a tenth of a second late, a slow
//! one that acts three tenths late, and one that never dodges. They steer ten
//! times a second, never run out of lives, and their weapon stays at one
//! level, so the bosses are compared on equal terms. What counts is how many
//! ships a fight costs and how long it takes.

use bevy::ecs::schedule::SingleThreadedExecutor;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use leafwing_input_manager::prelude::ActionState;
use serde_json::{Value, json};

use super::Boss;
use crate::ai::pilot::{Command, Intent, choose};
use crate::combat::testkit;
use crate::combat::weapons::WeaponLevel;
use crate::input::{Action, TriggerState};
use crate::level::{LEVELS, LevelPlugin, campaign::start_level, terrain::{TERRAIN_CRASH_RADIUS, TerrainProfile}, timeline::{LevelClock, restart_from_section}};
use crate::mechanics::lives::Lives;
use crate::player::Player;
use crate::playtest::snapshot;
use crate::state::AppState;

/// Fixed ticks between two looks at the field.
const LOOK_TICKS: u32 = 12;
/// A fight that takes longer than this is given up.
const PATIENCE: f32 = 300.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Pilot {
    /// Dodges what it saw this many looks ago.
    Dodges(usize),
    /// Steers for the boss's line and shoots, whatever comes.
    Charges,
}

const QUICK: Pilot = Pilot::Dodges(1);
const SLOW: Pilot = Pilot::Dodges(3);

#[derive(Debug, Clone, Copy, Default)]
struct Fight {
    secs: f32,
    losses: f32,
    won: f32,
    /// Ships lost to bullets, bodies, the ground and anything else.
    causes: [f32; 4],
}

const GROUND: usize = 2;

/// Ships a fight costs across the three pilots. Flying into the ground is the
/// pilots' own fault, and does not count.
fn toll(fights: [Fight; 3]) -> f32 {
    fights.iter().map(|fight| (fight.losses - fight.causes[GROUND]) / 3.0).sum()
}

/// The playtest snapshot, with the bosses' own dangers put where the pilot
/// looks for such things. A player sees all of them on the screen.
fn look(world: &mut World) -> Value {
    let mut seen = snapshot(world);
    let (echoes, gaps) = crate::veyra::dangers(world);
    let (beam, landing) = super::herd_leader::dangers(world);
    seen["recording"] = json!(echoes.is_empty());
    let bodies = echoes.into_iter().chain(landing);
    if let Some(enemies) = seen["enemies"].as_array_mut() {
        enemies.extend(bodies.enumerate().map(|(i, (at, radius))| {
            json!({"id": format!("danger {i}"), "kind": "danger", "xy": at.to_array(), "radius": radius, "in_plane": true})
        }));
    }
    if let Some(lasers) = seen["lasers"].as_array_mut() {
        lasers.extend(beam.into_iter().map(|(from, to, phase, half_width, fires_in)| {
            json!({"from": from.to_array(), "to": to.to_array(), "phase": format!("{phase:?}"),
                "half_width": half_width, "fires_in_s": fires_in})
        }));
    }
    if !gaps.is_empty() {
        // The banks stand still on the screen.
        seen["scroll_speed"] = json!(0.0);
        for band in seen["terrain"].as_array_mut().into_iter().flatten() {
            let x = band[0].as_f64().unwrap_or(0.0) as f32;
            for [left, right, bottom, top] in &gaps {
                if (*left..=*right).contains(&x) {
                    let floor = (band[1].as_f64().unwrap_or(-9.0) as f32).max(*bottom);
                    let roof = band[2].as_f64().map_or(*top, |roof| top.min(roof as f32));
                    *band = json!([x, floor, roof]);
                }
            }
        }
    }
    seen
}

/// Steers for the boss's line and shoots, whatever comes.
fn simple(seen: &Value, plan: &Intent) -> Command {
    let [x, y] = plan.waypoint.unwrap_or_default();
    let at = |i: usize| seen["ship"]["xy"][i].as_f64().unwrap_or(0.0) as f32;
    let heat = seen["heat"].as_f64().unwrap_or(0.0) as f32;
    let fire = heat < plan.heat_limit && seen["overheated"] != json!(true);
    // Not into the ground.
    let floor = seen["terrain"][8][1].as_f64().unwrap_or(-9.0) as f32;
    let to = Vec2::new(x - at(0), y.max(floor + 1.5) - at(1));
    Command { x: (to.x / 3.0).clamp(-1.0, 1.0), y: (to.y / 2.0).clamp(-1.0, 1.0), fire, parry: false }
}

/// One fight against the boss at the end of `level`.
fn fight(level: &str, weapon: u8, intent: &Intent, pilot: Pilot) -> Fight {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin, LevelPlugin));
    // Sixty games run side by side; each keeps to its own thread.
    app.edit_schedule(FixedUpdate, |schedule| {
        schedule.set_executor(SingleThreadedExecutor::new());
    });
    app.update();
    app.update();
    let boss_section = {
        let world = app.world_mut();
        start_level(world, level);
        world.resource::<crate::level::data::LevelData>().sections.len() - 1
    };
    restart_from_section(app.world_mut(), boss_section);
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
    app.world_mut().run_schedule(StateTransition);
    testkit::step(&mut app, 4);
    let mut seen = std::collections::VecDeque::new();
    let mut command = Command::default();
    let mut fight = Fight::default();
    let mut lives = 100;
    let ticks = (PATIENCE / testkit::STEP) as u32;
    for tick in 0..ticks {
        let world = app.world_mut();
        world.insert_resource(WeaponLevel::new(weapon));
        if tick % LOOK_TICKS == 0 {
            seen.push_back(look(world));
            let behind = if let Pilot::Dodges(looks) = pilot { looks } else { 1 };
            if seen.len() > behind + 1 {
                // Line up with the boss, also while it cannot be hit.
                let aim = seen[1]["enemies"].as_array().into_iter().flatten().find(|e| e["kind"] == "boss" && !e["hp"].is_null());
                let mut y = aim.and_then(|e| e["xy"][1].as_f64()).unwrap_or(0.0) as f32;
                if level == "abyss" && seen[1]["recording"] == json!(true) {
                    // Draw a path the echo can keep while the boss dives the other way.
                    y = 3.6;
                }
                let plan = Intent { waypoint: Some([-10.0 + 5.0 * intent.x, y.clamp(-8.0, 8.0)]), ..intent.clone() };
                command = match pilot {
                    Pilot::Dodges(_) => choose(&seen[1], Some(&seen[0]), &plan),
                    Pilot::Charges => simple(&seen[1], &plan),
                };
                seen.pop_front();
            }
        }
        let mut triggers = world.resource_mut::<TriggerState>();
        triggers.fire_held = command.fire;
        triggers.parry_tapped = command.parry && tick % LOOK_TICKS == 0;
        let mut players = world.query_filtered::<&mut ActionState<Action>, With<Player>>();
        for mut actions in players.iter_mut(world) {
            actions.set_axis_pair(&Action::Move, Vec2::new(command.x, command.y));
        }
        world.resource_mut::<Lives>().0 = 100;
        let cause = blame(world);
        testkit::step(&mut app, 1);
        let world = app.world_mut();
        lives = world.resource::<Lives>().0.min(lives);
        if lives < 100 {
            fight.losses += 1.0;
            fight.causes[cause] += 1.0;
            lives = 100;
        }
        fight.secs = tick as f32 * testkit::STEP;
        let mut bosses = world.query_filtered::<&crate::combat::Health, With<Boss>>();
        if bosses.iter(world).all(|health| health.hp <= 0) {
            fight.won = 1.0;
            break;
        }
    }
    fight
}

/// What is about to hit the ship, if anything does this tick.
fn blame(world: &mut World) -> usize {
    use crate::combat::{Bullet, Faction, Hostile};
    use crate::core::{Collider, InPlane, PlanePos};
    let mut ships = world.query_filtered::<(&PlanePos, &Collider), With<Player>>();
    let Some((at, r)) = ships.iter(world).next().map(|(pos, c)| (pos.curr, c.radius)) else {
        return 3;
    };
    let mut bullets = world.query::<(&Bullet, &PlanePos, &Collider)>();
    if bullets.iter(world).any(|(b, pos, c)| b.faction == Faction::Enemy && pos.curr.distance(at) < r + c.radius + 0.25) {
        return 0;
    }
    let mut bodies = world.query_filtered::<(&PlanePos, &Collider), (With<Hostile>, With<InPlane>)>();
    if bodies.iter(world).any(|(pos, c)| pos.curr.distance(at) < r + c.radius + 0.35) {
        return 1;
    }
    let level_x = world.resource::<LevelClock>().distance + at.x;
    if world.resource::<TerrainProfile>().collides(level_x, at.y, TERRAIN_CRASH_RADIUS + 0.15) { GROUND } else { 3 }
}

/// The mean of eight fights per boss, from careful to bold and near to far.
fn all(weapon: u8, pilot: Pilot) -> Vec<(&'static str, Fight)> {
    let pick = std::env::var("BOSSES").unwrap_or_default();
    let levels: Vec<_> = LEVELS.iter().map(|&(id, _)| id).filter(|id| pick.is_empty() || pick.contains(id)).collect();
    let jobs: Vec<_> = levels
        .iter()
        .flat_map(|&id| [-0.8, -0.25, 0.25, 0.8].into_iter().flat_map(move |x| [0.35, 0.65].map(|risk| (id, x, risk))))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1)) {
            scope.spawn(|| {
                while let Some(&(id, x, risk)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let one = fight(id, weapon, &Intent { x, risk, pickups: false, hunt: 0.0, ..default() }, pilot);
                    done.lock().unwrap().push((id, one));
                }
            });
        }
    });
    let done = done.into_inner().unwrap();
    levels
        .into_iter()
        .map(|id| {
            let mut sum = Fight::default();
            for (_, one) in done.iter().filter(|(other, _)| *other == id) {
                sum.secs += one.secs / 8.0;
                sum.losses += one.losses / 8.0;
                sum.won += one.won / 8.0;
                for (sum, one) in sum.causes.iter_mut().zip(one.causes) {
                    *sum += one / 8.0;
                }
            }
            (id, sum)
        })
        .collect()
}

/// The toll and the three fights behind it, boss by boss.
fn table(weapon: u8) -> Vec<(&'static str, f32, [Fight; 3])> {
    let [quick, slow, charge] = [QUICK, SLOW, Pilot::Charges].map(|pilot| all(weapon, pilot));
    println!("the toll; ships lost and seconds with a quick, a slow and a charging pilot; what hit the slow one");
    let rows = quick.into_iter().zip(slow).zip(charge);
    rows.map(|((quick, slow), charge)| {
        let fights = [quick.1, slow.1, charge.1];
        let cells = fights.map(|f| format!("{:>5.1} {:>4.0} s {:>3.0} %", f.losses, f.secs, f.won * 100.0));
        println!("{:<8} | {:>5.1} | {} | {:.1?}", quick.0, toll(fights), cells.join(" | "), slow.1.causes);
        (quick.0, toll(fights), fights)
    })
    .collect()
}

/// `BOSSES=ocean,moon WEAPON=5 cargo test --release print_boss_table -- --ignored --nocapture`
#[test]
#[ignore = "a table to tune the bosses by"]
fn print_boss_table() {
    table(std::env::var("WEAPON").ok().and_then(|w| w.parse().ok()).unwrap_or(3));
}

#[test]
#[ignore = "balance bench, half a minute in release"]
fn every_boss_is_harder_than_the_one_before() {
    let table = table(3);
    for pair in table.windows(2) {
        let [(before, easier, _), (after, harder, _)] = pair else { unreachable!() };
        assert!(harder > easier, "{after} costs {harder:.1} ships, {before} {easier:.1}");
    }
    for (level, _, fights) in &table {
        for fight in fights {
            assert_eq!(fight.won, 1.0, "{level} can be beaten: {fight:?}");
        }
    }
    let (_, first, fights) = table[0];
    let (_, last, _) = table[table.len() - 1];
    assert!(first * 4.0 < last, "from {first:.1} to {last:.1}");
    assert!(fights[0].secs < 100.0, "a quick pilot beats the first boss in {:.0} s", fights[0].secs);
}

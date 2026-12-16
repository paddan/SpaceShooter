//! Shared step controller for in-game AI and the optional MCP connection.
use crate::{
    boss::{Boss, BossHealth, sandworm::BossPart},
    combat::{
        Bullet, Faction, Health, Hostile, Invulnerable,
        weapons::{WeaponHeat, WeaponLevel, WeaponSurplus},
    },
    core::{Collider, FIXED_HZ, InPlane, PlanePos},
    enemies::Enemy,
    input::{Action, TriggerState},
    level::{
        terrain::TerrainProfile,
        timeline::{CurrentLevel, CurrentSection, LevelClock},
    },
    mechanics::{
        graze::GrazeMeter,
        lives::{Lives, RespawnState, continue_game},
        perks::{PERK_DRIFT_FACTOR, PERK_PICKUP_RADIUS, PerkChosen, PerkPickup, Perks},
        powerups::{Powerup, PowerupCollected},
        score::Score,
    },
    player::Player,
    state::AppState,
};
use bevy::prelude::*;
use leafwing_input_manager::prelude::ActionState;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{Mutex, mpsc};

#[derive(Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Request {
    Status,
    Start,
    Continue,
    Menu,
    Resume,
    Step {
        x: f32,
        y: f32,
        fire: bool,
        focus: bool,
        parry: bool,
        ms: u32,
    },
}

#[derive(Resource)]
pub struct Session {
    incoming: Mutex<mpsc::Receiver<Request>>,
    outgoing: mpsc::Sender<Value>,
    active: Option<Request>,
    ticks: u32,
    collected: Vec<String>,
}

#[cfg(all(unix, feature = "mcp"))]
pub fn connect(app: &mut App) {
    use crate::mechanics::score::HighScorePath;
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::net::UnixStream,
    };
    let Some(path) = std::env::var_os("SPACESHOOTER_MCP_SOCKET") else {
        return;
    };
    let path = std::path::PathBuf::from(path);
    let stream = UnixStream::connect(&path).expect("connect to MCP launcher");
    let (send, incoming) = mpsc::channel();
    let (outgoing, recv) = mpsc::channel::<Value>();
    std::thread::spawn(move || {
        let mut out = &stream;
        for line in BufReader::new(&stream).lines() {
            let Ok(line) = line else { break };
            let Ok(req) = serde_json::from_str(&line) else {
                break;
            };
            if send.send(req).is_err() {
                break;
            }
            let Ok(reply) = recv.recv() else { break };
            if writeln!(out, "{reply}").is_err() {
                break;
            }
        }
    });
    app.world_mut()
        .remove_resource::<crate::input::PollMouseHardware>();
    app.insert_resource(HighScorePath(path.with_file_name("score.ron")));
    app.insert_resource(Session::new(incoming, outgoing));
}

impl Session {
    #[cfg_attr(not(any(test, all(unix, feature = "mcp"))), allow(dead_code))]
    pub(crate) fn new(incoming: mpsc::Receiver<Request>, outgoing: mpsc::Sender<Value>) -> Self {
        Self {
            incoming: Mutex::new(incoming),
            outgoing,
            active: None,
            ticks: 0,
            collected: Vec::new(),
        }
    }
}

pub(crate) fn register(app: &mut App) {
    app.add_systems(
        PreUpdate,
        receive
            .after(crate::state::update_pause)
            .run_if(resource_exists::<Session>),
    )
    .add_systems(
        FixedPreUpdate,
        drive
            .run_if(resource_exists::<Session>)
            .run_if(in_state(AppState::Playing)),
    )
    .add_systems(FixedLast, record_pickups.run_if(resource_exists::<Session>))
    .add_systems(Last, finish.run_if(resource_exists::<Session>));
}

// Record actual collections, including multiple fixed ticks per request.
// A disappearing badge might instead have scrolled away or lost a gate choice.
fn record_pickups(
    mut session: ResMut<Session>,
    mut items: MessageReader<PowerupCollected>,
    mut perks: MessageReader<PerkChosen>,
) {
    session
        .collected
        .extend(items.read().map(|p| format!("{:?}", p.0)));
    session
        .collected
        .extend(perks.read().map(|p| p.0.name().to_owned()));
}

fn receive(world: &mut World) {
    let state = *world.resource::<State<AppState>>().get();
    let mut session = world.resource_mut::<Session>();
    if state == AppState::Loading || session.active.is_some() {
        return;
    }
    let req = match session.incoming.get_mut().unwrap().try_recv() {
        Ok(req) => req,
        Err(mpsc::TryRecvError::Empty) => return,
        Err(_) => {
            world.write_message(AppExit::Success);
            return;
        }
    };
    let ready = crate::ui::temp::end_screen_ready(world);
    match (&req, state) {
        (Request::Status, _) => {}
        (Request::Start, AppState::Menu) | (Request::Resume, AppState::Paused) => world
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing),
        (Request::Continue, AppState::GameOver) if ready => continue_game(world),
        (Request::Menu, AppState::GameOver | AppState::Victory) if ready => world
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Menu),
        (Request::Step { x, y, ms, .. }, AppState::Playing)
            if (1..=5000).contains(ms) && x.abs() <= 1. && y.abs() <= 1. =>
        {
            world.resource_mut::<Time<Virtual>>().unpause()
        }
        _ => {
            let error = format!("Cannot use {req:?} in {state:?}. Check status and end_ready.");
            let _ = world
                .resource::<Session>()
                .outgoing
                .send(json!({"error":error}));
            return;
        }
    }
    let mut session = world.resource_mut::<Session>();
    if !matches!(req, Request::Status) {
        session.collected.clear();
    }
    session.active = Some(req);
    session.ticks = 0;
}

// Apply the controls on every fixed tick, including after a respawn.
fn drive(
    mut session: ResMut<Session>,
    mut players: Query<&mut ActionState<Action>, With<Player>>,
    mut triggers: ResMut<TriggerState>,
) {
    let Some(Request::Step {
        x,
        y,
        fire,
        focus,
        parry,
        ms,
    }) = session.active
    else {
        return;
    };
    let held = session.ticks < ticks_for(ms);
    triggers.fire_held = held && fire;
    triggers.fire_tapped = false;
    triggers.parry_tapped = parry && session.ticks == 0;
    for mut actions in &mut players {
        actions.set_axis_pair(
            &Action::Move,
            if held { Vec2::new(x, y) } else { Vec2::ZERO },
        );
        for (action, down) in [(Action::Fire, fire), (Action::Focus, focus)] {
            if held && down {
                actions.press(&action)
            } else {
                actions.release(&action)
            }
        }
    }
    session.ticks += 1;
}

fn ticks_for(ms: u32) -> u32 {
    (ms * FIXED_HZ as u32).div_ceil(1000)
}

pub(crate) fn finish(world: &mut World) {
    let state = *world.resource::<State<AppState>>().get();
    let session = world.resource::<Session>();
    if state == AppState::Playing {
        if let Some(Request::Step { ms, .. }) = session.active
            && session.ticks < ticks_for(ms)
        {
            return;
        }
        world.resource_mut::<Time<Virtual>>().pause();
    } else if state != AppState::Paused {
        // The pause owns the clock until it is left (`state::thaw_time`).
        world.resource_mut::<Time<Virtual>>().unpause();
    }
    if world.resource::<Session>().active.is_none()
        || !matches!(
            *world.resource::<NextState<AppState>>(),
            NextState::Unchanged
        )
    {
        return;
    }
    let reply = snapshot(world);
    let mut session = world.resource_mut::<Session>();
    session.active = None;
    let _ = session.outgoing.send(reply);
}

pub(crate) fn snapshot(world: &mut World) -> Value {
    let mut ship = None;
    let mut enemies = vec![];
    let mut bullets = vec![];
    let mut shots = 0;
    let mut origin = Vec2::ZERO;
    for (id, pos, collider, player, enemy, bullet, hp, inv, boss, part, hostile, in_plane) in world
        .query::<(
            Entity,
            &PlanePos,
            Option<&Collider>,
            Has<Player>,
            Option<&Enemy>,
            Option<&Bullet>,
            Option<&Health>,
            Option<&Invulnerable>,
            Has<Boss>,
            Has<BossPart>,
            Has<Hostile>,
            Has<InPlane>,
        )>()
        .iter(world)
    {
        let xy = pos.curr.to_array();
        let r = collider.map(|c| c.radius);
        if player {
            origin = pos.curr;
            ship = Some(json!({"xy":xy,"radius":r,"immune_s":inv.map_or(0.,|i|i.secs)}));
        } else if let Some(b) = bullet {
            if b.faction == Faction::Player {
                shots += 1;
                continue;
            }
            bullets.push((pos.curr, json!({"xy":xy,"v":b.vel.to_array(),"radius":r})));
        } else if enemy.is_some() || boss || part || hostile {
            let kind = enemy.map_or(if boss || part { "boss" } else { "hostile" }, |e| {
                e.def_id.as_str()
            });
            enemies.push((
                pos.curr,
                json!({
                    "id":id.to_bits().to_string(), "kind":kind, "xy":xy,
                    "hp":hp.map(|h|h.hp), "radius":r, "in_plane":in_plane
                }),
            ));
        }
    }
    let lasers = lasers(world);
    let nearest = |mut items: Vec<(Vec2, Value)>| {
        items.sort_by(|a, b| {
            a.0.distance_squared(origin)
                .total_cmp(&b.0.distance_squared(origin))
        });
        items
            .into_iter()
            .take(32)
            .map(|(_, v)| v)
            .collect::<Vec<_>>()
    };
    let speed = world.resource::<LevelClock>().speed;
    let reach = world.resource::<Perks>().pickup_radius();
    let mut pickups = Vec::new();
    for (id, pos, item) in world.query::<(Entity, &PlanePos, &Powerup)>().iter(world) {
        pickups.push(
            json!({"id":id.to_bits().to_string(),"kind":format!("{:?}",item.0),
          "xy":pos.curr.to_array(),"drift":-speed,"reach":reach}),
        );
    }
    for (id, pos, badge) in world
        .query::<(Entity, &PlanePos, &PerkPickup)>()
        .iter(world)
    {
        pickups.push(
            json!({"id":id.to_bits().to_string(),"kind":badge.perk.name(),"gate":badge.gate,
          "xy":pos.curr.to_array(),"drift":-speed*PERK_DRIFT_FACTOR,"reach":PERK_PICKUP_RADIUS}),
        );
    }
    let weapon = world.resource::<WeaponLevel>();
    let surplus = world.resource::<WeaponSurplus>();
    let perks = world.resource::<Perks>();
    let clock = world.resource::<LevelClock>();
    let terrain = world.resource::<TerrainProfile>();
    let bounds: Vec<_> = (-8..=20)
        .map(|dx| {
            let x = origin.x + dx as f32 * 0.5;
            let level_x = clock.distance + x;
            // The band collision uses, so the maze tunnel and its islands show.
            match terrain.band(level_x) {
                (floor, roof, Some((bottom, top))) => json!([x, floor, roof, bottom, top]),
                (floor, roof, None) => json!([x, floor, roof]),
            }
        })
        .collect();
    let heat = world.resource::<WeaponHeat>();
    let score = world.resource::<Score>();
    // Where the run stands on the leaderboard: the score to beat and the rank
    // the current score would take.
    let board = world.get_resource::<crate::mechanics::leaderboard::Leaderboard>().map(|board| {
        let rank = board.entries.partition_point(|e| e.score >= score.points) + 1;
        json!({"best":board.entries.first().map(|e| e.score),"rank_now":rank,"runs":board.entries.len()})
    });
    json!({
        "pickups":pickups, "collected":world.get_resource::<Session>().map_or(&[][..], |s| &s.collected),
        "difficulty":world.get_resource::<crate::mechanics::difficulty::Difficulty>().copied().unwrap_or_default().name(),
        "weapon_level":weapon.clamped_level(), "loadout":weapon.loadout_name(),
        "loadouts":weapon.loadouts(), "perks_owned":perks.owned.iter().map(|p|p.name()).collect::<Vec<_>>(),
        "surplus":surplus.stacks, "overdrive_s":surplus.overdrive,
        "perk":perks.active().map(|p|p.name()),"shield":perks.shield_up,
        "state":format!("{:?}",world.resource::<State<AppState>>().get()),
        "end_ready":matches!(world.resource::<State<AppState>>().get(), AppState::GameOver | AppState::Victory) && crate::ui::temp::end_screen_ready(world),
        "level":world.resource::<CurrentLevel>().id,"section":world.resource::<CurrentSection>().0,
        "scroll_speed":clock.speed,"time_s":clock.t,"score":score.points,"multiplier":score.multiplier,
        "lives":world.resource::<Lives>().0,"respawn_s":world.resource::<RespawnState>().remaining,
        "ship":ship,"heat":heat.value,"overheated":heat.overheated,"graze":world.resource::<GrazeMeter>().value,
        "player_shots":shots,"enemy_count":enemies.len(),"bullet_count":bullets.len(),
        "enemies":nearest(enemies),"bullets":nearest(bullets),"lasers":lasers,"terrain":bounds,
        "boss_hp_fraction":world.get_resource::<BossHealth>().map(|h|h.frac),
        "leaderboard":board
    })
}

/// Sight lines and beams: where they start, where they point, how wide they
/// burn and, for poachers, how long until they fire.
fn lasers(world: &mut World) -> Vec<Value> {
    use crate::hunters::{BEAM_HALF_WIDTH, Poacher, PoacherLaser, SIGHT_LENGTH, muzzle};
    use crate::render::laser::{Laser, LaserAim};
    let entry = |aim: &LaserAim, origin: Vec2, fires_in: Option<f32>| {
        let from = origin + aim.from;
        json!({"from":from.to_array(),"to":(from + aim.dir * aim.length).to_array(),
            "phase":format!("{:?}", aim.phase),"half_width":aim.half_width,"fires_in_s":fires_in})
    };
    let mut out = vec![];
    for (laser, parent) in world.query::<(&Laser, &ChildOf)>().iter(world) {
        let (Some(aim), Some(pos)) = (laser.aim, world.get::<PlanePos>(parent.parent())) else {
            continue;
        };
        let fires_in = world.get::<Poacher>(parent.parent()).and_then(Poacher::fires_in);
        out.push(entry(&aim, pos.curr, fires_in));
    }
    // Poachers drawn without a laser (no render assets) still aim.
    for (poacher, pos, collider) in world
        .query_filtered::<(&Poacher, &PlanePos, &Collider), Without<PoacherLaser>>()
        .iter(world)
    {
        if let Some((target, phase)) = poacher.sight() {
            let from = muzzle(pos.curr, collider);
            let aim = LaserAim {
                from: from - pos.curr,
                dir: (target - from).normalize_or(Vec2::NEG_X),
                phase,
                half_width: BEAM_HALF_WIDTH,
                length: SIGHT_LENGTH,
            };
            out.push(entry(&aim, pos.curr, poacher.fires_in()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};

    #[test]
    fn a_poacher_sight_shows_up_with_its_phase_and_timing() {
        use crate::hunters::{Poacher, SnipeDef, SnipeState};
        let mut world = World::new();
        let def = SnipeDef { hide: 2., aim: 1., beam: 0.45, sink: 1.4 };
        world.spawn((
            Poacher { def, state: SnipeState::Aiming { since: 0.8, target: Vec2::new(-10., 2.) } },
            PlanePos::new(Vec2::new(8., -6.)),
            Collider { radius: 0.5 },
        ));
        world.spawn((
            Poacher { def, state: SnipeState::Hidden { left: 1. } },
            PlanePos::new(Vec2::new(4., -6.)),
            Collider { radius: 0.5 },
        ));
        let lasers = lasers(&mut world);
        assert_eq!(lasers.len(), 1, "a hidden poacher has no sight");
        assert_eq!(lasers[0]["phase"], "Locked");
        assert!((lasers[0]["fires_in_s"].as_f64().unwrap() - 0.2).abs() < 1e-4);
        let to = &lasers[0]["to"];
        assert!(to[0].as_f64().unwrap() < -10., "the line reaches past the target: {to}");
    }
    use std::time::Duration;

    #[test]
    fn bounded_steps_freeze_and_release_input() {
        let (send, incoming) = mpsc::channel();
        let (outgoing, recv) = mpsc::channel();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                10,
            )))
            .init_resource::<TerrainProfile>()
            .init_resource::<CurrentLevel>()
            .init_resource::<CurrentSection>()
            .init_resource::<LevelClock>();
        app.insert_resource(Session::new(incoming, outgoing));
        app.add_systems(OnEnter(AppState::Playing), |mut commands: Commands| {
            commands.spawn((
                Powerup(crate::mechanics::powerups::PowerupKind::Weapon),
                PlanePos::new(Vec2::new(-8.4, 0.)),
            ));
        });
        let mut call = |req| {
            send.send(req).unwrap();
            for _ in 0..50 {
                app.update();
                if let Ok(result) = recv.try_recv() {
                    return result;
                }
            }
            panic!("missing response");
        };
        let step = |ms, x, fire| Request::Step {
            ms,
            x,
            y: 0.,
            fire,
            focus: false,
            parry: false,
        };
        assert!(call(step(50, 1., true))["error"].is_string());
        let start = call(Request::Start);
        assert_eq!(start["state"], "Playing");
        assert_eq!(start["pickups"][0]["kind"], "Weapon");
        for bad in [
            step(0, 0., false),
            step(5001, 0., false),
            step(1, 1.1, false),
        ] {
            assert!(call(bad)["error"].is_string());
        }
        let moved = call(step(100, 1., true));
        assert!((moved["ship"]["xy"][0].as_f64().unwrap() + 8.9).abs() < 0.001);
        assert!(moved["player_shots"].as_u64().unwrap() > 0);
        assert_eq!(moved["collected"], json!(["Weapon"]));
        assert_eq!(moved["weapon_level"], 2);
        assert_eq!(moved["pickups"], json!([]));
        assert_eq!(call(Request::Status), moved);
        let idle = call(step(100, 0., false));
        assert_eq!(idle["collected"], json!([]));
        assert_eq!(moved["ship"], idle["ship"]);
        assert!(idle["heat"].as_f64().unwrap() < moved["heat"].as_f64().unwrap());
    }

    #[test]
    fn a_session_leaves_the_pause_frozen() {
        // Keep the sender alive: a closed channel ends the session.
        let (_send, incoming) = mpsc::channel();
        let (outgoing, _recv) = mpsc::channel();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin))
            .init_resource::<TerrainProfile>()
            .init_resource::<CurrentLevel>()
            .init_resource::<CurrentSection>()
            .init_resource::<LevelClock>();
        app.insert_resource(Session::new(incoming, outgoing));
        app.update();
        app.update();
        for state in [AppState::Playing, AppState::Paused] {
            app.world_mut().resource_mut::<NextState<AppState>>().set(state);
            app.update();
        }
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Paused);
        for _ in 0..3 {
            app.update();
            assert!(app.world().resource::<Time<Virtual>>().is_paused());
        }
    }
}

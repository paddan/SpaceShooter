//! The enemy commander at run time: the title-screen choice, the background
//! requests to the model, the orders handed to `enemy_ai` and the HUD line.
//! It mirrors the AI pilot's `Flight` (see `ai.rs`) but lives from the start
//! of a run until the title screen, through pause, game over and level changes.
use super::ai::{Editor, GOLD, Job, LIMIT, PILOT_TICKS, PLAN_GAP, RETRY_GAP, label};
use crate::{
    ai::{
        Memory, Profile, Profiles,
        commander::command,
        conditions::resolve,
        orders::Orders,
    },
    core::PlanePos,
    enemies::{Enemy, SwarmMember},
    enemy_ai::{EnemyOrders, Group, Leash, fire::VolleyClock, steer::group_of},
    flock::{FlockLeader, FlockMember},
    mechanics::{score::HighScorePath, wingmen::Wingman},
    state::AppState,
};
use bevy::prelude::*;
use serde_json::{Value, json};
use std::{collections::HashMap, path::Path, time::Instant};

/// The title-screen choice: which saved profile commands the enemies, if any.
#[derive(Resource, Default)]
pub(crate) struct EnemyAiChoice {
    pub profiles: Vec<Profile>,
    pub selected: Option<String>,
    /// Where `selected` sits: 0 is OFF, `n` is `profiles[n - 1]`. Cycling goes
    /// by this index, so profiles that share a name cannot trap the key.
    at: usize,
    /// An MCP session drives the window: the row stays OFF.
    pub blocked: bool,
}

impl EnemyAiChoice {
    /// Steps through OFF and every profile, wrapping around.
    pub(crate) fn moved(&mut self, step: i32) {
        if self.blocked {
            return;
        }
        let to = (self.at as i32 + step).rem_euclid(self.profiles.len() as i32 + 1) as usize;
        self.at = to;
        self.selected = to.checked_sub(1).map(|i| self.profiles[i].name.clone());
    }

    /// Reads the saved profiles again; a file that cannot be read offers only
    /// OFF, and a chosen name that is gone falls back to OFF.
    fn reload(&mut self, file: &Path, mcp: bool) {
        self.profiles = Profiles::load(file).map(|p| p.entries).unwrap_or_default();
        self.blocked = mcp;
        self.at = self
            .selected
            .as_ref()
            .and_then(|name| self.profiles.iter().position(|p| &p.name == name))
            .map_or(0, |i| i + 1);
        if self.at == 0 {
            self.selected = None;
        }
    }
}

/// Text of the title-screen row.
#[derive(Component)]
pub(super) struct EnemyAiName;

pub(super) fn row_text(choice: &EnemyAiChoice) -> String {
    let name = choice.selected.as_deref().unwrap_or("OFF");
    if choice.selected.is_none() && choice.profiles.is_empty() {
        format!("Enemy AI   <  {name}  >   (create a profile under AI pilot)")
    } else {
        format!("Enemy AI   <  {name}  >")
    }
}

#[derive(Component)]
pub(super) struct CommanderLabel;

#[derive(Resource)]
pub(crate) struct Commander {
    profile: Profile,
    /// What the model last asked for, and the same with the rules that hold
    /// right now applied (which is what the enemies get).
    orders: Orders,
    active: Orders,
    fired: Vec<usize>,
    latest: Option<Value>,
    ticks: u32,
    job: Option<Job<Orders>>,
    asked: Option<Instant>,
    failure: Option<String>,
    answers: u32,
    memory: Memory,
}

impl Commander {
    pub(crate) fn new(profile: Profile) -> Self {
        Self {
            profile,
            orders: Orders::default(),
            active: Orders::default(),
            fired: Vec::new(),
            latest: None,
            ticks: 0,
            job: None,
            asked: None,
            failure: None,
            answers: 0,
            memory: Memory::default(),
        }
    }

    /// Name shown on the leaderboard.
    pub(crate) fn name(&self) -> &str {
        &self.profile.name
    }
}

fn group_name(group: Group) -> String {
    match group {
        Group::Flock(id) => format!("flock {id}"),
        Group::Swarm(id) => format!("wave {id}"),
        Group::Solo(entity) => format!("solo {}", entity.to_bits()),
    }
}

/// The pilot's snapshot plus, per enemy, whether the commander controls it
/// (`ai`), the group it moves with and its leash `offset`, and the wingmen.
pub(crate) fn commander_snapshot(world: &mut World) -> Value {
    let mut snapshot = crate::playtest::snapshot(world);
    let known: HashMap<String, (String, Option<Vec2>)> = world
        .query_filtered::<
            (Entity, Option<&FlockMember>, Option<&FlockLeader>, Option<&SwarmMember>, Option<&Leash>),
            With<Enemy>,
        >()
        .iter(world)
        .map(|(entity, flock, leader, swarm, leash)| {
            (
                entity.to_bits().to_string(),
                (group_name(group_of(entity, flock, leader, swarm)), leash.map(|l| l.offset)),
            )
        })
        .collect();
    if let Some(list) = snapshot["enemies"].as_array_mut() {
        for enemy in list {
            let found = enemy["id"].as_str().and_then(|id| known.get(id));
            enemy["ai"] = json!(found.is_some_and(|(_, leash)| leash.is_some()));
            if let Some((group, leash)) = found {
                enemy["group"] = json!(group);
                if let Some(offset) = leash {
                    enemy["offset"] = json!(offset.to_array());
                }
            }
        }
    }
    snapshot["wingmen"] = json!(
        world
            .query_filtered::<&PlanePos, With<Wingman>>()
            .iter(world)
            .map(|p| p.curr.to_array())
            .collect::<Vec<_>>()
    );
    snapshot
}

/// On the title screen: read the profiles again and end any earlier commander.
pub(super) fn reopen_menu(
    mut commands: Commands,
    mut choice: ResMut<EnemyAiChoice>,
    path: Res<HighScorePath>,
    session: Option<Res<crate::playtest::Session>>,
    labels: Query<Entity, With<CommanderLabel>>,
    leashed: Query<Entity, With<Leash>>,
) {
    choice.reload(&path.0.with_file_name("ai-profiles.json"), session.is_some());
    commands.remove_resource::<Commander>();
    commands.remove_resource::<EnemyOrders>();
    // The enemy systems only run while playing, so they cannot clean up here.
    commands.remove_resource::<VolleyClock>();
    for entity in &leashed {
        commands.entity(entity).remove::<Leash>();
    }
    for label in &labels {
        commands.entity(label).despawn();
    }
}

/// Reads the profiles again when the AI pilot editor closes, so a profile
/// created, edited or renamed there is what the row offers.
fn reload_after_editor(
    mut was_open: Local<bool>,
    editor: Res<Editor>,
    mut choice: ResMut<EnemyAiChoice>,
    path: Res<HighScorePath>,
    session: Option<Res<crate::playtest::Session>>,
) {
    if *was_open && !editor.open {
        choice.reload(&path.0.with_file_name("ai-profiles.json"), session.is_some());
    }
    *was_open = editor.open;
}

fn begin(mut commands: Commands, choice: Res<EnemyAiChoice>, path: Res<HighScorePath>) {
    let Some(name) = choice.selected.as_ref().filter(|_| !choice.blocked) else {
        return;
    };
    // The saved file decides: the profile may have been edited or removed
    // since the row was last drawn.
    let Some(profile) = Profiles::load(&path.0.with_file_name("ai-profiles.json"))
        .ok()
        .and_then(|saved| saved.entries.into_iter().find(|p| &p.name == name))
    else {
        return;
    };
    commands.insert_resource(Commander::new(profile));
    commands.insert_resource(EnemyOrders::default());
    commands.spawn((
        CommanderLabel,
        GlobalZIndex(60),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::VMin(2.),
            right: Val::VMin(3.),
            max_width: percent(94),
            padding: UiRect::all(Val::VMin(1.)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.9)),
        label("ENEMY AI starting...", 1.75, GOLD),
    ));
}

fn show_row(choice: Res<EnemyAiChoice>, mut rows: Query<&mut Text, With<EnemyAiName>>) {
    let wanted = row_text(&choice);
    for mut text in &mut rows {
        if text.0 != wanted {
            text.0 = wanted.clone();
        }
    }
}

/// Every few fixed ticks: apply the rules to the latest orders and hand the
/// result to the enemies.
fn orders_tick(world: &mut World) {
    let replan = {
        let mut c = world.resource_mut::<Commander>();
        c.ticks = c.ticks.wrapping_add(1);
        (c.ticks - 1).is_multiple_of(PILOT_TICKS)
    };
    if !replan {
        return;
    }
    let snapshot = commander_snapshot(world);
    let mut c = world.resource_mut::<Commander>();
    let (active, fired) = resolve(&c.orders, &snapshot);
    c.active = active.clone();
    c.fired = fired;
    c.latest = Some(snapshot);
    world.insert_resource(EnemyOrders(active));
}

/// Asks the model for new orders in the background and shows the status.
fn command_enemies(
    mut commands: Commands,
    mut commander: ResMut<Commander>,
    state: Res<State<AppState>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut labels: Query<&mut Text, With<CommanderLabel>>,
) {
    let c = &mut *commander;
    if let Some(result) = c.job.as_mut().and_then(Job::poll) {
        c.job = None;
        match result {
            Ok(orders) => {
                if let Some(now) = &c.latest {
                    c.memory.record(&orders, now);
                }
                c.orders = orders;
                c.answers += 1;
                c.failure = None;
            }
            Err(error) => {
                c.failure = Some(error);
                c.orders = Orders::default();
                c.active = Orders::default();
                c.fired.clear();
                commands.insert_resource(EnemyOrders::default());
            }
        }
    }
    let gap = if c.failure.is_some() && !keys.just_pressed(KeyCode::KeyR) { RETRY_GAP } else { PLAN_GAP };
    if *state.get() == AppState::Playing
        && c.job.is_none()
        && c.asked.is_none_or(|t| t.elapsed() >= gap)
        && let Some(snapshot) = &c.latest
    {
        let mut snapshot = snapshot.clone();
        snapshot["orders"] = json!(c.orders);
        snapshot["rules_firing"] = json!(c.fired);
        snapshot["history"] = c.memory.history(&snapshot);
        let profile = c.profile.clone();
        c.job = Some(Job::spawn(move || command(&profile, snapshot, LIMIT)));
        c.asked = Some(Instant::now());
    }
    let status = if let Some(error) = &c.failure {
        format!("{error}   R retry")
    } else {
        let a = &c.active;
        let order = serde_json::to_value(a.default).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
        format!(
            "{order} agg {:.1}{}{}{}{}",
            a.aggression,
            if a.lead > 0. { format!(" lead {:.1}", a.lead) } else { String::new() },
            if a.volley { " volley" } else { "" },
            match (c.orders.rules.len(), c.fired.as_slice()) {
                (0, _) => String::new(),
                (n, []) => format!(" {n} rules"),
                (n, fired) => format!(
                    " {n} rules, firing {}",
                    fired.iter().map(|r| (r + 1).to_string()).collect::<Vec<_>>().join(",")
                ),
            },
            if c.job.is_some() { " ..." } else { "" },
        )
    };
    let wanted = format!("ENEMY AI  {}   /   {} orders   /   {status}", c.profile.name, c.answers);
    for mut label in &mut labels {
        label.set_if_neq(Text::new(wanted.clone()));
    }
}

pub(super) fn register(app: &mut App) {
    app.init_resource::<EnemyAiChoice>()
        .add_systems(Update, reload_after_editor)
        .add_systems(
            OnTransition { exited: AppState::Menu, entered: AppState::Playing },
            begin,
        )
        .add_systems(Update, show_row.run_if(in_state(AppState::Menu)))
        .add_systems(
            FixedPreUpdate,
            orders_tick.run_if(resource_exists::<Commander>).run_if(in_state(AppState::Playing)),
        )
        .add_systems(Last, command_enemies.run_if(resource_exists::<Commander>));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ai::{Provider, orders::Order},
        enemy_ai::Leash,
        level::LevelPlugin,
        mechanics::score::HighScorePath,
        state::AppState,
        ui::{ai::Flight, menu::MenuChoice},
    };
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy, ui_widgets::Activate};
    use serde_json::json;
    use std::{path::{Path, PathBuf}, time::{Duration, Instant}};

    const NOWHERE: &str = "http://127.0.0.1:9";

    fn profile(name: &str, base: &str) -> Profile {
        let mut p = Provider::Compatible.preset();
        p.name = name.into();
        p.model = "fixture".into();
        p.endpoint = format!("{base}/v1");
        p
    }

    fn save(dir: &Path, profiles: &[Profile]) {
        let file = dir.join("ai-profiles.json");
        let _ = std::fs::remove_file(&file);
        let mut saved = Profiles::default();
        for (i, p) in profiles.iter().enumerate() {
            saved.save(&file, i, p.clone()).unwrap();
        }
    }

    /// A game whose profiles live in a private temp directory.
    fn game(tag: &str, profiles: &[Profile]) -> (App, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ss-enemy-ai-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        save(&dir, profiles);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin, LevelPlugin))
            .insert_resource(HighScorePath(dir.join("score.ron")))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(10)));
        app.update();
        app.update();
        (app, dir)
    }

    fn press_row(app: &mut App) {
        let world = app.world_mut();
        let row = world
            .query::<(Entity, &MenuChoice)>()
            .iter(world)
            .find(|(_, c)| **c == MenuChoice::EnemyAi)
            .unwrap()
            .0;
        world.trigger(Activate { entity: row });
        app.update();
        app.update();
    }

    fn row_text(app: &mut App) -> String {
        let world = app.world_mut();
        world.query_filtered::<&Text, With<EnemyAiName>>().single(world).unwrap().0.clone()
    }

    fn go(app: &mut App, state: AppState) {
        app.world_mut().resource_mut::<NextState<AppState>>().set(state);
        app.update();
        app.update();
    }

    fn hud(app: &mut App) -> Option<String> {
        let world = app.world_mut();
        world.query_filtered::<&Text, With<CommanderLabel>>().iter(world).next().map(|t| t.0.clone())
    }

    fn reply(plan: &str) -> serde_json::Value {
        json!({"choices":[{"message":{"content":plan}}]})
    }

    fn until(app: &mut App, what: &str, mut done: impl FnMut(&mut App) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done(app) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(2));
            app.update();
        }
    }

    #[test]
    fn the_row_cycles_off_and_saved_profiles() {
        let (mut app, dir) = game("cycle", &[profile("A", NOWHERE), profile("B", NOWHERE)]);
        assert_eq!(row_text(&mut app), "Enemy AI   <  OFF  >");
        for (name, text) in [("A", "Enemy AI   <  A  >"), ("B", "Enemy AI   <  B  >")] {
            press_row(&mut app);
            assert_eq!(app.world().resource::<EnemyAiChoice>().selected.as_deref(), Some(name));
            assert_eq!(row_text(&mut app), text);
        }
        press_row(&mut app);
        assert_eq!(app.world().resource::<EnemyAiChoice>().selected, None);
        assert_eq!(row_text(&mut app), "Enemy AI   <  OFF  >");

        // With no profile there is nothing to choose, and the row says why.
        save(&dir, &[]);
        go(&mut app, AppState::Playing);
        go(&mut app, AppState::Menu);
        press_row(&mut app);
        assert_eq!(app.world().resource::<EnemyAiChoice>().selected, None);
        assert_eq!(row_text(&mut app), "Enemy AI   <  OFF  >   (create a profile under AI pilot)");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn profiles_with_the_same_name_do_not_trap_the_key() {
        let mut choice = EnemyAiChoice {
            profiles: vec![profile("A", NOWHERE), profile("A", "http://127.0.0.1:10")],
            ..default()
        };
        let mut seen = vec![];
        for _ in 0..3 {
            choice.moved(1);
            seen.push((choice.selected.clone(), choice.at));
        }
        assert_eq!(
            seen,
            [(Some("A".to_string()), 1), (Some("A".to_string()), 2), (None, 0)],
            "OFF -> first -> second -> OFF"
        );
        choice.moved(-1);
        assert_eq!(choice.at, 2);
    }

    #[test]
    fn a_profile_made_in_the_editor_is_offered_when_it_closes() {
        let (mut app, dir) = game("editor-new", &[]);
        press_row(&mut app);
        assert_eq!(row_text(&mut app), "Enemy AI   <  OFF  >   (create a profile under AI pilot)");
        app.world_mut()
            .resource_mut::<Editor>()
            .open_for_test(dir.join("ai-profiles.json"), profile("Fresh", NOWHERE));
        app.update();
        // Saved while the editor is open, as its Save button does.
        save(&dir, &[profile("Fresh", NOWHERE)]);
        app.world_mut().resource_mut::<Editor>().open = false;
        app.update();
        app.update();
        assert_eq!(app.world().resource::<EnemyAiChoice>().profiles.len(), 1);
        press_row(&mut app);
        assert_eq!(app.world().resource::<EnemyAiChoice>().selected.as_deref(), Some("Fresh"));
        assert_eq!(row_text(&mut app), "Enemy AI   <  Fresh  >");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_edited_endpoint_is_used_when_play_starts() {
        let (base, task) = crate::ai::tests::server(reply(r#"{"do":"press"}"#), Duration::ZERO);
        let (mut app, dir) = game("editor-edit", &[profile("Test", NOWHERE)]);
        press_row(&mut app);
        save(&dir, &[profile("Test", &base)]);
        go(&mut app, AppState::Playing);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !task.is_finished() {
            assert!(Instant::now() < deadline, "the request should go to the edited endpoint");
            std::thread::sleep(Duration::from_millis(2));
            app.update();
        }
        task.join().unwrap();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_mcp_session_keeps_the_row_off() {
        let dir = std::env::temp_dir().join(format!("ss-enemy-ai-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        save(&dir, &[profile("A", NOWHERE)]);
        let mut choice = EnemyAiChoice::default();
        choice.reload(&dir.join("ai-profiles.json"), true);
        assert_eq!(choice.profiles.len(), 1);
        choice.moved(1);
        assert_eq!(choice.selected, None);
        assert_eq!(row_text_of(&choice), "Enemy AI   <  OFF  >");
        std::fs::remove_dir_all(dir).ok();
    }

    fn row_text_of(choice: &EnemyAiChoice) -> String {
        super::row_text(choice)
    }

    #[test]
    fn a_missing_profile_falls_back_to_off() {
        let (mut app, dir) = game("missing", &[profile("A", NOWHERE), profile("B", NOWHERE)]);
        press_row(&mut app);
        press_row(&mut app);
        assert_eq!(app.world().resource::<EnemyAiChoice>().selected.as_deref(), Some("B"));
        save(&dir, &[profile("A", NOWHERE)]);
        go(&mut app, AppState::Playing);
        go(&mut app, AppState::Menu);
        assert_eq!(app.world().resource::<EnemyAiChoice>().selected, None);
        assert!(!app.world().contains_resource::<Commander>());
        assert_eq!(row_text(&mut app), "Enemy AI   <  OFF  >");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn commander_orders_enemies_and_falls_back_on_failure() {
        let (base, task) = crate::ai::tests::server(reply(r#"{"do":"press","aggression":1}"#), Duration::ZERO);
        let (mut app, dir) = game("orders", &[profile("Test", &base)]);
        press_row(&mut app);
        go(&mut app, AppState::Playing);
        until(&mut app, "the first orders", |app| {
            app.world().get_resource::<EnemyOrders>().is_some_and(|o| o.0.default == Order::Press)
        });
        task.join().unwrap();
        app.update();
        assert_eq!(app.world().resource::<EnemyOrders>().0.aggression, 1.0);
        assert_eq!(app.world().resource::<Commander>().name(), "Test");
        let text = hud(&mut app).unwrap();
        assert!(text.starts_with("ENEMY AI  Test   /   1 orders"), "{text}");
        assert!(text.contains("press agg 1.0"), "{text}");

        let (bad, task) = crate::ai::tests::server(json!({"error":"private text"}), Duration::ZERO);
        {
            let mut commander = app.world_mut().resource_mut::<Commander>();
            commander.profile.endpoint = format!("{bad}/v1");
            commander.asked = None;
        }
        until(&mut app, "the failure", |app| app.world().resource::<Commander>().failure.is_some());
        task.join().unwrap();
        app.update();
        app.update();
        assert_eq!(app.world().resource::<EnemyOrders>().0.default, Order::Follow);
        let text = hud(&mut app).unwrap();
        assert!(text.contains("R retry"), "{text}");
        assert!(!text.contains("private text"), "{text}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_commander_lives_until_the_title_screen() {
        let (mut app, dir) = game("lifetime", &[profile("Test", NOWHERE)]);
        press_row(&mut app);
        go(&mut app, AppState::Playing);
        app.world_mut().spawn(Leash::default());
        let alive = |app: &App| {
            app.world().contains_resource::<Commander>() && app.world().contains_resource::<EnemyOrders>()
        };
        assert!(alive(&app));
        assert!(hud(&mut app).is_some());
        go(&mut app, AppState::Paused);
        assert!(alive(&app));
        go(&mut app, AppState::Playing);
        go(&mut app, AppState::GameOver);
        assert!(alive(&app));
        go(&mut app, AppState::Playing);
        assert!(alive(&app));
        crate::level::campaign::start_level(app.world_mut(), "savanna");
        app.update();
        app.update();
        assert!(alive(&app));
        assert!(hud(&mut app).is_some());
        assert_eq!(app.world_mut().query::<&Leash>().iter(app.world()).count(), 1);

        go(&mut app, AppState::Menu);
        app.update();
        assert!(!app.world().contains_resource::<Commander>());
        assert!(!app.world().contains_resource::<EnemyOrders>());
        assert_eq!(app.world_mut().query::<&Leash>().iter(app.world()).count(), 0);
        assert!(hud(&mut app).is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn pilot_and_commander_run_side_by_side() {
        let (pilot_base, pilot_task) =
            crate::ai::tests::server(reply(r#"{"x":0,"y":0,"hunt":0,"fire":false}"#), Duration::ZERO);
        let (boss_base, boss_task) = crate::ai::tests::server(reply(r#"{"do":"hold"}"#), Duration::ZERO);
        let (mut app, dir) = game("both", &[profile("Boss", &boss_base)]);
        press_row(&mut app);
        Flight::launch(&mut app.world_mut().commands(), profile("Pilot", &pilot_base));
        go(&mut app, AppState::Playing);
        let finished = |a: &App| a.world().contains_resource::<Flight>() && a.world().contains_resource::<Commander>();
        assert!(finished(&app));
        let deadline = Instant::now() + Duration::from_secs(5);
        while !(pilot_task.is_finished() && boss_task.is_finished()) {
            assert!(Instant::now() < deadline, "both requests should go out");
            std::thread::sleep(Duration::from_millis(2));
            app.update();
        }
        let (_, pilot_body) = pilot_task.join().unwrap();
        let (_, boss_body) = boss_task.join().unwrap();
        assert!(pilot_body.to_string().contains("intent"));
        assert!(boss_body.to_string().contains("wingmen"));
        assert!(finished(&app));
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Escape);
        app.update();
        app.update();
        app.update();
        assert!(!app.world().contains_resource::<Flight>());
        assert!(!app.world().contains_resource::<Commander>());
        assert!(!app.world().contains_resource::<EnemyOrders>());
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Menu);
        std::fs::remove_dir_all(dir).ok();
    }
}

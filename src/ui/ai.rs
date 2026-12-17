//! AI profile editor and real-time flight: a local pilot flies, the model sets tactics.
use crate::{
    ai::{
        Intent, Memory, Profile, Profiles, Provider, decide, list_models,
        pilot::{Command, choose},
    },
    combat::weapons::WeaponLevel,
    input::{Action as InputAction, TriggerState},
    mechanics::perks::Perks,
    player::Player,
    state::AppState,
};
use bevy::{
    input_focus::{
        InputFocus,
        tab_navigation::{TabGroup, TabIndex, TabNavigationPlugin},
    },
    picking::hover::Hovered,
    prelude::*,
    text::{EditableText, TextCursorStyle, TextEdit},
    ui_widgets::{Activate, Button, TextInput},
};
use leafwing_input_manager::prelude::ActionState;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};

pub(super) const GOLD: Color = Color::srgb(0.98, 0.75, 0.39);
const LIGHT: Color = Color::srgb(0.96, 0.94, 0.87);
const MUTED: Color = Color::srgb(0.69, 0.77, 0.86);
const INK: Color = Color::srgb(0.06, 0.075, 0.12);
pub(super) const LIMIT: Duration = Duration::from_secs(30);

const PAGE: usize = 6;

pub(super) struct Job<T = Intent> {
    pub(super) started: Instant,
    answer: Mutex<mpsc::Receiver<Result<T, String>>>,
}

impl Job {
    fn start(profile: Profile, state: Value) -> Self {
        Self::spawn(move || decide(&profile, state, LIMIT))
    }
}

impl<T: Send + 'static> Job<T> {
    pub(super) fn spawn(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
        Self {
            started: Instant::now(),
            answer: Mutex::new(rx),
        }
    }
    pub(super) fn poll(&mut self) -> Option<Result<T, String>> {
        match self.answer.get_mut().unwrap().try_recv() {
            Ok(reply) => Some(reply),
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("Model worker stopped.".into())),
            Err(_) if self.started.elapsed() >= LIMIT => Some(Err("Model timed out.".into())),
            Err(_) => None,
        }
    }
}

#[derive(Component, Copy, Clone, PartialEq, Eq)]
enum Action {
    Prev,
    Next,
    New,
    Provider,
    Save,
    Test,
    Start,
    Back,
    Models,
    Pick(usize),
    Page(bool),
}
#[derive(Component)]
struct Panel;
#[derive(Component)]
struct Notice;
#[derive(Component)]
struct Field(usize);
#[derive(Component)]
struct FlightLabel;

#[derive(Resource, Default)]
pub(super) struct Editor {
    pub open: bool,
    file: PathBuf,
    profiles: Profiles,
    index: usize,
    draft: Option<Profile>,
    action: Option<Action>,
    test: Option<Job>,
    testing: Option<Profile>,
    listing: Option<Job<Vec<String>>>,
    models: Vec<String>,
    page: usize,
    message: String,
    redraw: bool,
    blocked: bool,
}

impl Editor {
    /// Opens the editor on a draft without touching the real profile file.
    #[cfg(test)]
    pub(super) fn open_for_test(&mut self, file: PathBuf, draft: Profile) {
        self.open = true;
        self.file = file;
        self.draft = Some(draft);
        self.redraw = true;
    }

    pub fn show(&mut self, mcp: bool) {
        self.open = true;
        self.blocked = mcp;
        self.file = crate::mechanics::score::high_score_path().with_file_name("ai-profiles.json");
        if mcp {
            self.message = "MCP controls this window. Open the regular game for AI play.".into();
        } else {
            match Profiles::load(&self.file) {
                Ok(saved) => {
                    self.profiles = saved;
                    self.message.clear();
                }
                Err(e) => {
                    self.blocked = true;
                    self.message = e;
                }
            }
        }
        self.select(self.profiles.selected);
    }

    fn select(&mut self, index: usize) {
        self.index = index;
        self.draft = Some(
            self.profiles
                .entries
                .get(index)
                .cloned()
                .unwrap_or_else(|| Provider::Ollama.preset()),
        );
        self.redraw = true;
    }
}

pub(super) fn label(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextColor(color),
        TextFont {
            font_size: FontSize::VMin(size),
            ..default()
        },
    )
}

fn button_node() -> Node {
    Node {
        height: Val::VMin(5.4),
        flex_grow: 1.,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        border: UiRect::all(px(1)),
        padding: UiRect::horizontal(Val::VMin(1.)),
        ..default()
    }
}

fn button(parent: &mut ChildSpawnerCommands, action: Action, title: impl Into<String>) {
    button_in(parent, action, title, button_node());
}

fn button_in(
    parent: &mut ChildSpawnerCommands,
    action: Action,
    title: impl Into<String>,
    node: Node,
) {
    let primary = action == Action::Start;
    parent
        .spawn((
            Button,
            Hovered::default(),
            action,
            node,
            BorderColor::all(MUTED),
            BackgroundColor(if primary { GOLD } else { INK }),
        ))
        .with_child(label(title, 1.85, if primary { INK } else { LIGHT }))
        .observe(
            |event: On<Activate>, actions: Query<&Action>, mut editor: ResMut<Editor>| {
                if let Ok(action) = actions.get(event.entity) {
                    editor.action = Some(*action);
                }
            },
        );
}

fn row() -> Node {
    Node {
        width: percent(100),
        column_gap: Val::VMin(1.),
        align_items: AlignItems::Center,
        ..default()
    }
}

fn draw(commands: &mut Commands, editor: &Editor) {
    let profile = editor.draft.as_ref().unwrap();
    let count = editor.profiles.entries.len();
    let title = if editor.index < count {
        format!("Profile {} / {}", editor.index + 1, count)
    } else {
        "New profile".into()
    };
    commands.spawn((Panel,GlobalZIndex(50),Node{
        position_type:PositionType::Absolute,width:percent(100),height:percent(100),
        justify_content:JustifyContent::Center,align_items:AlignItems::Center,..default()
    },BackgroundColor(Color::srgba(0.018,0.024,0.046,0.94))))
    .with_children(|root|{
        root.spawn((Node{
            flex_direction:FlexDirection::Column,width:Val::VMin(94.),padding:UiRect::all(Val::VMin(3.)),
            row_gap:Val::VMin(1.5),border:UiRect::all(px(1)),..default()
        },TabGroup::default(),BackgroundColor(INK),BorderColor::all(Color::srgb(0.36,0.34,0.32))))
        .with_children(|panel|{
            panel.spawn(label("AI PILOT",3.9,GOLD));
            panel.spawn(label("Choose a profile or create one for the selected level.",1.8,MUTED));
            if !editor.blocked{
                panel.spawn(row()).with_children(|line|{
                    button(line,Action::Prev,"<");
                    line.spawn(label(title,2.,LIGHT));
                    button(line,Action::Next,">");
                    button(line,Action::New,"+ New profile");
                });
                panel.spawn(row()).with_children(|line|{
                    line.spawn(label("Provider",1.9,MUTED));
                    button(line,Action::Provider,format!("{}   >",profile.provider.label()));
                });
                for (i,(caption,value)) in [
                    ("Profile name",&profile.name),("Model ID",&profile.model),
                    ("Server base URL",&profile.endpoint),("Key variable",&profile.key_env)
                ].into_iter().enumerate(){
                    panel.spawn(row()).with_children(|line|{
                        line.spawn((Node{width:Val::VMin(19.),..default()},label(caption,1.85,MUTED)));
                        line.spawn((Field(i),TabIndex(i as i32),TextInput,EditableText::new(value),TextCursorStyle::default(),
                            TextFont{font_size:FontSize::VMin(1.85),..default()},TextColor(LIGHT),TextLayout::no_wrap(),
                            Node{width:Val::VMin(if i==1 {47.} else {68.}),height:Val::VMin(5.4),padding:UiRect::all(Val::VMin(1.)),
                                overflow:Overflow::clip_x(),border:UiRect::all(px(1)),..default()},
                            BackgroundColor(Color::srgb(0.1,0.13,0.19)),BorderColor::all(MUTED)));
                        if i==1 {
                            button(line,Action::Models,"List models");
                        }
                    });
                }
                if editor.models.is_empty() {
                    panel.spawn(label("Enter an environment variable name only. Leave blank for keyless servers.",1.65,MUTED));
                    panel.spawn(label("Test sends one request. AI play asks the model about once a second. Fees may apply.",1.65,GOLD));
                } else {
                    let total = editor.models.len();
                    let first = editor.page * PAGE;
                    let last = (first + PAGE).min(total);
                    panel.spawn(row()).with_children(|line|{
                        button(line,Action::Page(false),"<");
                        line.spawn(label(format!("Models {}-{} of {total}",first+1,last),1.85,LIGHT));
                        button(line,Action::Page(true),">");
                    });
                    panel.spawn(Node{width:percent(100),flex_wrap:FlexWrap::Wrap,column_gap:Val::VMin(1.),row_gap:Val::VMin(1.),..default()})
                    .with_children(|grid|{
                        for (i,id) in editor.models[first..last].iter().enumerate() {
                            button_in(grid,Action::Pick(first+i),id.clone(),Node{
                                flex_basis:percent(31),overflow:Overflow::clip_x(),..button_node()
                            });
                        }
                    });
                }
            }
            panel.spawn(row()).with_children(|line|{
                button(line,Action::Back,"Back");
                if !editor.blocked {
                    button(line,Action::Save,"Save");
                    button(line,Action::Test,"Test connection");
                    button(line,Action::Start,"Start AI run");
                }
            });
            panel.spawn((Notice,Node{min_height:Val::VMin(4.5),..default()},label(&editor.message,1.75,GOLD)));
        });
    });
}

fn highlight(
    focus: Option<Res<InputFocus>>,
    mut controls: Query<
        (Entity, Option<&Hovered>, &mut BorderColor),
        Or<(With<Action>, With<Field>)>,
    >,
) {
    for (id, hover, mut color) in &mut controls {
        let active =
            hover.is_some_and(|h| h.get()) || focus.as_ref().and_then(|f| f.get()) == Some(id);
        color.set_if_neq(BorderColor::all(if active { GOLD } else { MUTED }));
    }
}

fn edit(
    mut commands: Commands,
    mut editor: ResMut<Editor>,
    keys: Res<ButtonInput<KeyCode>>,
    panels: Query<Entity, With<Panel>>,
    mut inputs: Query<(&Field, &mut EditableText)>,
    mut notices: Query<&mut Text, With<Notice>>,
    mut next: ResMut<NextState<AppState>>,
) {
    if !editor.open {
        return;
    }
    let e = &mut *editor;
    let action = if keys.just_pressed(KeyCode::Escape) {
        Some(Action::Back)
    } else {
        e.action.take()
    };
    if !e.redraw && !e.blocked {
        let p = e.draft.as_mut().unwrap();
        let (model, auto) = (p.model.clone(), p.has_auto_name());
        for (field, input) in &inputs {
            let value = input
                .value()
                .into_iter()
                .collect::<String>()
                .trim()
                .to_owned();
            match field.0 {
                0 => p.name = value,
                1 => p.model = value,
                2 => p.endpoint = value,
                _ => p.key_env = value,
            }
        }
        if p.model != model && auto && p.name != p.auto_name() {
            p.name = p.auto_name();
            for (field, mut input) in &mut inputs {
                if field.0 == 0 {
                    input.queue_edit(TextEdit::SelectAll);
                    input.queue_edit(TextEdit::Insert(p.name.as_str().into()));
                }
            }
        }
        if e.testing
            .as_ref()
            .is_some_and(|p| p != e.draft.as_ref().unwrap())
        {
            e.test = None;
            e.testing = None;
            e.message.clear();
        }
    }
    if let Some(job) = e.test.as_mut() {
        if let Some(result) = job.poll() {
            e.message = match result {
                Ok(_) => "Connected. The model returned a valid plan.".into(),
                Err(error) => error,
            };
            e.test = None;
        } else {
            e.message = format!("Testing model... {} s", job.started.elapsed().as_secs())
        }
    }
    if let Some(job) = e.listing.as_mut() {
        if let Some(result) = job.poll() {
            match result {
                Ok(ids) => {
                    e.message = format!("{} models. Pick one or type an ID.", ids.len());
                    e.models = ids;
                    e.page = 0;
                    e.redraw = true;
                }
                Err(error) => e.message = error,
            }
            e.listing = None;
        } else if e.test.is_none() {
            e.message = format!("Loading models... {} s", job.started.elapsed().as_secs())
        }
    }
    if let Some(action) = action {
        let p = e.draft.clone().unwrap();
        let count = e.profiles.entries.len();
        if action == Action::Back {
            e.open = false;
            e.test = None;
            e.testing = None;
            e.listing = None;
            e.models.clear();
            e.action = None;
        } else if !e.blocked {
            match action {
                Action::Prev | Action::Next | Action::New | Action::Provider => {
                    e.test = None;
                    e.testing = None;
                    e.listing = None;
                    e.models.clear();
                    e.message.clear();
                    if action == Action::Provider {
                        let mut preset = p.provider.next().preset();
                        preset.name = if p.has_auto_name() {
                            preset.auto_name()
                        } else {
                            p.name
                        };
                        e.draft = Some(preset);
                        e.redraw = true;
                    } else if action == Action::New {
                        e.select(count)
                    } else if count > 0 {
                        e.select(if action == Action::Prev {
                            (e.index + count - 1) % count
                        } else {
                            (e.index + 1) % count
                        })
                    }
                }
                Action::Models if e.listing.is_none() => match p.validate_server() {
                    Err(err) => e.message = err,
                    Ok(()) => {
                        e.listing = Some(Job::spawn(move || list_models(&p, LIMIT)));
                        e.message = "Loading models...".into();
                    }
                },
                Action::Pick(i) => {
                    if let (Some(id), Some(draft)) = (e.models.get(i), e.draft.as_mut()) {
                        let auto = draft.has_auto_name();
                        draft.model = id.clone();
                        if auto {
                            draft.name = draft.auto_name();
                        }
                        e.models.clear();
                        e.message = "Model selected. Save to keep it.".into();
                        e.redraw = true;
                    }
                }
                Action::Page(forward) if !e.models.is_empty() => {
                    let pages = e.models.len().div_ceil(PAGE);
                    e.page = if forward {
                        (e.page + 1) % pages
                    } else {
                        (e.page + pages - 1) % pages
                    };
                    e.redraw = true;
                }
                Action::Test if e.test.is_none() => match p.validate() {
                    Err(err) => e.message = err,
                    Ok(()) => {
                        e.testing = Some(p.clone());
                        e.test = Some(Job::start(
                            p,
                            json!({"ship":{"xy":[-10,0]},"heat":0,"graze":0,"enemies":[],"bullets":[]}),
                        ));
                        e.message = "Testing model...".into();
                    }
                },
                Action::Save | Action::Start if e.test.is_none() => {
                    match e.profiles.save(&e.file, e.index, p.clone()) {
                        Err(err) => e.message = err,
                        Ok(()) if action == Action::Save => {
                            e.message = "Profile saved.".into();
                            e.redraw = true;
                        }
                        Ok(()) => {
                            e.open = false;
                            e.testing = None;
                            Flight::launch(&mut commands, p);
                            next.set(AppState::Playing);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if !e.open || e.redraw {
        for entity in &panels {
            commands.entity(entity).despawn();
        }
        if e.open {
            draw(&mut commands, e);
        }
        e.redraw = false;
    } else {
        for mut notice in &mut notices {
            notice.set_if_neq(Text::new(&e.message));
        }
    }
}

/// Seconds between tactical requests. The pilot flies on the last intent meanwhile.
pub(super) const PLAN_GAP: Duration = Duration::from_secs(1);
pub(super) const RETRY_GAP: Duration = Duration::from_secs(5);
/// Fixed ticks between pilot decisions and rule checks.
pub(super) const PILOT_TICKS: u32 = crate::ai::conditions::RULE_TICKS;

#[derive(Resource)]
pub(crate) struct Flight {
    profile: Profile,
    intent: Intent,
    /// The plan with the rules that hold right now applied, and which fired.
    active: Intent,
    fired: Vec<usize>,
    command: Command,
    latest: Option<Value>,
    ticks: u32,
    job: Option<Job>,
    asked: Option<Instant>,
    failure: Option<String>,
    plans: u32,
    memory: Memory,
}

impl Flight {
    /// Name shown on the leaderboard.
    pub(crate) fn pilot_name(&self) -> &str {
        &self.profile.name
    }

    pub(super) fn launch(commands: &mut Commands, profile: Profile) {
        commands.insert_resource(Self {
            profile,
            intent: Intent::default(),
            active: Intent::default(),
            fired: Vec::new(),
            command: Command::default(),
            latest: None,
            ticks: 0,
            job: None,
            asked: None,
            failure: None,
            plans: 0,
            memory: Memory::default(),
        });
        commands.spawn((
            FlightLabel,
            GlobalZIndex(60),
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::VMin(2.),
                left: Val::VMin(3.),
                max_width: percent(94),
                padding: UiRect::all(Val::VMin(1.)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.9)),
            label("AI pilot starting...", 1.75, GOLD),
        ));
    }
}

/// Flies the ship every few fixed ticks with the local pilot and the current intent.
fn pilot(world: &mut World) {
    let replan = {
        let mut f = world.resource_mut::<Flight>();
        f.ticks = f.ticks.wrapping_add(1);
        (f.ticks - 1).is_multiple_of(PILOT_TICKS)
    };
    if replan {
        let snapshot = crate::playtest::snapshot(world);
        let mut f = world.resource_mut::<Flight>();
        let f = &mut *f;
        (f.active, f.fired) = f.intent.resolve(&snapshot);
        f.command = choose(&snapshot, f.latest.as_ref(), &f.active);
        let (loadout, perk) = (f.active.loadout.clone(), f.active.perk.clone());
        if let Some(name) = loadout
            && snapshot["loadout"].as_str() != Some(&name)
        {
            let mut weapon = world.resource_mut::<WeaponLevel>();
            if let Some(i) = weapon.loadouts().iter().position(|l| *l == name) {
                weapon.select(i);
            }
        }
        if let Some(name) = perk
            && snapshot["perk"].as_str() != Some(&name)
        {
            let mut perks = world.resource_mut::<Perks>();
            if let Some(i) = perks.owned.iter().position(|p| p.name() == name) {
                perks.select(i);
            }
        }
        world.resource_mut::<Flight>().latest = Some(snapshot);
    }
    let Command { x, y, fire, parry } = world.resource::<Flight>().command;
    let mut triggers = world.resource_mut::<TriggerState>();
    triggers.fire_held = fire;
    triggers.fire_tapped = false;
    triggers.parry_tapped = replan && parry;
    let mut players = world.query_filtered::<&mut ActionState<InputAction>, With<Player>>();
    for mut actions in players.iter_mut(world) {
        actions.set_axis_pair(&InputAction::Move, Vec2::new(x, y));
        actions.release(&InputAction::Focus);
        if fire {
            actions.press(&InputAction::Fire)
        } else {
            actions.release(&InputAction::Fire)
        }
    }
}

/// Asks the model for a new intent in the background and shows the pilot's status.
fn fly(
    #[cfg(feature = "capture")] demo: Option<Res<Demo>>,
    #[cfg(feature = "capture")] mut exit: MessageWriter<AppExit>,
    mut commands: Commands,
    mut flight: ResMut<Flight>,
    state: Res<State<AppState>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<AppState>>,
    mut labels: Query<(Entity, &mut Text), With<FlightLabel>>,
) {
    let f = &mut *flight;
    if *state.get() == AppState::Menu && matches!(*next, NextState::Pending(AppState::Playing)) {
        return;
    }
    if *state.get() != AppState::Playing || keys.just_pressed(KeyCode::Escape) {
        if matches!(state.get(), AppState::Paused | AppState::Playing) {
            next.set(AppState::Menu);
        }
        commands.remove_resource::<Flight>();
        for (id, _) in &mut labels {
            commands.entity(id).despawn();
        }
        return;
    }
    if let Some(result) = f.job.as_mut().and_then(Job::poll) {
        #[cfg(feature = "capture")]
        if demo.is_some() {
            let s = f.latest.clone().unwrap_or_default();
            info!(
                "AI plan {} {:.3}s {:?} t={} ship={} enemies={} score={} lives={}",
                f.plans,
                f.job.as_ref().unwrap().started.elapsed().as_secs_f32(),
                result,
                s["time_s"],
                s["ship"]["xy"],
                s["enemy_count"],
                s["score"],
                s["lives"],
            );
        }
        f.job = None;
        match result {
            Ok(intent) => {
                if let Some(now) = &f.latest {
                    f.memory.record(&intent, now);
                }
                f.intent = intent;
                f.plans += 1;
                f.failure = None;
            }
            Err(error) => f.failure = Some(error),
        }
    }
    #[cfg(feature = "capture")]
    if let Some(demo) = &demo {
        if f.failure.is_some() {
            exit.write(AppExit::error());
        } else if f.plans >= demo.steps {
            exit.write(AppExit::Success);
            return;
        }
    }
    let gap = if f.failure.is_some() && !keys.just_pressed(KeyCode::KeyR) {
        RETRY_GAP
    } else {
        PLAN_GAP
    };
    if f.job.is_none()
        && f.asked.is_none_or(|t| t.elapsed() >= gap)
        && let Some(snapshot) = &f.latest
    {
        let mut snapshot = snapshot.clone();
        snapshot["intent"] = json!(f.intent);
        snapshot["rules_firing"] = json!(f.fired);
        snapshot["history"] = f.memory.history(&snapshot);
        f.job = Some(Job::start(f.profile.clone(), snapshot));
        f.asked = Some(Instant::now());
    }
    let i = &f.active;
    let status = if let Some(error) = &f.failure {
        format!("{error}   R retry")
    } else {
        let place = match i.waypoint {
            Some([x, y]) => format!("to {x:+.0},{y:+.0}"),
            None => format!("line {:+.1}  alt {:+.1}", i.x, i.y),
        };
        format!(
            "{place}  hunt {:.1}  risk {:.1}{}{}{}{}{}{}",
            i.hunt,
            i.risk,
            i.target
                .as_ref()
                .map_or(String::new(), |t| format!("  target {t}")),
            i.gate
                .as_ref()
                .map_or(String::new(), |g| format!("  gate {g}")),
            match (f.intent.rules.len(), f.fired.as_slice()) {
                (0, _) => String::new(),
                (n, []) => format!("  {n} rules"),
                (n, fired) => format!(
                    "  {n} rules, firing {}",
                    fired.iter().map(|r| (r + 1).to_string()).collect::<Vec<_>>().join(",")
                ),
            },
            if i.fire { "" } else { "  hold fire" },
            if i.pickups { "" } else { "  no pickups" },
            if f.job.is_some() { "  ..." } else { "" },
        )
    };
    for (_, mut label) in &mut labels {
        label.set_if_neq(Text::new(format!(
            "AI  {}   /   {} plans   /   {status}   /   Esc stop",
            f.profile.name, f.plans
        )));
    }
}

pub(super) fn register<M>(app: &mut App, menu: impl IntoSystemSet<M>) {
    #[cfg(feature = "capture")]
    if let Ok(model) = std::env::var("SPACESHOOTER_OMLX_DEMO") {
        let steps = std::env::var("SPACESHOOTER_AI_STEPS")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(12)
            .clamp(1, 100);
        app.insert_resource(Demo {
            model,
            steps,
            phase: 0,
            started: Instant::now(),
        })
        .add_systems(
            Update,
            demo_menu.before(edit).run_if(in_state(AppState::Menu)),
        )
        .add_systems(
            OnEnter(AppState::GameOver),
            |mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::Success);
            },
        );
    }
    // Text fields only take focus on click when they carry a TabIndex.
    if !app.is_plugin_added::<TabNavigationPlugin>() {
        app.add_plugins(TabNavigationPlugin);
    }
    app.init_resource::<Editor>()
        .add_systems(
            Update,
            (edit.after(menu), highlight).run_if(in_state(AppState::Menu)),
        )
        .add_systems(
            FixedPreUpdate,
            pilot
                .run_if(resource_exists::<Flight>)
                .run_if(in_state(AppState::Playing)),
        )
        .add_systems(Last, fly.run_if(resource_exists::<Flight>));
}

// An opt-in local smoke run exercises the actual editor, connection test and flight.
// It never loads a saved profile or a key, and never enables the invincible capture pilot.
#[cfg(feature = "capture")]
#[derive(Resource)]
struct Demo {
    model: String,
    steps: u32,
    phase: u8,
    started: Instant,
}

#[cfg(feature = "capture")]
fn demo_menu(
    mut demo: ResMut<Demo>,
    mut e: ResMut<Editor>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    session: Option<Res<crate::playtest::Session>>,
) {
    if session.is_some() || crate::render::capture::enabled() {
        return;
    }
    match demo.phase {
        0 => {
            let mut profile = Provider::Omlx.preset();
            let port = std::env::var("SPACESHOOTER_OMLX_PORT")
                .ok()
                .and_then(|v| v.parse::<u16>().ok())
                .unwrap_or(8000);
            profile.endpoint = format!("http://127.0.0.1:{port}/v1");
            profile.name = "Local oMLX".into();
            profile.model = demo.model.clone();
            e.file =
                std::env::temp_dir().join(format!("spaceshooter-demo-{}.json", std::process::id()));
            e.open = true;
            e.draft = Some(profile);
            e.redraw = true;
            demo.phase = 1;
        }
        1 if demo.started.elapsed() > Duration::from_secs(2) => {
            use bevy::render::view::screenshot::{Screenshot, save_to_disk};
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    std::env::temp_dir()
                        .join(format!("spaceshooter-ai-{}.png", std::process::id())),
                ));
            e.action = Some(Action::Test);
            demo.phase = 2;
            demo.started = Instant::now();
        }
        2 if e.test.is_none() => {
            info!(
                "AI probe {:.3}s {}",
                demo.started.elapsed().as_secs_f32(),
                e.message
            );
            if e.message.starts_with("Connected.") {
                e.action = Some(Action::Start);
                demo.phase = 3;
            } else {
                exit.write(AppExit::error());
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::PlanePos, level::LevelPlugin, player::Player};
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};

    fn activate(app: &mut App, wanted: Action) {
        let world = app.world_mut();
        let id = world
            .query::<(Entity, &Action)>()
            .iter(world)
            .find(|(_, a)| **a == wanted)
            .unwrap()
            .0;
        world.trigger(Activate { entity: id });
        app.update();
    }

    #[test]
    fn clicking_a_profile_field_gives_it_keyboard_focus() {
        use bevy::input_focus::AcquireFocus;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin, LevelPlugin))
            .init_resource::<InputFocus>();
        app.update();
        app.update();
        app.insert_resource(Editor {
            open: true,
            draft: Some(Provider::Ollama.preset()),
            redraw: true,
            ..default()
        });
        app.update();
        let world = app.world_mut();
        let window = world.spawn(Window::default()).id();
        let field = world
            .query::<(Entity, &Field)>()
            .iter(world)
            .find(|(_, f)| f.0 == 1)
            .unwrap()
            .0;
        world.trigger(AcquireFocus {
            focused_entity: field,
            window,
        });
        assert_eq!(world.resource::<InputFocus>().get(), Some(field));
    }

    #[test]
    fn listed_models_can_be_picked_into_the_profile() {
        let ids: Vec<Value> = (0..8).map(|i| json!({"id": format!("m{i}")})).collect();
        let (base, task) = crate::ai::tests::server(json!({ "data": ids }), Duration::ZERO);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin, LevelPlugin));
        app.update();
        app.update();
        let mut profile = Provider::Compatible.preset();
        profile.endpoint = format!("{base}/v1");
        app.insert_resource(Editor {
            open: true,
            draft: Some(profile),
            redraw: true,
            ..default()
        });
        app.update();
        activate(&mut app, Action::Models);
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.world().resource::<Editor>().models.is_empty() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
            app.update();
        }
        task.join().unwrap();
        app.update();
        activate(&mut app, Action::Page(true));
        app.update();
        activate(&mut app, Action::Pick(7));
        let editor = app.world().resource::<Editor>();
        assert_eq!(editor.draft.as_ref().unwrap().model, "m7");
        assert_eq!(editor.draft.as_ref().unwrap().name, "custom/m7");
        assert!(editor.models.is_empty());
    }

    #[test]
    fn pilot_equips_the_loadout_and_perk_the_model_asks_for() {
        use crate::mechanics::perks::Perk;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin, LevelPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                10,
            )));
        app.update();
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        app.update();
        let world = app.world_mut();
        *world.resource_mut::<WeaponLevel>() = WeaponLevel::new(4);
        let mut perks = world.resource_mut::<Perks>();
        perks.take(Perk::Coolant);
        perks.take(Perk::Seekers);
        let wanted = WeaponLevel::new(4).loadouts()[0].clone();
        assert_ne!(world.resource::<WeaponLevel>().loadout_name(), wanted);
        let mut profile = Provider::Ollama.preset();
        profile.name = "Fixture".into();
        world.insert_resource(Flight {
            profile,
            // The loadout comes from a rule, as a model would switch it the
            // moment the situation calls for it.
            intent: Intent {
                perk: Some("COOLANT".into()),
                rules: vec![crate::ai::conditions::Rule {
                    when: "lives >= 1".into(),
                    then: json!({"loadout": wanted}).as_object().unwrap().clone(),
                }],
                ..default()
            },
            active: Intent::default(),
            fired: Vec::new(),
            command: Command::default(),
            latest: None,
            ticks: 0,
            job: None,
            asked: Some(Instant::now()),
            failure: None,
            plans: 0,
            memory: Memory::default(),
        });
        for _ in 0..3 {
            app.update();
        }
        let world = app.world();
        assert_eq!(world.resource::<WeaponLevel>().loadout_name(), wanted);
        assert_eq!(world.resource::<Perks>().active(), Some(Perk::Coolant));
        let latest = world.resource::<Flight>().latest.as_ref().unwrap();
        assert_eq!(latest["perks_owned"], json!(["COOLANT", "SEEKERS"]));
        assert_eq!(latest["loadouts"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn editor_starts_real_time_pilot_and_escape_returns_to_manual_menu() {
        let plan = r#"{"x":0,"y":1,"hunt":0,"fire":false}"#;
        let reply = json!({"choices":[{"message":{"content":plan}}]});
        let (base, task) = crate::ai::tests::server(reply, Duration::from_millis(300));
        let path = std::env::temp_dir().join(format!("ss-menu-test-{}.json", std::process::id()));
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin, LevelPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                10,
            )));
        app.update();
        app.update();
        let mut profile = Provider::Compatible.preset();
        profile.name = "Local test".into();
        profile.model = "fixture".into();
        profile.endpoint = format!("{base}/v1");
        app.insert_resource(Editor {
            open: true,
            file: path.clone(),
            draft: Some(profile),
            redraw: true,
            ..default()
        });
        app.update();
        activate(&mut app, Action::Save);
        assert_eq!(Profiles::load(&path).unwrap().entries.len(), 1);
        activate(&mut app, Action::Start);
        app.update();
        let clock = |app: &App| {
            app.world()
                .resource::<crate::level::timeline::LevelClock>()
                .t
        };
        let start = clock(&app);
        for _ in 0..5 {
            app.update();
        }
        // The game keeps running while the model thinks.
        assert!(app.world().resource::<Flight>().job.is_some());
        assert!(clock(&app) > start);
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.world().resource::<Flight>().plans == 0 {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
            app.update();
        }
        let (_, body) = task.join().unwrap();
        assert_eq!(body["model"], "fixture");
        assert!(body.to_string().contains("terrain"));
        assert!(body.to_string().contains("intent"));
        assert!(body.to_string().contains("history"));
        let flight = app.world().resource::<Flight>();
        assert_eq!((flight.intent.y, flight.intent.fire), (1., false));
        let ship_y = |app: &mut App| {
            let world = app.world_mut();
            world
                .query_filtered::<&PlanePos, With<Player>>()
                .single(world)
                .unwrap()
                .curr
                .y
        };
        let before = ship_y(&mut app);
        for _ in 0..30 {
            app.update();
        }
        assert!(ship_y(&mut app) > before + 0.5);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        app.update();
        assert!(!app.world().contains_resource::<Flight>());
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Menu
        );
        std::fs::remove_file(path).unwrap();
    }
}

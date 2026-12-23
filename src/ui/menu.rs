//! The title screen uses the live desert and a selectable fleet.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    text::LineHeight,
    ui_widgets::{Activate, Button},
};

use crate::audio::SoundCue;
use crate::level::LEVELS;
use crate::mechanics::lives::reset_run;
use crate::mechanics::score::HighScore;
use crate::mechanics::difficulty::Difficulty;
use crate::fleet::Ship;
use crate::render::graphics::GraphicsSettings;
use crate::state::AppState;

mod hangar;

const SAND: Color = Color::srgb_u8(232, 180, 106);
const INK: Color = Color::srgb_u8(18, 21, 27);
const TEXT: Color = Color::srgb_u8(244, 238, 226);
const MUTED: Color = Color::srgb_u8(189, 188, 185);

#[derive(Component)]
struct MenuRoot;

#[derive(Component, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum MenuChoice {
    #[default]
    Start,
    Level,
    Difficulty,
    EnemyAi,
    Ship,
    Style,
    Graphics,
    Resolution,
    Ai,
    Quit,
}

impl MenuChoice {
    const ORDER: [MenuChoice; 10] = [
        MenuChoice::Start,
        MenuChoice::Level,
        MenuChoice::Difficulty,
        MenuChoice::EnemyAi,
        MenuChoice::Ship,
        MenuChoice::Style,
        MenuChoice::Graphics,
        MenuChoice::Resolution,
        MenuChoice::Ai,
        MenuChoice::Quit,
    ];

    /// The choice `step` places down the list, wrapping around.
    fn moved(self, step: i32) -> Self {
        let at = Self::ORDER.iter().position(|choice| *choice == self).unwrap_or(0) as i32;
        Self::ORDER[(at + step).rem_euclid(Self::ORDER.len() as i32) as usize]
    }
}

/// The level a run starts in, an index into [`LEVELS`]. Kept between visits
/// to the title screen.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChosenLevel(pub usize);

impl ChosenLevel {
    pub fn id(self) -> &'static str {
        LEVELS[self.0 % LEVELS.len()].0
    }

    pub fn name(self) -> &'static str {
        LEVELS[self.0 % LEVELS.len()].1
    }

    /// The level `step` places along the list, wrapping around.
    pub fn moved(self, step: i32) -> Self {
        Self((self.0 as i32 + step).rem_euclid(LEVELS.len() as i32) as usize)
    }
}

/// Wide enough for the longest level and style name on one line.
const BUTTON_WIDTH: f32 = 372.0;

/// Text that shows the chosen level's name.
#[derive(Component)]
struct LevelName {
    /// Drawn as the level button (with arrows) rather than the subtitle.
    button: bool,
}

/// Text that shows the chosen difficulty: the button, or the line explaining it.
#[derive(Component)]
struct DifficultyName {
    button: bool,
}

fn difficulty_text(difficulty: Difficulty, button: bool) -> String {
    if button {
        format!("Difficulty   <  {}  >", difficulty.name())
    } else {
        difficulty.summary()
    }
}

/// Text that shows one graphics setting on its button.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum GraphicsName {
    Style,
    Quality,
    Resolution,
}

impl GraphicsName {
    fn text(self, settings: GraphicsSettings) -> String {
        match self {
            Self::Style => format!("Style   <  {}  >", settings.style.name()),
            Self::Quality => format!("Graphics   <  {}  >", settings.quality.name()),
            Self::Resolution => format!("Resolution   <  {}  >", settings.scale.name()),
        }
    }
}

fn level_text(level: ChosenLevel, button: bool) -> String {
    if button {
        format!("Level   <  {}  >", level.name())
    } else {
        format!("{} campaign", level.name())
    }
}

/// Sets the world up for the chosen level, so the title screen shows it
/// behind the menu and Start flies straight into it.
fn apply_chosen_level(world: &mut World) {
    let level = world.get_resource::<ChosenLevel>().copied().unwrap_or_default();
    crate::level::campaign::start_level(world, level.id());
}

#[derive(Resource, Default)]
struct MenuSelection {
    active: MenuChoice,
    clicked: Option<MenuChoice>,
}

fn label(text: impl Into<String>, size: f32, color: Color) -> (Text, TextFont, TextColor) {
    (
        Text::new(text),
        TextFont::from_font_size(size),
        TextColor(color),
    )
}

fn spawn_menu(
    mut commands: Commands,
    mut selection: ResMut<MenuSelection>,
    ship: Res<Ship>,
    server: Option<Res<AssetServer>>,
    high: Res<HighScore>,
    board: Res<crate::mechanics::leaderboard::Leaderboard>,
    level: Res<ChosenLevel>,
    difficulty: Res<Difficulty>,
    graphics: Res<GraphicsSettings>,
    foe: Res<super::enemy_ai::EnemyAiChoice>,
) {
    let level = *level;
    *selection = MenuSelection::default();

    commands
        .spawn((
            MenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Vw(7.0)),
                ..default()
            },
            BackgroundGradient(vec![
                LinearGradient::to_right(vec![
                    ColorStop::percent(Color::srgba(0.035, 0.046, 0.066, 0.97), 0.0),
                    ColorStop::percent(Color::srgba(0.035, 0.046, 0.066, 0.86), 32.0),
                    ColorStop::percent(Color::srgba(0.035, 0.046, 0.066, 0.12), 80.0),
                    ColorStop::percent(Color::srgba(0.035, 0.046, 0.066, 0.04), 100.0),
                ])
                .into(),
                LinearGradient::to_top(vec![
                    ColorStop::percent(Color::srgba(0.03, 0.035, 0.05, 0.69), 0.0),
                    ColorStop::percent(Color::NONE, 52.0),
                ])
                .into(),
            ]),
        ))
        .with_children(|root| {
            hangar::spawn(root, *ship, server.as_deref());
            root.spawn(Node {
                width: Val::Percent(100.0),
                max_width: Val::Px(560.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::VMin(1.25),
                ..default()
            })
            .with_children(|panel| {
                // One line, so the buttons and the leaderboard fit below it. It
                // may run past the narrow panel rather than wrap.
                panel
                    .spawn((
                        Text::new("SPACE"),
                        TextFont {
                            font_size: TITLE_SIZE,
                            ..default()
                        },
                        TextColor(TEXT),
                        TextLayout::no_wrap(),
                        LineHeight::RelativeToFont(0.91),
                    ))
                    .with_child((
                        TextSpan::new(" SHOOTER"),
                        TextFont {
                            font_size: TITLE_SIZE,
                            ..default()
                        },
                        TextColor(SAND),
                    ));
                panel.spawn((label(level_text(level, false), 21.0, TEXT), LevelName { button: false }));

                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        max_width: Val::Px(BUTTON_WIDTH),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::VMin(0.72),
                        margin: UiRect::top(Val::Px(8.0)),
                        ..default()
                    })
                    .with_children(|buttons| {
                        for (choice, title) in [
                            (MenuChoice::Start, "Start game".to_string()),
                            (MenuChoice::Level, level_text(level, true)),
                            (MenuChoice::Difficulty, difficulty_text(*difficulty, true)),
                            (MenuChoice::EnemyAi, super::enemy_ai::row_text(&foe)),
                            (MenuChoice::Ship, hangar::Caption::Button.line(*ship)),
                            (MenuChoice::Style, GraphicsName::Style.text(*graphics)),
                            (MenuChoice::Graphics, GraphicsName::Quality.text(*graphics)),
                            (MenuChoice::Resolution, GraphicsName::Resolution.text(*graphics)),
                            (MenuChoice::Ai, "AI pilot".to_string()),
                            (MenuChoice::Quit, "Quit".to_string()),
                        ] {
                            let mut button = buttons.spawn((
                                    Button,
                                    Hovered::default(),
                                    choice,
                                    Node {
                                        width: Val::Percent(100.0),
                                        min_height: Val::VMin(5.2),
                                        border: UiRect::all(Val::Px(1.0)),
                                        padding: UiRect::horizontal(Val::Px(16.0)),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderColor::all(Color::srgba(0.95, 0.87, 0.75, 0.33)),
                                ));
                            button.observe(click_button);
                            if choice == MenuChoice::Ship {
                                button.with_child((label(title, 19.0, TEXT), hangar::Caption::Button));
                            } else if choice == MenuChoice::Level {
                                button.with_child((label(title, 19.0, TEXT), LevelName { button: true }));
                            } else if choice == MenuChoice::Difficulty {
                                button.with_child((label(title, 19.0, TEXT), DifficultyName { button: true }));
                            } else if choice == MenuChoice::EnemyAi {
                                button.with_child((label(title, 19.0, TEXT), super::enemy_ai::EnemyAiName));
                            } else if choice == MenuChoice::Style {
                                button.with_child((label(title, 19.0, TEXT), GraphicsName::Style));
                            } else if choice == MenuChoice::Graphics {
                                button.with_child((label(title, 19.0, TEXT), GraphicsName::Quality));
                            } else if choice == MenuChoice::Resolution {
                                button.with_child((label(title, 19.0, TEXT), GraphicsName::Resolution));
                            } else {
                                button.with_child(label(title, 19.0, TEXT));
                            }
                        }
                    });

                panel
                    .spawn((Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.0),
                        margin: UiRect::top(Val::Px(9.0)),
                        ..default()
                    },))
                    .with_children(|details| {
                        details.spawn((label(difficulty_text(*difficulty, false), 14.0, MUTED), DifficultyName { button: false }));
                        details.spawn(label(format!("BEST SCORE  {:06}", high.0), 16.0, SAND));
                        details.spawn(label("Enter / A to select   Left / Right to change", 14.0, MUTED));
                    });

                panel.spawn(Node::default()).with_children(|table| {
                    super::leaderboard::spawn_table(table, &board, 5, None, 15.0);
                });
            });
        });
}

/// The title's size: as wide as the two-line title was, on one line.
const TITLE_SIZE: FontSize = FontSize::VMin(6.6);

fn despawn_menu(mut commands: Commands, roots: Query<Entity, With<MenuRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

fn click_button(
    activate: On<Activate>,
    choices: Query<&MenuChoice>,
    mut selection: ResMut<MenuSelection>,
) {
    if let Ok(choice) = choices.get(activate.entity) {
        selection.clicked = Some(*choice);
    }
}

#[allow(clippy::too_many_arguments)]
fn menu_input(
    mut ai: ResMut<super::ai::Editor>,
    session: Option<Res<crate::playtest::Session>>,
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    hovered: Query<(&Hovered, &MenuChoice), Changed<Hovered>>,
    mut selection: ResMut<MenuSelection>,
    mut level: ResMut<ChosenLevel>,
    mut ship: ResMut<Ship>,
    mut difficulty: ResMut<Difficulty>,
    mut foe: ResMut<super::enemy_ai::EnemyAiChoice>,
    mut graphics: ResMut<GraphicsSettings>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut sound: MessageWriter<SoundCue>,
) {
    if ai.open {
        selection.clicked = None;
        return;
    }
    for (hover, choice) in &hovered {
        if hover.get() {
            selection.active = *choice;
        }
    }

    let pressed = |codes: &[KeyCode], buttons: &[GamepadButton]| {
        keys.any_just_pressed(codes.iter().copied())
            || gamepads.iter().any(|pad| pad.any_just_pressed(buttons.iter().copied()))
    };
    if pressed(&[KeyCode::ArrowUp, KeyCode::KeyW], &[GamepadButton::DPadUp]) {
        selection.active = selection.active.moved(-1);
    }
    if pressed(&[KeyCode::ArrowDown, KeyCode::KeyS, KeyCode::Tab], &[GamepadButton::DPadDown]) {
        selection.active = selection.active.moved(1);
    }
    let mut horizontal = 0;
    if pressed(&[KeyCode::ArrowLeft, KeyCode::KeyA], &[GamepadButton::DPadLeft]) {
        horizontal -= 1;
    }
    if pressed(&[KeyCode::ArrowRight, KeyCode::KeyD], &[GamepadButton::DPadRight]) {
        horizontal += 1;
    }
    let mut step = if selection.active == MenuChoice::Level { horizontal } else { 0 };
    let mut harder = if selection.active == MenuChoice::Difficulty { horizontal } else { 0 };

    let mut rival = if selection.active == MenuChoice::EnemyAi { horizontal } else { 0 };
    let mut cycle = if selection.active == MenuChoice::Ship { horizontal } else { 0 };
    let mut look = if selection.active == MenuChoice::Style { horizontal } else { 0 };
    let mut quality = if selection.active == MenuChoice::Graphics { horizontal } else { 0 };
    let mut scale = if selection.active == MenuChoice::Resolution { horizontal } else { 0 };
    let mut selected = false;
    let select = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
        || gamepads
            .iter()
            .any(|pad| pad.just_pressed(GamepadButton::South));
    if let Some(choice) = selection
        .clicked
        .take()
        .or_else(|| select.then_some(selection.active))
    {
        selected = true;
        sound.write(SoundCue::Menu);
        match choice {
            MenuChoice::Start => next.set(AppState::Playing),
            MenuChoice::Level => step += 1,
            MenuChoice::Ship => cycle += 1,
            MenuChoice::Difficulty => harder += 1,
            MenuChoice::EnemyAi => rival += 1,
            MenuChoice::Style => look += 1,
            MenuChoice::Graphics => quality += 1,
            MenuChoice::Resolution => scale += 1,
            MenuChoice::Ai => ai.show(session.is_some()),
            MenuChoice::Quit => {
                exit.write(AppExit::Success);
            }
        }
    }

    if rival != 0 {
        if !selected {
            sound.write(SoundCue::Menu);
        }
        foe.moved(rival);
    }
    if cycle != 0 {
        if !selected { sound.write(SoundCue::Menu); }
        *ship = ship.moved(cycle);
    }
    if look != 0 || quality != 0 || scale != 0 {
        if !selected {
            sound.write(SoundCue::Menu);
        }
        graphics.style = graphics.style.moved(look);
        graphics.quality = graphics.quality.moved(quality);
        graphics.scale = graphics.scale.moved(scale);
    }
    if harder != 0 {
        if !selected {
            sound.write(SoundCue::Menu);
        }
        *difficulty = difficulty.moved(harder);
        commands.queue(crate::mechanics::difficulty::apply_to_run);
    }
    if step != 0 {
        if !selected {
            sound.write(SoundCue::Menu);
        }
        *level = level.moved(step);
        commands.queue(apply_chosen_level);
    }
}

/// Keeps the difficulty texts in step with the chosen difficulty.
fn show_difficulty(difficulty: Res<Difficulty>, mut texts: Query<(&DifficultyName, &mut Text)>) {
    if !difficulty.is_changed() {
        return;
    }
    for (name, mut text) in &mut texts {
        let wanted = difficulty_text(*difficulty, name.button);
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

/// Keeps the graphics buttons in step with the settings.
fn show_graphics(graphics: Res<GraphicsSettings>, mut texts: Query<(&GraphicsName, &mut Text)>) {
    if !graphics.is_changed() {
        return;
    }
    for (name, mut text) in &mut texts {
        let wanted = name.text(*graphics);
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

/// Keeps the level texts in step with the chosen level.
fn show_chosen_level(level: Res<ChosenLevel>, mut texts: Query<(&LevelName, &mut Text)>) {
    if !level.is_changed() {
        return;
    }
    for (name, mut text) in &mut texts {
        let wanted = level_text(*level, name.button);
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

fn style_buttons(
    selection: Res<MenuSelection>,
    mut buttons: Query<(
        &MenuChoice,
        &Children,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut labels: Query<&mut TextColor>,
) {
    for (choice, children, mut background, mut border) in &mut buttons {
        let active = *choice == selection.active;
        let fill = if active {
            SAND
        } else {
            Color::srgba(0.025, 0.034, 0.055, 0.64)
        };
        background.set_if_neq(BackgroundColor(fill));
        border.set_if_neq(BorderColor::all(if active {
            SAND
        } else {
            Color::srgba(0.95, 0.87, 0.75, 0.33)
        }));
        for child in children.iter() {
            if let Ok(mut label) = labels.get_mut(child) {
                label.set_if_neq(TextColor(if active { INK } else { TEXT }));
            }
        }
    }
}

pub(super) struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        super::ai::register(app, menu_input);
        super::enemy_ai::register(app);
        app.init_resource::<MenuSelection>()
            .init_resource::<ChosenLevel>()
            .add_systems(
                OnEnter(AppState::Menu),
                (reset_run, apply_chosen_level, spawn_menu, style_buttons).chain(),
            )
            .add_systems(OnEnter(AppState::Menu), super::enemy_ai::reopen_menu.before(spawn_menu))
            .add_systems(OnExit(AppState::Menu), despawn_menu)
            .add_systems(
                Update,
                (menu_input, style_buttons, show_chosen_level, show_difficulty, show_graphics, hangar::refresh).chain()
                    .run_if(in_state(AppState::Menu)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;

    #[test]
    fn the_title_fits_on_one_line() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.update();
        let world = app.world_mut();
        let (title, layout) = world
            .query::<(&Text, &TextLayout)>()
            .iter(world)
            .find(|(text, _)| text.0.starts_with("SPACE"))
            .map(|(text, layout)| (text.0.clone(), *layout))
            .expect("the title is on the menu");
        let rest: String = world.query::<&TextSpan>().iter(world).map(|span| span.0.clone()).filter(|span| span.contains("SHOOTER")).collect();
        assert_eq!(format!("{title}{rest}"), "SPACE SHOOTER", "one line, leaving room for the leaderboard");
        assert_eq!(layout.linebreak, bevy::text::LineBreak::NoWrap, "never wraps in the narrow panel");
    }

    #[test]
    fn menu_start_enters_playing() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.update();
        let world = app.world_mut();
        let (start, _) = world
            .query::<(Entity, &MenuChoice)>()
            .iter(world)
            .find(|(_, choice)| **choice == MenuChoice::Start)
            .unwrap();
        world.trigger(Activate { entity: start });
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
    }

    #[test]
    fn the_difficulty_button_sets_lives_and_score_for_the_run() {
        use crate::mechanics::{lives::Lives, score::Score};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.update();
        let press = |app: &mut App| {
            let world = app.world_mut();
            let (button, _) = world
                .query::<(Entity, &MenuChoice)>()
                .iter(world)
                .find(|(_, choice)| **choice == MenuChoice::Difficulty)
                .unwrap();
            world.trigger(Activate { entity: button });
            app.update();
            app.update();
        };
        assert_eq!(*app.world().resource::<Difficulty>(), Difficulty::Normal);
        press(&mut app);
        press(&mut app);
        assert_eq!(*app.world().resource::<Difficulty>(), Difficulty::Insane);
        assert_eq!(app.world().resource::<Lives>().0, 1);
        assert_eq!(app.world().resource::<Score>().scale, 2.5);
        let world = app.world_mut();
        let texts: Vec<String> = world
            .query_filtered::<&Text, With<DifficultyName>>()
            .iter(world)
            .map(|t| t.0.clone())
            .collect();
        assert!(texts.iter().any(|t| t.contains("INSANE")), "{texts:?}");
        press(&mut app);
        assert_eq!(*app.world().resource::<Difficulty>(), Difficulty::Coward);
        assert_eq!(app.world().resource::<Lives>().0, 5);
    }

    #[test]
    fn the_level_button_picks_the_level_the_run_starts_in() {
        let mut app = App::new();
        // Fixed 50 ms frames run the fixed systems every update, independent of machine
        // load, so a level picked without LevelPlugin's clock is always exercised.
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(50),
            ));
        app.update();
        app.update();
        let press = |app: &mut App, wanted: MenuChoice| {
            let world = app.world_mut();
            let (button, _) = world
                .query::<(Entity, &MenuChoice)>()
                .iter(world)
                .find(|(_, choice)| **choice == wanted)
                .unwrap();
            world.trigger(Activate { entity: button });
            app.update();
            app.update();
        };

        press(&mut app, MenuChoice::Level);
        assert_eq!(*app.world().resource::<ChosenLevel>(), ChosenLevel(1));
        assert_eq!(app.world().resource::<crate::level::timeline::CurrentLevel>().id, "savanna");
        let world = app.world_mut();
        let texts: Vec<String> = world
            .query_filtered::<&Text, With<LevelName>>()
            .iter(world)
            .map(|text| text.0.clone())
            .collect();
        assert!(texts.iter().all(|text| text.contains("Savanna")), "{texts:?}");

        press(&mut app, MenuChoice::Start);
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Playing);
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Savanna");

        // Back on the title screen the choice is kept, and it wraps around.
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Menu);
        app.update();
        app.update();
        assert_eq!(app.world().resource::<crate::level::timeline::CurrentLevel>().id, "savanna");
        press(&mut app, MenuChoice::Level);
        assert_eq!(*app.world().resource::<ChosenLevel>(), ChosenLevel(2));
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Nightfall");
        press(&mut app, MenuChoice::Level);
        assert_eq!(*app.world().resource::<ChosenLevel>(), ChosenLevel(3));
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Veyra");
        press(&mut app, MenuChoice::Level);
        assert_eq!(*app.world().resource::<ChosenLevel>(), ChosenLevel(4));
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Labyrinth");
        press(&mut app, MenuChoice::Level);
        assert_eq!(*app.world().resource::<ChosenLevel>(), ChosenLevel(5));
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Open Sea");
        press(&mut app, MenuChoice::Level);
        assert_eq!(*app.world().resource::<ChosenLevel>(), ChosenLevel(6));
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "The Undertow");
        press(&mut app, MenuChoice::Level);
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Crown of Ash");
        press(&mut app, MenuChoice::Level);
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Escape Velocity");
        press(&mut app, MenuChoice::Level);
        assert_eq!(*app.world().resource::<ChosenLevel>(), ChosenLevel(9));
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Moon Attack");
        press(&mut app, MenuChoice::Level);
        assert_eq!(*app.world().resource::<ChosenLevel>(), ChosenLevel(0));
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Desert");
    }

    #[test]
    fn the_graphics_buttons_cycle_style_quality_and_resolution() {
        use crate::render::graphics::{Quality, RenderScale, VisualStyle};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.update();
        let press = |app: &mut App, wanted: MenuChoice| {
            let world = app.world_mut();
            let (button, _) = world
                .query::<(Entity, &MenuChoice)>()
                .iter(world)
                .find(|(_, choice)| **choice == wanted)
                .unwrap();
            world.trigger(Activate { entity: button });
            app.update();
            app.update();
        };
        assert_eq!(app.world().resource::<GraphicsSettings>().style, VisualStyle::Modern);
        press(&mut app, MenuChoice::Style);
        press(&mut app, MenuChoice::Graphics);
        press(&mut app, MenuChoice::Resolution);
        let settings = *app.world().resource::<GraphicsSettings>();
        assert_eq!(settings.style, VisualStyle::Classic);
        assert_eq!(settings.quality, Quality::Balanced);
        assert_eq!(settings.scale, RenderScale::ThreeQuarters);
        let world = app.world_mut();
        let texts: Vec<String> = world
            .query_filtered::<&Text, With<GraphicsName>>()
            .iter(world)
            .map(|t| t.0.clone())
            .collect();
        assert!(texts.iter().any(|t| t.contains("LIVING WORLD")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("BALANCED")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("75%")), "{texts:?}");
    }

    #[test]
    fn every_level_and_style_name_fits_on_its_button() {
        use crate::render::graphics::VisualStyle;
        // The menu font gives every letter 0.6 of its size; padding and
        // border take 34 pixels.
        let room = ((BUTTON_WIDTH - 34.0) / (19.0 * 0.6)) as usize;
        let levels = (0..crate::level::LEVELS.len()).map(|i| level_text(ChosenLevel(i), true));
        let styles = VisualStyle::ALL
            .map(|style| GraphicsName::Style.text(GraphicsSettings { style, ..Default::default() }));
        for text in levels.chain(styles) {
            assert!(text.chars().count() <= room, "{text} is longer than {room}");
        }
    }

    #[test]
    fn menu_choices_wrap_both_ways() {
        assert_eq!(MenuChoice::Start.moved(-1), MenuChoice::Quit);
        assert_eq!(MenuChoice::Quit.moved(1), MenuChoice::Start);
        assert_eq!(MenuChoice::Start.moved(1), MenuChoice::Level);
        assert_eq!(ChosenLevel(0).moved(-1), ChosenLevel(LEVELS.len() - 1));
    }
}

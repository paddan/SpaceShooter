//! The title screen uses the live desert and the Talon model behind the controls.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    text::LineHeight,
    ui_widgets::{Activate, Button},
    window::PrimaryWindow,
};

use crate::audio::SoundCue;
use crate::level::LEVELS;
use crate::mechanics::lives::reset_run;
use crate::mechanics::score::HighScore;
use crate::mechanics::difficulty::Difficulty;
use crate::render::models::{ModelLibrary, PLAYER_MODEL, spawn_model};
use crate::state::AppState;

const SAND: Color = Color::srgb_u8(232, 180, 106);
const INK: Color = Color::srgb_u8(18, 21, 27);
const TEXT: Color = Color::srgb_u8(244, 238, 226);
const MUTED: Color = Color::srgb_u8(189, 188, 185);

#[derive(Component)]
struct MenuRoot;

#[derive(Component)]
struct MenuShip;

#[derive(Component, Clone, Copy, PartialEq, Eq, Default, Debug)]
enum MenuChoice {
    #[default]
    Start,
    Level,
    Difficulty,
    Ai,
    Quit,
}

impl MenuChoice {
    const ORDER: [MenuChoice; 5] = [
        MenuChoice::Start,
        MenuChoice::Level,
        MenuChoice::Difficulty,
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
    models: Res<ModelLibrary>,
    high: Res<HighScore>,
    board: Res<crate::mechanics::leaderboard::Leaderboard>,
    level: Res<ChosenLevel>,
    difficulty: Res<Difficulty>,
) {
    let level = *level;
    *selection = MenuSelection::default();

    if models.has(PLAYER_MODEL) {
        let ship = spawn_model(&mut commands, &models, PLAYER_MODEL);
        commands.entity(ship).insert((
            MenuRoot,
            MenuShip,
            Transform::from_xyz(7.1, 0.75, 4.8)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, -0.25, 0.60, 0.16))
                .with_scale(Vec3::splat(4.55)),
        ));
    }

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
            root.spawn(Node {
                width: Val::Percent(100.0),
                max_width: Val::Px(560.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(20.0),
                ..default()
            })
            .with_children(|panel| {
                panel
                    .spawn((
                        Text::new("SPACE"),
                        TextFont {
                            font_size: FontSize::VMin(9.3),
                            ..default()
                        },
                        TextColor(TEXT),
                        LineHeight::RelativeToFont(0.91),
                    ))
                    .with_child((
                        TextSpan::new("\nSHOOTER"),
                        TextFont {
                            font_size: FontSize::VMin(9.3),
                            ..default()
                        },
                        TextColor(SAND),
                    ));
                panel.spawn((label(level_text(level, false), 21.0, TEXT), LevelName { button: false }));

                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        max_width: Val::Px(338.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(9.0),
                        margin: UiRect::top(Val::Px(8.0)),
                        ..default()
                    })
                    .with_children(|buttons| {
                        for (choice, title) in [
                            (MenuChoice::Start, "Start game".to_string()),
                            (MenuChoice::Level, level_text(level, true)),
                            (MenuChoice::Difficulty, difficulty_text(*difficulty, true)),
                            (MenuChoice::Ai, "AI pilot".to_string()),
                            (MenuChoice::Quit, "Quit".to_string()),
                        ] {
                            let mut button = buttons.spawn((
                                    Button,
                                    Hovered::default(),
                                    choice,
                                    Node {
                                        width: Val::Percent(100.0),
                                        min_height: Val::Px(52.0),
                                        border: UiRect::all(Val::Px(1.0)),
                                        padding: UiRect::horizontal(Val::Px(16.0)),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderColor::all(Color::srgba(0.95, 0.87, 0.75, 0.33)),
                                ));
                            button.observe(click_button);
                            if choice == MenuChoice::Level {
                                button.with_child((label(title, 19.0, TEXT), LevelName { button: true }));
                            } else if choice == MenuChoice::Difficulty {
                                button.with_child((label(title, 19.0, TEXT), DifficultyName { button: true }));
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
                        details.spawn(label("Enter / A to select   Left / Right to pick the level", 14.0, MUTED));
                    });

                panel.spawn(Node::default()).with_children(|table| {
                    super::leaderboard::spawn_table(table, &board, 5, None, 15.0);
                });
            });
        });
}

fn despawn_menu(mut commands: Commands, roots: Query<Entity, With<MenuRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

fn position_menu_ship(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut ships: Query<&mut Transform, With<MenuShip>>,
) {
    let (Ok(window), Ok(mut ship)) = (windows.single(), ships.single_mut()) else {
        return;
    };
    let landscape = ((window.width() / window.height().max(1.0) - 0.8) / 0.6).clamp(0.0, 1.0);
    let position = Vec3::new(6.65, 5.5, 4.8).lerp(Vec3::new(7.1, 0.75, 4.8), landscape);
    let scale = Vec3::splat(3.75 + 0.8 * landscape);
    if ship.translation != position || ship.scale != scale {
        ship.translation = position;
        ship.scale = scale;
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
    mut difficulty: ResMut<Difficulty>,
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
            MenuChoice::Difficulty => harder += 1,
            MenuChoice::Ai => ai.show(session.is_some()),
            MenuChoice::Quit => {
                exit.write(AppExit::Success);
            }
        }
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
        app.init_resource::<MenuSelection>()
            .init_resource::<ChosenLevel>()
            .add_systems(
                OnEnter(AppState::Menu),
                (reset_run, apply_chosen_level, spawn_menu, style_buttons).chain(),
            )
            .add_systems(OnExit(AppState::Menu), despawn_menu)
            .add_systems(
                Update,
                (position_menu_ship, (menu_input, style_buttons, show_chosen_level, show_difficulty).chain())
                    .run_if(in_state(AppState::Menu)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;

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
        assert_eq!(*app.world().resource::<ChosenLevel>(), ChosenLevel(0));
        assert_eq!(app.world().resource::<crate::level::data::LevelData>().name, "Desert");
    }

    #[test]
    fn menu_choices_wrap_both_ways() {
        assert_eq!(MenuChoice::Start.moved(-1), MenuChoice::Quit);
        assert_eq!(MenuChoice::Quit.moved(1), MenuChoice::Start);
        assert_eq!(MenuChoice::Start.moved(1), MenuChoice::Level);
        assert_eq!(ChosenLevel(0).moved(-1), ChosenLevel(LEVELS.len() - 1));
    }
}

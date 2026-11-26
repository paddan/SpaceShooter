//! The title screen uses the live desert and the Talon model behind the controls.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    text::LineHeight,
    ui_widgets::{Activate, Button},
    window::PrimaryWindow,
};

use crate::audio::SoundCue;
use crate::mechanics::lives::reset_run;
use crate::mechanics::score::HighScore;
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

#[derive(Component, Clone, Copy, PartialEq, Eq, Default)]
enum MenuChoice {
    #[default]
    Start,
    Quit,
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
) {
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
                panel.spawn(label("Desert campaign", 21.0, TEXT));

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
                            (MenuChoice::Start, "Start game"),
                            (MenuChoice::Quit, "Quit"),
                        ] {
                            buttons
                                .spawn((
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
                                ))
                                .with_child(label(title, 19.0, TEXT))
                                .observe(click_button);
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
                        details.spawn(label(format!("BEST SCORE  {:06}", high.0), 16.0, SAND));
                        details.spawn(label("Enter / A to select", 14.0, MUTED));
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

fn menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    hovered: Query<(&Hovered, &MenuChoice), Changed<Hovered>>,
    mut selection: ResMut<MenuSelection>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut sound: MessageWriter<SoundCue>,
) {
    for (hover, choice) in &hovered {
        if hover.get() {
            selection.active = *choice;
        }
    }

    if keys.any_just_pressed([
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::KeyW,
        KeyCode::KeyS,
        KeyCode::Tab,
    ]) || gamepads
        .iter()
        .any(|pad| pad.any_just_pressed([GamepadButton::DPadUp, GamepadButton::DPadDown]))
    {
        selection.active = match selection.active {
            MenuChoice::Start => MenuChoice::Quit,
            MenuChoice::Quit => MenuChoice::Start,
        };
    }

    let select = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
        || gamepads
            .iter()
            .any(|pad| pad.just_pressed(GamepadButton::South));
    if let Some(choice) = selection
        .clicked
        .take()
        .or_else(|| select.then_some(selection.active))
    {
        sound.write(SoundCue::Menu);
        match choice {
            MenuChoice::Start => next.set(AppState::Playing),
            MenuChoice::Quit => {
                exit.write(AppExit::Success);
            }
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
        app.init_resource::<MenuSelection>()
            .add_systems(
                OnEnter(AppState::Menu),
                (reset_run, spawn_menu, style_buttons).chain(),
            )
            .add_systems(OnExit(AppState::Menu), despawn_menu)
            .add_systems(
                Update,
                (position_menu_ship, (menu_input, style_buttons).chain())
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
}

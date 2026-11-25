//! Global game states and pause handling.

use bevy::input::gamepad::{GamepadConnection, GamepadConnectionEvent};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowFocused};
use leafwing_input_manager::prelude::ActionState;

use crate::input::Action;
use crate::player::Player;

/// Top-level states of the game.
#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Loading,
    Menu,
    Playing,
    Paused,
    GameOver,
    Victory,
}

/// Placeholder transition until level loading is implemented in Task 5.
pub fn loading_to_menu(mut next: ResMut<NextState<AppState>>) {
    next.set(AppState::Menu);
}

/// TEMPORARY (Task 16 replaces this with the real menu): a centred prompt so
/// the window is not empty before the game starts.
#[derive(Component)]
pub struct TempMenuUi;

pub fn spawn_temp_menu_ui(mut commands: Commands) {
    commands
        .spawn((
            TempMenuUi,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                ..default()
            },
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("SPACESHOOTER"),
                TextFont {
                    font_size: 48.0.into(),
                    ..default()
                },
                TextColor(Color::srgb(0.91, 0.71, 0.42)),
            ));
            parent.spawn((
                Text::new("Press Enter to start"),
                TextFont {
                    font_size: 22.0.into(),
                    ..default()
                },
                TextColor(Color::srgb(0.85, 0.85, 0.85)),
            ));
        });
}

pub fn despawn_temp_menu_ui(mut commands: Commands, ui: Query<Entity, With<TempMenuUi>>) {
    for entity in &ui {
        commands.entity(entity).despawn();
    }
}

/// TEMPORARY (Task 16 replaces this with the real menu): Enter starts the game
/// so the player and camera can be checked manually.
pub fn temporary_start_on_key(
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<AppState>>,
) {
    if keys.just_pressed(KeyCode::Enter) {
        info!("Starting game (temporary menu shortcut)");
        next.set(AppState::Playing);
    }
}

/// Locks the native cursor inside the focused game window.
pub fn capture_cursor(mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>) {
    for (mut window, mut cursor) in &mut windows {
        if !window.focused {
            continue;
        }
        // macOS freezes the pointer at its current position. If the run was
        // started with Enter from outside the window, move it in before
        // winit applies the lock.
        if window.cursor_position().is_none() {
            let center = Vec2::new(window.width(), window.height()) * 0.5;
            window.set_cursor_position(Some(center));
        }
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

/// Gives the pointer back to the desktop whenever gameplay is left.
pub fn release_cursor(mut windows: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    for mut cursor in &mut windows {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
}

/// Resolves pause input and automatic pauses before the fixed simulation.
pub fn update_pause(
    keyboard: Res<ButtonInput<KeyCode>>,
    players: Query<&ActionState<Action>, With<Player>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut focused: MessageReader<WindowFocused>,
    mut connections: MessageReader<GamepadConnectionEvent>,
    mut was_pressed: Local<bool>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
) {
    let pressed = keyboard.pressed(KeyCode::Escape)
        || players.iter().any(|state| state.pressed(&Action::Pause));
    let toggled = keyboard.just_pressed(KeyCode::Escape) || (pressed && !*was_pressed);
    *was_pressed = pressed;

    let lost_focus = focused.read().filter(|event| !event.focused).count() > 0;
    let disconnected = connections
        .read()
        .filter(|event| matches!(event.connection, GamepadConnection::Disconnected))
        .count()
        > 0;

    let can_play = !lost_focus && windows.iter().all(|window| window.focused);
    if matches!(
        *next,
        NextState::Pending(AppState::Playing) | NextState::PendingIfDifferent(AppState::Playing)
    ) && !can_play
    {
        next.set_if_different(AppState::Paused);
        return;
    }
    if !matches!(*next, NextState::Unchanged) {
        return;
    }

    match state.get() {
        AppState::Playing if toggled || !can_play || disconnected => next.set(AppState::Paused),
        AppState::Paused if toggled && can_play => next.set(AppState::Playing),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::message::Messages;
    use bevy::state::app::StatesPlugin;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.update();
        app
    }

    fn enter(app: &mut App, state: AppState) {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(state);
        app.update();
    }

    fn current(app: &App) -> AppState {
        *app.world().resource::<State<AppState>>().get()
    }

    #[test]
    fn escape_pauses_and_releases_the_cursor_even_without_a_ship() {
        let mut app = test_app();
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: true,
                    ..default()
                },
                PrimaryWindow,
                CursorOptions::default(),
            ))
            .id();
        enter(&mut app, AppState::Playing);
        let ship = app
            .world_mut()
            .query_filtered::<Entity, With<Player>>()
            .single(app.world())
            .unwrap();
        app.world_mut().despawn(ship);
        let cursor = app.world().get::<CursorOptions>(window).unwrap();
        assert_eq!(cursor.grab_mode, CursorGrabMode::Locked);
        assert!(!cursor.visible);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert_eq!(current(&app), AppState::Paused);
        let cursor = app.world().get::<CursorOptions>(window).unwrap();
        assert_eq!(cursor.grab_mode, CursorGrabMode::None);
        assert!(cursor.visible);

        app.update();
        assert_eq!(
            current(&app),
            AppState::Paused,
            "holding Escape keeps the game paused"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Escape);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert_eq!(current(&app), AppState::Playing);
        assert_eq!(
            app.world().get::<CursorOptions>(window).unwrap().grab_mode,
            CursorGrabMode::Locked
        );
    }

    #[test]
    fn terminal_states_release_the_cursor() {
        let mut app = test_app();
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: true,
                    ..default()
                },
                PrimaryWindow,
                CursorOptions::default(),
            ))
            .id();
        for outcome in [AppState::GameOver, AppState::Victory] {
            enter(&mut app, AppState::Playing);
            assert_eq!(
                app.world().get::<CursorOptions>(window).unwrap().grab_mode,
                CursorGrabMode::Locked
            );
            enter(&mut app, outcome);
            let cursor = app.world().get::<CursorOptions>(window).unwrap();
            assert_eq!(cursor.grab_mode, CursorGrabMode::None);
            assert!(cursor.visible);
        }
    }

    #[test]
    fn focus_lost_pauses() {
        let mut app = test_app();
        enter(&mut app, AppState::Playing);
        assert_eq!(current(&app), AppState::Playing);

        app.world_mut()
            .resource_mut::<Messages<WindowFocused>>()
            .write(WindowFocused {
                window: Entity::PLACEHOLDER,
                focused: false,
            });

        app.update();
        app.update();
        assert_eq!(current(&app), AppState::Paused);
    }

    #[test]
    fn focus_loss_blocks_a_pending_start_or_resume() {
        for before in [AppState::Menu, AppState::Paused] {
            let mut app = test_app();
            enter(&mut app, before);
            let world = app.world_mut();
            let window = world
                .spawn((
                    Window {
                        focused: false,
                        ..default()
                    },
                    PrimaryWindow,
                    CursorOptions::default(),
                ))
                .id();
            world
                .resource_mut::<NextState<AppState>>()
                .set(AppState::Playing);
            world.write_message(WindowFocused {
                window,
                focused: false,
            });

            app.update();

            assert_eq!(current(&app), AppState::Paused);
            let cursor = app.world().get::<CursorOptions>(window).unwrap();
            assert_eq!(cursor.grab_mode, CursorGrabMode::None);
            assert!(cursor.visible);
        }
    }

    #[test]
    fn gamepad_disconnect_pauses() {
        let mut app = test_app();
        enter(&mut app, AppState::Playing);
        assert_eq!(current(&app), AppState::Playing);

        app.world_mut()
            .resource_mut::<Messages<GamepadConnectionEvent>>()
            .write(GamepadConnectionEvent::new(
                Entity::PLACEHOLDER,
                GamepadConnection::Disconnected,
            ));

        app.update();
        app.update();
        assert_eq!(current(&app), AppState::Paused);
    }

    #[test]
    fn pause_action_toggles() {
        let mut app = test_app();
        enter(&mut app, AppState::Playing);
        assert_eq!(current(&app), AppState::Playing);

        // A bare action-state holder without an `InputMap`, so leafwing does
        // not overwrite the simulated press. The movement systems ignore it
        // because it has no `PlanePos`.
        let pause_holder = app
            .world_mut()
            .spawn((Player, ActionState::<Action>::default()))
            .id();

        let press = |app: &mut App, pressed: bool| {
            let mut entity = app.world_mut().entity_mut(pause_holder);
            let mut state = entity
                .get_mut::<ActionState<Action>>()
                .expect("pause holder has ActionState");
            if pressed {
                state.press(&Action::Pause);
            } else {
                state.release(&Action::Pause);
            }
        };

        press(&mut app, true);
        app.update();
        app.update();
        assert_eq!(current(&app), AppState::Paused);

        press(&mut app, false);
        app.update();

        press(&mut app, true);
        app.update();
        app.update();
        assert_eq!(current(&app), AppState::Playing);
    }
}

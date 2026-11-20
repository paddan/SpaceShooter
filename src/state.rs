//! Global game states and pause handling.

use bevy::input::gamepad::{GamepadConnection, GamepadConnectionEvent};
use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow, WindowFocused};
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

/// Hides the mouse cursor while playing.
///
/// The cursor is only hidden, never grabbed or confined, so the window keeps
/// behaving normally if the player alt-tabs away. Headless test apps have no
/// primary window, so the query is simply empty there.
pub fn hide_cursor(mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>) {
    for (_, mut cursor) in &mut windows {
        cursor.visible = false;
    }
}

/// Shows the mouse cursor again when gameplay is left.
pub fn show_cursor(mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>) {
    for (_, mut cursor) in &mut windows {
        cursor.visible = true;
    }
}

/// Pauses gameplay when the window loses focus, so the ship never drifts
/// through bullets while the game is not being watched.
pub fn pause_on_focus_lost(
    mut focused: MessageReader<WindowFocused>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
) {
    let playing = matches!(*state.get(), AppState::Playing);
    for event in focused.read() {
        if playing && !event.focused {
            next.set(AppState::Paused);
        }
    }
}

/// Pauses gameplay when a gamepad is unplugged mid-run.
pub fn pause_on_gamepad_disconnect(
    mut connections: MessageReader<GamepadConnectionEvent>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
) {
    let playing = matches!(*state.get(), AppState::Playing);
    for event in connections.read() {
        if playing && matches!(event.connection, GamepadConnection::Disconnected) {
            next.set(AppState::Paused);
        }
    }
}

/// Toggles between playing and paused on the Pause action.
///
/// Uses an explicit edge detector instead of `just_pressed` so it behaves the
/// same whether the action state is driven by leafwing or by tests.
pub fn pause_action_toggles(
    players: Query<&ActionState<Action>, With<Player>>,
    mut was_pressed: Local<bool>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
) {
    let pressed = players.iter().any(|state| state.pressed(&Action::Pause));
    if pressed && !*was_pressed {
        match state.get() {
            AppState::Playing => next.set(AppState::Paused),
            AppState::Paused => next.set(AppState::Playing),
            _ => {}
        }
    }
    *was_pressed = pressed;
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

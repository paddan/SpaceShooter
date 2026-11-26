//! Player input: the [`Action`] enum and its default keyboard/gamepad bindings.

use bevy::prelude::*;
use leafwing_input_manager::prelude::*;

/// Every gameplay action the player can perform.
#[derive(Actionlike, Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum Action {
    /// Direct, acceleration-free movement. Normalised by `step_player`.
    #[actionlike(DualAxis)]
    Move,
    Fire,
    Parry,
    Focus,
    Pause,
}

/// Keys bound to [`Action::Fire`].
pub const FIRE_KEYS: [KeyCode; 2] = [KeyCode::Space, KeyCode::KeyJ];
/// Mouse button bound to [`Action::Fire`].
pub const FIRE_MOUSE: MouseButton = MouseButton::Left;
/// Gamepad button bound to [`Action::Fire`].
pub const FIRE_PAD: GamepadButton = GamepadButton::South;
/// Keys bound to [`Action::Parry`].
pub const PARRY_KEYS: [KeyCode; 2] = [KeyCode::KeyK, KeyCode::ShiftRight];
/// Mouse button bound to [`Action::Parry`].
pub const PARRY_MOUSE: MouseButton = MouseButton::Right;
/// Gamepad buttons bound to [`Action::Parry`]: East and RB (gilrs
/// `RightTrigger`, the bumper).
pub const PARRY_PADS: [GamepadButton; 2] = [GamepadButton::East, GamepadButton::RightTrigger];

/// Default bindings, matching the controls table in the design spec.
///
/// Keyboard: WASD/arrows, Space/J, K/Right Shift, Left Shift, Esc.
/// Gamepad: left stick and D-pad, South, East/RB, LB/LT, Start.
pub fn default_input_map() -> InputMap<Action> {
    let mut map = InputMap::default();

    // Keyboard and mouse.
    for key in FIRE_KEYS {
        map.insert(Action::Fire, key);
    }
    for key in PARRY_KEYS {
        map.insert(Action::Parry, key);
    }
    map.insert(Action::Fire, FIRE_MOUSE)
        .insert(Action::Parry, PARRY_MOUSE)
        .insert(Action::Focus, KeyCode::ShiftLeft)
        .insert(Action::Pause, KeyCode::Escape);

    // Gamepad buttons.
    for pad in PARRY_PADS {
        map.insert(Action::Parry, pad);
    }
    map.insert(Action::Fire, FIRE_PAD)
        // LB (bumper) and LT (trigger).
        .insert(Action::Focus, GamepadButton::LeftTrigger)
        .insert(Action::Focus, GamepadButton::LeftTrigger2)
        .insert(Action::Pause, GamepadButton::Start);

    // Movement: both keyboard layouts, the D-pad, and the left stick.
    // Multiple dual-axis bindings for one action are summed, then normalised
    // by `step_player`, so any combination works.
    map.with_dual_axis(Action::Move, VirtualDPad::wasd())
        .with_dual_axis(Action::Move, VirtualDPad::arrow_keys())
        .with_dual_axis(Action::Move, VirtualDPad::dpad())
        .with_dual_axis(Action::Move, GamepadStick::LEFT)
}

/// Fire and parry input as the fixed simulation should see it.
///
/// Two input problems are handled here instead of in the gameplay systems:
///
/// - The action state only reports buttons still down at the end of a frame,
///   so a click whose press and release land in the same frame is lost. The
///   `*_tapped` flags remember a press until a fixed tick consumes it.
/// - On macOS, Bevy's continuous update loop receives mouse-button events
///   late: a quick click arrives only when the button is released. With
///   [`PollMouseHardware`] the mouse buttons are also read straight from the
///   system's hardware state every frame, which has no such delay.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct TriggerState {
    /// Fire is held this frame.
    pub fire_held: bool,
    /// A fire press that no fixed tick has consumed yet.
    pub fire_tapped: bool,
    /// A parry press that no fixed tick has consumed yet.
    pub parry_tapped: bool,
    hw_fire: bool,
    hw_parry: bool,
}

/// Reads the mouse buttons from the OS hardware state (macOS only). Inserted
/// by the game binary; headless tests leave it out so a real mouse never
/// affects them.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct PollMouseHardware;

#[cfg(target_os = "macos")]
mod hardware {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
    }

    /// `kCGEventSourceStateHIDSystemState`: the state of the hardware itself.
    const HID_SYSTEM_STATE: i32 = 1;

    /// Whether the left (0) or right (1) mouse button is down right now.
    pub fn button_down(button: u32) -> bool {
        // SAFETY: a pure query of the HID system state with valid constants.
        unsafe { CGEventSourceButtonState(HID_SYSTEM_STATE, button) }
    }
}

#[cfg(not(target_os = "macos"))]
mod hardware {
    pub fn button_down(_button: u32) -> bool {
        false
    }
}

/// Updates [`TriggerState`] from the action state, raw presses and, when
/// enabled, the hardware mouse buttons.
fn update_triggers(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    gamepads: Query<&Gamepad>,
    players: Query<&ActionState<Action>, With<crate::player::Player>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    poll: Option<Res<PollMouseHardware>>,
    mut triggers: ResMut<TriggerState>,
) {
    let mouse_pressed = |button| mouse.as_ref().is_some_and(|mouse| mouse.just_pressed(button));
    let focused = windows.iter().any(|window| window.focused);
    let (hw_fire, hw_parry) = if poll.is_some() && focused {
        (hardware::button_down(0), hardware::button_down(1))
    } else {
        (false, false)
    };

    if keys.any_just_pressed(FIRE_KEYS)
        || mouse_pressed(FIRE_MOUSE)
        || gamepads.iter().any(|pad| pad.just_pressed(FIRE_PAD))
        || (hw_fire && !triggers.hw_fire)
    {
        triggers.fire_tapped = true;
    }
    if keys.any_just_pressed(PARRY_KEYS)
        || mouse_pressed(PARRY_MOUSE)
        || gamepads.iter().any(|pad| pad.any_just_pressed(PARRY_PADS))
        || (hw_parry && !triggers.hw_parry)
    {
        triggers.parry_tapped = true;
    }
    triggers.hw_fire = hw_fire;
    triggers.hw_parry = hw_parry;
    triggers.fire_held =
        hw_fire || players.iter().any(|actions| actions.pressed(&Action::Fire));
}

/// Drops presses left over when gameplay is left, so none fires on return.
fn clear_triggers(mut triggers: ResMut<TriggerState>) {
    *triggers = TriggerState::default();
}

/// Installs the leafwing input manager for [`Action`] and the trigger state.
pub struct PlayerInputPlugin;

impl Plugin for PlayerInputPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(InputManagerPlugin::<Action>::default())
            .init_resource::<TriggerState>()
            .add_systems(
                PreUpdate,
                update_triggers
                    .after(leafwing_input_manager::plugin::InputManagerSystem::Update)
                    .run_if(in_state(crate::state::AppState::Playing)),
            )
            .add_systems(OnExit(crate::state::AppState::Playing), clear_triggers);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_has_keyboard_and_gamepad_bindings() {
        let map = default_input_map();
        let dual_axes = map.get_dual_axislike(&Action::Move).unwrap();
        // WASD, arrow keys, D-pad and left stick.
        assert_eq!(dual_axes.len(), 4);
    }

    #[test]
    fn right_mouse_button_is_bound_to_parry() {
        let map = default_input_map();
        let right_click: Box<dyn Buttonlike> = Box::new(MouseButton::Right);
        assert!(map.get_buttonlike(&Action::Parry).unwrap().contains(&right_click));
    }

    #[test]
    fn action_kinds_are_as_declared() {
        assert_eq!(
            Action::Move.input_control_kind(),
            InputControlKind::DualAxis
        );
        assert_eq!(Action::Fire.input_control_kind(), InputControlKind::Button);
        assert_eq!(Action::Pause.input_control_kind(), InputControlKind::Button);
    }
}

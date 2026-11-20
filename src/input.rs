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

/// Default bindings, matching the controls table in the design spec.
///
/// Keyboard: WASD/arrows, Space/J, K/Right Shift, Left Shift, Esc.
/// Gamepad: left stick and D-pad, South, East/RB, LB/LT, Start.
pub fn default_input_map() -> InputMap<Action> {
    let mut map = InputMap::default();

    // Keyboard (and left mouse button for the mouse-control scheme).
    map.insert(Action::Fire, KeyCode::Space)
        .insert(Action::Fire, KeyCode::KeyJ)
        .insert(Action::Fire, MouseButton::Left)
        .insert(Action::Parry, KeyCode::KeyK)
        .insert(Action::Parry, KeyCode::ShiftRight)
        .insert(Action::Focus, KeyCode::ShiftLeft)
        .insert(Action::Pause, KeyCode::Escape);

    // Gamepad buttons.
    map.insert(Action::Fire, GamepadButton::South)
        .insert(Action::Parry, GamepadButton::East)
        // RB (gilrs `RightTrigger`, the bumper).
        .insert(Action::Parry, GamepadButton::RightTrigger)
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

/// Installs the leafwing input manager for [`Action`].
pub struct PlayerInputPlugin;

impl Plugin for PlayerInputPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(InputManagerPlugin::<Action>::default());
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
    fn action_kinds_are_as_declared() {
        assert_eq!(
            Action::Move.input_control_kind(),
            InputControlKind::DualAxis
        );
        assert_eq!(Action::Fire.input_control_kind(), InputControlKind::Button);
        assert_eq!(Action::Pause.input_control_kind(), InputControlKind::Button);
    }
}

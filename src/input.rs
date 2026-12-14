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

/// Consume scroll once per rendered frame, before the fixed firing ticks.
/// Keep fractional trackpad movement separate for the two selectors.
#[derive(Resource, Default)]
struct LoadoutScroll([f32; 2]);

fn switch_loadout(
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Option<Res<bevy::input::mouse::AccumulatedMouseScroll>>,
    mut pending: ResMut<LoadoutScroll>,
    mut weapon: ResMut<crate::combat::weapons::WeaponLevel>,
    mut perks: ResMut<crate::mechanics::perks::Perks>,
) {
    use bevy::input::mouse::MouseScrollUnit;
    let mut steps = [
        i32::from(keys.just_pressed(KeyCode::KeyE)) - i32::from(keys.just_pressed(KeyCode::KeyQ)),
        i32::from(keys.just_pressed(KeyCode::KeyX)) - i32::from(keys.just_pressed(KeyCode::KeyZ)),
    ];
    if let Some(scroll) = scroll {
        let slot = usize::from(keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]));
        let delta = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 60.,
        };
        let remainder = &mut pending.0[slot];
        if delta * *remainder < 0. {
            *remainder = 0.;
        }
        *remainder += delta;
        steps[slot] += remainder.trunc() as i32;
        *remainder = remainder.fract();
    }
    if steps[0] != 0 {
        weapon.cycle(steps[0]);
    }
    if steps[1] != 0 {
        perks.cycle(steps[1]);
    }
}

/// Drops presses left over when gameplay is left, so none fires on return.
fn clear_triggers(mut triggers: ResMut<TriggerState>, mut scroll: ResMut<LoadoutScroll>) {
    *scroll = default();
    *triggers = TriggerState::default();
}

/// Installs the leafwing input manager for [`Action`] and the trigger state.
pub struct PlayerInputPlugin;

impl Plugin for PlayerInputPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(InputManagerPlugin::<Action>::default())
            .init_resource::<TriggerState>()
            .init_resource::<LoadoutScroll>()
            .add_systems(
                PreUpdate,
                (update_triggers, switch_loadout)
                    .after(bevy::input::InputSystems)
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
    fn wheel_switches_only_the_selected_slots_once_per_frame() {
        use bevy::input::{mouse::{MouseScrollUnit, MouseWheel}, touch::TouchPhase};
        use bevy::state::app::StatesPlugin;
        use crate::{combat::weapons::{WeaponHeat, WeaponLevel}, mechanics::perks::{Perk, Perks}, state::AppState};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
        app.update();
        let world = app.world_mut();
        world.insert_resource(WeaponLevel::new(6));
        world.resource_mut::<WeaponHeat>().value = 0.6;
        world.resource_mut::<Perks>().take(Perk::HeavyRounds);
        world.resource_mut::<Perks>().take(Perk::Seekers);
        let scroll = |world: &mut World, unit, y| {
            world.write_message(MouseWheel {
                unit, x: 0., y, window: Entity::PLACEHOLDER, phase: TouchPhase::Moved,
            });
            world.run_schedule(PreUpdate);
        };
        scroll(world, MouseScrollUnit::Line, 1.);
        assert_eq!(world.resource::<WeaponLevel>().pair_number(), 1);
        world.run_schedule(PreUpdate);
        assert_eq!(world.resource::<WeaponLevel>().pair_number(), 1);
        scroll(world, MouseScrollUnit::Pixel, -30.);
        assert_eq!(world.resource::<WeaponLevel>().pair_number(), 1);
        scroll(world, MouseScrollUnit::Pixel, -30.);
        assert_eq!(world.resource::<WeaponLevel>().pair_number(), 10);
        assert_eq!(world.resource::<Perks>().active(), Some(Perk::Seekers));
        world.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ControlLeft);
        scroll(world, MouseScrollUnit::Line, -1.);
        assert_eq!(world.resource::<Perks>().active(), Some(Perk::HeavyRounds));
        assert_eq!(world.resource::<WeaponLevel>().pair_number(), 10);
        assert_eq!(world.resource::<WeaponHeat>().value, 0.6);
        world.resource_mut::<NextState<AppState>>().set(AppState::Paused);
        world.run_schedule(StateTransition);
        scroll(world, MouseScrollUnit::Line, 1.);
        assert_eq!(world.resource::<Perks>().active(), Some(Perk::HeavyRounds));
    }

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

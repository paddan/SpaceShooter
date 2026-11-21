//! The player: direct movement, focus mode and temporary visuals.

use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::time::Fixed;
use bevy::window::PrimaryWindow;
use leafwing_input_manager::prelude::ActionState;

use crate::core::{Collider, Depth, GameSet, InPlane, PLAY_HALF_H, PLAY_HALF_W, PlanePos};
use crate::input::{Action, default_input_map};
use crate::mechanics::lives::RespawnState;
use crate::render::materials::{GameplayMaterials, HITBOX_DOT_RADIUS};
use crate::render::models::{ModelLibrary, PLAYER_MODEL, spawn_model};
use crate::state::AppState;

/// Marker component for the player ship.
#[derive(Component)]
pub struct Player;

/// Marker for the white focus-mode hitbox dot child.
#[derive(Component)]
pub struct PlayerHitbox;

/// Tunable player movement values.
#[derive(Resource, Debug, Clone, Copy)]
pub struct PlayerConfig {
    /// Movement speed in world units per second.
    pub speed: f32,
    /// Movement speed while focus mode is held.
    pub focus_speed: f32,
    /// Radius of the player's hitbox.
    pub hitbox_radius: f32,
    /// How far from the playfield edge the ship centre may travel.
    pub edge_margin: f32,
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            speed: 11.0,
            focus_speed: 5.0,
            hitbox_radius: 0.15,
            edge_margin: 0.5,
        }
    }
}

/// Whether focus mode is currently held. Used by the HUD and rendering.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FocusActive(pub bool);

/// Moves the player by one fixed step. Pure, so it can be unit tested.
///
/// There is no acceleration or inertia: the full speed applies on the first
/// tick and dropping the input stops the ship immediately.
pub fn step_player(pos: Vec2, input: Vec2, focus: bool, dt: f32, cfg: &PlayerConfig) -> Vec2 {
    let direction = if input.length_squared() > 1.0 {
        input.normalize()
    } else {
        input
    };
    let speed = if focus { cfg.focus_speed } else { cfg.speed };
    let limit = Vec2::new(
        PLAY_HALF_W - cfg.edge_margin,
        PLAY_HALF_H - cfg.edge_margin,
    );
    (pos + direction * speed * dt).clamp(-limit, limit)
}

/// Spawns the player with all gameplay components at `pos`.
pub fn spawn_player(commands: &mut Commands, pos: Vec2) -> Entity {
    commands
        .spawn((
            Player,
            PlanePos::new(pos),
            Collider {
                radius: PlayerConfig::default().hitbox_radius,
            },
            InPlane,
            Depth(0.0),
            ActionState::<Action>::default(),
            default_input_map(),
            Transform::from_xyz(pos.x, pos.y, 0.0),
        ))
        .id()
}

/// Moves the player from the current action state each fixed tick.
fn move_player(
    time: Res<Time<Fixed>>,
    cfg: Res<PlayerConfig>,
    mut players: Query<(&ActionState<Action>, &mut PlanePos), With<Player>>,
) {
    let dt = time.delta_secs();
    for (actions, mut pos) in &mut players {
        let input = actions.clamped_axis_pair(&Action::Move);
        let focus = actions.pressed(&Action::Focus);
        let next = step_player(pos.curr, input, focus, dt, &cfg);
        pos.set(next);
    }
}

/// How far (in logical pixels) the mouse must travel before mouse control
/// takes over, so a bumped desk does not move the ship.
pub const MOUSE_ACTIVATION_PX: f32 = 40.0;
/// How long mouse control stays active after the last mouse movement.
pub const MOUSE_ACTIVE_SECS: f32 = 2.0;

/// Moves the ship one fixed step towards a mouse `target`.
///
/// The ship never moves faster than the keyboard speed (or the focus speed
/// while focus is held), so the mouse cannot teleport through bullets.
pub fn mouse_step(pos: Vec2, target: Vec2, focus: bool, dt: f32, cfg: &PlayerConfig) -> Vec2 {
    let speed = if focus { cfg.focus_speed } else { cfg.speed };
    let max_step = speed * dt;
    if max_step <= 0.0 {
        return pos;
    }
    let input = ((target - pos) / max_step).clamp_length_max(1.0);
    step_player(pos, input, focus, dt, cfg)
}

/// Mouse activation state for [`mouse_controls_player`].
#[derive(Default)]
struct MouseControl {
    /// Seconds of mouse control left.
    active: f32,
    /// Mouse travel accumulated while inactive, in logical pixels.
    travel: f32,
}

/// Mouse control: once the mouse has clearly moved and no keyboard/gamepad
/// direction is held, the ship steers towards the cursor at its normal speed.
/// This is an addition to the keyboard and gamepad schemes, requested in
/// playtesting; it stays inactive for keyboard-only and gamepad players.
fn mouse_controls_player(
    time: Res<Time<Fixed>>,
    mut motion: MessageReader<MouseMotion>,
    mut state: Local<MouseControl>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    cfg: Res<PlayerConfig>,
    mut players: Query<(&ActionState<Action>, &mut PlanePos), With<Player>>,
) {
    let dt = time.delta_secs();
    let moved: f32 = motion.read().map(|m| m.delta.length()).sum();

    // A held keyboard/gamepad direction always hands control back.
    let keyboard_held = players
        .iter()
        .any(|(actions, _)| actions.clamped_axis_pair(&Action::Move).length_squared() > 0.0);
    if keyboard_held {
        *state = MouseControl::default();
        return;
    }

    if moved > 0.0 {
        if state.active > 0.0 {
            state.active = MOUSE_ACTIVE_SECS;
        } else {
            state.travel += moved;
            if state.travel >= MOUSE_ACTIVATION_PX {
                state.active = MOUSE_ACTIVE_SECS;
                state.travel = 0.0;
            }
        }
    } else {
        state.active = (state.active - dt).max(0.0);
        if state.active <= 0.0 {
            // Small bumps far apart never add up to an activation.
            state.travel = (state.travel - MOUSE_ACTIVATION_PX * dt).max(0.0);
        }
    }
    if state.active <= 0.0 {
        return;
    }

    let Some(window) = windows.iter().next() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let Some((camera, camera_transform)) = cameras.iter().next() else {
        return;
    };

    let Ok(ray) = camera.viewport_to_world(camera_transform, cursor) else {
        return;
    };
    if ray.direction.z.abs() < f32::EPSILON {
        return;
    }
    let t = -ray.origin.z / ray.direction.z;
    if t <= 0.0 {
        return;
    }
    let world = ray.origin + ray.direction.as_vec3() * t;

    let limit = Vec2::new(
        PLAY_HALF_W - cfg.edge_margin,
        PLAY_HALF_H - cfg.edge_margin,
    );
    let target = Vec2::new(world.x, world.y).clamp(-limit, limit);

    for (actions, mut pos) in &mut players {
        let focus = actions.pressed(&Action::Focus);
        let next = mouse_step(pos.curr, target, focus, dt, &cfg);
        // `move_player` already stepped this tick with no input, so keep its
        // `prev` (the position before this tick) for interpolation.
        pos.curr = next;
    }
}

/// Publishes the focus-mode state for rendering and HUD use.
fn update_focus(
    players: Query<&ActionState<Action>, With<Player>>,
    mut focus: ResMut<FocusActive>,
) {
    focus.0 = players.iter().any(|state| state.pressed(&Action::Focus));
}

/// Spawns the player at the start position when gameplay begins, unless one
/// already exists (pausing and resuming must not reset the ship).
///
/// While the ship is down after a hit there is no player entity, but
/// `mechanics::lives` is about to respawn it; spawning here too would leave
/// two ships after a pause in that window.
fn ensure_player(
    mut commands: Commands,
    existing: Query<(), With<Player>>,
    respawn: Option<Res<RespawnState>>,
) {
    if !existing.is_empty() || respawn.is_some_and(|state| state.remaining.is_some()) {
        return;
    }

    spawn_player(&mut commands, Vec2::new(-10.0, 0.0));
}

/// Attaches the ship model and the focus hitbox to a newly spawned player.
///
/// Runs on `Added<Player>` so both the initial spawn and the respawn path in
/// `mechanics::lives` get the same visuals. Without a loaded model the ship
/// falls back to a small capsule; without asset resources everything is
/// skipped, which keeps the headless tests panic-free.
fn attach_player_visuals(
    mut commands: Commands,
    players: Query<Entity, Added<Player>>,
    models: Option<Res<ModelLibrary>>,
    materials: Option<Res<GameplayMaterials>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
) {
    for entity in &players {
        let ship = if let Some(lib) = models.as_deref().filter(|lib| lib.has(PLAYER_MODEL)) {
            let ship = spawn_model(&mut commands, lib, PLAYER_MODEL);
            commands.entity(ship).insert(Transform::IDENTITY);
            Some(ship)
        } else if let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_ref()) {
            Some(
                commands
                    .spawn((
                        Mesh3d(meshes.add(Capsule3d::new(0.3, 0.9))),
                        MeshMaterial3d(materials.player.clone()),
                        // Capsules point along Y; the ship flies along +X.
                        Transform::from_rotation(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2)),
                    ))
                    .id(),
            )
        } else {
            None
        };

        if let Some(ship) = ship {
            commands.entity(entity).add_child(ship);
        }

        if let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_ref()) {
            let hitbox = commands
                .spawn((
                    PlayerHitbox,
                    Mesh3d(meshes.add(Sphere::new(HITBOX_DOT_RADIUS))),
                    MeshMaterial3d(materials.hitbox.clone()),
                    Transform::from_xyz(0.0, 0.0, 0.1),
                    Visibility::Hidden,
                ))
                .id();
            commands.entity(entity).add_child(hitbox);
        }
    }
}

/// Shows the white hitbox dot only while focus mode is held.
fn update_hitbox_visibility(
    focus: Res<FocusActive>,
    mut hitboxes: Query<&mut Visibility, With<PlayerHitbox>>,
) {
    let target = if focus.0 {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut visibility in &mut hitboxes {
        if *visibility != target {
            *visibility = target;
        }
    }
}

/// Wires up player resources, spawn logic and the movement systems.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerConfig>()
            .init_resource::<FocusActive>()
            .add_systems(OnEnter(AppState::Playing), ensure_player)
            .add_systems(
                Update,
                (attach_player_visuals, update_hitbox_visibility),
            )
            .add_systems(
                FixedUpdate,
                (
                    update_focus.in_set(GameSet::Input),
                    (move_player, mouse_controls_player)
                        .chain()
                        .in_set(GameSet::Movement),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use leafwing_input_manager::prelude::InputMap;

    #[test]
    fn moves_instantly_full_speed() {
        let c = PlayerConfig::default();
        assert_eq!(
            step_player(Vec2::ZERO, Vec2::X, false, 0.5, &c),
            Vec2::new(5.5, 0.0)
        );
    }

    #[test]
    fn stops_instantly() {
        let c = PlayerConfig::default();
        assert_eq!(step_player(Vec2::ONE, Vec2::ZERO, false, 0.1, &c), Vec2::ONE);
    }

    #[test]
    fn focus_is_slower() {
        let c = PlayerConfig::default();
        assert_eq!(step_player(Vec2::ZERO, Vec2::X, true, 1.0, &c).x, 5.0);
    }

    #[test]
    fn diagonal_normalized() {
        let c = PlayerConfig::default();
        // Half a second keeps the diagonal inside the playfield: a full second
        // would be clamped at the top edge, hiding the normalisation.
        let moved = step_player(Vec2::ZERO, Vec2::ONE, false, 0.5, &c);
        assert!((moved.length() - 5.5).abs() < 1e-4, "{moved:?}");
    }

    #[test]
    fn clamped_to_playfield() {
        let c = PlayerConfig::default();
        assert_eq!(
            step_player(Vec2::new(15.4, 0.0), Vec2::X, false, 1.0, &c).x,
            15.5
        );
    }

    #[test]
    fn mouse_step_is_speed_limited() {
        let c = PlayerConfig::default();
        let dt = 1.0 / 120.0;
        let next = mouse_step(Vec2::ZERO, Vec2::new(10.0, 0.0), false, dt, &c);
        assert!((next.x - c.speed * dt).abs() < 1e-5, "{next:?}");
        let focused = mouse_step(Vec2::ZERO, Vec2::new(10.0, 0.0), true, dt, &c);
        assert!((focused.x - c.focus_speed * dt).abs() < 1e-5, "{focused:?}");
    }

    #[test]
    fn mouse_step_lands_on_close_target() {
        let c = PlayerConfig::default();
        let target = Vec2::new(0.01, -0.02);
        let next = mouse_step(Vec2::ZERO, target, false, 1.0 / 120.0, &c);
        assert!((next - target).length() < 1e-5, "{next:?}");
    }

    #[test]
    fn hitbox_is_hidden_unless_focus() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<FocusActive>()
            .add_systems(Update, update_hitbox_visibility);

        let hitbox = app
            .world_mut()
            .spawn((PlayerHitbox, Visibility::Visible))
            .id();

        app.update();
        assert_eq!(
            *app.world().entity(hitbox).get::<Visibility>().unwrap(),
            Visibility::Hidden,
            "the hitbox dot is hidden without focus mode"
        );

        app.world_mut().resource_mut::<FocusActive>().0 = true;
        app.update();
        assert_eq!(
            *app.world().entity(hitbox).get::<Visibility>().unwrap(),
            Visibility::Visible,
            "the hitbox dot shows while focus mode is held"
        );
    }

    #[test]
    fn spawns_with_core_components() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let entity = app
            .world_mut()
            .run_system_once(move |mut commands: Commands| {
                spawn_player(&mut commands, Vec2::new(-10.0, 0.0))
            })
            .unwrap();
        let entity_ref = app.world().entity(entity);
        assert!(entity_ref.contains::<Player>());
        assert!(entity_ref.contains::<PlanePos>());
        assert!(entity_ref.contains::<Collider>());
        assert!(entity_ref.contains::<InPlane>());
        assert!(entity_ref.contains::<ActionState<Action>>());
        assert!(entity_ref.contains::<InputMap<Action>>());
    }
}

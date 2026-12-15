//! The player: direct movement, focus mode and temporary visuals.

use bevy::input::mouse::MouseMotion;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::time::Fixed;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use leafwing_input_manager::prelude::ActionState;

use crate::core::{Collider, Depth, GameSet, InPlane, PLAY_HALF_H, PLAY_HALF_W, PlanePos};
use crate::input::{Action, default_input_map};
use crate::mechanics::graze::GRAZE_RADIUS;
use crate::mechanics::lives::RespawnState;
use crate::mechanics::wingmen::{Wingman, WINGMAN_MODEL_SCALE};
use crate::render::materials::{GameplayMaterials, HITBOX_DOT_RADIUS};
use crate::fleet::Ship;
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
    /// Top speed when steering with the mouse. Higher than `speed` so the
    /// ship keeps up with the hand, but still below one collision diameter
    /// per fixed tick so it cannot skip over bullets.
    pub mouse_speed: f32,
    /// Top mouse steering speed while focus mode is held.
    pub mouse_focus_speed: f32,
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
            mouse_speed: 36.0,
            mouse_focus_speed: 12.0,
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
            crate::render::ground_dust::KicksUpDust::new(crate::render::ground_dust::DustMode::Hover),
            Transform::from_xyz(pos.x, pos.y, 0.0),
        ))
        .id()
}

/// Moves the player from the current action state each fixed tick.
fn move_player(
    ship: Option<Res<Ship>>,
    time: Res<Time<Fixed>>,
    cfg: Res<PlayerConfig>,
    mut players: Query<(&ActionState<Action>, &mut PlanePos), With<Player>>,
) {
    let dt = time.delta_secs();
    let cfg = ship.as_deref().copied().unwrap_or_default().flight(*cfg);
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

/// How far (in world units) the locked virtual pointer may run ahead of
/// the ship. Without this leash a fast flick builds up a backlog the ship
/// keeps chasing after the hand has stopped or turned, which reads as lag.
pub const MOUSE_LEASH: f32 = 1.0;

/// Moves the ship one fixed step towards a mouse `target`.
///
/// The step is capped at [`PlayerConfig::mouse_speed`] (or
/// [`PlayerConfig::mouse_focus_speed`] while focus is held), so the mouse
/// cannot teleport through bullets.
pub fn mouse_step(pos: Vec2, target: Vec2, focus: bool, dt: f32, cfg: &PlayerConfig) -> Vec2 {
    let speed = if focus { cfg.mouse_focus_speed } else { cfg.mouse_speed };
    let max_step = speed * dt;
    if max_step <= 0.0 {
        return pos;
    }
    let limit = Vec2::new(
        PLAY_HALF_W - cfg.edge_margin,
        PLAY_HALF_H - cfg.edge_margin,
    );
    (pos + (target - pos).clamp_length_max(max_step)).clamp(-limit, limit)
}

/// Accumulates motion between render frames and fixed movement ticks.
#[derive(Default, Resource)]
struct MouseControl {
    delta: Vec2,
    travel_this_tick: f32,
    activation_travel: f32,
    active: bool,
    target: Option<Vec2>,
}

fn sample_mouse_motion(
    mut motion: MessageReader<MouseMotion>,
    app_state: Res<State<AppState>>,
    mut mouse: ResMut<MouseControl>,
) {
    if *app_state.get() != AppState::Playing {
        motion.clear();
        return;
    }
    for event in motion.read() {
        mouse.delta += event.delta;
        mouse.travel_this_tick += event.delta.length();
    }
}

fn reset_mouse_control(mut mouse: ResMut<MouseControl>) {
    *mouse = MouseControl::default();
}

fn cursor_to_playfield(camera: &Camera, transform: &GlobalTransform, cursor: Vec2) -> Option<Vec2> {
    let ray = camera.viewport_to_world(transform, cursor).ok()?;
    let t = -ray.origin.z / ray.direction.z;
    (t.is_finite() && t > 0.0).then(|| (ray.origin + ray.direction.as_vec3() * t).truncate())
}

/// Steers towards a virtual pointer driven by relative motion while locked.
/// The target stays on the playfield so motion past the edge is discarded.
fn mouse_controls_player(
    ship: Option<Res<Ship>>,
    session: Option<Res<crate::playtest::Session>>,
    time: Res<Time<Fixed>>,
    mut state: ResMut<MouseControl>,
    windows: Query<(&Window, &CursorOptions), With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    cfg: Res<PlayerConfig>,
    mut players: Query<(&ActionState<Action>, &mut PlanePos), With<Player>>,
) {
    if session.is_some() {
        return;
    }
    let state = &mut *state;
    let delta = std::mem::take(&mut state.delta);
    let traveled = std::mem::take(&mut state.travel_this_tick);
    let (Ok((window, cursor)), Ok((camera, transform)), Ok((actions, mut pos))) =
        (windows.single(), cameras.single(), players.single_mut())
    else {
        *state = MouseControl::default();
        return;
    };

    if !window.focused || actions.clamped_axis_pair(&Action::Move).length_squared() > 0.0 {
        *state = MouseControl::default();
        return;
    }

    let dt = time.delta_secs();
    if !state.active {
        let travel = if traveled > 0.0 {
            traveled
        } else {
            -MOUSE_ACTIVATION_PX * dt
        };
        state.activation_travel = (state.activation_travel + travel).max(0.0);
        state.active = state.activation_travel >= MOUSE_ACTIVATION_PX;
        if state.activation_travel == 0.0 {
            state.target = None;
        }
    }

    let limit = Vec2::new(PLAY_HALF_W - cfg.edge_margin, PLAY_HALF_H - cfg.edge_margin);
    let target = if cursor.grab_mode == CursorGrabMode::Locked {
        let anchor = state.target.unwrap_or(pos.curr).clamp(-limit, limit);
        let target = if delta == Vec2::ZERO {
            anchor
        } else {
            let (Some(bounds), Ok(viewport)) = (
                camera.logical_viewport_rect(),
                camera.world_to_viewport(transform, anchor.extend(0.0)),
            ) else {
                return;
            };
            let scale = crate::render::graphics::window_to_viewport(camera, window);
            let cursor = (viewport + delta * scale).clamp(bounds.min, bounds.max);
            cursor_to_playfield(camera, transform, cursor)
                .map_or(anchor, |target| target.clamp(-limit, limit))
        };
        // Leash the pointer to the ship so a backlog never builds up.
        (pos.curr + (target - pos.curr).clamp_length_max(MOUSE_LEASH)).clamp(-limit, limit)
    } else {
        let scale = crate::render::graphics::window_to_viewport(camera, window);
        let Some(target) = window
            .cursor_position()
            .and_then(|cursor| cursor_to_playfield(camera, transform, cursor * scale))
        else {
            return;
        };
        target.clamp(-limit, limit)
    };
    state.target = Some(target);

    if state.active {
        // Keep `prev` from `move_player` for render interpolation.
        let cfg = ship.as_deref().copied().unwrap_or_default().flight(*cfg);
        pos.curr = mouse_step(pos.curr, target, actions.pressed(&Action::Focus), dt, &cfg);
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

/// The ship and the hangar share a transparent illustration. Keep the focus
/// marker on the player root so banking never moves the collision centre.
#[derive(Component)]
struct Airframe;

fn bank_ship(
    time: Res<Time>,
    ships: Query<&PlanePos>,
    mut frames: Query<(&ChildOf, &mut Transform), With<Airframe>>,
) {
    for (parent, mut frame) in &mut frames {
        if let Ok(pos) = ships.get(parent.parent()) {
            let tilt = ((pos.curr.y - pos.prev.y) * 1.65).clamp(-0.2, 0.2);
            frame.rotation = frame.rotation.slerp(Quat::from_rotation_z(tilt), 1. - (-12. * time.delta_secs()).exp());
        }
    }
}

fn attach_ship_visuals(
    mut commands: Commands,
    ships: Query<(Entity, Has<Wingman>), Or<(Added<Player>, Added<Wingman>)>>,
    ship: Res<Ship>,
    server: Option<Res<AssetServer>>,
    mut surfaces: Option<ResMut<Assets<StandardMaterial>>>,
    materials: Option<Res<GameplayMaterials>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
) {
    for (entity, wingman) in &ships {
        let scale = if wingman { WINGMAN_MODEL_SCALE } else { 1. };
        if let (Some(server), Some(surfaces), Some(meshes)) = (&server, surfaces.as_mut(), meshes.as_mut()) {
            let material = surfaces.add(StandardMaterial {
                base_color_texture: Some(ship.image(Some(server))),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                fog_enabled: false,
                ..default()
            });
            commands.entity(entity).with_child((
                Airframe,
                Mesh3d(meshes.add(Rectangle::new(2.48, 1.39))),
                MeshMaterial3d(material),
                NotShadowCaster,
                Transform::from_scale(Vec3::splat(scale)),
            ));
        }

        if wingman {
            continue;
        }
        if let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_ref()) {
            commands.entity(entity).with_children(|player| {
                player.spawn((
                    PlayerHitbox,
                    Mesh3d(meshes.add(Sphere::new(HITBOX_DOT_RADIUS))),
                    MeshMaterial3d(materials.hitbox.clone()),
                    Transform::from_xyz(0.0, 0.0, 0.28),
                    Visibility::Hidden,
                    NotShadowCaster,
                )).with_children(|focus| {
                    focus.spawn((
                        Mesh3d(meshes.add(Annulus::new(GRAZE_RADIUS - 0.034, GRAZE_RADIUS))),
                        MeshMaterial3d(materials.graze_ring.clone()),
                        Transform::from_xyz(0.0, 0.0, 0.1),
                        NotShadowCaster,
                    ));
                });
            });
        }
    }
}

/// Shows the white hitbox dot and outer graze ring while focus is held.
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
        app.init_resource::<Ship>()
            .init_resource::<PlayerConfig>()
            .init_resource::<FocusActive>()
            .init_resource::<MouseControl>()
            .add_systems(
                PreUpdate,
                sample_mouse_motion.after(bevy::input::InputSystems),
            )
            .add_systems(OnExit(AppState::Playing), reset_mouse_control)
            .add_systems(OnEnter(AppState::Playing), ensure_player)
            .add_systems(
                Update,
                (attach_ship_visuals, bank_ship, update_hitbox_visibility),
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
        assert!((next.x - c.mouse_speed * dt).abs() < 1e-5, "{next:?}");
        let focused = mouse_step(Vec2::ZERO, Vec2::new(10.0, 0.0), true, dt, &c);
        assert!((focused.x - c.mouse_focus_speed * dt).abs() < 1e-5, "{focused:?}");
    }

    #[test]
    fn mouse_step_cannot_skip_a_bullet() {
        // One tick must stay shorter than the smallest player+bullet overlap.
        let c = PlayerConfig::default();
        let step = c.mouse_speed / crate::core::FIXED_HZ as f32;
        let smallest_overlap = 2.0 * (c.hitbox_radius + crate::combat::weapons::BULLET_RADIUS);
        assert!(step < smallest_overlap, "{step} >= {smallest_overlap}");
    }

    #[test]
    fn mouse_step_lands_on_close_target() {
        let c = PlayerConfig::default();
        let target = Vec2::new(0.01, -0.02);
        let next = mouse_step(Vec2::ZERO, target, false, 1.0 / 120.0, &c);
        assert!((next - target).length() < 1e-5, "{next:?}");
    }

    #[test]
    fn locked_cursor_keeps_steering_without_a_native_position() {
        use bevy::camera::{CameraProjection, RenderTargetInfo};
        use std::time::Duration;

        let mut world = World::new();
        world.init_resource::<PlayerConfig>();
        world.init_resource::<Time<Fixed>>();
        world
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs(2));
        world.insert_resource(MouseControl {
            delta: Vec2::new(10_000.0, 0.0),
            travel_this_tick: 10_000.0,
            ..default()
        });
        world.spawn((
            Window {
                focused: true,
                ..default()
            },
            PrimaryWindow,
            CursorOptions {
                grab_mode: CursorGrabMode::Locked,
                ..default()
            },
        ));
        let mut camera = Camera::default();
        camera.computed.target_info = Some(RenderTargetInfo {
            physical_size: UVec2::new(1920, 1080),
            scale_factor: 1.0,
        });
        camera.computed.clip_from_view = PerspectiveProjection {
            fov: 30.0_f32.to_radians(),
            aspect_ratio: 16.0 / 9.0,
            ..default()
        }
        .get_clip_from_view();
        world.spawn((
            Camera3d::default(),
            camera,
            GlobalTransform::from_xyz(0.0, 0.0, 36.0),
        ));
        let player = world
            .spawn((
                ActionState::<Action>::default(),
                PlanePos::new(Vec2::ZERO),
                Player,
            ))
            .id();

        world.run_system_once(mouse_controls_player).unwrap();
        // The pointer is leashed to the ship, so a huge flick moves one leash.
        assert_eq!(world.get::<PlanePos>(player).unwrap().curr.x, MOUSE_LEASH);

        let mut mouse = world.resource_mut::<MouseControl>();
        mouse.delta = Vec2::new(-50.0, 0.0);
        mouse.travel_this_tick = 50.0;
        world.run_system_once(mouse_controls_player).unwrap();
        assert!(world.get::<PlanePos>(player).unwrap().curr.x < MOUSE_LEASH);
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

//! TEMPORARY development helper: automated screenshots for visual checks.
//!
//! Enabled only when `SPACESHOOTER_CAPTURE` is set. The plugin starts the
//! game, keeps the player alive, holds fire and saves three window screenshots
//! (approach, ravine and convoy) to the system temp directory before exiting.
//!
//! `SPACESHOOTER_CAPTURE_SHIP=<ship name>` picks the ship,
//! `SPACESHOOTER_CAPTURE_WEAPON=<1..=6>` the weapon level and
//! `SPACESHOOTER_CAPTURE_LOADOUT=<pair index or loadout name>` the module pair
//! (default: the newest pair at that level).
//!
//! This is not part of the game. Remove it when the visual pass is done.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use leafwing_input_manager::prelude::ActionState;

use crate::combat::Invulnerable;
use crate::input::Action;
use crate::level::timeline::LevelClock;
use crate::mechanics::lives::Lives;
use crate::player::Player;
use crate::state::AppState;

/// Whether automated capture is on. Capture runs keep playing without
/// window focus, so they can run behind other windows.
pub fn enabled() -> bool {
    std::env::var_os("SPACESHOOTER_CAPTURE").is_some()
}

/// Default level times at which the screenshots are taken. Override with a
/// comma-separated `SPACESHOOTER_CAPTURE_TIMES`, e.g. `8,60,183`.
const CAPTURE_TIMES: [f32; 3] = [4.0, 60.0, 120.0];

fn capture_times() -> Vec<f32> {
    std::env::var("SPACESHOOTER_CAPTURE_TIMES")
        .ok()
        .map(|list| list.split(',').filter_map(|t| t.trim().parse().ok()).collect::<Vec<f32>>())
        .filter(|times| !times.is_empty())
        .unwrap_or_else(|| CAPTURE_TIMES.to_vec())
}
/// Seconds to wait after the last screenshot before exiting.
const EXIT_DELAY: f32 = 3.0;

#[derive(Resource, Default)]
struct CaptureState {
    times: Vec<f32>,
    taken: usize,
    exit_in: Option<f32>,
    player_ready: bool,
    /// Desert time at which to end the level and fly into the next one, from
    /// `SPACESHOOTER_CAPTURE_HANDOFF`; capture times then count in that level.
    handoff: Option<f32>,
    handed_off: bool,
    /// The next level's clock has started.
    in_next: bool,
    /// Section of the next level to jump to, from
    /// `SPACESHOOTER_CAPTURE_SECTION`.
    section: Option<usize>,
    jumped: bool,
    /// Boss health fraction to set once the boss appears, from
    /// `SPACESHOOTER_CAPTURE_BOSS_HP`, to capture its later phases.
    boss_hp: Option<f32>,
    boss_set: bool,
}

/// Jumps the next level to the configured section once it has started.
fn capture_jump(world: &mut World) {
    let Some(state) = world.get_resource::<CaptureState>() else {
        return;
    };
    let (Some(section), true, false) = (state.section, state.in_next, state.jumped) else {
        return;
    };
    info!("capture: jumping to section {section}");
    world.resource_mut::<CaptureState>().jumped = true;
    crate::level::timeline::restart_from_section(world, section);
}

/// Wounds the boss to the configured fraction as soon as it appears.
fn capture_boss_hp(
    mut state: ResMut<CaptureState>,
    mut bosses: Query<&mut crate::combat::Health, With<crate::boss::Boss>>,
) {
    let (Some(frac), false) = (state.boss_hp, state.boss_set) else {
        return;
    };
    if let Some(mut health) = bosses.iter_mut().next() {
        health.hp = (health.max as f32 * frac).round() as i32;
        state.boss_set = true;
        info!("capture: boss health set to {frac}");
    }
}

/// Ends the first level at the configured time so the captures show the next.
fn capture_handoff(
    mut state: ResMut<CaptureState>,
    clock: Option<Res<LevelClock>>,
    mut done: MessageWriter<crate::level::campaign::LevelComplete>,
) {
    let (Some(at), Some(clock)) = (state.handoff, clock) else {
        return;
    };
    if state.handed_off {
        if clock.t < at {
            state.in_next = true;
        }
        return;
    }
    if clock.t >= at {
        info!("capture: ending the level at t={:.1}", clock.t);
        done.write(crate::level::campaign::LevelComplete);
        state.handed_off = true;
    }
}

fn capture_path(index: usize) -> PathBuf {
    std::env::temp_dir().join(format!("spaceshooter_capture_{index}.png"))
}

/// Seconds on the title screen before `SPACESHOOTER_CAPTURE_MENU` takes its
/// screenshot; unset starts the game instead.
fn menu_delay() -> Option<f32> {
    std::env::var("SPACESHOOTER_CAPTURE_MENU").ok()?.parse().ok()
}

/// Photographs the title screen once it has settled, then exits.
fn capture_menu(
    mut commands: Commands,
    time: Res<Time>,
    mut waited: Local<f32>,
    mut state: ResMut<CaptureState>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(delay) = menu_delay() else {
        return;
    };
    *waited += time.delta_secs();
    if let Some(remaining) = state.exit_in.as_mut() {
        *remaining -= time.delta_secs();
        if *remaining <= 0.0 {
            exit.write(AppExit::Success);
        }
    } else if *waited >= delay {
        let path = capture_path(0);
        info!("capturing the title screen to {}", path.display());
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        state.exit_in = Some(EXIT_DELAY);
    }
}

/// `SPACESHOOTER_CAPTURE_ENEMY_AI=<profile name>` starts the run with that
/// commander; a name with no saved profile is dropped when the title opens.
fn choose_enemy_ai(mut choice: ResMut<crate::ui::enemy_ai::EnemyAiChoice>) {
    if let Ok(name) = std::env::var("SPACESHOOTER_CAPTURE_ENEMY_AI") {
        choice.selected = Some(name);
    }
}

fn auto_start(world: &mut World) {
    if let Ok(name) = std::env::var("SPACESHOOTER_CAPTURE_SHIP")
        && let Some(ship) = crate::fleet::Ship::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(&name))
        && world.resource::<crate::fleet::Ship>() != &ship
    {
        world.insert_resource(ship);
    }
    if menu_delay().is_some() {
        return;
    }
    if let Ok(id) = std::env::var("SPACESHOOTER_CAPTURE_LEVEL") {
        crate::level::campaign::start_level(world, &id);
        world.resource_mut::<CaptureState>().in_next = true;
    }
    world.resource_mut::<NextState<AppState>>().set(AppState::Playing);
}

/// The capture window is often unfocused, and losing focus pauses the game.
/// Keep the run playing so the level clock reaches every capture time.
fn force_playing(state: Res<State<AppState>>, mut next: ResMut<NextState<AppState>>) {
    if matches!(*state.get(), AppState::Paused) {
        next.set(AppState::Playing);
    }
}

/// Keeps the capture run alive and firing so the screenshots show gameplay.
fn prepare_player(
    mut state: ResMut<CaptureState>,
    mut commands: Commands,
    mut lives: ResMut<Lives>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut players: Query<(Entity, &mut ActionState<Action>), With<Player>>,
) {
    if state.player_ready {
        return;
    }
    let Some((entity, mut actions)) = players.iter_mut().next() else {
        return;
    };

    lives.0 = 99;
    // `start_level` strips the weapon, so the chosen one goes on afterwards.
    if let Some(weapon) = crate::combat::weapons::WeaponLevel::from_capture(
        std::env::var("SPACESHOOTER_CAPTURE_WEAPON").ok().as_deref(),
        std::env::var("SPACESHOOTER_CAPTURE_LOADOUT").ok().as_deref(),
    ) {
        commands.insert_resource(weapon);
    }
    // Leafwing derives `Action::Fire` from the mouse button; pressing it once
    // keeps the action held because nothing ever releases it.
    mouse.press(MouseButton::Left);
    actions.press(&Action::Fire);
    commands.entity(entity).insert(Invulnerable { secs: 999.0 });
    state.player_ready = true;
}

/// Seconds before each screenshot at which to set off test explosions, from
/// `SPACESHOOTER_CAPTURE_BOOM`; unset means none.
fn boom_lead() -> Option<f32> {
    std::env::var("SPACESHOOTER_CAPTURE_BOOM").ok()?.parse().ok()
}

/// Sets off a small and a large explosion shortly before each screenshot so
/// the particle effects can be checked visually.
fn test_explosions(
    mut commands: Commands,
    vfx: Res<crate::render::vfx::VfxAssets>,
    clock: Option<Res<LevelClock>>,
    state: Res<CaptureState>,
    mut fired: Local<usize>,
) {
    let (Some(lead), Some(clock)) = (boom_lead(), clock) else {
        return;
    };
    if *fired >= state.times.len() || clock.t < state.times[*fired] - lead {
        return;
    }
    *fired += 1;
    crate::render::vfx::spawn_explosion(&mut commands, &vfx, Vec2::new(-3.0, 3.0), false);
    crate::render::vfx::spawn_explosion(&mut commands, &vfx, Vec2::new(6.0, 1.0), true);
}

/// Spawns one slow projectile of every kind in a column shortly before each
/// screenshot, when `SPACESHOOTER_CAPTURE_SHOTS` is set.
fn test_shots(
    mut commands: Commands,
    assets: Res<crate::combat::BulletAssets>,
    clock: Option<Res<LevelClock>>,
    state: Res<CaptureState>,
    mut fired: Local<usize>,
) {
    use crate::combat::{BulletSpawn, Faction, spawn_bullet};
    if std::env::var_os("SPACESHOOTER_CAPTURE_SHOTS").is_none() {
        return;
    }
    let Some(clock) = clock else {
        return;
    };
    if *fired >= state.times.len() || clock.t < state.times[*fired] - 0.6 {
        return;
    }
    *fired += 1;
    for (i, kind) in crate::render::projectiles::ALL_KINDS.into_iter().enumerate() {
        let y = 6.0 - i as f32 * 2.2;
        spawn_bullet(
            &mut commands,
            &BulletSpawn {
                pos: Vec2::new(4.0, y),
                vel: Vec2::new(-4.0, 0.6),
                radius: kind.radius(),
                damage: 0,
                faction: Faction::Enemy,
                kind,
            },
            &assets,
        );
    }
}

fn take_screenshots(
    mut commands: Commands,
    clock: Option<Res<LevelClock>>,
    mut state: ResMut<CaptureState>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
) {
    if let Some(remaining) = state.exit_in.as_mut() {
        *remaining -= time.delta_secs();
        if *remaining <= 0.0 {
            exit.write(AppExit::Success);
        }
        return;
    }

    let Some(clock) = clock else {
        return;
    };
    if state.handoff.is_some() && !state.in_next {
        return;
    }
    if state.taken >= state.times.len() || clock.t < state.times[state.taken] {
        return;
    }

    let path = capture_path(state.taken);
    info!("capturing screenshot to {}", path.display());
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
    state.taken += 1;

    if state.taken >= state.times.len() {
        state.exit_in = Some(EXIT_DELAY);
    }
}

/// Turns off the render features named in `SPACESHOOTER_PERF_OFF`
/// (comma-separated: msaa, bloom, atmos, shadow, haze, fog) to measure what
/// each one costs.
fn perf_ablation(
    mut commands: Commands,
    cameras: Query<Entity, With<crate::render::scene::SceneCamera>>,
    atmospheres: Query<Entity, With<bevy::light::Atmosphere>>,
    mut lights: Query<&mut DirectionalLight>,
) {
    let Ok(list) = std::env::var("SPACESHOOTER_PERF_OFF") else {
        return;
    };
    let off = |name: &str| list.split(',').any(|item| item.trim() == name);
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        if off("msaa") {
            camera.insert(bevy::render::view::Msaa::Off);
        }
        if off("bloom") {
            camera.remove::<bevy::post_process::bloom::Bloom>();
        }
        if off("haze") {
            camera.remove::<crate::render::heat_haze::HeatHaze>();
        }
        if off("fog") {
            camera.remove::<bevy::pbr::DistanceFog>();
        }
        if off("atmos") {
            camera.remove::<(
                bevy::pbr::AtmosphereSettings,
                bevy::light::AtmosphereEnvironmentMapLight,
            )>();
        }
    }
    if off("atmos") {
        for atmosphere in &atmospheres {
            commands.entity(atmosphere).remove::<bevy::light::Atmosphere>();
        }
    }
    if off("shadow") {
        for mut light in &mut lights {
            if light.shadow_maps_enabled {
                light.shadow_maps_enabled = false;
            }
        }
    }
}

/// TEMPORARY: automated visual-check screenshots. No-op unless the environment
/// variable is set.
pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        if std::env::var_os("SPACESHOOTER_CAPTURE").is_none() {
            return;
        }

        info!("SPACESHOOTER_CAPTURE set: automated screenshots enabled");
        if std::env::var_os("SPACESHOOTER_CAPTURE_FPS").is_some() {
            app.add_plugins((
                bevy::diagnostic::FrameTimeDiagnosticsPlugin::default(),
                bevy::diagnostic::LogDiagnosticsPlugin::default(),
            ))
            // The window opens unfocused; keep it at full speed anyway.
            .insert_resource(bevy::winit::WinitSettings {
                focused_mode: bevy::winit::UpdateMode::Continuous,
                unfocused_mode: bevy::winit::UpdateMode::Continuous,
            })
            .add_systems(Update, perf_ablation)
            // Measure headroom, not the display's refresh rate.
            .add_systems(Startup, |mut windows: Query<&mut Window>| {
                for mut window in &mut windows {
                    window.present_mode = bevy::window::PresentMode::AutoNoVsync;
                }
            });
        }
        app.insert_resource(CaptureState {
            times: capture_times(),
            handoff: std::env::var("SPACESHOOTER_CAPTURE_HANDOFF").ok().and_then(|t| t.parse().ok()),
            section: std::env::var("SPACESHOOTER_CAPTURE_SECTION").ok().and_then(|t| t.parse().ok()),
            boss_hp: std::env::var("SPACESHOOTER_CAPTURE_BOSS_HP").ok().and_then(|t| t.parse().ok()),
            ..default()
        })
            .add_systems(Startup, choose_enemy_ai)
            .add_systems(
                Update,
                (auto_start.run_if(in_state(AppState::Menu)), capture_menu.run_if(in_state(AppState::Menu)), force_playing),
            )
            .add_systems(
                Update,
                (prepare_player, test_explosions, test_shots, capture_handoff, capture_jump, capture_boss_hp, take_screenshots)
                    .chain()
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

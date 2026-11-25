//! TEMPORARY HUD, pause and game-over overlays.
//!
//! Task 16 replaces this file with the real presentation. Until then these
//! plain text overlays exist so playtesting has readable feedback: lives,
//! score, weapon level, graze, parry readiness and a short event toast while
//! playing, plus visible Paused and GameOver screens. Entering either state
//! also logs a line, so a future "the game hung" report can be diagnosed from
//! the terminal even when the window is not visible.

use bevy::prelude::*;

use crate::boss::BossHealth;
use crate::combat::PlayerHit;
use crate::combat::weapons::WeaponLevel;
use crate::mechanics::graze::{GRAZE_GAIN, GRAZE_METER_MAX, GrazeEvent, GrazeMeter};
use crate::mechanics::lives::{Lives, continue_game};
use crate::mechanics::parry::{PARRY_COST, ParryFired, ParryState};
use crate::mechanics::powerups::{GRAZE_POWERUP_GAIN, PowerupCollected, PowerupKind};
use crate::mechanics::score::Score;
use crate::mechanics::wingmen::{WingmanLost, WingmanRescued};
use crate::state::AppState;

/// Sand accent used by the temporary menu, `#E8B46A`.
const SAND: Color = Color::srgb_u8(0xE8, 0xB4, 0x6A);
/// Dimmed text for information that is not currently actionable.
const DIM: Color = Color::srgb_u8(0xBD, 0xC9, 0xD3);
const GRAZE_CYAN: Color = Color::srgb_u8(0x7E, 0xDF, 0xF2);

/// How long an event toast stays on screen.
const TOAST_SECS: f32 = 1.5;

/// The HUD root, despawned when gameplay is left.
#[derive(Component)]
struct HudRoot;
/// Lives/score/weapon/graze/multiplier line.
#[derive(Component)]
struct HudStatus;
/// The parry readout, coloured by readiness.
#[derive(Component)]
struct HudParry;
#[derive(Component)]
struct HudGrazeFill;
/// The event toast line.
#[derive(Component)]
struct HudToast;
/// Boss health meter container and fill.
#[derive(Component)]
struct HudBossMeter;
#[derive(Component)]
struct HudBossFill;
/// Full-screen pause overlay root.
#[derive(Component)]
struct PauseOverlay;
/// Full-screen game-over overlay root.
#[derive(Component)]
struct GameOverOverlay;
#[derive(Component)]
struct VictoryOverlay;

/// Current toast text and how long it stays visible.
#[derive(Resource, Default)]
struct Toast {
    text: String,
    remaining: f32,
}

fn text_font(size: f32) -> TextFont {
    TextFont {
        font_size: size.into(),
        ..default()
    }
}

/// Spawns the playing HUD: a status row plus a toast line below it.
fn spawn_hud(mut commands: Commands) {
    commands
        .spawn((
            HudRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(18.0),
                top: Val::Px(14.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                width: Val::Px(585.0),
                max_width: Val::Percent(94.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.024, 0.035, 0.055, 0.82)),
        ))
        .with_children(|root| {
            root.spawn((HudStatus, Text::new(""), text_font(18.0), TextColor(SAND)));
            root.spawn((HudParry, Text::new(""), text_font(15.0), TextColor(DIM)));
            root.spawn((
                Node { width: Val::Percent(100.0), max_width: Val::Px(320.0), height: Val::Px(6.0), ..default() },
                BackgroundColor(Color::srgb(0.15, 0.20, 0.25)),
            )).with_children(|track| {
                track.spawn((
                    HudGrazeFill,
                    Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() },
                    BackgroundColor(GRAZE_CYAN),
                ));
                track.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(100.0 * PARRY_COST / GRAZE_METER_MAX),
                        width: Val::Px(2.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(Color::WHITE),
                ));
            });
            root.spawn((
                HudBossMeter,
                Node {
                    display: Display::None,
                    width: Val::Px(320.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    ..default()
                },
            ))
            .with_children(|meter| {
                meter.spawn((Text::new("SANDWORM"), text_font(16.0), TextColor(SAND)));
                meter
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(7.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.05, 0.02, 0.01, 0.8)),
                    ))
                    .with_children(|track| {
                        track.spawn((
                            HudBossFill,
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(SAND),
                        ));
                    });
            });
            root.spawn((
                HudToast,
                Text::new(""),
                text_font(16.0),
                TextColor(Color::WHITE),
            ));
        });
}

fn update_boss_meter(
    health: Option<Res<BossHealth>>,
    mut meter: Query<&mut Node, With<HudBossMeter>>,
    mut fill: Query<&mut Node, (With<HudBossFill>, Without<HudBossMeter>)>,
) {
    let display = if health.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if let Ok(mut meter) = meter.single_mut()
        && meter.display != display
    {
        meter.display = display;
    }
    if let (Some(health), Ok(mut fill)) = (health, fill.single_mut()) {
        let width = Val::Percent(health.frac * 100.0);
        if fill.width != width {
            fill.width = width;
        }
    }
}

fn despawn_hud(mut commands: Commands, hud: Query<Entity, With<HudRoot>>) {
    for entity in &hud {
        commands.entity(entity).despawn();
    }
}

/// Refreshes the status row from the live gameplay resources.
fn update_hud(
    lives: Res<Lives>,
    score: Res<Score>,
    weapon: Res<WeaponLevel>,
    graze: Res<GrazeMeter>,
    parry_state: Res<ParryState>,
    mut status: Query<&mut Text, With<HudStatus>>,
    mut parry: Query<(&mut Text, &mut TextColor), (With<HudParry>, Without<HudStatus>)>,
    mut fill: Query<&mut Node, With<HudGrazeFill>>,
) {
    let ready = graze.value >= PARRY_COST && parry_state.cooldown <= 0.0;

    if let Ok(mut text) = status.single_mut() {
        let line = format!(
            "LIVES {}   SCORE {}   {} {}   x{:.2}",
            lives.0, score.points, weapon.name(), weapon.clamped_level(), score.multiplier
        );
        if text.0 != line {
            text.0 = line;
        }
    }

    if let Ok((mut text, mut color)) = parry.single_mut() {
        let wanted = if ready { GRAZE_CYAN } else { DIM };
        if color.0 != wanted {
            color.0 = wanted;
        }
        let help = if ready {
            "Parry ready. Right-click near bullets to reflect them.\nKeyboard K / Gamepad B or Circle."
        } else if parry_state.cooldown > 0.0 {
            "Parry cooling down."
        } else {
            "Fly close to bullets to charge. Parry costs 50%.\nHold Left Shift or LB to see the graze ring."
        };
        let line = format!("GRAZE {:.0}%   {help}", graze.value.floor());
        if text.0 != line {
            text.0 = line;
        }
    }
    if let Ok(mut fill) = fill.single_mut() {
        let width = Val::Percent(graze.value / GRAZE_METER_MAX * 100.0);
        if fill.width != width {
            fill.width = width;
        }
    }
}

/// Turns gameplay events into a short toast line.
fn toast_events(
    mut toast: ResMut<Toast>,
    lives: Res<Lives>,
    weapon: Res<WeaponLevel>,
    mut grazes: MessageReader<GrazeEvent>,
    mut parries: MessageReader<ParryFired>,
    mut hits: MessageReader<PlayerHit>,
    mut pickups: MessageReader<PowerupCollected>,
    mut rescued: MessageReader<WingmanRescued>,
    mut lost: MessageReader<WingmanLost>,
) {
    let count = grazes.read().count();
    let mut next = (count > 0).then(|| format!("GRAZE +{:.0}", count as f32 * GRAZE_GAIN));
    if parries.read().count() > 0 {
        next = Some(format!("PARRY -{PARRY_COST:.0}%"));
    }

    for _ in hits.read() {
        next = Some(format!("HIT — {} LIVES LEFT", lives.0));
    }
    for event in pickups.read() {
        next = Some(match event.0 {
            PowerupKind::Weapon => format!("WEAPON   {}", weapon.name()),
            PowerupKind::Graze => format!("GRAZE +{GRAZE_POWERUP_GAIN:.0}"),
            PowerupKind::ExtraLife => "EXTRA LIFE".to_string(),
        });
    }
    for _ in rescued.read() {
        next = Some("WINGMAN RESCUED".to_string());
    }
    for _ in lost.read() {
        next = Some("WINGMAN LOST".to_string());
    }

    if let Some(text) = next {
        toast.text = text;
        toast.remaining = TOAST_SECS;
    }
}

/// Counts the toast down and mirrors it into the HUD text.
fn tick_toast(
    time: Res<Time>,
    mut toast: ResMut<Toast>,
    mut text: Query<&mut Text, With<HudToast>>,
) {
    toast.remaining = (toast.remaining - time.delta_secs()).max(0.0);
    let shown = if toast.remaining > 0.0 {
        toast.text.as_str()
    } else {
        ""
    };

    if let Ok(mut text) = text.single_mut()
        && text.0.as_str() != shown {
            text.0.clear();
            text.0.push_str(shown);
        }
}

fn spawn_pause_overlay(mut commands: Commands) {
    info!("Paused — press Esc to resume");
    commands
        .spawn((
            PauseOverlay,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        ))
        .with_children(|overlay| {
            overlay.spawn((Text::new("PAUSED"), text_font(52.0), TextColor(SAND)));
            overlay.spawn((
                Text::new("Press Esc to resume"),
                text_font(22.0),
                TextColor(Color::srgb(0.85, 0.85, 0.85)),
            ));
        });
}

fn despawn_pause_overlay(mut commands: Commands, overlay: Query<Entity, With<PauseOverlay>>) {
    for entity in &overlay {
        commands.entity(entity).despawn();
    }
}

fn spawn_game_over_overlay(mut commands: Commands, score: Res<Score>) {
    info!("Game over — final score {}", score.points);
    spawn_end_overlay(
        &mut commands,
        GameOverOverlay,
        "GAME OVER",
        score.points,
        Some("Press Enter to continue from this section"),
    );
}

fn spawn_victory_overlay(mut commands: Commands, score: Res<Score>) {
    spawn_end_overlay(&mut commands, VictoryOverlay, "VICTORY", score.points, None);
}

fn spawn_end_overlay(
    commands: &mut Commands,
    marker: impl Component,
    title: &str,
    score: u64,
    prompt: Option<&str>,
) {
    commands
        .spawn((
            marker,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
        ))
        .with_children(|overlay| {
            overlay.spawn((Text::new(title), text_font(52.0), TextColor(SAND)));
            overlay.spawn((
                Text::new(format!("SCORE {score}")),
                text_font(26.0),
                TextColor(Color::srgb(0.9, 0.9, 0.9)),
            ));
            if let Some(prompt) = prompt {
                overlay.spawn((
                    Text::new(prompt),
                    text_font(22.0),
                    TextColor(Color::srgb(0.85, 0.85, 0.85)),
                ));
            }
        });
}

fn despawn_game_over_overlay(
    mut commands: Commands,
    overlay: Query<Entity, With<GameOverOverlay>>,
) {
    for entity in &overlay {
        commands.entity(entity).despawn();
    }
}

/// Enter on the game-over screen restarts from the current checkpoint.
fn continue_from_game_over(world: &mut World) {
    let pressed = world
        .get_resource::<ButtonInput<KeyCode>>()
        .is_some_and(|keys| keys.just_pressed(KeyCode::Enter));
    if !pressed {
        return;
    }

    info!("Continuing from the section checkpoint");
    continue_game(world);
}

/// TEMPORARY: wires up the playing HUD, the event toast and the two overlays.
///
/// Task 16 replaces this plugin; the temporary menu prompt stays in
/// [`crate::state`] for now.
pub struct TempUiPlugin;

impl Plugin for TempUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Toast>()
            .add_systems(OnEnter(AppState::Playing), spawn_hud)
            .add_systems(OnExit(AppState::Playing), despawn_hud)
            .add_systems(
                Update,
                (update_hud, update_boss_meter, (toast_events, tick_toast).chain())
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(OnEnter(AppState::Paused), spawn_pause_overlay)
            .add_systems(OnExit(AppState::Paused), despawn_pause_overlay)
            .add_systems(OnEnter(AppState::GameOver), spawn_game_over_overlay)
            .add_systems(OnEnter(AppState::Victory), spawn_victory_overlay)
            .add_systems(OnExit(AppState::GameOver), despawn_game_over_overlay)
            .add_systems(
                Update,
                continue_from_game_over.run_if(in_state(AppState::GameOver)),
            );
    }
}

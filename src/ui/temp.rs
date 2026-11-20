//! TEMPORARY HUD, pause and game-over overlays.
//!
//! Task 16 replaces this file with the real presentation. Until then these
//! plain text overlays exist so playtesting has readable feedback: lives,
//! score, weapon level, graze, parry readiness and a short event toast while
//! playing, plus visible Paused and GameOver screens. Entering either state
//! also logs a line, so a future "the game hung" report can be diagnosed from
//! the terminal even when the window is not visible.

use bevy::prelude::*;

use crate::combat::PlayerHit;
use crate::combat::weapons::WeaponLevel;
use crate::mechanics::graze::GrazeMeter;
use crate::mechanics::lives::{Lives, continue_game};
use crate::mechanics::parry::PARRY_COST;
use crate::mechanics::powerups::{GRAZE_POWERUP_GAIN, PowerupCollected, PowerupKind};
use crate::mechanics::score::Score;
use crate::mechanics::wingmen::{WingmanLost, WingmanRescued};
use crate::state::AppState;

/// Sand accent used by the temporary menu, `#E8B46A`.
const SAND: Color = Color::srgb_u8(0xE8, 0xB4, 0x6A);
/// Dimmed text for information that is not currently actionable.
const DIM: Color = Color::srgb_u8(0x8C, 0x8C, 0x8C);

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
/// The event toast line.
#[derive(Component)]
struct HudToast;
/// Full-screen pause overlay root.
#[derive(Component)]
struct PauseOverlay;
/// Full-screen game-over overlay root.
#[derive(Component)]
struct GameOverOverlay;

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
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((HudStatus, Text::new(""), text_font(20.0), TextColor(SAND)));
                row.spawn((
                    HudParry,
                    Text::new("PARRY READY"),
                    text_font(20.0),
                    TextColor(DIM),
                ));
            });
            root.spawn((
                HudToast,
                Text::new(""),
                text_font(16.0),
                TextColor(Color::WHITE),
            ));
        });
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
    mut status: Query<&mut Text, With<HudStatus>>,
    mut parry: Query<(&mut Text, &mut TextColor), (With<HudParry>, Without<HudStatus>)>,
) {
    let ready = graze.value >= PARRY_COST;

    if let Ok(mut text) = status.single_mut() {
        let line = format!(
            "LIVES {}   SCORE {}   WEAPON {}   GRAZE {:.0}%   x{:.2}",
            lives.0, score.points, weapon.0, graze.value, score.multiplier
        );
        if text.0 != line {
            text.0 = line;
        }
    }

    if let Ok((mut text, mut color)) = parry.single_mut() {
        let wanted = if ready { SAND } else { DIM };
        if color.0 != wanted {
            color.0 = wanted;
        }
        if text.0 != "PARRY READY" {
            text.0 = "PARRY READY".to_string();
        }
    }
}

/// Turns gameplay events into a short toast line.
fn toast_events(
    mut toast: ResMut<Toast>,
    lives: Res<Lives>,
    mut hits: MessageReader<PlayerHit>,
    mut pickups: MessageReader<PowerupCollected>,
    mut rescued: MessageReader<WingmanRescued>,
    mut lost: MessageReader<WingmanLost>,
) {
    let mut next: Option<String> = None;

    for _ in hits.read() {
        next = Some(format!("HIT — {} LIVES LEFT", lives.0));
    }
    for event in pickups.read() {
        next = Some(match event.0 {
            PowerupKind::Weapon => "WEAPON UP".to_string(),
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

    if let Ok(mut text) = text.single_mut() {
        if text.0.as_str() != shown {
            text.0.clear();
            text.0.push_str(shown);
        }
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
    commands
        .spawn((
            GameOverOverlay,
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
            overlay.spawn((Text::new("GAME OVER"), text_font(52.0), TextColor(SAND)));
            overlay.spawn((
                Text::new(format!("SCORE {}", score.points)),
                text_font(26.0),
                TextColor(Color::srgb(0.9, 0.9, 0.9)),
            ));
            overlay.spawn((
                Text::new("Press Enter to continue from this section"),
                text_font(22.0),
                TextColor(Color::srgb(0.85, 0.85, 0.85)),
            ));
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
                (update_hud, (toast_events, tick_toast).chain())
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(OnEnter(AppState::Paused), spawn_pause_overlay)
            .add_systems(OnExit(AppState::Paused), despawn_pause_overlay)
            .add_systems(OnEnter(AppState::GameOver), spawn_game_over_overlay)
            .add_systems(OnExit(AppState::GameOver), despawn_game_over_overlay)
            .add_systems(
                Update,
                continue_from_game_over.run_if(in_state(AppState::GameOver)),
            );
    }
}

//! TEMPORARY HUD, pause, game-over and victory overlays.
//!
//! Task 16 replaces the HUD and overlays with the real presentation; the title
//! screen already lives in [`super::menu`]. Until then these plain text
//! overlays give playtesting readable feedback: lives, score, weapon level,
//! graze, parry readiness and a short event toast while playing, plus Paused,
//! GameOver and Victory screens. Entering an overlay state also logs a line,
//! so a future "the game hung" report can be diagnosed from the terminal even
//! when the window is not visible.

use bevy::prelude::*;

use crate::boss::BossHealth;
use crate::combat::PlayerHit;
use crate::combat::weapons::{MAX_SURPLUS, WeaponHeat, WeaponLevel, WeaponStripped, WeaponSurplus};
use crate::mechanics::graze::{GRAZE_METER_MAX, GrazeEvent, GrazeMeter};
use crate::mechanics::lives::{Lives, continue_game};
use crate::core::PlanePos;
use crate::mechanics::parry::{PARRY_COST, ParryFired, ParryState};
use crate::mechanics::perks::{Perk, PerkChosen, PerkPickup, Perks, ShieldBroken};
use crate::mechanics::powerups::{GRAZE_POWERUP_GAIN, PowerupCollected, PowerupKind};
use crate::mechanics::leaderboard::{LastPlacement, Leaderboard, record_run};
use crate::mechanics::score::{NewHighScore, Score, record_high_score};
use crate::mechanics::wingmen::{WingmanLost, WingmanRescued};
use crate::state::AppState;

/// Sand accent used by the temporary menu, `#E8B46A`.
const SAND: Color = Color::srgb_u8(0xE8, 0xB4, 0x6A);
/// Dimmed text for information that is not currently actionable.
const DIM: Color = Color::srgb_u8(0xBD, 0xC9, 0xD3);
const GRAZE_CYAN: Color = Color::srgb_u8(0x7E, 0xDF, 0xF2);
/// Warm and overheated colours of the gun heat bar.
const HEAT_WARM: Color = Color::srgb_u8(0xF2, 0xA1, 0x4B);
const HEAT_HOT: Color = Color::srgb_u8(0xF2, 0x4B, 0x3A);
/// Perk lines in the HUD.
const PERK_GOLD: Color = Color::srgb_u8(0xF5, 0xD7, 0x7A);

/// How long an event toast stays on screen.
const TOAST_SECS: f32 = 1.5;
/// How long each control hint stays in the HUD during a run.
const HINT_SECS: f32 = 8.0;
/// End screens ignore input this long, so a held fire button does not skip them.
const END_SCREEN_INPUT_DELAY: f32 = 1.0;

/// The HUD root, despawned when gameplay is left.
#[derive(Component)]
struct HudRoot;

/// The owned perks and shield line.
#[derive(Component)]
struct HudPerks;

/// The upgrade gate legend.
#[derive(Component)]
struct HudGate;
/// Lives/score/weapon/graze/multiplier line.
#[derive(Component)]
struct HudStatus;
/// The parry readout, coloured by readiness.
#[derive(Component)]
struct HudParry;
#[derive(Component)]
struct HudGrazeFill;
/// The gun heat readout and its bar.
#[derive(Component)]
struct HudHeat;
#[derive(Component)]
struct HudHeatFill;
/// The event toast line.
#[derive(Component)]
struct HudToast;
/// Boss health meter container and fill.
#[derive(Component)]
struct HudBossMeter;
#[derive(Component)]
struct HudBossFill;
/// The boss meter's name label.
#[derive(Component)]
struct HudBossName;
/// Full-screen pause overlay root.
#[derive(Component)]
struct PauseOverlay;
/// Full-screen game-over overlay root.
#[derive(Component)]
struct GameOverOverlay;
#[derive(Component)]
struct VictoryOverlay;

/// Seconds left for the graze and parry hints in the current run.
#[derive(Resource)]
struct HudHints {
    charge: f32,
    ready: f32,
}

impl Default for HudHints {
    fn default() -> Self {
        Self {
            charge: HINT_SECS,
            ready: HINT_SECS,
        }
    }
}

/// Seconds since the current game-over or victory screen appeared.
#[derive(Resource, Default)]
struct EndScreenAge(f32);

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
            root.spawn((HudHeat, Text::new(""), text_font(15.0), TextColor(DIM)));
            root.spawn((
                Node { width: Val::Percent(100.0), max_width: Val::Px(320.0), height: Val::Px(6.0), ..default() },
                BackgroundColor(Color::srgb(0.15, 0.20, 0.25)),
            )).with_child((
                HudHeatFill,
                Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() },
                BackgroundColor(HEAT_WARM),
            ));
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
                meter.spawn((Text::new(""), text_font(16.0), TextColor(SAND), HudBossName));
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
            root.spawn((HudPerks, Text::new(""), text_font(14.0), TextColor(PERK_GOLD)));
            root.spawn((
                HudToast,
                Text::new(""),
                text_font(16.0),
                TextColor(Color::WHITE),
            ));
        });

    // The upgrade gate legend, centred at the top while a gate is on screen.
    commands.spawn((
        HudRoot,
        HudGate,
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(14.0),
            right: Val::Px(18.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(Color::srgba(0.024, 0.035, 0.055, 0.82)),
        Text::new(""),
        text_font(17.0),
        TextColor(PERK_GOLD),
    ));
}

/// Show equipped modules, active perk and the gate on screen.
fn update_perk_hud(
    ship: Res<crate::fleet::Ship>,
    weapon: Res<WeaponLevel>,
    perks: Res<Perks>,
    badges: Query<(&PerkPickup, &PlanePos)>,
    mut owned: Query<&mut Text, (With<HudPerks>, Without<HudGate>)>,
    mut gate: Query<(&mut Text, &mut Node), With<HudGate>>,
) {
    if let Ok(mut text) = owned.single_mut() {
        let tier = crate::fleet::Ship::tier(weapon.clamped_level());
        let rank = ["", " I", " II"][tier as usize];
        let mut line = format!("{}{}   {}", ship.name(), rank, ship.weapon());
        if weapon.clamped_level() > 1 {
            line.push_str(&format!("   {}", weapon.loadout_name()));
        }
        if weapon.pair_count() > 1 {
            line.push_str(&format!("   {}/{}  [WHEEL]", weapon.pair_number(), weapon.pair_count()));
        }
        if let Some(perk) = perks.active() {
            line.push_str(&format!("\nPERK  {}", perk.name()));
            if perks.owned.len() > 1 {
                line.push_str("   [CTRL + WHEEL]");
            }
        }
        if perks.has(Perk::Plating) {
            let shield = if perks.shield_up {
                "   SHIELD UP".to_string()
            } else {
                format!("   SHIELD {:.0}s", perks.shield_recharge.ceil())
            };
            line.push_str(&shield);
        }
        if text.0 != line {
            text.0 = line;
        }
    }
    if let Ok((mut text, mut node)) = gate.single_mut() {
        let mut offered: Vec<_> = badges.iter().collect();
        offered.sort_by(|a, b| b.1.curr.y.total_cmp(&a.1.curr.y));
        let display = if offered.is_empty() { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
        let rows = ["TOP", "MID", "LOW"];
        let line = std::iter::once("UPGRADE - fly into one".to_string())
            .chain(offered.iter().enumerate().map(|(i, (badge, _))| {
                format!("{:<4}{}  - {}", rows.get(i).unwrap_or(&""), badge.perk.name(), badge.perk.blurb())
            }))
            .collect::<Vec<_>>()
            .join("\n");
        if text.0 != line {
            text.0 = line;
        }
    }
}

fn update_boss_meter(
    health: Option<Res<BossHealth>>,
    mut meter: Query<&mut Node, With<HudBossMeter>>,
    mut fill: Query<&mut Node, (With<HudBossFill>, Without<HudBossMeter>)>,
    mut label: Query<&mut Text, With<HudBossName>>,
) {
    if let (Some(health), Ok(mut label)) = (&health, label.single_mut())
        && label.0 != health.name
    {
        label.0 = health.name.to_string();
    }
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
    time: Res<Time>,
    mut hints: ResMut<HudHints>,
    lives: Res<Lives>,
    score: Res<Score>,
    weapon: Res<WeaponLevel>,
    surplus: Res<WeaponSurplus>,
    graze: Res<GrazeMeter>,
    parry_state: Res<ParryState>,
    perks: Option<Res<Perks>>,
    mut status: Query<&mut Text, With<HudStatus>>,
    mut parry: Query<(&mut Text, &mut TextColor), (With<HudParry>, Without<HudStatus>)>,
    mut fill: Query<&mut Node, With<HudGrazeFill>>,
    heat: Res<WeaponHeat>,
    mut heat_text: Query<
        (&mut Text, &mut TextColor),
        (With<HudHeat>, Without<HudStatus>, Without<HudParry>),
    >,
    mut heat_fill: Query<
        (&mut Node, &mut BackgroundColor),
        (With<HudHeatFill>, Without<HudGrazeFill>),
    >,
) {
    if let Ok((mut text, mut color)) = heat_text.single_mut() {
        let (line, wanted) = if surplus.overdrive_active() {
            (format!("OVERDRIVE {:.1}s - no heat", surplus.overdrive), GRAZE_CYAN)
        } else if heat.overheated {
            ("HEAT  OVERHEATED - release fire to cool down".to_string(), HEAT_HOT)
        } else {
            ("HEAT".to_string(), DIM)
        };
        if text.0 != line {
            text.0 = line;
        }
        if color.0 != wanted {
            color.0 = wanted;
        }
    }
    if let Ok((mut node, mut background)) = heat_fill.single_mut() {
        let width = Val::Percent(heat.value * 100.0);
        if node.width != width {
            node.width = width;
        }
        let wanted = if heat.overheated { HEAT_HOT } else { HEAT_WARM };
        if background.0 != wanted {
            background.0 = wanted;
        }
    }

    let cost = perks.map_or(PARRY_COST, |perks| perks.parry_cost());
    let ready = graze.value >= cost && parry_state.cooldown <= 0.0;

    if let Ok(mut text) = status.single_mut() {
        let surplus_tag = if surplus.stacks > 0 {
            "  GUARD".to_string()
        } else {
            String::new()
        };
        let line = format!(
            "LIVES {}   SCORE {}   LV {}{}   x{:.2}",
            lives.0,
            score.points,
            weapon.clamped_level(),
            surplus_tag,
            score.multiplier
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
        // Each hint shows for a few seconds of the run, then the line
        // collapses to a short status so the HUD stays out of the way.
        let dt = time.delta_secs();
        let help = if ready {
            hints.ready = (hints.ready - dt).max(0.0);
            if hints.ready > 0.0 {
                "Parry ready. Right-click near bullets to reflect them.\nKeyboard K / Gamepad B or Circle."
            } else {
                "PARRY READY"
            }
        } else if parry_state.cooldown > 0.0 {
            "Parry cooling down."
        } else {
            hints.charge = (hints.charge - dt).max(0.0);
            if hints.charge > 0.0 {
                "Fly close to bullets to charge. A parry costs part of the meter.\nHold Left Shift or LB to see the graze ring."
            } else {
                ""
            }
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
    ship: Res<crate::fleet::Ship>,
    mut toast: ResMut<Toast>,
    lives: Res<Lives>,
    weapon: Res<WeaponLevel>,
    surplus: Res<WeaponSurplus>,
    mut grazes: MessageReader<GrazeEvent>,
    mut parries: MessageReader<ParryFired>,
    mut hits: MessageReader<PlayerHit>,
    mut pickups: MessageReader<PowerupCollected>,
    mut rescued: MessageReader<WingmanRescued>,
    mut lost: MessageReader<WingmanLost>,
    mut perks_taken: MessageReader<PerkChosen>,
    mut shields: MessageReader<ShieldBroken>,
    mut stripped: MessageReader<WeaponStripped>,
    perks: Option<Res<Perks>>,
) {
    let gain: f32 = grazes.read().map(|event| event.gained).sum();
    let mut next = (gain > 0.).then(|| format!("GRAZE +{gain:.0}"));
    if parries.read().count() > 0 {
        let cost = perks.as_ref().map_or(PARRY_COST, |perks| perks.parry_cost());
        next = Some(format!("PARRY -{cost:.0}%"));
    }

    for _ in hits.read() {
        next = Some(format!("HIT - {} LIVES LEFT", lives.0));
    }
    for event in pickups.read() {
        next = Some(match event.0 {
            PowerupKind::Weapon if surplus.overdrive_active() => {
                format!("OVERDRIVE   SURPLUS {}/{MAX_SURPLUS}", surplus.stacks)
            }
            PowerupKind::Weapon if matches!(weapon.clamped_level(), 3 | 5) => {
                let rank = if weapon.clamped_level() == 3 { "I" } else { "II" };
                format!("{} {rank}   +   {}", ship.weapon(), weapon.name())
            }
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
    for PerkChosen(perk) in perks_taken.read() {
        next = Some(format!("UPGRADE  {}  - {}", perk.name(), perk.blurb()));
    }
    for _ in shields.read() {
        next = Some("SHIELD ABSORBED THE HIT".to_string());
    }
    for _ in stripped.read() {
        next = Some(format!("WEAPONS LOST   back to {}", ship.weapon()));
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

fn spawn_game_over_overlay(
    mut commands: Commands,
    score: Res<Score>,
    record: Res<NewHighScore>,
    board: Res<Leaderboard>,
    placement: Res<LastPlacement>,
    mut age: ResMut<EndScreenAge>,
) {
    info!("Game over — final score {}", score.points);
    age.0 = 0.0;
    spawn_end_overlay(
        &mut commands,
        GameOverOverlay,
        "GAME OVER",
        score.points,
        record.0,
        &board,
        placement.0,
        "Enter / A  continue from this section\nEsc / B  title screen",
    );
}

fn spawn_victory_overlay(
    mut commands: Commands,
    score: Res<Score>,
    record: Res<NewHighScore>,
    board: Res<Leaderboard>,
    placement: Res<LastPlacement>,
    mut age: ResMut<EndScreenAge>,
) {
    info!("Victory — final score {}", score.points);
    age.0 = 0.0;
    spawn_end_overlay(
        &mut commands,
        VictoryOverlay,
        "VICTORY",
        score.points,
        record.0,
        &board,
        placement.0,
        "Enter / A  title screen",
    );
}

fn spawn_end_overlay(
    commands: &mut Commands,
    marker: impl Component,
    title: &str,
    score: u64,
    new_record: bool,
    board: &Leaderboard,
    placement: Option<usize>,
    prompt: &str,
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
            if new_record {
                overlay.spawn((Text::new("NEW HIGH SCORE"), text_font(24.0), TextColor(SAND)));
            }
            if let Some(rank) = placement {
                overlay.spawn((
                    Text::new(format!("RANK {} OF {}", rank + 1, board.entries.len())),
                    text_font(22.0),
                    TextColor(SAND),
                ));
            }
            super::leaderboard::spawn_table(overlay, board, 5, placement, 18.0);
            overlay.spawn((
                Text::new(prompt),
                text_font(22.0),
                TextColor(Color::srgb(0.85, 0.85, 0.85)),
                TextLayout::justify(Justify::Center),
            ));
        });
}

fn despawn_end_overlays(
    mut commands: Commands,
    overlay: Query<Entity, Or<(With<GameOverOverlay>, With<VictoryOverlay>)>>,
) {
    for entity in &overlay {
        commands.entity(entity).despawn();
    }
}

/// What the player picked on an end screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EndChoice {
    Confirm,
    Back,
}

pub(crate) fn end_screen_ready(world: &World) -> bool {
    world.get_resource::<EndScreenAge>().is_some_and(|age| age.0 >= END_SCREEN_INPUT_DELAY)
}

/// Reads an end-screen choice once the input delay has passed.
fn end_screen_choice(world: &mut World) -> Option<EndChoice> {
    let dt = world.get_resource::<Time>().map_or(0.0, |time| time.delta_secs());
    let mut age = world.get_resource_or_init::<EndScreenAge>();
    age.0 += dt;
    if age.0 < END_SCREEN_INPUT_DELAY {
        return None;
    }

    let keys = world.get_resource::<ButtonInput<KeyCode>>();
    let key = |code| keys.is_some_and(|keys| keys.just_pressed(code));
    let mut confirm = key(KeyCode::Enter) || key(KeyCode::NumpadEnter);
    let mut back = key(KeyCode::Escape);
    let mut pads = world.query::<&Gamepad>();
    for pad in pads.iter(world) {
        confirm |= pad.just_pressed(GamepadButton::South);
        back |= pad.just_pressed(GamepadButton::East);
    }
    if confirm {
        Some(EndChoice::Confirm)
    } else if back {
        Some(EndChoice::Back)
    } else {
        None
    }
}

fn to_menu(world: &mut World) {
    world
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Menu);
}

/// Enter or A on the game-over screen restarts from the current checkpoint;
/// Escape or B returns to the title screen.
fn game_over_input(world: &mut World) {
    match end_screen_choice(world) {
        Some(EndChoice::Confirm) => {
            info!("Continuing from the section checkpoint");
            continue_game(world);
        }
        Some(EndChoice::Back) => to_menu(world),
        None => {}
    }
}

/// Any confirm or back input on the victory screen returns to the title.
fn victory_input(world: &mut World) {
    if end_screen_choice(world).is_some() {
        to_menu(world);
    }
}

fn reset_hints(mut hints: ResMut<HudHints>) {
    *hints = HudHints::default();
}

/// TEMPORARY: wires up the title screen, the playing HUD, the event toast and
/// the overlays. Task 16 replaces the HUD and overlays.
pub struct TempUiPlugin;

impl Plugin for TempUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(super::menu::MenuPlugin)
            .init_resource::<Toast>()
            .init_resource::<HudHints>()
            .init_resource::<EndScreenAge>()
            .add_systems(OnEnter(AppState::Menu), reset_hints)
            .add_systems(OnEnter(AppState::Playing), spawn_hud)
            .add_systems(OnExit(AppState::Playing), despawn_hud)
            .add_systems(
                Update,
                (update_hud, update_perk_hud, update_boss_meter, (toast_events, tick_toast).chain())
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(OnEnter(AppState::Paused), spawn_pause_overlay)
            .add_systems(OnExit(AppState::Paused), despawn_pause_overlay)
            .add_systems(
                OnEnter(AppState::GameOver),
                spawn_game_over_overlay.after(record_high_score).after(record_run),
            )
            .add_systems(
                OnEnter(AppState::Victory),
                spawn_victory_overlay.after(record_high_score).after(record_run),
            )
            .add_systems(OnExit(AppState::GameOver), despawn_end_overlays)
            .add_systems(OnExit(AppState::Victory), despawn_end_overlays)
            .add_systems(Update, game_over_input.run_if(in_state(AppState::GameOver)))
            .add_systems(Update, victory_input.run_if(in_state(AppState::Victory)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanics::score::{HighScore, HighScorePath, load_high_score};
    use crate::player::Player;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use bevy::state::app::StatesPlugin;

    fn app_with_score_file(name: &str) -> (App, std::path::PathBuf) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        let path = std::env::temp_dir().join(format!(
            "spaceshooter-{name}-{}.ron",
            std::process::id()
        ));
        app.insert_resource(HighScorePath(path.clone()));
        app.update();
        app.update();
        (app, path)
    }

    #[test]
    fn boss_meter_names_the_boss_in_play() {
        let (mut app, _) = app_with_score_file("boss-name");
        enter(&mut app, AppState::Playing);
        app.insert_resource(BossHealth { frac: 0.5, name: "HERD LEADER".into() });
        app.update();
        let world = app.world_mut();
        let labels: Vec<String> = world
            .query_filtered::<&Text, With<HudBossName>>()
            .iter(world)
            .map(|text| text.0.clone())
            .collect();
        assert_eq!(labels, vec!["HERD LEADER".to_string()]);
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

    /// Sends a real key event so `just_pressed` survives the input clear.
    fn key(app: &mut App, code: KeyCode, state: ButtonState) {
        app.world_mut().write_message(KeyboardInput {
            key_code: code,
            logical_key: Key::Enter,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
    }

    fn tap(app: &mut App, code: KeyCode) {
        key(app, code, ButtonState::Pressed);
        key(app, code, ButtonState::Released);
    }

    fn press_after_delay(app: &mut App, code: KeyCode) {
        app.world_mut().resource_mut::<EndScreenAge>().0 = END_SCREEN_INPUT_DELAY;
        tap(app, code);
    }

    #[test]
    fn ended_runs_join_the_leaderboard_and_show_their_rank() {
        use crate::mechanics::leaderboard::{leaderboard_path, load};
        let (mut app, path) = app_with_score_file("leaderboard");
        let board_path = leaderboard_path(&path);
        enter(&mut app, AppState::Playing);
        app.world_mut().resource_mut::<Score>().points = 300;
        enter(&mut app, AppState::GameOver);
        app.update();
        enter(&mut app, AppState::Menu);
        enter(&mut app, AppState::Playing);
        app.world_mut().resource_mut::<Score>().points = 900;
        enter(&mut app, AppState::Victory);
        app.update();
        assert_eq!(app.world().resource::<LastPlacement>().0, Some(0));
        let saved = load(&board_path);
        let scores: Vec<u64> = saved.entries.iter().map(|e| e.score).collect();
        assert_eq!(scores, [900, 300]);
        assert!(saved.entries.iter().all(|e| e.pilot == "Player" && !e.ai));
        assert!(saved.entries[0].victory && !saved.entries[1].victory);
        let world = app.world_mut();
        let texts: Vec<String> = world
            .query::<&Text>()
            .iter(world)
            .map(|t| t.0.clone())
            .collect();
        assert!(texts.iter().any(|t| t == "RANK 1 OF 2"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "LEADERBOARD"));
        std::fs::remove_file(path).ok();
        std::fs::remove_file(board_path).ok();
    }

    #[test]
    fn victory_returns_to_a_fresh_menu() {
        let (mut app, path) = app_with_score_file("victory-menu");
        enter(&mut app, AppState::Playing);
        app.world_mut().resource_mut::<Score>().points = 4200;
        app.world_mut().resource_mut::<Lives>().0 = 1;
        enter(&mut app, AppState::Victory);
        assert!(app.world().resource::<NewHighScore>().0);
        assert_eq!(load_high_score(&path), 4200);

        // Input is ignored right after the screen appears.
        tap(&mut app, KeyCode::Enter);
        assert_eq!(current(&app), AppState::Victory);

        press_after_delay(&mut app, KeyCode::Enter);
        assert_eq!(current(&app), AppState::Menu);
        assert_eq!(app.world().resource::<Score>().points, 0);
        assert_eq!(app.world().resource::<Lives>().0, Lives::default().0);
        assert_eq!(app.world().resource::<HighScore>().0, 4200);
        let world = app.world_mut();
        assert_eq!(world.query_filtered::<(), With<Player>>().iter(world).count(), 0);
        assert_eq!(world.query_filtered::<(), With<VictoryOverlay>>().iter(world).count(), 0);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn game_over_records_the_score_and_escape_goes_to_menu() {
        let (mut app, path) = app_with_score_file("game-over-menu");
        enter(&mut app, AppState::Playing);
        app.world_mut().resource_mut::<Score>().points = 900;
        enter(&mut app, AppState::GameOver);
        assert_eq!(load_high_score(&path), 900);

        press_after_delay(&mut app, KeyCode::Escape);
        assert_eq!(current(&app), AppState::Menu);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn game_over_enter_continues() {
        let (mut app, path) = app_with_score_file("game-over-continue");
        enter(&mut app, AppState::Playing);
        enter(&mut app, AppState::GameOver);
        press_after_delay(&mut app, KeyCode::Enter);
        assert_eq!(current(&app), AppState::Playing);
        std::fs::remove_file(path).ok();
    }

}

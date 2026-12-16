//! Flight instruments scale with the shorter screen edge, like the hangar.
use super::*;
use crate::mechanics::{perks::PerkAssets, powerups::PowerupAssets};
use bevy::ui::Val::{Percent, VMin};

#[derive(Component)]
pub(super) struct Readout;
#[derive(Component)]
pub(super) struct CostMark;
#[derive(Component)]
pub(super) struct GateRow(usize);
#[derive(Component)]
pub(super) struct GateIcon(usize);
#[derive(Component)]
pub(super) struct GateText(usize);

const PANEL: Color = Color::srgba(0.022, 0.038, 0.092, 0.89);
const TRACK: Color = Color::srgb(0.14, 0.19, 0.28);
const PEARL: Color = Color::srgb_u8(244, 248, 255);

fn label(s: &str, size: f32, ink: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont {
            font_size: FontSize::VMin(size),
            ..default()
        },
        TextColor(ink),
    )
}

fn panel(right: bool, accent: Color) -> impl Bundle {
    let edge = VMin(1.45);
    (
        HudRoot,
        Node {
            position_type: PositionType::Absolute,
            top: edge,
            left: if right { Val::Auto } else { edge },
            right: if right { edge } else { Val::Auto },
            width: VMin(if right { 49. } else { 41. }),
            flex_direction: FlexDirection::Column,
            row_gap: VMin(0.38),
            padding: UiRect::axes(VMin(1.15), VMin(0.8)),
            border: UiRect {
                top: VMin(0.24),
                ..UiRect::all(Val::Px(1.))
            },
            border_radius: BorderRadius::new(VMin(0.4), VMin(2.), VMin(0.4), VMin(2.)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor {
            top: accent,
            ..BorderColor::all(accent.with_alpha(0.38))
        },
    )
}

fn row() -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: VMin(0.85),
        ..default()
    }
}

fn meter(
    parent: &mut ChildSpawnerCommands,
    fill: impl Component,
    color: Color,
    divisions: usize,
    show_cost: bool,
) {
    parent
        .spawn((
            Node {
                height: VMin(0.72),
                width: Percent(100.),
                ..default()
            },
            BackgroundColor(TRACK),
        ))
        .with_children(|track| {
            track.spawn((
                fill,
                Node {
                    height: Percent(100.),
                    width: Percent(0.),
                    ..default()
                },
                BackgroundColor(color),
            ));
            for i in 1..divisions {
                track.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Percent(i as f32 * 100. / divisions as f32),
                        width: VMin(0.24),
                        height: Percent(100.),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                ));
            }
            if show_cost {
                track.spawn((
                    CostMark,
                    Node {
                        position_type: PositionType::Absolute,
                        top: VMin(-0.2),
                        width: VMin(0.26),
                        height: VMin(1.12),
                        ..default()
                    },
                    BackgroundColor(PEARL),
                ));
            }
        });
}

fn icon(image: Handle<Image>, size: f32) -> impl Bundle {
    (
        ImageNode::new(image),
        Node {
            width: VMin(size),
            height: VMin(size),
            flex_shrink: 0.,
            ..default()
        },
    )
}

pub(super) fn spawn_hud(
    mut commands: Commands,
    ship: Res<crate::fleet::Ship>,
    server: Option<Res<AssetServer>>,
    drops: Res<PowerupAssets>,
) {
    commands.spawn(panel(false, SAND)).with_children(|root| {
        root.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..row()
        })
        .with_children(|line| {
            line.spawn((
                ImageNode::new(ship.image(server.as_deref())),
                Node {
                    width: VMin(5.6),
                    height: VMin(3.15),
                    ..default()
                },
            ));
            line.spawn((Readout, label("", 1.55, PERK_GOLD)));
            line.spawn(label("SCORE", 1.24, SAND));
            line.spawn((HudStatus, label("", 2.55, PEARL)));
        });
        root.spawn((
            Node {
                height: Val::Px(1.),
                ..default()
            },
            BackgroundColor(SAND.with_alpha(0.4)),
        ));
        root.spawn(row()).with_children(|line| {
            line.spawn(icon(drops.icon(PowerupKind::Weapon).image.clone(), 3.0));
            line.spawn((HudPerks, label("", 1.45, PERK_GOLD)));
        });
        root.spawn(row()).with_children(|line| {
            line.spawn(icon(drops.icon(PowerupKind::Graze).image.clone(), 3.0));
            line.spawn(Node {
                flex_direction: FlexDirection::Column,
                width: Percent(53.),
                row_gap: VMin(0.38),
                ..default()
            })
            .with_children(|parry| {
                parry.spawn((HudParry, label("", 1.43, GRAZE_CYAN)));
                meter(parry, HudGrazeFill, GRAZE_CYAN, 10, true);
            });
            line.spawn(Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.,
                row_gap: VMin(0.38),
                ..default()
            })
            .with_children(|heat| {
                heat.spawn((HudHeat, label("", 1.43, DIM)));
                meter(heat, HudHeatFill, HEAT_WARM, 6, false);
            });
        });
        root.spawn((Hint, label("", 1.34, DIM)));
        root.spawn((HudToast, label("", 1.49, PEARL)));
    });
    commands
        .spawn((panel(true, HEAT_HOT), HudBossMeter))
        .with_children(|boss| {
            boss.spawn((HudBossName, label("", 1.85, PEARL)));
            meter(boss, HudBossFill, HEAT_HOT, 3, false);
        });
    commands
        .spawn((panel(true, PERK_GOLD), HudGate))
        .with_children(|gate| {
            gate.spawn(label("UPGRADE    /    FLY INTO ONE", 1.5, PERK_GOLD));
            for i in 0..3 {
                gate.spawn((GateRow(i), row())).with_children(|line| {
                    line.spawn((GateIcon(i), icon(default(), 2.7)));
                    line.spawn((GateText(i), label("", 1.42, PEARL)));
                });
            }
        });
}

#[derive(Component)]
pub(super) struct Hint;

pub(super) fn instruments(
    score: Res<Score>,
    lives: Res<Lives>,
    perks: Res<Perks>,
    hints: Res<HudHints>,
    graze: Res<GrazeMeter>,
    parry: Res<ParryState>,
    mut readout: Query<&mut Text, With<Readout>>,
    mut hint: Query<&mut Text, (With<Hint>, Without<Readout>)>,
    mut mark: Query<&mut Node, With<CostMark>>,
) {
    let cost = perks.parry_cost();
    if let Ok(mut node) = mark.single_mut() {
        let left = Percent(100. * cost / GRAZE_METER_MAX);
        if node.left != left {
            node.left = left;
        }
    }
    if let Ok(mut value) = readout.single_mut() {
        let line = format!(
            "{} {}\nx{:.2}",
            lives.0,
            if lives.0 == 1 { "LIFE" } else { "LIVES" },
            score.multiplier
        );
        if value.0 != line {
            value.0 = line;
        }
    }
    if let Ok(mut text) = hint.single_mut() {
        let line = if parry.active > 0. {
            ""
        } else if graze.value < cost && hints.charge > 0. {
            "Graze to charge  /  Shift or LB for range"
        } else if graze.value >= cost && parry.cooldown <= 0. && hints.ready > 0. {
            "Reflect  /  Right click, K, B or Circle"
        } else {
            ""
        };
        if text.0 != line {
            text.0 = line.into();
        }
    }
}

pub(super) fn gate_legend(
    badges: Query<(&PerkPickup, &PlanePos)>,
    assets: Res<PerkAssets>,
    mut gate: Query<&mut Node, (With<HudGate>, Without<GateRow>)>,
    mut rows: Query<(&GateRow, &mut Node)>,
    mut icons: Query<(&GateIcon, &mut ImageNode)>,
    mut labels: Query<(&GateText, &mut Text)>,
) {
    let Ok(mut panel) = gate.single_mut() else {
        return;
    };
    let mut offered: Vec<_> = badges.iter().collect();
    offered.sort_by(|a, b| b.1.curr.y.total_cmp(&a.1.curr.y));
    let display = if offered.is_empty() {
        Display::None
    } else {
        Display::Flex
    };
    if panel.display != display {
        panel.display = display;
    }
    if offered.is_empty() {
        return;
    }
    for (row, mut node) in &mut rows {
        let display = if row.0 < offered.len() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for (index, mut icon) in &mut icons {
        if let Some((badge, _)) = offered.get(index.0)
            && let Some(asset) = assets.icon(badge.perk)
            && icon.image != asset.image
        {
            icon.image = asset.image.clone();
        }
    }
    for (index, mut text) in &mut labels {
        if let Some((badge, _)) = offered.get(index.0) {
            let lane = ["TOP", "MID", "LOW"][index.0];
            let line = format!("{lane}   {:<12}  {}", badge.perk.name(), badge.perk.blurb());
            if text.0 != line {
                text.0 = line;
            }
        }
    }
}

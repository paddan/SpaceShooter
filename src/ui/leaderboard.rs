//! Leaderboard table shared by the title screen and the end screens.
use bevy::prelude::*;

use crate::mechanics::leaderboard::{Entry, Leaderboard};

const ROW: Color = Color::srgb(0.88, 0.88, 0.88);
const AI_ROW: Color = Color::srgb(0.69, 0.77, 0.86);
const HIGHLIGHT: Color = Color::srgb(0.98, 0.75, 0.39);

/// Rows to show: the top `count`, plus the highlighted run below them if it missed the cut.
pub(crate) fn visible(board: &Leaderboard, count: usize, highlight: Option<usize>) -> Vec<usize> {
    let mut rows: Vec<usize> = (0..board.entries.len().min(count)).collect();
    if let Some(rank) = highlight
        && rank >= count
        && rank < board.entries.len()
    {
        rows.push(rank);
    }
    rows
}

fn cell(text: impl Into<String>, width: f32, right: bool, size: f32, color: Color) -> impl Bundle {
    (
        Node {
            width: Val::Px(width * size),
            justify_content: if right {
                JustifyContent::FlexEnd
            } else {
                JustifyContent::FlexStart
            },
            overflow: Overflow::clip_x(),
            ..default()
        },
        children![(
            Text::new(text),
            TextFont::from_font_size(size),
            TextColor(color),
            TextLayout::no_wrap(),
        )],
    )
}

fn spawn_row(parent: &mut ChildSpawnerCommands, rank: usize, entry: &Entry, color: Color, size: f32) {
    parent
        .spawn(Node {
            column_gap: Val::Px(size * 0.8),
            ..default()
        })
        .with_children(|row| {
            row.spawn(cell(format!("{}.", rank + 1), 2.4, true, size, color));
            row.spawn(cell(entry.score.to_string(), 5.0, true, size, color));
            row.spawn(cell(entry.pilot_label(), 15.0, false, size, color));
            row.spawn(cell(entry.difficulty.clone(), 5.0, false, size, color));
            row.spawn(cell(
                format!("{}{}", entry.level, if entry.victory { "  WIN" } else { "" }),
                9.0,
                false,
                size,
                color,
            ));
        });
}

/// A titled table of the top `count` runs. The highlighted run is drawn in gold.
pub(crate) fn spawn_table(
    parent: &mut ChildSpawnerCommands,
    board: &Leaderboard,
    count: usize,
    highlight: Option<usize>,
    size: f32,
) {
    if board.entries.is_empty() {
        return;
    }
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(size * 0.25),
            ..default()
        })
        .with_children(|table| {
            table.spawn((
                Text::new("LEADERBOARD"),
                TextFont::from_font_size(size),
                TextColor(HIGHLIGHT),
            ));
            let rows = visible(board, count, highlight);
            for (i, &rank) in rows.iter().enumerate() {
                if i > 0 && rank > rows[i - 1] + 1 {
                    table.spawn((Text::new("..."), TextFont::from_font_size(size), TextColor(ROW)));
                }
                let entry = &board.entries[rank];
                let color = if Some(rank) == highlight {
                    HIGHLIGHT
                } else if entry.ai {
                    AI_ROW
                } else {
                    ROW
                };
                spawn_row(table, rank, entry, color, size);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_below_the_cut_is_shown_after_the_top() {
        let entries = (0..9)
            .map(|i| Entry {
                pilot: format!("p{i}"),
                ai: false,
                enemy_ai: None,
                score: 100 - i,
                level: "Savanna".into(),
                victory: false,
                difficulty: "NORMAL".into(),
                lives: 0,
                time_s: 0.,
                when: 0,
            })
            .collect();
        let board = Leaderboard { entries };
        assert_eq!(visible(&board, 5, None), [0, 1, 2, 3, 4]);
        assert_eq!(visible(&board, 5, Some(2)), [0, 1, 2, 3, 4]);
        assert_eq!(visible(&board, 5, Some(7)), [0, 1, 2, 3, 4, 7]);
        assert_eq!(visible(&Leaderboard::default(), 5, Some(0)), Vec::<usize>::new());
    }
}

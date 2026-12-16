//! A shared leaderboard of manual and AI runs, ranked by score.
//!
//! Stored as RON next to the high score, so tests and MCP sessions that move
//! [`HighScorePath`] also move the leaderboard. A missing or corrupt file means
//! an empty board and never stops the game.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{
    difficulty::Difficulty,
    lives::Lives,
    score::{HighScorePath, Score},
};
use crate::{
    level::{
        data::LevelData,
        timeline::{CurrentLevel, LevelClock},
    },
    state::AppState,
};

/// Entries kept on disk.
pub const MAX_ENTRIES: usize = 100;
/// Pilot name of manual runs.
pub const MANUAL_PILOT: &str = "Player";

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Entry {
    /// "Player" or the AI profile name.
    pub pilot: String,
    pub ai: bool,
    /// Profile that commanded the enemies, when one did.
    #[serde(default)]
    pub enemy_ai: Option<String>,
    pub score: u64,
    /// Level display name.
    pub level: String,
    pub victory: bool,
    /// Difficulty name; boards saved before difficulties existed were Normal.
    #[serde(default = "normal")]
    pub difficulty: String,
    pub lives: u8,
    /// Seconds into the level when the run ended.
    pub time_s: f32,
    /// Seconds since the Unix epoch.
    pub when: u64,
}

impl Entry {
    /// The pilot, and the enemy commander when there was one: "Player vs B".
    pub fn pilot_label(&self) -> String {
        match &self.enemy_ai {
            Some(profile) => format!("{} vs {profile}", self.pilot),
            None => self.pilot.clone(),
        }
    }
}

fn normal() -> String {
    Difficulty::Normal.name().into()
}

#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Leaderboard {
    /// Best first.
    pub entries: Vec<Entry>,
}

/// Index of the run that just ended, while its end screen shows.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LastPlacement(pub Option<usize>);

impl Leaderboard {
    /// Inserts a run and returns its index. Ties keep the earlier run ahead.
    /// Runs that fall off the end return `None`.
    pub fn insert(&mut self, entry: Entry) -> Option<usize> {
        let rank = self.entries.partition_point(|e| e.score >= entry.score);
        self.entries.insert(rank, entry);
        self.entries.truncate(MAX_ENTRIES);
        (rank < self.entries.len()).then_some(rank)
    }
}

/// `leaderboard.ron` beside the real high score; elsewhere named after the score file,
/// so parallel tests with their own score files never share a board.
pub fn leaderboard_path(high_score: &Path) -> PathBuf {
    if high_score.file_name().is_some_and(|n| n == "highscore.ron") {
        high_score.with_file_name("leaderboard.ron")
    } else {
        high_score.with_extension("leaderboard.ron")
    }
}

pub fn load(path: &Path) -> Leaderboard {
    let mut entries: Vec<Entry> = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| ron::from_str(&text).ok())
        .unwrap_or_default();
    entries.sort_by_key(|e| std::cmp::Reverse(e.score));
    entries.truncate(MAX_ENTRIES);
    Leaderboard { entries }
}

/// Writes through a temporary file so a crash never leaves half a board.
pub fn save(path: &Path, board: &Leaderboard) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let text = ron::ser::to_string_pretty(&board.entries, Default::default())
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temp, text)?;
    std::fs::rename(temp, path)
}

fn load_at_startup(path: Res<HighScorePath>, mut board: ResMut<Leaderboard>) {
    *board = load(&leaderboard_path(&path.0));
}

/// Records the run as it ends. The capture harness flies an invincible pilot and is left out.
pub(crate) fn record_run(
    ai: Option<Res<crate::ui::ai::Flight>>,
    commander: Option<Res<crate::ui::enemy_ai::Commander>>,
    session: Option<Res<crate::playtest::Session>>,
    state: Res<State<AppState>>,
    score: Res<Score>,
    lives: Res<Lives>,
    level: Option<Res<LevelData>>,
    current: Option<Res<CurrentLevel>>,
    clock: Option<Res<LevelClock>>,
    path: Res<HighScorePath>,
    difficulty: Option<Res<Difficulty>>,
    mut board: ResMut<Leaderboard>,
    mut placement: ResMut<LastPlacement>,
) {
    placement.0 = None;
    if crate::render::capture::enabled() {
        return;
    }
    let pilot = match (&ai, &session) {
        (Some(flight), _) => flight.pilot_name().to_owned(),
        (None, Some(_)) => "MCP pilot".to_owned(),
        _ => MANUAL_PILOT.to_owned(),
    };
    let entry = Entry {
        ai: ai.is_some() || session.is_some(),
        pilot,
        enemy_ai: commander.map(|c| c.name().to_owned()),
        score: score.points,
        level: level
            .map(|l| l.name.clone())
            .or_else(|| current.map(|c| c.id.clone()))
            .unwrap_or_default(),
        victory: *state.get() == AppState::Victory,
        difficulty: difficulty.map_or(Difficulty::Normal, |d| *d).name().into(),
        lives: lives.0,
        time_s: clock.map_or(0., |c| c.t),
        when: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    };
    placement.0 = board.insert(entry);
    if let Err(error) = save(&leaderboard_path(&path.0), &board) {
        warn!("Could not save the leaderboard: {error}");
    }
}

pub struct LeaderboardPlugin;

impl Plugin for LeaderboardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Leaderboard>()
            .init_resource::<LastPlacement>()
            .add_systems(Startup, load_at_startup)
            .add_systems(OnEnter(AppState::Victory), record_run)
            .add_systems(OnEnter(AppState::GameOver), record_run);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(pilot: &str, score: u64) -> Entry {
        Entry {
            pilot: pilot.into(),
            ai: pilot != MANUAL_PILOT,
            enemy_ai: None,
            score,
            level: "Savanna".into(),
            victory: false,
            difficulty: "HARD".into(),
            lives: 0,
            time_s: 12.5,
            when: 1,
        }
    }

    #[test]
    fn ranks_by_score_keeps_ties_stable_and_caps_the_board() {
        let mut board = Leaderboard::default();
        assert_eq!(board.insert(entry("Player", 100)), Some(0));
        assert_eq!(board.insert(entry("omlx/a", 300)), Some(0));
        assert_eq!(board.insert(entry("omlx/b", 100)), Some(2));
        let order: Vec<_> = board.entries.iter().map(|e| e.pilot.as_str()).collect();
        assert_eq!(order, ["omlx/a", "Player", "omlx/b"]);
        for i in 0..MAX_ENTRIES {
            board.insert(entry("filler", 1000 + i as u64));
        }
        assert_eq!(board.entries.len(), MAX_ENTRIES);
        assert_eq!(board.insert(entry("late", 0)), None);
    }

    #[test]
    fn round_trips_on_disk_and_survives_corruption() {
        let path = std::env::temp_dir().join(format!(
            "ss-leaderboard-test-{}.ron",
            std::process::id()
        ));
        let mut board = Leaderboard::default();
        board.insert(entry("Player", 50));
        board.insert(entry("omlx/qwen", 90));
        save(&path, &board).unwrap();
        assert_eq!(load(&path), board);
        // Boards from before difficulties load as Normal.
        std::fs::write(
            &path,
            r#"[(pilot:"Player",ai:false,score:5,level:"Savanna",victory:false,lives:1,time_s:2.0,when:3)]"#,
        )
        .unwrap();
        assert_eq!(load(&path).entries[0].difficulty, "NORMAL");
        std::fs::write(&path, "not ron").unwrap();
        assert!(load(&path).entries.is_empty());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn vs_runs_round_trip_and_old_boards_load() {
        let path = std::env::temp_dir().join(format!("ss-leaderboard-vs-{}.ron", std::process::id()));
        let mut board = Leaderboard::default();
        let mut versus = entry("Player", 70);
        versus.enemy_ai = Some("B".into());
        assert_eq!(versus.pilot_label(), "Player vs B");
        assert_eq!(entry("Player", 1).pilot_label(), "Player");
        board.insert(versus);
        save(&path, &board).unwrap();
        assert_eq!(load(&path), board);
        assert_eq!(load(&path).entries[0].enemy_ai.as_deref(), Some("B"));
        std::fs::write(
            &path,
            r#"[(pilot:"Player",ai:false,score:5,level:"Savanna",victory:false,lives:1,time_s:2.0,when:3)]"#,
        )
        .unwrap();
        assert_eq!(load(&path).entries[0].enemy_ai, None);
        std::fs::remove_file(path).unwrap();
    }
}

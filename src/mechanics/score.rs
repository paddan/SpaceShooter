//! Score, the combo multiplier and the high score on disk.
//!
//! The high score is a single unsigned integer stored as RON in the user's
//! application-data directory. A missing or corrupt file simply means zero, so
//! a broken file never prevents the game from starting.

use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::combat::EnemyKilled;
use crate::core::GameSet;
use crate::state::AppState;

/// Current run score and the multiplier applied to every award.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Score {
    pub points: u64,
    pub multiplier: f32,
    /// Fixed for the run by the difficulty; never reset by hits.
    pub scale: f32,
}

impl Default for Score {
    fn default() -> Self {
        Self {
            points: 0,
            multiplier: 1.0,
            scale: 1.0,
        }
    }
}

/// Adds an award scaled by the current multiplier and the difficulty, rounded
/// to the nearest whole point.
pub fn add_score(score: &mut Score, base: u32) {
    score.points += (base as f32 * score.multiplier * score.scale).round() as u64;
}

/// The best score ever recorded.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HighScore(pub u64);

/// Where the high score is read from and written to.
///
/// A resource instead of a constant so tests can point it at a temporary
/// directory.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct HighScorePath(pub PathBuf);

impl Default for HighScorePath {
    /// Tests get a per-process temporary file so they never touch the
    /// player's real record.
    fn default() -> Self {
        if cfg!(test) {
            Self(std::env::temp_dir().join(format!(
                "spaceshooter-test-highscore-{}.ron",
                std::process::id()
            )))
        } else {
            Self(high_score_path())
        }
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The player's saved data: high score, leaderboard and AI profiles.
pub fn data_dir() -> PathBuf {
    home().join(".space_shooter")
}

/// Path of the high score file: `~/.space_shooter/highscore.ron`.
pub fn high_score_path() -> PathBuf {
    data_dir().join("highscore.ron")
}

/// Moves saved data from the old `~/Library/Application Support/SpaceShooter`
/// folder into [`data_dir`]. A file that already exists in the new place wins.
pub fn migrate_legacy_data() {
    migrate_files(
        &home().join("Library/Application Support/SpaceShooter"),
        &data_dir(),
    );
}

fn migrate_files(old: &Path, new: &Path) {
    for name in ["highscore.ron", "leaderboard.ron", "ai-profiles.json"] {
        let (from, to) = (old.join(name), new.join(name));
        if !from.is_file() || to.exists() {
            continue;
        }
        let moved = std::fs::create_dir_all(new)
            .and_then(|_| std::fs::rename(&from, &to).or_else(|_| std::fs::copy(&from, &to).map(|_| ())));
        match moved {
            // Runs before Bevy's logger starts.
            Ok(()) => eprintln!("Moved {} to {}", from.display(), to.display()),
            Err(error) => eprintln!("Could not move {}: {error}", from.display()),
        }
    }
}

/// Reads the high score, returning zero when the file is missing or corrupt.
pub fn load_high_score(path: &Path) -> u64 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| ron::from_str::<u64>(&text).ok())
        .unwrap_or(0)
}

/// Writes the high score, creating the containing directory if needed.
pub fn save_high_score(path: &Path, value: u64) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }

    let text = ron::to_string(&value)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    std::fs::write(path, text)
}

/// Adds the score carried by every enemy kill, scaled by the multiplier.
fn award_kill_score(mut killed: MessageReader<EnemyKilled>, mut score: ResMut<Score>) {
    for event in killed.read() {
        add_score(&mut score, event.score);
    }
}

/// Loads [`HighScore`] from [`HighScorePath`] at startup.
fn load_high_score_at_startup(path: Res<HighScorePath>, mut high: ResMut<HighScore>) {
    high.0 = load_high_score(&path.0);
}

/// Whether the run that just ended set a new high score.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NewHighScore(pub bool);

/// Saves the run's score when it beats the record. Runs as a run ends, before
/// a continue resets the score, so game overs count as well as victories.
pub(crate) fn record_high_score(
    ai: Option<Res<crate::ui::ai::Flight>>,
    commander: Option<Res<crate::ui::enemy_ai::Commander>>,
    score: Res<Score>,
    path: Res<HighScorePath>,
    mut high: ResMut<HighScore>,
    mut new_record: ResMut<NewHighScore>,
) {
    new_record.0 = ai.is_none() && commander.is_none() && score.points > high.0;
    if new_record.0 {
        high.0 = score.points;
        if let Err(error) = save_high_score(&path.0, high.0) {
            warn!("Could not save the high score: {error}");
        }
    }
}

/// Wires up score, high score and its startup load.
pub struct ScorePlugin;

impl Plugin for ScorePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Score>()
            .init_resource::<HighScore>()
            .init_resource::<HighScorePath>()
            .init_resource::<NewHighScore>()
            .add_systems(Startup, load_high_score_at_startup)
            .add_systems(OnEnter(AppState::Victory), record_high_score)
            .add_systems(OnEnter(AppState::GameOver), record_high_score)
            .add_systems(
                FixedUpdate,
                award_kill_score.in_set(GameSet::Resolve),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_files_move_once_without_overwriting() {
        let root = std::env::temp_dir().join(format!("ss-migrate-{}", std::process::id()));
        let (old, new) = (root.join("old"), root.join("new"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("highscore.ron"), "7").unwrap();
        std::fs::write(old.join("ai-profiles.json"), "old").unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("ai-profiles.json"), "new").unwrap();
        migrate_files(&old, &new);
        assert_eq!(std::fs::read_to_string(new.join("highscore.ron")).unwrap(), "7");
        assert!(!old.join("highscore.ron").exists());
        assert_eq!(std::fs::read_to_string(new.join("ai-profiles.json")).unwrap(), "new");
        assert!(!new.join("leaderboard.ron").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn score_uses_multiplier() {
        let mut score = Score {
            points: 0,
            multiplier: 2.5,
            ..default()
        };
        add_score(&mut score, 100);
        assert_eq!(score.points, 250);
    }

    #[test]
    fn kills_award_multiplied_score() {
        use crate::state::AppState;
        use bevy::state::app::StatesPlugin;
        use bevy::time::Fixed;
        use std::time::Duration;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();

        app.world_mut().resource_mut::<Score>().multiplier = 2.0;
        app.world_mut()
            .resource_mut::<Messages<EnemyKilled>>()
            .write(EnemyKilled {
                entity: Entity::PLACEHOLDER,
                pos: Vec2::ZERO,
                score: 100,
                drop: None,
                captive: None,
                swarm: None,
                organic: false,
                radius: 0.5,
            });

        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(1.0 / 120.0));
        app.world_mut().run_schedule(FixedUpdate);

        assert_eq!(app.world().resource::<Score>().points, 200);
    }

    #[test]
    fn high_score_roundtrip_and_corrupt_file() {
        let dir = std::env::temp_dir().join(format!(
            "space_shooter_highscore_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let path = dir.join("nested").join("highscore.ron");

        save_high_score(&path, 1234).expect("save should create the directory");
        assert_eq!(load_high_score(&path), 1234);

        std::fs::write(&path, "this is not a number {").expect("write garbage");
        assert_eq!(load_high_score(&path), 0);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_commander_run_never_sets_the_manual_high_score() {
        use crate::ui::enemy_ai::Commander;
        let path = std::env::temp_dir().join(format!("ss-commander-high-{}.ron", std::process::id()));
        save_high_score(&path, 100).unwrap();
        let mut app = App::new();
        app.insert_resource(Score { points: 500, ..default() })
            .insert_resource(HighScorePath(path.clone()))
            .insert_resource(HighScore(100))
            .init_resource::<NewHighScore>()
            .insert_resource(Commander::new(crate::ai::Provider::Compatible.preset()))
            .add_systems(Update, record_high_score);
        app.update();
        assert!(!app.world().resource::<NewHighScore>().0);
        assert_eq!(app.world().resource::<HighScore>().0, 100);
        assert_eq!(load_high_score(&path), 100);
        app.world_mut().remove_resource::<Commander>();
        app.update();
        assert!(app.world().resource::<NewHighScore>().0);
        assert_eq!(load_high_score(&path), 500);
        std::fs::remove_file(path).unwrap();
    }
}

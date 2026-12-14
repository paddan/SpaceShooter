//! Five difficulty steps, from Coward to Insane.
//!
//! Difficulty scales what the levels already define instead of adding content:
//! enemy and boss health, enemy bullet speed, how often regular enemies fire,
//! the lives a run starts with and the points every award is worth. Normal
//! changes nothing, so level tuning and tests keep their meaning.

use bevy::prelude::*;

use super::{lives::Lives, score::Score, wingmen::Wingman};
use crate::{
    combat::{Bullet, Faction, Health},
    player::Player,
};

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Difficulty {
    Coward,
    Easy,
    #[default]
    Normal,
    Hard,
    Insane,
}

impl Difficulty {
    pub const ALL: [Difficulty; 5] = [
        Difficulty::Coward,
        Difficulty::Easy,
        Difficulty::Normal,
        Difficulty::Hard,
        Difficulty::Insane,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Coward => "COWARD",
            Self::Easy => "EASY",
            Self::Normal => "NORMAL",
            Self::Hard => "HARD",
            Self::Insane => "INSANE",
        }
    }

    /// The step `step` places along the list, wrapping around.
    pub fn moved(self, step: i32) -> Self {
        let at = Self::ALL.iter().position(|d| *d == self).unwrap_or(2) as i32;
        Self::ALL[(at + step).rem_euclid(Self::ALL.len() as i32) as usize]
    }

    /// Lives a run or a continue starts with.
    pub fn lives(self) -> u8 {
        match self {
            Self::Coward => 5,
            Self::Easy => 4,
            Self::Normal | Self::Hard => 3,
            Self::Insane => 1,
        }
    }

    /// Factor on enemy and boss health.
    pub fn health(self) -> f32 {
        [0.5, 0.75, 1.0, 1.4, 2.0][self as usize]
    }

    /// Factor on enemy bullet speed.
    pub fn bullet_speed(self) -> f32 {
        [0.6, 0.8, 1.0, 1.2, 1.45][self as usize]
    }

    /// Factor on the number of enemies in each wave and flock.
    pub fn enemy_factor(self) -> f32 {
        [0.5, 0.75, 1.0, 1.35, 1.75][self as usize]
    }

    /// Enemies a wave of `count` brings. A wave never shrinks to nothing.
    pub fn enemy_count(self, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        ((count as f32 * self.enemy_factor()).round() as u32).max(1)
    }

    /// Factor on the time between regular enemies' shots.
    pub fn fire_interval(self) -> f32 {
        [1.8, 1.3, 1.0, 0.8, 0.6][self as usize]
    }

    /// Factor on every score award, so harder runs rank higher.
    pub fn score(self) -> f32 {
        [0.25, 0.5, 1.0, 1.5, 2.5][self as usize]
    }

    /// One line for the menu and the AI's rules.
    pub fn summary(self) -> String {
        format!(
            "{} lives, enemies x{}, enemy health x{}, bullet speed x{}, enemy fire every x{}, score x{}",
            self.lives(),
            self.enemy_factor(),
            self.health(),
            self.bullet_speed(),
            self.fire_interval(),
            self.score()
        )
    }
}

/// Sets the lives and score scale a run starts with.
pub fn apply_to_run(world: &mut World) {
    let difficulty = world
        .get_resource::<Difficulty>()
        .copied()
        .unwrap_or_default();
    world.insert_resource(Lives(difficulty.lives()));
    if let Some(mut score) = world.get_resource_mut::<Score>() {
        score.scale = difficulty.score();
    }
}

fn speed_up_enemy_bullets(
    add: On<Add<Bullet>>,
    difficulty: Option<Res<Difficulty>>,
    mut bullets: Query<&mut Bullet>,
) {
    let factor = difficulty.map_or(1.0, |d| d.bullet_speed());
    if factor != 1.0
        && let Ok(mut bullet) = bullets.get_mut(add.entity)
        && bullet.faction == Faction::Enemy
    {
        bullet.vel *= factor;
    }
}

fn scale_enemy_health(
    add: On<Add<Health>>,
    difficulty: Option<Res<Difficulty>>,
    mut targets: Query<&mut Health, (Without<Player>, Without<Wingman>)>,
) {
    let factor = difficulty.map_or(1.0, |d| d.health());
    if factor != 1.0
        && let Ok(mut health) = targets.get_mut(add.entity)
    {
        health.max = ((health.max as f32 * factor).round() as i32).max(1);
        health.hp = ((health.hp as f32 * factor).round() as i32).max(1);
    }
}

pub struct DifficultyPlugin;

impl Plugin for DifficultyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Difficulty>()
            .add_observer(speed_up_enemy_bullets)
            .add_observer(scale_enemy_health);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_wrap_and_normal_changes_nothing() {
        assert_eq!(Difficulty::Normal.moved(1), Difficulty::Hard);
        assert_eq!(Difficulty::Insane.moved(1), Difficulty::Coward);
        assert_eq!(Difficulty::Coward.moved(-1), Difficulty::Insane);
        let n = Difficulty::Normal;
        assert_eq!(
            (n.health(), n.bullet_speed(), n.fire_interval(), n.score()),
            (1., 1., 1., 1.)
        );
        assert_eq!(n.lives(), super::super::lives::STARTING_LIVES);
        for pair in Difficulty::ALL.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(a.lives() >= b.lives() && a.health() < b.health());
            assert!(a.bullet_speed() < b.bullet_speed() && a.fire_interval() > b.fire_interval());
            assert!(a.score() < b.score() && a.enemy_factor() < b.enemy_factor());
        }
        assert_eq!(n.enemy_count(5), 5);
        assert_eq!(Difficulty::Coward.enemy_count(5), 3);
        assert_eq!(Difficulty::Coward.enemy_count(1), 1);
        assert_eq!(Difficulty::Insane.enemy_count(4), 7);
        assert_eq!(Difficulty::Insane.enemy_count(0), 0);
    }

    #[test]
    fn enemies_scale_but_allies_and_player_shots_do_not() {
        let mut app = App::new();
        app.add_plugins(DifficultyPlugin)
            .insert_resource(Difficulty::Insane);
        let world = app.world_mut();
        let shot = |faction| Bullet {
            faction,
            vel: Vec2::new(-10., 0.),
            damage: 1,
        };
        let enemy_shot = world.spawn(shot(Faction::Enemy)).id();
        let player_shot = world.spawn(shot(Faction::Player)).id();
        let enemy = world.spawn(Health { hp: 3, max: 3 }).id();
        let player = world.spawn((Player, Health { hp: 3, max: 3 })).id();
        assert_eq!(world.get::<Bullet>(enemy_shot).unwrap().vel.x, -14.5);
        assert_eq!(world.get::<Bullet>(player_shot).unwrap().vel.x, -10.);
        assert_eq!(world.get::<Health>(enemy).unwrap().max, 6);
        assert_eq!(world.get::<Health>(player).unwrap().max, 3);
    }
}

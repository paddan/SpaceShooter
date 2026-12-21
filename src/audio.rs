//! Mixes short, original sound effects from gameplay events.

use bevy::audio::{AudioPlugin, Volume};
use bevy::prelude::*;

use crate::combat::{EnemyKilled, PlayerHit};
use crate::mechanics::{
    graze::GrazeEvent,
    parry::ParryFired,
    powerups::PowerupCollected,
    wingmen::{WingmanLost, WingmanRescued},
};
use crate::render::vfx::LARGE_EXPLOSION_RADIUS;
use crate::state::AppState;

/// Cues from systems that have no dedicated gameplay event for the sound.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SoundCue {
    Shot,
    Graze,
    Parry,
    Explosion,
    HeavyImpact,
    Hit,
    Rescue,
    WingmanLost,
    Pickup,
    BossEmerge,
    BossPhase,
    Menu,
    Breath,
    Shield,
    Train,
    Lock,
    Watcher,
    /// Phoenix's SOLAR FLARE.
    FlareShot,
    /// Peregrine's TWIN RAILS.
    RailShot,
    /// Manta's TIDAL WAVE.
    WaveShot,
    /// Valkyrie's HEAVY SLUG.
    SlugShot,
    /// Dragonfly's FIREFLIES.
    FireflyShot,
    RicochetPing,
    ArcCrackle,
    BloomPop,
    WellHum,
    WellCollapse,
}

impl SoundCue {
    const ALL: [Self; 27] = [
        Self::Shot,
        Self::Graze,
        Self::Parry,
        Self::Explosion,
        Self::HeavyImpact,
        Self::Hit,
        Self::Rescue,
        Self::WingmanLost,
        Self::Pickup,
        Self::BossEmerge,
        Self::BossPhase,
        Self::Menu,
        Self::Breath,
        Self::Shield,
        Self::Train,
        Self::Lock,
        Self::Watcher,
        Self::FlareShot,
        Self::RailShot,
        Self::WaveShot,
        Self::SlugShot,
        Self::FireflyShot,
        Self::RicochetPing,
        Self::ArcCrackle,
        Self::BloomPop,
        Self::WellHum,
        Self::WellCollapse,
    ];

    /// The sound of `ship`'s primary weapon.
    pub fn for_ship(ship: crate::fleet::Ship) -> SoundCue {
        use crate::fleet::Ship;
        match ship {
            Ship::Phoenix => Self::FlareShot,
            Ship::Peregrine => Self::RailShot,
            Ship::Manta => Self::WaveShot,
            Ship::Valkyrie => Self::SlugShot,
            Ship::Dragonfly => Self::FireflyShot,
        }
    }

    /// Shortest gap between two plays of this cue, if it is rate-limited.
    fn min_gap(self) -> Option<f64> {
        match self {
            Self::Shot | Self::FlareShot | Self::RailShot | Self::WaveShot | Self::SlugShot | Self::FireflyShot => {
                Some(0.08)
            }
            Self::RicochetPing => Some(0.05),
            Self::ArcCrackle | Self::BloomPop => Some(0.06),
            _ => None,
        }
    }

    /// Ducked under the Nightfall train's roar.
    fn ducks(self) -> bool {
        matches!(
            self,
            Self::Shot | Self::Explosion | Self::HeavyImpact | Self::FlareShot | Self::RailShot | Self::WaveShot
                | Self::SlugShot | Self::FireflyShot
        )
    }

    fn settings(self) -> (&'static str, f32) {
        match self {
            Self::Shot => ("shot", 0.25),
            Self::Graze => ("graze", 0.32),
            Self::Parry => ("parry", 0.58),
            Self::Explosion => ("explosion", 0.42),
            Self::HeavyImpact => ("explosion_large", 0.63),
            Self::Hit => ("hit", 0.63),
            Self::Rescue => ("rescue", 0.52),
            Self::WingmanLost => ("wingman_lost", 0.50),
            Self::Pickup => ("pickup", 0.43),
            Self::BossEmerge => ("boss_emerge", 0.54),
            Self::BossPhase => ("boss_phase", 0.62),
            Self::Breath => ("veyra_breath", 0.55),
            Self::Shield => ("veyra_shield", 0.55),
            Self::Train => ("veyra_train", 0.55),
            Self::Lock => ("veyra_lock", 0.55),
            Self::Watcher => ("veyra_watcher", 0.55),
            Self::Menu => ("menu", 0.38),
            Self::FlareShot => ("flare_shot", 0.3),
            Self::RailShot => ("rail_shot", 0.3),
            Self::WaveShot => ("wave_shot", 0.3),
            Self::SlugShot => ("slug_shot", 0.32),
            Self::FireflyShot => ("firefly_shot", 0.28),
            Self::RicochetPing => ("ricochet_ping", 0.3),
            Self::ArcCrackle => ("arc_crackle", 0.36),
            Self::BloomPop => ("bloom_pop", 0.45),
            Self::WellHum => ("well_hum", 0.45),
            Self::WellCollapse => ("well_collapse", 0.55),
        }
    }
}

/// A sound that plays for as long as its entity lives.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loop(pub LoopSound);

/// The looping sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopSound {
    /// AURORA's beam.
    BeamHum,
    /// SINGULARITY's well while it holds.
    WellHum,
}

impl LoopSound {
    const ALL: [Self; 2] = [Self::BeamHum, Self::WellHum];

    fn settings(self) -> (&'static str, f32) {
        match self {
            Self::BeamHum => ("beam_hum", 0.3),
            Self::WellHum => ("well_hum", 0.45),
        }
    }
}

/// Set on a [`Loop`] while the game is paused.
#[derive(Component, Debug, Clone, Copy)]
pub struct LoopPaused;

#[derive(Resource)]
struct Sounds {
    cues: [Handle<AudioSource>; SoundCue::ALL.len()],
    loops: [Handle<AudioSource>; LoopSound::ALL.len()],
}

fn load_sounds(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Sounds {
        cues: SoundCue::ALL.map(|cue| assets.load(format!("audio/{}.ogg", cue.settings().0))),
        loops: LoopSound::ALL.map(|sound| assets.load(format!("audio/{}.ogg", sound.settings().0))),
    });
}

/// Starts the sound of each new [`Loop`]; despawning the entity stops it.
fn start_loops(mut commands: Commands, sounds: Res<Sounds>, loops: Query<(Entity, &Loop), Added<Loop>>) {
    for (entity, sound) in &loops {
        let (_, volume) = sound.0.settings();
        commands.entity(entity).insert((
            AudioPlayer::new(sounds.loops[sound.0 as usize].clone()),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(volume)),
        ));
    }
}

fn pause_loops(mut commands: Commands, loops: Query<(Entity, Option<&AudioSink>), With<Loop>>) {
    for (entity, sink) in &loops {
        if let Some(sink) = sink {
            sink.pause();
        }
        commands.entity(entity).insert(LoopPaused);
    }
}

fn resume_loops(mut commands: Commands, loops: Query<(Entity, Option<&AudioSink>), With<LoopPaused>>) {
    for (entity, sink) in &loops {
        if let Some(sink) = sink {
            sink.play();
        }
        commands.entity(entity).remove::<LoopPaused>();
    }
}

fn graze_pitch(combo: u32) -> f32 {
    1.0 + 0.04 * combo.min(15) as f32
}

#[derive(Default)]
struct LastSound {
    graze: Option<f64>,
    train: Option<f64>,
    cues: [Option<f64>; SoundCue::ALL.len()],
}

fn allow_sound(last: &mut Option<f64>, now: f64, interval: f64) -> bool {
    if last.is_none_or(|previous| now - previous >= interval) {
        *last = Some(now);
        true
    } else {
        false
    }
}

fn play_cues(
    mut commands: Commands,
    sounds: Res<Sounds>,
    time: Res<Time<Real>>,
    mut last: Local<LastSound>,
    mut cues: MessageReader<SoundCue>,
    mut grazes: MessageReader<GrazeEvent>,
    mut parries: MessageReader<ParryFired>,
    mut kills: MessageReader<EnemyKilled>,
    collapsing: Option<Res<crate::render::enemy_motion::CollapsingEnemies>>,
    mut hits: MessageReader<PlayerHit>,
    mut rescues: MessageReader<WingmanRescued>,
    mut losses: MessageReader<WingmanLost>,
    mut pickups: MessageReader<PowerupCollected>,
) {
    let now = time.elapsed_secs_f64();
    let mut pending = [false; SoundCue::ALL.len()];
    for cue in cues.read() {
        pending[*cue as usize] = true;
    }
    if pending[SoundCue::Train as usize] { last.train = Some(now); }
    let combo = grazes.read().map(|graze| graze.combo).max();
    pending[SoundCue::Graze as usize] |= combo.is_some();
    if pending[SoundCue::Graze as usize] {
        pending[SoundCue::Graze as usize] = allow_sound(&mut last.graze, now, 0.045);
    }
    for cue in SoundCue::ALL {
        if let Some(gap) = cue.min_gap()
            && pending[cue as usize]
        {
            pending[cue as usize] = allow_sound(&mut last.cues[cue as usize], now, gap);
        }
    }
    // `|=` keeps cues that a system wrote directly as `SoundCue`.
    pending[SoundCue::Parry as usize] |= parries.read().count() > 0;
    pending[SoundCue::Hit as usize] |= hits.read().count() > 0;
    pending[SoundCue::Rescue as usize] |= rescues.read().count() > 0;
    pending[SoundCue::WingmanLost as usize] |= losses.read().count() > 0;
    pending[SoundCue::Pickup as usize] |= pickups.read().count() > 0;
    for kill in kills.read() {
        // A collapsing wreck booms when it explodes, not at the moment of death.
        if collapsing.as_ref().is_some_and(|c| c.0.contains(&kill.entity)) {
            continue;
        }
        let cue = if kill.radius >= LARGE_EXPLOSION_RADIUS {
            SoundCue::HeavyImpact
        } else {
            SoundCue::Explosion
        };
        pending[cue as usize] = true;
    }
    // The heavy blast already has a sharp transient for a volley of kills.
    pending[SoundCue::Explosion as usize] &= !pending[SoundCue::HeavyImpact as usize];

    for cue in SoundCue::ALL {
        if !pending[cue as usize] {
            continue;
        }
        let pitch = if cue == SoundCue::Graze {
            graze_pitch(combo.unwrap_or(0))
        } else {
            1.0
        };
        let (_, mut volume) = cue.settings();
        if cue.ducks()
            && last.train.is_some_and(|t| (0.85..1.65).contains(&(now-t))) {
            volume *= 0.32;
        }
        commands.spawn((
            AudioPlayer::new(sounds.cues[cue as usize].clone()),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(volume))
                .with_speed(pitch),
        ));
    }
}

pub(crate) struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SoundCue>()
            .add_systems(OnEnter(AppState::Paused), pause_loops)
            .add_systems(OnExit(AppState::Paused), resume_loops);
        if app.is_plugin_added::<AudioPlugin>() {
            // Silent runs for automated captures and tests on a desk.
            if std::env::var_os("SPACESHOOTER_MUTE").is_some() {
                app.insert_resource(bevy::audio::GlobalVolume::new(Volume::SILENT));
            }
            app.add_systems(Startup, load_sounds)
                .add_systems(Update, (play_cues, start_loops).run_if(resource_exists::<Sounds>));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::Ship;

    #[test]
    fn every_weapon_cue_has_a_file_and_a_sane_volume() {
        for cue in SoundCue::ALL {
            let (stem, volume) = cue.settings();
            assert!(std::path::Path::new("assets/audio").join(format!("{stem}.ogg")).exists(), "{stem}");
            assert!(volume > 0. && volume <= 1.);
        }
        assert_eq!(SoundCue::for_ship(Ship::Valkyrie), SoundCue::SlugShot);
    }

    #[test]
    fn loops_pause_with_the_game() {
        let mut app = crate::combat::testkit::app();
        let hum = app.world_mut().spawn(Loop(LoopSound::BeamHum)).id();
        let set = |app: &mut App, state| {
            app.world_mut().resource_mut::<NextState<AppState>>().set(state);
            app.update();
        };
        set(&mut app, AppState::Paused);
        assert!(app.world().get::<LoopPaused>(hum).is_some());
        set(&mut app, AppState::Playing);
        assert!(app.world().get::<LoopPaused>(hum).is_none());
    }

    #[test]
    fn graze_pitch_scales_and_caps() {
        assert_eq!(graze_pitch(0), 1.0);
        assert!((graze_pitch(15) - 1.6).abs() < 1e-6);
        assert_eq!(graze_pitch(40), graze_pitch(15));
    }

    #[test]
    fn bundled_sounds_decode() {
        use bevy::audio::Decodable;

        for cue in SoundCue::ALL {
            let name = cue.settings().0;
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets/audio")
                .join(format!("{name}.ogg"));
            let bytes = std::fs::read(file).unwrap();
            let source = AudioSource {
                bytes: bytes.into(),
            };
            assert_eq!(source.decoder().take(1400).count(), 1400, "{name}");
        }
    }
}

//! Visual effects: particles, parry shockwave, screen shake and hit flash.
//!
//! Particles are GPU effects from `bevy_hanabi`. One-shot bursts (graze
//! sparks, explosions, sand splashes) are short-lived effect entities spawned
//! at the event position; engine flames are continuous effects parented to
//! the player and wingmen; the sandstorm is four continuous layers
//! ([`sandstorm_layers`]) whose strength follows the storm and its gusts. Only
//! the sparse front streaks reach the gameplay plane, so the dust never hides
//! bullets or ships.
//!
//! Everything degrades gracefully headless: without the particle, mesh or
//! material asset stores, the gameplay-facing state (screen shake, flash and
//! shockwave timers) still runs, so it can be tested with `MinimalPlugins`.

use bevy::prelude::*;
use bevy_hanabi::{
    AccelModifier, AlphaMode as FxAlpha, Attribute, ColorOverLifetimeModifier, EffectAsset,
    EffectMaterial, EffectProperties, EffectSpawner, ExprWriter, Gradient as ParticleGradient, HanabiPlugin,
    LinearDragModifier, OrientMode, OrientModifier, ParticleEffect, ParticleTextureModifier,
    ScalarType, SetAttributeModifier, SimulationSpace, SizeOverLifetimeModifier, SlotDimension,
    SpawnerSettings, VectorType,
};

use super::particle_textures::{SPRITE_SIZE, drop_pixels, puff_pixels, ring_pixels, spark_pixels, sprite_image};

use crate::combat::{BulletKind, BulletVisual, Damaged, EnemyKilled, PlayerHit};
use crate::core::{Collider, PlanePos};
use crate::mechanics::graze::GrazeEvent;
use crate::mechanics::parry::{PARRY_ACTIVE_SECS, PARRY_RADIUS, ParryFired};
use crate::mechanics::wingmen::{WINGMAN_MODEL_SCALE, Wingman, WingmanLost, WingmanRescued};
use crate::player::Player;

use super::dirt::Ground;
use super::scene::SceneLighting;

/// Duration of the parry shockwave ring.
pub const SHOCKWAVE_SECS: f32 = 0.3;
/// Largest camera offset a shake may produce, in world units.
pub const MAX_SHAKE_AMPLITUDE: f32 = 0.15;
/// Shake length when the player is hit.
pub const PLAYER_HIT_SHAKE_SECS: f32 = 0.15;
/// Shake length for a boss phase change (triggered by the boss, Task 14).
pub const BOSS_PHASE_SHAKE_SECS: f32 = 0.25;
/// How long the white hit flash stays on an enemy.
pub const HIT_FLASH_SECS: f32 = 0.07;
/// Kills of enemies at least this large get the big explosion.
pub const LARGE_EXPLOSION_RADIUS: f32 = 0.9;
/// Kills and crashes this close above the ground throw it up.
pub const SAND_SPLASH_HEIGHT: f32 = 1.5;
/// At most one graze spark burst per this many seconds.
const GRAZE_SPARK_INTERVAL: f32 = 0.03;
/// Where the engine flame sits on the player ship, relative to its origin.
const ENGINE_OFFSET: Vec3 = Vec3::new(-0.85, 0.0, 0.0);
/// The flame is simulated in the ship's own space: it is rigidly attached and
/// always points backwards, whichever way the ship moves.
pub const ENGINE_FLAME_SPACE: SimulationSpace = SimulationSpace::Local;
/// Base exhaust velocity and per-axis jitter (±half) of the flame particles.
const FLAME_VELOCITY: Vec3 = Vec3::new(-6.0, 0.0, 0.0);
const FLAME_JITTER: Vec3 = Vec3::new(1.0, 0.8, 0.8);
/// Extra camera shake for a large kill.
/// Missile exhaust rides with the missile, so it always trails its nozzle.
pub const MISSILE_EXHAUST_SPACE: SimulationSpace = SimulationSpace::Local;
/// Missile smoke is left behind in the world, drawing the flight path.
pub const MISSILE_TRAIL_SPACE: SimulationSpace = SimulationSpace::Global;
const MISSILE_EXHAUST_VELOCITY: Vec3 = Vec3::new(-5.0, 0.0, 0.0);
const MISSILE_EXHAUST_JITTER: Vec3 = Vec3::new(1.0, 0.6, 0.6);

pub(crate) const LARGE_KILL_SHAKE_SECS: f32 = 0.15;
pub(crate) const LARGE_KILL_SHAKE_AMPLITUDE: f32 = 0.08;

/// Ship-local velocity range of the flame particles.
pub fn engine_flame_velocity_bounds() -> (Vec3, Vec3) {
    (FLAME_VELOCITY - FLAME_JITTER * 0.5, FLAME_VELOCITY + FLAME_JITTER * 0.5)
}

/// Flame placement on a ship. Wingmen fly a copy of the player model scaled
/// by [`WINGMAN_MODEL_SCALE`], so their flame is scaled and moved in with it.
pub fn engine_mount(is_wingman: bool) -> Transform {
    let scale = if is_wingman { WINGMAN_MODEL_SCALE } else { 1.0 };
    Transform::from_translation(ENGINE_OFFSET * scale).with_scale(Vec3::splat(scale))
}

/// One layer of the sandstorm: an axis-aligned spawn box in world space,
/// its wind and its look. Four layers at different depths make the storm
/// read as a volume instead of a haze.
#[derive(Debug, Clone, Copy)]
pub struct SandstormLayer {
    pub name: &'static str,
    pub min: Vec3,
    pub max: Vec3,
    pub velocity: Vec3,
    /// Random extra velocity, `±spread` per axis. Its z component is zero.
    pub spread: Vec3,
    pub lifetime: f32,
    /// Particle quad size (x along the wind).
    pub size: Vec3,
    /// HDR colour and alpha.
    pub color: Vec4,
    /// Particles per second at full storm strength.
    pub rate: f32,
    /// Soft rotating puffs instead of thin streaks.
    pub puffy: bool,
}

/// The four sandstorm layers, front to back plus the ground sheet.
///
/// Only the sparse, faint front streaks reach the gameplay plane; the
/// ground sheet stays behind it and below the playfield. The mid-plane dust keeps out of the playfield's centre, so
/// bullets and ships stay readable.
pub fn sandstorm_layers() -> [SandstormLayer; 4] {
    use crate::core::PLAY_HALF_H;
    [
        SandstormLayer {
            name: "storm_front",
            min: Vec3::new(-30.0, -12.0, 1.5),
            max: Vec3::new(36.0, 12.0, 8.0),
            velocity: Vec3::new(-45.0, -1.2, 0.0),
            spread: Vec3::new(6.0, 1.5, 0.0),
            lifetime: 1.4,
            // Dim, dusty and hair-thin: bright amber streaks would read as
            // the player's own shots.
            size: Vec3::new(2.6, 0.018, 0.018),
            color: Vec4::new(0.85, 0.58, 0.32, 0.08),
            rate: 900.0,
            puffy: false,
        },
        SandstormLayer {
            name: "storm_mid",
            // High enough that even the slowest-rising puff never sinks
            // into the playfield during its life.
            min: Vec3::new(-44.0, 8.8, -2.5),
            max: Vec3::new(50.0, 16.0, -1.5),
            velocity: Vec3::new(-16.0, 0.1, 0.0),
            spread: Vec3::new(3.0, 0.2, 0.0),
            lifetime: 4.5,
            size: Vec3::new(9.0, 3.5, 1.0),
            color: Vec4::new(1.25, 0.78, 0.41, 0.16),
            rate: 60.0,
            puffy: true,
        },
        SandstormLayer {
            name: "storm_back",
            min: Vec3::new(-90.0, -14.0, -45.0),
            max: Vec3::new(100.0, 28.0, -20.0),
            velocity: Vec3::new(-24.0, -0.5, 0.0),
            spread: Vec3::new(5.0, 1.5, 0.0),
            lifetime: 6.0,
            size: Vec3::new(26.0, 11.0, 1.0),
            color: Vec4::new(1.15, 0.7, 0.37, 0.16),
            rate: 110.0,
            puffy: true,
        },
        SandstormLayer {
            name: "storm_ground",
            min: Vec3::new(-44.0, -PLAY_HALF_H - 3.0, -30.0),
            // Behind the plane and sinking, so it never covers tanks or low
            // bullets.
            max: Vec3::new(50.0, -PLAY_HALF_H + 1.0, -1.5),
            velocity: Vec3::new(-28.0, -0.1, 0.0),
            spread: Vec3::new(6.0, 0.3, 0.0),
            lifetime: 2.6,
            size: Vec3::new(9.0, 1.6, 1.0),
            color: Vec4::new(1.4, 0.9, 0.5, 0.24),
            rate: 220.0,
            puffy: true,
        },
    ]
}

/// Spawn-rate factor for the sandstorm layers this frame, or `None` while the
/// air is clear. It follows the storm's intensity and gusts, so the dust fades
/// in and out with the storm and thickens in each gust.
pub fn sandstorm_spawning(storm: &super::weather::Storm) -> Option<f32> {
    (storm.intensity > 0.01).then(|| (storm.intensity * storm.gust).clamp(0.0, 1.0))
}

/// The layer's nominal spawn rate, kept so the gusts can scale it.
#[derive(Component, Debug, Clone, Copy)]
struct SandstormRate(f32);

/// Radius of the parry shockwave `t` seconds after the parry: an ease-out
/// from 0 to [`PARRY_RADIUS`], so the ring visibly reaches the reflect range.
pub fn shockwave_radius(t: f32) -> f32 {
    let x = (t / SHOCKWAVE_SECS).clamp(0.0, 1.0);
    PARRY_RADIUS * (1.0 - (1.0 - x) * (1.0 - x))
}

/// Camera shake state. Boss phase changes call [`ScreenShake::trigger`] too.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct ScreenShake {
    /// Length of the current shake.
    pub duration: f32,
    /// Seconds left of the current shake.
    pub remaining: f32,
    /// Peak offset of the current shake, at most [`MAX_SHAKE_AMPLITUDE`].
    pub amplitude: f32,
}

impl ScreenShake {
    /// Starts a shake. A weaker shake never cuts a stronger one short.
    pub fn trigger(&mut self, duration: f32, amplitude: f32) {
        let amplitude = amplitude.clamp(0.0, MAX_SHAKE_AMPLITUDE);
        let active = self.remaining > 0.0;
        if active && self.remaining > duration && self.amplitude >= amplitude {
            return;
        }
        self.amplitude = if active { amplitude.max(self.amplitude) } else { amplitude };
        self.duration = duration.max(1e-3);
        self.remaining = self.duration;
    }

    /// Counts the shake down.
    pub fn tick(&mut self, dt: f32) {
        self.remaining = (self.remaining - dt).max(0.0);
    }

    /// Camera offset at time `t`: a fast wobble whose size falls off linearly
    /// and never exceeds [`ScreenShake::amplitude`].
    pub fn offset(&self, t: f32) -> Vec2 {
        if self.remaining <= 0.0 {
            return Vec2::ZERO;
        }
        let decay = self.remaining / self.duration;
        Vec2::from_angle(t * 97.0) * (t * 61.0).sin() * self.amplitude * decay
    }
}

/// A short white flash on a damaged enemy.
#[derive(Component, Debug, Clone, Copy)]
pub struct HitFlash {
    pub remaining: f32,
}

/// The expanding parry ring.
#[derive(Component, Debug, Clone)]
pub struct Shockwave {
    pub age: f32,
    material: Option<Handle<StandardMaterial>>,
}

/// One-shot effect entities despawn after this many seconds.
#[derive(Component, Debug, Clone, Copy)]
pub struct VfxLifetime(pub f32);

/// Marker for the sandstorm layer emitters.
#[derive(Component, Debug, Clone, Copy)]
pub struct SandstormParticles;

/// Marker for an engine flame effect attached to a ship.
#[derive(Component, Debug, Clone, Copy)]
pub struct EngineFlame;

/// Where a missile's exhaust and smoke attach: at the nozzle, with the
/// bullet's radius scale undone so the effects are designed in world units.
pub fn missile_trail_mount(kind: BulletKind, radius: f32) -> Transform {
    let nozzle = crate::render::projectiles::rocket_spec(kind).nozzle_x();
    Transform::from_xyz(nozzle, 0.0, 0.0).with_scale(Vec3::splat(1.0 / radius.max(1e-3)))
}

/// Marker for the exhaust and smoke attached to a missile.
#[derive(Component, Debug, Clone, Copy)]
pub struct MissileTrail;

/// Shared effect and mesh handles. Empty when the asset stores are missing.
#[derive(Resource, Debug, Clone, Default)]
pub struct VfxAssets {
    /// Draw kills as machines breaking up instead of fireballs and blood.
    pub machines: bool,
    /// The layers of a machine breaking up: small, then large.
    pub wreck: [Vec<WreckLayer>; 2],
    pub graze_spark: Option<Fx>,
    pub blood_small: Option<Fx>,
    pub blood_large: Option<Fx>,
    pub fire_small: Option<Fx>,
    pub fire_large: Option<Fx>,
    pub flash_small: Option<Fx>,
    pub flash_large: Option<Fx>,
    pub smoke_small: Option<Fx>,
    pub smoke_large: Option<Fx>,
    pub sparks_small: Option<Fx>,
    pub sparks_large: Option<Fx>,
    /// Dust and earth thrown up from every kind of ground.
    pub dirt: super::dirt::DirtBank,
    pub ground_dust: Option<Fx>,
    pub damage_smoke: Option<Fx>,
    pub damage_sparks: Option<Fx>,
    pub engine_flame: Option<Fx>,
    pub missile_exhaust: Option<Fx>,
    pub missile_trail: Option<Fx>,
    pub torpedo_wake: Option<Fx>,
    /// A machine rocket's drive: a thin, clean jet and the line it leaves.
    pub ion_jet: Option<Fx>,
    pub ion_line: Option<Fx>,
    pub ring_mesh: Option<Handle<Mesh>>,
    pub flash_mesh: Option<Handle<Mesh>>,
    pub flash_material: Option<Handle<StandardMaterial>>,
    /// The soft glow sprite sparks are drawn with.
    pub spark_sprite: Option<Handle<Image>>,
}

/// Which procedural sprite a particle is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleSprite {
    /// Billowy noise cloud: fire and smoke.
    Puff,
    /// Soft glow; stretched along velocity it is a spark streak.
    Spark,
    Drop,
    /// A thin circle, for a shockwave drawn as one growing particle.
    Ring,
}

/// The layers every explosion is built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Flash,
    Fire,
    Smoke,
    Sparks,
}

/// Layers of an explosion, back to front.
pub fn explosion_layers(_large: bool) -> [Layer; 4] {
    [Layer::Smoke, Layer::Fire, Layer::Sparks, Layer::Flash]
}

/// One effect of a machine's explosion, with its depth and lifetime.
#[derive(Debug, Clone)]
pub struct WreckLayer {
    fx: Option<Fx>,
    depth: f32,
    secs: f32,
}

/// An effect asset together with the sprite it samples.
#[derive(Debug, Clone)]
pub struct Fx {
    pub effect: Handle<EffectAsset>,
    pub image: Handle<Image>,
}

/// Parameters of a one-shot spherical burst.
#[derive(Debug, Clone)]
pub(crate) struct Burst {
    pub(crate) name: &'static str,
    pub(crate) count: f32,
    pub(crate) speed: (f32, f32),
    pub(crate) lifetime: (f32, f32),
    pub(crate) size: f32,
    /// Size at death, as a multiple of `size`.
    pub(crate) size_end: f32,
    /// Length-to-width ratio; > 1 orients the sprite along its velocity.
    pub(crate) stretch: f32,
    pub(crate) colors: Vec<(f32, Vec4)>,
    pub(crate) gravity: f32,
    pub(crate) drag: f32,
    /// Initial velocity bias, added to the random direction.
    pub(crate) bias: Vec3,
    pub(crate) sprite: ParticleSprite,
    pub(crate) additive: bool,
}

impl Burst {
    /// How far the fastest particle travels before it dies, plus its size:
    /// the visible radius of the burst.
    fn reach(&self) -> f32 {
        let (speed, life) = (self.speed.1, self.lifetime.1);
        let travel = if self.drag > 0.0 {
            speed / self.drag * (1.0 - (-self.drag * life).exp())
        } else {
            speed * life
        };
        travel + self.size * self.size_end.max(1.0) * 0.5
    }
}

/// Dark, non-emissive droplets arc outward and fall through the rising smoke.
fn blood_burst(large: bool) -> Burst {
    Burst {
        name: if large { "blood_large" } else { "blood_small" },
        count: if large { 72.0 } else { 26.0 },
        speed: if large { (3.0, 10.0) } else { (1.8, 6.8) },
        lifetime: if large { (0.48, 0.94) } else { (0.31, 0.72) },
        size: if large { 0.23 } else { 0.15 },
        size_end: 0.42,
        stretch: 2.2,
        colors: vec![
            (0.0, Vec4::new(0.72, 0.006, 0.012, 1.0)),
            (0.38, Vec4::new(0.39, 0.002, 0.008, 1.0)),
            (0.76, Vec4::new(0.18, 0.001, 0.005, 0.9)),
            (1.0, Vec4::new(0.09, 0.001, 0.004, 0.0)),
        ],
        gravity: -18.0,
        drag: 1.65,
        bias: Vec3::new(0.0, 2.1, 0.0),
        sprite: ParticleSprite::Drop,
        additive: false,
    }
}

/// The fireball of an explosion; `large` for big enemies.
fn fire_burst(large: bool) -> Burst {
    let colors = vec![
        (0.0, Vec4::new(6.0, 4.2, 1.8, 1.0)),
        (0.12, Vec4::new(5.0, 1.9, 0.35, 0.9)),
        (0.45, Vec4::new(1.8, 0.4, 0.05, 0.6)),
        (1.0, Vec4::new(0.25, 0.04, 0.0, 0.0)),
    ];
    if large {
        Burst {
            name: "fire_large",
            count: 110.0,
            speed: (3.0, 13.0),
            lifetime: (0.55, 1.3),
            size: 2.2,
            size_end: 1.6,
            stretch: 1.0,
            colors,
            gravity: 2.5,
            drag: 2.6,
            bias: Vec3::ZERO,
            sprite: ParticleSprite::Puff,
            additive: false,
        }
    } else {
        Burst {
            name: "fire_small",
            count: 45.0,
            speed: (1.5, 7.0),
            lifetime: (0.4, 0.95),
            size: 1.2,
            size_end: 1.6,
            stretch: 1.0,
            colors,
            gravity: 2.0,
            drag: 3.0,
            bias: Vec3::ZERO,
            sprite: ParticleSprite::Puff,
            additive: false,
        }
    }
}

/// Dark smoke left behind by an explosion.
fn smoke_burst(large: bool) -> Burst {
    Burst {
        name: if large { "smoke_large" } else { "smoke_small" },
        count: if large { 40.0 } else { 16.0 },
        speed: if large { (0.5, 4.0) } else { (0.3, 2.5) },
        lifetime: if large { (1.6, 2.8) } else { (1.1, 1.9) },
        size: if large { 2.4 } else { 1.4 },
        size_end: 2.4,
        stretch: 1.0,
        colors: vec![
            (0.0, Vec4::new(0.10, 0.08, 0.07, 0.0)),
            (0.12, Vec4::new(0.12, 0.10, 0.09, 0.8)),
            (0.6, Vec4::new(0.20, 0.18, 0.16, 0.5)),
            (1.0, Vec4::new(0.30, 0.27, 0.24, 0.0)),
        ],
        gravity: 1.2,
        drag: 1.6,
        bias: Vec3::new(0.0, 0.6, 0.0),
        sprite: ParticleSprite::Puff,
        additive: false,
    }
}

/// Glowing sparks thrown out of an explosion; they streak and fall.
fn spark_burst(large: bool) -> Burst {
    Burst {
        name: if large { "sparks_large" } else { "sparks_small" },
        count: if large { 110.0 } else { 45.0 },
        speed: if large { (8.0, 28.0) } else { (6.0, 20.0) },
        lifetime: if large { (0.4, 0.95) } else { (0.3, 0.7) },
        size: if large { 0.1 } else { 0.08 },
        size_end: 0.4,
        stretch: 7.0,
        colors: vec![
            (0.0, Vec4::new(14.0, 11.0, 6.0, 1.0)),
            (0.4, Vec4::new(9.0, 3.2, 0.6, 1.0)),
            (1.0, Vec4::new(2.0, 0.4, 0.05, 0.0)),
        ],
        gravity: -12.0,
        drag: 2.0,
        bias: Vec3::new(0.0, 1.5, 0.0),
        sprite: ParticleSprite::Spark,
        additive: true,
    }
}

/// A short white-hot flash at the centre of an explosion.
fn flash_burst(large: bool) -> Burst {
    let scale = if large { 2.0 } else { 1.0 };
    Burst {
        name: if large { "flash_large" } else { "flash_small" },
        count: 3.0,
        speed: (0.0, 0.5),
        lifetime: (0.08, 0.16),
        size: 3.2 * scale,
        size_end: 1.3,
        stretch: 1.0,
        colors: vec![
            (0.0, Vec4::new(16.0, 14.0, 11.0, 1.0)),
            (0.5, Vec4::new(8.0, 5.0, 2.0, 0.6)),
            (1.0, Vec4::new(2.0, 0.8, 0.2, 0.0)),
        ],
        gravity: 0.0,
        drag: 0.0,
        bias: Vec3::ZERO,
        sprite: ParticleSprite::Spark,
        additive: true,
    }
}

/// A machine breaking up: a white-blue arc flash, a shockwave, armour thrown
/// clear, long sparks and a short lick of burning fuel in thin dark smoke.
fn wreck_bursts(large: bool) -> [(Burst, f32, f32); 6] {
    let k = if large { 1.0 } else { 0.0 };
    let pick = |small: f32, big: f32| small + (big - small) * k;
    let name = |small: &'static str, big: &'static str| if large { big } else { small };
    let smoke = Burst {
        name: name("wreck_smoke_small", "wreck_smoke_large"),
        count: pick(9.0, 24.0),
        speed: (0.4, pick(2.6, 4.4)),
        lifetime: (0.7, pick(1.3, 2.1)),
        size: pick(0.9, 1.7),
        size_end: 2.3,
        stretch: 1.0,
        colors: vec![
            (0.0, Vec4::new(0.05, 0.055, 0.06, 0.0)),
            (0.1, Vec4::new(0.045, 0.05, 0.055, 0.62)),
            (0.5, Vec4::new(0.09, 0.10, 0.105, 0.34)),
            (1.0, Vec4::new(0.16, 0.17, 0.17, 0.0)),
        ],
        gravity: 0.9,
        drag: 1.9,
        bias: Vec3::new(0.0, 0.4, 0.0),
        sprite: ParticleSprite::Puff,
        additive: false,
    };
    let fuel = Burst {
        name: name("wreck_fuel_small", "wreck_fuel_large"),
        count: pick(9.0, 26.0),
        speed: (0.8, pick(4.6, 8.5)),
        lifetime: (0.16, pick(0.38, 0.62)),
        size: pick(0.3, 0.6),
        size_end: 2.2,
        stretch: 1.0,
        colors: vec![
            (0.0, Vec4::new(2.4, 0.9, 0.22, 0.0)),
            (0.22, Vec4::new(1.7, 0.42, 0.07, 0.5)),
            (0.6, Vec4::new(0.6, 0.13, 0.03, 0.4)),
            (1.0, Vec4::new(0.1, 0.03, 0.02, 0.0)),
        ],
        gravity: 1.5,
        drag: 3.6,
        bias: Vec3::ZERO,
        sprite: ParticleSprite::Puff,
        additive: false,
    };
    let armour = Burst {
        name: name("wreck_armour_small", "wreck_armour_large"),
        count: pick(16.0, 46.0),
        speed: (pick(3.0, 4.0), pick(11.0, 17.0)),
        lifetime: (0.5, pick(0.95, 1.4)),
        size: pick(0.10, 0.17),
        size_end: 0.7,
        stretch: 2.8,
        colors: vec![
            (0.0, Vec4::new(2.6, 1.0, 0.35, 1.0)),
            (0.18, Vec4::new(0.30, 0.13, 0.08, 1.0)),
            (0.5, Vec4::new(0.05, 0.055, 0.065, 1.0)),
            (1.0, Vec4::new(0.04, 0.045, 0.05, 0.0)),
        ],
        gravity: -15.0,
        drag: 0.8,
        bias: Vec3::new(0.0, 2.6, 0.0),
        sprite: ParticleSprite::Drop,
        additive: false,
    };
    let sparks = Burst {
        name: name("wreck_sparks_small", "wreck_sparks_large"),
        count: pick(46.0, 130.0),
        speed: (pick(7.0, 9.0), pick(25.0, 36.0)),
        lifetime: (0.18, pick(0.6, 0.95)),
        size: pick(0.045, 0.06),
        size_end: 0.3,
        stretch: 17.0,
        colors: vec![
            (0.0, Vec4::new(11.0, 13.0, 16.0, 1.0)),
            (0.3, Vec4::new(12.0, 7.0, 2.6, 1.0)),
            (1.0, Vec4::new(2.4, 0.5, 0.06, 0.0)),
        ],
        gravity: -9.0,
        drag: 2.4,
        bias: Vec3::ZERO,
        sprite: ParticleSprite::Spark,
        additive: true,
    };
    let shock = Burst {
        name: name("wreck_shock_small", "wreck_shock_large"),
        count: 1.0,
        speed: (0.0, 0.01),
        lifetime: (pick(0.24, 0.42), pick(0.25, 0.43)),
        size: 0.7,
        size_end: pick(5.6, 13.0),
        stretch: 1.0,
        colors: vec![
            (0.0, Vec4::new(3.0, 4.4, 6.0, 0.9)),
            (0.4, Vec4::new(0.9, 1.5, 2.2, 0.45)),
            (1.0, Vec4::new(0.2, 0.35, 0.5, 0.0)),
        ],
        gravity: 0.0,
        drag: 0.0,
        bias: Vec3::ZERO,
        sprite: ParticleSprite::Ring,
        additive: true,
    };
    let flash = Burst {
        name: name("wreck_flash_small", "wreck_flash_large"),
        lifetime: (0.04, 0.09),
        size: pick(1.5, 3.6),
        colors: vec![
            (0.0, Vec4::new(8.0, 9.0, 10.0, 0.9)),
            (0.5, Vec4::new(3.0, 2.6, 2.2, 0.5)),
            (1.0, Vec4::new(0.6, 0.9, 1.6, 0.0)),
        ],
        ..flash_burst(large)
    };
    [
        (smoke, -0.3, pick(1.5, 2.3)),
        (fuel, 0.0, pick(0.5, 0.8)),
        (armour, 0.05, pick(1.1, 1.6)),
        (sparks, 0.1, pick(0.8, 1.2)),
        (shock, 0.15, pick(0.4, 0.6)),
        (flash, 0.2, 0.3),
    ]
}

fn graze_spark_burst() -> Burst {
    Burst {
        name: "graze_spark",
        count: 10.0,
        speed: (3.0, 7.0),
        lifetime: (0.12, 0.25),
        size: 0.06,
        size_end: 0.4,
        stretch: 5.0,
        colors: vec![
            (0.0, Vec4::new(8.0, 8.0, 10.0, 1.0)),
            (0.4, Vec4::new(2.0, 5.0, 8.0, 1.0)),
            (1.0, Vec4::new(0.5, 1.0, 2.0, 0.0)),
        ],
        gravity: 0.0,
        drag: 6.0,
        bias: Vec3::ZERO,
        sprite: ParticleSprite::Spark,
        additive: true,
    }
}

/// A puff of sand kicked up from the ground by a low flyer or a vehicle.
/// It is thrown up and back (the ground scrolls left) and settles.
fn ground_dust_burst() -> Burst {
    Burst {
        name: "ground_dust",
        count: 9.0,
        speed: (0.8, 2.6),
        lifetime: (0.6, 1.1),
        size: 0.45,
        size_end: 2.3,
        stretch: 1.0,
        colors: vec![
            (0.0, Vec4::new(0.88, 0.68, 0.43, 0.5)),
            (0.5, Vec4::new(0.8, 0.6, 0.38, 0.3)),
            (1.0, Vec4::new(0.72, 0.53, 0.33, 0.0)),
        ],
        gravity: -7.0,
        drag: 1.2,
        bias: Vec3::new(-3.5, 2.6, 0.0),
        sprite: ParticleSprite::Puff,
        additive: false,
    }
}

/// Visible radius of an explosion's fireball.
pub fn explosion_radius(large: bool) -> f32 {
    fire_burst(large).reach()
}

fn alpha_mode(additive: bool) -> FxAlpha {
    if additive { FxAlpha::Add } else { FxAlpha::Blend }
}

/// Random start angle and spin, so overlapping puffs never look tiled.
fn puff_rotation(writer: &ExprWriter) -> (SetAttributeModifier, SetAttributeModifier, OrientModifier) {
    let init_angle = SetAttributeModifier::new(
        Attribute::F32_0,
        (writer.rand(ScalarType::Float) * writer.lit(std::f32::consts::TAU)).expr(),
    );
    let init_spin = SetAttributeModifier::new(
        Attribute::F32_1,
        (writer.rand(ScalarType::Float) * writer.lit(3.0) - writer.lit(1.5)).expr(),
    );
    let angle = writer.attr(Attribute::F32_0) + writer.attr(Attribute::F32_1) * writer.attr(Attribute::AGE);
    let orient = OrientModifier::new(OrientMode::ParallelCameraDepthPlane).with_rotation(angle.expr());
    (init_angle, init_spin, orient)
}

pub(crate) fn burst_effect(burst: &Burst) -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.rand(VectorType::VEC3F) * writer.lit(0.2) - writer.lit(Vec3::splat(0.1))).expr(),
    );
    let direction = (writer.rand(VectorType::VEC3F) * writer.lit(2.0) - writer.lit(Vec3::ONE))
        .normalized();
    let speed = writer.lit(burst.speed.0).uniform(writer.lit(burst.speed.1));
    let velocity = direction * speed + writer.lit(burst.bias);
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, velocity.expr());
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(burst.lifetime.0).uniform(writer.lit(burst.lifetime.1)).expr(),
    );
    let accel = AccelModifier::new(writer.lit(Vec3::Y * burst.gravity).expr());
    let drag = LinearDragModifier::new(writer.lit(burst.drag).expr());
    let streak = burst.stretch > 1.0;
    let (init_angle, init_spin, puff_orient) = puff_rotation(&writer);
    let orient = if streak {
        OrientModifier::new(OrientMode::AlongVelocity)
    } else {
        puff_orient
    };

    let mut color = ParticleGradient::new();
    for &(ratio, value) in &burst.colors {
        color.add_key(ratio, value);
    }
    let start = Vec3::new(burst.size * burst.stretch, burst.size, 1.0);
    let mut size = ParticleGradient::new();
    size.add_key(0.0, start);
    size.add_key(1.0, start * burst.size_end);

    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    let mut effect = EffectAsset::new(
        (burst.count.ceil() as u32).max(1) * 2,
        SpawnerSettings::once(burst.count.into()),
        module,
    )
    .with_name(burst.name)
    .with_simulation_space(SimulationSpace::Global)
    .with_alpha_mode(alpha_mode(burst.additive))
    .init(init_pos)
    .init(init_vel)
    .init(init_age)
    .init(init_lifetime);
    if !streak {
        effect = effect.init(init_angle).init(init_spin);
    }
    effect
        .update(accel)
        .update(drag)
        .render(orient)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: size,
            screen_space_size: false,
        })
}

fn engine_flame_effect() -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.rand(VectorType::VEC3F) * writer.lit(0.12) - writer.lit(Vec3::splat(0.06))).expr(),
    );
    let jitter =
        writer.rand(VectorType::VEC3F) * writer.lit(FLAME_JITTER) - writer.lit(FLAME_JITTER * 0.5);
    let velocity = writer.lit(FLAME_VELOCITY) + jitter;
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, velocity.expr());
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(0.10).uniform(writer.lit(0.18)).expr(),
    );
    let (init_angle, init_spin, orient) = puff_rotation(&writer);

    let mut color = ParticleGradient::new();
    color.add_key(0.0, Vec4::new(4.0, 4.0, 7.0, 1.0));
    color.add_key(0.3, Vec4::new(5.0, 2.0, 0.5, 0.9));
    color.add_key(1.0, Vec4::new(1.0, 0.2, 0.05, 0.0));
    let mut size = ParticleGradient::new();
    size.add_key(0.0, Vec3::splat(0.32));
    size.add_key(1.0, Vec3::splat(0.08));

    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    EffectAsset::new(512, SpawnerSettings::rate(220.0.into()), module)
        .with_name("engine_flame")
        .with_simulation_space(ENGINE_FLAME_SPACE)
        .with_alpha_mode(FxAlpha::Add)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .init(init_angle)
        .init(init_spin)
        .render(orient)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: size,
            screen_space_size: false,
        })
}

fn missile_exhaust_effect(ion: bool) -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.rand(VectorType::VEC3F) * writer.lit(0.06) - writer.lit(Vec3::splat(0.03))).expr(),
    );
    let jitter = writer.rand(VectorType::VEC3F) * writer.lit(MISSILE_EXHAUST_JITTER)
        - writer.lit(MISSILE_EXHAUST_JITTER * 0.5);
    let init_vel = SetAttributeModifier::new(
        Attribute::VELOCITY,
        (writer.lit(MISSILE_EXHAUST_VELOCITY) + jitter).expr(),
    );
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(0.08).uniform(writer.lit(0.16)).expr(),
    );
    let (init_angle, init_spin, orient) = puff_rotation(&writer);

    let mut color = ParticleGradient::new();
    let mut size = ParticleGradient::new();
    if ion {
        color.add_key(0.0, Vec4::new(10.0, 8.0, 9.0, 1.0));
        color.add_key(0.4, Vec4::new(8.0, 0.7, 1.6, 0.9));
        color.add_key(1.0, Vec4::new(1.4, 0.05, 0.2, 0.0));
        size.add_key(0.0, Vec3::splat(0.13));
        size.add_key(1.0, Vec3::splat(0.05));
    } else {
        color.add_key(0.0, Vec4::new(12.0, 10.0, 7.0, 1.0));
        color.add_key(0.3, Vec4::new(9.0, 3.2, 0.7, 0.9));
        color.add_key(1.0, Vec4::new(1.2, 0.25, 0.05, 0.0));
        size.add_key(0.0, Vec3::splat(0.24));
        size.add_key(1.0, Vec3::splat(0.1));
    }

    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    EffectAsset::new(512, SpawnerSettings::rate(200.0.into()), module)
        .with_name("missile_exhaust")
        .with_simulation_space(MISSILE_EXHAUST_SPACE)
        .with_alpha_mode(FxAlpha::Add)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .init(init_angle)
        .init(init_spin)
        .render(orient)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: size,
            screen_space_size: false,
        })
}

/// What a rocket leaves behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trail {
    Smoke,
    /// Bubbles under water.
    Wake,
    /// A thin glowing line that hangs still and fades.
    Ion,
}

fn missile_trail_effect(trail: Trail) -> EffectAsset {
    let writer = ExprWriter::new();
    let still = trail == Trail::Ion;
    let (spread, rise) = if still { (0.0, 0.0) } else { (0.5, 0.35) };
    let scatter = if still { 0.02 } else { 0.08 };
    let (shortest, longest) = if still { (0.35, 0.5) } else { (0.9, 1.6) };
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.rand(VectorType::VEC3F) * writer.lit(scatter) - writer.lit(Vec3::splat(scatter * 0.5))).expr(),
    );
    let drift = writer.rand(VectorType::VEC3F) * writer.lit(spread) - writer.lit(Vec3::splat(spread * 0.5));
    let init_vel = SetAttributeModifier::new(
        Attribute::VELOCITY,
        (drift + writer.lit(Vec3::new(0.0, rise, 0.0))).expr(),
    );
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(shortest).uniform(writer.lit(longest)).expr(),
    );
    let (init_angle, init_spin, orient) = puff_rotation(&writer);

    let mut color = ParticleGradient::new();
    let mut size = ParticleGradient::new();
    match trail {
        Trail::Wake => {
            color.add_key(0.0, Vec4::new(0.58, 0.96, 1., 0.65));
            color.add_key(1.0, Vec4::new(0.12, 0.71, 0.88, 0.));
            size.add_key(0.0, Vec3::splat(0.085));
            size.add_key(1.0, Vec3::splat(0.19));
        }
        Trail::Ion => {
            color.add_key(0.0, Vec4::new(1.5, 0.10, 0.28, 0.7));
            color.add_key(1.0, Vec4::new(0.5, 0.02, 0.08, 0.0));
            size.add_key(0.0, Vec3::splat(0.11));
            size.add_key(1.0, Vec3::splat(0.05));
        }
        Trail::Smoke => {
            // Warm right behind the flame, then pale grey smoke that billows
            // out.
            color.add_key(0.0, Vec4::new(1.0, 0.72, 0.45, 0.0));
            color.add_key(0.06, Vec4::new(0.92, 0.80, 0.68, 0.6));
            color.add_key(0.35, Vec4::new(0.74, 0.72, 0.70, 0.42));
            color.add_key(1.0, Vec4::new(0.62, 0.60, 0.58, 0.0));
            size.add_key(0.0, Vec3::splat(0.2));
            size.add_key(1.0, Vec3::splat(0.6));
        }
    }

    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    EffectAsset::new(1024, SpawnerSettings::rate(90.0.into()), module)
        .with_name("missile_trail")
        .with_simulation_space(MISSILE_TRAIL_SPACE)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .init(init_angle)
        .init(init_spin)
        .render(orient)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: size,
            screen_space_size: false,
        })
}

fn sandstorm_layer_effect(layer: &SandstormLayer) -> EffectAsset {
    let writer = ExprWriter::new();
    // 0..1: storm strength right now. Gusts push the dust faster.
    let strength = writer.add_property("strength", 1.0.into());
    let extent = layer.max - layer.min;
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.lit(layer.min) + writer.rand(VectorType::VEC3F) * writer.lit(extent)).expr(),
    );
    let jitter = (writer.rand(VectorType::VEC3F) * writer.lit(2.0) - writer.lit(Vec3::ONE))
        * writer.lit(layer.spread);
    let gusting = writer.lit(0.6) + writer.prop(strength) * writer.lit(0.4);
    let init_vel = SetAttributeModifier::new(
        Attribute::VELOCITY,
        (writer.lit(layer.velocity) * gusting + jitter).expr(),
    );
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime =
        SetAttributeModifier::new(Attribute::LIFETIME, writer.lit(layer.lifetime).expr());

    let rgb = layer.color.truncate();
    let mut color = ParticleGradient::new();
    color.add_key(0.0, rgb.extend(0.0));
    color.add_key(0.2, layer.color);
    color.add_key(0.8, (rgb * 0.92).extend(layer.color.w));
    color.add_key(1.0, (rgb * 0.92).extend(0.0));
    let mut size = ParticleGradient::new();
    size.add_key(0.0, layer.size * if layer.puffy { 0.7 } else { 1.0 });
    size.add_key(1.0, layer.size);

    let (init_angle, init_spin, orient) = puff_rotation(&writer);
    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    let mut effect = EffectAsset::new(16_384, SpawnerSettings::rate(layer.rate.into()), module)
        .with_name(layer.name)
        .with_simulation_space(SimulationSpace::Global)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime);
    if layer.puffy {
        effect = effect.init(init_angle).init(init_spin).render(orient);
    }
    effect
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: size,
            screen_space_size: false,
        })
}

/// A continuous emitter in world space: puffs rise from a moving source and
/// stay behind as it flies on. Used for damage smoke and sparks.
fn trailing_effect(
    name: &'static str,
    rate: f32,
    lifetime: (f32, f32),
    velocity: Vec3,
    jitter: f32,
    size: (f32, f32),
    colors: &[(f32, Vec4)],
    additive: bool,
) -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.rand(VectorType::VEC3F) * writer.lit(0.3) - writer.lit(Vec3::splat(0.15))).expr(),
    );
    let spread = writer.rand(VectorType::VEC3F) * writer.lit(2.0 * jitter) - writer.lit(Vec3::splat(jitter));
    let init_vel = SetAttributeModifier::new(
        Attribute::VELOCITY,
        (writer.lit(velocity) + spread * writer.lit(Vec3::new(1.0, 1.0, 0.0))).expr(),
    );
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(lifetime.0).uniform(writer.lit(lifetime.1)).expr(),
    );
    let (init_angle, init_spin, orient) = puff_rotation(&writer);
    let mut color = ParticleGradient::new();
    for (key, value) in colors {
        color.add_key(*key, *value);
    }
    let mut sizes = ParticleGradient::new();
    sizes.add_key(0.0, Vec3::splat(size.0));
    sizes.add_key(1.0, Vec3::splat(size.1));
    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    let mut effect = EffectAsset::new(1024, SpawnerSettings::rate(rate.into()), module)
        .with_name(name)
        .with_simulation_space(SimulationSpace::Global);
    if additive {
        effect = effect.with_alpha_mode(FxAlpha::Add);
    }
    effect
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .init(init_angle)
        .init(init_spin)
        .render(orient)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: sizes,
            screen_space_size: false,
        })
}

/// Dark smoke streaming from a damaged enemy.
fn damage_smoke_effect() -> EffectAsset {
    trailing_effect(
        "damage_smoke",
        16.0,
        (0.9, 1.5),
        Vec3::new(1.2, 1.4, 0.0),
        0.5,
        (0.35, 1.5),
        &[
            (0.0, Vec4::new(0.10, 0.08, 0.07, 0.0)),
            (0.15, Vec4::new(0.12, 0.10, 0.09, 0.65)),
            (1.0, Vec4::new(0.28, 0.25, 0.22, 0.0)),
        ],
        false,
    )
}

/// Sparks spitting from a badly damaged enemy.
fn damage_sparks_effect() -> EffectAsset {
    trailing_effect(
        "damage_sparks",
        9.0,
        (0.25, 0.5),
        Vec3::new(0.5, 2.5, 0.0),
        3.0,
        (0.12, 0.04),
        &[
            (0.0, Vec4::new(9.0, 5.0, 1.5, 1.0)),
            (1.0, Vec4::new(3.0, 0.8, 0.1, 0.0)),
        ],
        true,
    )
}

/// Builds the effect assets, sprites and shared meshes when the stores exist.
pub(crate) fn setup_vfx(
    mut commands: Commands,
    mut vfx: ResMut<VfxAssets>,
    effects: Option<ResMut<Assets<EffectAsset>>>,
    images: Option<ResMut<Assets<Image>>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if let Some(mut meshes) = meshes {
        vfx.ring_mesh = Some(meshes.add(Torus {
            minor_radius: 0.035,
            major_radius: 1.0,
        }));
        vfx.flash_mesh = Some(meshes.add(Sphere::new(1.0)));
    }
    if let Some(mut materials) = materials {
        vfx.flash_material = Some(materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 1.0, 1.0, 0.55),
            emissive: LinearRgba::rgb(6.0, 6.0, 6.0),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            fog_enabled: false,
            ..default()
        }));
    }

    let (Some(mut effects), Some(mut images)) = (effects, images) else {
        return;
    };
    let fire_puff = images.add(sprite_image(puff_pixels(SPRITE_SIZE, 7)));
    let smoke_puff = images.add(sprite_image(puff_pixels(SPRITE_SIZE, 21)));
    let spark = images.add(sprite_image(spark_pixels(SPRITE_SIZE)));
    vfx.spark_sprite = Some(spark.clone());
    let drop_sprite = images.add(sprite_image(drop_pixels(SPRITE_SIZE)));
    let ring_sprite = images.add(sprite_image(ring_pixels(SPRITE_SIZE)));
    // Glowing (HDR) puffs and dark puffs use different noise, so fire and smoke
    // never share a silhouette.
    let mut fx = |burst: Burst| {
        let image = match (burst.sprite, burst.additive) {
            (ParticleSprite::Spark, _) => &spark,
            (ParticleSprite::Drop, _) => &drop_sprite,
            (ParticleSprite::Ring, _) => &ring_sprite,
            (ParticleSprite::Puff, _) if burst.colors[0].1.x > 1.0 => &fire_puff,
            (ParticleSprite::Puff, _) => &smoke_puff,
        };
        Some(Fx {
            image: image.clone(),
            effect: effects.add(burst_effect(&burst)),
        })
    };
    vfx.graze_spark = fx(graze_spark_burst());
    vfx.blood_small = fx(blood_burst(false));
    vfx.blood_large = fx(blood_burst(true));
    vfx.fire_small = fx(fire_burst(false));
    vfx.fire_large = fx(fire_burst(true));
    vfx.flash_small = fx(flash_burst(false));
    vfx.flash_large = fx(flash_burst(true));
    vfx.smoke_small = fx(smoke_burst(false));
    vfx.smoke_large = fx(smoke_burst(true));
    vfx.sparks_small = fx(spark_burst(false));
    vfx.sparks_large = fx(spark_burst(true));
    vfx.dirt = super::dirt::bank(&mut fx);
    vfx.ground_dust = fx(ground_dust_burst());
    vfx.wreck = [false, true].map(|large| {
        wreck_bursts(large).into_iter().map(|(burst, depth, secs)| WreckLayer { fx: fx(burst), depth, secs }).collect()
    });
    vfx.damage_smoke = Some(Fx {
        effect: effects.add(damage_smoke_effect()),
        image: smoke_puff.clone(),
    });
    vfx.damage_sparks = Some(Fx {
        effect: effects.add(damage_sparks_effect()),
        image: spark.clone(),
    });
    vfx.engine_flame = Some(Fx {
        effect: effects.add(engine_flame_effect()),
        image: fire_puff.clone(),
    });
    vfx.missile_exhaust = Some(Fx {
        effect: effects.add(missile_exhaust_effect(false)),
        image: fire_puff.clone(),
    });
    vfx.missile_trail = Some(Fx {
        effect: effects.add(missile_trail_effect(Trail::Smoke)),
        image: smoke_puff.clone(),
    });
    vfx.torpedo_wake = Some(Fx {
        effect: effects.add(missile_trail_effect(Trail::Wake)),
        image: spark.clone(),
    });
    vfx.ion_jet = Some(Fx {
        effect: effects.add(missile_exhaust_effect(true)),
        image: spark.clone(),
    });
    vfx.ion_line = Some(Fx {
        effect: effects.add(missile_trail_effect(Trail::Ion)),
        image: spark.clone(),
    });
    for layer in sandstorm_layers() {
        let image = if layer.puffy { smoke_puff.clone() } else { spark.clone() };
        commands.spawn((
            Name::new(layer.name),
            SandstormParticles,
            SandstormRate(layer.rate),
            ParticleEffect::new(effects.add(sandstorm_layer_effect(&layer))),
            EffectMaterial { images: vec![image] },
            Transform::IDENTITY,
        ));
    }
}

/// Spawns a one-shot effect; `depth` pushes it back (negative) or forward so
/// smoke sorts behind fire.
pub(crate) fn spawn_burst(
    commands: &mut Commands,
    fx: &Option<Fx>,
    pos: Vec2,
    depth: f32,
    secs: f32,
) {
    if let Some(fx) = fx {
        commands.spawn((
            ParticleEffect::new(fx.effect.clone()),
            EffectMaterial {
                images: vec![fx.image.clone()],
            },
            Transform::from_translation(pos.extend(0.2 + depth)),
            VfxLifetime(secs),
        ));
    }
}

pub(crate) fn spawn_blood(commands: &mut Commands, vfx: &VfxAssets, pos: Vec2, large: bool) {
    if vfx.machines {
        // Nothing here bleeds: a hit throws sparks.
        spawn_burst(commands, &vfx.sparks_small, pos, 0.35, 0.9);
        return;
    }
    let fx = if large { &vfx.blood_large } else { &vfx.blood_small };
    spawn_burst(commands, fx, pos, 0.35, 1.1);
}

/// Spawns every layer of an explosion at `pos`.
pub(crate) fn spawn_explosion(commands: &mut Commands, vfx: &VfxAssets, pos: Vec2, large: bool) {
    if vfx.machines {
        for layer in &vfx.wreck[usize::from(large)] {
            spawn_burst(commands, &layer.fx, pos, layer.depth, layer.secs);
        }
        return;
    }
    for layer in explosion_layers(large) {
        let (fx, depth, secs) = match (layer, large) {
            (Layer::Smoke, false) => (&vfx.smoke_small, -0.3, 2.1),
            (Layer::Smoke, true) => (&vfx.smoke_large, -0.3, 3.0),
            (Layer::Fire, false) => (&vfx.fire_small, 0.0, 1.1),
            (Layer::Fire, true) => (&vfx.fire_large, 0.0, 1.5),
            (Layer::Sparks, false) => (&vfx.sparks_small, 0.1, 0.9),
            (Layer::Sparks, true) => (&vfx.sparks_large, 0.1, 1.1),
            (Layer::Flash, false) => (&vfx.flash_small, 0.2, 0.3),
            (Layer::Flash, true) => (&vfx.flash_large, 0.2, 0.3),
        };
        spawn_burst(commands, fx, pos, depth, secs);
    }
}

/// Spawns particle bursts and shockwaves for this frame's gameplay messages.
fn spawn_event_effects(
    mut commands: Commands,
    collapsing: Option<Res<super::enemy_motion::CollapsingEnemies>>,
    vfx: Res<VfxAssets>,
    time: Res<Time>,
    ground: Ground,
    players: Query<&PlanePos, With<Player>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut grazes: MessageReader<GrazeEvent>,
    mut parries: MessageReader<ParryFired>,
    mut kills: MessageReader<EnemyKilled>,
    mut hits: MessageReader<PlayerHit>,
    mut rescued: MessageReader<WingmanRescued>,
    mut lost: MessageReader<WingmanLost>,
    mut shake: ResMut<ScreenShake>,
    mut last_spark: Local<f32>,
) {
    let now = time.elapsed_secs();

    for graze in grazes.read() {
        if now - *last_spark >= GRAZE_SPARK_INTERVAL || now < *last_spark {
            *last_spark = now;
            spawn_burst(&mut commands, &vfx.graze_spark, graze.pos, 0.0, 0.4);
        }
    }

    for parry in parries.read() {
        let material = materials.as_mut().map(|materials| {
            materials.add(StandardMaterial {
                base_color: Color::srgba(0.7, 0.95, 1.0, 1.0),
                emissive: LinearRgba::rgb(4.0, 9.0, 12.0),
                unlit: true,
                alpha_mode: AlphaMode::Add,
                fog_enabled: false,
                ..default()
            })
        });
        let mut ring = commands.spawn((
            Shockwave {
                age: 0.0,
                material: material.clone(),
            },
            Transform::from_translation(parry.pos.extend(0.05))
                .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::splat(1e-3)),
        ));
        if let (Some(mesh), Some(material)) = (vfx.ring_mesh.clone(), material) {
            ring.insert((Mesh3d(mesh), MeshMaterial3d(material), bevy::light::NotShadowCaster));
        }
    }

    for kill in kills.read() {
        let large = kill.radius >= LARGE_EXPLOSION_RADIUS;
        // Blood marks the hit even when the fireball waits for the collapse.
        if kill.organic {
            spawn_blood(&mut commands, &vfx, kill.pos, large);
        }
        // A collapsing enemy explodes, shakes and booms when its collapse
        // ends (`enemy_motion::tick_collapses`).
        if collapsing
            .as_ref()
            .is_some_and(|collapsing| collapsing.0.contains(&kill.entity))
        {
            continue;
        }
        spawn_explosion(&mut commands, &vfx, kill.pos, large);
        if large {
            shake.trigger(LARGE_KILL_SHAKE_SECS, LARGE_KILL_SHAKE_AMPLITUDE);
        }
        ground.blast(&mut commands, &vfx, kill.pos, SAND_SPLASH_HEIGHT, true);
    }

    for hit in hits.read() {
        spawn_burst(&mut commands, &vfx.fire_small, hit.pos, 0.0, 1.1);
        spawn_burst(&mut commands, &vfx.sparks_small, hit.pos, 0.1, 0.9);
        ground.blast(&mut commands, &vfx, hit.pos, SAND_SPLASH_HEIGHT, false);
    }

    for _ in rescued.read() {
        if let Some(player) = players.iter().next() {
            spawn_burst(&mut commands, &vfx.graze_spark, player.curr, 0.0, 0.4);
        }
    }

    for wingman in lost.read() {
        spawn_explosion(&mut commands, &vfx, wingman.pos, false);
    }
}

/// Starts a short shake when the player is hit.
fn shake_on_player_hit(mut hits: MessageReader<PlayerHit>, mut shake: ResMut<ScreenShake>) {
    if hits.read().count() > 0 {
        shake.trigger(PLAYER_HIT_SHAKE_SECS, MAX_SHAKE_AMPLITUDE);
    }
}

fn tick_shake(time: Res<Time>, mut shake: ResMut<ScreenShake>) {
    shake.tick(time.delta_secs());
}

/// Puts a white flash on each damaged entity that still exists.
fn flash_on_damage(
    mut commands: Commands,
    vfx: Res<VfxAssets>,
    mut damaged: MessageReader<Damaged>,
    targets: Query<Option<&Collider>, With<Transform>>,
    mut flashes: Query<(&mut HitFlash, &ChildOf)>,
) {
    for damage in damaged.read() {
        let Ok(collider) = targets.get(damage.entity) else {
            continue;
        };
        if let Some((mut flash, _)) = flashes
            .iter_mut()
            .find(|(_, parent)| parent.parent() == damage.entity)
        {
            flash.remaining = HIT_FLASH_SECS;
            continue;
        }
        let radius = collider.map_or(0.6, |collider| collider.radius * 1.15);
        // Visibility must propagate from the parent, which may not have it yet.
        commands
            .entity(damage.entity)
            .insert_if_new(Visibility::default());
        let mut flash = commands.spawn((
            HitFlash {
                remaining: HIT_FLASH_SECS,
            },
            Transform::from_scale(Vec3::splat(radius)),
            ChildOf(damage.entity),
        ));
        // A machine lights up its own hull instead (`machines::show_hits`).
        if !vfx.machines
            && let (Some(mesh), Some(material)) = (vfx.flash_mesh.clone(), vfx.flash_material.clone())
        {
            flash.insert((Mesh3d(mesh), MeshMaterial3d(material), bevy::light::NotShadowCaster));
        }
    }
}

fn tick_hit_flashes(
    mut commands: Commands,
    time: Res<Time>,
    mut flashes: Query<(Entity, &mut HitFlash)>,
) {
    for (entity, mut flash) in &mut flashes {
        flash.remaining -= time.delta_secs();
        if flash.remaining <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Brightness of the parry ring while it holds at full radius, relative to
/// the initial burst.
const SHOCKWAVE_HOLD_GLOW: f32 = 0.35;

/// Ring brightness over the pulse: a full burst while it expands, a steady
/// glow while the pulse is active, and a fade over the last
/// [`SHOCKWAVE_SECS`].
pub fn shockwave_glow(age: f32) -> f32 {
    if age < SHOCKWAVE_SECS {
        1.0 - (1.0 - SHOCKWAVE_HOLD_GLOW) * age / SHOCKWAVE_SECS
    } else {
        let left = (PARRY_ACTIVE_SECS - age).max(0.0);
        SHOCKWAVE_HOLD_GLOW * (left / SHOCKWAVE_SECS).min(1.0)
    }
}

/// Grows the parry ring, then keeps it around the ship for the active window.
fn tick_shockwaves(
    mut commands: Commands,
    time: Res<Time>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    players: Query<&Transform, (With<Player>, Without<Shockwave>)>,
    mut rings: Query<(Entity, &mut Shockwave, &mut Transform)>,
) {
    let player = players.iter().next().map(|transform| transform.translation);
    for (entity, mut ring, mut transform) in &mut rings {
        ring.age += time.delta_secs();
        if let Some(player) = player {
            transform.translation.x = player.x;
            transform.translation.y = player.y;
        }
        if ring.age >= PARRY_ACTIVE_SECS {
            if let (Some(materials), Some(handle)) = (materials.as_mut(), ring.material.as_ref()) {
                materials.remove(handle);
            }
            commands.entity(entity).despawn();
            continue;
        }
        transform.scale = Vec3::splat(shockwave_radius(ring.age).max(1e-3));
        if let (Some(materials), Some(handle)) = (materials.as_mut(), ring.material.as_ref())
            && let Some(mut material) = materials.get_mut(handle)
        {
            let fade = shockwave_glow(ring.age);
            material.emissive = LinearRgba::rgb(4.0, 9.0, 12.0) * fade;
            material.base_color = Color::srgba(0.7 * fade, 0.95 * fade, fade, fade);
        }
    }
}

fn tick_lifetimes(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: Query<(Entity, &mut VfxLifetime)>,
) {
    for (entity, mut lifetime) in &mut effects {
        lifetime.0 -= time.delta_secs();
        if lifetime.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Gives every new player ship and wingman an engine flame.
fn attach_engine_flames(
    mut commands: Commands,
    vfx: Res<VfxAssets>,
    ships: Query<(Entity, Has<Wingman>), Or<(Added<Player>, Added<Wingman>)>>,
) {
    let Some(flame) = vfx.engine_flame.as_ref() else {
        return;
    };
    for (ship, is_wingman) in &ships {
        commands.entity(ship).insert_if_new(Visibility::default());
        commands.spawn((
            EngineFlame,
            ParticleEffect::new(flame.effect.clone()),
            EffectMaterial {
                images: vec![flame.image.clone()],
            },
            engine_mount(is_wingman),
            ChildOf(ship),
        ));
    }
}

/// Torpedoes leave a thin wake instead of burning exhaust.
fn attach_missile_trails(
    mut commands: Commands,
    vfx: Res<VfxAssets>,
    missiles: Query<(Entity, &BulletVisual, &Collider, Has<crate::combat::Torpedo>), Added<BulletVisual>>,
) {
    for (missile, visual, collider, underwater) in &missiles {
        if !visual.0.is_rocket() {
            continue;
        }
        let effects = if underwater {
            [&vfx.torpedo_wake, &None]
        } else if vfx.machines {
            [&vfx.ion_jet, &vfx.ion_line]
        } else {
            [&vfx.missile_exhaust, &vfx.missile_trail]
        };
        for fx in effects.into_iter().flatten() {
            commands.spawn((
                MissileTrail,
                ParticleEffect::new(fx.effect.clone()),
                EffectMaterial {
                    images: vec![fx.image.clone()],
                },
                missile_trail_mount(visual.0, collider.radius),
                ChildOf(missile),
            ));
        }
    }
}

/// Fades the sandstorm layers in and out with the storm and lets each gust
/// thicken and speed up the dust.
fn update_sandstorm_strength(
    storm: Res<super::weather::Storm>,
    mut layers: Query<
        (&SandstormRate, &mut EffectSpawner, Option<&mut EffectProperties>),
        With<SandstormParticles>,
    >,
) {
    let spawning = sandstorm_spawning(&storm);
    for (rate, mut spawner, properties) in &mut layers {
        let active = spawning.is_some();
        if spawner.active != active {
            spawner.active = active;
        }
        let factor = spawning.unwrap_or(0.0);
        spawner.settings.set_count((rate.0 * factor).into());
        if let Some(properties) = properties {
            EffectProperties::set_if_changed(properties, "strength", factor.into());
        }
    }
}

/// Particles, shockwave, screen shake and hit flash.
pub struct VfxPlugin;

impl Plugin for VfxPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(bevy::render::RenderApp).is_some()
            && !app.is_plugin_added::<HanabiPlugin>()
        {
            app.add_plugins(HanabiPlugin);
        }

        app.init_resource::<VfxAssets>()
            .init_resource::<ScreenShake>()
            .init_resource::<SceneLighting>()
            .add_message::<GrazeEvent>()
            .add_message::<ParryFired>()
            .add_message::<EnemyKilled>()
            .add_message::<PlayerHit>()
            .add_message::<WingmanRescued>()
            .add_message::<WingmanLost>()
            .add_message::<Damaged>()
            .add_systems(Startup, setup_vfx)
            .add_systems(
                Update,
                (
                    spawn_event_effects,
                    (shake_on_player_hit, tick_shake).chain(),
                    (tick_hit_flashes, flash_on_damage).chain(),
                    tick_shockwaves,
                    tick_lifetimes,
                    attach_engine_flames,
                    attach_missile_trails,
                    update_sandstorm_strength.run_if(resource_exists::<super::weather::Storm>),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(name: &str) -> SandstormLayer {
        sandstorm_layers()
            .into_iter()
            .find(|layer| layer.name == name)
            .unwrap_or_else(|| panic!("no layer {name}"))
    }

    #[test]
    fn sandstorm_has_four_layers() {
        let names = sandstorm_layers().map(|layer| layer.name);
        assert_eq!(names, ["storm_front", "storm_mid", "storm_back", "storm_ground"]);
    }

    #[test]
    fn front_layer_is_sparse() {
        let front = layer("storm_front");
        assert!(front.color.w <= 0.12, "front alpha {}", front.color.w);
        assert!(front.min.z > 1.0, "front layer sits in front of the plane");
    }

    #[test]
    fn mid_layer_never_drifts_into_the_playfield() {
        let mid = layer("storm_mid");
        // Slowest downward speed: the gust factor is 0.6..1.0.
        let fall = (mid.velocity.y.min(0.0) - mid.spread.y) * mid.lifetime;
        let lowest = mid.min.y + fall - mid.size.y / 2.0;
        assert!(lowest >= 6.0, "mid dust reaches y = {lowest}");
    }

    #[test]
    fn ground_layer_stays_behind_the_plane_and_low() {
        let ground = layer("storm_ground");
        assert!(ground.max.z < -1.0, "ground sheet max z {}", ground.max.z);
        assert!(ground.velocity.y <= 0.0, "ground sheet rises");
    }

    #[test]
    fn ground_dust_is_soft() {
        let alpha = ground_dust_burst().colors[0].1.w;
        assert!(alpha <= 0.55, "ground dust starts at alpha {alpha}");
    }

    #[test]
    fn mid_layer_keeps_the_playfield_clear() {
        for band in sandstorm_layers()
            .into_iter()
            .filter(|layer| layer.name == "storm_mid")
        {
            assert!(
                band.min.y >= 6.0 || band.max.y <= -6.0,
                "mid dust spawns over the playfield: y {}..{}",
                band.min.y,
                band.max.y
            );
        }
    }

    #[test]
    fn only_front_and_ground_layers_reach_the_plane() {
        for layer in sandstorm_layers() {
            if layer.name != "storm_front" && layer.name != "storm_ground" {
                assert!(layer.max.z < -1.0, "{} max z {}", layer.name, layer.max.z);
            }
        }
    }

    #[test]
    fn no_layer_drifts_forward() {
        for layer in sandstorm_layers() {
            assert!(layer.velocity.z + layer.spread.z <= 0.0, "{}", layer.name);
        }
    }

    #[test]
    fn sandstorm_fades_with_intensity() {
        use crate::render::weather::Storm;
        let calm = Storm { intensity: 0.0, gust: 1.0, wind: 0.0, clock: 0.0 };
        assert_eq!(sandstorm_spawning(&calm), None);
        let light = Storm { intensity: 0.5, gust: 0.6, wind: 0.3, clock: 0.0 };
        let gusty = Storm { intensity: 0.5, gust: 1.0, wind: 0.5, clock: 0.0 };
        let full = Storm { intensity: 1.0, gust: 1.0, wind: 1.0, clock: 0.0 };
        let (Some(light), Some(gusty), Some(full)) =
            (sandstorm_spawning(&light), sandstorm_spawning(&gusty), sandstorm_spawning(&full))
        else {
            panic!("a storm above 0.01 spawns dust");
        };
        assert!(light < gusty && gusty < full && full <= 1.0);
    }

    #[test]
    fn engine_flame_always_points_backwards() {
        // Simulated in the ship's own space, so steering backwards can never
        // make the flame overtake the ship.
        assert_eq!(ENGINE_FLAME_SPACE, SimulationSpace::Local);
        let (min, max) = engine_flame_velocity_bounds();
        assert!(max.x < 0.0, "flame particles must always move backwards, max.x = {}", max.x);
        assert!(min.x <= max.x);
    }

    #[test]
    fn wingman_flame_matches_scaled_hull() {
        use crate::mechanics::wingmen::WINGMAN_MODEL_SCALE;
        let player = engine_mount(false);
        let wingman = engine_mount(true);
        assert!((wingman.translation - player.translation * WINGMAN_MODEL_SCALE).length() < 1e-6);
        assert!((wingman.scale - player.scale * WINGMAN_MODEL_SCALE).length() < 1e-6);
    }

    #[test]
    fn blood_drops_fall_and_fade_without_glowing() {
        for large in [false, true] {
            let blood = blood_burst(large);
            assert_eq!(blood.sprite, ParticleSprite::Drop);
            assert!(blood.gravity < 0.0 && !blood.additive);
            assert_eq!(blood.colors.last().unwrap().1.w, 0.0);
            assert!(blood.lifetime.1 < 1.1);
        }
        assert!(blood_burst(true).count > blood_burst(false).count);
    }

    #[test]
    fn explosions_scale_with_size() {
        let small = explosion_radius(false);
        let large = explosion_radius(true);
        // Enemy hulls are ~0.5-1.2 units; the fireball must dwarf them.
        assert!(small >= 2.5, "small explosions must read clearly, reach {small}");
        assert!(large >= 1.8 * small, "large {large} vs small {small}");
    }

    #[test]
    fn fire_is_glowing_billowy_puffs_that_expand() {
        for large in [false, true] {
            let fire = fire_burst(large);
            assert_eq!(fire.sprite, ParticleSprite::Puff);
            assert!(fire.colors[0].1.x > 1.0, "fire glows (HDR colour)");
            assert!(!fire.additive, "blended, so fire stays orange over the bright sky");
            assert!(fire.size_end > 1.0, "fireball expands, end {}", fire.size_end);
        }
    }

    #[test]
    fn smoke_is_blended_puffs_that_billow_out() {
        let smoke = smoke_burst(true);
        assert_eq!(smoke.sprite, ParticleSprite::Puff);
        assert!(!smoke.additive, "smoke darkens what is behind it");
        assert!(smoke.size_end >= 1.8, "smoke billows, end {}", smoke.size_end);
        assert!(smoke.lifetime.1 > fire_burst(true).lifetime.1, "smoke outlives fire");
    }

    #[test]
    fn sparks_are_streaks_along_their_velocity() {
        for large in [false, true] {
            let sparks = spark_burst(large);
            assert_eq!(sparks.sprite, ParticleSprite::Spark);
            assert!(sparks.additive);
            assert!(sparks.stretch >= 4.0, "streak length ratio {}", sparks.stretch);
            assert!(sparks.gravity < 0.0, "sparks fall");
            assert!(sparks.speed.1 > fire_burst(large).speed.1, "sparks outrun the fire");
        }
    }

    #[test]
    fn every_explosion_has_fire_smoke_and_sparks() {
        for large in [false, true] {
            let layers = explosion_layers(large);
            for layer in [Layer::Flash, Layer::Fire, Layer::Smoke, Layer::Sparks] {
                assert!(layers.contains(&layer), "large={large} missing {layer:?}");
            }
        }
    }

    #[test]
    fn missile_exhaust_points_backwards_and_smoke_stays_behind() {
        // The exhaust rides with the missile; the smoke is left in the world.
        assert_eq!(MISSILE_EXHAUST_SPACE, SimulationSpace::Local);
        let fastest_forward = MISSILE_EXHAUST_VELOCITY.x + MISSILE_EXHAUST_JITTER.x * 0.5;
        assert!(fastest_forward < 0.0, "exhaust max x velocity {fastest_forward}");
        assert_eq!(MISSILE_TRAIL_SPACE, SimulationSpace::Global);
    }

    #[test]
    fn missile_trail_mount_cancels_the_bullet_scale() {
        // Bullets are scaled by their radius; the trail is designed in world
        // units, so its mount undoes that scale and sits at the nozzle.
        let radius = 0.2;
        let mount = missile_trail_mount(BulletKind::Missile, radius);
        assert!((mount.scale * radius - Vec3::ONE).length() < 1e-5);
        assert!(mount.translation.x < -1.0, "at the tail, x = {}", mount.translation.x);
    }

    #[test]
    fn shockwave_glows_for_the_active_window() {
        assert!((shockwave_glow(0.0) - 1.0).abs() < 1e-6);
        assert!((shockwave_glow(SHOCKWAVE_SECS) - SHOCKWAVE_HOLD_GLOW).abs() < 1e-5);
        assert!((shockwave_glow(PARRY_ACTIVE_SECS * 0.5) - SHOCKWAVE_HOLD_GLOW).abs() < 1e-5);
        assert!(shockwave_glow(PARRY_ACTIVE_SECS - SHOCKWAVE_SECS * 0.5) < SHOCKWAVE_HOLD_GLOW);
        assert_eq!(shockwave_glow(PARRY_ACTIVE_SECS), 0.0);
    }

    #[test]
    fn shockwave_grows_to_parry_radius() {
        assert_eq!(shockwave_radius(0.0), 0.0);
        assert!((shockwave_radius(SHOCKWAVE_SECS) - PARRY_RADIUS).abs() < 1e-5);
        assert!(shockwave_radius(SHOCKWAVE_SECS * 0.5) > 0.0);
        assert!(shockwave_radius(SHOCKWAVE_SECS * 0.5) < PARRY_RADIUS);
        assert!((shockwave_radius(SHOCKWAVE_SECS * 2.0) - PARRY_RADIUS).abs() < 1e-5);
    }

    #[test]
    fn screen_shake_is_bounded_and_decays() {
        let mut shake = ScreenShake::default();
        shake.trigger(0.25, 10.0);
        let mut max_offset = 0.0_f32;
        let mut t = 0.0;
        while t < 0.25 {
            max_offset = max_offset.max(shake.offset(t).length());
            shake.tick(1.0 / 120.0);
            t += 1.0 / 120.0;
        }
        assert!(max_offset > 0.0, "shake should move the camera");
        assert!(max_offset <= MAX_SHAKE_AMPLITUDE + 1e-5, "offset {max_offset}");
        shake.tick(0.1);
        assert_eq!(shake.offset(t), Vec2::ZERO);
    }

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, VfxPlugin));
        app
    }

    #[test]
    fn player_hit_starts_short_shake() {
        let mut app = test_app();
        app.world_mut()
            .resource_mut::<Messages<PlayerHit>>()
            .write(PlayerHit { pos: Vec2::ZERO });
        app.update();
        let shake = app.world().resource::<ScreenShake>();
        assert!((shake.duration - PLAYER_HIT_SHAKE_SECS).abs() < 1e-6);
        assert!(shake.remaining > 0.0);
    }

    #[test]
    fn damaged_enemy_gets_white_flash() {
        let mut app = test_app();
        let enemy = app.world_mut().spawn(Transform::default()).id();
        app.world_mut()
            .resource_mut::<Messages<Damaged>>()
            .write(Damaged { entity: enemy, amount: 1 });
        app.update();
        let flashes: Vec<_> = app
            .world_mut()
            .query::<(&HitFlash, &ChildOf)>()
            .iter(app.world())
            .map(|(_, parent)| parent.parent())
            .collect();
        assert_eq!(flashes, vec![enemy]);
    }

    #[test]
    fn damaged_despawned_entity_is_ignored() {
        let mut app = test_app();
        let gone = app.world_mut().spawn(Transform::default()).id();
        app.world_mut().despawn(gone);
        app.world_mut()
            .resource_mut::<Messages<Damaged>>()
            .write(Damaged { entity: gone, amount: 1 });
        app.update();
        let count = app.world_mut().query::<&HitFlash>().iter(app.world()).count();
        assert_eq!(count, 0);
    }
}

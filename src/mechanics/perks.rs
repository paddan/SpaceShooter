//! Upgrade gates: perks the player picks in flight.
//!
//! A `PerkGate` timeline event sends three perk badges drifting in, stacked
//! top, middle and bottom. Flying into one claims that perk for the rest of
//! the run and dissolves the other two, so the choice is made with the ship,
//! without pausing the flight. Perks change how the existing mechanics behave
//! (heat, graze, parry, pickups, hits) instead of adding new buttons.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::time::Fixed;

use crate::combat::{Faction, Invulnerable};
use crate::core::{Depth, GameSet, PLAY_HALF_H, PLAY_HALF_W, PlanePos};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::mechanics::powerups::{FALLBACK_SCROLL_SPEED, icon_mesh};
use crate::player::Player;

/// One upgrade the player can pick at a gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Perk {
    /// The guns heat up 40 % more slowly.
    Coolant,
    /// Powerups are pulled in from afar.
    Magnet,
    /// A parry costs 35 % of the graze meter instead of 50 %.
    Overcharge,
    /// Grazing fills the meter and the multiplier 50 % faster.
    GrazeAmp,
    /// A shield that absorbs one hit and recharges.
    Plating,
    /// Every fourth volley also launches two homing seekers.
    Seekers,
    /// Every shot deals one more damage.
    HeavyRounds,
    /// Repeatable: one extra life.
    Repair,
    /// Repeatable: one weapon level.
    Arsenal,
    /// Repeatable: a full graze meter.
    Surge,
}

impl Perk {
    /// Perks that are kept for the run; each can be owned once.
    pub const LASTING: [Perk; 7] = [
        Perk::Coolant,
        Perk::Magnet,
        Perk::Overcharge,
        Perk::GrazeAmp,
        Perk::Plating,
        Perk::Seekers,
        Perk::HeavyRounds,
    ];
    /// Instant perks that fill a gate once the lasting ones run out.
    pub const FILLERS: [Perk; 3] = [Perk::Repair, Perk::Arsenal, Perk::Surge];

    pub fn name(self) -> &'static str {
        match self {
            Perk::Coolant => "COOLANT",
            Perk::Magnet => "MAGNET",
            Perk::Overcharge => "OVERCHARGE",
            Perk::GrazeAmp => "GRAZE AMP",
            Perk::Plating => "PLATING",
            Perk::Seekers => "SEEKERS",
            Perk::HeavyRounds => "HEAVY ROUNDS",
            Perk::Repair => "REPAIR",
            Perk::Arsenal => "ARSENAL",
            Perk::Surge => "SURGE",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Perk::Coolant => "guns heat 40% slower",
            Perk::Magnet => "pulls in powerups",
            Perk::Overcharge => "parry costs 35%",
            Perk::GrazeAmp => "graze charges 50% faster",
            Perk::Plating => "shield absorbs a hit, recharges",
            Perk::Seekers => "homing missiles",
            Perk::HeavyRounds => "+1 damage per shot",
            Perk::Repair => "+1 life",
            Perk::Arsenal => "+1 weapon level",
            Perk::Surge => "full graze meter",
        }
    }

    /// Whether the perk is spent the moment it is taken.
    pub fn is_instant(self) -> bool {
        Self::FILLERS.contains(&self)
    }

    /// Badge colour (linear, used as emissive).
    fn colour(self) -> LinearRgba {
        match self {
            Perk::Coolant => LinearRgba::rgb(0.2, 0.9, 2.4),
            Perk::Magnet => LinearRgba::rgb(2.4, 0.5, 1.6),
            Perk::Overcharge => LinearRgba::rgb(0.4, 2.4, 2.4),
            Perk::GrazeAmp => LinearRgba::rgb(0.5, 2.2, 2.6),
            Perk::Plating => LinearRgba::rgb(1.4, 1.6, 2.6),
            Perk::Seekers => LinearRgba::rgb(2.6, 1.2, 0.3),
            Perk::HeavyRounds => LinearRgba::rgb(2.6, 0.6, 0.4),
            Perk::Repair => LinearRgba::rgb(0.6, 2.6, 0.8),
            Perk::Arsenal => LinearRgba::rgb(2.6, 2.0, 0.4),
            Perk::Surge => LinearRgba::rgb(0.3, 2.4, 2.0),
        }
    }

    /// Line strokes of the badge icon, in a unit badge.
    fn strokes(self) -> &'static [&'static [[f32; 2]]] {
        match self {
            // A snowflake.
            Perk::Coolant => &[
                &[[0.0, -0.32], [0.0, 0.32]],
                &[[-0.28, -0.16], [0.28, 0.16]],
                &[[-0.28, 0.16], [0.28, -0.16]],
            ],
            // A horseshoe magnet.
            Perk::Magnet => &[&[[-0.22, 0.3], [-0.22, -0.08], [-0.12, -0.26], [0.12, -0.26], [0.22, -0.08], [0.22, 0.3]]],
            // A double chevron outwards.
            Perk::Overcharge => &[
                &[[-0.3, 0.2], [-0.1, 0.0], [-0.3, -0.2]],
                &[[0.3, 0.2], [0.1, 0.0], [0.3, -0.2]],
            ],
            // A zigzag wave.
            Perk::GrazeAmp => &[&[[-0.32, 0.0], [-0.16, 0.22], [0.0, -0.22], [0.16, 0.22], [0.32, 0.0]]],
            // A shield.
            Perk::Plating => &[&[[-0.24, 0.26], [0.24, 0.26], [0.24, 0.0], [0.0, -0.3], [-0.24, 0.0], [-0.24, 0.26]]],
            // Two arrows curving up and down.
            Perk::Seekers => &[
                &[[-0.3, -0.05], [0.0, 0.1], [0.28, 0.3]],
                &[[-0.3, 0.05], [0.0, -0.1], [0.28, -0.3]],
            ],
            // A thick bar.
            Perk::HeavyRounds => &[
                &[[-0.3, 0.08], [0.3, 0.08]],
                &[[-0.3, -0.08], [0.3, -0.08]],
                &[[0.3, 0.08], [0.3, -0.08]],
            ],
            // A plus.
            Perk::Repair => &[&[[-0.28, 0.0], [0.28, 0.0]], &[[0.0, -0.28], [0.0, 0.28]]],
            // A chevron up.
            Perk::Arsenal => &[&[[-0.28, -0.12], [0.0, 0.16], [0.28, -0.12]]],
            // A lightning bolt.
            Perk::Surge => &[&[[0.11, 0.34], [-0.19, 0.02], [0.16, 0.02], [-0.12, -0.33]]],
        }
    }
}

/// How much heat one volley adds with [`Perk::Coolant`].
pub const COOLANT_HEAT_FACTOR: f32 = 0.6;
/// Parry cost with [`Perk::Overcharge`].
pub const OVERCHARGE_PARRY_COST: f32 = 35.0;
/// Graze gain factor with [`Perk::GrazeAmp`].
pub const GRAZE_AMP_FACTOR: f32 = 1.5;
/// Pickup radius with [`Perk::Magnet`].
pub const MAGNET_PICKUP_RADIUS: f32 = 1.6;
/// Powerups within this distance are pulled towards the ship with [`Perk::Magnet`].
pub const MAGNET_PULL_RADIUS: f32 = 7.0;
/// How fast a magnetised powerup flies at the ship.
pub const MAGNET_PULL_SPEED: f32 = 11.0;
/// Seconds the [`Perk::Plating`] shield takes to recharge after a hit.
pub const SHIELD_RECHARGE_SECS: f32 = 20.0;
/// Invulnerability after the shield absorbs a hit.
pub const SHIELD_BREAK_INVULN_SECS: f32 = 1.2;
/// Enemy bullets this close to a shield break are cleared.
pub const SHIELD_BREAK_CLEAR_RADIUS: f32 = 3.5;
/// Volleys between two salvos of [`Perk::Seekers`].
pub const SEEKER_EVERY: u32 = 4;

/// The perks the player owns this run.
#[derive(Resource, Debug, Clone)]
pub struct Perks {
    pub owned: Vec<Perk>,
    selected: usize,
    seeker_volleys: u32,
    /// The [`Perk::Plating`] shield is up.
    pub shield_up: bool,
    /// Seconds until the shield is back up.
    pub shield_recharge: f32,
    /// Varies which perks gates offer from run to run.
    pub seed: u32,
    /// Gates opened this run, so every gate offers a different hand.
    pub gates: u32,
}

impl Default for Perks {
    fn default() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.subsec_nanos());
        Self {
            owned: Vec::new(),
            selected: 0,
            seeker_volleys: 0,
            shield_up: false,
            shield_recharge: 0.0,
            seed,
            gates: 0,
        }
    }
}

impl Perks {
    /// Equips the owned perk at `index`. False if out of range.
    pub fn select(&mut self, index: usize) -> bool {
        let ok = index < self.owned.len();
        if ok {
            self.selected = index;
        }
        ok
    }

    pub fn active(&self) -> Option<Perk> {
        self.owned.get(self.selected).copied()
    }

    pub fn cycle(&mut self, step: i32) {
        if !self.owned.is_empty() {
            self.selected = (self.selected as i32 + step).rem_euclid(self.owned.len() as i32) as usize;
        }
    }

    /// Gameplay effects depend on the equipped perk. Gate offers use the full inventory.
    pub fn has(&self, perk: Perk) -> bool {
        self.active() == Some(perk)
    }

    /// Takes a lasting perk. Instant perks are applied by the caller.
    pub fn take(&mut self, perk: Perk) {
        if perk.is_instant() || self.owned.contains(&perk) {
            return;
        }
        self.selected = self.owned.len();
        self.owned.push(perk);
        if perk == Perk::Plating {
            self.shield_up = true;
        }
    }

    pub fn heat_factor(&self) -> f32 {
        if self.has(Perk::Coolant) { COOLANT_HEAT_FACTOR } else { 1.0 }
    }

    pub fn parry_cost(&self) -> f32 {
        if self.has(Perk::Overcharge) {
            OVERCHARGE_PARRY_COST
        } else {
            crate::mechanics::parry::PARRY_COST
        }
    }

    pub fn graze_factor(&self) -> f32 {
        if self.has(Perk::GrazeAmp) { GRAZE_AMP_FACTOR } else { 1.0 }
    }

    pub fn pickup_radius(&self) -> f32 {
        if self.has(Perk::Magnet) {
            MAGNET_PICKUP_RADIUS
        } else {
            crate::mechanics::powerups::PICKUP_RADIUS
        }
    }

    /// Only equipped volleys count. Switching pauses progress until the
    /// perk returns, and a fresh run starts with an empty counter.
    pub(crate) fn launch_seekers(&mut self) -> bool {
        if !self.has(Perk::Seekers) {
            return false;
        }
        self.seeker_volleys = (self.seeker_volleys + 1) % SEEKER_EVERY;
        self.seeker_volleys == 0
    }

    pub fn bonus_damage(&self) -> i32 {
        i32::from(self.has(Perk::HeavyRounds))
    }

    /// Spends the shield on a hit. Returns whether the hit was absorbed.
    pub fn absorb_hit(&mut self) -> bool {
        if !self.has(Perk::Plating) || !self.shield_up {
            return false;
        }
        self.shield_up = false;
        self.shield_recharge = SHIELD_RECHARGE_SECS;
        true
    }

    /// Recharges the shield.
    pub fn tick(&mut self, dt: f32) {
        if self.has(Perk::Plating) && !self.shield_up {
            self.shield_recharge = (self.shield_recharge - dt).max(0.0);
            if self.shield_recharge <= 0.0 {
                self.shield_up = true;
            }
        }
    }

    /// The three perks the next gate offers: lasting perks not owned yet in
    /// a shuffled order, topped up with instant ones.
    pub fn offer(&self, gate: u32) -> [Perk; 3] {
        let mut open: Vec<Perk> = Perk::LASTING.into_iter().filter(|perk| !self.owned.contains(perk)).collect();
        // Fisher-Yates with a small hash so the order is repeatable per gate.
        let mut state = self.seed ^ gate.wrapping_mul(0x9E37_79B9);
        for i in (1..open.len()).rev() {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            open.swap(i, state as usize % (i + 1));
        }
        let mut fillers = Perk::FILLERS.into_iter().cycle().skip(gate as usize % 3);
        let mut hand = [Perk::Repair; 3];
        for slot in &mut hand {
            *slot = open.pop().unwrap_or_else(|| fillers.next().unwrap_or(Perk::Repair));
        }
        hand
    }
}

/// A perk badge waiting to be flown into.
#[derive(Component, Debug, Clone, Copy)]
pub struct PerkPickup {
    pub perk: Perk,
    /// The gate this badge belongs to; taking one removes its siblings.
    pub gate: u32,
}

/// Sent when the player flies into a perk badge.
#[derive(Message, Debug, Clone, Copy)]
pub struct PerkChosen(pub Perk);

/// Sent when the shield absorbs a hit.
#[derive(Message, Debug, Clone, Copy)]
pub struct ShieldBroken {
    pub pos: Vec2,
}

/// Distance from the ship centre at which a perk badge is taken.
pub const PERK_PICKUP_RADIUS: f32 = 1.0;
/// Perk badges drift at this fraction of the scroll speed, so there is time
/// to read them and choose.
pub const PERK_DRIFT_FACTOR: f32 = 0.55;
/// How far ahead of the screen a gate checks the ground and roof; about the
/// world that scrolls by while the badges cross.
const GATE_LOOKAHEAD: f32 = 70.0;
/// Spacing kept from the ground and the ravine roof.
const GATE_EDGE_CLEARANCE: f32 = 1.4;

/// Heights of a gate's three badges at level x, top first, inside the open
/// gap between ground and roof.
pub fn gate_heights(floor: f32, roof: f32) -> [f32; 3] {
    let low = floor.max(-PLAY_HALF_H) + GATE_EDGE_CLEARANCE;
    let high = roof.min(PLAY_HALF_H) - GATE_EDGE_CLEARANCE;
    let (low, high) = if high > low { (low, high) } else { (low, low) };
    [0.85, 0.5, 0.15].map(|f| low + (high - low) * f)
}

/// Shared badge visuals.
#[derive(Resource, Debug, Clone, Default)]
pub struct PerkAssets {
    plate: Handle<Mesh>,
    rim: Handle<Mesh>,
    backdrop: Handle<StandardMaterial>,
    shield: Handle<Mesh>,
    shield_material: Handle<StandardMaterial>,
    icons: Vec<(Perk, Handle<Mesh>, Handle<StandardMaterial>)>,
}

fn setup_perk_assets(
    mut commands: Commands,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_mut()) else {
        return;
    };
    let icons = Perk::LASTING
        .into_iter()
        .chain(Perk::FILLERS)
        .map(|perk| {
            let ink = StandardMaterial {
                base_color: Color::LinearRgba(perk.colour() * 0.4),
                emissive: perk.colour() * 1.6,
                unlit: true,
                fog_enabled: false,
                ..default()
            };
            (perk, meshes.add(icon_mesh(perk.strokes())), materials.add(ink))
        })
        .collect();
    commands.insert_resource(PerkAssets {
        plate: meshes.add(RegularPolygon::new(0.72, 6)),
        rim: meshes.add(Annulus::new(0.64, 0.74).mesh().resolution(6)),
        backdrop: materials.add(StandardMaterial {
            base_color: Color::srgb(0.05, 0.05, 0.08),
            unlit: true,
            fog_enabled: false,
            ..default()
        }),
        shield: meshes.add(Sphere::new(1.0).mesh().ico(3).expect("valid sphere")),
        shield_material: materials.add(StandardMaterial {
            base_color: Color::srgba(0.4, 0.7, 1.0, 0.12),
            emissive: LinearRgba::rgb(0.15, 0.4, 0.9),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            fog_enabled: false,
            ..default()
        }),
        icons,
    });
}

/// Spawns one perk badge.
pub fn spawn_perk_pickup(commands: &mut Commands, perk: Perk, gate: u32, at: Vec2, assets: &PerkAssets) -> Entity {
    let mut badge = commands.spawn((
        PerkPickup { perk, gate },
        PlanePos::new(at),
        Depth(0.0),
        Transform::from_xyz(at.x, at.y, 0.0),
        Visibility::default(),
    ));
    if let Some((_, icon, ink)) = assets.icons.iter().find(|(kind, ..)| *kind == perk) {
        badge.with_children(|badge| {
            badge.spawn((
                Mesh3d(assets.plate.clone()),
                MeshMaterial3d(assets.backdrop.clone()),
                Transform::from_xyz(0.0, 0.0, 0.12).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_6)),
                NotShadowCaster,
            ));
            badge.spawn((
                Mesh3d(assets.rim.clone()),
                MeshMaterial3d(ink.clone()),
                Transform::from_xyz(0.0, 0.0, 0.14).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_6)),
                NotShadowCaster,
            ));
            badge.spawn((
                Mesh3d(icon.clone()),
                MeshMaterial3d(ink.clone()),
                Transform::from_xyz(0.0, 0.0, 0.15).with_scale(Vec3::splat(1.2)),
                NotShadowCaster,
            ));
        });
    }
    badge.id()
}

/// Opens a gate: three badges just past the right edge, spread through the
/// open gap at that point.
pub fn open_gate(
    commands: &mut Commands,
    perks: &mut Perks,
    assets: &PerkAssets,
    terrain: Option<&TerrainProfile>,
    distance: f32,
) {
    let x = PLAY_HALF_W + 1.5;
    let (floor, roof) = terrain.map_or((-PLAY_HALF_H, PLAY_HALF_H), |terrain| {
        // The tightest gap under the badges while they cross the screen: the
        // world scrolls on beneath them, so look well ahead.
        let mut floor = f32::MIN;
        let mut roof = f32::MAX;
        let mut sx = -PLAY_HALF_W;
        while sx <= x + GATE_LOOKAHEAD {
            floor = floor.max(terrain.ground_y(distance + sx));
            roof = roof.min(terrain.ceiling_y(distance + sx).unwrap_or(PLAY_HALF_H));
            sx += 1.0;
        }
        (floor, roof)
    });
    let gate = perks.gates;
    perks.gates += 1;
    for (perk, y) in perks.offer(gate).into_iter().zip(gate_heights(floor, roof)) {
        spawn_perk_pickup(commands, perk, gate, Vec2::new(x, y), assets);
    }
}

/// Drifts perk badges left, slower than the world, with a gentle bob.
fn drift_perks(
    time: Res<Time<Fixed>>,
    clock: Option<Res<LevelClock>>,
    mut badges: Query<(&PerkPickup, &mut PlanePos)>,
) {
    let speed = clock
        .map(|clock| clock.speed)
        .filter(|speed| *speed > 0.0)
        .unwrap_or(FALLBACK_SCROLL_SPEED);
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (badge, mut pos) in &mut badges {
        let bob = 0.35 * (t * 2.2 + badge.perk as u32 as f32).cos() * dt;
        let next = pos.curr + Vec2::new(-speed * PERK_DRIFT_FACTOR * dt, bob);
        pos.set(next);
    }
}

/// Takes the badge the ship flies into and dissolves its siblings.
fn collect_perks(
    mut commands: Commands,
    mut perks: ResMut<Perks>,
    mut chosen: MessageWriter<PerkChosen>,
    players: Query<&PlanePos, With<Player>>,
    badges: Query<(Entity, &PerkPickup, &PlanePos)>,
) {
    let Some(ship) = players.iter().next() else {
        return;
    };
    let Some((_, taken, _)) = badges
        .iter()
        .find(|(_, _, pos)| pos.curr.distance(ship.curr) <= PERK_PICKUP_RADIUS)
    else {
        return;
    };
    let taken = *taken;
    perks.take(taken.perk);
    chosen.write(PerkChosen(taken.perk));
    for (entity, badge, _) in &badges {
        if badge.gate == taken.gate {
            commands.entity(entity).despawn();
        }
    }
}

/// Applies instant perks to the run's resources.
fn apply_instant_perks(
    mut chosen: MessageReader<PerkChosen>,
    mut lives: ResMut<crate::mechanics::lives::Lives>,
    mut weapon: ResMut<crate::combat::weapons::WeaponLevel>,
    mut surplus: ResMut<crate::combat::weapons::WeaponSurplus>,
    mut graze: ResMut<crate::mechanics::graze::GrazeMeter>,
    mut sound: MessageWriter<crate::audio::SoundCue>,
) {
    for PerkChosen(perk) in chosen.read() {
        sound.write(crate::audio::SoundCue::Rescue);
        match perk {
            Perk::Repair => lives.gain(),
            Perk::Arsenal => crate::combat::weapons::upgrade_weapon(&mut weapon, &mut surplus),
            Perk::Surge => graze.value = crate::mechanics::graze::GRAZE_METER_MAX,
            _ => {}
        }
    }
}

/// Removes badges that drifted past the left edge.
fn despawn_missed_perks(mut commands: Commands, badges: Query<(Entity, &PlanePos), With<PerkPickup>>) {
    for (entity, pos) in &badges {
        if pos.curr.x < -PLAY_HALF_W - 3.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Recharges the shield.
fn tick_perks(time: Res<Time<Fixed>>, mut perks: ResMut<Perks>) {
    perks.tick(time.delta_secs());
}

/// Lets the [`Perk::Plating`] shield take a hit at `pos`: clears the
/// bullets around it and makes the ship briefly invulnerable. Returns whether
/// the hit was absorbed; called by the life system before it costs a life.
pub fn shield_absorbs_hit(
    commands: &mut Commands,
    perks: &mut Perks,
    pos: Vec2,
    bullets: impl Iterator<Item = (Entity, Faction, Vec2)>,
    players: impl Iterator<Item = Entity>,
) -> bool {
    if !perks.absorb_hit() {
        return false;
    }
    let clear_sq = SHIELD_BREAK_CLEAR_RADIUS * SHIELD_BREAK_CLEAR_RADIUS;
    for (entity, faction, at) in bullets {
        if faction == Faction::Enemy && at.distance_squared(pos) <= clear_sq {
            commands.entity(entity).despawn();
        }
    }
    for player in players {
        commands.entity(player).insert(Invulnerable { secs: SHIELD_BREAK_INVULN_SECS });
    }
    true
}

/// The visible shield bubble around the ship.
#[derive(Component)]
struct ShieldBubble;

/// Gives the ship a shield bubble and shows it while the shield is up.
fn sync_shield_bubble(
    mut commands: Commands,
    perks: Res<Perks>,
    assets: Res<PerkAssets>,
    time: Res<Time>,
    players: Query<(Entity, Option<&Children>), With<Player>>,
    mut bubbles: Query<(&mut Visibility, &mut Transform), With<ShieldBubble>>,
) {
    if assets.shield == Handle::default() {
        return;
    }
    for (player, children) in &players {
        let has_bubble = children.is_some_and(|children| children.iter().any(|child| bubbles.contains(child)));
        if !has_bubble {
            commands.entity(player).with_child((
                ShieldBubble,
                Mesh3d(assets.shield.clone()),
                MeshMaterial3d(assets.shield_material.clone()),
                Transform::from_scale(Vec3::splat(1.25)),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
    let pulse = 1.25 + 0.04 * (time.elapsed_secs() * 3.0).sin();
    for (mut visibility, mut transform) in &mut bubbles {
        let wanted = if perks.has(Perk::Plating) && perks.shield_up { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != wanted {
            *visibility = wanted;
        }
        transform.scale = Vec3::splat(pulse);
    }
}

/// Wires up perk gates, perk effects that live here and the shield.
pub struct PerkPlugin;

impl Plugin for PerkPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Perks>()
            .init_resource::<PerkAssets>()
            .add_message::<PerkChosen>()
            .add_message::<ShieldBroken>()
            .add_systems(Startup, setup_perk_assets)
            .add_systems(Update, sync_shield_bubble)
            .add_systems(
                FixedUpdate,
                (
                    drift_perks.in_set(GameSet::Movement),
                    (collect_perks, apply_instant_perks).chain().in_set(GameSet::Resolve),
                    tick_perks.in_set(GameSet::Resolve),
                    despawn_missed_perks.in_set(GameSet::Cleanup),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn perks(seed: u32) -> Perks {
        Perks { seed, ..Perks::default() }
    }

    #[test]
    fn a_gate_offers_three_different_unowned_perks() {
        let mut owned = perks(7);
        owned.take(Perk::Coolant);
        for gate in 0..10 {
            let hand = owned.offer(gate);
            let unique: HashSet<_> = hand.iter().collect();
            assert_eq!(unique.len(), 3, "gate {gate} offered {hand:?}");
            assert!(!hand.contains(&Perk::Coolant));
            assert!(hand.iter().all(|perk| !perk.is_instant()));
        }
    }

    #[test]
    fn gates_vary_with_the_gate_number() {
        let run = perks(12345);
        let hands: HashSet<_> = (0..6).map(|gate| run.offer(gate)).collect();
        assert!(hands.len() > 1);
    }

    #[test]
    fn gates_fill_with_instant_perks_once_everything_is_owned() {
        let mut run = perks(1);
        for perk in Perk::LASTING {
            run.take(perk);
        }
        let hand = run.offer(3);
        assert!(hand.iter().all(|perk| perk.is_instant()));
        assert_eq!(hand.iter().collect::<HashSet<_>>().len(), 3);

        let mut nearly = perks(1);
        for perk in &Perk::LASTING[..6] {
            nearly.take(*perk);
        }
        let hand = nearly.offer(0);
        assert!(hand.contains(&Perk::LASTING[6]));
        assert_eq!(hand.iter().filter(|perk| perk.is_instant()).count(), 2);
    }

    #[test]
    fn perks_change_the_mechanics() {
        let mut run = perks(0);
        assert_eq!(run.heat_factor(), 1.0);
        assert_eq!(run.parry_cost(), crate::mechanics::parry::PARRY_COST);
        run.take(Perk::Coolant);
        run.take(Perk::Overcharge);
        run.take(Perk::HeavyRounds);
        assert_eq!(run.bonus_damage(), 1);
        assert_eq!(run.heat_factor(), 1.0);
        run.cycle(-1);
        assert_eq!(run.bonus_damage(), 0);
        assert_eq!(run.parry_cost(), OVERCHARGE_PARRY_COST);
        run.cycle(-1);
        assert_eq!(run.heat_factor(), COOLANT_HEAT_FACTOR);
        assert_eq!(run.parry_cost(), crate::mechanics::parry::PARRY_COST);
        run.cycle(-1);
        assert_eq!(run.active(), Some(Perk::HeavyRounds));
        run.take(Perk::Repair);
        assert!(!run.has(Perk::Repair), "instant perks are not kept");
    }

    #[test]
    fn seekers_count_only_equipped_volleys_across_switches() {
        let mut run = perks(0);
        run.take(Perk::HeavyRounds);
        for _ in 0..3 {
            assert!(!run.launch_seekers());
        }
        run.take(Perk::Seekers);
        assert!(!run.launch_seekers());
        run.cycle(-1);
        assert!(!run.launch_seekers());
        run.cycle(1);
        assert!(!run.launch_seekers());
        assert!(!run.launch_seekers());
        assert!(run.launch_seekers());
        assert!(!run.launch_seekers());
    }

    #[test]
    fn stored_plating_neither_absorbs_nor_resets_on_switch() {
        let mut run = perks(0);
        run.take(Perk::Plating);
        run.take(Perk::Seekers);
        assert!(!run.absorb_hit());
        run.cycle(1);
        assert!(run.absorb_hit());
        run.cycle(1);
        run.tick(SHIELD_RECHARGE_SECS);
        run.cycle(1);
        assert!(!run.absorb_hit());
        run.tick(SHIELD_RECHARGE_SECS);
        assert!(run.absorb_hit());
    }

    #[test]
    fn shield_absorbs_one_hit_then_recharges() {
        let mut run = perks(0);
        assert!(!run.absorb_hit());
        run.take(Perk::Plating);
        assert!(run.absorb_hit());
        assert!(!run.absorb_hit());
        run.tick(SHIELD_RECHARGE_SECS - 0.1);
        assert!(!run.shield_up);
        run.tick(0.2);
        assert!(run.shield_up);
    }

    #[test]
    fn flying_into_a_badge_takes_it_and_dissolves_the_rest() {
        use crate::state::AppState;
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
        app.update();

        let ship = {
            let world = app.world_mut();
            let mut ships = world.query_filtered::<&PlanePos, With<Player>>();
            ships.single(world).expect("a ship in play").curr
        };
        let assets = PerkAssets::default();
        let other_gate = app
            .world_mut()
            .run_system_once(move |mut commands: Commands| {
                spawn_perk_pickup(&mut commands, Perk::Coolant, 0, ship + Vec2::new(0.1, 0.0), &assets);
                spawn_perk_pickup(&mut commands, Perk::Magnet, 0, ship + Vec2::new(0.0, 4.0), &PerkAssets::default());
                spawn_perk_pickup(&mut commands, Perk::Seekers, 1, ship + Vec2::new(0.0, -4.0), &PerkAssets::default())
            })
            .expect("badges spawn");
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(1.0 / 120.0));
        app.world_mut().run_schedule(FixedUpdate);

        let perks = app.world().resource::<Perks>();
        assert!(perks.has(Perk::Coolant));
        assert!(!perks.has(Perk::Magnet));
        let world = app.world_mut();
        let left: Vec<Perk> = world.query::<&PerkPickup>().iter(world).map(|badge| badge.perk).collect();
        assert_eq!(left, vec![Perk::Seekers], "only the other gate's badge remains");
        assert!(world.get_entity(other_gate).is_ok());
    }

    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn gate_badges_stay_inside_the_gap() {
        let [top, mid, low] = gate_heights(-5.0, 3.0);
        assert!(top > mid && mid > low);
        assert!(top <= 3.0 - GATE_EDGE_CLEARANCE + 1e-5);
        assert!(low >= -5.0 + GATE_EDGE_CLEARANCE - 1e-5);
    }
}

//! The moon's defence force, the Orrery's wreck on the way out, and the
//! Hollow Moon's batteries, iris and core. When the core gives way the
//! moon's crust flies apart in burning chunks, a shockwave runs out and a
//! flash covers the screen. The disc itself is drawn by the sky.
use super::*;
use crate::{
    audio::SoundCue,
    core::PlanePos,
    level::{biome::Biome, data::LevelData, timeline::LevelClock},
    player::Player,
    render::{
        terrain_mesh::{CaveChunk, TerrainChunk},
        vfx::{MAX_SHAKE_AMPLITUDE, ScreenShake},
    },
    veyra::{
        Guardian,
        moon::{BATTERIES, BREAK, CENTRE, IRIS, MoonSky, POLES, RADIUS, battery, iris, limb, rise},
    },
};

pub(in crate::veyra) const NAMES: [&str; 7] = [
    "regolith_mite",
    "crescent_cutter",
    "shard_carrier",
    "tide_buoy",
    "eclipse_eye",
    "ore_freighter",
    "crater_battery",
];
const DUST: Pigment = [0.34, 0.33, 0.37];
const SHADE: Pigment = [0.075, 0.075, 0.1];
const BLACK: Pigment = [0.014, 0.014, 0.024];
const SODIUM: Pigment = [2.6, 1.1, 0.2];
const COLD: Pigment = [0.3, 1.5, 2.7];
const CORONA: Pigment = [2.9, 2.2, 1.05];
const BLOOD: Pigment = [2.3, 0.22, 0.28];
const WHITE: Pigment = [3.4, 3.4, 3.6];
const EMBER: Pigment = [3., 0.9, 0.18];

pub(super) fn creature(name: &str) -> (Form, Form) {
    let (mut b, mut f) = (Form::default(), Form::default());
    let along = PI / 2.;
    match name {
        "regolith_mite" => {
            b.oval([0.15, 0., 0.], [0.72, 0.46, 0.44], SHADE);
            b.pod(Vec3::new(0.15, 0., 0.36), Vec3::new(0.06, 0.6, 0.06), PI / 2., SODIUM, 6);
            b.oval([-0.5, 0., 0.05], [0.34, 0.3, 0.3], BLACK);
            b.bead(Vec3::new(-0.75, 0.06, 0.2), 0.12, SODIUM);
            for i in 0..3 {
                for s in [-1., 1.] {
                    let x = 0.4 - i as f32 * 0.38;
                    f.pod(Vec3::new(x, s * 0.52, 0.), Vec3::new(0.05, 0.34, 0.05), s * (0.5 - i as f32 * 0.4), SHADE, 4);
                }
            }
        }
        "crescent_cutter" => {
            // A crescent whose horns lead the flight.
            b.arc(0.86, 0.2, 0., PI - 1.35, 2.7, DUST);
            b.arc(0.7, 0.07, 0.14, PI - 1.15, 2.3, COLD);
            b.bead(Vec3::new(0.15, 0., 0.), 0.26, SHADE);
            f.bead(Vec3::new(0.3, 0., 0.1), 0.16, BLOOD);
            for s in [-1., 1.] {
                f.bead((Vec2::from_angle(PI - s * 1.35) * 0.86).extend(0.1), 0.13, SODIUM);
            }
        }
        "shard_carrier" => {
            b.oval([0.; 3], [1.1, 0.62, 0.62], SHADE);
            b.oval([-0.15, 0., 0.3], [0.8, 0.36, 0.38], DUST);
            b.pod(Vec3::new(1.1, 0., 0.), Vec3::new(0.08, 0.42, 0.08), 0., COLD, 6);
            for i in 0..6 {
                let a = TAU * i as f32 / 6. + 0.3;
                let d = Vec2::from_angle(a);
                f.pod((d * Vec2::new(0.95, 0.75)).extend(0.), Vec3::new(0.12, 0.42, 0.12), a - PI / 2., if i % 2 == 0 { COLD } else { WHITE }, 4);
            }
        }
        "tide_buoy" => {
            b.oval([0.; 3], [0.62, 0.62, 0.62], BLACK);
            b.arc(0.9, 0.07, 0., 0., TAU, COLD);
            b.oval([0., 0., 0.45], [0.26, 0.26, 0.2], COLD);
            for i in 0..4 {
                let a = TAU * i as f32 / 4.;
                f.bead((Vec2::from_angle(a) * 1.22).extend(0.), 0.17, SODIUM);
                f.pod((Vec2::from_angle(a) * 0.95).extend(0.), Vec3::new(0.03, 0.22, 0.03), a + PI / 2., SHADE, 4);
            }
        }
        "eclipse_eye" => {
            b.oval([0.; 3], [0.92, 0.92, 0.3], BLACK);
            b.arc(0.96, 0.09, 0.05, 0., TAU, CORONA);
            b.oval([0., 0., 0.3], [0.3, 0.3, 0.1], WHITE);
            for i in 0..8 {
                let a = TAU * i as f32 / 8.;
                let long = if i % 2 == 0 { 0.5 } else { 0.32 };
                f.pod((Vec2::from_angle(a) * (1.05 + long * 0.5)).extend(0.), Vec3::new(0.06, long, 0.04), a + PI / 2., CORONA, 4);
            }
        }
        "ore_freighter" => {
            b.pod(Vec3::ZERO, Vec3::new(0.62, 1.7, 0.6), along, DUST, 10);
            for x in [-0.9, -0.1, 0.7] {
                b.pod(Vec3::new(x, 0., 0.), Vec3::new(0.64, 0.12, 0.63), along, SHADE, 10);
            }
            b.pod(Vec3::new(1.75, 0., 0.), Vec3::new(0.32, 0.3, 0.32), along, COLD, 8);
            for s in [-1., 1.] {
                f.bead(Vec3::new(-1.2, s * 0.55, 0.2), 0.09, if s > 0. { SODIUM } else { BLOOD });
                f.pod(Vec3::new(0.3, s * 0.66, 0.), Vec3::new(0.05, 0.5, 0.05), along, SHADE, 4);
            }
        }
        "crater_battery" => {
            b.oval([0., -0.45, 0.], [1.05, 0.38, 0.8], SHADE);
            b.oval([0., -0.05, 0.], [0.58, 0.5, 0.55], DUST);
            for s in [-1., 1.] {
                b.pod(Vec3::new(-0.42, 0.42 + s * 0.1, 0.12 * s), Vec3::new(0.07, 0.6, 0.07), 0.75, SHADE, 6);
            }
            f.bead(Vec3::new(-0.82, 0.86, 0.), 0.14, SODIUM);
            f.bead(Vec3::new(0.6, -0.4, 0.5), 0.08, BLOOD);
        }
        _ => unreachable!(),
    }
    (b, f)
}

#[derive(Component, Copy, Clone)]
enum Piece {
    Wreck(usize),
    Rock(usize),
    Battery(usize),
    Barrel(usize),
    Petal(usize),
    Rim,
    Core,
    Rail(usize),
    Chunk(usize),
    Shock,
    Flash,
}

impl Piece {
    /// What this piece is drawn as in the modern style. The flash is the same
    /// in both.
    fn costume(&self) -> Option<Costume> {
        Some(Costume(Some(match *self {
            Self::Flash => return None,
            Self::Wreck(i) => [Prop::WreckA, Prop::WreckB][i % 2],
            Self::Rock(_) => Prop::MoonRock,
            Self::Battery(_) => Prop::Silo,
            Self::Barrel(_) => Prop::SiloGuns,
            Self::Petal(_) => Prop::IrisBlade,
            Self::Rim => Prop::IrisRim,
            Self::Core => Prop::MoonCore,
            Self::Rail(_) => Prop::RailDriver,
            Self::Chunk(_) => Prop::Crust,
            Self::Shock => Prop::Shock,
        })))
    }
}

/// The additive veil laid over the screen at the moment of the break.
#[derive(Resource)]
struct FlashVeil(Handle<StandardMaterial>);

const PETALS: usize = 8;
const CHUNKS: usize = 30;

/// Seeded numbers in 0..1 for chunk `i`.
fn seed(i: usize, k: f32) -> f32 {
    ((i as f32 * 12.9898 + k * 78.233).sin() * 43758.545).fract().abs()
}

fn setup(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let mat = mats.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let veil = mats.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Add,
        base_color: Color::BLACK,
        ..default()
    });
    c.insert_resource(FlashVeil(veil.clone()));
    let mut add = |part: Piece, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>| {
        let costume = part.costume();
        let mut piece = c.spawn((
            part,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::default(),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
        ));
        if let Some(costume) = costume {
            piece.insert(costume);
        }
    };
    // What is left of the Orrery: broken ring arcs, dead nodes and the
    // cracked lens, still glowing faintly.
    for i in 0..8 {
        let mut w = Form::default();
        let k = i as f32;
        match i % 3 {
            0 => {
                w.arc(2.2 + k * 0.2, 0.09, 0., k, 1.1 + 0.3 * (k * 1.3).sin(), [0.12, 0.5, 0.9]);
                w.oval([2.2 + k * 0.2, 0., 0.], [0.4, 0.4, 0.2], [0.2, 0.22, 0.3]);
            }
            1 => {
                w.oval([0.; 3], [1.1, 1.1, 0.5], [0.012, 0.014, 0.045]);
                w.oval([0., 0., 0.35], [0.6, 0.6, 0.2], [0.9, 0.45, 0.2]);
                w.pod(Vec3::new(0.9, 0.2, 0.), Vec3::new(0.35, 0.7, 0.2), 0.8, [0.3, 0.34, 0.45], 6);
            }
            _ => {
                w.pod(Vec3::ZERO, Vec3::new(0.4, 0.75, 0.2), k, [0.3, 0.34, 0.45], 6);
                w.pod(Vec3::new(0.2, 0.3, 0.1), Vec3::new(0.05, 0.6, 0.04), k + 0.4, [1.3, 0.22, 2.5], 4);
            }
        }
        add(Piece::Wreck(i), &meshes.add(w.mesh()), &mat);
    }
    let mut rock = Form::default();
    for j in 0..5 {
        let k = j as f32;
        rock.pod(
            (Vec2::from_angle(k * 2.2) * 0.4).extend(0.),
            Vec3::new(0.45, 0.7 - k * 0.08, 0.5),
            k * 1.3,
            if j % 2 == 0 { [0.16, 0.155, 0.17] } else { [0.07, 0.07, 0.085] },
            5,
        );
    }
    let rock = meshes.add(rock.mesh());
    for i in 0..14 {
        add(Piece::Rock(i), &rock, &mat);
    }
    // A battery: a squat armoured dome on a collar sunk into its crater.
    let mut turret = Form::default();
    turret.oval([0., -0.3, 0.], [1.25, 0.45, 0.9], SHADE);
    turret.oval([0., 0.15, 0.], [0.9, 0.7, 0.75], DUST);
    turret.arc(0.95, 0.08, 0.3, 0., PI, SODIUM);
    turret.oval([0., 0.45, 0.6], [0.3, 0.2, 0.1], SODIUM);
    let turret = meshes.add(turret.mesh());
    let mut barrel = Form::default();
    for s in [-1., 1.] {
        barrel.pod(Vec3::new(-0.9, s * 0.2, 0.3), Vec3::new(0.1, 0.9, 0.1), PI / 2., SHADE, 6);
        barrel.bead(Vec3::new(-1.8, s * 0.2, 0.3), 0.12, SODIUM);
    }
    let barrel = meshes.add(barrel.mesh());
    for k in 0..BATTERIES.len() {
        add(Piece::Battery(k), &turret, &mat);
        add(Piece::Barrel(k), &barrel, &mat);
    }
    // Iris blades: long curved wedges that meet over the core.
    let mut petal = Form::default();
    petal.pod(Vec3::new(0., 1.05, 0.3), Vec3::new(0.62, 1.1, 0.2), 0.25, DUST, 8);
    petal.pod(Vec3::new(0.38, 1.2, 0.44), Vec3::new(0.05, 0.9, 0.04), 0.25, SODIUM, 4);
    let petal = meshes.add(petal.mesh());
    for i in 0..PETALS {
        add(Piece::Petal(i), &petal, &mat);
    }
    let mut rim = Form::default();
    rim.arc(2.15, 0.22, 0.1, 0., TAU, SHADE);
    rim.arc(1.92, 0.06, 0.35, 0., TAU, COLD);
    add(Piece::Rim, &meshes.add(rim.mesh()), &mat);
    let mut core = Form::default();
    core.oval([0., 0., -0.6], [1.75, 1.75, 0.9], [0.35, 1.9, 4.6]);
    core.oval([0., 0., -0.1], [1.3, 1.3, 0.7], [1.6, 3.4, 6.]);
    core.oval([0., 0., 0.25], [0.8, 0.8, 0.5], [7., 7., 7.5]);
    for i in 0..10 {
        let a = TAU * i as f32 / 10.;
        core.pod((Vec2::from_angle(a) * 1.15).extend(0.2), Vec3::new(0.05, 0.4, 0.04), a + PI / 2., [4., 5., 7.], 4);
    }
    add(Piece::Core, &meshes.add(core.mesh()), &mat);
    let mut rail = Form::default();
    rail.oval([0., 0., 0.], [1.1, 0.55, 0.8], SHADE);
    for s in [-1., 1.] {
        rail.pod(Vec3::new(s * 0.32, 1.6, 0.2), Vec3::new(0.09, 1.6, 0.09), 0., DUST, 6);
    }
    for j in 0..5 {
        rail.pod(Vec3::new(0., 0.6 + j as f32 * 0.55, 0.2), Vec3::new(0.42, 0.05, 0.05), PI / 2., COLD, 4);
    }
    let rail = meshes.add(rail.mesh());
    for k in 0..POLES.len() {
        add(Piece::Rail(k), &rail, &mat);
    }
    // Crust chunks: rock on the outside, molten where they tore loose.
    for i in 0..CHUNKS {
        let mut chunk = Form::default();
        let k = i as f32;
        for j in 0..4 {
            let q = j as f32;
            chunk.pod(
                (Vec2::from_angle(q * 1.9 + k) * 0.45).extend(0.),
                Vec3::new(0.55 - q * 0.07, 0.8 - q * 0.1, 0.5),
                q * 1.7 + k,
                if j == 0 { [0.2, 0.195, 0.21] } else { [0.11, 0.105, 0.12] },
                5,
            );
        }
        for j in 0..3 {
            let a = j as f32 * 2.1 + k;
            chunk.bead((Vec2::from_angle(a) * 0.62).extend(-0.2), 0.16, EMBER);
        }
        add(Piece::Chunk(i), &meshes.add(chunk.mesh()), &mat);
    }
    let mut shock = Form::default();
    shock.arc(1., 0.012, 0., 0., TAU, [3.5, 3.2, 2.8]);
    add(Piece::Shock, &meshes.add(shock.mesh()), &mat);
    let mut flash = Form::default();
    flash.oval([0.; 3], [1., 1., 0.02], [1., 1., 1.]);
    add(Piece::Flash, &meshes.add(flash.mesh()), &veil);
}

/// Brightness of the flash veil `b` seconds after the killing blow.
fn flash(b: f32) -> f32 {
    if b <= 0. {
        return 0.;
    }
    let flicker = 0.18 * (b / BREAK).powi(2) * (b * 31.).sin().max(0.) * f32::from(b < BREAK);
    let blast = if b >= BREAK { 3. * (-(b - BREAK) * 4.5).exp() } else { 0. };
    flicker + blast
}

#[allow(clippy::too_many_arguments)]
fn animate(
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    sky: Res<MoonSky>,
    eyes: Query<&Guardian>,
    pilots: Query<&PlanePos, With<Player>>,
    mut parts: Query<(&Piece, &mut Transform, &mut Visibility)>,
    mut ground: Query<&mut Visibility, (Or<(With<TerrainChunk>, With<CaveChunk>)>, Without<Piece>)>,
    veil: Res<FlashVeil>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut shake: Option<ResMut<ScreenShake>>,
    mut sound: MessageWriter<SoundCue>,
    mut last: Local<f32>,
) {
    let active = level.biome == Biome::Moon;
    if active {
        for mut vis in &mut ground {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
    }
    let t = clock.t;
    let d = clock.distance;
    let boss = eyes.iter().next().filter(|_| active);
    let pilot = pilots.iter().next().map_or(Vec2::new(-8., 0.), |p| p.curr);
    let b = if active { sky.burst } else { 0. };
    // The break: a long rumble while the cracks spread, then the blast.
    if b > 0. {
        if let Some(shake) = shake.as_mut() {
            if b < BREAK {
                shake.trigger(0.25, MAX_SHAKE_AMPLITUDE * (0.2 + 0.6 * b / BREAK));
            } else if *last < BREAK {
                shake.trigger(3.2, MAX_SHAKE_AMPLITUDE);
            }
        }
        if b >= BREAK && *last < BREAK {
            sound.write(SoundCue::HeavyImpact);
            sound.write(SoundCue::Explosion);
        } else if b < BREAK && (b * 2.6).floor() != (*last * 2.6).floor() {
            sound.write(SoundCue::Explosion);
        }
    }
    *last = b;
    let k = flash(b);
    let tone = LinearRgba::rgb(k, k * 0.93, k * 0.82);
    if mats.get(&veil.0).is_some_and(|m| m.base_color.to_linear() != tone)
        && let Some(mut m) = mats.get_mut(&veil.0)
    {
        m.base_color = tone.into();
    }
    let arrive = sky.arrive;
    let whole = b < BREAK;
    let since = (b - BREAK).max(0.);
    let wobble = if b > 0. && whole { Vec2::from_angle(t * 53.) * 0.08 * b / BREAK } else { Vec2::ZERO };
    for (piece, mut tr, mut vis) in &mut parts {
        let pose = (|| -> Option<Transform> {
            if !active {
                return None;
            }
            Some(match *piece {
                Piece::Wreck(i) => {
                    // The Orrery's remains tumble past in the first minute.
                    let k = i as f32;
                    let depth = 26. + (i % 4) as f32 * 7.;
                    let x = 26. + k * 8. - t * (2.4 - depth * 0.03);
                    if t > 75. || x < -40. {
                        return None;
                    }
                    let y = 6.5 * (k * 2.7 + 0.4).sin() + 0.3 * (t * 0.4 + k).sin();
                    Transform::from_xyz(x, y, -depth)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, t * 0.21 + k, t * 0.13 * (k - 3.5).signum(), t * 0.3 + k))
                        .with_scale(Vec3::splat(0.9 + 0.5 * (k * 1.7).sin().abs()))
                }
                Piece::Rock(i) => {
                    let k = i as f32;
                    let show = ((t - 90.) / 20.).clamp(0., 1.) * (1. - arrive * 0.6);
                    if show <= 0. {
                        return None;
                    }
                    let depth = 16. + (i % 5) as f32 * 6.;
                    let x = (k * 19.3 - d * (0.85 - depth * 0.012)).rem_euclid(110.) - 55.;
                    let y = 9.5 * (k * 2.13).sin() + 0.5 * (t * 0.25 + k).sin();
                    Transform::from_xyz(x, y, -depth)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, t * 0.33 + k, t * 0.21, k))
                        .with_scale(Vec3::splat(show * (0.6 + 0.8 * (k * 1.3).sin().abs())))
                }
                Piece::Chunk(i) => {
                    if b < BREAK {
                        return None;
                    }
                    // Each chunk starts inside the disc and flies out along its
                    // bearing; some come straight at the camera.
                    let a = seed(i, 1.) * TAU;
                    let dir = Vec2::from_angle(a);
                    let start = CENTRE + dir * RADIUS * (0.25 + 0.7 * seed(i, 2.).sqrt());
                    let speed = 5. + 13. * seed(i, 3.);
                    let lift = 2. + 14. * seed(i, 4.).powi(2);
                    let s = since * (1. - 0.04 * since);
                    let at = (start + dir * speed * s).extend(-4. + lift * s);
                    Transform::from_translation(at)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, s * (1. + 2. * seed(i, 5.)), s * 1.3, a))
                        .with_scale(Vec3::splat(1.2 + 2.4 * seed(i, 6.)))
                }
                Piece::Shock => {
                    if !(BREAK..BREAK + 2.6).contains(&b) {
                        return None;
                    }
                    let r = RADIUS * (1. + since * 2.4);
                    Transform::from_translation(CENTRE.extend(0.6)).with_scale(Vec3::new(r, r, 1.))
                }
                Piece::Flash => {
                    if flash(b) <= 0.001 {
                        return None;
                    }
                    Transform::from_xyz(0., 0., 7.).with_scale(Vec3::new(60., 40., 1.))
                }
                boss_part => {
                    let g = boss?;
                    if !whole || arrive < 0.98 && !matches!(boss_part, Piece::Rim | Piece::Petal(_)) {
                        return None;
                    }
                    let shift = (1. - arrive) * 22.;
                    let at = |bearing: f32, out: f32| limb(bearing, out) + Vec2::X * shift + wobble;
                    match boss_part {
                        Piece::Battery(k) | Piece::Barrel(k) => {
                            let up = if g.phase == 0 && battery(g) == k { rise(g.cycle) } else { 0. };
                            if up < 0.02 {
                                return None;
                            }
                            let bearing = BATTERIES[k];
                            let base = at(bearing, -0.5 + 1.4 * up);
                            if let Piece::Barrel(_) = boss_part {
                                let aim = (pilot - base).to_angle() + PI;
                                Transform::from_translation((base + Vec2::from_angle(bearing) * 0.4).extend(0.4))
                                    .with_rotation(Quat::from_rotation_z(aim))
                            } else {
                                Transform::from_translation(base.extend(0.))
                                    .with_rotation(Quat::from_rotation_z(bearing - PI / 2.))
                            }
                        }
                        Piece::Petal(i) => {
                            let open = iris(g);
                            let a = TAU * i as f32 / PETALS as f32 + 0.6 * open + t * 0.05;
                            let centre = at(IRIS, 0.);
                            Transform::from_translation((centre + Vec2::from_angle(a + PI / 2.) * 1.5 * open).extend(0.2))
                                .with_rotation(Quat::from_rotation_z(a))
                                .with_scale(Vec3::splat(1. - 0.25 * open))
                        }
                        Piece::Rim => {
                            let glow = 1. + 0.04 * (t * 7.).sin() * f32::from(g.phase > 0);
                            Transform::from_translation(at(IRIS, 0.).extend(0.))
                                .with_rotation(Quat::from_rotation_z(-t * 0.2))
                                .with_scale(Vec3::splat(glow))
                        }
                        Piece::Core => {
                            let open = iris(g);
                            let swell = 1. + b / BREAK * 1.6 + 0.08 * (t * 11.).sin();
                            if open < 0.05 && b == 0. {
                                return None;
                            }
                            Transform::from_translation(at(IRIS, -0.3).extend(-0.4))
                                .with_scale(Vec3::splat((0.4 + 0.6 * open.max(b / BREAK)) * swell))
                        }
                        Piece::Rail(k) => {
                            if g.phase == 0 {
                                return None;
                            }
                            let bearing = POLES[k];
                            Transform::from_translation(at(bearing, 0.2).extend(0.))
                                .with_rotation(Quat::from_rotation_z(bearing - PI / 2.))
                        }
                        _ => unreachable!(),
                    }
                }
            })
        })();
        if let Some(pose) = pose {
            *tr = pose;
            *vis = Visibility::Inherited;
        } else if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }
}

pub(in crate::veyra) fn build(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        animate
            .run_if(resource_exists::<LevelData>)
            .run_if(resource_exists::<LevelClock>)
            .run_if(resource_exists::<MoonSky>),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flash_peaks_at_the_break_and_fades() {
        assert_eq!(flash(0.), 0.);
        assert!(flash(BREAK - 0.1) < 0.2);
        assert!(flash(BREAK) > 2.5);
        assert!(flash(BREAK + 1.) < 0.05);
    }

    #[test]
    fn every_chunk_leaves_the_screen_before_the_level_ends() {
        use crate::veyra::moon::FINALE;
        for i in 0..CHUNKS {
            let a = seed(i, 1.) * TAU;
            let dir = Vec2::from_angle(a);
            let start = CENTRE + dir * RADIUS * (0.25 + 0.7 * seed(i, 2.).sqrt());
            let speed = 5. + 13. * seed(i, 3.);
            let s = (FINALE + 4. - BREAK) * (1. - 0.04 * (FINALE + 4. - BREAK));
            let lift = 2. + 14. * seed(i, 4.).powi(2);
            let gone = start + dir * speed * s;
            assert!(!crate::core::geom::in_playfield(gone, 2.) || -4. + lift * s > 20., "chunk {i} lingers");
        }
    }
}

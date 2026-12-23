//! Volcanic fauna, parallax basalt, and the Worldsmith's articulated forge.
use super::*;
use crate::{
    core::PlanePos,
    level::{biome::Biome, data::LevelData, timeline::LevelClock},
    veyra::{
        Guardian,
        caldera::{FLOOR, N, ROOF, column, passage},
    },
};

pub(in crate::veyra) const NAMES: [&str; 7] = [
    "cinder_imp",
    "glass_kite",
    "magma_ram",
    "slag_wheel",
    "basalt_organ",
    "sun_mine",
    "rift_wasp",
];
const COAL: Pigment = [0.039, 0.013, 0.064];
const STEEL: Pigment = [0.22, 0.13, 0.26];
const FLARE: Pigment = [3.6, 0.39, 0.022];
const MELT: Pigment = [3.9, 1.73, 0.23];
const ICE: Pigment = [0.08, 2.2, 2.4];

pub(super) fn creature(name: &str) -> (Form, Form) {
    let (mut b, mut f) = (Form::default(), Form::default());
    match name {
        "cinder_imp" => {
            b.oval([0.; 3], [1.12, 0.88, 0.72], COAL);
            for s in [-1., 1.] {
                f.pod(
                    Vec3::new(0.55, s * 0.68, 0.),
                    Vec3::new(0.34, 1.21, 0.2),
                    -s * 0.92,
                    FLARE,
                    6,
                );
                f.bead(Vec3::new(1.47, s * 1.35, 0.), 0.22, MELT);
            }
        }
        "glass_kite" => {
            b.oval([0.; 3], [1.6, 0.38, 0.53], JADE);
            for s in [-1., 1.] {
                for j in 0..3 {
                    let k = j as f32;
                    f.pod(
                        Vec3::new(k * 0.54 - 0.44, s * 0.73, 0.),
                        Vec3::new(0.35, 1.46 - k * 0.31, 0.27),
                        -s * 0.61,
                        [ICE, BLUE, PEARL][j],
                        4,
                    );
                }
            }
        }
        "magma_ram" => {
            b.oval([0.; 3], [1.35, 0.91, 0.77], STEEL);
            for s in [-1., 1.] {
                f.arc(1.12, 0.25, 0., if s < 0. { PI } else { 0. }, PI, COAL);
                f.pod(
                    Vec3::new(-1., s * 0.75, 0.),
                    Vec3::new(0.31, 1., 0.36),
                    s * 1.13,
                    MELT,
                    6,
                );
                for i in 0..4 {
                    b.bead(Vec3::new(i as f32 * 0.32, s * 0.42, 0.6), 0.14, FLARE);
                }
            }
        }
        "slag_wheel" | "sun_mine" => {
            let saw = name == "slag_wheel";
            b.oval([0.; 3], [0.83, 0.83, 0.84], if saw { STEEL } else { FLARE });
            f.arc(1., 0.12, 0., 0., TAU, if saw { FLARE } else { BLUE });
            for i in 0..9 {
                let a = TAU * i as f32 / 9.;
                let d = Vec2::from_angle(a).extend(0.);
                f.pod(
                    d * 1.14,
                    Vec3::new(0.21, 0.53, 0.2),
                    a + if saw { 0.74 } else { PI / 2. },
                    if saw { PEARL } else { INK },
                    6,
                );
                if !saw {
                    f.bead(d * 1.57, 0.145, MELT);
                }
            }
        }
        "basalt_organ" => {
            b.oval([0., -0.55, 0.], [1.65, 0.57, 0.91], COAL);
            for i in -2..=2 {
                let x = i as f32 * 0.55;
                let h = 1.48 - 0.58 * x.abs();
                b.pod(Vec3::new(x, 0., 0.), Vec3::new(0.37, h, 0.34), 0., STEEL, 6);
                f.oval([x, h * 0.84, 0.], [0.25, 0.18, 0.34], FLARE);
            }
        }
        "rift_wasp" => {
            for i in 0..5 {
                let k = i as f32;
                b.oval(
                    [k * 0.48 - 0.66, -0.13 * k, 0.],
                    [0.68 - 0.07 * k, 0.66 - 0.09 * k, 0.42],
                    if i % 2 == 0 { INK } else { MELT },
                );
            }
            for s in [-1., 1.] {
                f.pod(
                    Vec3::new(0.48, s * 0.86, 0.),
                    Vec3::new(0.24, 1.23, 0.2),
                    -s * 0.9,
                    PEARL,
                    8,
                );
                b.pod(
                    Vec3::new(-1.04, s * 0.39, 0.),
                    Vec3::new(0.11, 0.75, 0.2),
                    s * 1.4,
                    GOLD,
                    6,
                );
            }
        }
        _ => unreachable!(),
    }
    b.oval([-0.44, 0., 0.79], [0.58, 0.42, 0.23], INK);
    b.oval(
        [-0.55, 0., 1.],
        [0.31, 0.29, 0.12],
        if name == "glass_kite" { MELT } else { ICE },
    );
    (b, f)
}

#[derive(Component, Copy, Clone)]
enum Piece {
    Pillar(usize),
    Spark(usize),
    Press(usize, bool),
    Jet(usize),
    Mark(usize),
    Heart,
    Crown(usize),
    Jaw(f32),
}

impl Piece {
    /// What this piece is drawn as in the modern style. The fire is the same
    /// in both.
    fn costume(&self) -> Option<Costume> {
        Some(Costume(Some(match *self {
            Self::Jet(_) => return None,
            Self::Pillar(i) => [Prop::PillarA, Prop::PillarB][i % 2],
            Self::Spark(_) => Prop::Ember,
            Self::Press(..) => Prop::ForgePress,
            Self::Mark(_) => Prop::VentMark,
            Self::Heart => Prop::SmithHeart,
            Self::Crown(_) => Prop::SmithHammer,
            Self::Jaw(_) => Prop::SmithJaw,
        })))
    }
}

use bevy::{asset::embedded_asset, render::render_resource::AsBindGroup, shader::ShaderRef};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct Eruption {
    #[uniform(0)]
    time: f32,
}
impl Material for Eruption {
    fn fragment_shader() -> ShaderRef {
        "embedded://space_shooter/veyra/forms/eruption.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}
#[derive(Resource)]
struct Fountain(Handle<Eruption>);

fn setup(
    mut fire: ResMut<Assets<Eruption>>,
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mat = mats.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let mut add = |part: Piece, mesh: &Handle<Mesh>| {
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
    let mut rock = Form::default();
    for j in -2..=2 {
        let k = j as f32;
        let h = 4.8 - 1.42 * k.abs() + 0.75 * (k * 3.7).sin();
        rock.pod(
            Vec3::new(k * 1.04, 0., 0.),
            Vec3::new(0.81, h, 1.3),
            -k * 0.13,
            COAL,
            6,
        );
        rock.pod(
            Vec3::new(k * 1.04 - 0.24, 0., 0.76),
            Vec3::new(0.045, h * 0.78, 0.1),
            -k * 0.13,
            CORAL,
            6,
        );
    }
    let rock = meshes.add(rock.mesh());
    for i in 0..24 {
        add(Piece::Pillar(i), &rock);
    }
    let mut sparks = Form::default();
    for j in 0..8 {
        let k = j as f32;
        sparks.pod(
            Vec3::new((k * 13.).sin() * 1.8, k * 0.65, 0.),
            Vec3::new(0.034, 0.095, 0.04),
            -0.46,
            if j % 3 == 0 { MELT } else { CORAL },
            6,
        );
    }
    let sparks = meshes.add(sparks.mesh());
    for i in 0..42 {
        add(Piece::Spark(i), &sparks);
    }
    let mut mark = Form::default();
    for s in [-1., 1.] {
        mark.pod(
            Vec3::new(s * 0.98, 0., 0.),
            Vec3::new(0.06, 0.71, 0.05),
            PI / 2.,
            ICE,
            6,
        );
        mark.bead(Vec3::new(s * 0.28, 0., 0.), 0.12, PEARL);
    }
    let mark = meshes.add(mark.mesh());
    let mut press = Form::default();
    for j in -2..=2 {
        let x = j as f32 * 0.76;
        press.pod(
            Vec3::new(x, -7.2, 0.),
            Vec3::new(0.61, 7.16, 0.6),
            0.,
            STEEL,
            8,
        );
        press.pod(
            Vec3::new(x, -6.8, 0.53),
            Vec3::new(0.08, 6.12, 0.09),
            0.,
            FLARE,
            6,
        );
    }
    press.oval([0., -0.78, 0.], [2.05, 0.8, 0.74], COAL);
    press.oval([0., -0.17, 0.38], [2., 0.17, 0.35], MELT);
    for j in -3..=3 {
        press.bead(Vec3::new(j as f32 * 0.49, -0.69, 0.72), 0.13, GOLD);
    }
    let press = meshes.add(press.mesh());
    for i in 0..N {
        add(Piece::Mark(i), &mark);

        for upper in [true, false] {
            add(Piece::Press(i, upper), &press);
        }
    }
    let mut heart = Form::default();
    heart.oval([0.; 3], [1.45, 1.45, 0.7], FLARE);
    heart.arc(1.16, 0.14, 0.57, 0., TAU, MELT);
    for i in 0..6 {
        let a = i as f32 * TAU / 6.;
        heart.pod(
            (Vec2::from_angle(a) * 0.45).extend(0.75),
            Vec3::new(0.52, 0.18, 0.14),
            a,
            [3.8, 3.2, 1.7],
            6,
        );
    }
    add(Piece::Heart, &meshes.add(heart.mesh()));
    let mut tooth = Form::default();
    tooth.pod(Vec3::Y * 2.85, Vec3::new(0.86, 1.7, 0.8), 0., COAL, 6);
    tooth.pod(
        Vec3::new(0., 2.8, 0.64),
        Vec3::new(0.54, 1.27, 0.3),
        0.,
        STEEL,
        6,
    );
    tooth.pod(
        Vec3::new(0., 2.81, 0.91),
        Vec3::new(0.12, 0.94, 0.1),
        0.,
        FLARE,
        6,
    );
    tooth.bead(Vec3::new(0., 2., 1.), 0.22, MELT);
    let tooth = meshes.add(tooth.mesh());
    for i in 0..16 {
        add(Piece::Crown(i), &tooth);
    }
    let mut jaw = Form::default();
    jaw.oval([0., 0.91, 0.], [1.94, 1., 0.7], STEEL);
    jaw.oval([0., 0.12, 0.63], [1.82, 0.12, 0.16], MELT);
    for i in -2..=2 {
        jaw.pod(
            Vec3::new(i as f32 * 0.63, 0.63, 0.68),
            Vec3::new(0.21, 0.6, 0.21),
            0.,
            COAL,
            6,
        );
    }
    let jaw = meshes.add(jaw.mesh());
    for sign in [-1., 1.] {
        add(Piece::Jaw(sign), &jaw);
    }
    let jet = meshes.add(Rectangle::new(4., 1.));
    let heat = fire.add(Eruption { time: 0. });
    for i in 0..N {
        c.spawn((
            Piece::Jet(i),
            Mesh3d(jet.clone()),
            MeshMaterial3d(heat.clone()),
            Transform::default(),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
        ));
    }
    c.insert_resource(Fountain(heat));
}

fn animate(
    fountain: Res<Fountain>,
    mut fire: ResMut<Assets<Eruption>>,
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    eyes: Query<(&Guardian, &PlanePos)>,
    mut parts: Query<(&Piece, &mut Transform, &mut Visibility)>,
) {
    let active = level.biome == Biome::Caldera;
    let boss = eyes.iter().next();
    let t = clock.t;
    if active && let Some(mut mat) = fire.get_mut(&fountain.0) {
        mat.time = t;
    }
    let gaps: [_; N] = std::array::from_fn(|i| passage(i, t, boss.map(|(g, _)| g)));
    for (piece, mut tr, mut vis) in &mut parts {
        let pose = (|| -> Option<Transform> {
            if !active {
                return None;
            }
            Some(match *piece {
                Piece::Pillar(i) => {
                    let k = i as f32;
                    let near = i < 10;
                    let width = if near { 64. } else { 140. };
                    let rate = if near { 0.72 } else { 0.33 };
                    let x = (k * 11.74 - clock.distance * rate).rem_euclid(width) - width / 2.;
                    let scale = if near { 0.38 } else { 1.28 };
                    Transform::from_xyz(x, -7.95, if near { -5. } else { -28. - (i % 4) as f32 })
                        .with_scale(Vec3::new(
                            scale,
                            scale * (1.12 + 0.69 * (k * 2.7).sin()),
                            scale,
                        ))
                }
                Piece::Spark(i) => {
                    let k = i as f32;
                    let y = (k * 5.13 + t * (2.5 + 1.3 * (k * 0.49).sin())).rem_euclid(33.) - 13.;
                    let x = (k * 19.31 - clock.distance * 0.51 - 0.8 * y + 0.63 * (k + t).sin())
                        .rem_euclid(68.)
                        - 34.;
                    Transform::from_xyz(x, y, -4. - k % 18.)
                        .with_scale(Vec3::splat(0.62 + 0.34 * (k + 3. * t).sin()))
                }
                Piece::Mark(i) => {
                    let y = gaps[i].warning?;
                    Transform::from_xyz(column(i), y, 0.12).with_scale(Vec3::new(
                        1.,
                        1. + 0.46 * (t * 18.).sin(),
                        1.,
                    ))
                }
                Piece::Jet(i) => {
                    if boss.is_some() {
                        return None;
                    }
                    let h = gaps[i].bottom - FLOOR;
                    if h <= 0. && gaps[i].warning.is_none() {
                        return None;
                    }
                    let height = h.max(0.38 + 0.21 * (t * 19.).sin());
                    Transform::from_xyz(column(i), FLOOR + height * 0.59, 0.)
                        .with_scale(Vec3::new(1., height * 1.18, 1.))
                }
                Piece::Press(i, upper) => {
                    let gap = gaps[i];
                    let y = if upper { gap.top } else { gap.bottom };
                    if boss.is_none() || y >= ROOF || y <= FLOOR {
                        return None;
                    }
                    Transform::from_xyz(column(i), y, -0.61)
                        .with_rotation(Quat::from_rotation_z(if upper { PI } else { 0. }))
                }
                other => {
                    let (g, p) = boss?;
                    let burst = g.dying;
                    let mut at = p.curr;
                    let mut angle = 0.;
                    let mut scale = (1. - burst / 4.).max(0.001);
                    match other {
                        Piece::Heart => {
                            angle = t * 0.76;
                            scale *= if g.open { 1. } else { 0.33 };
                        }
                        Piece::Crown(i) => {
                            angle = i as f32 * TAU / 16. + t * 0.31 + burst;
                            let d = Vec2::from_angle(angle + PI / 2.);
                            at += d
                                * (burst * 4.
                                    + if i % 2 == 0 {
                                        0.57 + 0.38 * (t * 3.).sin()
                                    } else {
                                        0.
                                    });
                        }
                        Piece::Jaw(s) => {
                            at.y += s * (if g.open { 1.66 } else { 0. } + burst * 3.);
                            if s < 0. {
                                angle = PI;
                            }
                        }
                        _ => unreachable!(),
                    }
                    Transform::from_translation(at.extend(if matches!(other, Piece::Crown(_)) {
                        -2.
                    } else {
                        0.
                    }))
                    .with_rotation(Quat::from_rotation_z(angle))
                    .with_scale(Vec3::splat(scale))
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
    embedded_asset!(app, "eruption.wesl");
    app.add_plugins(MaterialPlugin::<Eruption>::default())
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            animate
                .run_if(resource_exists::<LevelData>)
                .run_if(resource_exists::<LevelClock>),
        );
}

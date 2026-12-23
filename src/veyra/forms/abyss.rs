//! Life in the twilight zone. All coral, shell chambers and animals share
//! baked geometry. The wake is drawn directly from the boss's collision data.
use super::*;
use crate::{
    core::PlanePos,
    level::{biome::Biome, data::LevelData, terrain::TerrainProfile, timeline::LevelClock},
    veyra::{Guardian, abyss::RADIUS},
};

pub(in crate::veyra) const NAMES: [&str; 8] = [
    "prism_ray",
    "drift_bell",
    "glass_krill",
    "lantern_maw",
    "vent_crab",
    "saw_star",
    "pearl_cyst",
    "ribbon_squid",
];
const MINT: Pigment = [0.06, 1.8, 1.24];
const PINK: Pigment = [2.5, 0.045, 0.36];
const SUN: Pigment = [2.3, 1.21, 0.14];
const VIOLET: Pigment = [0.4, 0.14, 0.85];

pub(super) fn creature(name: &str) -> (Form, Form) {
    let (mut body, mut fins) = (Form::default(), Form::default());
    match name {
        "prism_ray" => {
            body.oval([0., 0., 0.], [1.22, 0.54, 0.47], BLUE);
            for side in [-1., 1.] {
                for j in 0..6 {
                    let k = j as f32 / 5.;
                    fins.pod(
                        Vec3::new(k * k, side * (0.39 + k * 1.14), 0.),
                        Vec3::new(1.02 - 0.8 * k, 0.23, 0.2),
                        side * 0.42,
                        if j == 5 { MINT } else { VIOLET },
                        10,
                    );
                }
                body.bead(Vec3::new(-0.74, side * 0.26, 0.33), 0.18, SUN);
            }
            body.oval([1.62, 0., 0.], [1.14, 0.08, 0.08], MINT);
        }
        "drift_bell" => {
            body.oval([0., 0.25, 0.], [1., 0.88, 0.56], MAUVE);
            body.oval([0., -0.12, 0.], [1.14, 0.18, 0.6], PINK);
            body.bead(Vec3::new(0., 0.38, 0.53), 0.29, SUN);
            for j in -2..=2 {
                let x = j as f32 * 0.37;
                let len = 0.93 - 0.52 * x.abs();
                fins.pod(
                    Vec3::new(x, -len, 0.),
                    Vec3::new(0.083, len, 0.12),
                    -x * 0.19,
                    PEARL,
                    8,
                );
                fins.bead(Vec3::new(x * 0.86, -2. * len, 0.), 0.12, MINT);
            }
        }
        "glass_krill" => {
            for i in 0..6 {
                let x = i as f32 * 0.41;
                body.oval(
                    [x - 0.9, 0.24 * x * (x - 1.6), 0.],
                    [0.48 - 0.11 * x, 0.69 - 0.21 * x, 0.37],
                    if i % 2 == 0 { MINT } else { JADE },
                );
                fins.pod(
                    Vec3::new(x - 0.66, -0.56 + 0.2 * x, 0.),
                    Vec3::new(0.08, 0.56, 0.07),
                    0.69,
                    GOLD,
                    6,
                );
            }
            body.bead(Vec3::new(-0.97, 0.17, 0.36), 0.32, INK);
        }
        "lantern_maw" => {
            body.oval([0.09, 0., 0.], [1.09, 0.93, 0.77], VIOLET);
            body.oval([-0.63, -0.12, 0.32], [0.79, 0.7, 0.52], INK);
            for s in [-1., 1.] {
                for j in 0..5 {
                    let x = j as f32 * 0.21;
                    body.oval(
                        [-1.26 + x, s * (0.39 + 0.09 * x) - 0.07, 0.71],
                        [0.073, 0.24, 0.11],
                        PEARL,
                    );
                }
                fins.pod(
                    Vec3::new(1.05, s * 0.37, 0.),
                    Vec3::new(0.55, 0.23, 0.2),
                    s * 0.6,
                    CORAL,
                    8,
                );
            }
            body.arc(1.27, 0.055, 0., 1.09, 1.58, JADE);
            fins.bead(Vec3::new(-1.16, 0.57, 0.52), 0.26, SUN);
            body.bead(Vec3::new(0., 0.38, 0.83), 0.25, PINK);
        }
        "vent_crab" => {
            body.oval([0., -0.12, 0.], [1.12, 0.68, 0.69], CORAL);
            for s in [-1., 1.] {
                for k in 0..3 {
                    let x = k as f32 * 0.36;
                    fins.pod(
                        Vec3::new((0.42 + x) * s, -0.64, 0.),
                        Vec3::new(0.1, 0.56, 0.13),
                        s * 0.48,
                        GOLD,
                        8,
                    );
                }
                body.bead(Vec3::new(0.38 * s, 0.36, 0.52), 0.21, INK);
                body.bead(Vec3::new(0.38 * s, 0.43, 0.72), 0.11, MINT);
                fins.oval([1.13 * s, 0.43, 0.], [0.4, 0.48, 0.34], CORAL);
                for dx in [-0.21, 0.21] {
                    fins.oval([1.13 * s + dx, 0.86, 0.], [0.13, 0.38, 0.14], SUN);
                }
            }
        }
        "saw_star" => {
            body.oval([0.; 3], [0.57, 0.57, 0.58], INK);
            body.bead(Vec3::Z * 0.55, 0.34, SUN);
            for i in 0..5 {
                for j in 0..6 {
                    let u = j as f32 / 5.;
                    let a = TAU * i as f32 / 5. + u * 0.72;
                    fins.pod(
                        (Vec2::from_angle(a) * (0.43 + u * 0.96)).extend(0.),
                        Vec3::new(0.26, 0.35 - 0.24 * u, 0.18),
                        a,
                        if j == 5 { MINT } else { PINK },
                        8,
                    );
                }
            }
        }
        "pearl_cyst" => {
            body.oval([0.; 3], [0.88, 0.88, 0.57], INK);
            body.arc(0.86, 0.095, 0.29, 0., TAU, MINT);
            for i in 0..7 {
                let a = TAU * i as f32 / 7.;
                fins.pod(
                    (Vec2::from_angle(a) * 0.97).extend(0.),
                    Vec3::new(0.51, 0.26, 0.28),
                    a,
                    VIOLET,
                    10,
                );
                body.bead((Vec2::from_angle(a) * 0.51).extend(0.58), 0.22, PINK);
            }
            body.bead(Vec3::Z * 0.6, 0.3, SUN);
        }
        "ribbon_squid" => {
            body.oval([-0.51, 0., 0.], [1.17, 0.58, 0.46], PEARL);
            for s in [-1., 1.] {
                fins.pod(
                    Vec3::new(-0.62, 0.53 * s, 0.),
                    Vec3::new(0.78, 0.29, 0.14),
                    s * 0.56,
                    VIOLET,
                    10,
                );
                body.bead(Vec3::new(-0.14, 0.23 * s, 0.42), 0.2, INK);
                for i in 0..10 {
                    let x = i as f32 * 0.2;
                    fins.oval(
                        [0.31 + x, s * (0.32 + 0.23 * (x * 4.).sin()), 0.],
                        [0.19, 0.115, 0.11],
                        if i == 9 { SUN } else { PINK },
                    );
                }
            }
        }
        _ => unreachable!(),
    }
    (body, fins)
}

#[derive(Component)]
enum Piece {
    Garden(usize),
    Spire(usize),
    Bubble(usize),
    Shoal(usize),
    Shell,
    Pearl,
    Hood(f32),
    Tendril(f32),
    Mark(usize, usize),
    Echo(usize),
}

impl Piece {
    /// What this piece is drawn as in the modern style.
    fn costume(&self) -> Costume {
        Costume(Some(match *self {
            Self::Garden(i) => [Prop::GardenA, Prop::GardenB, Prop::GardenC][i % 3],
            Self::Spire(i) => [Prop::DrownedA, Prop::DrownedB, Prop::DrownedC][i % 3],
            Self::Bubble(_) => Prop::Bubbles,
            Self::Shoal(_) => Prop::Shoal,
            Self::Shell => Prop::Archive,
            Self::Pearl => Prop::ArchivistPearl,
            Self::Hood(_) => Prop::ArchivistLid,
            Self::Tendril(_) => Prop::ArchivistReader,
            Self::Mark(..) => Prop::TrailMark,
            Self::Echo(_) => Prop::TrailEcho,
        }))
    }
}

fn coral(variant: usize) -> Form {
    let mut f = Form::default();
    let tone = [JADE, MAUVE, BLUE][variant];
    f.oval([0., 0., 0.], [3.3, 1.48, 2.22], INK);
    for j in -3..=3 {
        let s = j as f32;
        let h = 1.4 + 1.1 * (s * 1.5 + variant as f32).cos();
        let x = s * 0.76;
        if variant == 1 {
            // Fan coral branches twice above a common root.
            let tip = Vec3::new(x, 4.1 - s * s * 0.26, 0.);
            let angle = -tip.x.atan2(tip.y);
            f.pod(
                tip * 0.5,
                Vec3::new(0.13, tip.length() * 0.55, 0.15),
                angle,
                tone,
                8,
            );
            for k in [-0.48, 0., 0.48] {
                let dir = Quat::from_rotation_z(angle + k) * Vec3::Y;
                f.pod(
                    tip + dir * 0.44,
                    Vec3::new(0.08, 0.55, 0.11),
                    angle + k,
                    tone,
                    8,
                );
                f.bead(tip + dir * 0.95, 0.12, CORAL);
            }
            continue;
        }
        if variant == 2 {
            // Stacked shelves with luminous rims.
            let y = h * 1.52;
            f.oval([x, y * 0.45, 0.], [0.35, y * 0.58, 0.43], INK);
            for k in [0.56, 0.8, 1.] {
                let r = 1.35 - k * 0.58;
                f.oval([x, y * k, 0.], [r, 0.23, r], tone);
                f.oval([x, y * k + 0.07, 0.], [r + 0.04, 0.065, r + 0.04], VIOLET);
            }
            continue;
        }
        f.oval([x, h * 0.49, 0.], [0.62, h, 0.85], tone);
        for i in -1..=1 {
            let k = i as f32;
            let y = h * 1.35 + 0.43;
            f.pod(
                Vec3::new(x + k * 0.31, y, 0.48),
                Vec3::new(0.15, 0.85, 0.18),
                -k * 0.44,
                tone,
                8,
            );
            f.bead(
                Vec3::new(x + k * 0.65, y + 0.71, 0.5),
                0.145,
                [MINT, CORAL, VIOLET][variant],
            );
        }
    }
    f
}

fn setup(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut mat = |rgb: [f32; 3]| {
        materials.add(StandardMaterial {
            unlit: true,
            fog_enabled: false,
            base_color: Color::linear_rgb(rgb[0], rgb[1], rgb[2]),
            ..default()
        })
    };
    let bright = mat([1.; 3]);
    let reef = mat([0.26, 0.4, 0.54]);
    let shadow = mat([0.035, 0.15, 0.23]);
    let mut add = |part: Piece, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>| {
        c.spawn((
            part.costume(),
            part,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
        ));
    };
    for i in 0..3 {
        let m = meshes.add(coral(i).mesh());
        for j in 0..4 {
            add(Piece::Garden(i + j * 3), &m, &reef);
            add(Piece::Spire(i + j * 3), &m, &shadow);
        }
    }
    let mut bubbles = Form::default();
    for j in 0..9 {
        let k = j as f32;
        let p = Vec3::new((k * 9.7).sin() * 0.72, k * 0.48, 0.);
        let radius = 0.062 + 0.055 * (k * 3.4).sin().abs();
        bubbles.bead(p, radius, JADE);
        bubbles.bead(p + Vec3::new(-0.034, 0.036, 0.06), radius * 0.36, PEARL);
    }
    let m = meshes.add(bubbles.mesh());
    for i in 0..32 {
        add(Piece::Bubble(i), &m, &reef);
    }
    let mut fish = Form::default();
    for j in 0..23 {
        let n = j as f32;
        let p = Vec3::new((n * 3.9).cos() * 6., (n * 8.4).sin() * 1.65, n % 3.);
        fish.pod(p, Vec3::new(0.52, 0.17, 0.15), 0., JADE, 8);
        fish.pod(p + Vec3::X * 0.56, Vec3::new(0.12, 0.22, 0.12), 0., JADE, 6);
    }
    let m = meshes.add(fish.mesh());
    for i in 0..3 {
        add(Piece::Shoal(i), &m, &shadow);
    }
    // A logarithmic spiral of glazed shell chambers with a luminous suture.
    let mut shell = Form::default();
    shell.oval([0.; 3], [3.58, 3.54, 0.8], INK);
    for i in 0..58 {
        let a = i as f32 * 0.244;
        let r = 0.38 * (a * 0.153).exp();
        let axis = Vec2::from_angle(a);
        shell.pod(
            (axis * r).extend(1. - r * 0.15),
            Vec3::new(r * 0.53, r * 0.19, r * 0.26),
            a,
            if i % 3 == 0 { JADE } else { VIOLET },
            12,
        );
        shell.bead(
            (axis * r * 1.32).extend(1. + r * 0.08),
            0.068 + r * 0.027,
            if i % 4 == 0 { SUN } else { MINT },
        );
    }
    add(Piece::Shell, &meshes.add(shell.mesh()), &bright);
    let mut pearl = Form::default();
    pearl.oval([0.; 3], [1.36, 1.36, 0.8], SUN);
    pearl.arc(1.46, 0.085, 0., 0., TAU, PEARL);
    pearl.bead(Vec3::new(-0.31, 0.38, 0.78), 0.35, [3., 3., 2.]);
    add(Piece::Pearl, &meshes.add(pearl.mesh()), &bright);
    let mut hood = Form::default();
    hood.oval([0., 0.59, 0.], [1.59, 0.91, 0.32], BLUE);
    for i in -4..=4 {
        let x = i as f32 * 0.32;
        hood.oval([x, 0.41, 0.33], [0.085, 0.68 - x.abs() * 0.27, 0.08], MINT);
    }
    let m = meshes.add(hood.mesh());
    for s in [-1., 1.] {
        add(Piece::Hood(s), &m, &bright);
    }
    let mut limb = Form::default();
    for i in 0..18 {
        let u = i as f32 / 17.;
        let p = Vec3::new(-4.9 * u, 0.53 * (u * 7.).sin(), 0.);
        limb.pod(p, Vec3::new(0.41, 0.42 - 0.28 * u, 0.25), 0., JADE, 10);
        limb.bead(
            p + Vec3::Z * 0.26,
            0.15 - 0.07 * u,
            if i % 2 == 0 { PINK } else { PEARL },
        );
    }
    let m = meshes.add(limb.mesh());
    for i in -3..=3 {
        add(Piece::Tendril(i as f32), &m, &bright);
    }
    let mut dot = Form::default();
    dot.bead(Vec3::ZERO, 0.105, MINT);
    let dots = meshes.add(dot.mesh());
    let mut ghost = Form::default();
    ghost.arc(RADIUS, 0.1, 0., 0., TAU, PINK);
    for s in [-1., 1.] {
        ghost.pod(
            Vec3::new(-0.08, s * 0.23, 0.),
            Vec3::new(0.63, 0.115, 0.13),
            -s * 0.44,
            SUN,
            8,
        );
    }
    let g = meshes.add(ghost.mesh());
    for j in 0..2 {
        add(Piece::Echo(j), &g, &bright);
        for i in 0..super::super::abyss::SAMPLES {
            add(Piece::Mark(j, i), &dots, &bright);
        }
    }
}

fn animate(
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    terrain: Res<TerrainProfile>,
    eyes: Query<(&Guardian, &PlanePos)>,
    mut parts: Query<(&Piece, &mut Transform, &mut Visibility)>,
) {
    let deep = level.biome == Biome::Abyss;
    let d = terrain.dive;
    let t = clock.t;
    let eye = eyes.iter().next();
    for (part, mut tr, mut vis) in &mut parts {
        let pose = (|| -> Option<Transform> {
            if let Piece::Bubble(i) = *part {
                if !deep && d < 0.24 {
                    return None;
                }
                let n = i as f32;
                let x = (n * 12.77 - t * 2.35).rem_euclid(44.) - 22. + 0.34 * (t * 1.6 + n).sin();
                let y = (n * 17.53 + t * (2.25 + n % 3.) + d * 17.).rem_euclid(30.) - 16.;
                return Some(
                    Transform::from_xyz(x, y, -1. - n % 11.).with_scale(Vec3::splat(if deep {
                        0.72
                    } else {
                        1.46
                    })),
                );
            }
            if !deep {
                return None;
            }
            match *part {
                Piece::Garden(i) => {
                    let n = i as f32;
                    let x = (n * 5. - clock.distance * 0.78).rem_euclid(60.) - 30.;
                    Some(
                        Transform::from_xyz(x, -7.65, -5. - n % 3.).with_scale(Vec3::new(
                            1.1,
                            0.44 + 0.36 * (n * 7.).sin().abs(),
                            1.,
                        )),
                    )
                }
                Piece::Spire(i) => {
                    let n = i as f32;
                    let x = (n * 11. - clock.distance * 0.31).rem_euclid(132.) - 66.;
                    Some(
                        Transform::from_xyz(x, -8., -32. - n % 5.).with_scale(Vec3::new(
                            2.,
                            1.78 + 1.18 * (n * 2.71).sin(),
                            2.,
                        )),
                    )
                }
                Piece::Shoal(i) => {
                    let n = i as f32;
                    Some(Transform::from_xyz(
                        (n * 31. - t * (3. + n)).rem_euclid(90.) - 45.,
                        4. + n * 3. + 1.6 * (t * 0.63 + n).sin(),
                        -21. - n * 6.,
                    ))
                }
                _ => {
                    let (g, p) = eye?;
                    let scale = (1. - g.dying * 0.3).max(0.001);
                    let (offset, angle) = match *part {
                        Piece::Mark(j, i) => {
                            if g.dying > 0. || j > g.phase {
                                return None;
                            }
                            let mut point = *g.memory.trail.get(i)?;
                            if j == 1 {
                                point.y = -point.y;
                            }
                            let size = if g.memory.warning {
                                1.6 + 0.52 * (t * 24.).sin()
                            } else if g.open {
                                0.6
                            } else {
                                1.
                            };
                            return Some(
                                Transform::from_translation(point.extend(-0.25))
                                    .with_scale(Vec3::splat(size)),
                            );
                        }
                        Piece::Echo(i) => {
                            if g.dying > 0. {
                                return None;
                            }
                            let point = g.memory.ghosts[i]?;
                            return Some(Transform::from_translation(point.extend(0.32)));
                        }
                        Piece::Shell => (
                            Vec3::new(1.45, 0., -2.),
                            t * if g.open { -0.72 } else { 0.32 },
                        ),
                        Piece::Tendril(k) => (
                            Vec3::new(0.55, k * 0.45, -0.69),
                            -k * 0.31 + 0.22 * (t * 2.5 + k).sin(),
                        ),
                        Piece::Hood(s) => (
                            Vec3::new(0., s * if g.open { 1.94 } else { 0. }, 1.06),
                            if s > 0. { 0. } else { PI },
                        ),
                        Piece::Pearl if g.open => (Vec3::ZERO, 0.),
                        _ => return None,
                    };
                    Some(
                        Transform::from_translation(p.curr.extend(0.) + offset * scale)
                            .with_rotation(Quat::from_rotation_z(angle))
                            .with_scale(Vec3::splat(scale)),
                    )
                }
            }
        })();
        if let Some(next) = pose {
            *tr = next;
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
            .run_if(resource_exists::<TerrainProfile>),
    );
}

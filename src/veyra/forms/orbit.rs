//! The planet's last defenders, the climb through cloud and aurora, and
//! the Orrery's rings of mirror nodes.
use super::*;
use crate::{
    core::PlanePos,
    level::{biome::Biome, data::LevelData, timeline::LevelClock},
    render::terrain_mesh::{CaveChunk, TerrainChunk},
    veyra::{
        Guardian,
        orbit::{NODES, RINGS, bearing, grip, ring_angle, sightline},
    },
};

pub(in crate::veyra) const NAMES: [&str; 7] = [
    "ion_skimmer",
    "cirrus_ray",
    "aurora_veil",
    "picket_sat",
    "mirror_drone",
    "debris_hulk",
    "lancer",
];
const VOID: Pigment = [0.012, 0.014, 0.045];
const HULL: Pigment = [0.3, 0.34, 0.45];
const PANEL: Pigment = [0.03, 0.08, 0.3];
const ION: Pigment = [0.12, 1.5, 2.7];
const AURA: Pigment = [0.16, 2.5, 0.85];
const VIOLET: Pigment = [1.3, 0.22, 2.5];
const SOLAR: Pigment = [2.7, 2.2, 1.35];
const EMBER: Pigment = [2.5, 0.48, 0.08];

pub(super) fn creature(name: &str) -> (Form, Form) {
    let (mut b, mut f) = (Form::default(), Form::default());
    let along = PI / 2.;
    match name {
        "ion_skimmer" => {
            b.pod(Vec3::ZERO, Vec3::new(0.27, 1.25, 0.22), along, HULL, 8);
            b.pod(Vec3::new(0.15, 0., 0.18), Vec3::new(0.05, 0.9, 0.05), along, ION, 6);
            for s in [-1., 1.] {
                f.pod(Vec3::new(0.42, s * 0.55, 0.), Vec3::new(0.11, 0.78, 0.06), -s * 0.72, ION, 6);
            }
            f.bead(Vec3::new(1.25, 0., 0.), 0.21, SOLAR);
        }
        "cirrus_ray" => {
            b.oval([0.; 3], [1.25, 0.3, 0.48], VOID);
            b.pod(Vec3::new(1.55, 0., 0.), Vec3::new(0.05, 0.95, 0.05), along, VIOLET, 6);
            for s in [-1., 1.] {
                f.pod(Vec3::new(0.25, s * 0.82, 0.), Vec3::new(0.5, 1.05, 0.1), -s * 0.38, PANEL, 8);
                f.pod(Vec3::new(0.05, s * 0.95, 0.1), Vec3::new(0.06, 0.95, 0.05), -s * 0.38, AURA, 6);
            }
        }
        "aurora_veil" => {
            b.oval([0., 0.45, 0.], [0.86, 0.72, 0.86], VIOLET);
            b.arc(0.88, 0.09, 0., 0., TAU, ION);
            for i in -3..=3 {
                let x = i as f32 * 0.25;
                let long = 1.05 - 0.12 * (i as f32).abs();
                f.pod(
                    Vec3::new(x, -0.45 - long * 0.6, 0.),
                    Vec3::new(0.07, long, 0.05),
                    x * 0.25,
                    if i % 2 == 0 { AURA } else { ION },
                    6,
                );
            }
        }
        "picket_sat" => {
            b.oval([0.; 3], [0.62, 0.62, 0.62], HULL);
            b.oval([-0.55, 0., 0.], [0.16, 0.5, 0.5], SOLAR);
            for s in [-1., 1.] {
                f.pod(Vec3::new(0., s * 1.25, 0.), Vec3::new(0.44, 0.75, 0.05), 0., PANEL, 4);
                f.pod(Vec3::new(0., s * 1.25, 0.06), Vec3::new(0.03, 0.72, 0.03), 0., ION, 4);
                f.pod(Vec3::new(0., s * 0.6, 0.), Vec3::new(0.05, 0.2, 0.05), 0., HULL, 4);
            }
        }
        "mirror_drone" => {
            b.oval([0.; 3], [0.92, 0.92, 0.24], SOLAR);
            b.arc(0.95, 0.1, 0.1, 0., TAU, VOID);
            for i in 0..6 {
                let a = TAU * i as f32 / 6.;
                let d = Vec2::from_angle(a).extend(0.);
                f.pod(d * 1.25, Vec3::new(0.16, 0.42, 0.1), a + PI / 2., if i % 2 == 0 { ION } else { HULL }, 6);
            }
        }
        "debris_hulk" => {
            b.oval([0.; 3], [0.55, 0.5, 0.5], VOID);
            for i in 0..6 {
                let k = i as f32;
                let a = k * 1.9;
                let d = Vec2::from_angle(a) * (0.55 + 0.12 * (k * 2.3).sin());
                f.pod(
                    d.extend(0.),
                    Vec3::new(0.34, 0.62 + 0.18 * (k * 1.7).cos(), 0.36),
                    a + 0.6,
                    if i % 2 == 0 { HULL } else { VOID },
                    4,
                );
                f.bead((d * 1.35).extend(0.2), 0.13, EMBER);
            }
        }
        "lancer" => {
            b.pod(Vec3::ZERO, Vec3::new(0.32, 1.45, 0.3), along, VOID, 8);
            b.pod(Vec3::new(-1.7, 0., 0.), Vec3::new(0.06, 0.85, 0.06), along, ION, 6);
            b.bead(Vec3::new(1.45, 0., 0.), 0.3, SOLAR);
            for s in [-1., 1.] {
                f.pod(Vec3::new(0.65, s * 0.5, 0.), Vec3::new(0.09, 0.62, 0.05), -s * 0.95, HULL, 4);
                f.pod(Vec3::new(-0.55, s * 0.32, 0.), Vec3::new(0.06, 0.36, 0.04), -s * 1.2, VIOLET, 4);
            }
        }
        _ => unreachable!(),
    }
    // A sensor lens on the leading side.
    b.oval([-0.5, 0., 0.55], [0.22, 0.22, 0.12], INK);
    b.bead(Vec3::new(-0.55, 0., 0.66), 0.11, if name == "aurora_veil" { AURA } else { ION });
    (b, f)
}

#[derive(Component, Copy, Clone)]
enum Piece {
    Wisp(usize),
    Streak(usize),
    Debris(usize),
    Core,
    Petal(usize),
    Band(usize),
    Node(usize, usize),
    Sight,
}

impl Piece {
    /// What this piece is drawn as in the modern style. Its clouds are part
    /// of the sky.
    fn costume(&self) -> Costume {
        Costume(Some(match *self {
            Self::Wisp(_) => return Costume(None),
            Self::Streak(_) => Prop::Streak,
            Self::Debris(i) => [Prop::ScrapA, Prop::ScrapB, Prop::ScrapC][i % 3],
            Self::Core => Prop::OrreryCore,
            Self::Petal(_) => Prop::OrreryShutter,
            Self::Band(k) => [Prop::TrackA, Prop::TrackB, Prop::TrackC][k],
            Self::Node(..) => Prop::OrreryCarriage,
            Self::Sight => Prop::Sight,
        }))
    }
}

fn setup(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let mat = mats.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let mut add = |part: Piece, mesh: &Handle<Mesh>| {
        c.spawn((
            part.costume(),
            part,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::default(),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
        ));
    };
    // Cloud tops: soft stacks of pale lobes, lit gold from below the sun.
    let mut wisp = Form::default();
    for j in 0..7 {
        let k = j as f32;
        wisp.oval(
            [k * 1.3 - 4., 0.4 * (k * 1.7).sin(), 0.],
            [1.4 + 0.5 * (k * 0.9).cos(), 0.62 + 0.25 * (k * 2.1).sin(), 0.8],
            if j % 3 == 0 { [0.95, 0.72, 0.62] } else { [0.62, 0.66, 0.92] },
        );
    }
    let wisp = meshes.add(wisp.mesh());
    for i in 0..18 {
        add(Piece::Wisp(i), &wisp);
    }
    let mut streak = Form::default();
    streak.pod(Vec3::ZERO, Vec3::new(0.022, 2.2, 0.022), -0.21, [1.1, 1.4, 1.9], 4);
    let streak = meshes.add(streak.mesh());
    for i in 0..26 {
        add(Piece::Streak(i), &streak);
    }
    let mut debris = Form::default();
    for j in 0..4 {
        let k = j as f32;
        debris.pod(
            (Vec2::from_angle(k * 2.4) * 0.5).extend(0.),
            Vec3::new(0.3, 0.8 - k * 0.1, 0.25),
            k * 1.1,
            if j % 2 == 0 { [0.09, 0.1, 0.14] } else { VOID },
            4,
        );
    }
    debris.bead(Vec3::new(0.3, 0.2, 0.3), 0.08, ION);
    let debris = meshes.add(debris.mesh());
    for i in 0..16 {
        add(Piece::Debris(i), &debris);
    }
    let mut core = Form::default();
    core.oval([0.; 3], [1.25, 1.25, 0.6], VOID);
    core.oval([0., 0., 0.42], [0.82, 0.82, 0.3], SOLAR);
    core.oval([0., 0., 0.62], [0.36, 0.36, 0.2], [3.5, 3.4, 3.1]);
    core.arc(1.3, 0.11, 0.3, 0., TAU, ION);
    add(Piece::Core, &meshes.add(core.mesh()));
    let mut petal = Form::default();
    petal.pod(Vec3::new(0., 0.9, 0.7), Vec3::new(0.48, 0.72, 0.18), 0., HULL, 6);
    petal.pod(Vec3::new(0., 1.05, 0.86), Vec3::new(0.05, 0.5, 0.04), 0., VIOLET, 4);
    let petal = meshes.add(petal.mesh());
    for i in 0..6 {
        add(Piece::Petal(i), &petal);
    }
    let mut node = Form::default();
    node.oval([0.; 3], [0.42, 0.42, 0.2], HULL);
    node.oval([0., 0., 0.18], [0.3, 0.3, 0.08], SOLAR);
    node.pod(Vec3::new(0., 0., 0.26), Vec3::new(0.05, 0.36, 0.03), 0., ION, 4);
    let node = meshes.add(node.mesh());
    for (k, r) in RINGS.into_iter().enumerate() {
        let mut band = Form::default();
        band.arc(r, 0.075, -0.3, 0., TAU, if k == 1 { VIOLET } else { ION });
        add(Piece::Band(k), &meshes.add(band.mesh()));
        for n in 0..NODES[k] {
            add(Piece::Node(k, n), &node);
        }
    }
    let mut sight = Form::default();
    sight.pod(Vec3::new(20., 0., 0.), Vec3::new(0.035, 20., 0.035), -PI / 2., [0.3, 3.2, 3.], 4);
    for j in 0..12 {
        sight.bead(Vec3::new(1.6 + j as f32 * 2.4, 0., 0.), 0.1, PEARL);
    }
    add(Piece::Sight, &meshes.add(sight.mesh()));
}

fn animate(
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    eyes: Query<(&Guardian, &PlanePos)>,
    mut parts: Query<(&Piece, &mut Transform, &mut Visibility)>,
    mut ground: Query<&mut Visibility, (Or<(With<TerrainChunk>, With<CaveChunk>)>, Without<Piece>)>,
) {
    let active = level.biome == Biome::Orbit;
    if active {
        for mut vis in &mut ground {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
    }
    let boss = eyes.iter().next();
    let t = clock.t;
    let d = clock.distance;
    // How far into the climb: 0 in the upper air, 1 in orbit.
    let thin = |a: f32, b: f32| (1. - (t - a) / (b - a)).clamp(0., 1.);
    for (piece, mut tr, mut vis) in &mut parts {
        let pose = (|| -> Option<Transform> {
            if !active {
                return None;
            }
            Some(match *piece {
                Piece::Wisp(i) => {
                    // The cloud deck falls away below the climbing ship.
                    let k = i as f32;
                    let fade = thin(20., 75.);
                    if fade <= 0. {
                        return None;
                    }
                    let depth = 10. + (i % 6) as f32 * 7.;
                    let x = (k * 23.7 - d * (0.9 - depth * 0.009)).rem_euclid(96.) - 48.;
                    let y = -9.5 - t * 0.09 * (1. + depth * 0.02) - (k * 3.1).sin().abs() * 2.;
                    Transform::from_xyz(x, y, -depth)
                        .with_scale(Vec3::new(1.4, 0.7, 1.) * (0.7 + 0.25 * (k * 1.9).sin()) * fade.sqrt())
                }
                Piece::Streak(i) => {
                    let k = i as f32;
                    let fade = thin(90., 140.);
                    if fade <= 0. {
                        return None;
                    }
                    let speed = 26. + 9. * (k * 0.7).sin();
                    let y = 14. - (k * 7.3 + t * speed).rem_euclid(30.);
                    let x = (k * 13.1 - d * 1.3 + 0.21 * (y - 14.)).rem_euclid(44.) - 22.;
                    Transform::from_xyz(x, y, -3. - (i % 9) as f32 * 1.6)
                        .with_rotation(Quat::from_rotation_z(0.))
                        .with_scale(Vec3::splat(fade * (0.6 + 0.4 * (k * 2.9).cos().abs())))
                }
                Piece::Debris(i) => {
                    let k = i as f32;
                    let rise = ((t - 140.) / 25.).clamp(0., 1.);
                    if rise <= 0. {
                        return None;
                    }
                    let depth = 22. + (i % 5) as f32 * 7.;
                    let x = (k * 17.3 - d * (0.8 - depth * 0.012)).rem_euclid(110.) - 55.;
                    let y = 9. * (k * 2.37).sin() + 0.4 * (t * 0.3 + k).sin();
                    Transform::from_xyz(x, y, -depth)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, t * 0.4 + k, t * 0.27 * (k - 7.).signum(), k))
                        .with_scale(Vec3::splat(rise * (0.8 + 0.9 * (k * 1.3).sin().abs())))
                }
                boss_part => {
                    let (g, p) = boss?;
                    let burst = g.dying;
                    let fall = (1. - burst / 4.).max(0.001);
                    let core = p.curr;
                    let phase = g.phase;
                    let b = bearing(&g.rig, g.cycle, phase);
                    let w = grip(g.cycle, phase) * fall;
                    let ring = |k: usize| ring_angle(k, t, b, w) + burst * (k as f32 + 1.) * 0.8;
                    let swept = (burst == 0.).then(|| g.rig.sweep_at(t)).flatten();
                    match boss_part {
                        Piece::Core => Transform::from_translation(core.extend(0.))
                            .with_rotation(Quat::from_rotation_z(t * 0.6))
                            .with_scale(Vec3::splat(fall * (1. + 0.06 * (t * 9.).sin()))),
                        Piece::Petal(i) => {
                            let a = i as f32 * TAU / 6. + t * 0.2;
                            let open = if g.open { 0.85 } else { 0. } + burst * 2.5;
                            Transform::from_translation((core + Vec2::from_angle(a + PI / 2.) * open).extend(0.))
                                .with_rotation(Quat::from_rotation_z(a))
                                .with_scale(Vec3::splat(fall))
                        }
                        Piece::Band(k) | Piece::Node(k, _) => {
                            let (centre, scale, a) = match swept {
                                Some((c, r, turn)) if k == 2 => (c, r / RINGS[2], turn),
                                _ => (core, 1. + burst * (k as f32 + 1.) * 0.4, ring(k)),
                            };
                            match boss_part {
                                Piece::Band(_) => Transform::from_translation(centre.extend(-0.2))
                                    .with_rotation(Quat::from_rotation_z(a))
                                    .with_scale(Vec3::new(scale, scale, 1.)),
                                Piece::Node(_, n) => {
                                    let a = a + TAU * n as f32 / NODES[k] as f32;
                                    Transform::from_translation(
                                        (centre + Vec2::from_angle(a) * RINGS[k] * scale).extend(0.1),
                                    )
                                    .with_rotation(Quat::from_rotation_z(a))
                                    .with_scale(Vec3::splat(fall))
                                }
                                _ => unreachable!(),
                            }
                        }
                        Piece::Sight => {
                            let aim = sightline(g, g.cycle).filter(|_| burst == 0.)?;
                            Transform::from_translation(core.extend(0.2))
                                .with_rotation(Quat::from_rotation_z(aim))
                                .with_scale(Vec3::new(1., 1. + 0.8 * (t * 30.).sin().abs(), 1.))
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
            .run_if(resource_exists::<LevelClock>),
    );
}

use super::*;
use crate::{
    core::PlanePos,
    level::{
        terrain::TerrainProfile,
        timeline::{LevelClock, render_distance},
    },
    veyra::{Guardian, maze},
};

pub(in crate::veyra) const NAMES: [&str; 5] =
    ["key_mite", "fold_ray", "borer", "lace_worm", "facet"];
const MINT: Pigment = [0.13, 1.3, 0.82];
const LIME: Pigment = [0.77, 1.5, 0.19];
const HOT: Pigment = [2.6, 0.064, 0.38];
const SLATE: Pigment = [0.04, 0.075, 0.13];
const DEEP: Pigment = [0.004, 0.011, 0.032];

pub(super) fn creature(name: &str) -> (Form, Form) {
    let (mut shell, mut fins) = (Form::default(), Form::default());
    let accent = match name {
        "key_mite" => LIME,
        "borer" => GOLD,
        "lace_worm" => MINT,
        "facet" => HOT,
        _ => PEARL,
    };
    for side in [-1., 1.] {
        match name {
            "key_mite" => {
                fins.pod(
                    Vec3::new(-0.25, side * 0.49, 0.),
                    Vec3::new(0.82, 0.2, 0.19),
                    side * 0.53,
                    LIME,
                    8,
                );
                fins.bead(Vec3::new(0.43, side * 0.85, 0.), 0.17, PEARL);
            }
            "fold_ray" => {
                for k in 0..5 {
                    let a = k as f32;
                    fins.pod(
                        Vec3::new(a * 0.28 - 0.25, side * 0.64, -0.1),
                        Vec3::new(0.22, 1.09 - a * 0.15, 0.14),
                        -side * 0.73,
                        if k == 0 {
                            PEARL
                        } else if k == 4 {
                            HOT
                        } else {
                            JADE
                        },
                        8,
                    );
                }
            }
            "borer" => {
                for k in 0..4 {
                    let a = k as f32;
                    shell.oval(
                        [a * 0.4 - 0.5, 0., 0.],
                        [0.32, 0.47 + a * 0.14, 0.4],
                        if k % 2 == 0 { GOLD } else { MAUVE },
                    );
                    fins.pod(
                        Vec3::new(a * 0.44 - 0.42, side * (0.48 + a * 0.13), 0.),
                        Vec3::new(0.32, 0.13, 0.13),
                        0.7 * side,
                        PEARL,
                        8,
                    );
                }
            }
            "lace_worm" => {
                for k in 0..6 {
                    let a = k as f32;
                    fins.bead(
                        Vec3::new(0.24 * a, side * (0.28 + 0.29 * a.sin()), 0.),
                        0.24 - a * 0.02,
                        if k % 2 == 0 { MINT } else { JADE },
                    );
                }
            }
            _ => {
                for k in 0..3 {
                    let a = k as f32 * TAU / 6. + side * PI * 0.5;
                    fins.pod(
                        (Vec2::from_angle(a) * 0.82).extend(0.),
                        Vec3::new(0.52, 0.24, 0.21),
                        a + 0.55,
                        if k == 0 { HOT } else { PEARL },
                        6,
                    );
                }
            }
        }
    }
    shell.oval([-0.25, 0., 0.27], [0.76, 0.56, 0.42], INK);
    shell.oval([-0.44, 0., 0.58], [0.44, 0.39, 0.23], accent);
    shell.oval([-0.57, 0., 0.8], [0.14, 0.32, 0.08], DEEP);
    (shell, fins)
}

// Front-facing inlaid strips, with a different pigment along each edge.
fn panel(f: &mut Form, x: f32, y: f32, z: f32, w: f32, h: f32, low: Pigment, high: Pigment) {
    let i = f.positions.len() as u32;
    for (dx, dy, c) in [(-w, -h, low), (w, -h, low), (w, h, high), (-w, h, high)] {
        f.positions.push([x + dx, y + dy, z]);
        f.normals.push([0., 0., 1.]);
        f.colors.push([c[0], c[1], c[2], 1.]);
    }
    f.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
}
fn rib(divider: bool) -> Form {
    let mut f = Form::default();
    let edge = if divider { GOLD } else { MINT };
    let h = if divider { 1. } else { 18. };
    panel(&mut f, 0., -h * 0.5, 0., 0.51, h * 0.5, DEEP, DEEP);
    for j in 0..if divider { 1 } else { 9 } {
        let y = -(j as f32 * 2. + 0.5);
        let b = if divider { 0.47 } else { 0.96 };
        let m = if divider { y } else { y - 0.5 };
        panel(&mut f, 0., m, 0.02, 0.45, b, DEEP, SLATE);
        panel(&mut f, 0., m, 0.04, 0.34, b * 0.88, SLATE, INK);
        panel(&mut f, 0., m, 0.06, 0.22, b * 0.82, DEEP, DEEP);
        f.oval(
            [0., m, 0.09],
            [0.14, b * 0.68, 0.15],
            if divider { MAUVE } else { SLATE },
        );
        f.bead(
            Vec3::new(0., m + b * 0.32, 0.23),
            0.067,
            if divider { GOLD } else { JADE },
        );
    }
    panel(&mut f, 0., -0.13, 0.12, 0.5, 0.13, SLATE, edge);
    panel(&mut f, 0., -0.054, 0.16, 0.43, 0.042, edge, edge);
    f
}
fn dial(boss: bool) -> Form {
    let mut f = Form::default();
    let a = if boss { MINT } else { [0.018, 0.13, 0.15] };
    let b = if boss { GOLD } else { [0.05, 0.067, 0.13] };
    for k in 0..12 {
        let t = k as f32 * TAU / 12.;
        f.arc(2.84, 0.055, 0., t, 0.43, a);
        f.arc(2.21, 0.13, 0., t + 0.12, 0.32, b);
        f.pod(
            (Vec2::from_angle(t) * 3.16).extend(0.),
            Vec3::new(0.83, 0.29, 0.18),
            t + 0.48,
            SLATE,
            8,
        );
        f.bead((Vec2::from_angle(t) * 3.16).extend(0.2), 0.084, b);
        for j in 0..4 {
            let u = t + j as f32 * 0.13;
            f.pod(
                (Vec2::from_angle(u) * 1.76).extend(0.),
                Vec3::new(0.26, 0.053, 0.1),
                u,
                a,
                6,
            );
        }
    }
    f
}
#[derive(Component, Clone, Copy)]
enum Part {
    Rail(i32, bool),
    Divider(i32, bool),
    Vault(i32),
    Dial(i32),
    Crown,
    Core,
    Jaw(f32),
}

impl Part {
    /// What this piece is drawn as in the modern style.
    fn costume(self) -> Costume {
        Costume(Some(match self {
            Self::Rail(..) => Prop::Rail,
            Self::Divider(..) => Prop::Divider,
            Self::Vault(_) => Prop::Vault,
            Self::Dial(_) => Prop::Fan,
            Self::Crown => Prop::Compass,
            Self::Core => Prop::Cartographer,
            Self::Jaw(_) => Prop::CartographerJaw,
        }))
    }
}

fn setup(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mat = materials.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let mut bake = |form: Form| meshes.add(form.mesh());
    let rail = bake(rib(false));
    let divider = bake(rib(true));
    let mut vault = Form::default();
    panel(
        &mut vault,
        0.,
        0.,
        0.,
        6.05,
        17.,
        DEEP,
        [0.024, 0.015, 0.061],
    );
    for s in [-1., 1.] {
        for j in 0..6 {
            let x = s * (5.8 - j as f32 * 0.21);
            panel(&mut vault, x, 0., 0.1, 0.08, 17., DEEP, SLATE);
        }
        for j in 0..4 {
            let y = s * (4.8 + j as f32 * 0.45);
            panel(&mut vault, 0., y, 0.2, 6., 0.07, SLATE, DEEP);
            for k in 0..8 {
                vault.bead(
                    Vec3::new(-5.3 + k as f32 * 1.5, y, 0.31),
                    0.058,
                    [0.034, 0.18, 0.18],
                );
            }
        }
    }
    let wall = bake(vault);
    let wheel = bake(dial(false));
    let mut spawn = |mesh: &Handle<Mesh>, part: Part| {
        c.spawn((
            part.costume(),
            part,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Visibility::Hidden,
            Transform::default(),
            bevy::light::NotShadowCaster,
        ));
    };
    for i in -19..=19 {
        for up in [false, true] {
            spawn(&rail, Part::Rail(i, up));
            spawn(&divider, Part::Divider(i, up));
        }
    }
    for i in -3..=3 {
        spawn(&wall, Part::Vault(i));
        spawn(&wheel, Part::Dial(i));
    }
    spawn(&bake(dial(true)), Part::Crown);
    let mut core = Form::default();
    core.oval([0., 0., 0.], [1.55, 1.55, 0.58], INK);
    core.arc(1.32, 0.06, 0.39, 0., TAU, HOT);
    for i in 0..6 {
        let t = i as f32 * TAU / 6.;
        core.pod(
            (Vec2::from_angle(t) * 0.72).extend(0.6),
            Vec3::new(0.57, 0.22, 0.2),
            t,
            HOT,
            10,
        );
    }
    core.bead(Vec3::Z, 0.51, PEARL);
    spawn(&bake(core), Part::Core);
    let mut jaw = Form::default();
    for j in 0..7 {
        let x = (j as f32 - 3.) * 0.45;
        jaw.oval([x, 0.73, 0.], [0.28, 1. - x.abs() * 0.32, 0.34], SLATE);
        jaw.oval([x, 0.54, 0.29], [0.16, 0.59, 0.12], JADE);
        jaw.bead(Vec3::new(x, 0.1, 0.36), 0.093, LIME);
    }
    let jaw = bake(jaw);
    for s in [-1., 1.] {
        spawn(&jaw, Part::Jaw(s));
    }
}

fn animate(
    terrain: Res<TerrainProfile>,
    clock: Res<LevelClock>,
    fixed: Res<Time<Fixed>>,
    eyes: Query<(&Guardian, &PlanePos)>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility)>,
) {
    let distance = render_distance(Some(&clock), &fixed);
    // The last ribs and the rear wall slide past as the exit opens.
    let exit = terrain.maze_exit.unwrap_or(f32::INFINITY) - distance;
    for (part, mut tr, mut vis) in &mut parts {
        let pose = terrain.maze_origin.and_then(|origin| {
            let d = distance - origin;
            match *part {
                Part::Rail(i, up) | Part::Divider(i, up) => {
                    let x = d.floor() + i as f32 + 0.5;
                    if x < maze::ENTRANCE || x - d > exit {
                        return None;
                    }
                    let path = maze::passage(x);
                    let (lo, hi, scale) = if matches!(part, Part::Divider(..)) {
                        let (a, b) = path.island?;
                        (b, a, (b - a) * 0.5)
                    } else {
                        (path.floor, path.roof, 1.)
                    };
                    Some(
                        Transform::from_xyz(x - d, if up { hi } else { lo }, 0.)
                            .with_rotation(Quat::from_rotation_z(if up { PI } else { 0. }))
                            .with_scale(Vec3::new(1., scale, 1.)),
                    )
                }
                Part::Vault(i) | Part::Dial(i) => {
                    let x = ((d * 0.7 / 12.).floor() + i as f32) * 12.;
                    if x < 36. || x - d * 0.7 > exit {
                        return None;
                    }
                    if matches!(part, Part::Vault(_)) {
                        return Some(Transform::from_xyz(x - d * 0.7, 1., -9.));
                    }
                    // Vary the aperture and direction by shaft, keeping each
                    // one attached to the same point on the moving back wall.
                    let phase = (x * 0.21).cos();
                    Some(
                        Transform::from_xyz(x - d * 0.7, 1. + phase * 3.4, -8.)
                            .with_rotation(Quat::from_rotation_z(clock.t * phase * 0.29 + x))
                            .with_scale(Vec3::splat(1.04 + phase * 0.44)),
                    )
                }
                _ => {
                    let (g, p) = eyes.iter().next()?;
                    let scale = (1. - g.dying * 0.32).max(0.001);
                    let (z, y, angle) = match *part {
                        Part::Crown => (
                            -0.6,
                            0.,
                            clock.t * (0.6 + 0.3 * g.phase as f32) + g.dying * g.dying,
                        ),
                        Part::Jaw(s) => (
                            1.2,
                            s * if g.open { 1.62 } else { 0. },
                            if s < 0. { PI } else { 0. },
                        ),
                        _ => (0., 0., -clock.t),
                    };
                    Some(
                        Transform::from_translation(p.curr.extend(z) + Vec3::Y * y * scale)
                            .with_rotation(Quat::from_rotation_z(angle))
                            .with_scale(Vec3::splat(scale)),
                    )
                }
            }
        });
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
            .run_if(resource_exists::<TerrainProfile>)
            .run_if(resource_exists::<LevelClock>),
    );
}

//! Bake each articulated part as one indexed mesh, shared by every instance.
//! Colours are in linear light. The cool upper rim is baked into the shell
//! so even the distant districts need no shadow maps or individual lights.
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::{PI, TAU};
use crate::machines::{Costume, Prop};
pub(crate) mod frontier;
pub(super) mod labyrinth;
pub(super) mod ocean;
pub(super) mod abyss;
pub(super) mod caldera;
pub(super) mod orbit;
pub(super) mod moon;
type Pigment = [f32; 3];
const INK: Pigment = [0.009, 0.009, 0.035];
const BLUE: Pigment = [0.052, 0.075, 0.19];
const MAUVE: Pigment = [0.16, 0.063, 0.22];
const JADE: Pigment = [0.038, 0.36, 0.41];
const GOLD: Pigment = [1.15, 0.41, 0.09];
const PEARL: Pigment = [0.44, 0.81, 0.96];
const CORAL: Pigment = [1.7, 0.16, 0.08];

#[derive(Default)]
pub(super) struct Form {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}
impl Form {
    // Build a spindle with its long axis along local Y.
    fn pod(&mut self, center: Vec3, radii: Vec3, angle: f32, color: Pigment, n: u32) {
        let rot = Quat::from_rotation_z(angle);
        let offset = self.positions.len() as u32;
        let rows = n / 2;
        for j in 0..=rows {
            let (y, r) = (PI * (j as f32 / rows as f32 - 0.5)).sin_cos();
            for i in 0..n {
                let (x, z) = (TAU * i as f32 / n as f32).sin_cos();
                let v = Vec3::new(x * r, y, z * r);
                let normal = rot * (v / radii).normalize();
                self.positions.push((center + rot * (v * radii)).to_array());
                self.normals.push(normal.to_array());
                let lit = 0.46 + 0.54 * normal.dot(Vec3::new(-0.45, 0.7, 0.53)).max(0.);
                let rim = (1. - normal.z.abs()).powi(3) * normal.y.max(0.);
                self.colors.push([
                    color[0] * lit + 0.035 * rim,
                    color[1] * lit + 0.13 * rim,
                    color[2] * lit + 0.19 * rim,
                    1.,
                ]);
                if j > 0 {
                    let a = offset + (j - 1) * n + i;
                    let b = offset + (j - 1) * n + (i + 1) % n;
                    self.indices.extend([a, b, a + n, b, b + n, a + n]);
                }
            }
        }
    }
    fn oval(&mut self, p: [f32; 3], s: [f32; 3], color: Pigment) {
        self.pod(p.into(), s.into(), 0., color, 16);
    }
    fn bead(&mut self, p: Vec3, r: f32, c: Pigment) {
        self.pod(p, Vec3::splat(r), 0., c, 6);
    }
    fn arc(&mut self, r: f32, width: f32, z: f32, start: f32, len: f32, color: Pigment) {
        let n = (len * 13.).ceil() as usize;
        for i in 0..n {
            let a = start + len * (i as f32 + 0.5) / n as f32;
            self.pod(
                (Vec2::from_angle(a) * r).extend(z),
                Vec3::new(width, r * len / n as f32 * 0.76, width),
                a,
                color,
                8,
            );
        }
    }
    pub fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

pub(super) fn habitat(variant: usize, windows: bool) -> Form {
    let mut f = Form::default();
    let skin = [BLUE, MAUVE, BLUE][variant];
    if !windows {
        f.oval([0., 0., 0.], [2.65, 0.58, 1.55], INK);
        f.oval([0., 0.24, 0.], [2.48, 0.45, 1.5], JADE);
        f.oval([0., 0.37, 0.], [2.4, 0.5, 1.48], skin);
        for i in -3..=3 {
            let x = i as f32 * 0.68;
            let y = 0.65 + 0.45 * (x * 2.7 + variant as f32).cos();
            f.oval([x, y, 0.], [0.44, y + 0.1, 0.62], skin);
            f.oval([x, y * 2., 0.], [0.52, 0.19, 0.66], JADE);
            f.oval([x, y * 2. + 0.13, 0.], [0.48, 0.24, 0.59], skin);
            for j in -1..=1 {
                f.bead(
                    Vec3::new(x + j as f32 * 0.24, y * 2. + 0.39, 0.),
                    0.12,
                    if j == 0 { JADE } else { MAUVE },
                );
            }
        }
    } else {
        for i in 0..25 {
            let a = (i as f32 - 12.) * 0.114;
            f.pod(
                Vec3::new(2.57 * a.sin(), 0.05, 1.55 * a.cos()),
                Vec3::new(0.065, 0.132, 0.065),
                0.,
                GOLD,
                8,
            );
        }
        for i in -3..=3 {
            let x = i as f32 * 0.68;
            let y = 0.65 + 0.45 * (x * 2.7 + variant as f32).cos();
            for j in -1..=1 {
                f.oval(
                    [x + j as f32 * 0.18, y * 1.41, 0.58],
                    [0.058, 0.14, 0.055],
                    GOLD,
                );
            }
        }
        // Smaller portholes follow the curve of the hull.
        for j in -28_i32..=28 {
            let a = j as f32 * 0.044;
            for row in 0..3 {
                let y = -0.16 - row as f32 * 0.087;
                let r = (1. - (y / 0.58).powi(2)).sqrt();
                if j.abs() > 4 && (j + row) % 5 != 0 {
                    f.bead(
                        Vec3::new(2.65 * r * a.sin(), y, 1.56 * r * a.cos()),
                        0.023,
                        if j % 3 == 0 { JADE } else { GOLD },
                    );
                }
            }
        }
        // A silhouette at the central bay, including the six fingers.
        f.oval([0., 0., 1.55], [0.39, 0.26, 0.06], GOLD);
        f.oval([0., -0.07, 1.62], [0.1, 0.11, 0.03], INK);
        for j in 0..6 {
            let a = j as f32 * 0.46 - 1.15;
            f.pod(
                Vec3::new(-0.14 * a.sin(), 0.13 * a.cos() - 0.015, 1.63),
                Vec3::new(0.016, 0.095, 0.018),
                a,
                INK,
                6,
            );
        }
    }
    f
}
pub(super) fn bell() -> Form {
    let mut f = Form::default();
    f.oval([0., 0., 0.], [3.02, 2.4, 2.06], JADE);
    for i in -6..=6 {
        let a = i as f32 * 0.24;
        f.pod(
            Vec3::new(a.sin() * 2.68, 0.2, a.cos() * 1.85),
            Vec3::new(0.17, 1.16, 0.09),
            a * 0.42,
            PEARL,
            10,
        );
    }
    f
}
pub(super) fn root() -> Form {
    let mut f = Form::default();
    for i in 0..16 {
        let t = i as f32 / 16.;
        f.pod(
            Vec3::new(0.28 * (t * 6.2).sin(), -t * 3., 0.),
            Vec3::new(0.12 - 0.09 * t, 0.2, 0.09),
            0.54 * (t * 6.2).cos(),
            if i % 4 == 0 { JADE } else { BLUE },
            8,
        );
    }
    f
}
pub(super) fn basin() -> Form {
    let mut f = Form::default();
    f.oval([0., 0., 0.], [3.3, 0.25, 2.1], JADE);
    f.oval([0., 0.05, 0.], [3.15, 0.24, 2.], INK);
    for i in 0..16 {
        let a = TAU * i as f32 / 16.;
        f.pod(
            Vec3::new(3. * a.cos(), 0.26, 1.85 * a.sin()),
            Vec3::new(0.11, 0.52 + 0.23 * (a * 5.).sin(), 0.12),
            -0.55 * a.cos(),
            BLUE,
            8,
        );
    }
    f
}
pub(super) fn ring() -> Form {
    let mut f = Form::default();
    for (r, w, z, c) in [
        (1., 0.061, 0., BLUE),
        (1.05, 0.006, 0.035, JADE),
        (0.96, 0.008, 0.054, PEARL),
        (1.09, 0.003, 0., BLUE),
    ] {
        f.arc(r, w, z, 0., TAU, c);
    }
    for i in 0..288 {
        let a = i as f32 * TAU / 288.;
        let extent =
            0.025 + 0.05 * (a * 31.).sin().abs().powi(3) + if i % 17 == 0 { 0.077 } else { 0. };
        let p = Vec2::from_angle(a);
        f.pod(
            (p * (0.953 - extent * 0.58)).extend(0.),
            Vec3::new(extent, 0.016, 0.024),
            a,
            if i % 3 == 0 { MAUVE } else { BLUE },
            6,
        );
        for j in 0..4 {
            f.bead(
                (p * (0.982 + 0.013 * j as f32)).extend(0.061),
                0.003,
                if (i + j) % 3 == 0 { GOLD } else { JADE },
            );
        }
        if i % 5 == 0 {
            f.bead((p * (0.953 - extent * 1.52)).extend(0.01), 0.006, GOLD);
        }
    }
    f
}
pub(super) fn carriage() -> Form {
    let mut f = Form::default();
    f.oval([0., 0., 0.], [2.9, 0.28, 0.3], JADE);
    f.oval([0., 0., 0.], [2.45, 0.98, 0.91], BLUE);
    for i in -3..=3 {
        let x = i as f32 * 0.56;
        let z = 0.89 * (1. - (x / 2.5).powi(2)).sqrt();
        f.oval([x, 0.1, z], [0.23, 0.43, 0.13], GOLD);
        f.oval([x, -0.16, z + 0.12], [0.16, 0.22, 0.05], INK);
        f.oval([x, 0.08, z + 0.14], [0.103, 0.155, 0.08], INK);
        f.bead(Vec3::new(x - 0.044, 0.12, z + 0.22), 0.025, JADE);
    }
    f.oval([0., -0.64, 0.61], [1.84, 0.061, 0.12], JADE);
    f
}

pub(super) fn shell(layer: usize) -> Form {
    let mut f = Form::default();
    let r = 2.28 + layer as f32 * 0.91;
    let color = [JADE, MAUVE, BLUE][layer];
    for j in 0..12 {
        let a = j as f32 * PI / 6.;
        let axis = Vec2::from_angle(a);
        f.pod(
            (axis * r).extend(0.),
            Vec3::new(0.61, r * 0.36, 0.52),
            a,
            color,
            16,
        );
        f.pod(
            (axis * (r + 0.32)).extend(0.21),
            Vec3::new(0.77, 0.24, 0.18),
            a,
            INK,
            12,
        );
        f.bead((axis * (r + 0.75)).extend(0.44), 0.12, JADE);
        for k in -2..=2 {
            let d = Vec2::from_angle(a + k as f32 * 0.065);
            f.bead((d * r).extend(0.53), 0.058, GOLD);
        }
    }
    f.arc(
        r - 0.35,
        0.055,
        0.45,
        0.,
        TAU,
        if layer == 0 { CORAL } else { JADE },
    );
    f
}
pub(super) fn pupil() -> Form {
    let mut f = Form::default();
    f.oval([0., 0., 0.], [2.25, 2.16, 0.72], INK);
    f.oval([0., 0., 0.5], [1.72, 1.61, 0.54], CORAL);
    for i in 0..40 {
        let a = i as f32 * PI / 20.;
        f.pod(
            (Vec2::from_angle(a) * 1.12).extend(0.91),
            Vec3::new(0.44, 0.055, 0.08),
            a,
            GOLD,
            8,
        );
    }
    f.oval([0., 0., 0.93], [0.6, 1.34, 0.28], INK);
    f.oval([0., 0., 1.13], [0.2, 0.98, 0.18], PEARL);
    f.bead(Vec3::new(-0.46, 0.69, 1.3), 0.18, [3., 2., 1.]);
    f
}
pub(super) fn signal(half: bool) -> Form {
    let mut f = Form::default();
    if half {
        f.arc(1., 0.09, 0., 0., PI, PEARL);
    } else {
        f.oval([0.; 3], [0.09, 1., 0.09], [0.23, 2.2, 1.9]);
    }
    f
}

// A silhouette of living, suspended towers behind the gardens. A single
// tile spans 48 units and is repeated beyond both edges of the camera.
pub(super) fn skyline() -> Form {
    let mut f = Form::default();
    let dusk = [0.017, 0.017, 0.058];
    let haze = [0.047, 0.036, 0.115];
    let light = [0.34, 0.13, 0.063];
    for i in 0..53 {
        let n = i as f32;
        let x = n * 48. / 53. - 24.;
        let h = 2.2
            + 1.6 * (n * 22.2).sin().abs()
            + 6.8 * (n * 3.917 + 1.6 + 0.27 * (n * 6.13).sin()).cos().powi(16);
        let z = 1.6 * (n * 12.2).cos();
        let radius = 0.36 + 0.07 * h;
        let tint = if z > 0. { dusk } else { haze };
        f.pod(
            Vec3::new(x, 0., z),
            Vec3::new(radius, h, radius),
            0.,
            tint,
            12,
        );
        if h > 5. {
            f.oval([x, h * 0.78, z], [radius * 1.6, 0.59, radius * 1.6], tint);
            f.oval(
                [x, h * 0.79, z],
                [radius * 1.62, 0.05, radius * 1.62],
                [0.06, 0.22, 0.28],
            );
            f.oval([x, h - 0.6, z], [0.06, 2.1, 0.06], tint);
            f.bead(Vec3::new(x, h + 1.44, z), 0.075, light);
        }
        for j in 0..13 {
            let t = j as f32 / 15.;
            let a = n * 7. + t * 3.;
            let r = radius * (1. - t * t).sqrt();
            f.bead(
                Vec3::new(x + r * a.sin(), t * h, z + r * a.cos().abs()),
                0.054,
                if j % 4 == 0 { JADE } else { light },
            );
        }
    }
    f
}

pub(super) fn quay() -> Form {
    let mut f = Form::default();
    // Braided roots connect each pair of sockets along the playable bank.
    for j in 0..3 {
        for i in 0..32 {
            let x = i as f32 * 0.25 - 4.;
            let a = x * PI / 4. + j as f32 * TAU / 3.;
            let p = Vec3::new(x, 0.14 * a.sin(), 0.18 * a.cos());
            f.pod(
                p,
                Vec3::new(0.135, 0.26, 0.14),
                PI * 0.5 + 0.12 * a.cos(),
                INK,
                8,
            );
            f.bead(p + Vec3::new(0., 0.035, 0.15), 0.036, JADE);
        }
    }
    for k in -1..=1 {
        let x = k as f32 * 2.7;
        f.oval([x, 0., 0.], [0.35, 0.32, 0.36], BLUE);
        f.oval([x, 0.24, 0.], [0.21, 0.07, 0.26], JADE);
    }
    f
}

// Cut crystal, bone and spinning irises. Each body is authored at unit
// collider radius. The bright centre stays fixed while the outer shell moves.
const PLASMA: Pigment = [3.9, 0.12, 0.33];
const ICE: Pigment = [0.06, 2.1, 2.4];
const AMETHYST: Pigment = [1.06, 0.14, 2.14];
const HONEY: Pigment = [3.4, 1.35, 0.04];
pub(super) const DEFENDERS: [&str; 16] = [
    "kite_pair",
    "tuning_fork",
    "lantern_cage",
    "auger",
    "ribbon_ray",
    "gyro_crown",
    "falling_star",
    "sun_lock",
    "prism_skate",
    "crown_hornet",
    "vault_weaver",
    "briar_spindle",
    "crescent_fin",
    "iris_warden",
    "rail_needle",
    "house_heart",
];

fn defender(name: &str) -> (Form, Form) {
    let mut body = Form::default();
    let mut fins = Form::default();
    let glow = match name {
        // The inner rings use luminous seams and open frames instead
        // of the suburbs' pupils. Moving parts rotate around the seams.
        "kite_pair" => {
            body.oval([0.; 3], [0.94, 0.22, 0.29], ICE);
            for s in [-1., 1.] {
                fins.pod(
                    Vec3::new(0.13, s * 0.48, 0.),
                    Vec3::new(0.39, 0.97, 0.2),
                    -s * 1.07,
                    JADE,
                    8,
                );
                fins.pod(
                    Vec3::new(0.31, s * 0.52, 0.2),
                    Vec3::new(0.09, 0.65, 0.12),
                    -s * 1.07,
                    HONEY,
                    8,
                );
            }
            return (body, fins);
        }
        "tuning_fork" => {
            body.oval([0.38, 0., 0.], [0.49, 0.92, 0.43], JADE);
            for s in [-1., 1.] {
                body.oval([-0.33, s * 0.68, 0.], [1.12, 0.27, 0.35], PEARL);
                body.bead(Vec3::new(-1.36, s * 0.68, 0.), 0.23, ICE);
                fins.pod(
                    Vec3::new(0.81, s * 0.52, 0.),
                    Vec3::new(0.2, 0.89, 0.19),
                    -s * 0.63,
                    GOLD,
                    10,
                );
            }
            return (body, fins);
        }
        "lantern_cage" => {
            body.oval([0.; 3], [0.44, 1.04, 0.44], PLASMA);
            for i in 0..4 {
                let a = i as f32 * PI / 2.;
                fins.arc(1.16, 0.14, 0., a + 0.12, 1.32, GOLD);
                fins.bead((Vec2::from_angle(a) * 1.17).extend(0.), 0.22, HONEY);
                body.oval([0., i as f32 * 0.4 - 0.6, 0.44], [0.67, 0.07, 0.11], PEARL);
            }
            return (body, fins);
        }
        "auger" => {
            body.oval([0.; 3], [0.55, 0.55, 0.58], HONEY);
            for i in 0..3 {
                let a = i as f32 * TAU / 3.;
                fins.arc(0.86, 0.18, 0., a, 1.45, AMETHYST);
                fins.pod(
                    (Vec2::from_angle(a) * 0.96).extend(0.),
                    Vec3::new(0.17, 0.62, 0.17),
                    a - 0.8,
                    PEARL,
                    8,
                );
            }
            return (body, fins);
        }
        "ribbon_ray" => {
            body.oval([-0.33, 0., 0.], [0.72, 0.49, 0.38], CORAL);
            for s in [-1., 1.] {
                for j in 0..7 {
                    let t = j as f32 / 6.;
                    fins.bead(
                        Vec3::new(-0.2 + 1.92 * t, s * (0.32 + 0.37 * (t * 5.).sin()), 0.),
                        0.29 - t * 0.16,
                        if j % 2 == 0 { HONEY } else { GOLD },
                    );
                }
            }
            return (body, fins);
        }
        "gyro_crown" => {
            body.arc(0.71, 0.21, 0., 0., TAU, AMETHYST);
            body.bead(Vec3::ZERO, 0.33, ICE);
            for i in 0..6 {
                let a = i as f32 * TAU / 6.;
                fins.pod(
                    (Vec2::from_angle(a) * 1.08).extend(0.),
                    Vec3::new(0.51, 0.17, 0.22),
                    a + 0.48,
                    PEARL,
                    10,
                );
            }
            return (body, fins);
        }
        "falling_star" => {
            body.oval([0.3, 0., 0.], [1.54, 0.2, 0.24], PLASMA);
            for i in 0..4 {
                let a = i as f32 * PI / 2.;
                fins.pod(
                    (Vec2::from_angle(a) * 0.51).extend(0.24),
                    Vec3::new(0.78, 0.29, 0.2),
                    a,
                    ICE,
                    8,
                );
            }
            body.bead(Vec3::Z * 0.56, 0.41, INK);
            return (body, fins);
        }
        "sun_lock" => {
            body.oval([0.; 3], [0.83, 0.97, 0.52], MAUVE);
            for sign in [-1., 1.] {
                body.oval([0., sign * 0.84, 0.], [0.62, 0.16, 0.38], HONEY);
                fins.pod(
                    Vec3::new(0.55, sign * 0.38, 0.),
                    Vec3::new(0.19, 0.86, 0.24),
                    -sign * 1.19,
                    CORAL,
                    10,
                );
            }
            HONEY
        }
        "prism_skate" => {
            // Two swept, translucent-looking purple sails and a forked tail.
            for sign in [-1., 1.] {
                fins.pod(
                    Vec3::new(0.25, sign * 0.52, 0.),
                    Vec3::new(0.36, 1.13, 0.19),
                    -sign * 0.92,
                    AMETHYST,
                    10,
                );
                fins.pod(
                    Vec3::new(0.24, sign * 0.69, 0.09),
                    Vec3::new(0.09, 1., 0.14),
                    -sign * 0.92,
                    PEARL,
                    8,
                );
                body.oval([0.88, sign * 0.21, 0.], [0.69, 0.08, 0.12], PLASMA);
            }
            body.oval([-0.18, 0., 0.], [0.94, 0.48, 0.49], MAUVE);
            AMETHYST
        }
        "crown_hornet" => {
            for j in -2..=2 {
                let a = j as f32 * 0.66;
                fins.pod(
                    (Vec2::from_angle(a) * 0.9).extend(0.),
                    Vec3::new(0.92, 0.22, 0.21),
                    a,
                    HONEY,
                    10,
                );
                fins.pod(
                    (Vec2::from_angle(a) * 0.92).extend(0.11),
                    Vec3::new(0.66, 0.12, 0.19),
                    a,
                    CORAL,
                    8,
                );
            }
            body.oval([0., 0., 0.], [0.98, 0.76, 0.48], INK);
            body.arc(0.77, 0.14, 0.26, PI * 0.4, PI * 1.2, HONEY);
            PLASMA
        }
        "vault_weaver" => {
            for j in 0..6 {
                let a = TAU * j as f32 / 6.;
                fins.arc(1.13, 0.18, 0., a, 0.83, AMETHYST);
                fins.bead((Vec2::from_angle(a) * 1.17).extend(0.15), 0.17, ICE);
                body.pod(Vec3::ZERO, Vec3::new(0.07, 0.98, 0.08), a, PEARL, 6);
            }
            body.oval([0., 0., 0.], [0.69, 0.83, 0.62], BLUE);
            ICE
        }
        "briar_spindle" => {
            for j in 0..5 {
                let a = j as f32 * TAU / 5.;
                fins.pod(
                    (Vec2::from_angle(a) * 0.76).extend(0.),
                    Vec3::new(0.73, 0.24, 0.24),
                    a - 0.42,
                    ICE,
                    8,
                );
                fins.bead(
                    (Vec2::from_angle(a + 0.12) * 0.69).extend(0.22),
                    0.14,
                    PEARL,
                );
            }
            body.oval([0., 0., 0.], [0.71, 0.71, 0.43], INK);
            HONEY
        }
        "crescent_fin" => {
            for j in -5..=5 {
                let a = PI + j as f32 * 0.22;
                let p = Vec2::new(0.62, 0.) + Vec2::from_angle(a) * 1.27;
                fins.pod(
                    p.extend(0.),
                    Vec3::new(0.32, 0.26, 0.31),
                    a,
                    if j % 2 == 0 { PLASMA } else { CORAL },
                    10,
                );
            }
            fins.arc(1., 0.075, 0.24, PI - 0.98, 1.96, PEARL);
            body.oval([0.45, 0., 0.], [0.82, 0.19, 0.23], CORAL);
            PLASMA
        }
        "iris_warden" => {
            for j in 0..3 {
                let a = TAU * j as f32 / 3.;
                fins.arc(1.03, 0.19, 0., a, 1.7, HONEY);
                fins.arc(1.32, 0.08, 0., a, 1.2, PLASMA);
                fins.pod(
                    (Vec2::from_angle(a) * 0.82).extend(0.),
                    Vec3::new(0.73, 0.16, 0.22),
                    a,
                    PEARL,
                    8,
                );
            }
            body.oval([0.; 3], [0.85, 0.85, 0.62], MAUVE);
            HONEY
        }
        "rail_needle" => {
            body.oval([-0.21, 0., 0.], [1.56, 0.22, 0.28], PEARL);
            for sign in [-1., 1.] {
                fins.pod(
                    Vec3::new(0.53, sign * 0.34, 0.),
                    Vec3::new(1.09, 0.16, 0.18),
                    sign * 0.48,
                    PLASMA,
                    8,
                );
                fins.oval([1.32, sign * 0.72, 0.], [0.74, 0.075, 0.1], HONEY);
            }
            PLASMA
        }
        "house_heart" => {
            body.oval([0.; 3], [0.96, 0.96, 0.59], INK);
            body.arc(0.86, 0.12, 0.37, 0., TAU, PLASMA);
            for j in 0..8 {
                let a = j as f32 * PI / 4.;
                fins.pod(
                    (Vec2::from_angle(a) * 1.09).extend(0.),
                    Vec3::new(0.49, 0.19, 0.22),
                    a,
                    PLASMA,
                    8,
                );
                fins.bead((Vec2::from_angle(a) * 1.31).extend(0.16), 0.106, HONEY);
            }
            PLASMA
        }
        _ => unreachable!("unknown city model"),
    };
    body.oval([-0.12, 0., 0.52], [0.52, 0.49, 0.28], glow);
    body.oval([-0.22, 0., 0.76], [0.14, 0.32, 0.09], INK);
    body.bead(Vec3::new(-0.25, 0.09, 0.86), 0.12, [3., 3., 3.]);
    (body, fins)
}

#[derive(Resource)]
pub(crate) struct DefenderModels {
    /// The war machines, while the modern style is chosen.
    pub(crate) machines: Option<crate::machines::Units>,
    parts: std::collections::HashMap<&'static str, (Handle<Mesh>, Handle<Mesh>)>,
    mat: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(super) struct Fins {
    spin: f32,
    radius: f32,
}

impl DefenderModels {
    pub(super) fn bake(meshes: &mut Assets<Mesh>, mat: Handle<StandardMaterial>) -> Self {
        let parts = DEFENDERS
            .into_iter()
            .chain(frontier::NAMES)
            .chain(labyrinth::NAMES)
            .chain(ocean::NAMES)
            .chain(abyss::NAMES)
            .chain(caldera::NAMES)
            .chain(orbit::NAMES)
            .chain(moon::NAMES)
            .map(|name| {
                let (body, fins) = if moon::NAMES.contains(&name) {
                    moon::creature(name)
                } else if orbit::NAMES.contains(&name) {
                    orbit::creature(name)
                } else if caldera::NAMES.contains(&name) {
                    caldera::creature(name)
                } else if abyss::NAMES.contains(&name) {
                    abyss::creature(name)
                } else if ocean::NAMES.contains(&name) {
                    ocean::creature(name)
                } else if labyrinth::NAMES.contains(&name) {
                    labyrinth::creature(name)
                } else if frontier::NAMES.contains(&name) {
                    frontier::creature(name)
                } else {
                    defender(name)
                };
                (name, (meshes.add(body.mesh()), meshes.add(fins.mesh())))
            })
            .collect();
        Self { machines: None, parts, mat }
    }
    pub(crate) fn attach(&self, c: &mut Commands, parent: Entity, name: &str, radius: f32) -> bool {
        if let Some(machines) = &self.machines
            && machines.attach(c, parent, name, radius)
        {
            return true;
        }
        let Some((body, fins)) = self.parts.get(name) else {
            return false;
        };
        let spin = match name {
            "picket_sat" => 1.1,
            "tide_buoy" => 2.2,
            "eclipse_eye" => -1.3,
            "shard_carrier" => 0.6,
            "mirror_drone" => -2.6,
            "debris_hulk" => 0.9,
            "slag_wheel" => 5.2,
            "sun_mine" => -1.8,
            "saw_star" => -4.1,
            "urchin" => 2.4,
            "facet" => 3.8,
            "orbit_wheel" => -4.7,
            "resonator" => 1.65,
            "seed_ferry" => -1.9,
            "gyro_crown" => 3.2,
            "lantern_cage" => -1.7,
            "auger" => 6.4,
            "falling_star" => -4.8,
            "house_heart" => 2.8,
            "vault_weaver" => -2.2,
            "iris_warden" => 4.2,
            "briar_spindle" => 8.,
            _ => 0.,
        };
        for (mesh, moving) in [(body, false), (fins, true)] {
            let mut part = c.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(self.mat.clone()),
                Transform::from_scale(Vec3::splat(radius)),
                bevy::light::NotShadowCaster,
                ChildOf(parent),
            ));
            if moving {
                part.insert(Fins { spin, radius });
            }
        }
        true
    }
}

pub(super) fn animate_fins(
    clock: Res<crate::level::timeline::LevelClock>,
    mut fins: Query<(&ChildOf, &Fins, &mut Transform)>,
    cores: Query<&super::bastion::Core>,
) {
    for (parent, fin, mut tr) in &mut fins {
        let t = clock.t;
        let phase = t * 12. + parent.parent().index_u32() as f32;
        tr.rotation = if fin.spin != 0. {
            Quat::from_rotation_z(t * fin.spin)
        } else {
            Quat::from_rotation_x(0.86 * phase.sin())
        };
        if let Ok(core) = cores.get(parent.parent()) {
            let charge = (1. - (core.next_shot - t) / 0.74).clamp(0., 1.);
            tr.scale = Vec3::splat(fin.radius * (0.68 + charge * 0.66));
            tr.rotation = Quat::from_rotation_z(t * fin.spin + charge * charge * 3.);
        }
    }
}

// A stack of inhabited terraces tapering to a forked beacon. The same
// mesh hangs from the upper ring and rises from the lower one.
pub(super) fn spire() -> Form {
    let mut f = Form::default();
    f.oval([0., 0., 0.], [1.32, 10., 1.32], INK);
    for side in [-1., 1.] {
        f.pod(
            Vec3::new(side * 0.85, 6., 0.),
            Vec3::new(0.26, 5., 0.28),
            side * 0.09,
            BLUE,
            12,
        );
        f.bead(Vec3::new(side * 0.4, 11., 0.), 0.14, GOLD);
    }
    for floor in 0..15 {
        let y = floor as f32 * 0.62;
        let r = 1.8 - y * 0.095 + 0.32 * (y * 1.6).cos();
        f.oval(
            [0., y, 0.],
            [r, 0.44, r],
            if floor % 4 == 0 { MAUVE } else { BLUE },
        );
        for j in -5..=5 {
            let a = j as f32 * 0.27;
            f.bead(
                Vec3::new(r * a.sin(), y, r * a.cos()),
                0.065,
                if (floor + j) % 4 == 0 { GOLD } else { JADE },
            );
        }
    }
    f
}

pub(super) fn pulse(blade: bool) -> Form {
    let mut f = Form::default();
    if blade {
        f.oval([0., 1.45, 0.], [0.71, 1.55, 0.44], MAUVE);
        f.oval([0., 1.62, 0.36], [0.42, 1.17, 0.18], INK);
        f.oval([0., 1.72, 0.51], [0.11, 0.88, 0.09], GOLD);
        f.bead(Vec3::new(0., 2.92, 0.), 0.15, HONEY);
    } else {
        f.oval([0.; 3], [1.4, 1.4, 0.68], PLASMA);
        for i in 0..3 {
            f.arc(1.38, 0.12, 0.16, i as f32 * TAU / 3., 1.92, HONEY);
        }
        f.oval([0., 0., 0.6], [0.72, 0.72, 0.27], [4., 2., 1.]);
    }
    f
}

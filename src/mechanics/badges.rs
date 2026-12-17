//! One set of cockpit insignia for the flight deck and the playfield.
//! Draw in a 100-unit square and supersample once at startup.
use super::perks::Perk;
use bevy::prelude::*;
use image::{Rgba, RgbaImage};

#[derive(Clone, Debug, Default)]
pub(crate) struct Badge {
    pub image: Handle<Image>,
    material: Handle<StandardMaterial>,
}

impl Badge {
    pub fn bake(
        perk: Perk,
        images: &mut Assets<Image>,
        materials: &mut Assets<StandardMaterial>,
    ) -> Self {
        let image = images.add(Image::from_dynamic(draw(perk).into(), true, default()));
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(image.clone()),
            emissive_texture: Some(image.clone()),
            emissive: LinearRgba::rgb(0.65, 0.65, 0.65),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            ..default()
        });
        Self { image, material }
    }

    pub fn face(&self, mesh: &Handle<Mesh>) -> impl Bundle {
        (
            Mesh3d(mesh.clone()),
            MeshMaterial3d(self.material.clone()),
            Transform::from_xyz(0., 0., 0.15),
            bevy::light::NotShadowCaster,
        )
    }
}

type Ink = [u8; 3];
const WHITE: Ink = [255, 252, 226];
const DARK: Ink = [8, 15, 36];

struct Canvas(RgbaImage);
impl Canvas {
    // Even-odd scan conversion also handles the concave fins and arrowheads.
    fn paint(&mut self, ink: Ink, points: &[(i32, i32)]) {
        let mut cuts = Vec::with_capacity(points.len());
        for y in 0..400 {
            let row = (y as f32 + 0.5) / 4.;
            cuts.clear();
            let mut a = points[points.len() - 1];
            for &b in points {
                if (a.1 as f32 > row) != (b.1 as f32 > row) {
                    let t = (row - a.1 as f32) / (b.1 - a.1) as f32;
                    cuts.push(((a.0 as f32 + t * (b.0 - a.0) as f32) * 4.).round() as u32);
                }
                a = b;
            }
            cuts.sort_unstable();
            for pair in cuts.as_chunks::<2>().0 {
                for x in pair[0]..pair[1] {
                    self.0.put_pixel(x, y, Rgba([ink[0], ink[1], ink[2], 255]));
                }
            }
        }
    }
}

fn accent(perk: Perk) -> Ink {
    match perk {
        Perk::Arsenal => [255, 182, 45],
        Perk::Surge | Perk::Overcharge => [40, 231, 255],
        Perk::Repair => [78, 255, 158],
        Perk::Plating => [174, 150, 255],
        Perk::Magnet => [255, 99, 194],
        Perk::Coolant => [114, 172, 255],
        Perk::GrazeAmp => [66, 255, 207],
        Perk::Seekers => [255, 143, 54],
        Perk::HeavyRounds => [255, 95, 71],
    }
}

fn draw(perk: Perk) -> RgbaImage {
    let mut c = Canvas(RgbaImage::new(400, 400));
    let neon = accent(perk);
    let metal = neon.map(|v| v / 2);
    let shell = [
        (50, 1),
        (87, 14),
        (97, 46),
        (83, 80),
        (50, 99),
        (17, 80),
        (3, 46),
        (13, 14),
    ];
    c.paint(DARK, &shell);
    c.paint(
        metal,
        &[
            (50, 4),
            (85, 16),
            (94, 46),
            (81, 78),
            (50, 96),
            (19, 78),
            (6, 46),
            (15, 16),
        ],
    );
    c.paint(
        neon,
        &[
            (50, 4),
            (85, 16),
            (91, 36),
            (74, 23),
            (50, 15),
            (26, 23),
            (9, 36),
            (15, 16),
        ],
    );
    c.paint(
        DARK,
        &[
            (50, 11),
            (80, 21),
            (88, 46),
            (76, 74),
            (50, 88),
            (24, 74),
            (12, 46),
            (20, 21),
        ],
    );
    c.paint(
        neon.map(|v| v / 6 + 10),
        &[(50, 14), (78, 23), (85, 46), (50, 62), (15, 46), (22, 23)],
    );
    for flip in [false, true] {
        let mut fin = |ink, pts: &[(i32, i32)]| {
            let p: Vec<_> = pts
                .iter()
                .map(|&(x, y)| (if flip { 100 - x } else { x }, y))
                .collect();
            c.paint(ink, &p)
        };
        fin(neon, &[(0, 39), (11, 49), (21, 75), (7, 64)]);
        fin(WHITE, &[(16, 16), (42, 7), (27, 16), (14, 23)]);
        fin(neon, &[(20, 73), (44, 86), (49, 95), (20, 78)]);
    }
    match perk {
        Perk::Arsenal => {
            // A central plasma lance, two side shots and a rank chevron.
            c.paint(neon, &[(50, 16), (60, 35), (50, 59), (40, 35)]);
            c.paint(WHITE, &[(50, 20), (55, 34), (50, 48), (45, 34)]);
            for x in [29, 71] {
                c.paint(WHITE, &[(x, 32), (x + 6, 44), (x, 58), (x - 6, 44)]);
            }
            c.paint(
                neon,
                &[(27, 64), (50, 54), (73, 64), (68, 74), (50, 65), (32, 74)],
            );
        }
        Perk::Overcharge | Perk::Surge => {
            c.paint(
                neon,
                &[
                    (20, 28),
                    (50, 18),
                    (80, 28),
                    (75, 56),
                    (64, 70),
                    (50, 81),
                    (36, 70),
                    (25, 56),
                ],
            );
            c.paint(
                DARK,
                &[(28, 34), (50, 26), (72, 34), (68, 53), (50, 71), (32, 53)],
            );
            if perk == Perk::Surge {
                c.paint(
                    WHITE,
                    &[
                        (52, 30),
                        (38, 51),
                        (49, 51),
                        (43, 67),
                        (64, 43),
                        (53, 43),
                        (62, 30),
                    ],
                );
            } else {
                c.paint(
                    WHITE,
                    &[
                        (34, 47),
                        (50, 31),
                        (50, 41),
                        (62, 41),
                        (67, 59),
                        (56, 51),
                        (50, 51),
                        (50, 61),
                    ],
                );
            }
        }
        Perk::Repair => {
            c.paint(
                WHITE,
                &[
                    (42, 24),
                    (58, 24),
                    (58, 41),
                    (76, 41),
                    (76, 57),
                    (58, 57),
                    (58, 74),
                    (42, 74),
                    (42, 57),
                    (24, 57),
                    (24, 41),
                    (42, 41),
                ],
            );
        }
        Perk::Coolant => {
            for i in 0..6 {
                let rot = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 6.);
                let arm = [
                    (46, 51),
                    (46, 37),
                    (37, 29),
                    (41, 24),
                    (46, 28),
                    (46, 19),
                    (54, 19),
                    (54, 28),
                    (59, 24),
                    (63, 29),
                    (54, 37),
                    (54, 51),
                ];
                c.paint(
                    WHITE,
                    &arm.map(|(x, y)| {
                        let p = rot.rotate(Vec2::new((x - 50) as f32, (y - 50) as f32));
                        (50 + p.x.round() as i32, 50 + p.y.round() as i32)
                    }),
                );
            }
        }
        Perk::Magnet => {
            c.paint(
                neon,
                &[
                    (25, 39),
                    (40, 39),
                    (40, 56),
                    (50, 63),
                    (60, 56),
                    (60, 39),
                    (75, 39),
                    (75, 61),
                    (60, 75),
                    (40, 75),
                    (25, 61),
                ],
            );
            for x in [25, 60] {
                c.paint(WHITE, &[(x, 24), (x + 15, 24), (x + 15, 35), (x, 35)]);
            }
        }
        Perk::GrazeAmp => c.paint(
            WHITE,
            &[
                (18, 45),
                (34, 45),
                (43, 22),
                (55, 56),
                (62, 39),
                (68, 45),
                (82, 45),
                (80, 54),
                (67, 54),
                (55, 77),
                (43, 46),
                (39, 54),
                (20, 54),
            ],
        ),
        Perk::Plating => {
            c.paint(
                WHITE,
                &[(22, 30), (50, 20), (78, 30), (70, 59), (50, 79), (30, 59)],
            );
            c.paint(neon, &[(50, 29), (69, 36), (63, 55), (50, 68)]);
            c.paint(metal, &[(50, 29), (31, 36), (37, 55), (50, 68)]);
        }
        Perk::Seekers => {
            for x in [34, 65] {
                let y = if x == 34 { 31 } else { 22 };
                c.paint(
                    WHITE,
                    &[
                        (x, y),
                        (x + 10, y + 17),
                        (x + 5, y + 29),
                        (x - 5, y + 29),
                        (x - 10, y + 17),
                    ],
                );
                c.paint(neon, &[(x - 5, y + 33), (x + 5, y + 33), (x, y + 46)]);
            }
        }
        Perk::HeavyRounds => {
            c.paint(
                neon,
                &[
                    (22, 45),
                    (39, 42),
                    (32, 27),
                    (49, 36),
                    (58, 18),
                    (62, 37),
                    (80, 32),
                    (69, 49),
                    (83, 57),
                    (62, 60),
                    (56, 77),
                    (42, 62),
                    (22, 67),
                    (32, 54),
                ],
            );
            c.paint(WHITE, &[(35, 45), (52, 38), (67, 48), (53, 58), (35, 55)]);
        }
    }
    image::imageops::resize(&c.0, 100, 100, image::imageops::FilterType::Triangle)
}

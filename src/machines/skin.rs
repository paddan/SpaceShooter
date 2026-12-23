//! The surfaces of the machine planet, generated at startup: composite
//! armour, cladding, masonry and bare rock. All tile and carry their own mipmaps, so
//! distant walls do not shimmer.

use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Side length in pixels.
const SIZE: usize = 512;

/// The three maps of one surface, ready for a `StandardMaterial`.
pub struct Skin {
    pub color: Image,
    /// Roughness in green and metalness in blue, as glTF packs them.
    pub surface: Image,
    pub normal: Image,
}

/// One pixel of a surface before it is packed.
#[derive(Clone, Copy)]
struct Texel {
    height: f32,
    shade: f32,
    rough: f32,
    metal: f32,
}

fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ salt.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h & 0xFFFF) as f32 / 65_535.
}

/// Value noise over the unit square that repeats after `cells` cells.
fn noise(u: f32, v: f32, cells: i32, salt: u32) -> f32 {
    let (x, y) = (u * cells as f32, v * cells as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (fx, fy) = (ease(x - i as f32), ease(y - j as f32));
    let at = |a: i32, b: i32| hash((i + a).rem_euclid(cells), (j + b).rem_euclid(cells), salt);
    let low = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let high = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    low + (high - low) * fy
}

fn fbm(u: f32, v: f32, cells: i32, salt: u32) -> f32 {
    (0..4).map(|o| noise(u, v, cells << o, salt + o as u32) * 0.5333 / (1 << o) as f32).sum()
}

/// A rectangle of the unit square: x, y, width and height.
type Rect4 = [f32; 4];

/// Cuts the unit square into plates of uneven size.
fn plates(area: Rect4, depth: u32, seed: i32, out: &mut Vec<Rect4>) {
    let [x, y, w, h] = area;
    let r = hash(seed, depth as i32, 11);
    if depth == 0 || (depth < 3 && r < 0.22) {
        out.push(area);
        return;
    }
    let cut = 0.3 + 0.4 * hash(seed, depth as i32, 23);
    let (a, b) = if w > h * (0.8 + 0.5 * r) {
        ([x, y, w * cut, h], [x + w * cut, y, w * (1. - cut), h])
    } else {
        ([x, y, w, h * cut], [x, y + h * cut, w, h * (1. - cut)])
    };
    plates(a, depth - 1, seed * 2 + 1, out);
    plates(b, depth - 1, seed * 2 + 2, out);
}

/// Matte composite armour: large clean panels with hairline seams.
pub fn armour() -> Skin {
    let mut cuts = Vec::new();
    plates([0., 0., 1., 1.], 4, 3, &mut cuts);
    let mut texels = vec![Texel { height: 0., shade: 1., rough: 0.5, metal: 1. }; SIZE * SIZE];
    for (k, &[x, y, w, h]) in cuts.iter().enumerate() {
        let (value, gloss) = (hash(k as i32, 2, 9), hash(k as i32, 3, 9));
        let at = |v: f32| ((v * SIZE as f32).round() as usize).min(SIZE);
        let (x0, y0, x1, y1) = (at(x), at(y), at(x + w), at(y + h));
        for py in y0..y1 {
            for px in x0..x1 {
                let (u, v) = (px as f32 / SIZE as f32, py as f32 / SIZE as f32);
                let edge = (px - x0).min(x1 - 1 - px).min(py - y0).min(y1 - 1 - py) as f32;
                let seam = 1. - (edge / 1.5).min(1.);
                let sheen = fbm(u, v, 4, 140);
                texels[py * SIZE + px] = Texel {
                    height: -0.9 * seam,
                    shade: (0.84 + 0.16 * value) * (1. - 0.6 * seam) * (0.9 + 0.2 * sheen),
                    rough: 0.36 + 0.12 * gloss + 0.12 * sheen + 0.2 * seam,
                    metal: 1.,
                };
            }
        }
    }
    pack(&texels, 1.6)
}

/// Cladding for buildings: tall sheets with hairline seams, a few service
/// hatches and long streaks where the dust has run.
pub fn cladding() -> Skin {
    const SHEETS: usize = 8;
    let sheet = SIZE / SHEETS;
    let mut texels = Vec::with_capacity(SIZE * SIZE);
    for py in 0..SIZE {
        for px in 0..SIZE {
            let (u, v) = (px as f32 / SIZE as f32, py as f32 / SIZE as f32);
            let col = px / sheet;
            // Every sheet has its own cross seams.
            let long = SIZE / [2, 1, 3, 2][(hash(col as i32, 1, 3) * 3.99) as usize];
            let shifted = py + (hash(col as i32, 2, 3) * SIZE as f32) as usize;
            let (dx, dy) = (px % sheet, shifted % long);
            let edge = dx.min(sheet - 1 - dx).min(dy).min(long - 1 - dy) as f32;
            let seam = 1. - (edge / 1.4).min(1.);
            let id = hash(col as i32, ((shifted / long) % (SIZE / long).max(1)) as i32, 21);
            let hatch = id > 0.6 && (dy as f32 / long as f32 - 0.2).abs() < 0.07 && (dx as f32 / sheet as f32 - 0.5).abs() < 0.3;
            let streak = fbm(u, v * 0.12, 32, 200);
            let grime = fbm(u, v, 4, 210);
            texels.push(Texel {
                height: 0.12 * id - seam - if hatch { 0.35 } else { 0. },
                shade: (0.80 + 0.14 * id) * (1. - 0.45 * seam) * (0.72 + 0.42 * streak) * (0.80 + 0.34 * grime) * if hatch { 0.8 } else { 1. },
                rough: 0.40 + 0.14 * id + 0.24 * (1. - grime) + 0.1 * seam,
                metal: 1.,
            });
        }
    }
    pack(&texels, 1.5)
}

/// Rock worked smooth and then left to the wind, for statues and columns.
pub fn rock() -> Skin {
    let mut texels = Vec::with_capacity(SIZE * SIZE);
    for py in 0..SIZE {
        for px in 0..SIZE {
            let (u, v) = (px as f32 / SIZE as f32, py as f32 / SIZE as f32);
            let broad = fbm(u, v, 3, 300);
            let grain = fbm(u, v, 24, 310);
            // Cracks follow the ridge where the noise crosses its middle.
            let warp = 0.06 * fbm(u, v, 9, 320);
            let ridge = (fbm(u + warp, v + warp, 4, 330) - 0.5).abs();
            let crack = 1. - (ridge / 0.012).min(1.);
            let layer = 0.5 + 0.5 * ((v + 0.05 * broad) * std::f32::consts::TAU * 9.).sin();
            texels.push(Texel {
                height: 1.2 * broad + 0.8 * grain - 1.1 * crack + 0.12 * layer,
                shade: (0.62 + 0.38 * broad) * (0.72 + 0.4 * grain) * (1. - 0.5 * crack) * (0.93 + 0.07 * layer),
                rough: 0.9,
                metal: 0.,
            });
        }
    }
    pack(&texels, 3.)
}

/// Courses of fitted stone, chipped at the joints and streaked with damp.
pub fn masonry() -> Skin {
    const ROWS: usize = 8;
    let mut texels = Vec::with_capacity(SIZE * SIZE);
    for py in 0..SIZE {
        for px in 0..SIZE {
            let (u, v) = (px as f32 / SIZE as f32, py as f32 / SIZE as f32);
            let row = (v * ROWS as f32) as i32;
            let blocks = 4;
            let shift = [0., 0.13, 0.05, 0.17][row as usize % 4];
            let across = (u + shift) * blocks as f32;
            let block = (across.floor() as i32).rem_euclid(blocks);
            let (fx, fy) = (across.fract(), (v * ROWS as f32).fract());
            // Noise eats into the joints, so no edge is straight.
            let bite = 0.06 * fbm(u, v, 12, 70);
            let gap = (fx.min(1. - fx) / blocks as f32).min(fy.min(1. - fy) / ROWS as f32);
            let joint = 1. - ((gap - bite * 0.07) / 0.004).clamp(0., 1.);
            let grain = fbm(u, v, 9, 80);
            let pit = (fbm(u, v, 26, 90) - 0.62).max(0.) * 3.;
            let value = hash(row, block, 7);
            let streak = fbm(u * 1., v * 0.25, 16, 99);
            texels.push(Texel {
                height: 0.22 * value - 0.8 * joint + 1.2 * grain - pit,
                shade: (0.70 + 0.24 * value) * (0.55 + 0.7 * grain) * (1. - 0.38 * joint) * (0.75 + 0.35 * streak),
                rough: 0.86 + 0.1 * grain,
                metal: 0.,
            });
        }
    }
    pack(&texels, 3.2)
}

fn byte(v: f32) -> u8 {
    (v.clamp(0., 1.) * 255.).round() as u8
}

fn pack(texels: &[Texel], relief: f32) -> Skin {
    let at = |x: usize, y: usize| texels[(y % SIZE) * SIZE + x % SIZE].height;
    let mut color = Vec::with_capacity(SIZE * SIZE * 4);
    let mut surface = Vec::with_capacity(SIZE * SIZE * 4);
    let mut normal = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let t = texels[y * SIZE + x];
            let s = byte(t.shade);
            color.extend([s, s, s, 255]);
            surface.extend([255, byte(t.rough), byte(t.metal), 255]);
            let slope = Vec2::new(
                at(x + SIZE - 1, y) - at(x + 1, y),
                at(x, y + 1) - at(x, y + SIZE - 1),
            ) * relief * 0.5;
            let n = slope.extend(1.).normalize() * 0.5 + 0.5;
            normal.extend([byte(n.x), byte(n.y), byte(n.z), 255]);
        }
    }
    Skin {
        color: tiling(color, TextureFormat::Rgba8UnormSrgb),
        surface: tiling(surface, TextureFormat::Rgba8Unorm),
        normal: tiling(normal, TextureFormat::Rgba8Unorm),
    }
}

/// A repeating image with a full chain of box-filtered mipmaps.
fn tiling(pixels: Vec<u8>, format: TextureFormat) -> Image {
    let mut data = pixels.clone();
    let (mut level, mut side, mut levels) = (pixels, SIZE, 1);
    while side > 1 {
        let half = side / 2;
        let mut next = Vec::with_capacity(half * half * 4);
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let p = |dx: usize, dy: usize| level[((y * 2 + dy) * side + x * 2 + dx) * 4 + c] as u32;
                    next.push(((p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1) + 2) / 4) as u8);
                }
            }
        }
        data.extend_from_slice(&next);
        (level, side) = (next, half);
        levels += 1;
    }
    let mut image = Image::new_uninit(
        Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plates_cover_the_tile_exactly() {
        let mut cuts = Vec::new();
        plates([0., 0., 1., 1.], 5, 1, &mut cuts);
        assert!(cuts.len() > 12, "{} plates", cuts.len());
        let area: f32 = cuts.iter().map(|r| r[2] * r[3]).sum();
        assert!((area - 1.).abs() < 1e-3, "area {area}");
    }

    #[test]
    fn noise_repeats_across_the_tile() {
        for v in [0.1, 0.43, 0.9] {
            assert!((noise(0., v, 7, 3) - noise(1., v, 7, 3)).abs() < 1e-3);
            assert!((fbm(v, 0., 5, 3) - fbm(v, 1., 5, 3)).abs() < 1e-3);
        }
    }

    #[test]
    fn skins_carry_a_full_mip_chain() {
        for skin in [armour(), cladding(), masonry(), rock()] {
            for image in [&skin.color, &skin.surface, &skin.normal] {
                assert_eq!(image.texture_descriptor.mip_level_count, 10);
                let texels: usize = (0..10).map(|k| (SIZE >> k) * (SIZE >> k)).sum();
                assert_eq!(image.data.as_ref().unwrap().len(), texels * 4);
            }
        }
    }
}

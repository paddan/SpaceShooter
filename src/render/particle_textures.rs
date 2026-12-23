//! Procedural particle sprites, generated at startup (no downloaded assets).
//!
//! - [`puff_pixels`]: a billowy, noise-edged cloud used for fire and smoke.
//! - [`spark_pixels`]: a soft glow with a hot core; stretched along the
//!   particle's velocity it becomes a spark streak.
//!
//! - [`drop_pixels`]: a tapered droplet aligned with its velocity.
//! - [`ring_pixels`]: a thin circle for shockwaves.
//!
//! All are white RGBA8 with the shape in alpha, so the particle's colour
//! gradient tints them.

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use noise::{Fbm, MultiFractal, NoiseFn, Perlin};

/// Side length in pixels of every particle sprite.
pub const SPRITE_SIZE: u32 = 128;

/// Wraps sprite pixels from this module in a GPU-only image.
pub fn sprite_image(pixels: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: SPRITE_SIZE,
            height: SPRITE_SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// A cloud puff: dense, noisy interior fading out at a cauliflower edge.
pub fn puff_pixels(size: u32, seed: u32) -> Vec<u8> {
    let fbm = Fbm::<Perlin>::new(seed).set_octaves(4);
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f64 + 0.5) / size as f64 * 2.0 - 1.0;
            let v = (y as f64 + 0.5) / size as f64 * 2.0 - 1.0;
            let r = (u * u + v * v).sqrt();
            // Noise pushes the edge in and out, and mottles the inside.
            let edge = 0.72 + 0.22 * fbm.get([u * 2.2, v * 2.2]);
            let body = 0.65 + 0.45 * fbm.get([u * 4.5 + 7.1, v * 4.5 - 3.3]);
            let falloff = ((edge - r) / 0.28).clamp(0.0, 1.0);
            let falloff = falloff * falloff * (3.0 - 2.0 * falloff);
            let alpha = if r >= 0.98 { 0.0 } else { (falloff * body).clamp(0.0, 1.0) };
            pixels.extend_from_slice(&[255, 255, 255, (alpha * 255.0).round() as u8]);
        }
    }
    pixels
}

/// A thin circle that is sharp outside and soft inside, like a shockwave.
pub fn ring_pixels(size: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let r = u.hypot(v);
            let outside = ((0.95 - r) / 0.04).clamp(0.0, 1.0);
            let inside = ((r - 0.62) / 0.3).clamp(0.0, 1.0).powi(3);
            pixels.extend_from_slice(&[255, 255, 255, (outside * inside * 255.0).round() as u8]);
        }
    }
    pixels
}

/// A rounded leading edge and a narrowing tail. Hanabi aligns +X with velocity.
pub fn drop_pixels(size: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let r = u.hypot(v / (0.78 + 0.38 * u));
            let alpha = ((0.95 - r) / 0.16).clamp(0.0, 1.0);
            pixels.extend_from_slice(&[255, 255, 255, (255.0 * alpha) as u8]);
        }
    }
    pixels
}

/// A radial glow: opaque hot core, smooth falloff to a transparent rim.
pub fn spark_pixels(size: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let r = (u * u + v * v).sqrt().min(1.0);
            let glow = (1.0 - r).powi(3);
            let core = (1.0 - r / 0.25).clamp(0.0, 1.0);
            let alpha = (glow * 0.8 + core).clamp(0.0, 1.0);
            pixels.extend_from_slice(&[255, 255, 255, (alpha * 255.0).round() as u8]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: u32 = 64;

    fn alpha_at(pixels: &[u8], size: u32, x: u32, y: u32) -> u8 {
        pixels[((y * size + x) * 4 + 3) as usize]
    }

    #[test]
    fn puff_is_dense_inside_and_clear_at_the_corners() {
        let px = puff_pixels(N, 3);
        assert_eq!(px.len(), (N * N * 4) as usize);
        assert!(alpha_at(&px, N, N / 2, N / 2) > 120, "centre must be dense");
        for (x, y) in [(0, 0), (N - 1, 0), (0, N - 1), (N - 1, N - 1)] {
            assert_eq!(alpha_at(&px, N, x, y), 0, "corner ({x},{y}) must be clear");
        }
    }

    #[test]
    fn puff_is_billowy_not_a_flat_disc() {
        // Alpha around a ring at mid radius must vary: a noisy edge, not a circle.
        let px = puff_pixels(N, 3);
        let samples: Vec<f32> = (0..32)
            .map(|i| {
                let a = i as f32 / 32.0 * std::f32::consts::TAU;
                let x = (N as f32 / 2.0 + a.cos() * N as f32 * 0.33) as u32;
                let y = (N as f32 / 2.0 + a.sin() * N as f32 * 0.33) as u32;
                alpha_at(&px, N, x, y) as f32
            })
            .collect();
        let spread = samples.iter().cloned().fold(f32::MIN, f32::max)
            - samples.iter().cloned().fold(f32::MAX, f32::min);
        assert!(spread > 60.0, "ring alpha spread {spread}");
    }

    #[test]
    fn different_seeds_give_different_puffs() {
        assert_ne!(puff_pixels(N, 1), puff_pixels(N, 2));
    }

    #[test]
    fn spark_peaks_in_the_centre_and_fades_out() {
        let px = spark_pixels(N);
        let row: Vec<u8> = (N / 2..N).map(|x| alpha_at(&px, N, x, N / 2)).collect();
        assert!(row[0] >= 250, "hot core");
        assert!(row.windows(2).all(|w| w[0] >= w[1]), "monotonic falloff");
        assert!(*row.last().unwrap() <= 2, "transparent rim");
    }
}

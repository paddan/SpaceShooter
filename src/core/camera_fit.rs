//! Camera distance for a playfield that always fits on screen.

use super::{PLAY_HALF_H, PLAY_HALF_W};

/// Distance along the view axis at which the full 32x18 playfield is visible.
///
/// Uses the vertical field of view and the window aspect ratio so that neither
/// the height nor the width of the playfield is ever cropped.
pub fn camera_distance(fov_y_rad: f32, aspect: f32) -> f32 {
    let tan_half_fov = (fov_y_rad * 0.5).tan();
    let height_bound = PLAY_HALF_H / tan_half_fov;
    let width_bound = PLAY_HALF_W / (tan_half_fov * aspect);
    height_bound.max(width_bound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_fit_ultrawide_height_bound() {
        let fov = 30f32.to_radians();
        let d = camera_distance(fov, 7680.0 / 3240.0);
        let half_h = d * (fov / 2.0).tan();
        assert!((half_h - 9.0).abs() < 1e-3);
    }

    #[test]
    fn camera_fit_narrow_width_bound() {
        let fov = 30f32.to_radians();
        let a = 1.2;
        let d = camera_distance(fov, a);
        let half_w = d * (fov / 2.0).tan() * a;
        assert!((half_w - 16.0).abs() < 1e-3);
    }

    #[test]
    fn camera_fit_always_covers_playfield() {
        let fov = 30f32.to_radians();
        for aspect in [0.5, 1.0, 1.2, 16.0 / 9.0, 2.370_370_4, 4.0] {
            let d = camera_distance(fov, aspect);
            let half_h = d * (fov / 2.0).tan();
            let half_w = half_h * aspect;
            assert!(half_h >= PLAY_HALF_H - 1e-3, "aspect {aspect} crops height");
            assert!(half_w >= PLAY_HALF_W - 1e-3, "aspect {aspect} crops width");
        }
    }
}

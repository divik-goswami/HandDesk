//! Image cropping, affine rotation, and coordinate transformation utilities.

use std::f32::consts::PI;

/// Bilinear sampling of a packed RGB24 image.
#[inline(always)]
fn sample_bilinear(src: &[u8], width: usize, height: usize, x: f32, y: f32) -> [f32; 3] {
    if x < 0.0 || x >= width as f32 - 1.0 || y < 0.0 || y >= height as f32 - 1.0 {
        if x < -1.0 || x >= width as f32 || y < -1.0 || y >= height as f32 {
            return [0.0, 0.0, 0.0];
        }
        // Clamp to nearest border pixel
        let cx = (x.round() as isize).clamp(0, width as isize - 1) as usize;
        let cy = (y.round() as isize).clamp(0, height as isize - 1) as usize;
        let idx = (cy * width + cx) * 3;
        if idx + 2 < src.len() {
            return [
                src[idx] as f32 / 255.0,
                src[idx + 1] as f32 / 255.0,
                src[idx + 2] as f32 / 255.0,
            ];
        }
        return [0.0, 0.0, 0.0];
    }

    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = x0 + 1;
    let y1 = y0 + 1;

    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w01 = fx * (1.0 - fy);
    let w10 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let idx00 = (y0 * width + x0) * 3;
    let idx01 = (y0 * width + x1) * 3;
    let idx10 = (y1 * width + x0) * 3;
    let idx11 = (y1 * width + x1) * 3;

    if idx11 + 2 >= src.len() {
        return [0.0, 0.0, 0.0];
    }

    let r = w00 * src[idx00] as f32
        + w01 * src[idx01] as f32
        + w10 * src[idx10] as f32
        + w11 * src[idx11] as f32;
    let g = w00 * src[idx00 + 1] as f32
        + w01 * src[idx01 + 1] as f32
        + w10 * src[idx10 + 1] as f32
        + w11 * src[idx11 + 1] as f32;
    let b = w00 * src[idx00 + 2] as f32
        + w01 * src[idx01 + 2] as f32
        + w10 * src[idx10 + 2] as f32
        + w11 * src[idx11 + 2] as f32;

    [r / 255.0, g / 255.0, b / 255.0]
}

/// Extract an arbitrarily rotated, scaled square crop from a packed RGB24 source image.
/// Output is written to `out_buf` in row-major NHWC float32 RGB format [0.0, 1.0].
pub fn extract_oriented_crop(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    center: [f32; 2],
    box_size: f32,
    radians: f32,
    out_dim: usize,
    out_buf: &mut [f32],
) {
    let (sin_r, cos_r) = radians.sin_cos();
    let inv_dim = 1.0 / out_dim as f32;

    let mut out_idx = 0;
    for y in 0..out_dim {
        let ny = (y as f32 + 0.5) * inv_dim - 0.5;
        let scaled_y = ny * box_size;

        for x in 0..out_dim {
            let nx = (x as f32 + 0.5) * inv_dim - 0.5;
            let scaled_x = nx * box_size;

            let rot_x = cos_r * scaled_x - sin_r * scaled_y;
            let rot_y = sin_r * scaled_x + cos_r * scaled_y;

            let src_x = center[0] + rot_x;
            let src_y = center[1] + rot_y;

            let [r, g, b] = sample_bilinear(src, src_w as usize, src_h as usize, src_x, src_y);
            out_buf[out_idx] = r;
            out_buf[out_idx + 1] = g;
            out_buf[out_idx + 2] = b;
            out_idx += 3;
        }
    }
}

/// Compute hand orientation angle (radians) from wrist (p1) to middle finger base (p2).
/// Rotates so that the fingers point upwards (+y in image space is downwards).
pub fn compute_rotation_angle(wrist: [f32; 2], middle_base: [f32; 2]) -> f32 {
    let dx = middle_base[0] - wrist[0];
    let dy = middle_base[1] - wrist[1];
    // -dy because in image coordinates y increases downward
    let mut radians = PI * 0.5 - (-dy).atan2(dx);
    radians -= 2.0 * PI * ((radians + PI) / (2.0 * PI)).floor();
    radians
}

/// Transform normalized crop coordinates [0..out_dim] back to normalized full-frame coordinates [0.0..1.0].
pub fn transform_landmark_back(
    crop_x: f32,
    crop_y: f32,
    crop_z: f32,
    center: [f32; 2],
    box_size: f32,
    radians: f32,
    out_dim: f32,
    frame_w: f32,
    frame_h: f32,
) -> [f32; 3] {
    let nx = (crop_x / out_dim) - 0.5;
    let ny = (crop_y / out_dim) - 0.5;

    let scaled_x = nx * box_size;
    let scaled_y = ny * box_size;

    let (sin_r, cos_r) = radians.sin_cos();
    let rot_x = cos_r * scaled_x - sin_r * scaled_y;
    let rot_y = sin_r * scaled_x + cos_r * scaled_y;

    let full_x = (center[0] + rot_x) / frame_w;
    let full_y = (center[1] + rot_y) / frame_h;
    let full_z = (crop_z * (box_size / out_dim)) / frame_w;

    [full_x, full_y, full_z]
}

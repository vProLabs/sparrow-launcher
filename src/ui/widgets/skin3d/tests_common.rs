use super::camera::Pose;
use super::mesh::{Face, V3};

pub(crate) fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

pub(crate) fn uv_bounds(face: &Face) -> (u32, u32, u32, u32) {
    let mut min_u = f32::INFINITY;
    let mut min_v = f32::INFINITY;
    let mut max_u = f32::NEG_INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for p in &face.uv {
        min_u = min_u.min(p.u);
        min_v = min_v.min(p.v);
        max_u = max_u.max(p.u);
        max_v = max_v.max(p.v);
    }
    (min_u as u32, min_v as u32, max_u as u32, max_v as u32)
}

pub(crate) fn fill_rect(d: &mut [u8], w: u32, x0: u32, y0: u32, rw: u32, rh: u32, c: [u8; 4]) {
    for y in y0..(y0 + rh).min(64) {
        for x in x0..(x0 + rw).min(w) {
            let i = ((y * w + x) * 4) as usize;
            d[i..i + 4].copy_from_slice(&c);
        }
    }
}

pub(crate) fn pixel_at(out: &[u8], w: u32, x: i32, y: i32) -> [u8; 4] {
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    [out[i], out[i + 1], out[i + 2], out[i + 3]]
}

pub(crate) fn shaded(base: [u8; 3], shade: f32) -> [u8; 3] {
    [
        (base[0] as f32 * shade) as u8,
        (base[1] as f32 * shade) as u8,
        (base[2] as f32 * shade) as u8,
    ]
}

pub(crate) fn assert_face_center(
    out: &[u8],
    ow: u32,
    pose: &Pose,
    at: V3,
    base: [u8; 3],
    shade: f32,
    label: &str,
) {
    let (px, py, _) = pose.project(at);
    let got = pixel_at(out, ow, px.round() as i32, py.round() as i32);
    let want = shaded(base, shade);
    assert_eq!(
        [got[0], got[1], got[2]],
        want,
        "{label} at screen ({px:.1},{py:.1})"
    );
    assert_eq!(got[3], 255, "{label} must be opaque");
}

/// Distinct colors for the part faces the render tests inspect.
#[derive(Clone, Copy)]
pub(crate) struct RegionSkin {
    pub(crate) head_front: [u8; 3],
    pub(crate) head_back: [u8; 3],
    pub(crate) head_x0: [u8; 3],
    pub(crate) head_top: [u8; 3],
    pub(crate) body_front: [u8; 3],
    pub(crate) right_leg_front: [u8; 3],
    pub(crate) left_leg_front: [u8; 3],
    pub(crate) right_arm_front: [u8; 3],
    pub(crate) left_arm_front: [u8; 3],
}

pub(crate) const REGION: RegionSkin = RegionSkin {
    head_front: [240, 32, 32],
    head_back: [5, 7, 9],
    head_x0: [160, 80, 32],
    head_top: [32, 240, 32],
    body_front: [32, 32, 240],
    right_leg_front: [224, 224, 32],
    left_leg_front: [32, 208, 208],
    right_arm_front: [224, 32, 224],
    left_arm_front: [255, 128, 16],
};

/// 64x64 atlas with distinct colors on base faces we check. Overlay regions
/// are left transparent so outer-layer rendering does not obscure base tests.
pub(crate) fn region_skin(s: &RegionSkin) -> Vec<u8> {
    let mut rgba = vec![0u8; 64 * 64 * 4];
    fill_rect(&mut rgba, 64, 0, 0, 64, 64, [10, 10, 10, 255]);
    // Clear overlay UV regions to transparent.
    for (x, y, w, h) in [
        (32u32, 0u32, 32u32, 16u32), // hat
        (16, 32, 24, 16),            // jacket
        (40, 32, 16, 16),            // right sleeve
        (48, 48, 16, 16),            // left sleeve
        (0, 32, 16, 16),             // right pants
        (0, 48, 16, 16),             // left pants
    ] {
        fill_rect(&mut rgba, 64, x, y, w, h, [0, 0, 0, 0]);
    }
    // Head net: front (8,8), back (24,8), right side (0,8), left side (16,8),
    // top (8,0), bottom (16,0).
    fill_rect(
        &mut rgba,
        64,
        8,
        8,
        8,
        8,
        [s.head_front[0], s.head_front[1], s.head_front[2], 255],
    );
    fill_rect(
        &mut rgba,
        64,
        24,
        8,
        8,
        8,
        [s.head_back[0], s.head_back[1], s.head_back[2], 255],
    );
    fill_rect(
        &mut rgba,
        64,
        0,
        8,
        8,
        8,
        [s.head_x0[0], s.head_x0[1], s.head_x0[2], 255],
    );
    fill_rect(&mut rgba, 64, 16, 8, 8, 8, [240, 144, 32, 255]);
    fill_rect(
        &mut rgba,
        64,
        8,
        0,
        8,
        8,
        [s.head_top[0], s.head_top[1], s.head_top[2], 255],
    );
    fill_rect(&mut rgba, 64, 16, 0, 8, 8, [16, 96, 16, 255]);
    // Torso and limb fronts.
    fill_rect(
        &mut rgba,
        64,
        20,
        20,
        8,
        12,
        [s.body_front[0], s.body_front[1], s.body_front[2], 255],
    );
    fill_rect(
        &mut rgba,
        64,
        4,
        20,
        4,
        12,
        [
            s.right_leg_front[0],
            s.right_leg_front[1],
            s.right_leg_front[2],
            255,
        ],
    );
    fill_rect(
        &mut rgba,
        64,
        20,
        52,
        4,
        12,
        [
            s.left_leg_front[0],
            s.left_leg_front[1],
            s.left_leg_front[2],
            255,
        ],
    );
    fill_rect(
        &mut rgba,
        64,
        44,
        20,
        4,
        12,
        [
            s.right_arm_front[0],
            s.right_arm_front[1],
            s.right_arm_front[2],
            255,
        ],
    );
    fill_rect(
        &mut rgba,
        64,
        36,
        52,
        4,
        12,
        [
            s.left_arm_front[0],
            s.left_arm_front[1],
            s.left_arm_front[2],
            255,
        ],
    );
    rgba
}

/// Legacy 64x32 skin whose leg/arm fronts are vertical gradients, so a
/// row-31 clamp (the pre-conversion bug) is observable.
pub(crate) fn legacy_gradient_skin() -> Vec<u8> {
    let mut d = vec![0u8; 64 * 32 * 4];
    fill_rect(&mut d, 64, 8, 8, 8, 8, [240, 0, 0, 255]); // head front
    fill_rect(&mut d, 64, 20, 20, 8, 12, [0, 0, 240, 255]); // body front
    for row in 0..12u32 {
        let leg = [220, 20 + row as u8 * 18, 0, 255];
        let arm = [0, 30 + row as u8 * 18, 220, 255];
        fill_rect(&mut d, 64, 4, 20 + row, 4, 1, leg);
        fill_rect(&mut d, 64, 44, 20 + row, 4, 1, arm);
    }
    d
}

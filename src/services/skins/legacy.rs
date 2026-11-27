use super::LEGACY_H;

/// Convert a legacy 64x32 RGBA8 skin to the modern 64x64 layout.
///
/// The legacy atlas is the top half of the modern one: head at (0,0), body at
/// (16,16), right arm at (40,16), right leg at (0,16). The left arm and left
/// leg did not exist in the legacy format; they are rebuilt as per-face
/// horizontal mirrors of the right limbs. Regions that only exist in the
/// modern format (second-layer overlays, unused columns) stay transparent.
pub fn convert_legacy_skin_64x32(src: &[u8]) -> Option<Vec<u8>> {
    const W: usize = 64;
    const H: usize = 64;
    const STRIDE: usize = W * 4;

    if src.len() < W * LEGACY_H as usize * 4 {
        return None;
    }
    let mut dst = vec![0u8; W * H * 4];
    // Head net (0,0)-(32,16) already sits at its modern coordinates. The
    // remaining columns of these rows are the modern hat overlay, absent here.
    for row in 0..16 {
        let start = row * STRIDE;
        dst[start..start + 32 * 4].copy_from_slice(&src[start..start + 32 * 4]);
    }
    // Right leg, body, and right arm row (0,16)-(56,32) is shared by both formats.
    for row in 16..32 {
        let start = row * STRIDE;
        dst[start..start + 56 * 4].copy_from_slice(&src[start..start + 56 * 4]);
    }
    // Left leg: mirror every face of the right leg into the modern atlas.
    mirror_face(&mut dst, src, 4, 16, 4, 4, 20, 48); // top
    mirror_face(&mut dst, src, 8, 16, 4, 4, 24, 48); // bottom
    mirror_face(&mut dst, src, 0, 20, 4, 12, 24, 52); // outer (character's right)
    mirror_face(&mut dst, src, 4, 20, 4, 12, 20, 52); // front
    mirror_face(&mut dst, src, 8, 20, 4, 12, 16, 52); // inner (character's left)
    mirror_face(&mut dst, src, 12, 20, 4, 12, 28, 52); // back
                                                       // Left arm: same per-face mirroring of the right arm.
    mirror_face(&mut dst, src, 44, 16, 4, 4, 36, 48); // top
    mirror_face(&mut dst, src, 48, 16, 4, 4, 40, 48); // bottom
    mirror_face(&mut dst, src, 40, 20, 4, 12, 40, 52); // outer (character's right)
    mirror_face(&mut dst, src, 44, 20, 4, 12, 36, 52); // front
    mirror_face(&mut dst, src, 48, 20, 4, 12, 32, 52); // inner (character's left)
    mirror_face(&mut dst, src, 52, 20, 4, 12, 44, 52); // back
    Some(dst)
}

/// Copy a rectangular face from one atlas position to another, flipping it
/// horizontally so left-limb faces read correctly on mirrored geometry.
#[allow(clippy::too_many_arguments)]
fn mirror_face(
    dst: &mut [u8],
    src: &[u8],
    sx: usize,
    sy: usize,
    w: usize,
    h: usize,
    dx: usize,
    dy: usize,
) {
    const STRIDE: usize = 64 * 4;
    debug_assert!(sx + w <= 64 && dx + w <= 64);
    debug_assert!(sy + h <= 32 && dy + h <= 64);
    for row in 0..h {
        let srow = (sy + row) * STRIDE;
        let drow = (dy + row) * STRIDE;
        for col in 0..w {
            let si = srow + (sx + col) * 4;
            let di = drow + (dx + w - 1 - col) * 4;
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

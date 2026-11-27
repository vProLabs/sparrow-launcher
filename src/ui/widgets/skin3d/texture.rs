/// Canonical modern skin atlas dimensions. Every source texture is expanded
/// once to this space so the per-pixel loop has no scaling or elision logic.
pub(crate) const ATLAS: usize = 64;
pub(crate) const ATLAS_BYTES: usize = ATLAS * ATLAS * 4;

/// A 64x64 RGBA atlas with nearest-neighbor scaling already applied.
pub(crate) struct SkinTex {
    pub(crate) px: Option<Vec<u8>>,
}

impl SkinTex {
    pub(crate) fn new(data: Option<&[u8]>, w: u32, h: u32) -> Self {
        let px = data.and_then(|src| {
            if w == 0 || h == 0 {
                return None;
            }
            let need = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
            if src.len() < need {
                return None;
            }
            let mut atlas = vec![0u8; ATLAS_BYTES];
            let (w, h) = (w as usize, h as usize);
            for v in 0..ATLAS {
                let sy = v * h / ATLAS;
                let drow = v * ATLAS * 4;
                for u in 0..ATLAS {
                    let sx = u * w / ATLAS;
                    let si = (sy * w + sx) * 4;
                    let di = drow + u * 4;
                    atlas[di..di + 4].copy_from_slice(&src[si..si + 4]);
                }
            }
            Some(atlas)
        });
        Self { px }
    }
}

pub(crate) fn default_color(u: i32, v: i32) -> [u8; 4] {
    // simple Steve-ish fallback
    let _ = (u, v);
    [180, 140, 110, 255]
}

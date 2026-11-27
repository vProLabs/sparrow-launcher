use crate::domain::errors::{AppError, AppResult};
use std::path::Path;

use super::{LEGACY_H, LEGACY_W, MAX_SKIN_BYTES, MAX_SKIN_DIM, SKIN_H, SKIN_W, SUPPORTED_SIZES};

/// Decode a PNG skin into tightly packed RGBA8.
///
/// Legacy 64x32 skins are returned converted as a modern 64x64 atlas.
pub fn load_skin_file(path: &Path) -> AppResult<(Vec<u8>, u32, u32)> {
    let meta = std::fs::metadata(path)?;
    if meta.len() > MAX_SKIN_BYTES {
        return Err(AppError::Integrity(format!(
            "skin texture is too large ({} bytes): {}",
            meta.len(),
            path.display()
        )));
    }
    let file = std::fs::File::open(path)?;
    decode_skin_png(file)
}

pub fn decode_skin_png<R: std::io::Read + std::io::Seek>(
    reader: R,
) -> AppResult<(Vec<u8>, u32, u32)> {
    let mut decoder = png::Decoder::new(std::io::BufReader::new(reader));
    // Expand palette/bit-depth variants to 8-bit RGB(A) so the match below is small.
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut png_reader = decoder
        .read_info()
        .map_err(|e| AppError::Integrity(format!("invalid skin PNG: {e}")))?;
    let (w, h) = {
        let info = png_reader.info();
        (info.width, info.height)
    };
    if w == 0 || h == 0 {
        return Err(AppError::Integrity("skin PNG has zero dimensions".into()));
    }
    if w > MAX_SKIN_DIM || h > MAX_SKIN_DIM {
        return Err(AppError::Integrity(format!(
            "skin PNG is too large: {w}x{h} (max {MAX_SKIN_DIM})"
        )));
    }
    let legacy = (w, h) == (LEGACY_W, LEGACY_H);
    let hd_square = w == h && matches!(w, 64 | 128 | 256 | 512);
    if !legacy && !hd_square {
        return Err(AppError::Integrity(format!(
            "unsupported skin size {w}x{h} (supported: {SUPPORTED_SIZES})"
        )));
    }
    let size = png_reader
        .output_buffer_size()
        .ok_or_else(|| AppError::Integrity("skin PNG output is too large".into()))?;
    let mut buf = vec![0u8; size];
    let info = png_reader
        .next_frame(&mut buf)
        .map_err(|e| AppError::Integrity(format!("skin PNG decode failed: {e}")))?;
    let data = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for px in data.as_chunks::<3>().0 {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for px in data.as_chunks::<2>().0 {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for &g in data {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => {
            return Err(AppError::Integrity(
                "skin PNG indexed color was not normalized".into(),
            ))
        }
    };
    if rgba.len() != (w * h * 4) as usize {
        return Err(AppError::Integrity(
            "skin PNG produced unexpected data".into(),
        ));
    }
    if legacy {
        let converted = super::legacy::convert_legacy_skin_64x32(&rgba).ok_or_else(|| {
            AppError::Integrity("legacy 64x32 skin could not be converted".into())
        })?;
        return Ok((converted, SKIN_W, SKIN_H));
    }
    Ok((rgba, w, h))
}

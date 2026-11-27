//! Minimal native 3D Minecraft skin renderer (MVP).
//! Not the XMCL skinview3d JS library; a native Rust/WindUI-compatible renderer.
//! Renders a static pose to RGBA for Element::image_rgba.

mod camera;
mod mesh;
mod raster;
mod steve;
mod texture;

#[cfg(test)]
mod tests_common;
#[cfg(test)]
mod tests_legacy;
#[cfg(test)]
mod tests_mesh;
#[cfg(test)]
mod tests_overlay;
#[cfg(test)]
mod tests_render;

pub use steve::default_steve_rgba;

use camera::Pose;
use mesh::{head_parts, model_parts};
use raster::draw_part;
use texture::SkinTex;

/// Normalize a skin texture to the modern 64x64 atlas before rendering.
///
/// Direct callers may still hand us a legacy texture; the decoder already
/// converts 64x32, but normalize here too so the widget cannot smear it.
fn with_normalized_skin<R>(
    skin_rgba: Option<&[u8]>,
    skin_w: u32,
    skin_h: u32,
    render: impl FnOnce(Option<&[u8]>, u32, u32) -> R,
) -> R {
    let converted = if (skin_w, skin_h) == (64, 32) {
        skin_rgba.and_then(crate::services::skins::convert_legacy_skin_64x32)
    } else {
        None
    };
    match converted.as_deref() {
        Some(px) => render(Some(px), 64, 64),
        None => render(skin_rgba, skin_w, skin_h),
    }
}

pub fn render_skin_rgba(
    skin_rgba: Option<&[u8]>,
    skin_w: u32,
    skin_h: u32,
    out_w: u32,
    out_h: u32,
) -> Vec<u8> {
    with_normalized_skin(skin_rgba, skin_w, skin_h, |skin_rgba, skin_w, skin_h| {
        let mut buf = vec![0u8; (out_w * out_h * 4) as usize];
        let mut zbuf = vec![f32::INFINITY; (out_w * out_h) as usize];
        // Background stays transparent: the buffers above are zero-initialized.

        let skin = SkinTex::new(skin_rgba, skin_w, skin_h);
        let pose = Pose::for_output(out_w, out_h);

        // Base + overlay (hat/jacket/sleeves/pants). Overlays are slightly inflated
        // and drawn after base so transparent regions reveal the base layer.
        let (base, overlay) = model_parts();
        for part in &base {
            draw_part(part, &skin, &pose, out_w, out_h, &mut buf, &mut zbuf);
        }
        for part in &overlay {
            draw_part(part, &skin, &pose, out_w, out_h, &mut buf, &mut zbuf);
        }
        buf
    })
}

/// Render only the head and its hat overlay, framed for a small avatar.
///
/// Used by the header account chip: the hat layer is drawn with the same
/// inflated cube and alpha blending as the full-body preview, so accessories
/// stay visible at 32-64 px.
pub fn render_head_rgba(
    skin_rgba: Option<&[u8]>,
    skin_w: u32,
    skin_h: u32,
    out_w: u32,
    out_h: u32,
) -> Vec<u8> {
    with_normalized_skin(skin_rgba, skin_w, skin_h, |skin_rgba, skin_w, skin_h| {
        let mut buf = vec![0u8; (out_w * out_h * 4) as usize];
        let mut zbuf = vec![f32::INFINITY; (out_w * out_h) as usize];

        let skin = SkinTex::new(skin_rgba, skin_w, skin_h);
        let pose = Pose::for_head(out_w, out_h);
        let (base, overlay) = head_parts();
        for part in &base {
            draw_part(part, &skin, &pose, out_w, out_h, &mut buf, &mut zbuf);
        }
        for part in &overlay {
            draw_part(part, &skin, &pose, out_w, out_h, &mut buf, &mut zbuf);
        }
        buf
    })
}

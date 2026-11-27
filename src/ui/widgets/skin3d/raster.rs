use super::camera::Pose;
use super::mesh::{Part, V2};
use super::texture::{default_color, SkinTex, ATLAS};

pub(crate) fn draw_part(
    part: &Part,
    skin: &SkinTex,
    pose: &Pose,
    ow: u32,
    oh: u32,
    buf: &mut [u8],
    zbuf: &mut [f32],
) {
    for face in &part.faces {
        let mut pts = [(0f32, 0f32, 0f32); 4];
        for i in 0..4 {
            pts[i] = pose.project(face.p[i]);
        }
        raster_face(&pts, &face.uv, face.shade, skin, ow, oh, buf, zbuf);
    }
}

/// Rasterize one rectangular skin face.
///
/// The projection is affine (orthographic rotation, no perspective divide), so
/// a rectangle projects to a parallelogram `p0, p1, p2, p3` with
/// `p1 = p0 + a`, `p3 = p0 + b`, `p2 = p0 + a + b`. For each scanline the two
/// normalized parallelogram coordinates give an exact x span, so the inner loop
/// touches no pixel outside the face. UV and depth are linear in screen space
/// and advance by a constant step per pixel. Visible faces have positive
/// `a x b` in screen space (y grows downward), which doubles as the backface
/// test.
#[allow(clippy::too_many_arguments)]
pub(crate) fn raster_face(
    pts: &[(f32, f32, f32); 4],
    uvs: &[V2; 4],
    shade: f32,
    skin: &SkinTex,
    ow: u32,
    oh: u32,
    buf: &mut [u8],
    zbuf: &mut [f32],
) {
    let (p0x, p0y, p0z) = pts[0];
    let ax = pts[1].0 - p0x;
    let ay = pts[1].1 - p0y;
    let bx = pts[3].0 - p0x;
    let by = pts[3].1 - p0y;
    let den = ax * by - ay * bx;
    // Backface cull. Side faces are edge-on at yaw=0 and are skipped here.
    if den <= 1e-6 {
        return;
    }
    let inv_den = 1.0 / den;
    let dz_a = pts[1].2 - p0z;
    let dz_b = pts[3].2 - p0z;

    let miny = pts.iter().map(|p| p.1.floor() as i32).min().unwrap().max(0);
    let maxy = pts
        .iter()
        .map(|p| p.1.ceil() as i32)
        .max()
        .unwrap()
        .min(oh as i32 - 1);
    if miny > maxy {
        return;
    }

    let (u0, v0) = (uvs[0].u, uvs[0].v);
    let du_a = uvs[1].u - u0;
    let dv_a = uvs[1].v - v0;
    let du_b = uvs[3].u - u0;
    let dv_b = uvs[3].v - v0;
    let du_dx = (by * du_a - ay * du_b) * inv_den;
    let dv_dx = (by * dv_a - ay * dv_b) * inv_den;
    let dz_dx = (by * dz_a - ay * dz_b) * inv_den;
    // Keep edge pixels inside their own atlas rectangle: floor() at exactly the
    // shared boundary would otherwise sample the neighbouring face.
    let u_lo = u0.floor() as i32;
    let u_hi = (uvs[2].u - 1e-3).floor() as i32;
    let v_lo = v0.floor() as i32;
    let v_hi = (uvs[2].v - 1e-3).floor() as i32;
    // The atlas is already normalized to 64x64, so a direct lookup is safe once
    // the interpolated UV is clamped into this face's rectangle.
    let atlas = skin.px.as_deref();
    // Shading maps a channel through the same curve, so one LUT per face.
    let mut shade_lut = [0u8; 256];
    for (i, out) in shade_lut.iter_mut().enumerate() {
        *out = ((i as f32) * shade).min(255.0) as u8;
    }

    for y in miny..=maxy {
        let row = y as usize * ow as usize;
        let dy = y as f32 + 0.5 - p0y;
        // s = (dx*by - dy*bx)/den must be in [0,1]: that bounds dx linearly.
        let (mut dx_lo, mut dx_hi) = if by.abs() > 1e-6 {
            let a = dy * bx / by;
            let b = (den + dy * bx) / by;
            (a.min(b), a.max(b))
        } else if dy * bx > 0.0 || -dy * bx > den {
            continue;
        } else {
            (f32::NEG_INFINITY, f32::INFINITY)
        };
        // t = (ax*dy - ay*dx)/den must be in [0,1]: another linear dx bound.
        if ay.abs() > 1e-6 {
            let a = ax * dy / ay;
            let b = (ax * dy - den) / ay;
            dx_lo = dx_lo.max(a.min(b));
            dx_hi = dx_hi.min(a.max(b));
        } else if ax * dy < 0.0 || ax * dy > den {
            continue;
        }
        if dx_lo > dx_hi {
            continue;
        }
        // Pixel centres are at x+0.5; the epsilon keeps boundary pixels in.
        let x0 = ((dx_lo + p0x - 0.5 - 1e-4).ceil() as i32).max(0);
        let x1 = ((dx_hi + p0x - 0.5 + 1e-4).floor() as i32).min(ow as i32 - 1);
        if x0 > x1 {
            continue;
        }

        let dx = x0 as f32 + 0.5 - p0x;
        let s = (dx * by - dy * bx) * inv_den;
        let t = (ax * dy - ay * dx) * inv_den;
        let mut u = u0 + s * du_a + t * du_b;
        let mut v = v0 + s * dv_a + t * dv_b;
        let mut z = p0z + s * dz_a + t * dz_b;
        for x in x0..=x1 {
            let idx = row + x as usize;
            if z < zbuf[idx] {
                let ui = (u as i32).clamp(u_lo, u_hi) as usize;
                let vi = (v as i32).clamp(v_lo, v_hi) as usize;
                let c = match atlas {
                    Some(px) => {
                        let i = (vi * ATLAS + ui) * 4;
                        [px[i], px[i + 1], px[i + 2], px[i + 3]]
                    }
                    None => default_color(ui as i32, vi as i32),
                };
                if c[3] >= 10 {
                    let bi = idx * 4;
                    let sr = shade_lut[c[0] as usize] as f32;
                    let sg = shade_lut[c[1] as usize] as f32;
                    let sb = shade_lut[c[2] as usize] as f32;
                    if c[3] >= 250 {
                        zbuf[idx] = z;
                        buf[bi] = sr as u8;
                        buf[bi + 1] = sg as u8;
                        buf[bi + 2] = sb as u8;
                        buf[bi + 3] = 255;
                    } else {
                        // Semi-transparent overlay: blend over existing pixel, keep
                        // depth buffer unchanged so farther opaque geometry stays visible.
                        let sa = c[3] as f32 / 255.0;
                        let da = buf[bi + 3] as f32 / 255.0;
                        let out_a = sa + da * (1.0 - sa);
                        if out_a > 0.0 {
                            buf[bi] = ((sr * sa + buf[bi] as f32 * da * (1.0 - sa)) / out_a)
                                .round()
                                .min(255.0) as u8;
                            buf[bi + 1] = ((sg * sa + buf[bi + 1] as f32 * da * (1.0 - sa)) / out_a)
                                .round()
                                .min(255.0) as u8;
                            buf[bi + 2] = ((sb * sa + buf[bi + 2] as f32 * da * (1.0 - sa)) / out_a)
                                .round()
                                .min(255.0) as u8;
                            buf[bi + 3] = (out_a * 255.0).round().min(255.0) as u8;
                        }
                    }
                }
            }
            u += du_dx;
            v += dv_dx;
            z += dz_dx;
        }
    }
}

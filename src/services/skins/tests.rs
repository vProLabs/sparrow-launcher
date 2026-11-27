use super::*;
use std::io::Cursor;

fn rgba_png_data(w: u32, h: u32, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(data).unwrap();
    }
    out
}

fn rgba_png(w: u32, h: u32, pixel: [u8; 4]) -> Vec<u8> {
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..(w * h) {
        data.extend_from_slice(&pixel);
    }
    rgba_png_data(w, h, &data)
}

fn set_px(d: &mut [u8], w: u32, x: u32, y: u32, c: [u8; 4]) {
    let i = ((y * w + x) * 4) as usize;
    d[i..i + 4].copy_from_slice(&c);
}

fn get_px(d: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [d[i], d[i + 1], d[i + 2], d[i + 3]]
}

fn fill_rect(d: &mut [u8], w: u32, x0: u32, y0: u32, rw: u32, rh: u32, c: [u8; 4]) {
    for y in y0..(y0 + rh) {
        for x in x0..(x0 + rw) {
            set_px(d, w, x, y, c);
        }
    }
}

/// Legacy skin with recognizable, asymmetric colors on the right limbs.
fn legacy_skin() -> Vec<u8> {
    let (w, h) = (64u32, 32u32);
    let mut d = vec![0u8; (w * h * 4) as usize];
    // Semi-transparent pixel in the head net: alpha must survive conversion.
    set_px(&mut d, w, 0, 0, [9, 8, 7, 77]);
    fill_rect(&mut d, w, 8, 8, 8, 8, [240, 0, 0, 255]); // head front
    fill_rect(&mut d, w, 20, 20, 8, 12, [0, 0, 240, 255]); // body front
    for row in 0..12u32 {
        let leg = [200, 40 + row as u8 * 10, 0, 255];
        fill_rect(&mut d, w, 4, 20 + row, 4, 1, leg);
        let arm = [0, 30 + row as u8 * 18, 220, 255];
        fill_rect(&mut d, w, 44, 20 + row, 4, 1, arm);
    }
    d
}

#[test]
fn decodes_rgba_skin_at_reference_size() {
    let bytes = rgba_png(64, 64, [10, 20, 30, 255]);
    let (rgba, w, h) = decode_skin_png(Cursor::new(bytes)).unwrap();
    assert_eq!((w, h), (64, 64));
    assert_eq!(rgba.len(), 64 * 64 * 4);
    assert_eq!(&rgba[..4], &[10, 20, 30, 255]);
}

#[test]
fn decodes_hd_skin_sizes_and_preserves_alpha() {
    for size in [128u32, 256, 512] {
        let bytes = rgba_png(size, size, [1, 2, 3, 128]);
        let (rgba, w, h) = decode_skin_png(Cursor::new(bytes)).unwrap();
        assert_eq!((w, h), (size, size));
        assert_eq!(rgba.len() as u32, size * size * 4);
        assert_eq!(&rgba[..4], &[1, 2, 3, 128]);
    }
}

#[test]
fn decodes_legacy_64x32_as_modern_64x64() {
    let legacy = legacy_skin();
    let bytes = rgba_png_data(64, 32, &legacy);
    let (out, w, h) = decode_skin_png(Cursor::new(bytes)).unwrap();
    assert_eq!((w, h), (64, 64));
    assert_eq!(out.len(), 64 * 64 * 4);
    // Shared regions are unchanged.
    assert_eq!(get_px(&out, 64, 12, 12), [240, 0, 0, 255]);
    assert_eq!(get_px(&out, 64, 24, 24), [0, 0, 240, 255]);
    assert_eq!(get_px(&out, 64, 0, 0), [9, 8, 7, 77]);
    // The left limbs exist and are populated, not transparent. The left leg
    // front is the mirrored right leg front (row 1 of that gradient).
    assert_eq!(get_px(&out, 64, 21, 53), [200, 50, 0, 255]);
}

#[test]
fn converts_legacy_64x32_to_modern_atlas() {
    let src = legacy_skin();
    let dst = convert_legacy_skin_64x32(&src).expect("legacy conversion must succeed");
    assert_eq!(dst.len(), 64 * 64 * 4);
    assert_eq!(get_px(&dst, 64, 12, 12), [240, 0, 0, 255]);
    assert_eq!(get_px(&dst, 64, 24, 24), [0, 0, 240, 255]);
    assert_eq!(get_px(&dst, 64, 5, 20), [200, 40, 0, 255]);
    assert_eq!(get_px(&dst, 64, 5, 31), [200, 150, 0, 255]);
    // Left leg front is an exact horizontal mirror of the right leg front.
    for row in 0..12u32 {
        for col in 0..4u32 {
            assert_eq!(
                get_px(&dst, 64, 20 + col, 52 + row),
                get_px(&src, 64, 4 + (3 - col), 20 + row)
            );
            assert_eq!(
                get_px(&dst, 64, 36 + col, 52 + row),
                get_px(&src, 64, 44 + (3 - col), 20 + row)
            );
        }
    }
    // Modern-only regions are transparent.
    for (x, y) in [
        (40u32, 0u32),
        (63, 15),
        (20, 32),
        (63, 32),
        (0, 48),
        (48, 48),
    ] {
        assert_eq!(
            get_px(&dst, 64, x, y),
            [0, 0, 0, 0],
            "({x},{y}) must stay transparent"
        );
    }
    assert!(convert_legacy_skin_64x32(&src[..64]).is_none());
}

#[test]
fn legacy_left_limbs_mirror_every_face() {
    let (w, h) = (64u32, 32u32);
    let mut src = vec![0u8; (w * h * 4) as usize];
    let leg_faces = [
        (4u32, 16u32, 4u32, 4u32, 11u8), // top
        (8, 16, 4, 4, 12),               // bottom
        (0, 20, 4, 12, 13),              // outer
        (4, 20, 4, 12, 14),              // front
        (8, 20, 4, 12, 15),              // inner
        (12, 20, 4, 12, 16),             // back
    ];
    let arm_faces = [
        (44u32, 16u32, 4u32, 4u32, 21u8),
        (48, 16, 4, 4, 22),
        (40, 20, 4, 12, 23),
        (44, 20, 4, 12, 24),
        (48, 20, 4, 12, 25),
        (52, 20, 4, 12, 26),
    ];
    for (x, y, rw, rh, tag) in leg_faces.iter().chain(arm_faces.iter()) {
        fill_rect(&mut src, w, *x, *y, *rw, *rh, [*tag, 0, 0, 255]);
    }
    let dst = convert_legacy_skin_64x32(&src).unwrap();
    let at = |x: u32, y: u32| get_px(&dst, 64, x, y);
    // Right limbs are copied verbatim.
    assert_eq!(at(5, 21), [14, 0, 0, 255]);
    assert_eq!(at(45, 21), [24, 0, 0, 255]);
    // Left leg faces: top/bottom mirrored, then outer/front/inner/back.
    assert_eq!(at(22, 50), [11, 0, 0, 255]);
    assert_eq!(at(26, 50), [12, 0, 0, 255]);
    assert_eq!(at(26, 58), [13, 0, 0, 255]);
    assert_eq!(at(22, 58), [14, 0, 0, 255]);
    assert_eq!(at(18, 58), [15, 0, 0, 255]);
    assert_eq!(at(30, 58), [16, 0, 0, 255]);
    // Left arm faces.
    assert_eq!(at(38, 50), [21, 0, 0, 255]);
    assert_eq!(at(42, 50), [22, 0, 0, 255]);
    assert_eq!(at(42, 58), [23, 0, 0, 255]);
    assert_eq!(at(38, 58), [24, 0, 0, 255]);
    assert_eq!(at(34, 58), [25, 0, 0, 255]);
    assert_eq!(at(46, 58), [26, 0, 0, 255]);
    // The body atlas region was not overwritten by limb copies.
    assert_eq!(at(20, 20), [0, 0, 0, 0]);
}

#[test]
fn rejects_unsupported_skin_sizes() {
    for (w, h) in [(64, 128), (32, 32), (128, 64), (192, 192), (512, 256)] {
        let bytes = rgba_png(w, h, [0, 0, 0, 255]);
        let err = decode_skin_png(Cursor::new(bytes)).unwrap_err().to_string();
        assert!(
            err.contains("unsupported skin size"),
            "{w}x{h} produced: {err}"
        );
    }
}

#[test]
fn rejects_oversized_dimensions_without_decoding() {
    let bytes = rgba_png(MAX_SKIN_DIM + 1, 4, [0, 0, 0, 255]);
    assert!(decode_skin_png(Cursor::new(bytes)).is_err());
}

#[test]
fn rejects_garbage() {
    assert!(decode_skin_png(Cursor::new(b"not a png".to_vec())).is_err());
}

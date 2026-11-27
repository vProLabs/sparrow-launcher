use super::camera::Pose;
use super::steve::default_steve_rgba;
use super::tests_common::{assert_face_center, fill_rect, region_skin, shaded, v3, REGION};

#[test]
fn default_skin_renders_visible_pixels() {
    let (skin, w, h) = default_steve_rgba();
    let out = super::render_skin_rgba(Some(&skin), w, h, 240, 320);
    assert_eq!(out.len(), 240 * 320 * 4);
    let opaque = out.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
    assert!(
        opaque > 2_000,
        "expected a visible model, got {opaque} opaque pixels"
    );
}

#[test]
fn overlay_layers_render_over_base_and_respect_transparency() {
    let mut rgba = vec![0u8; 64 * 64 * 4];
    // Base: opaque red head front, body, limbs.
    fill_rect(&mut rgba, 64, 8, 8, 8, 8, [200, 0, 0, 255]); // head front
    fill_rect(&mut rgba, 64, 20, 20, 8, 12, [0, 0, 200, 255]); // body front
    fill_rect(&mut rgba, 64, 44, 20, 4, 12, [0, 200, 0, 255]); // right arm front
    fill_rect(&mut rgba, 64, 36, 52, 4, 12, [200, 200, 0, 255]); // left arm front
    fill_rect(&mut rgba, 64, 4, 20, 4, 12, [200, 0, 200, 255]); // right leg front
    fill_rect(&mut rgba, 64, 20, 52, 4, 12, [0, 200, 200, 255]); // left leg front

    // Overlays: opaque hat front and jacket front; sleeves/pants transparent.
    fill_rect(&mut rgba, 64, 40, 8, 8, 8, [255, 255, 255, 255]); // hat front
    fill_rect(&mut rgba, 64, 20, 36, 8, 12, [20, 20, 20, 255]); // jacket front
                                                                // sleeve/pants overlay UV regions intentionally left transparent

    let out = super::render_skin_rgba(Some(&rgba), 64, 64, 240, 320);
    let pose = Pose::for_output(240, 320);

    // Hat overlays head front.
    assert_face_center(
        &out,
        240,
        &pose,
        v3(0., 28., 4.5),
        [255, 255, 255],
        0.95,
        "hat front",
    );
    // Jacket overlays body front.
    assert_face_center(
        &out,
        240,
        &pose,
        v3(0., 18., 2.25),
        [20, 20, 20],
        0.95,
        "jacket front",
    );
    // Transparent sleeve/pants overlay leaves base visible at base-face center.
    assert_face_center(
        &out,
        240,
        &pose,
        v3(-6., 18.5, 2.0),
        [0, 200, 0],
        0.95,
        "right arm base through transparent sleeve",
    );
    assert_face_center(
        &out,
        240,
        &pose,
        v3(-2., 6.5, 2.0),
        [200, 0, 200],
        0.95,
        "right leg base through transparent pants",
    );
}

#[test]
fn head_render_frames_head_and_draws_hat_overlay() {
    let mut rgba = region_skin(&REGION);
    // Opaque white hat front; the rest of the hat stays transparent.
    fill_rect(&mut rgba, 64, 40, 8, 8, 8, [255, 255, 255, 255]);

    let out = super::render_head_rgba(Some(&rgba), 64, 64, 64, 64);
    assert_eq!(out.len(), 64 * 64 * 4);
    let pose = Pose::for_head(64, 64);

    // The hat layer covers the head front.
    assert_face_center(
        &out,
        64,
        &pose,
        v3(0., 28., 4.5),
        [255, 255, 255],
        0.95,
        "hat front",
    );
    // Transparent hat sides reveal the base head.
    assert_face_center(
        &out,
        64,
        &pose,
        v3(-4., 28., 0.),
        REGION.head_x0,
        0.85,
        "head side through transparent hat",
    );
    assert_eq!(out[3], 0, "background must stay transparent");

    // No body part may be drawn in a head-only render.
    let body = shaded(REGION.body_front, 0.95);
    assert!(
        !out.as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] == 255 && p[0] == body[0] && p[1] == body[1] && p[2] == body[2]),
        "head render must not include the torso"
    );
}

#[test]
fn head_render_survives_missing_texture() {
    assert_eq!(
        super::render_head_rgba(None, 64, 64, 32, 32).len(),
        32 * 32 * 4
    );
    assert_eq!(
        super::render_head_rgba(Some(&[0u8; 4]), 64, 64, 32, 32).len(),
        32 * 32 * 4
    );
}

#[test]
fn renderer_survives_missing_and_truncated_texture() {
    assert_eq!(
        super::render_skin_rgba(None, 64, 64, 64, 64).len(),
        64 * 64 * 4
    );
    assert_eq!(
        super::render_skin_rgba(Some(&[0u8; 4]), 64, 64, 64, 64).len(),
        64 * 64 * 4
    );
    assert_eq!(super::render_skin_rgba(None, 0, 0, 8, 8).len(), 8 * 8 * 4);
}

#[test]
fn render_timing_240x320() {
    let (skin, w, h) = default_steve_rgba();
    let _ = super::render_skin_rgba(Some(&skin), w, h, 240, 320);
    let iterations = 25;
    let start = std::time::Instant::now();
    for _ in 0..iterations {
        std::hint::black_box(super::render_skin_rgba(Some(&skin), w, h, 240, 320));
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(iterations);
    eprintln!("render_skin_rgba 240x320: {ms:.3} ms/render (test profile)");
    assert!(ms < 250.0, "render is unexpectedly slow: {ms:.3} ms");
}

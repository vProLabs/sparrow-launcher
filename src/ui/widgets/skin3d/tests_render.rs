use super::camera::Pose;
use super::tests_common::{assert_face_center, region_skin, shaded, v3, REGION};

#[test]
fn renders_both_legs_arms_and_correct_face_orientation() {
    let s = REGION;
    let rgba = region_skin(&s);
    let out = super::render_skin_rgba(Some(&rgba), 64, 64, 240, 320);
    let pose = Pose::for_output(240, 320);

    // Head front (z=4) must show the face texture, not the top or back.
    assert_face_center(
        &out,
        240,
        &pose,
        v3(0., 28., 4.),
        s.head_front,
        0.95,
        "head front",
    );
    // Torso front.
    assert_face_center(
        &out,
        240,
        &pose,
        v3(0., 18., 2.),
        s.body_front,
        0.95,
        "body front",
    );
    // Both legs and both arms are visible with their own atlas regions.
    assert_face_center(
        &out,
        240,
        &pose,
        v3(-2., 6.5, 2.),
        s.right_leg_front,
        0.95,
        "right leg front",
    );
    assert_face_center(
        &out,
        240,
        &pose,
        v3(2., 6.5, 2.),
        s.left_leg_front,
        0.95,
        "left leg front",
    );
    assert_face_center(
        &out,
        240,
        &pose,
        v3(-6., 18.5, 2.),
        s.right_arm_front,
        0.95,
        "right arm front",
    );
    assert_face_center(
        &out,
        240,
        &pose,
        v3(6., 18.5, 2.),
        s.left_arm_front,
        0.95,
        "left arm front",
    );
    // Character's right side (x0) is the visible side at yaw=30 degrees.
    assert_face_center(
        &out,
        240,
        &pose,
        v3(-4., 28., 0.),
        s.head_x0,
        0.85,
        "head right side",
    );

    // The head top and back are not visible from this pose; if the front
    // sampled either of them the counts would not be zero.
    let count = |base: [u8; 3], shade: f32| {
        let want = shaded(base, shade);
        out.as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] == 255 && p[0] == want[0] && p[1] == want[1] && p[2] == want[2])
            .count()
    };
    assert_eq!(count(s.head_back, 0.75), 0, "back face must be culled");
    assert_eq!(count(s.head_top, 1.0), 0, "top face must be culled");
    assert!(
        count(s.head_front, 0.95) > 500,
        "front face should dominate the head"
    );
    let opaque = out
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] == 255)
        .count();
    assert!(opaque > 10_000, "expected a solid model, got {opaque} px");
    assert_eq!(out[3], 0, "background must stay transparent");
}

#[test]
fn hd_128_skins_scale_exactly_to_reference() {
    let s = REGION;
    let rgba = region_skin(&s);
    let mut hd = vec![0u8; 128 * 128 * 4];
    for y in 0..128u32 {
        for x in 0..128u32 {
            let si = (((y / 2) * 64 + x / 2) * 4) as usize;
            let di = ((y * 128 + x) * 4) as usize;
            hd[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
        }
    }
    let base = super::render_skin_rgba(Some(&rgba), 64, 64, 240, 320);
    let scaled = super::render_skin_rgba(Some(&hd), 128, 128, 240, 320);
    assert_eq!(base, scaled, "2x HD skin must render identically");
}

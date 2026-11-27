use super::camera::Pose;
use super::tests_common::{assert_face_center, legacy_gradient_skin, v3};

#[test]
fn legacy_64x32_renders_left_limbs_without_row_smear() {
    let legacy = legacy_gradient_skin();
    // Pass the raw 64x32 texture: the renderer must normalize it itself.
    let out = super::render_skin_rgba(Some(&legacy), 64, 32, 240, 320);
    let pose = Pose::for_output(240, 320);
    let leg_row = |row: u32| [220, 20 + row as u8 * 18, 0];
    let arm_row = |row: u32| [0, 30 + row as u8 * 18, 220];

    // Left limbs live at v >= 32 in the modern atlas; the old code clamped
    // them to legacy row 31 and they disappeared or smeared.
    assert_face_center(
        &out,
        240,
        &pose,
        v3(2., 6.5, 2.),
        leg_row(5),
        0.95,
        "left leg row 5",
    );
    assert_face_center(
        &out,
        240,
        &pose,
        v3(2., 2.5, 2.),
        leg_row(9),
        0.95,
        "left leg row 9",
    );
    assert_face_center(
        &out,
        240,
        &pose,
        v3(2., 9.5, 2.),
        leg_row(2),
        0.95,
        "left leg row 2",
    );
    assert_face_center(
        &out,
        240,
        &pose,
        v3(6., 18.5, 2.),
        arm_row(5),
        0.95,
        "left arm row 5",
    );
    // Right limbs are copied unchanged and must still be colored.
    assert_face_center(
        &out,
        240,
        &pose,
        v3(-2., 6.5, 2.),
        leg_row(5),
        0.95,
        "right leg row 5",
    );
    assert_face_center(
        &out,
        240,
        &pose,
        v3(-6., 18.5, 2.),
        arm_row(5),
        0.95,
        "right arm row 5",
    );
    assert_face_center(
        &out,
        240,
        &pose,
        v3(0., 28., 4.),
        [240, 0, 0],
        0.95,
        "head front",
    );
    assert_face_center(
        &out,
        240,
        &pose,
        v3(0., 18., 2.),
        [0, 0, 240],
        0.95,
        "body front",
    );
}

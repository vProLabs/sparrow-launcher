use super::mesh::{model_parts, V2};
use super::tests_common::uv_bounds;

// Face indices in `Part::cube`.
const FRONT: usize = 0;
const BACK: usize = 1;
const X1: usize = 2; // max x: character's left side
const X0: usize = 3; // min x: character's right side
const TOP: usize = 4;
const BOTTOM: usize = 5;

#[test]
fn face_uvs_follow_modern_skin_atlas() {
    let (base, overlay) = model_parts();
    let head = &base[0];
    assert_eq!(uv_bounds(&head.faces[FRONT]), (8, 8, 16, 16));
    assert_eq!(uv_bounds(&head.faces[BACK]), (24, 8, 32, 16));
    assert_eq!(uv_bounds(&head.faces[X1]), (16, 8, 24, 16));
    assert_eq!(uv_bounds(&head.faces[X0]), (0, 8, 8, 16));
    assert_eq!(uv_bounds(&head.faces[TOP]), (8, 0, 16, 8));
    assert_eq!(uv_bounds(&head.faces[BOTTOM]), (16, 0, 24, 8));
    assert_eq!(head.faces[FRONT].uv[0], V2 { u: 8.0, v: 8.0 });
    assert_eq!(head.faces[FRONT].uv[2], V2 { u: 16.0, v: 16.0 });

    let body = &base[1];
    assert_eq!(uv_bounds(&body.faces[FRONT]), (20, 20, 28, 32));
    assert_eq!(uv_bounds(&body.faces[BACK]), (32, 20, 40, 32));
    assert_eq!(uv_bounds(&body.faces[X1]), (28, 20, 32, 32));
    assert_eq!(uv_bounds(&body.faces[X0]), (16, 20, 20, 32));

    let (r_arm, l_arm, r_leg, l_leg) = (&base[2], &base[3], &base[4], &base[5]);
    assert_eq!(uv_bounds(&r_arm.faces[FRONT]), (44, 20, 48, 32));
    assert_eq!(uv_bounds(&r_arm.faces[BACK]), (52, 20, 56, 32));
    assert_eq!(uv_bounds(&r_arm.faces[X0]), (40, 20, 44, 32));
    assert_eq!(uv_bounds(&l_arm.faces[FRONT]), (36, 52, 40, 64));
    assert_eq!(uv_bounds(&r_leg.faces[FRONT]), (4, 20, 8, 32));
    assert_eq!(uv_bounds(&l_leg.faces[FRONT]), (20, 52, 24, 64));
    assert_eq!(uv_bounds(&l_leg.faces[BACK]), (28, 52, 32, 64));

    // Overlay layers: hat/jacket/sleeves/pants.
    let (hat, jacket, r_sleeve, l_sleeve, r_pants, l_pants) = (
        &overlay[0],
        &overlay[1],
        &overlay[2],
        &overlay[3],
        &overlay[4],
        &overlay[5],
    );
    assert_eq!(uv_bounds(&hat.faces[FRONT]), (40, 8, 48, 16));
    assert_eq!(uv_bounds(&hat.faces[TOP]), (40, 0, 48, 8));
    assert_eq!(uv_bounds(&jacket.faces[FRONT]), (20, 36, 28, 48));
    assert_eq!(uv_bounds(&r_sleeve.faces[FRONT]), (44, 36, 48, 48));
    assert_eq!(uv_bounds(&l_sleeve.faces[FRONT]), (52, 52, 56, 64));
    assert_eq!(uv_bounds(&r_pants.faces[FRONT]), (4, 36, 8, 48));
    assert_eq!(uv_bounds(&l_pants.faces[FRONT]), (4, 52, 8, 64));
}

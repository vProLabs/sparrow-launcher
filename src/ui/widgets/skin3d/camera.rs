use super::mesh::V3;

/// Camera/pose parameters for the static preview.
pub(crate) struct Pose {
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) scale: f32,
    pub(crate) cx: f32,
    pub(crate) cy: f32,
    /// Model-space Y that projects to the vertical centre of the output.
    pub(crate) origin_y: f32,
}

impl Pose {
    pub(crate) fn for_output(out_w: u32, out_h: u32) -> Self {
        Self {
            yaw: 30f32.to_radians(),
            pitch: -10f32.to_radians(),
            scale: (out_h as f32) * 0.42,
            cx: out_w as f32 * 0.5,
            cy: out_h as f32 * 0.55,
            origin_y: 16.0,
        }
    }

    /// Head-only framing: the head centre (y=28) sits in the middle of the
    /// output and the cube is scaled to fill most of it.
    pub(crate) fn for_head(out_w: u32, out_h: u32) -> Self {
        Self {
            yaw: 30f32.to_radians(),
            pitch: -10f32.to_radians(),
            scale: (out_h as f32) * 1.10,
            cx: out_w as f32 * 0.5,
            cy: out_h as f32 * 0.52,
            origin_y: 28.0,
        }
    }

    pub(crate) fn project(&self, p: V3) -> (f32, f32, f32) {
        project(
            p,
            self.yaw,
            self.pitch,
            self.scale,
            self.cx,
            self.cy,
            self.origin_y,
        )
    }
}

pub(crate) fn project(
    p: V3,
    yaw: f32,
    pitch: f32,
    scale: f32,
    cx: f32,
    cy: f32,
    origin_y: f32,
) -> (f32, f32, f32) {
    // center model around origin_y
    let x = p.x;
    let y = p.y - origin_y;
    let z = p.z;
    let (sy, cyaw) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let x1 = x * cyaw + z * sy;
    let z1 = -x * sy + z * cyaw;
    let y2 = y * cp - z1 * sp;
    let z2 = y * sp + z1 * cp;
    (cx + x1 * scale * 0.06, cy - y2 * scale * 0.06, -z2)
}

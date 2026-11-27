#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct V3 {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) z: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct V2 {
    pub(crate) u: f32,
    pub(crate) v: f32,
}

pub(crate) fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

pub(crate) struct Part {
    pub(crate) faces: [Face; 6],
}

pub(crate) struct Face {
    pub(crate) p: [V3; 4],
    pub(crate) uv: [V2; 4],
    pub(crate) shade: f32,
}

pub(crate) fn face(p: [V3; 4], uv: [V2; 4], shade: f32) -> Face {
    Face { p, uv, shade }
}

impl Part {
    pub(crate) fn cube(origin: V3, size: V3, uv: [i32; 2]) -> Self {
        Self::cube_inflated(origin, size, uv, 0.0)
    }

    pub(crate) fn cube_inflated(origin: V3, size: V3, uv: [i32; 2], inflate: f32) -> Self {
        let x0 = origin.x - inflate;
        let y0 = origin.y - inflate;
        let z0 = origin.z - inflate;
        let x1 = origin.x + size.x + inflate;
        let y1 = origin.y + size.y + inflate;
        let z1 = origin.z + size.z + inflate;
        // UVs map to the original (un-inflated) texture dimensions.
        let (sx, sy, sz) = (size.x, size.y, size.z);
        let (u0, v0) = (uv[0] as f32, uv[1] as f32);
        let faces = [
            // front (z1)
            face(
                [
                    v3(x0, y1, z1),
                    v3(x1, y1, z1),
                    v3(x1, y0, z1),
                    v3(x0, y0, z1),
                ],
                uv_rect(u0 + sz, v0 + sz, sx, sy),
                0.95,
            ),
            // back (z0)
            face(
                [
                    v3(x1, y1, z0),
                    v3(x0, y1, z0),
                    v3(x0, y0, z0),
                    v3(x1, y0, z0),
                ],
                uv_rect(u0 + sz + sx + sz, v0 + sz, sx, sy),
                0.75,
            ),
            // right in geometry terms: max x, the character's left side
            face(
                [
                    v3(x1, y1, z1),
                    v3(x1, y1, z0),
                    v3(x1, y0, z0),
                    v3(x1, y0, z1),
                ],
                uv_rect(u0 + sz + sx, v0 + sz, sz, sy),
                0.85,
            ),
            // left in geometry terms: min x, the character's right side
            face(
                [
                    v3(x0, y1, z0),
                    v3(x0, y1, z1),
                    v3(x0, y0, z1),
                    v3(x0, y0, z0),
                ],
                uv_rect(u0, v0 + sz, sz, sy),
                0.85,
            ),
            // top (y1)
            face(
                [
                    v3(x0, y1, z0),
                    v3(x1, y1, z0),
                    v3(x1, y1, z1),
                    v3(x0, y1, z1),
                ],
                uv_rect(u0 + sz, v0, sx, sz),
                1.0,
            ),
            // bottom (y0)
            face(
                [
                    v3(x0, y0, z1),
                    v3(x1, y0, z1),
                    v3(x1, y0, z0),
                    v3(x0, y0, z0),
                ],
                uv_rect(u0 + sz + sx, v0, sx, sz),
                0.65,
            ),
        ];
        Self { faces }
    }
}

pub(crate) fn uv_rect(u: f32, v: f32, w: f32, h: f32) -> [V2; 4] {
    [
        V2 { u, v },
        V2 { u: u + w, v },
        V2 { u: u + w, v: v + h },
        V2 { u, v: v + h },
    ]
}

pub(crate) fn model_parts() -> ([Part; 6], [Part; 6]) {
    let base = [
        Part::cube(v3(-4., 24., -4.), v3(8., 8., 8.), [0, 0]),
        Part::cube(v3(-4., 12., -2.), v3(8., 12., 4.), [16, 16]),
        Part::cube(v3(-8., 12., -2.), v3(4., 12., 4.), [40, 16]),
        Part::cube(v3(4., 12., -2.), v3(4., 12., 4.), [32, 48]),
        Part::cube(v3(-4., 0., -2.), v3(4., 12., 4.), [0, 16]),
        Part::cube(v3(0., 0., -2.), v3(4., 12., 4.), [16, 48]),
    ];
    // Overlay UVs: hat (32,0), jacket (16,32), right sleeve (40,32),
    // left sleeve (48,48), right pants (0,32), left pants (0,48).
    let overlay = [
        Part::cube_inflated(v3(-4., 24., -4.), v3(8., 8., 8.), [32, 0], 0.5),
        Part::cube_inflated(v3(-4., 12., -2.), v3(8., 12., 4.), [16, 32], 0.25),
        Part::cube_inflated(v3(-8., 12., -2.), v3(4., 12., 4.), [40, 32], 0.25),
        Part::cube_inflated(v3(4., 12., -2.), v3(4., 12., 4.), [48, 48], 0.25),
        Part::cube_inflated(v3(-4., 0., -2.), v3(4., 12., 4.), [0, 32], 0.25),
        Part::cube_inflated(v3(0., 0., -2.), v3(4., 12., 4.), [0, 48], 0.25),
    ];
    (base, overlay)
}

/// Head base and hat overlay only, in the same model coordinates as the body.
pub(crate) fn head_parts() -> ([Part; 1], [Part; 1]) {
    let base = [Part::cube(v3(-4., 24., -4.), v3(8., 8., 8.), [0, 0])];
    let overlay = [Part::cube_inflated(
        v3(-4., 24., -4.),
        v3(8., 8., 8.),
        [32, 0],
        0.5,
    )];
    (base, overlay)
}

# t07 - Exact spans and incremental UV beat a bbox rasterizer

- **Confidence:** MEASURED (same workload, release, `opt-level = "z"`).
- **Context:** `src/ui/widgets/skin3d.rs`.

The first working rasterizer split every rectangular face into two triangles
and tested each pixel in the triangle's bounding box with three edge functions.
At 240x320 it measured 3.0--3.6 ms in release (example and test harness). That
is not "well under a few ms".

Why it was slow: the projection is orthographic and affine, so a rectangular
face is exactly a screen-space parallelogram. The old bbox visited roughly
twice the face's pixels (rotated rectangles), and each visited pixel paid for
three edge functions plus per-pixel UV and depth interpolation.

Fix: for each scanline, intersect the row with `s in [0,1]` and `t in [0,1]`
and get the exact x span. No pixel outside the face is visited and there is no
per-pixel coverage test. UV and depth are linear in screen space, so they
advance by one add per pixel. Shading uses one 256-entry LUT per face (the
curve is identical for R, G and B) instead of three float multiplies and
clamps.

Measured result for 240x320, default Steve, 25 iterations:

- `cargo run --release --example skin_preview`: **0.79--0.81 ms/render**.
- `cargo test --release --lib ...render_timing_240x320`: 1.8--2.3 ms/render.
- Debug unit test: ~6.9 ms/render.
- Atlas canonicalization (64x64, once per render): 14--20 us.

The release example is the app-like number; the test harness is consistently
slower for the same code. Keep the atlas at 64x64 so sampling needs no scaling
math. Do not put `f32::clamp` back in the pixel loop; clamp the integer texel
index to the face rectangle instead.

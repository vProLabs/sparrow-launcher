# t11 - Element::image_rgba re-uploads the texture on every build

- **Confidence:** HIGH (windui source at `a7d97bf`; not isolated in a benchmark).
- **Believed:** passing cached pixels to `Element::image_rgba` is cheap because the bytes are already in memory.
- **Actual:** `Element::image_rgba` calls `Image::from_rgba`, which copies the byte slice and premultiplies every pixel, producing a new `Pixmap` and a new `cache_id` (`windui/src/render/image.rs:325-349`). Render backends key their GPU texture cache on `cache_id` (`src/render/gpu/tex.rs:5`, `src/platform/win32/d2d.rs:174`), so each rebuild is a fresh upload. The skin panel rebuilt on every Home refresh, so this repeated on every toast in the baseline.
- **Fix used in Sparrow:** decode the skin once, keep the `Image` in an `Rc` cache keyed by path + mtime + size, and build the element with `Element::image_content(ImageContent::new(Some(img.clone())))`. `Image::clone` shares the `Rc<Pixmap>` and its id, and `ImageContent::new` only wraps a `Layer`; neither copies pixels (`windui/src/ui/image.rs:126-136`, `src/render/image.rs:279`, `:434`).
- **Rule:** treat `image_rgba`/`image_bytes` as decode-and-upload, not as a draw call. Cache the `Image` and reuse it through `image_content` when the source has not changed.
- **Related:** Home now rebuilds only when its derived `HomeKey` changes (see t09), so the skin path is hit far less often; the cache still matters for the first rebuild after a data change.

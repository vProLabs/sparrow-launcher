use windui::prelude::*;

thread_local! {
    /// Decoding plus rasterizing the skin is expensive. Cache the finished
    /// `Image` (not just its bytes) keyed by path, mtime, and target size so a
    /// rebuild reuses the same texture id instead of re-premultiplying 76,800
    /// pixels and forcing a GPU re-upload.
    static SKIN_CACHE: std::cell::RefCell<Option<(String, Image)>> =
        const { std::cell::RefCell::new(None) };
}

pub(super) fn rendered_skin_image(path: Option<&str>, w: u32, h: u32) -> Image {
    let key = path
        .map(|p| {
            let (mtime_ns, len) = std::fs::metadata(p)
                .map(|m| {
                    let mtime = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    (mtime, m.len())
                })
                .unwrap_or((0, 0));
            format!("{w}x{h}:{p}#{mtime_ns}:{len}")
        })
        .unwrap_or_else(|| format!("{w}x{h}:default"));

    if let Some(image) = SKIN_CACHE.with(|c| {
        let cache = c.borrow();
        cache
            .as_ref()
            .and_then(|(cached_key, image)| (cached_key == &key).then(|| image.clone()))
    }) {
        return image;
    }

    let rendered = match path
        .and_then(|p| crate::services::skins::load_skin_file(std::path::Path::new(p)).ok())
    {
        Some((rgba, sw, sh)) => {
            crate::ui::widgets::skin3d::render_skin_rgba(Some(&rgba), sw, sh, w, h)
        }
        None => {
            let (rgba, sw, sh) = crate::ui::widgets::skin3d::default_steve_rgba();
            crate::ui::widgets::skin3d::render_skin_rgba(Some(&rgba), sw, sh, w, h)
        }
    };
    // Dimensions are compile-time constants here, so failure means the caller
    // contract changed; degrade to a transparent pixel rather than panic.
    let image = Image::from_rgba(w, h, &rendered).unwrap_or_else(|_| {
        Image::from_rgba(1, 1, &[0, 0, 0, 0]).expect("a 1x1 RGBA image is always valid")
    });
    SKIN_CACHE.with(|c| *c.borrow_mut() = Some((key, image.clone())));
    image
}

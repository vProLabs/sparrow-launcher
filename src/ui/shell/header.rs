use super::SharedState;
use std::rc::Rc;
use windui::prelude::*;

pub(super) fn build_header(
    state: SharedState,
    refresh: Signal<u64>,
    page: Signal<usize>,
) -> Element {
    let nav_to_accounts: Rc<dyn Fn()> = Rc::new(move || page.set(3));

    // The account chip only changes when the active account (or its cached
    // skin) changes. Binding the whole chip to a derived key updates the head
    // avatar and label together without rebuilding the header on every refresh.
    let key_state = state.clone();
    let account_key = refresh.map(move |_| HeaderAccountKey::capture(&key_state));

    Element::row()
        .width_match()
        .padding_xy(24, 20)
        .bg_role(Role::Bg)
        .child(
            Element::row()
                .weight(1.0)
                .spacing(12)
                .child(
                    Element::image_bytes(include_bytes!("../../../assets/sparrow-launcher.png"))
                        .width(36)
                        .height(36),
                )
                .child(
                    Element::col()
                        .spacing(2)
                        .child(
                            Element::label("SPARROW")
                                .font_size(28.0)
                                .font_weight(300)
                                .fg_role(Role::Text),
                        )
                        .child(
                            Element::label("MINECRAFT LAUNCHER")
                                .font_size(10.0)
                                .fg_role(Role::TextDisabled),
                        ),
                ),
        )
        .child(Element::switcher(account_key, move |key| {
            let nav = nav_to_accounts.clone();
            let mut chip = Element::row().spacing(8);
            if let Some(label) = key.label() {
                chip = chip
                    .child(
                        Element::image_content(ImageContent::new(Some(rendered_head_image(&key))))
                            .width(32)
                            .height(32),
                    )
                    .child(
                        Element::label(label)
                            .font_size(12.0)
                            .fg_role(Role::TextMuted),
                    );
            } else {
                chip = chip.child(
                    Element::label("Not signed in")
                        .font_size(12.0)
                        .fg_role(Role::TextMuted),
                );
            }
            chip.child(
                Element::button("Accounts")
                    .neutral()
                    .outline()
                    .on_click(move |_| nav()),
            )
        }))
}

/// What the header account chip renders, in a comparable form.
#[derive(Clone, PartialEq, Eq, Hash)]
struct HeaderAccountKey {
    username: String,
    kind: String,
    skin_path: Option<String>,
    skin_mtime_ns: u128,
    skin_len: u64,
}

impl HeaderAccountKey {
    fn capture(state: &SharedState) -> Self {
        let s = state.borrow();
        let active = s.active_account();
        let (username, kind) = active
            .map(|a| {
                let kind = match a.kind {
                    crate::domain::account::AccountKind::Microsoft => "MS",
                    crate::domain::account::AccountKind::Local => "LOCAL",
                };
                (a.username.clone(), kind.to_string())
            })
            .unwrap_or_default();
        let skin_path = active
            .and_then(|a| a.skin_ref.clone())
            .filter(|r| !r.starts_with("http://") && !r.starts_with("https://"));
        let skin_meta = skin_path.as_deref().and_then(|p| std::fs::metadata(p).ok());
        let skin_mtime_ns = skin_meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let skin_len = skin_meta.as_ref().map(|m| m.len()).unwrap_or(0);
        Self {
            username,
            kind,
            skin_path,
            skin_mtime_ns,
            skin_len,
        }
    }

    fn label(&self) -> Option<String> {
        if self.username.is_empty() {
            None
        } else {
            Some(format!("{}  [{}]", self.username, self.kind))
        }
    }
}

thread_local! {
    /// The header avatar is a 64x64 raster; cache the finished `Image` keyed by
    /// skin path plus mtime so refreshes reuse the same texture instead of
    /// re-rendering and re-uploading it.
    static HEAD_CACHE: std::cell::RefCell<Option<(String, Image)>> =
        const { std::cell::RefCell::new(None) };
}

fn rendered_head_image(key: &HeaderAccountKey) -> Image {
    let cache_key = match &key.skin_path {
        Some(path) => format!("{path}#{}:{}", key.skin_mtime_ns, key.skin_len),
        None => "default".to_string(),
    };
    if let Some(image) = HEAD_CACHE.with(|c| {
        let cache = c.borrow();
        cache
            .as_ref()
            .and_then(|(cached, image)| (cached == &cache_key).then(|| image.clone()))
    }) {
        return image;
    }

    let rendered = match key
        .skin_path
        .as_deref()
        .and_then(|p| crate::services::skins::load_skin_file(std::path::Path::new(p)).ok())
    {
        Some((rgba, w, h)) => {
            crate::ui::widgets::skin3d::render_head_rgba(Some(&rgba), w, h, 64, 64)
        }
        None => {
            let (rgba, w, h) = crate::ui::widgets::skin3d::default_steve_rgba();
            crate::ui::widgets::skin3d::render_head_rgba(Some(&rgba), w, h, 64, 64)
        }
    };
    let image = Image::from_rgba(64, 64, &rendered).unwrap_or_else(|_| {
        Image::from_rgba(1, 1, &[0, 0, 0, 0]).expect("a 1x1 RGBA image is always valid")
    });
    HEAD_CACHE.with(|c| *c.borrow_mut() = Some((cache_key, image.clone())));
    image
}

use windui::prelude::*;

/// Instance row icons, embedded at compile time. They are white shapes with
/// an alpha mask, tinted by theme role at paint time, so they stay legible
/// in light and dark themes without any font fallback. Regenerate with
/// `scripts/gen_icons.py` after tweaks.
fn themed(bytes: &[u8]) -> ImageContent {
    let mut content = ImageContent::from_bytes(bytes);
    content.set_tint_role(Role::Text);
    content
}

pub(super) fn repair() -> ImageContent {
    themed(include_bytes!("../../../../assets/icons/repair.png"))
}

pub(super) fn folder() -> ImageContent {
    themed(include_bytes!("../../../../assets/icons/folder.png"))
}

pub(super) fn duplicate() -> ImageContent {
    themed(include_bytes!("../../../../assets/icons/duplicate.png"))
}

pub(super) fn trash() -> ImageContent {
    themed(include_bytes!("../../../../assets/icons/trash.png"))
}

#[cfg(test)]
mod tests {
    use super::themed;

    #[test]
    fn icons_decode_to_usable_content() {
        for bytes in [
            include_bytes!("../../../../assets/icons/repair.png").as_slice(),
            include_bytes!("../../../../assets/icons/folder.png").as_slice(),
            include_bytes!("../../../../assets/icons/duplicate.png").as_slice(),
            include_bytes!("../../../../assets/icons/trash.png").as_slice(),
        ] {
            let img = windui::prelude::Image::from_png_bytes(bytes).unwrap();
            drop(themed(bytes));
            drop(img);
        }
    }
}

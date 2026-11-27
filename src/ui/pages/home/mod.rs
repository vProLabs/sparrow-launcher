pub mod lists;
pub mod skin;

use crate::ui::shell::SharedState;

use crate::ui::format::fmt_ms;
use std::rc::Rc;
use windui::prelude::*;

/// Everything the Home page renders, in a comparable form.
///
/// The page switcher is keyed on this instead of the raw `refresh` counter:
/// `main` bumps `refresh` for *every* app event (including download/install
/// progress), so a raw key rebuilds the whole page and re-uploads the skin for
/// events that cannot change what Home shows. Rebuilds now happen only when one
/// of these values actually changes.
#[derive(Clone, PartialEq, Eq, Hash)]
struct HomeKey {
    account_name: String,
    account_sub: String,
    skin_path: Option<String>,
    skin_mtime_ns: u128,
    skin_len: u64,
    played: Vec<(String, String)>,
    recent: Vec<(String, String, String)>,
}

impl HomeKey {
    fn capture(state: &SharedState) -> Self {
        let s = state.borrow();
        let active = s.active_account();
        let account_name = active
            .map(|a| a.username.clone())
            .unwrap_or_else(|| "No account".into());
        let account_sub = active
            .map(|a| match a.kind {
                crate::domain::account::AccountKind::Microsoft => "Microsoft".to_string(),
                crate::domain::account::AccountKind::Local => "Cracked".to_string(),
            })
            .unwrap_or_else(|| "Select in Accounts".into());
        let skin_path = active
            .and_then(|a| a.skin_ref.clone())
            .filter(|r| !r.starts_with("http://") && !r.starts_with("https://"));
        // A refresh rewrites the cached skin at the same path. Include its
        // modification time and length so the page rebuilds and the cached
        // Image updates; the path alone would keep showing the previous skin.
        // Nanoseconds are used because a same-millisecond replacement is
        // possible on fast filesystems.
        let skin_meta = skin_path.as_deref().and_then(|p| std::fs::metadata(p).ok());
        let skin_mtime_ns = skin_meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let skin_len = skin_meta.as_ref().map(|m| m.len()).unwrap_or(0);

        let played: Vec<(String, String)> = s
            .top_played_instances(3)
            .iter()
            .map(|i| (i.name.clone(), i.id.0.clone()))
            .collect();

        let recent: Vec<(String, String, String)> = s
            .recent_launches(3)
            .iter()
            .map(|r| {
                let inst_name = s
                    .instances
                    .iter()
                    .find(|i| i.id == r.instance_id)
                    .map(|i| i.name.clone())
                    .unwrap_or_else(|| "Unknown instance".into());
                (inst_name, r.instance_id.0.clone(), fmt_ms(r.started_at_ms))
            })
            .collect();

        Self {
            account_name,
            account_sub,
            skin_path,
            skin_mtime_ns,
            skin_len,
            played,
            recent,
        }
    }
}

pub fn page(
    state: SharedState,
    refresh: Signal<u64>,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    _nav: Rc<dyn Fn(usize)>,
) -> Element {
    let state_for_key = state.clone();
    let key = refresh.map(move |_| HomeKey::capture(&state_for_key));
    Element::switcher(key, move |key| {
        build(state.clone(), refresh_cb.clone(), tx.clone(), key)
    })
}

fn build(
    state: SharedState,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    key: HomeKey,
) -> Element {
    let left = Element::col()
        .weight(1.0)
        .spacing(16)
        .child(lists::section_title("TOP PLAYED"))
        .child(lists::instances_list(
            &state,
            &refresh_cb,
            &tx,
            &key.played,
            "No played instances yet.",
        ))
        .child(lists::divider())
        .child(lists::section_title("RECENTLY PLAYED"))
        .child(lists::recent_list(&state, &refresh_cb, &tx, &key.recent));

    // The 240x320 raster is expensive to derive and was previously re-created
    // (bytes copied, premultiplied, new texture id) on every rebuild. Cache the
    // decoded `Image`; it is `Rc`-backed, so handing a clone to the widget and
    // blitting it keeps the renderer texture cache warm.
    let skin_image = skin::rendered_skin_image(key.skin_path.as_deref(), 240, 320);
    let right = Element::col()
        .width(280)
        .padding(16)
        .corner(10.0)
        .bg_role(Role::Surface)
        .border_role(Role::Border, 1)
        .spacing(8)
        .child(
            Element::label("SKIN")
                .font_size(10.0)
                .fg_role(Role::TextDisabled),
        )
        .child(
            Element::col()
                .width_match()
                .height(320)
                .corner(8.0)
                .bg_role(Role::Bg)
                .border_role(Role::Border, 1)
                .child(
                    Element::image_content(ImageContent::new(Some(skin_image)))
                        .width(240)
                        .height(320),
                ),
        )
        .child(
            Element::label(key.account_name)
                .font_size(16.0)
                .font_weight(600)
                .fg_role(Role::Text),
        )
        .child(
            Element::label(key.account_sub)
                .font_size(12.0)
                .fg_role(Role::TextMuted),
        );

    // At 980x640 the third recent row does not fit; without a viewport it was
    // clipped by the window edge. The page scrolls, matching Settings and
    // Instances, so every listed launch stays reachable at any window height.
    Element::col().fill().padding(24).spacing(16).child(
        Element::scroll().weight(1.0).width_match().child(
            Element::row()
                .width_match()
                .spacing(16)
                .child(left)
                .child(right),
        ),
    )
}

use crate::ui::shell::SharedState;
use std::rc::Rc;

/// Open the native file picker for `.mrpack` files. This must run from an
/// `on_click` style callback: the request is queued and the dialog opens
/// after event dispatch, which keeps native mouse capture intact.
pub(super) fn open_mrpack_picker(
    ctx: &mut windui::core::EventCtx<'_>,
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
) {
    let state = state.clone();
    let refresh_cb = refresh_cb.clone();
    let tx = tx.clone();
    let dialog = windui::prelude::PickDialog::new()
        .title("Import Modrinth modpack")
        .filter("Modrinth pack", &["mrpack"]);
    ctx.request_pick_file(dialog, move |picked| {
        let Some(path) = picked else {
            if windui::prelude::PickDialog::last_pick_failed() {
                state
                    .borrow_mut()
                    .notify("The file dialog could not open. Install a file picker and try again.");
                refresh_cb();
            }
            return;
        };
        super::import::import_mrpack(&state, &refresh_cb, &tx, path);
    });
}

/// Combine non fatal pack findings into one notification so an import with
/// odd hosts plus skipped files does not flood the overlay.
pub(super) fn pack_notes(warnings: &crate::services::modpack::mrpack::PackWarnings) -> String {
    let mut parts = Vec::new();
    if warnings.quilt_present {
        parts.push(
            "Quilt loader is not installed by Sparrow, continuing with vanilla plus pack files"
                .to_string(),
        );
    }
    if !warnings.untrusted_hosts.is_empty() {
        parts.push(format!(
            "files come from unlisted hosts: {}",
            warnings.untrusted_hosts.join(", ")
        ));
    }
    if warnings.skipped_server_only > 0 {
        parts.push(format!(
            "skipped {} server only files",
            warnings.skipped_server_only
        ));
    }
    if warnings.server_overrides_present {
        parts.push("server overrides were ignored for this client install".to_string());
    }
    if warnings.optional_files > 0 {
        parts.push(format!(
            "{} optional files installed enabled",
            warnings.optional_files
        ));
    }
    parts.join("; ")
}

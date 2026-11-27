use super::SharedState;
use windui::prelude::*;

pub(super) fn divider() -> Element {
    Element::row()
        .width_match()
        .height(1)
        .bg_role(Role::Divider)
}

/// Slim bottom bar: live launcher status on the left, version at the right.
/// The text is a refresh-derived snapshot (repair progress, launching count,
/// active account, last notification), so progress ticks update the bar
/// without rebuilding the rest of the UI.
pub(super) fn build_status(state: SharedState, refresh: Signal<u64>) -> Element {
    let key_state = state.clone();
    let key = refresh.map(move |_| status_snapshot(&key_state));
    Element::switcher(key, |text| {
        let mut row = Element::row()
            .width_match()
            .padding_xy(24, 8)
            .spacing(12)
            .bg_role(Role::Bg);
        if !text.is_empty() {
            row = row.child(
                Element::label(text)
                    .font_size(11.0)
                    .fg_role(Role::TextMuted)
                    .max_lines(1),
            );
        }
        row.child(Element::flex_spacer()).child(
            Element::label(format!("Sparrow Launcher v{}", env!("CARGO_PKG_VERSION")))
                .font_size(11.0)
                .fg_role(Role::TextDisabled),
        )
    })
}

/// One-line status summary, most transient first. Kept short on purpose: the
/// bar is a single slim row, and long notifications are truncated.
fn status_snapshot(state: &SharedState) -> String {
    let s = state.borrow();
    let mut parts: Vec<String> = Vec::new();
    let mut progress: Vec<(&String, &crate::app::state::InstallProgressView)> =
        s.install_progress.iter().collect();
    progress.sort_by(|a, b| a.0.cmp(b.0));
    if let Some((install_id, view)) = progress.first() {
        let version = s
            .installs
            .iter()
            .find(|g| g.id.0 == **install_id)
            .map(|g| g.version_id.clone())
            .unwrap_or_else(|| (*install_id).clone());
        let percent = (view.progress * 100.0).clamp(0.0, 100.0);
        parts.push(format!("Repairing {version}: {} {percent:.0}%", view.stage));
    }
    let launching = s.launching_instances.len();
    if launching == 1 {
        parts.push("Launching 1 instance".to_string());
    } else if launching > 1 {
        parts.push(format!("Launching {launching} instances"));
    }
    match s.active_account() {
        Some(account) => parts.push(account.username.clone()),
        None => parts.push("No account".to_string()),
    }
    let last = s
        .notifications
        .last()
        .map(|n| n.message.clone())
        .or_else(|| s.last_toast.clone());
    if let Some(message) = last {
        parts.push(format!("Last: {}", truncate(&message, 80)));
    }
    parts.join(" · ")
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let short: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{short}…")
}

pub(super) fn build_nav(page: Signal<usize>) -> Element {
    // Accounts is reached from the header chip, not the nav bar.
    // Game installs are managed inside the Instances creation flow.
    let entries = [("HOME", 0usize), ("INSTANCES", 1), ("SETTINGS", 4)];
    let mut row = Element::row()
        .width_match()
        .padding_xy(24, 10)
        .spacing(8)
        .bg_role(Role::Bg);

    for (label, idx) in entries {
        let p = page;
        let label = label.to_string();
        let btn = Element::switcher(p, move |_| {
            let selected = p.get() == idx;
            let b = Element::button(label.clone());
            let b = if selected { b } else { b.neutral().outline() };
            b.on_click(move |_| p.set(idx))
        });
        row = row.child(btn);
    }
    row
}

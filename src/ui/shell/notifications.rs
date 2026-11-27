use super::{EventSender, SharedState};
use std::rc::Rc;
use windui::prelude::*;

/// Top overlay notification slab, ported from the FoliumHosting website banner
/// (`FoliumAffiliateBanner.tsx`): a flat full-bleed bar with no radius, black
/// text, a tag pill, and a dismiss X. The site green `#22C55E` becomes amber
/// `#D99A2B` (8.61:1 on black, the closest gold to the original 9.22:1).
/// Entry slides down 400 ms; each banner auto-dismisses after 6 s.
pub(super) fn build_notifications(
    state: SharedState,
    refresh: Signal<u64>,
    tx: Rc<EventSender>,
) -> Element {
    let key_state = state.clone();
    let key = refresh.map(move |_| {
        key_state
            .borrow()
            .notifications
            .iter()
            .map(|n| (n.id, n.title.clone(), n.message.clone()))
            .collect::<Vec<_>>()
    });
    Element::switcher(key, move |items| {
        let mut col = Element::col().width_match();
        for (id, title, message) in items {
            col = col.child(notification_banner(id, title, message, &tx));
        }
        col
    })
    .align_xy(Align::Stretch, Align::Start)
}

fn notification_banner(id: u64, title: String, message: String, tx: &Rc<EventSender>) -> Element {
    let tx = tx.clone();
    Element::row()
        .width_match()
        .bg(Color::hex(0xD99A2B))
        .padding_xy(10, 5)
        .spacing(8)
        .transition(Presence::fade().slide(0, -32).duration(400, 100))
        .child(Element::label("◆").font_size(12.0).fg(Color::BLACK))
        .child(
            Element::label(message)
                .font_size(12.0)
                .font_weight(600)
                .fg(Color::BLACK)
                .max_lines(2)
                .weight(1.0),
        )
        .child(
            Element::label(title.to_uppercase())
                .font_size(10.0)
                .font_weight(600)
                .fg(Color::BLACK)
                .bg(Color::rgba(0, 0, 0, 51))
                .corner(2.0)
                .padding_xy(6, 1),
        )
        .child(
            Element::icon_button("\u{2715}")
                .size(18, 18)
                .font_size(10.0)
                .fg(Color::BLACK)
                .on_click(move |_| {
                    let _ = tx.send(crate::app::events::AppEvent::DismissNotification { id });
                }),
        )
}

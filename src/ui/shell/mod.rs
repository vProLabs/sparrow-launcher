pub mod chrome;
pub mod header;
pub mod notifications;
pub mod signin;
pub mod state;

pub use self::state::{EventSender, SharedState};

use std::rc::Rc;
use windui::prelude::*;

pub fn build_ui(state: SharedState, refresh: Signal<u64>, tx: EventSender) -> Element {
    let page = signal(0usize);
    let tx = Rc::new(tx);
    let refresh_cb: Rc<dyn Fn()> = Rc::new(move || refresh.set(refresh.get().wrapping_add(1)));

    let header = header::build_header(state.clone(), refresh, page);
    let nav = chrome::build_nav(page);
    let content = build_content(state.clone(), refresh, refresh_cb, tx.clone(), page);
    let notifications = notifications::build_notifications(state.clone(), refresh, tx.clone());
    let sign_in = signin::build_ms_sign_in(state.clone(), refresh, tx);

    // Base content first; the notification slab and the modal scrim are later
    // stack children, so they paint (and hit-test) above everything else.
    // The bottom bar keeps only the launcher version (dynamic, never stale);
    // transient feedback lives in the top overlay instead.
    Element::stack()
        .fill()
        .bg_role(Role::Bg)
        .child(
            Element::col()
                .fill()
                .bg_role(Role::Bg)
                .child(header)
                .child(nav)
                .child(chrome::divider())
                .child(Element::col().weight(1.0).fill().child(content))
                .child(chrome::divider())
                .child(chrome::build_status(state.clone(), refresh)),
        )
        .child(notifications)
        .child(sign_in)
}

fn build_content(
    state: SharedState,
    refresh: Signal<u64>,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    page: Signal<usize>,
) -> Element {
    Element::switcher(page, move |p| match p {
        0 => crate::ui::pages::home::page(
            state.clone(),
            refresh,
            refresh_cb.clone(),
            tx.clone(),
            Rc::new(move |idx| page.set(idx)),
        ),
        1 => crate::ui::pages::manage_instances::page(
            state.clone(),
            refresh,
            refresh_cb.clone(),
            tx.clone(),
            Rc::new(move |idx| page.set(idx)),
        ),
        3 => crate::ui::pages::accounts::page(
            state.clone(),
            refresh,
            refresh_cb.clone(),
            tx.clone(),
            Rc::new(move |idx| page.set(idx)),
        ),
        4 => crate::ui::pages::settings::page(
            state.clone(),
            refresh,
            refresh_cb.clone(),
            tx.clone(),
            Rc::new(move |idx| page.set(idx)),
        ),
        _ => Element::col().fill(),
    })
    .weight(1.0)
    .width_match()
}

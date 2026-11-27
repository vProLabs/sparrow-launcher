use crate::services::java;
use crate::ui::shell::SharedState;
use std::cell::RefCell;
use std::rc::Rc;
use windui::prelude::*;

/// The persisted settings the page displays. Rebuilding is keyed on this rather
/// than on the global `refresh` counter, which `main` bumps for every app event.
#[derive(Clone, PartialEq, Eq, Hash)]
struct SettingsKey {
    java_path: Option<String>,
    ms_client_id: Option<String>,
}

pub fn page(
    state: SharedState,
    refresh: Signal<u64>,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    _nav: Rc<dyn Fn(usize)>,
) -> Element {
    let initial_java = state.borrow().config.java_path.clone().unwrap_or_default();
    let initial_ms = state
        .borrow()
        .config
        .ms_client_id
        .clone()
        .unwrap_or_default();
    let java_input = signal(initial_java);
    let ms_input = signal(initial_ms);

    // Last persisted Java path reflected in `java_input`. Detection writes the
    // path into `AppState` from the event handler; when that value changes the
    // switcher rebuilds and this marker lets us push the new value into the
    // text field without clobbering whatever the user is currently typing.
    let synced_java = Rc::new(RefCell::new(state.borrow().config.java_path.clone()));

    let state_for_key = state.clone();
    let key = refresh.map(move |_| {
        let s = state_for_key.borrow();
        SettingsKey {
            java_path: s.config.java_path.clone(),
            ms_client_id: s.config.ms_client_id.clone(),
        }
    });

    Element::switcher(key, move |key| {
        build(
            state.clone(),
            refresh_cb.clone(),
            tx.clone(),
            java_input,
            ms_input,
            key,
            synced_java.clone(),
        )
    })
}

fn build(
    state: SharedState,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    java_input: Signal<String>,
    ms_input: Signal<String>,
    key: SettingsKey,
    synced_java: Rc<RefCell<Option<String>>>,
) -> Element {
    // Push a detected/saved path into the field. Runs only when the persisted
    // value changed, so ordinary rebuilds leave an in-progress edit alone.
    let path_changed = {
        let synced = synced_java.borrow();
        *synced != key.java_path
    };
    if path_changed {
        *synced_java.borrow_mut() = key.java_path.clone();
        let detected = key.java_path.clone().unwrap_or_default();
        if java_input.get() != detected {
            java_input.set(detected);
        }
    }

    let java_path = key
        .java_path
        .clone()
        .unwrap_or_else(|| "Not set (auto-detect on launch)".into());
    let ms_client = key
        .ms_client_id
        .clone()
        .unwrap_or_else(|| "Built-in public client (default)".into());

    Element::scroll()
        .weight(1.0)
        .width_match()
        .child(
            Element::col()
                .width_match()
                .padding(24)
                .spacing(16)
                .child(
                    Element::label("SETTINGS")
                        .font_size(10.0)
                        .fg_role(Role::TextDisabled),
                )
                .child(card(
                    "Java",
                    Element::col()
                        .spacing(8)
                        .child(Element::label(format!("Current: {java_path}")).fg_role(Role::Text))
                        .child(
                            Element::text_input(java_input, "Java executable path (e.g. /usr/bin/java)")
                                .width_match(),
                        )
                        .child(
                            Element::row()
                                .spacing(8)
                                .child(Element::button("Save Java Path").on_click({
                                    let state = state.clone();
                                    let refresh_cb = refresh_cb.clone();
                                    move |_| {
                                        let val = java_input.get();
                                        let mut s = state.borrow_mut();
                                        s.config.java_path = if val.trim().is_empty() {
                                            None
                                        } else {
                                            Some(val.trim().to_string())
                                        };
                                        match s.save() {
                                            Ok(()) => s.notify("Java path saved."),
                                            Err(e) => s.notify(format!("Failed to save Java path: {e}")),
                                        }
                                        drop(s);
                                        refresh_cb();
                                    }
                                }))
                                .child(Element::button("Detect Java 21").neutral().outline().on_click({
                                    let tx = tx.clone();
                                    move |_| detect_java(&tx, 21)
                                }))
                                .child(Element::button("Detect Java 17").neutral().outline().on_click({
                                    let tx = tx.clone();
                                    move |_| detect_java(&tx, 17)
                                })),
                        ),
                ))
                .child(card(
                    "Microsoft Auth",
                    Element::col()
                        .spacing(8)
                        .child(Element::label(format!("Client ID: {ms_client}")).fg_role(Role::Text))
                        .child(
                            Element::text_input(ms_input, "Microsoft OAuth client ID")
                                .width_match(),
                        )
                        .child(
                            Element::button("Save Client ID").on_click({
                                let state = state.clone();
                                let refresh_cb = refresh_cb.clone();
                                move |_| {
                                    let val = ms_input.get();
                                    let mut s = state.borrow_mut();
                                    s.config.ms_client_id = if val.trim().is_empty() {
                                        None
                                    } else {
                                        Some(val.trim().to_string())
                                    };
                                    match s.save() {
                                        Ok(()) => s.notify("Microsoft client ID saved."),
                                        Err(e) => s.notify(format!("Failed to save client ID: {e}")),
                                    }
                                    drop(s);
                                    refresh_cb();
                                }
                            }),
                        )
                        .child(
                            Element::label("Optional override. Leave blank to use the built-in Microsoft ID, which works out of the box. Set a Sparrow-owned client ID here only if you have one.")
                                .font_size(12.0)
                                .fg_role(Role::TextMuted),
                        ),
                )),
        )
}

fn card(title: &str, body: Element) -> Element {
    Element::col()
        .width_match()
        .padding(16)
        .corner(10.0)
        .bg_role(Role::Surface)
        .border_role(Role::Border, 1)
        .spacing(8)
        .child(
            Element::label(title.to_uppercase())
                .font_size(10.0)
                .fg_role(Role::TextDisabled),
        )
        .child(body)
}

fn detect_java(tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>, major: u32) {
    use crate::app::events::AppEvent;
    let tx = (**tx).clone();
    // Probing spawns up to six `java -version` processes; never run that on the
    // UI thread. Each child is killed after `services::java`'s 10s timeout, so a
    // hung binary cannot keep the worker (or a later result) alive forever. The
    // worker reports back through the app event channel.
    std::thread::spawn(move || match java::find_compatible_java(major) {
        Ok(rt) => {
            let _ = tx.send(AppEvent::JavaDetected {
                major,
                path: rt.path.to_string_lossy().to_string(),
                version_line: rt.version_line,
            });
        }
        Err(e) => {
            let _ = tx.send(AppEvent::JavaDetectFailed {
                major,
                error: e.to_string(),
            });
        }
    });
}

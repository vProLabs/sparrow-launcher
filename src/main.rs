use windui::prelude::*;

fn main() {
    let state = match sparrow_launcher::app::state::AppState::load_or_new() {
        Ok(s) => std::rc::Rc::new(std::cell::RefCell::new(s)),
        Err(e) => fatal_startup_error(&e.to_string()),
    };
    let refresh = signal(0u64);
    let icon = load_icon();
    // Keep the window out of the width where the header and tabs collide; the
    // layout is usable down to 640x480 (verified) and broken at 400x300.
    let mut app = App::new("Sparrow Launcher", 980, 640)
        .min_size(640, 480)
        .theme(bw_theme());
    if let Some(icon) = icon {
        app = app.icon(icon);
    }

    let r = refresh;
    let st = state.clone();
    let tx = app.channel::<sparrow_launcher::app::events::AppEvent>(move |_ctx, event| {
        sparrow_launcher::app::handlers::handle_event(&st, event);
        r.set(r.get().wrapping_add(1));
    });

    // Expire top-overlay notifications twice a second. The channel only fires
    // on events, so without this a banner would linger until the next event.
    {
        let prune_state = state.clone();
        app = app.on_interval(std::time::Duration::from_millis(500), move |_| {
            let removed = prune_state
                .borrow_mut()
                .prune_notifications(sparrow_launcher::domain::id::now_ms());
            if removed > 0 {
                refresh.set(refresh.get().wrapping_add(1));
            }
        });
    }

    // The sign-in modal is a custom overlay (not a `dialog` widget), so ESC
    // would otherwise fall through to the window. Close it here and cancel
    // the device-code poll with it.
    {
        let esc_state = state.clone();
        app = app.on_shortcut(move |_, ev| {
            if ev.key == Key::Escape && ev.pressed {
                let had_modal = esc_state.borrow_mut().ms_sign_in.take().is_some();
                if had_modal {
                    sparrow_launcher::app::auth_guard::cancel_interactive_sign_in();
                    refresh.set(refresh.get().wrapping_add(1));
                    return true;
                }
            }
            false
        });
    }

    // `handle_event` runs inside the channel callback, so it cannot capture the
    // sender at construction. Token-cleanup workers report completion through
    // this clone, which is what clears the persisted deletion marker.
    sparrow_launcher::app::handlers::set_event_sender(tx.clone());

    // Retry refresh-token deletions that failed when the account was removed.
    // The marker survives restarts, so a locked keyring cannot strand a token.
    {
        let (pending, live_ids) = {
            let s = state.borrow();
            let live = s
                .accounts
                .iter()
                .map(|a| a.id.0.clone())
                .collect::<std::collections::HashSet<_>>();
            (s.config.pending_token_deletions.clone(), live)
        };
        if !pending.is_empty() {
            let tx_cleanup = tx.clone();
            std::thread::spawn(move || {
                for account_id in pending {
                    // The user may have signed the same Microsoft account back
                    // in before this retry ran. Its token is live again, so drop
                    // the stale marker instead of deleting a working session.
                    if live_ids.contains(&account_id) {
                        let _ = tx_cleanup.send(
                            sparrow_launcher::app::events::AppEvent::TokenDeletionSucceeded {
                                account_id,
                            },
                        );
                        continue;
                    }
                    if sparrow_launcher::platform::secure_storage::SecureStorage::delete(
                        "sparrow-launcher",
                        &format!("ms-refresh-{account_id}"),
                    )
                    .is_ok()
                    {
                        let _ = tx_cleanup.send(
                            sparrow_launcher::app::events::AppEvent::TokenDeletionSucceeded {
                                account_id,
                            },
                        );
                    }
                }
            });
        }
    }

    // Restore saved Microsoft sessions in the background. Access tokens expire
    // quickly; without this a signed-in account silently stops working.
    {
        let s = state.borrow();
        let ids = sparrow_launcher::app::session::restorable_accounts(&s.accounts);
        let cfg = sparrow_launcher::services::authentication::MsAuthConfig::from_configured(
            s.config.ms_client_id.as_deref(),
        );
        let skins_dir = s.paths.skins_dir.clone();
        drop(s);
        sparrow_launcher::app::session::spawn_saved_session_refresh(
            ids,
            cfg,
            skins_dir,
            tx.clone(),
        );
    }

    let ui = sparrow_launcher::ui::shell::build_ui(state, refresh, tx);
    app.content(ui).run();
}

/// A desktop launch has no terminal attached, so a bare `return` on startup
/// failure looks like the launcher silently did nothing (most often: a second
/// instance holding the config lock). Persist the reason and show it in a small
/// window instead of exiting without feedback.
fn fatal_startup_error(error: &str) -> ! {
    eprintln!("Sparrow Launcher failed to start: {error}");
    let mut detail = format!("{error}\n\nThe launcher will close when you dismiss this window.");
    if let Ok(paths) = sparrow_launcher::persistence::paths::AppPaths::detect() {
        if std::fs::create_dir_all(&paths.logs_dir).is_ok() {
            let path = paths.logs_dir.join("startup-error.log");
            let line = format!("[{}] {error}\n", sparrow_launcher::domain::id::now_ms());
            if std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()))
                .is_ok()
            {
                detail.push_str(&format!("\nLogged to {}", path.display()));
            }
        }
    }

    let app = App::new("Sparrow Launcher", 640, 280).theme(bw_theme());
    app.content(
        Element::col()
            .fill()
            .padding(28)
            .spacing(10)
            .child(
                Element::label("SPARROW")
                    .font_size(24.0)
                    .font_weight(300)
                    .fg_role(Role::Text),
            )
            .child(
                Element::label("The launcher could not start")
                    .font_size(14.0)
                    .fg_role(Role::Text),
            )
            .child(Element::label(detail).fg_role(Role::TextMuted))
            .child(Element::flex_spacer()),
    )
    .run();
    std::process::exit(1);
}

fn load_icon() -> Option<IconSource> {
    let bytes = include_bytes!("../assets/sparrow-launcher.png");
    let img = windui::render::image::Image::from_bytes(bytes).ok()?;
    let icon = WindowIcon::from_image(&img)?;
    Some(IconSource::from(icon))
}

fn bw_theme() -> Theme {
    let palette = Palette {
        accent: Color::hex(0xFFFFFF),
        accent_hover: Color::hex(0xD4D4D4),
        accent_active: Color::hex(0xBFBFBF),
        on_accent: Color::hex(0x000000),
        accent_text: Some(Color::hex(0xFFFFFF)),
        bg: Color::hex(0x000000),
        surface: Color::hex(0x0A0A0A),
        surface_alt: Color::hex(0x141414),
        surface_inverse: Color::hex(0xFFFFFF),
        on_surface_inverse: Color::hex(0x000000),
        text: Color::hex(0xE0E0E0),
        text_muted: Color::hex(0xA0A0A0),
        text_subtle: Color::hex(0x808080),
        text_disabled: Color::hex(0x555555),
        border: Color::hex(0x2A2A2A),
        track: Color::hex(0x333333),
        placeholder: Color::hex(0x666666),
        divider: Color::hex(0x222222),
        danger: Color::hex(0xFFFFFF),
        success: Color::hex(0xFFFFFF),
        warning: Color::hex(0xCCCCCC),
    };
    Theme {
        palette,
        ..Theme::default()
    }
}

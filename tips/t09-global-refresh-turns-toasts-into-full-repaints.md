# t09 - A global refresh signal turns every toast into a full-window repaint

- **Confidence:** MEASURED (release builds, `WINDUI_PROF=1`, X11/Xwayland, xdotool; logs under `~/scratch/sparrow-perf/x-{before,after}-toast.*`).
- **Believed:** status toasts and "not installed" feedback only repaint the status bar, so rebuilding the page on each `refresh` bump was harmless.
- **Measured:** 10 Play clicks on an uninstalled instance, same dataset and protocol, baseline release vs keyed release:
  - before: 27 **full** frames totalling **1772.49 ms**, 10 partial frames, **186** CPU ticks over the run;
  - after: **0** full frames, 91 partial frames at ~0.10-0.14 ms each, **3** CPU ticks.
- **Cause:** `src/main.rs` bumps the shared `refresh` signal for every `AppEvent`, including `Toast` and progress events. `Element::switcher(refresh, ...)` in `shell.rs`/`home.rs`/`settings.rs` therefore treated each toast as a page change and rebuilt the whole page. windui `Signal::set` always notifies (no equality check, `windui/src/signal.rs:704`), and `switcher` only reuses a row when the derived key is equal (`windui/src/ui/mod.rs:2818`, `:2841`).
- **Fix:** key switchers on a small derived fingerprint of the fields the page displays (`HomeKey`, `SettingsKey`) and bind frequently changing text (account line, status line) to `label_signal` instead of rebuilding. Page switches still rebuild, but toasts now touch only the bound label.
- **Side measurement:** 30 page-switch frames, before mean **87.23 ms** (sum 2617.04) vs after mean **72.01 ms** (sum 2160.34), roughly -17%. Single session per side, so treat as indicative rather than a stable benchmark.
- **Protocol trap:** confirm the clicked row exists in a screenshot. An earlier "0 full frames" result was a miss: `XDG_DATA_HOME` was a relative path, Home had no rows, and the click hit nothing. Always use an absolute data path and keep the `.instance.lock` in mind.
- **Rule:** never key a page-level switcher on a global event counter. Derive a key from what the page renders; bind animated/mutable text to a signal.

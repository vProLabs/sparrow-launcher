# t12 - Syncing a text field from state: do it in the build callback, not in Signal::map

- **Confidence:** MEASURED (before/after screenshots, `WINDUI_PROF` logs, windui source).
- **Bug:** after "Detect Java 21" succeeded, Settings showed the detected path in "Current" and the toast, but the editable path field still displayed the old bogus value. The old page rebuilt through `switcher(refresh, ...)` and re-read state, yet `java_input` was a plain `signal(initial)` that was never pushed.
- **Why not fix it in `refresh.map`:** a map closure runs while the signal runtime holds a shared `RefCell` borrow; calling `set` inside it panics (`windui/src/signal.rs:626` documents this). Mapping must be read-only.
- **Why not set it on every rebuild:** the user may be mid-edit; `refresh` also bumps for unrelated events, so unconditional assignment would erase typing.
- **What works:** keep a `synced_java: Rc<RefCell<Option<String>>>` marker holding the last persisted path already reflected in the field. In the switcher's build callback (which runs only when `SettingsKey` changes), if the key's path differs from the marker, update the marker and `java_input.set(path)` only when the field value differs. Normal rebuilds leave the field alone; a detection that changes `config.java_path` pushes the value immediately.
- **Evidence:** dataset with `config.java_path = "/nonexistent/java"`, click Detect Java 21.
  - before binary (`~/scratch/sparrow-before`): header `Account`, field stays `/nonexistent/java`, toast says detected Java 21 (`x-before-detect-early.png`);
  - after binary (`~/scratch/sparrow-after`): header `Accounts`, field shows `/usr/bin/java` immediately, same toast (`x-after-detect-early.png`).
- **Rule:** derive read-only keys/text in signals; push state into imperative widgets (text inputs, selections) from a build callback or event handler, guarded by a marker of the last synced value.

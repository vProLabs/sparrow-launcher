# t04 - secret-tool lookup blocks the UI thread for ~100 ms per call

- **Confidence:** MEASURED (`time secret-tool lookup ...` on this host; code path read).
- **Context:** Sparrow stores Microsoft refresh tokens through `secret-tool` (Linux). The keyring helper is spawned as a subprocess for every `lookup`, `store`, and `clear`.
- **Measurement:** `time secret-tool lookup sparrow-launcher smoke-nonexistent` (item absent) took `real 0m0.101s`. A present item is the same order of magnitude: process spawn plus D-Bus round-trip to the keyring daemon dominates.
- **What broke:** `refresh_session` in `src/ui/pages/accounts.rs` called `load_refresh_token` before spawning its worker, so clicking Refresh froze the window for about 0.1 s. Any other token read placed in a UI callback will do the same.
- **Fix:** acquire the auth guard on the UI thread (so duplicate clicks are rejected immediately), move the permit and the token read into the worker thread, and report missing/failed tokens as `AppEvent::Toast` events.
- **Rule:** never call `SecureStorage::{load,store,delete}` or `secret-tool` directly from a windui callback; they are blocking process spawns. Keep only guard acquisition and cheap config reads on the UI thread.
- **Not covered:** `remove_account` still calls `SecureStorage::delete` (~0.1 s) on the UI thread after a successful save. It is an explicit destructive action, not a hot path, but it could move to a worker the same way if removal ever feels sluggish.

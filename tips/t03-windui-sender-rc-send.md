# t03 - windui Sender is Send but Rc<Sender> is not

- **Confidence:** MEASURED (cargo check failed, fixed, cargo test passed).
- **Context:** Sparrow UI pages hold `Rc<windui::prelude::Sender<AppEvent>>` for UI callbacks. Manage Games fetched versions in `std::thread::spawn`.
- **What broke:** `std::thread::spawn(move || { tx.send(...) })` failed with `Rc<windui::prelude::Sender<AppEvent>> cannot be sent between threads safely`.
- **Cause:** `Rc` is !Send. windui `Sender` itself is Send+Clone (background_task example moves it into a thread).
- **Fix:** clone the inner sender before spawning: `let tx = (*tx).clone(); std::thread::spawn(move || { tx.send(...); });`
- **Rule:** keep `Rc<Sender>` for UI closures; cross a thread boundary only with a cloned `Sender`.

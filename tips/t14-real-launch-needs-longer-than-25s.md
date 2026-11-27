# t14 - A real Minecraft 1.21.1 launch needs more than 25 seconds to prove it reached the menu

- **Confidence:** MEASURED (two runs, logs on this host, 2026-11-22).
- **Believed:** `examples/e2e_install_launch.rs` with `SPARROW_E2E_SECS=25`
  is enough to prove the install/launch pipeline works.
- **What actually happened:** install itself was the slow part and was fine:
  3913 assets, 8 native jars, 1901 files downloaded, 2071 already present,
  591.7 s total on a cold cache. The launch then produced exactly one log line
  (`226 Datafixer optimizations took 1910 milliseconds`) in 25 s and was killed
  before the next line, so the example printed `E2E_LAUNCH_UNCONFIRMED` and
  exited 2. Nothing was broken in the launcher.
- **Rerun with `SPARROW_E2E_SECS=120`:** install revalidation took 5.6 s
  (nothing downloaded), Java 21 started, and `logs/latest.log` showed:
  `Setting user: SparrowTest`, `Backend library: LWJGL version 3.3.3+5`,
  `OpenAL initialized`, then block/sign/banner/shield armor-trim atlas creation.
  The process stayed alive the full 120 s and the example printed
  `E2E_LAUNCH_OK`. That is a real vanilla 1.21.1 main menu.
- **Measurement:** from `Datafixer Bootstrap` to `Setting user` was ~16 s on
  this machine, and `Backend library` came one second later. A cold, contended
  first launch can sit in datafixer/class loading past 25 s; the identical tree
  was still inside that window when the first run was killed.
- **Not a launcher bug:** `Failed to load library flite` / `libflite.so: cannot
  open shared object file` appears twice in `latest.log`. It is the narrator
  failing to load an optional system library, logged as ERROR but handled by
  Minecraft; the game continues to the menu. Do not treat it as an E2E failure.
- **Rule:** when proving a game launch, wait for a positive marker
  (`Backend library`, `OpenAL initialized`, atlas creation), not a fixed short
  lifetime. Keep the marker check; raise the default lifetime for manual runs.
- **Also verified by this run:** the E2E root stays under
  `~/scratch/sparrow-e2e`, the install layout is
  `games/1.21.1/{libraries,assets,natives,client.jar}` and
  `instances/e2e/`, and `DISPLAY=:1` / `WAYLAND_DISPLAY=wayland-0` were required
  for GLFW to create the window.

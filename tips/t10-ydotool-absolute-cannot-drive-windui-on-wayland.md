# t10 - ydotool absolute moves cannot drive a windui window under labwc

- **Confidence:** MEASURED (WAYLAND_DEBUG protocol dump, screenshots, repeated failed clicks).
- **Believed:** `ydotool mousemove --absolute x y` plus `ydotool click` is a fine way to click buttons in the app for before/after UI measurements.
- **Actual:** the app saw `wl_pointer.enter` once, at surface-local **(7, 509)** for a requested global position near (100, 300), then only `frame` events. It never received `wl_pointer.motion` or `wl_pointer.button`; clicks did nothing. Pointer acceleration and the extra output/surface transform make absolute coordinates meaningless here (`ydotool` itself warns: "You need to disable mouse speed acceleration for correct absolute movement").
- **What worked:** run the test binary against Xwayland and drive it with xdotool:
  - `setsid env -u WAYLAND_DISPLAY DISPLAY=:1 WINDUI_BACKEND=x11 ./sparrow-after ...`
  - `WID=$(xdotool search --name 'Sparrow Launcher' | tail -1)`
  - `xdotool windowactivate "$WID"` once, then `xdotool mousemove --window "$WID" X Y` + `xdotool click 1`.
  - Coordinates are client-window local; the WM titlebar is excluded (window at 200,65 with a 980x640 client area).
- **Verification:** `xdotool getmouselocation` and screenshots after each click; page switches and Detect Java both fired, and `WINDUI_PROF` logged real frames.
- **Gotchas:** stop the previous test instance first (`.instance.lock` silently prevents a second one); use an absolute `XDG_DATA_HOME` so the expected rows exist; take a screenshot before trusting a "0 frames" measurement.
- **Dead end cost:** hours of absolute sweeps produced no input events. Switch to the X11 backend early when a measurement needs a pointer.

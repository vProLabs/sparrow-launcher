# t15 - Final release binary: toasts are free, tab switches and Java detection are the only full repaints

- **Confidence:** MEASURED (release binary `sparrow-final2`, X11/XWayland,
  `WINDUI_PROF=1`, 2026-11-22 23:51–23:52).
- **Why this matters:** the earlier keyed-switcher work was measured on an
  intermediate binary. This records what the *shipped* release build does, so
  later changes can be compared against a real baseline rather than a guess.
- **Startup:** 2 full frames, 95.19 ms and 12.09 ms. RSS after startup
  ~18.4 MB. A 95 ms first frame is the winit/windui warm-up; the second is the
  steady-state frame.
- **Toast while idle (10 s):** 0 full frames, 2 CPU ticks over 10 s, all frames
  partial at 0.09–2.50 ms. A toast does not rebuild the page.
- **Java detection:** 1 full frame at 47.02 ms, then partials. Detection
  necessarily updates the Settings page once; it does not run per frame.
- **Tab switching:** remains the expensive operation (first switch ~115 ms,
  subsequent ~20 ms on the page-4 test; see `page4.log`) because a page's
  widgets are built in one go. It is a user-initiated, one-shot cost, not a
  continuous lag source.
- **Skin panel:** the 240x320 software raster is cached by path+mtime+size; the
  startup frames above include the default Steve skin. No separate re-render
  appears in steady state.
- **How to reproduce:** run the release binary with `DISPLAY=:1
  WINDUI_BACKEND=x11 WINDUI_PROF=1`, then `xdotool` clicks and read the
  `[prof] full` / `[prof] partial` lines. `~/scratch/sparrow-perf/xmeasure.sh`
  is the harness used here.
- **Rule:** measure the final stripped release binary, not a debug build. Debug
  builds of this UI are several times slower and will make you chase ghosts.

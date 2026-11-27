# t02 - windui audit baseline (Phase 0)

- **Confidence:** HIGH for cited API/feature facts (read-only audit of ~/scratch/sparrow-audit/wind-ui-rust @ a7d97bf, v0.34.0, subagent ses_dfbe563a5ffeGaWqD10Hl327b2). Size impact partly INFERRED until measured.
- **Pin:** windui `0.34.0`, commit `a7d97bf` (Cargo.toml:3). Use exact git rev in Sparrow Cargo.toml.

## Key APIs (FACT)
- **App/Window:** `App::new(...).icon/bg/renderer/frameless/theme/theme_handle/channel/on_shortcut/content/run`; `Window` builder similar. `App::channel::<Msg>(cb)->Sender<Msg>` for background->UI; `on_interval`.
- **UI:** `Element::col/row/stack/scroll/label/button/text_input/checkbox/switch/radio/slider/dropdown/dropdown_signal/combo_box/tabs/switcher/dialog/dialog_panel/...`; `visible_when`, `transition(Presence)`, `animate_height/layout/style`.
- **Lists:** `list/list_pill/list_signal`; `virtual_list(signal, row_h, row_fn)` requires fixed row height; `table_virtual`. `host_signal` rebuilds subtree - avoid for large dynamic lists.
- **Images:** `image/image_bytes/image_rgba/image_svg`; app owns decode/cache; SVG rasterized at physical size.
- **File dialogs:** `PickDialog` blocking; from event callbacks use `EventCtx::request_pick_*` or `defer_blocking` (debug-asserts not in dispatch). Linux uses rfd xdg-portal, kdialog fallback, `last_pick_failed()`.
- **Motion:** `MotionLevel::{Full,Reduced,Off}`, `motion_level/set_motion_level/movement_enabled`; Reduced makes movement instant.

## Features / Linux constraints (FACT)
- **Defaults:** `svg,d2d,wayland`. `svg` pulls resvg/usvg; `wayland` pulls wayland-client/protocols/cursor/xkbcommon-dl. Linux has unconditional x11rb, xim, ttf-parser, ab_glyph_rasterizer, rfd(xdg-portal), zbus.
- **Backend selection:** default X11; `WINDUI_BACKEND=wayland` opts native Wayland only if compiled with `wayland`; explicit failure falls back to X11. Resident mode uses X11/XWayland.
- **Native Wayland gaps:** no drag-out, no global hotkeys, no tray/resident integration, cannot set/query some window states/position; clipboard UI-thread constraint noted. X11 has XIM/XDND/hotkeys/tray modules.
- **Size risk:** zbus and svg/resvg may hurt <10MB target; measure early. Disable default features and enable minimal set; avoid `gpu`, `svg-text`, `image-formats` bundle, `tray` unless required.

## Action
- For Sparrow: `default-features=false`, evaluate minimal `wayland` + needed image formats; prefer PNG/RGBA for skins/icons to avoid svg. Confirm X11+Wayland session support via X11/XWayland acceptable per prompt; document native Wayland gaps.

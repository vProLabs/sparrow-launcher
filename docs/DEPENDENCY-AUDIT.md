# DEPENDENCY-AUDIT.md: Sparrow Launcher

## Status
Implemented. Direct dependencies were reduced to eight and feature flags
minimized. Security review of the resolved tree (RustSec comparison) is in
`docs/SECURITY-REVIEW.md`.

## Policy
- windui is the ONLY GUI framework.
- Prefer Rust std and OS APIs. Add deps only when essential for
  correctness/security.
- No Electron/Tauri/WebView/GTK app framework/egui/iced/Slint/unnecessary async
  runtime/large utility collections/custom crypto.
- Minimize features, inspect the transitive tree, measure size impact.

## Actual Direct Dependencies

| Crate | Version | Purpose | Why not std | Features | License |
|---|---|---|---|---|---|
| `windui` | git `a7d97bf` (v0.34.0) | Native GUI | required | `default-features=false, features=["wayland","d2d"]` | MIT OR Apache-2.0 |
| `serde` | 1 | JSON derive | no reflection/derive in std | `derive` | MIT OR Apache-2.0 |
| `serde_json` | 1 | Config/metadata JSON | manual JSON is unsafe | default | MIT OR Apache-2.0 |
| `sha1` | 0.10 | Mojang file verification | std has no SHA-1 | default | MIT OR Apache-2.0 |
| `getrandom` | 0.3 | Random suffix for generated IDs | OS RNG; on error the ID degrades to its nanosecond timestamp component | default | MIT OR Apache-2.0 |
| `ureq` | 3 | HTTPS client | std has no TLS/HTTP | `default-features=false, features=["rustls"]` | MIT OR Apache-2.0 |
| `zip` | 2 | Natives/archive extraction | std has no ZIP parser | `default-features=false, features=["deflate"]` | MIT |
| `png` | 0.18 | Skin decoding | std has no PNG decoder | default | MIT OR Apache-2.0 |

Dev-dependencies: `serde_json`, `zip` (same pins; fixture archives only).

No `tokio`, no `reqwest`, no full `image`, no `keyring` crate (Linux uses
`secret-tool` directly; Windows uses DPAPI), no `base64` (the few OAuth/base64
operations are implemented locally and unit-tested), no `url` (URLs are
validated by explicit scheme/host checks).

## windui Feature Evaluation (as built)

| windui feature | Decision | Reason |
|---|---|---|
| default `svg` | OFF | No SVG assets; the icon is a PNG embedded with `include_bytes!`. |
| default `d2d` | ON | Direct2D renderer on Windows, windui's intended Windows path (smoother than the GDI fallback). The gate is `all(windows, feature="d2d")`, so Linux is unaffected. Windows runtime not verified. |
| default `wayland` | ON | Linux native Wayland support; X11 sessions covered by windui's default backend. |
| `tray` | OFF | Not part of the product; avoids zbus. |
| `image-formats` | OFF | Skins are decoded with the minimal `png` crate. |
| `svg-text` | OFF | Not needed. |
| `gpu` | OFF | Skins are software-rendered into RGBA. |

## Rejected / Forbidden
- Electron, Tauri, WebView runtimes, GTK app frameworks, egui, iced, Slint.
- Bundled Java/Minecraft assets in the binary.
- Large general-purpose utility collections.
- Unnecessary async runtime.
- Disabling TLS verification or rolling custom crypto.

## Resolved-Tree Notes
- `ureq` with rustls pulls `rustls`, `ring`, `webpki-roots`, `rustls-pki-types`.
  TLS verification is on; `https_only(true)` is set on every client.
- `zip 2.6.1` is inside the affected range of RUSTSEC-2026-0367, but the
  vulnerable `ZipArchive::extract`/`set_permissions` APIs are never called; the
  project reads entries explicitly after its own path/size checks.
- `ring` carries an "unmaintained" advisory (RUSTSEC-2025-0007) through rustls;
  there is no maintained alternative in the current ureq/rustls path. Accepted
  as a residual supply-chain risk.
- `windui` is a pinned git dependency and therefore outside crates.io advisory
  coverage; the revision is fixed and reviewed at `a7d97bf`.

## Gate
- Every new direct dep requires: purpose, alternatives, feature flags, license,
  transitive impact, security posture.
- Before release: compare `cargo tree -e normal` against this table and re-check
  RustSec advisories. `cargo-audit` is not installed on the development host;
  the 2026-11-22 review compared the resolved versions against the advisory
  database manually.

# Official Microsoft sign-in with two methods, no third party names

## What we believed
The Python launcher already used a Microsoft official ID, so the Rust port
only needed to copy it. The brief also suggested a private Entra app was the
only clean path.

## What actually happened
The Python tree (`Documents/Sparrow-Launcher/launcher/auth.py:31`) defaults
to Prism Launcher's UUID `c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb`, not a
Microsoft first party ID. No `000000004` value exists anywhere in the Python
tree or its config. The user requirement is explicit anyway: zero third party
names, use Microsoft's original ID, two methods.

Live probing on 2026-11-23 confirmed the official path works:
* `POST login.live.com/oauth20_connect.srf` with
  `client_id=00000000402b5328`, `scope=service::user.auth.xboxlive.com::MBI_SSL`,
  `response_type=device_code` returns HTTP 200 with `user_code`,
  `device_code`, `verification_uri`.
* `GET login.live.com/oauth20_authorize.srf` with the same ID and
  `redirect_uri=https://login.live.com/oauth20_desktop.srf` returns HTTP 200
  with `<title>Sign in to Minecraft</title>`.
* The Entra v2 `devicecode` endpoint rejects the same ID with
  `unauthorized_client AADSTS700016`, so the v2 endpoints cannot be used with
  a first party ID. The legacy Live endpoints are the correct pair.

## What we changed
* `services/authentication/mod.rs`: default client ID is now
  `00000000402b5328` (Microsoft's Minecraft for Windows). Endpoints moved to
  `login.live.com/oauth20_connect.srf`, `oauth20_token.srf`,
  `oauth20_authorize.srf` with `redirect_uri=oauth20_desktop.srf` and scope
  `service::user.auth.xboxlive.com::MBI_SSL`. Added `authorize_url`,
  `exchange_authorization_code`, `extract_authorization_code` (full URL,
  query, fragment, bare code; error pages rejected). XBL `RpsTicket` preamble
  is `t=` for Live tokens. Device-code parse tolerates missing `interval`
  and `message`.
* `app/state.rs`: `MsSignInUi` gains `method` (`DeviceCode` or `Browser`) and
  `AwaitingBrowserCode` phase.
* `ui/pages/accounts.rs`: device-code flow unchanged in shape; added
  `use_browser_sign_in` (opens the Microsoft page, switches modal) and
  `complete_browser_sign_in` (paste address, exchange, shared `finish_sign_in`
  tail). Browser modal cancels the device-code poll loop on entry.
* `ui/shell.rs`: modal renders device-code steps or browser paste steps from
  `method`. Device panel gains "Use Browser Instead". Browser panel has paste
  field, "Complete Sign-In", "Open Microsoft". Late device-code events and
  late poll-loop cancellations are ignored while the browser modal is open.
* `main.rs`: `MsSignInCode` and `MsSignInCancelled` ignore stale device-code
  events when the browser modal owns the slot.
* Docs (`ARCHITECTURE.md`, `SECURITY.md`) and Settings hint now name the
  Microsoft first party ID instead of Prism.
* Tests: official-ID default, browser URL shape, paste parsing (URL, fragment,
  bare, error-page rejection). Full suite stays green.

Confidence: MEASURED (live endpoint probes above, fmt, clippy -D warnings,
110 lib plus 21 plus 16 integration tests, em-dash census 0).

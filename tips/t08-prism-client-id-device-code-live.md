# t08: Prism Launcher's public client ID still works for device-code sign-in

## What we believed

The legacy Sparrow used Prism Launcher's public Microsoft client ID as its
fallback. The open question was whether Microsoft still accepts that client ID
for the device-code flow in November 2026, or whether the app registration had
been revoked, rate-limited, or locked to specific scopes.

## What we ran

Sparrow's `MsAuthConfig::from_configured(None)` resolves to
`c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb`. The new probe
`examples/auth_probe.rs` calls `start_device_code` and prints only the
response metadata, never the user or device code:

```
cargo run --quiet --example auth_probe
OK: device code issued (expires_in=900s, interval=5s,
verification_uri=https://www.microsoft.com/link)
```

## What we learned

Microsoft accepted the client ID and issued a device code. Sparrow therefore
does not need the user to register or paste a client ID before the sign-in
button works; this is the "works out of the box" requirement.

This proves the client registration and the OAuth request encoding. It does
**not** prove the token exchange, Minecraft entitlement check, or refresh-token
rotation, because that requires a Microsoft account to approve the code. Those
paths remain code-verified only.

## What to do differently

Keep the built-in ID as the default and keep the config/env override. Treat
the client ID as a borrowed compatibility dependency, not as Sparrow-owned:
heavy use can be rate-limited and the registration can be revoked by Prism or
Microsoft at any time. If device-code start begins returning `invalid_client`,
the fallback is a Sparrow-owned registration, not another third-party ID.

Confidence: MEASURED for client-ID acceptance on 2026-11-22; UNVERIFIED for the
rest of the auth chain.

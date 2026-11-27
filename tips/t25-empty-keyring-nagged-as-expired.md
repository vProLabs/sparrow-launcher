# t25: An empty keyring nagged as expired on every startup

What we believed: the "Microsoft session expired. Sign in again in Accounts."
banner meant a stored token had just died.

What we found: `secret-tool lookup` for the `ms-refresh` entry returned
nothing, so there was no token at all (dead one cleared earlier, or the
envelope migration cleared a legacy plaintext entry). Startup restore still
ran, `load` gave `Ok(None)`, and the None error string contained "sign in
again", which `is_expired_session` matched. Result: every app start, and so
every rebuild-and-restart, re-showed the expired banner for a session that
was simply absent. Rebuilds never killed anything; restarts just re-nagged.

What we changed: `session.rs` reports a bare "no saved session for this
account" (kept free of the expired-session trigger phrases), and
`handlers/auth.rs` marks the account `RefreshFailed` silently in that case
instead of notifying. Real failures (invalid_grant, network, auth errors)
still banner. Secure storage itself was verified healthy with a
store/lookup/clear probe (removed after).

What to do differently: distinguish "nothing stored" from "stored but dead"
at the event boundary, and never let a quiet state re-notify on a timer or
restart loop. When matching error substrings, keep the sentinel strings
disjoint.

Confidence: MEASURED (live keyring lookup, code paths, full suite green).

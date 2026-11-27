# t17: `secret-tool clear` exits 1 when the item is absent, with empty stderr

**Believed:** a non-zero exit from `secret-tool clear` means the keyring failed,
so a delete helper can treat every non-zero status as an error.

**Measured** on Arch Linux, libsecret `secret-tool` from the distro package,
2026-11-23:

```
$ secret-tool clear service sparrow-launcher account nonexistent-test-xyz 2>/tmp/st.err
exit=1
stderr bytes=0
$ secret-tool lookup service sparrow-launcher account nonexistent-test-xyz 2>/tmp/st2.err
exit=1
stderr bytes=0
```

Both commands use exit 1 for "no such item" and print nothing. The same
`secret-tool` prints a message on real failures (locked collection, D-Bus
unavailable), so exit 1 plus empty stderr is an absence signal, not a failure.

**Why it matters:** Sparrow records a pending token-deletion marker before it
removes a Microsoft account and retries the delete at startup. If `clear` treats
"already gone" as an error, the marker never clears, every start retries the
same no-op, and the user sees a false "could not delete the saved session"
toast. The token was in fact deleted the first time.

**Do differently:** make delete idempotent. Mirror the lookup handling: success
is exit 0, or exit 1 with empty stderr. Only other statuses, or non-empty
stderr, are errors. Test the classifier directly instead of depending on a live
Secret Service.

**Landmine shape:** `lookup` already had this special case, so the absence
semantics were known in the codebase, but `delete` was written as
`if status.success() { Ok } else { Err }`. Two calls to the same CLI with the
same absence convention, only one handled. Check every subcommand, not just the
one with the visible error path.

Confidence: MEASURED for the exit status and empty stderr on this host; HIGH
for the failure-message behavior (documented by libsecret, not reproduced).

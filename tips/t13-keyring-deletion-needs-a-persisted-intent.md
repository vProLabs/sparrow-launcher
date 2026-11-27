# t13 - Deleting an account's keyring token must be recorded before the account row is saved away

- **Confidence:** HIGH (design verified by inspection and tests; failure path not
  reproduced against a real locked keyring).
- **Believed:** removing an account is "save the new account list, then delete the
  refresh token". If the delete fails, showing a toast is enough.
- **What actually goes wrong:** the account row is already gone from disk, so
  there is no record that the token must still be removed. A crash between the
  save and the delete, or a locked/misconfigured keyring, strands a long-lived
  refresh token that the user explicitly revoked. Re-adding the same Microsoft
  account does not clean it up; it reuses the same UUID.
- **Fix used in Sparrow:** `AppConfigFile.pending_token_deletions` stores the
  account id in the same save that removes the account row (the save is
  transactional, so a failed save rolls the marker back with the row). The
  keyring delete then runs off the UI thread. On success a
  `TokenDeletionSucceeded` event clears the marker. On failure the marker
  survives and startup retries the delete.
- **Trap in the retry:** the same Microsoft account can be signed in again
  before the retry runs, recreating the UUID. The retry must check live accounts
  and skip (and clear) the marker for any id that exists again; otherwise it
  deletes the new session.
- **Trap in the ordering:** never acquire the per-account refresh permit after
  the account row is saved. The removal path acquires it first and moves it into
  the delete thread, so a refresh cannot store a fresh token after the delete.
- **Rule:** for any credential that lives outside the state file, persist the
  intent to delete in the same transaction that removes the reference, and make
  the deletion idempotent and retryable.

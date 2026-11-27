# t18: `pkill -f <pattern>` kills the shell that contains the pattern

**Believed:** `pkill -f target/debug/sparrow-launcher` is a safe way to stop a
leftover GUI process after scripted screenshots, because the launcher's command
line contains that path and nothing else in the session does.

**Measured** 2026-11-23, bash on Arch Linux. The whole verification command was
a single `bash -c` string that itself contained the literal
`target/debug/sparrow-launcher` (once in the `pkill` pattern, once in the launch
path). Running it returned exit 143 with no output at all:

```
$ ... pkill -f target/debug/sparrow-launcher ... ./target/debug/sparrow-launcher ...
Exit code: 143 (SIGTERM)
```

143 is 128 + 15: SIGTERM. `pkill -f` matches against the full command line of
every process, and `bash -c` keeps the entire script as its command line. The
pattern matched the invoking shell itself, so `pkill` SIGTERMed its own parent
before the rest of the script ran. The launcher was already stopped by `kill
$(cat pidfile)` earlier in the same line, so nothing was lost, but the
screenshots and follow-up steps silently never happened.

**Related, same session:** `pgrep -a sparrow-launcher` printed

```
pgrep: pattern that searches for process name longer than 15 characters will result in zero matches
```

Linux `comm` is truncated to 15 bytes, so a long binary name is invisible to
`pgrep <name>` even when it is running. `pgrep -f` would find it.

**Do differently:** track the PID you spawned (`$!` into a file) and `kill` that
PID. If a pattern search is unavoidable, exclude yourself: for example
`pkill -f '[t]arget/debug/sparrow-launcher'` (the bracket trick makes the
pattern text differ from the matched text). Verify with an explicit
`pgrep -af` afterwards rather than assuming success.

**Landmine shape:** a tool whose argument is both the target and present in the
invoker's own command line. Any `pkill -f`, `killall -r`, or process-name
cleanup inside a script has this shape. The failure looks like a random early
exit with no error message, not like "killed the wrong process".

Confidence: MEASURED for the self-kill and exit 143; MEASURED for the 15-byte
`comm` warning. The bracket-trick fix is HIGH (standard `pkill`/regex behavior,
not re-run here).

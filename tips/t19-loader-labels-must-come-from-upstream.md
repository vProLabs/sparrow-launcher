# Loader version labels must come from upstream, never from list position

## What we believed

The Create Instance wizard needed exactly 3 loader versions labeled stable,
recommended, and latest, so `normalize_three` forced those three channel names
onto whatever entries the fetch happened to produce, in that order.

## What actually happened

For Minecraft 1.21.1 the Fabric meta endpoint returns newest first and marks
only the current stable build:

```
curl -s https://meta.fabricmc.net/v2/versions/loader/1.21.1
0.20.1 True
0.20.0 False
0.19.5 False
0.19.4 False
```

The old code found the stable build 0.20.1, deduplicated it, filled the list
with 0.20.0 and 0.19.5, then `normalize_three` relabeled positions 2 and 3.
The UI showed:

```
0.20.1 (stable)
0.20.0 (recommended)
0.19.5 (latest)
```

A version labeled latest was older than the version labeled stable, and two
unstable builds were presented as promoted channels. User reaction was
immediate and correct: the list was lying.

## Why the obvious fix is also wrong

Fabric's `stable` flag means "this is the current stable build", not "this
build is stable". Older entries are `false` even if they were stable when they
shipped. Relabeling them "beta" or "unstable" invents a claim the API does not
make. The honest display for older Fabric builds is no channel label at all.

## What we changed

* `src/services/minecraft/loaders.rs`: removed `normalize_three` and all
  positional relabeling. Each loader now maps its own upstream data:
  Fabric stable flag, Forge promotions `latest` and `recommended`, NeoForge
  literal `beta` or `alpha` suffix. The newest entry gets `latest` only
  because it really is the newest. Forge merges `latest, recommended` when
  both point at the same build. Older Fabric rows render as a bare version.
* Loader dropdown formats an empty channel as a bare version instead of
  `version ()`.
* `README.md` and the dialog header no longer promise stable/recommended/latest.

## Second landmine: maven metadata is not version ordered

NeoForge maven metadata tail measured on 2026-11-23:

```
26.3.0.114
26.1.2.128
26.3.0.115
26.1.2.129
```

Reversing the list does not sort it, and string sort puts 21.1.9 above 21.1.80.
The catalog now sorts by numeric component key, after stripping the Minecraft
version prefix for NeoForge legacy builds.

Confidence: MEASURED for the Fabric flags, the maven ordering, and the old UI
output. The fix is covered by unit tests on the pure option builders.

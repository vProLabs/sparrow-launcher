# Modern Minecraft natives are separate libraries, not a `natives` map

MEASURED 2026-11-22 while implementing Sparrow's install/launch pipeline.

## What we believed

The launcher reads a version JSON, looks at every library's `natives` object,
and extracts the classifier matching the current OS. That is what the classic
launcher did for years and what the schema still suggests.

## What actually happens

Real 1.21.1 metadata has **zero** libraries with a `natives` object. Natives are
ordinary library entries whose Maven coordinate carries the classifier:

```json
{
  "name": "org.lwjgl:lwjgl:3.3.3:natives-linux",
  "downloads": {
    "artifact": {
      "path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar",
      "sha1": "…",
      "url": "https://libraries.minecraft.net/…"
    }
  },
  "rules": [ { "action": "allow", "os": { "name": "linux" } } ]
}
```

Evidence (real metadata, saved at `~/scratch/1.21.1.json`):

```
python3 -c "import json;v=json.load(open('1.21.1.json'));print(len(v['libraries']), sum(1 for l in v['libraries'] if 'natives' in l))"
# 97 libraries, 0 natives maps
```

If the code only consumes `library.natives`, the install succeeds, `natives/`
stays empty, and the game dies at runtime with an LWJGL link error. Nothing in
the download phase reports an error, so the failure surfaces only after the user
presses Play. (Runtime symptom: MEDIUM, inferred from LWJGL's loader; the
empty-`natives/` outcome is MEASURED by building the task list from real
metadata: 56 allowed libraries, 8 of them native-classified, and the legacy
`natives` map yields none of them. We did not launch the game in this session.)

## Second trap: the rules do not pick an architecture

Windows metadata contains both `…:natives-windows` and
`…:natives-windows-arm64`, and **both** have `rules: [{allow, os:{name:"windows"}}]`.
Rule evaluation cannot distinguish them. The classifier suffix is the only
reliable signal: `-arm64` means aarch64, `-x86` means 32-bit x86, no suffix is
the x86_64 build on Windows/macOS. Linux ships only the generic build.

## What to do differently

- Treat a library as native when the 4th `:`-separated coordinate segment
  starts with `natives` (`group:artifact:version:classifier`).
- Download those jars like any other artifact, but extract them into
  `natives/` and exclude them from the classpath. Do not add them to `-cp`.
- Filter by the classifier suffix, not only by `rules`.
- Keep the legacy `natives`-map path for pre-1.19 metadata; both forms exist in
  the wild and a version may be installed from either.

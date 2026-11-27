# Windows code signing

Sparrow Launcher is currently unsigned. VirusTotal reports 0 detections, but
Windows SmartScreen can still show "Windows protected your PC" for unsigned or
low-reputation executables. A trusted signature is required to remove that
warning.

## Free trusted signing for open source (recommended)

SignPath Foundation provides free code signing for qualifying open-source
projects:

- Apply at https://signpath.org/
- Link the GitHub repository `vProLabs/sparrow-launcher`
- Create a SignPath project and pipeline
- Add the `SIGNPATH_API_TOKEN` secret to the GitHub repository
- Set `SIGNPATH_ORGANIZATION_ID` and `SIGNPATH_PROJECT_SLUG` in the workflow

The workflow in `.github/workflows/sign-windows.yml` builds the Windows binary,
uploads it as a GitHub artifact, and submits it to SignPath for signing.

## Self-signed builds (development only)

Self-signed certificates do not remove SmartScreen warnings for end users.
They are useful only for local testing or internal distribution where the
certificate is manually trusted.
EOF
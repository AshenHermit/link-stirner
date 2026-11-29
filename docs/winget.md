# WinGet distribution

WinGet package id: `AshenHermit.link-stirner`.

The tag-triggered workflow in `.github/workflows/release.yml` builds
`stirlink.exe`, attaches a zip to the GitHub Release, and then calls
`wingetcreate update AshenHermit.link-stirner --version <version> --urls <zip url>
--submit`. The GitHub Release tag, title, zip filename and installer URL all
keep the raw `v*` tag (e.g. `v0.1.0`). Only the WinGet manifest version drops
the leading `v` (e.g. tag `v0.1.0` → manifest version `0.1.0`), because WinGet
manifest versions must be numeric/dot-separated. The installer URL must match
the actual release tag exactly or it will 404.

<!-- 
## One-time manual step (required)

`wingetcreate update` can only modify a manifest that already exists in
`microsoft/winget-pkgs`. Before automatic updates work, a human must open the
initial manifest PR for version `0.1.0` (or the first released version) to
`microsoft/winget-pkgs` and it must be merged. Until then the workflow's update
step will fail or be skipped. After the first manifest is merged, later tags are
submitted automatically.

The installer URL in the manifest must point at the GitHub Release zip, e.g.
`https://github.com/AshenHermit/link-stirner/releases/download/v0.1.0/stirlink-v0.1.0-x86_64-windows.zip`.
The package installs `stirlink.exe` to `%LOCALAPPDATA%\stirlink\stirlink.exe`.

## Required secret

Add a repository secret named `WINGET_PAT`: a GitHub personal access token with
permission to open pull requests in `microsoft/winget-pkgs`. The workflow skips
the WinGet step when the secret is absent. No other secret names are used;
GitHub Releases use the built-in `secrets.GITHUB_TOKEN`.
-->
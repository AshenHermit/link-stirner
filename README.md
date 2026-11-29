<div align="center">

<img src="docs/assets/stirnerball.gif" alt="stirlink logo" width="256" />

*YOUR APP'S EGO IS TOO BIG FOR SHARED WINDOWS*

# stirlink

*Create named desktop launchers with a distinct taskbar icon — Windows, no admin rights*

[![Release](https://img.shields.io/github/v/release/AshenHermit/link-stirner?style=flat-square)](https://github.com/AshenHermit/link-stirner/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/AshenHermit/link-stirner/release.yml?style=flat-square)](https://github.com/AshenHermit/link-stirner/actions)
[![Rust](https://img.shields.io/badge/Rust-1.100%2B-orange?style=flat-square)](https://www.rust-lang.org)
[![Windows](https://img.shields.io/badge/Windows-x86__64-0078D6?style=flat-square&logo=windows&logoColor=white)](https://www.microsoft.com/windows)
![License: MIT](https://img.shields.io/badge/License-MIT-yellow?style=flat-square)

[Features](#features) • [Installation](#installation) • [Quick start](#quick-start) • [Commands](#commands) • [How it works](#how-it-works) • [Development](#development)

</div>

A small Windows CLI and interactive TUI that turns any command into a real Desktop shortcut with its **own icon and its own taskbar button**. Each launcher is a JSON config; `stirlink` writes a `.lnk` that starts your app through one universal binary and stamps the app's window so Windows gives it a separate, custom-branded taskbar identity.

> [!NOTE]
> A shortcut's icon and AppUserModelID alone do not change the icon of the *running* window (this is easy to verify with VS Code). `stirlink` sets all four AppUserModel window properties on the app's `HWND`, which is the recipe that actually works.

## Features

- **One binary, many links** — every launcher is a tiny JSON file; no helper scripts beside the shortcut.
- **Real taskbar identity** — separate taskbar button and custom icon for the running app, not just the `.lnk`.
- **PNG or ICO icons** — `.ico` files are used as-is; PNGs are resized into a multi-size ICO (16–256px) and cached by link id.
- **Stable shortcuts** — `.lnk` files always target the fixed install path, so moving the repo or rebuilding never breaks a link.
- **Smart exe resolution** — resolves commands via `where.exe` and prefers a real `.exe` over `.cmd`/`.bat` shims (the VS Code case).
- **Safe edits** — `edit` validates inputs and writes the shortcut before the config, with rollback on failure.
- **Self-diagnosis** — `doctor` reports missing executables/icons, stale or missing shortcuts, and the real Windows version.
- **CLI + TUI** — scriptable subcommands, or run with no arguments for a guided interactive menu.
- **No admin rights, no PATH changes, no daemon** — every invocation is a short-lived process.

## Installation

> [!IMPORTANT]
> `stirlink` is Windows-only (x86_64).

### GitHub Release

Download `stirlink-vX.Y.Z-x86_64-windows.zip` from the [latest release](https://github.com/AshenHermit/link-stirner/releases), extract `stirlink.exe`, then install it to its fixed location:

```powershell
stirlink install --self
```

This copies the executable to `%LOCALAPPDATA%\stirlink\stirlink.exe`. All shortcuts target that path, so releases and repo moves never break links. If you already have the binary elsewhere, use `stirlink install --from C:\path\to\stirlink.exe`.

<!--
### WinGet

```powershell
winget install AshenHermit.link-stirner
```

The package installs to the same fixed path. See [docs/winget.md](docs/winget.md) for distribution details.

> [!WARNING]
> The initial WinGet manifest must be submitted to and merged in `microsoft/winget-pkgs` once by a human before automatic updates work. Until then, use the release zip.
-->

### npm

The binary is also published as `@ashenhermit/link-stirner`:

```powershell
npm install -g @ashenhermit/link-stirner
```

This puts `stirlink` on your PATH via npm's global bin directory. A
`postinstall` script fixes the generated command shims so they call the
packaged `.exe` directly; no PATH edit is needed. After publishing a new
release, remove an older global install first (`npm uninstall -g
@ashenhermit/link-stirner`) if reinstalling reports `EEXIST` on the shim.

## Quick start

Create a launcher for a work project:

```powershell
stirlink create vscode-work --name "Work Project" --icon .\work.ico --exec code --args "C:\Projects\Work"
```

Create one with a PNG icon (converted and cached automatically):

```powershell
stirlink create fresh-personal --name "Personal Project" --icon .\personal.png --exec fresh --args "C:\Projects\Personal --restore"
```

> [!TIP]
> `--args` is a single string passed to the app verbatim, so quote paths with spaces inside it.

Then double-click the new `Work Project (vscode-work)` shortcut on the Desktop. The app starts, and `stirlink` waits for its window (up to 30 seconds) before applying the taskbar identity.

Check everything is healthy at any time:

```powershell
stirlink doctor
```

## Commands

| Command | Description |
| --- | --- |
| `create <id>` | Write `%APPDATA%\stirlink\links\<id>.json` and the Desktop `.lnk` in one step. Flags: `--name`, `--icon`, `--exec`, `--args`, `--cwd`, `--force`, `--via-conhost`. |
| `remove <id>` | Delete a link config, cached icon, and Desktop shortcut. Idempotent. |
| `edit <id>` | Change `name`, `icon`, `exec`, `args`, or `cwd` of an existing link. Changing `exec` re-detects console/GUI mode; icon edits refresh the shell icon cache. |
| `list` | Show all configured links as an aligned table. |
| `run <id>` | Run a link's executable directly (same path as the shortcut). |
| `sync` | Rewrite all Desktop `.lnk` files from their configs. |
| `doctor` | Report missing exes/icons, bad JSON, stale or missing shortcuts, and Windows version. |
| `install --self` | Copy the running exe to `%LOCALAPPDATA%\stirlink\stirlink.exe`. `install --from <path>` copies from a given path. |
| `stirlink` *(no arguments)* | Open the interactive mini-TUI with guided prompts. |
| `--launch <id>` | Hidden internal mode used by Desktop shortcuts: start the app, wait for its window, set the taskbar-identity properties, then exit. |

Run `stirlink --help` or `stirlink <command> --help` for full flag details.

### Creating links

All of `--name`, `--icon`, `--exec`, and `--args` are required for `create`; the id must match `[a-z0-9-]+`. If a link already exists, `create` refuses to overwrite it unless `--force` is passed.

```powershell
stirlink create dev-tools --name "Dev Tools" --icon .\tools.png --exec cmd --args "/k cd C:\Tools" --cwd C:\Tools --force
```

Console apps (PE subsystem CUI, e.g. `fresh.exe`) are detected automatically and
launched through `conhost.exe`, giving them a dedicated `ConsoleWindowClass`
window and their own taskbar button instead of grouping with other consoles.
GUI apps (subsystem GUI, like VS Code) are launched directly. `--via-conhost`
forces the dedicated-console mode when auto-detection is not enough. The launch
mode picks the real window (skipping the zero-sized `PseudoConsoleWindow`
placeholder) and re-stamps the identity repeatedly for several seconds, because
apps like Fresh clear their AppID during an extended startup.

### Editing links

Only the flags you pass are changed; everything else is preserved:

```powershell
stirlink edit vscode-work --name "Work (main)"
```

The `--icon` prompt takes a **source image** (`.ico` or PNG), not an already-cached `.ico` path. If you rename a link, run `stirlink sync` to rewrite its shortcut filename.

### Interactive mode

Running `stirlink` with no arguments opens a menu:

```text
? What would you like to do?
  create
  remove
  edit
  list
  run
  sync
  doctor
  exit
```

The prompts collect input and call the same command functions as the CLI, so both paths behave identically.

## How it works

### Files and locations

| Path | Contents |
| --- | --- |
| `%APPDATA%\stirlink\links\<id>.json` | One config per link (`id`, `name`, `icon`, `exec`, `args`, `cwd`, `app_id`, `via_conhost`, `window_match`, `created_at`). |
| `%APPDATA%\stirlink\icons\<id>.ico` | Cached icon prepared from the source image. |
| `%LOCALAPPDATA%\stirlink\stirlink.exe` | Fixed install location targeted by every shortcut. |
| `%USERPROFILE%\Desktop\<name> (<id>).lnk` | Shortcut: display name in the filename, id in parentheses for uniqueness. |

The `.lnk` description also uses the display name. Configs are written atomically (temp file plus rename). `APPDATA` and `LOCALAPPDATA` are read on every call, which also makes the logic testable without a real Desktop.

### Shortcut and taskbar identity

Each `.lnk` targets the installed `stirlink.exe` with the argument `--launch <id>`. When clicked, the hidden launch mode:

1. Loads the config and resolves the executable.
2. Starts the app with `CreateProcessW`.
3. Finds the app's main window — following descendant processes (important for VS Code, whose window belongs to a grandchild) and tolerating OS reparenting by comparing process image paths. Windows created by this launch are preferred over the app's other open windows, and the first path argument (for example a project folder) is used as a soft title hint, so one VS Code process with several windows stamps the right one. An explicit `window_match` field overrides the derived hint; the largest matching visible window wins as the final tie-breaker.
4. Sets all four AppUserModel properties through `SHGetPropertyStoreForWindow`: **AppUserModel.ID**, **RelaunchCommand**, **RelaunchDisplayNameResource**, and **RelaunchIconResource**. The last three must be written together or Windows ignores the custom icon.
5. Exits. No background process remains.

The default AppUserModelID is `Stirlink.<PascalCase(id)>`, e.g. `vscode-work` → `Stirlink.VscodeWork`.

### Icon handling

- `.ico` input is copied verbatim to the cache.
- Other images are decoded, resized with Lanczos3 to 16/32/48/64/128/256 px, and encoded as one multi-image ICO.
- `remove` deletes the cached icon along with the config and shortcut.

### Executable resolution

`--exec` is resolved via `where.exe`. A real `.exe` is preferred over extensionless bash shims and `.cmd`/`.bat` wrappers; for a shim, a sibling `.exe` with the same stem is searched in the shim's directory and its parent.

## Troubleshooting

`stirlink doctor` prints one ✓/✗ line per check:

```text
doctor: Windows 10.0.26100
doctor: 3 link(s) checked
  ✗ executable resolvable: old-tool
  ✓ cached icon present: 3 ok
  ✓ desktop shortcut present: 3 ok
  ✓ shortcut target current: 3 ok
```

| Symptom | Fix |
| --- | --- |
| Link's app has the wrong taskbar icon | Make sure you launched it from the Desktop shortcut, not from a terminal. Re-run `stirlink sync` if you changed the name or icon. |
| `doctor` reports a stale shortcut target | `stirlink install --self`, then `stirlink sync`. |
| `doctor` reports a missing executable | Update `--exec` with `stirlink edit <id> --exec <new>`; the exe must be on PATH or given by full path. |
| No visible window / launch times out | Some apps do not create a normal window. Use `window_match` in the config to target the right title/class, or use `stirlink run <id>` as a plain launcher. |
| `create` says "link already exists" | Use `stirlink create ... --force` or `stirlink edit <id>`. |
| Shortcut targets a missing launcher | Run `stirlink install --self` (required before using Desktop shortcuts). |

Exit codes: `0` success, `1` input/config error, `2` Windows/COM/system error.

## Development

Requires Rust 1.100+ with the `x86_64-pc-windows-msvc` target. pnpm scripts wrap cargo:

```powershell
pnpm dev                     # cargo run -- (add args after --, e.g. pnpm dev -- doctor)
pnpm build:debug             # cargo build
pnpm build:release           # cargo build --release --target x86_64-pc-windows-msvc
pnpm test                    # cargo test
```

Or use cargo directly. Unit tests cover config validation, CLI parsing, icon conversion, shortcut paths, and window matching; end-to-end taskbar behavior needs manual verification on Windows.

Pushing a `v*` tag triggers `.github/workflows/release.yml`, which builds the release binary, publishes a GitHub Release with the zip, publishes to npm, and (once enabled and the manifest exists) submits a WinGet update.

The previous Node-based CLI was removed; its README is preserved at [docs/legacy-fresh-launcher.md](docs/legacy-fresh-launcher.md). The native design is documented in [docs/superpowers/specs/2026-11-29-link-stirner-design.md](docs/superpowers/specs/2026-11-29-link-stirner-design.md).

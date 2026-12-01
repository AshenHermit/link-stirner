<div align="center">

<img src="docs/assets/stirnerball.gif" alt="stirlink logo" width="256" />

*YOUR APP'S EGO IS TOO BIG FOR SHARED WINDOWS*

# stirlink

*Create named desktop launchers with a distinct taskbar icon — Windows, no admin rights*

[![Release](https://img.shields.io/github/v/release/AshenHermit/link-stirner?style=flat-square)](https://github.com/AshenHermit/link-stirner/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/AshenHermit/link-stirner/release.yml?style=flat-square)](https://github.com/AshenHermit/link-stirner/actions)
[![Windows](https://img.shields.io/badge/Windows-x86__64-0078D6?style=flat-square&logo=windows&logoColor=white)](https://www.microsoft.com/windows)
![License: MIT](https://img.shields.io/badge/License-MIT-yellow?style=flat-square)

[Features](#features) • [Installation](#installation) • [Interactive mode](#interactive-mode) • [CLI](#cli) • [Troubleshooting](#troubleshooting)

</div>

`stirlink` turns any command into a Desktop shortcut with its **own icon and its own taskbar button**. Click it — your app opens with a separate, custom-branded taskbar identity. No admin rights, no PATH changes, no background daemon.

**Just run `stirlink` with no arguments.** Interactive menu guides you through creating and managing launchers. CLI exists for scripting.

Technical details: [docs/TECHNICAL.md](docs/TECHNICAL.md).

## Features

- **Interactive menu — the main way to use `stirlink`.** Pick an action, answer prompts, done.
- Separate taskbar button and custom icon for the **running app**, not just the shortcut.
- ICO or PNG icons — PNGs converted automatically. Icons can also be an `http(s)` URL; the image is downloaded and cached automatically.
- Shortcuts keep working across rebuilds and repo moves.
- Console and GUI apps both get their own taskbar identity.
- `doctor` checks your launchers and reports problems.
- CLI available for scripts and power users.

## Installation

> [!IMPORTANT]
> Windows only (x86_64).

Download `stirlink-vX.Y.Z-x86_64-windows.zip` from the [latest release](https://github.com/AshenHermit/link-stirner/releases), extract `stirlink.exe`, then install it:

```powershell
stirlink install --self
```

Or via npm:

```powershell
npm install -g @ashenhermit/link-stirner
```

## Interactive mode

Run `stirlink` with no arguments. Menu appears:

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

Pick `create`. Answer five prompts: `id`, `name`, `icon`, `exec`, `args`.

```text
? id: vscode-work
? name: Work Project
? icon: C:\Icons\work.ico
? exec: code
? args: C:\Projects\Work
```

Done. New `Work Project (vscode-work)` shortcut appears on the Desktop. Double-click it — app opens with its own taskbar button and icon.

> [!TIP]
> `args` is a single string passed to the app verbatim, so quote paths with spaces inside it.

Other menu actions:

- `remove` — prompts for `id`, deletes launcher and shortcut.
- `edit` — prompts for fields with current values as defaults; empty input keeps the value.
- `list` — shows all launchers.
- `run` — prompts for `id`, runs app directly.
- `sync` — recreates Desktop shortcuts.
- `doctor` — checks launchers for problems.
- `exit` — closes menu.

Prompts call the same code as CLI commands. No separate behavior.

## CLI

For scripts and quick one-offs:

| Command | Description |
| --- | --- |
| `create <id>` | Create a launcher and its Desktop shortcut. Needs `--name`, `--icon`, `--exec`, `--args`; optional `--cwd`, `--force`. |
| `remove <id>` | Delete a launcher and its shortcut. |
| `edit <id>` | Change name, icon, executable, args, or working directory. |
| `list` | Show all launchers. |
| `run <id>` | Run an app directly, without the shortcut. |
| `sync` | Recreate all Desktop shortcuts from their configs. |
| `doctor` | Check launchers for problems. |
| `install --self` | Install the binary to its fixed location (required before using shortcuts). |

```powershell
stirlink create vscode-work --name "Work Project" --icon .\work.ico --exec code --args "C:\Projects\Work"
```

`--icon` also accepts an `http(s)` URL. The image is downloaded once and cached under `%APPDATA%\stirlink\icons` as a `.ico`:

```powershell
stirlink create vscode-work --name "Work Project" --icon https://example.com/icon.png --exec code --args "C:\Projects\Work"
```

Run `stirlink --help` or `stirlink <command> --help` for flag details.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| Wrong taskbar icon | Launch from the Desktop shortcut, not a terminal. Run `stirlink sync` after changing name or icon. |
| `doctor` reports stale shortcut | `stirlink install --self`, then `stirlink sync`. |
| `doctor` reports missing executable | `stirlink edit <id> --exec <new>`; exe must be on PATH or given by full path. |
| App window never appears | Some apps have no normal window. See [docs/TECHNICAL.md](docs/TECHNICAL.md), or use `stirlink run <id>`. |
| "Link already exists" | Use `--force` or `stirlink edit <id>`. |
| Shortcut targets missing launcher | Run `stirlink install --self`. |

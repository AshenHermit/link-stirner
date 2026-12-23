<div align="center">

<img src="docs/assets/stirnerball.gif" alt="stirlink logo" width="256" />

*YOUR APP'S EGO IS TOO BIG FOR SHARED WINDOWS*

# stirlink

*Create named desktop launchers with a distinct taskbar icon — Windows, no admin rights*

[![Release](https://api.badges.ashen-hermit.space/api/v1/generate?_processor=eyJ2ZXJzaW9uIjoxLCJkYXRhc291cmNlcyI6W3sibmFtZSI6InNoaWVsZHMiLCJ1cmwiOiJodHRwczovL2ltZy5zaGllbGRzLmlvL2dpdGh1Yi92L3JlbGVhc2UvQXNoZW5IZXJtaXQvbGluay1zdGlybmVyP3N0eWxlPWZsYXQtc3F1YXJlIn1dLCJjb2RlIjoibGV0IHRhZ05hbWUgPSBBcnJheS5mcm9tKGRhdGFzb3VyY2VzW1wic2hpZWxkc1wiXS5yb290LmdldEVsZW1lbnRzQnlUYWdOYW1lKFwidGV4dFwiKSkucG9wKCkudGV4dENvbnRlbnQ7IiwiZXhwcmVzc2lvbk1vZGUiOnsidGV4dCI6dHJ1ZX0sImV4cHJlc3Npb25zIjp7InRleHQiOiJgcmVsZWFzZTogJHt0YWdOYW1lfWAifX0&animation=idle&color=%234e4e4e&format=webp&gradient=none&height=60&opacity=1&template=dna-badge&text=text&textColor=%23e9e9e9)](https://github.com/AshenHermit/link-stirner/releases)
[![Build](https://api.badges.ashen-hermit.space/api/v1/generate?_processor=eyJ2ZXJzaW9uIjoxLCJkYXRhc291cmNlcyI6W3sibmFtZSI6InNoaWVsZHMiLCJ1cmwiOiJodHRwczovL2ltZy5zaGllbGRzLmlvL2dpdGh1Yi9hY3Rpb25zL3dvcmtmbG93L3N0YXR1cy9Bc2hlbkhlcm1pdC9saW5rLXN0aXJuZXIvcmVsZWFzZS55bWw_c3R5bGU9ZmxhdC1zcXVhcmUifV0sImNvZGUiOiJsZXQgZGVwbG95U3RhdGUgPSBkYXRhc291cmNlc1tcInNoaWVsZHNcIl0ucm9vdC5nZXRFbGVtZW50c0J5VGFnTmFtZShcInRleHRcIilbMV0udGV4dENvbnRlbnQ7XG5sZXQgYW5pbWF0aW9uID0gXCJ3aGVlbC1zcGluXCI7XG5sZXQgaW5kaWNhdG9yQ29sb3IgPSBcIiNBNkZGN0RcIjtcbmlmIChkZXBsb3lTdGF0ZSA9PSBcImZhaWxpbmdcIil7XG5cdGFuaW1hdGlvbiA9IFwid2hlZWwtc3Bpbi1nbGl0Y2hcIjtcblx0aW5kaWNhdG9yQ29sb3IgPSBcIiNGRjRDNzJcIjtcbn1cbmVsc2UgaWYgKGRlcGxveVN0YXRlID09IFwicnVubmluZ1wiIHx8IGRlcGxveVN0YXRlID09IFwicGVuZGluZ1wiKXtcblx0YW5pbWF0aW9uID0gXCJ3aGVlbC1zcGluLWZhc3RcIjtcblx0aW5kaWNhdG9yQ29sb3IgPSBcIiNGRkJENEVcIjtcbn1cbmVsc2UgaWYgKGRlcGxveVN0YXRlID09IFwiY2FuY2VsbGVkXCIgfHwgZGVwbG95U3RhdGUgPT0gXCJza2lwcGVkXCIgfHwgZGVwbG95U3RhdGUgPT0gXCJ1bmtub3duXCIpe1xuXHRhbmltYXRpb24gPSBcIndoZWVsLXN0aWxsXCI7XG5cdGluZGljYXRvckNvbG9yID0gXCIjNTU1XCI7XG59IiwiZXhwcmVzc2lvbk1vZGUiOnsidGV4dCI6dHJ1ZSwiYW5pbWF0aW9uIjp0cnVlLCJpbmRpY2F0b3JDb2xvciI6dHJ1ZX0sImV4cHJlc3Npb25zIjp7InRleHQiOiJgYnVpbGQ6ICR7ZGVwbG95U3RhdGV9YCIsImFuaW1hdGlvbiI6ImFuaW1hdGlvbiIsImluZGljYXRvckNvbG9yIjoiaW5kaWNhdG9yQ29sb3IifX0&animation=none&format=gif&frameColor=%23494949&height=60&indicatorColor=%23A6FF7D&jitter=no&template=washing-machine-badge&text=text&textColor=%23e8e6df)](https://github.com/AshenHermit/link-stirner/actions)
[![Windows](https://api.badges.ashen-hermit.space/api/v1/generate?animation=jitter&color=%23867ec1&earsPosition=center&format=webp&height=60&left=Windows&right=x86_64&template=garrison-cat-badge&textColor=%23e8e6df)](https://www.microsoft.com/windows)
![License: MIT](https://api.badges.ashen-hermit.space/api/v1/generate?format=png&height=200&template=berserk&text=LICENSE%3A+MIT&textColor=%23000000)
![Rust](https://api.badges.ashen-hermit.space/api/v1/generate?animation=idle&color=%23D0835D&format=webp&height=90&left=Rust&right=1.100&template=crab-badge&textColor=%23a64604)

[Features](#features) • [Installation](#installation) • [Interactive mode](#interactive-mode) • [CLI](#cli) • [Troubleshooting](#troubleshooting)

<img src="docs/output.webp" style="image-rendering: pixelated;" alt="screenshot" height="400" />

</div>

`stirlink` turns any command into a Desktop shortcut with its **own icon and its own taskbar button**. Click it — your app opens with a separate, custom-branded taskbar identity. No admin rights, no PATH changes.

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

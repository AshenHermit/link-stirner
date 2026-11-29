# stirlink

Windows-only CLI + mini TUI that creates named desktop launchers ("links").
Each link is a small JSON config; `stirlink` writes a real `.lnk` on the Desktop
with a custom icon and a distinct taskbar identity (separate taskbar button and
custom icon for the running app).

## Install

Download the zip from the latest GitHub Release, extract `stirlink.exe`, then:

```powershell
stirlink install --self
```

This copies the executable to the fixed path `%LOCALAPPDATA%\stirlink\stirlink.exe`.
Shortcuts always target that path, so releases and repo moves never break links.
`install --from <path>` is also available. No PATH changes, no admin rights.

A WinGet package is available as `AshenHermit.link-stirner` once the initial
manifest has been accepted into `microsoft/winget-pkgs` (see [docs/winget.md](docs/winget.md)).

## Commands

| Command | Description |
| --- | --- |
| `create <id>` | Write `%APPDATA%\stirlink\links\<id>.json` and the Desktop `<id>.lnk` in one step. Flags: `--name`, `--icon`, `--exec`, `--args`, `--cwd`, `--force`. |
| `remove <id>` | Delete a link config and its Desktop shortcut (idempotent). |
| `edit <id>` | Change name, icon, exec, args, or cwd of an existing link. |
| `list` | Show all configured links. |
| `run <id>` | Run a link's executable directly. |
| `sync` | Rewrite all Desktop `.lnk` files from the configs. |
| `doctor` | Report missing exes/icons, bad JSON, stale or missing shortcuts, and Windows version. |
| *(no arguments)* | Interactive mini TUI with guided prompts. |
| `install --self` | Copy the running exe to `%LOCALAPPDATA%\stirlink\stirlink.exe`. `install --from <path>` copies from a given path. |
| `--launch <id>` | Hidden internal mode used by the Desktop `.lnk`: start the app, wait for its window, set the four taskbar-identity properties, then exit. Requires `install --self` first. |

## Examples

```powershell
stirlink create vscode-work --name "Work Project" --icon .\work.ico --exec code --args "C:\Projects\Work"
```

```powershell
stirlink create fresh-personal --name "Personal Project" --icon .\personal.png --exec fresh --args "C:\Projects\Personal --restore"
```

The second example shows PNG input: `stirlink` resizes the PNG and converts it
to a multi-image `.ico`, cached at `%APPDATA%\stirlink\icons\<id>.ico`.
Existing `.ico` files are copied verbatim.

## Notes

- Desktop shortcut files are named `<display name> (<id>).lnk` (e.g.
  `Work Project (vscode-work).lnk`), so `--name` shows on the Desktop while the
  id keeps it unique. The `.lnk` description also uses the display name. If the
  name changes, run `stirlink sync` to rewrite the shortcut file.
- `--force` on `create` overwrites an existing link config and shortcut.
- `--exec` is resolved via PATH, preferring a real `.exe` over extensionless
  bash shims and `.cmd` wrappers (the VS Code case).
- The `edit` icon prompt takes a source image path (`.ico` or PNG), not an
  already-cached `.ico` path.
- `--launch <id>` is an internal mode invoked by the shortcut. It requires the
  installed binary at `%LOCALAPPDATA%\stirlink\stirlink.exe`; run
  `stirlink install --self` first.
- On the first release, the initial WinGet manifest PR must be opened manually
  and merged before automatic updates work. See [docs/winget.md](docs/winget.md).

## Development

Requires Rust with the `x86_64-pc-windows-msvc` target. pnpm scripts wrap cargo:

```powershell
pnpm dev                     # cargo run -- (add args after --, e.g. pnpm dev -- doctor)
pnpm build:debug             # cargo build
pnpm build:release           # cargo build --release --target x86_64-pc-windows-msvc
pnpm test                    # cargo test
```

Or run cargo directly. The old Node CLI was removed; its README is preserved at
[docs/legacy-fresh-launcher.md](docs/legacy-fresh-launcher.md).

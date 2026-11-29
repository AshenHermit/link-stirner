# link-stirner / stirlink — design

Date: 2026-11-29
Branch: `link-stirner`
Repo: https://github.com/AshenHermit/link-stirner.git

## Intent

Windows-only CLI + mini TUI that manages named desktop launchers ("links").
One universal native executable `stirlink.exe` replaces the pile of ad-hoc
Node scripts in `fresh-launcher`. Each link is a small JSON config; the tool
creates/refreshes a real `.lnk` on the Desktop with a custom icon and a
distinct taskbar identity (separate taskbar button, custom icon).

Motivation from prior session: a shortcut's icon/app-id alone does not change
the icon of a *running* window (verified for VS Code). The working recipe is
to set four window properties via `SHGetPropertyStoreForWindow` on the app's
HWND: AppUserModel.ID (pid 5), RelaunchCommand (pid 2),
RelaunchDisplayNameResource (pid 4), RelaunchIconResource (pid 3). The last
three must be set together or the icon is ignored. `fresh-launcher` proved
this with a PowerShell helper; `stirlink` does it natively.

## Goals

- One `stirlink.exe` for every command; JSON config per link.
- Commands: `create <id>`, `remove <id>`, `edit <id>`, `list`, `run <id>`,
  `sync`, `doctor`, `install --from <path>`; no args → interactive mini TUI
  with guided prompts.
- `create` writes `%APPDATA%\stirlink\links\<id>.json` and the Desktop `.lnk`
  in one step. Desktop = `SHGetKnownFolderPath(FOLDERID_Desktop)`.
- `--icon` accepts `.ico` (used as-is) or PNG (resized + converted to
  multi-image `.ico`). Result cached next to config:
  `%APPDATA%\stirlink\icons\<id>.ico`.
- `--exec` resolved via PATH; like prior resolver, prefer a real `.exe` over
  extensionless bash shims and `.cmd` wrappers (VS Code case).
- Launcher target: `stirlink.exe` itself with a hidden internal mode
  `--launch <id>`, which starts the app, waits for its main window, sets the
  four properties, then exits. No helper `.ps1` files next to the shortcut.
- `sync` rewrites all Desktop `.lnk`s from configs; `doctor` reports missing
  exes/icons, bad JSON, stale/missing shortcuts, and Windows version.
- Release automation: tag `v*` → GitHub Actions → `cargo build --release`
  (x86_64-pc-windows-msvc) → zip → GitHub Release → WinGet manifest update
  via `wingetcreate` (PR to `microsoft/winget-pkgs`).

## Non-goals / anti-goals

- Not a general-purpose launcher for arbitrary Windows apps with unusual
  single-instance/IPC launch semantics beyond what `--exec`/`--args` cover.
- No admin rights, no patching VS Code installation, no DLL injection.
- No daemon / background service. Each invocation is a short-lived process.
- No Linux/macOS support; Windows-only is fine.
- Not a byte-for-byte rewrite of `fresh-launcher`; that project stays as-is.
  New work lands on branch `link-stirner` in the same repo.

## Constraints

- Rust 1.100 available; `rustup` not on PATH (toolchain already installed).
- Empty git history in this branch beyond `master`; remote is the new URL.
- COM interop must stay unsafe-isolated and Windows-only (`#[cfg(windows)]`).
- Minimal dependency set: `windows` (COM/shell), `image` + `ico` (PNG→ICO),
  `dialoguer` + `console` (TUI), `serde` + `serde_json` (configs), `clap`
  (subcommands + flags), `which` (PATH resolution). No heavy UI framework.
- WinGet first submission cannot be fully automated: initial manifest PR to
  `microsoft/winget-pkgs` must be opened once by a human and merged. Later
  versions can be updated by `wingetcreate update` with a PAT.

## Approaches considered

1. **Native Rust exe + JSON configs (chosen).** `.lnk` written with COM
   (`IShellLinkW`, `IPropertyStore`); taskbar identity via four window
   properties set from the same exe in `--launch` mode. One binary, no
   scripts, config-driven. Trades off Windows COM unsafe code and a small
   build-time dependency set.
2. **Port current Node CLI unchanged.** Faster but keeps script-per-command
   model the user explicitly wants to leave.
3. **Patch VS Code install / use external icon tools.** Works visually but
   global, admin-requiring, and resets on update — rejected earlier.

## How it gets built (decided)

- **Crate layout:** single binary crate; modules `cli`, `config`, `shortcut`,
  `icon`, `window`, `tui`, `doctor`. `Cargo.toml` and `src/main.rs` at repo
  root. Branch `link-stirner`.
- **Config schema** (`<id>.json`):
  ```json
  {
    "id": "vscode-work",
    "name": "Work Project",
    "icon": "C:\\...\\work.ico",
    "exec": "code",
    "args": "C:\\Projects\\Work",
    "cwd": null,
    "app_id": "Stirlink.VscodeWork",
    "created_at": "2026-11-29T..."
  }
  ```
  `name` is both shortcut label and RelaunchDisplayNameResource. `app_id`
  default: `Stirlink.<PascalCase(id)>`. IDs: lowercase `[a-z0-9-]+`.
- **Validation:** `create` errors if config exists (unless `--force`), if
  icon path missing, if AppID >128 chars or contains spaces, if output isn't
  `.lnk`. `remove` is idempotent with a clear "not found" message.
- **Shortcut creation:** `CoInitializeEx`, `CoCreateInstance(CLSID_ShellLink)`,
  `SetPath(stirlink.exe)`, `SetArguments("--launch <id>")` (hidden via
  `SW_HIDE` in startup info), `SetIconLocation(<cached ico>,0)`,
  `SetWorkingDirectory`, then `IPropertyStore::SetValue` for
  `PKEY_AppUserModel_ID` (fmtid `9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3`,
  pid 5). Save via `IPersistFile::Save(Desktop\<name>.lnk)`.
- **Launch flow (`--launch <id>`):** load config → resolve exe → `CreateProcessW`
  with `CREATE_NO_WINDOW` for the launcher itself (child gets normal show) →
  poll top-level windows with `EnumWindows` → on HWND found, set the four
  properties with `SHGetPropertyStoreForWindow` → exit 0. Timeout
  configurable, default ~30s, with clear error if no window appears.
  **Window matching (decided):** recursively collect descendant processes via
  `CreateToolhelp32Snapshot` + `ParentProcessId` (handles VS Code, whose
  window belongs to a grandchild of the spawned process). Reparenting is
  tolerated: also match top-level windows whose owning process image path
  equals the resolved exe path. Optional config field `window_match` (class
  substring / title substring) disambiguates when several windows qualify.
  Prefer the largest visible top-level window among matches.
- **Install location (decided):** fixed `%LOCALAPPDATA%\stirlink\stirlink.exe`.
  `stirlink install --from <path>` (or `--self` when run from the release zip)
  copies the running exe there and registers no PATH change; `create` writes
  `.lnk` targeting that fixed path so releases/repo moves never break links.
  `sync` and `doctor` verify the target exists and report/repair stale targets.
  WinGet package installs to the same path. Configs stay in
  `%APPDATA%\stirlink\links\`.
- **PNG→ICO:** `image::open`, resize with Lanczos3 to each of
  16/32/48/64/128/256, encode via `ico` crate into one multi-image `.ico`,
  cache by config id. Existing `.ico` files copied verbatim.
- **TUI:** `dialoguer::Select` menu → `Input`/`Confirm` prompts matching the
  CLI flags, then calls the same command functions as CLI. No separate code
  paths for prompting vs. executing.
- **Release workflow:** `.github/workflows/release.yml` on `push.tags: ['v*']`
  → checkout, install `x86_64-pc-windows-msvc` target, `cargo build --release`,
  zip `stirlink.exe` (+ README/LICENSE), `softprops/action-gh-release`-style
  upload via `gh release create` (avoid extra deps where possible), then
  `wingetcreate update AshenHermit.link-stirner --version <v> --urls <zip>`
  using `WINGET_PAT` secret. Must document first-run manual manifest step.

## Left to the builder

- Exact crate versions and lockfile decisions.
- Implementation details of COM vtables via `windows` crate bindings.
- Error text and exit codes (convention: 0 ok, 1 usage/config, 2 system/COM).
- Test strategy: unit tests for config/arg parsing and icon conversion;
  manual E2E on Windows for shortcut + taskbar icon (screenshots/UIA).

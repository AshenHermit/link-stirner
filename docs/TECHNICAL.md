# stirlink — technical details

Implementation, file layout, and internals. For usage see [README.md](../README.md).

## Command details

All of `--name`, `--icon`, `--exec`, and `--args` are required for `create`; the id must match `[a-z0-9-]+`. If a link already exists, `create` refuses to overwrite it unless `--force` is passed.

```powershell
stirlink create dev-tools --name "Dev Tools" --icon .\tools.png --exec cmd --args "/k cd C:\Tools" --cwd C:\Tools --force
```

`--args` is a single string passed to the app verbatim, so quote paths with spaces inside it.

Console apps (PE subsystem CUI, e.g. `fresh.exe`) are detected automatically and launched through `conhost.exe`, giving them a dedicated `ConsoleWindowClass` window and their own taskbar button instead of grouping with other consoles. GUI apps (subsystem GUI, like VS Code) are launched directly. `--via-conhost` forces the dedicated-console mode when auto-detection is not enough. The launch mode picks the real window (skipping the zero-sized `PseudoConsoleWindow` placeholder) and re-stamps the identity repeatedly for several seconds, because apps like Fresh clear their AppID during an extended startup.

`edit` changes only the flags you pass; everything else is preserved:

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

## Files and locations

| Path | Contents |
| --- | --- |
| `%APPDATA%\stirlink\links\<id>.json` | One config per link (`id`, `name`, `icon`, `exec`, `args`, `cwd`, `app_id`, `via_conhost`, `window_match`, `created_at`). |
| `%APPDATA%\stirlink\icons\<id>.ico` | Cached icon prepared from the source image. |
| `%LOCALAPPDATA%\stirlink\stirlink.exe` | Fixed install location targeted by every shortcut. |
| `%USERPROFILE%\Desktop\<name> (<id>).lnk` | Shortcut: display name in the filename, id in parentheses for uniqueness. |

The `.lnk` description also uses the display name. Configs are written atomically (temp file plus rename). `APPDATA` and `LOCALAPPDATA` are read on every call, which also makes the logic testable without a real Desktop.

## Shortcut and taskbar identity

A shortcut's icon and AppUserModelID alone do not change the icon of the *running* window (easy to verify with VS Code). `stirlink` sets all four AppUserModel window properties on the app's `HWND`.

Each `.lnk` targets the installed `stirlink.exe` with the argument `--launch <id>`. When clicked, the hidden launch mode:

1. Loads the config and resolves the executable.
2. For links with an explicit `window_match`, first looks for a visible window of the same executable whose title already contains the hint. If found, focuses it and skips `CreateProcessW` — this prevents single-instance apps (Zed) from accumulating one window per shortcut click. Any other link starts the app with `CreateProcessW`.
3. Finds the app's main window — following descendant processes (important for VS Code, whose window belongs to a grandchild) and tolerating OS reparenting by comparing process image paths. Windows created by this launch are preferred over the app's other open windows, and the first path argument (for example a project folder) is used as a soft title hint, so one VS Code process with several windows stamps the right one. An explicit `window_match` field overrides the derived hint; the largest matching visible window wins as the final tie-breaker.
4. Sets all four AppUserModel properties through `SHGetPropertyStoreForWindow`: **AppUserModel.ID**, **RelaunchCommand**, **RelaunchDisplayNameResource**, and **RelaunchIconResource**. The last three must be written together or Windows ignores the custom icon.
5. Exits. No background process remains.

The default AppUserModelID is `Stirlink.<PascalCase(id)>`, e.g. `vscode-work` → `Stirlink.VscodeWork`.

## Icon handling

- `.ico` input is copied verbatim to the cache.
- Other images are decoded, resized with Lanczos3 to 16/32/48/64/128/256 px, and encoded as one multi-image ICO.
- `remove` deletes the cached icon along with the config and shortcut.

## Executable resolution

`--exec` is resolved via `where.exe`. A real `.exe` is preferred over extensionless bash shims and `.cmd`/`.bat` wrappers; for a shim, a sibling `.exe` with the same stem is searched in the shim's directory and its parent.

## Diagnostics and exit codes

`stirlink doctor` prints one ✓/✗ line per check:

```text
doctor: Windows 10.0.26100
doctor: 3 link(s) checked
  ✗ executable resolvable: old-tool
  ✓ cached icon present: 3 ok
  ✓ desktop shortcut present: 3 ok
  ✓ shortcut target current: 3 ok
```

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

npm publishing uses OIDC trusted publishing, not a long-lived token. The npm job requests `id-token: write` and runs `npm publish` with npm CLI 11.5.1+ / Node 22.14+; npm CLI detects the GitHub Actions OIDC environment and exchanges it for a short-lived credential. Configure the trusted publisher on npmjs.com under the package's Settings → Trusted publishing with owner `AshenHermit`, repository `link-stirner`, workflow `release.yml`, and allow direct `npm publish`. The first publish of a new package must be done manually with 2FA on npmjs.com because trusted publisher settings require an existing package; complete it before relying on the workflow.

The previous Node-based CLI was removed; its README is preserved at [legacy-fresh-launcher.md](legacy-fresh-launcher.md).

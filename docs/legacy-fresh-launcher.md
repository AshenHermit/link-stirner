# fresh-launcher-cli

Windows-only CLI that creates a `.lnk` shortcut with a custom icon and an explicit
`AppUserModelID`, so the launched app gets its own taskbar button instead of being
grouped with other console windows.

## Install / run

```powershell
pnpm dlx fresh-launcher-cli --help
```

Or from a local clone:

```powershell
pnpm install
node bin/fresh-launcher.mjs --help
```

## Flags

```
--target   path to the executable (required)
--output   .lnk path to create (required)
--app-id   AppUserModelID, e.g. Hermit.FreshEditor.Wired (required)
--icon     .ico file used for the shortcut icon (required)
--cwd      working directory
--args     arguments passed to the executable (until "--" or the next flag)
--cmd      "<exe> [args...]"; resolves exe via PATH, sets args, forces --via-conhost
--via-conhost  run via conhost.exe; bypasses Windows Terminal so the window
               gets its own taskbar button
--help     show usage

With `--cmd`, `--output` defaults to `%USERPROFILE%\Desktop\<exe-name>.lnk`
(e.g. `fresh.lnk`). `--cmd` wins over `--target`/`--args`.
```

AppUserModelID must be at most 128 characters, contain no spaces, and match
`CompanyName.ProductName.SubProduct` (no more than four dot-separated parts).

## Example: fresh editor on `Wired`

```powershell
node bin/fresh-launcher.mjs `
  --target "C:\Users\hermit\AppData\Local\Microsoft\WinGet\Packages\sinelaw.fresh-editor_Microsoft.Winget.Source_8wekyb3d8bbwe\fresh.exe" `
  --output "C:\Users\hermit\Desktop\Wired.lnk" `
  --app-id Hermit.FreshEditor.Wired `
  --icon "C:\Users\hermit\webdev\BlockNote\docs\app\favicon.ico" `
  --cwd "C:\Users\hermit\webdev\Wired" `
  --args --no-restore `
  --via-conhost
```

pnpm make --target "fresh.exe" --output "C:\Users\hermit\Desktop\Wired.lnk" --app-id Hermit.FreshEditor.Wired --icon "C:\Users\hermit\webdev\BlockNote\docs\app\favicon.ico" --cwd "C:\Users\hermit\webdev\Wired" --via-conhost --args "./ -a"

This produces `C:\Users\hermit\Desktop\Wired.lnk` with:

- target: `conhost.exe`, with `fresh.exe --no-restore` as arguments
- working directory: `C:\Users\hermit\webdev\Wired`
- argument: `--no-restore` (no daemon attach, no restored buffers)
- icon: the supplied `.ico`
- `System.AppUserModel.ID` = `Hermit.FreshEditor.Wired`

## One-command launcher (recommended)

```powershell
pnpm make:launcher --cmd "fresh.exe --restore" `
  --cwd "C:\Users\hermit\webdev\Wired" `
  --icon "C:/Users/hermit/links-icons/wired_fresh_icon.ico" `
  --app-id "Hermit.FreshEditor.Wired"
```

`fresh.exe` resolves via PATH; `--restore` becomes the program's argument;
`--via-conhost` is automatic. Do not use `-a` here: it attaches to a daemon
inside Windows Terminal and yields raw ANSI in a standalone console.
Creates `C:\Users\hermit\Desktop\fresh.lnk`
unless `--output` is given.

## Example: VS Code on `Wired`

```powershell
pnpm make:launcher --cmd "code C:\Users\hermit\webdev\Wired" `
  --output "C:\Users\hermit\Desktop\Code Wired.lnk" `
  --icon "C:\Users\hermit\links-icons\wired_fresh_icon.ico" `
  --app-id "Hermit.VSCode.Wired"
```

`code` resolves to the real `Code.exe`: the extensionless `bin\code` script and
the `code.cmd` wrapper cannot be launched by `conhost.exe`, so the resolver
skips them and finds `Code.exe` next to `bin\`. Verified: VS Code opens `Wired`
with this shortcut. VS Code sets its own window AppID
(`Microsoft.VisualStudioCode`), so `--app-id` does not change its taskbar button;
its button is already separate from terminal windows.

## Notes

- Windows 11 hosts console apps as tabs inside `WindowsTerminal.exe`. A shortcut
  AppID on `fresh.exe` cannot separate the button then: the top-level window
  belongs to Terminal, so `fresh` groups with PowerShell tabs. `--via-conhost`
  targets `conhost.exe` instead, giving a standalone `ConsoleWindowClass` window
  owned by `fresh.exe` and a separate taskbar button with the shortcut's AppID.
- AppID must be set on the shortcut; do not edit the generated `.lnk` with
  `WScript.Shell` afterwards — saving it can strip the AppID property. Regenerate
  with this CLI instead.
- Setting the AppID at window level via `SHGetPropertyStoreForWindow` is a
  separate follow-up, out of scope here.
- Task managers that group by process image name (e.g. Dispatcher grouping
  `powershell.exe`) are unaffected by AppID; that is a separate concern.
- No native dependencies. Shortcut writing uses PowerShell COM (`WScript.Shell`
  plus `IShellLinkW`/`IPropertyStore` for the AppID).

## Test

```powershell
pnpm test
```

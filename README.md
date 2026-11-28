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
--help     show usage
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
  --args --no-restore
```

This produces `C:\Users\hermit\Desktop\Wired.lnk` with:

- target: `fresh.exe`
- working directory: `C:\Users\hermit\webdev\Wired`
- argument: `--no-restore` (no daemon attach, no restored buffers)
- icon: the supplied `.ico`
- `System.AppUserModel.ID` = `Hermit.FreshEditor.Wired`

## Notes

- The AppID on the shortcut is what Windows uses to give the launched window its
  own taskbar button. If `fresh` still groups with other console windows, the
  window itself may be overriding its AppID — setting it at window level via
  `SHGetPropertyStoreForWindow` is a separate follow-up, out of scope here.
- Task managers that group by process image name (e.g. Dispatcher grouping
  `powershell.exe`) are unaffected by AppID; that is a separate concern.
- No native dependencies. Shortcut writing uses PowerShell COM (`WScript.Shell`
  plus `IShellLinkW`/`IPropertyStore` for the AppID).

## Test

```powershell
pnpm test
```

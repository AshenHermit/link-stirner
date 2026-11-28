# fresh-launcher-cli

Windows CLI that creates a `.lnk` shortcut with a custom icon and an explicit `AppUserModelID`, so the launched app gets its own taskbar button instead of grouping with other console windows.

Windows only. Requires Node >= 20.

```bash
pnpm dlx fresh-launcher-cli --help
```

Example (Wired in fresh):

```bash
fresh-launcher --target "C:\Users\hermit\AppData\Local\Microsoft\WinGet\Packages\sinelaw.fresh-editor_Microsoft.Winget.Source_8wekyb3d8bbwe\fresh.exe" --output "C:\Users\hermit\Desktop\Wired.lnk" --app-id Hermit.FreshEditor.Wired --icon "C:\path\to\icon.ico" --cwd "C:\Users\hermit\webdev\Wired" --args "--no-restore"
```

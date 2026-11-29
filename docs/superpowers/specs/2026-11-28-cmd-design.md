# Spec: `--cmd` shortcut mode

## Intent
One command to create a standalone-taskbar-button shortcut for a console app:
```powershell
pnpm make:launcher --cmd "fresh.exe ./ -a" --cwd "C:\Users\hermit\webdev\Wired" --icon "C:/Users/hermit/links-icons/wired_fresh_icon.ico" --app-id "Hermit.FreshEditor.Wired"
```
`fresh.exe` resolves via PATH; `./ -a` become the launched program's args; conhost bypass is automatic.

## Goals
- `--cmd "<tokens>"`: first token = executable name/path, remaining tokens = program args.
- Resolve executable via `where.exe <first-token>`; take first hit; `resolve()` it. If not found — clear error.
- Honour quoted tokens in `--cmd` (e.g. `--cmd '"C:\Program Files\App\app.exe" --flag "two words"'`).
- `--via-conhost` forced on when `--cmd` used.
- `--output` optional; default `%USERPROFILE%\Desktop\<exe-basename>.lnk` (e.g. `fresh.lnk`).
- `pnpm make:launcher` script maps to `node bin/fresh-launcher.mjs`.
- Existing explicit flags (`--target`, `--args`, `--via-conhost`) keep working unchanged.

## Non-goals
- No shell-like expansion (`$env:`, globs, pipes) inside `--cmd`.
- No env var interpolation in output path beyond OS-provided `USERPROFILE`.
- No change to `.lnk` writer / AppID mechanics.

## Approaches
1. **Add `--cmd` to current CLI** (chosen). Small diff, reuses validate/writer/tests. No duplicate entrypoint.
2. Separate `make-launcher.mjs` wrapper that parses `--cmd` then spawns CLI. Rejected: two parsers, harder to test, same flags duplicated.

## Decisions
- Tokenizer: custom, handles `"` and `'` quotes; splits on whitespace outside quotes; strips surrounding quotes from each token.
- `--cmd` stored as `opts.cmd` string; parsing into `{exe, args}` happens in bin after `parseArgs`, before `validate`.
- Resolution: `spawnSync('where.exe', [exe])`, stdout split lines, first non-empty trimmed line. On failure throw `Could not resolve executable: <exe>`.
- When `--cmd` present: set `opts.target = resolved`, `opts.args = rest`, `opts.viaConhost = true`. Existing `--target`/`--args` ignored in that mode (error if both? no — `--cmd` wins; documented).
- Default output computed in bin: `join(process.env.USERPROFILE || homedir(), 'Desktop', basename(resolved, extname(resolved)) + '.lnk')`.

## Constraints
- Windows-only (already enforced).
- AppID rules unchanged (≤128 chars, no spaces).
- Must keep 24 existing tests green; add new tests (RED first).

## To build
- `src/args.mjs`: KNOWN + `--cmd`, `opts.cmd`, parse branch.
- `bin/fresh-launcher.mjs`: tokenizer + `where.exe` resolve + `--cmd` normalization + default output + usage text.
- `package.json`: `make:launcher` script (user's existing `make` left intact).
- `README.md`: document `--cmd`, `pnpm make:launcher`, defaults.
- Tests: tokenizer / resolution / conhost auto / default output (spawn CLI with stubbed where? or use real `fresh.exe` in PATH).
- Verify end-to-end with the exact user command; UIA check separate taskbar button.

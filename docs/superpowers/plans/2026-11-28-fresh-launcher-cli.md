# Fresh Launcher CLI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Node.js/pnpm CLI package that creates a Windows `.lnk` shortcut with a custom icon and an explicit AppUserModelID so the launched app gets its own taskbar button.

**Architecture:** CLI parses flags, then writes a `.lnk` via PowerShell COM (`WScript.Shell` for target/args/icon/working dir, plus `IPropertyStore` via `SHGetPropertyStoreForWindow`-style COM interop for `System.AppUserModel.ID`). No native modules. Tests mock the PowerShell invocation and verify command text + generated files.

**Tech Stack:** Node.js 24, pnpm 11, ESM, `node:test`, `node:assert`, `child_process.execFileSync`, PowerShell 5.1 COM.

**Spec:** inline below (brainstorming outcome — user wants full npm CLI package with `bin`, pnpm-managed).

## Global Constraints

- Platform: Windows only. Fail with clear message on non-win32.
- All paths resolved to absolute; no `~` expansion in Node (PowerShell handles `%...%`).
- AppUserModelID format: `CompanyName.ProductName.SubProduct` — no spaces, <= 128 chars, pascal-case; validate with `/^[A-Za-z0-9]+(\.[A-Za-z0-9]+){1,3}$/`.
- Icon must be a real `.ico` file path; validate existence.
- Shortcut output: `.lnk` only.
- No dependencies beyond Node builtins (pnpm used for project tooling only).
- Entry: `bin/fresh-launcher.mjs` with `#!/usr/bin/env node`, wired via `package.json` `bin` field.

## Review Focus

- User passes an AppID with spaces → must reject before touching filesystem (test in Task 2).
- Icon path missing → must reject, not silently create shortcut without icon (Task 2).
- Target exe missing → must reject (Task 2).
- Output path without `.lnk` → must normalize/append `.lnk` (Task 4).
- PowerShell not present or COM fails → must propagate nonzero exit with captured stderr (Task 3).

---

### Task 1: Scaffold pnpm package

**Files:**
- Create: `package.json`
- Create: `README.md`
- Create: `.gitignore`

- [ ] **Step 1: Write package.json**

```json
{
  "name": "fresh-launcher-cli",
  "version": "0.1.0",
  "type": "module",
  "bin": { "fresh-launcher": "bin/fresh-launcher.mjs" },
  "engines": { "node": ">=20" },
  "scripts": { "test": "node --test" },
  "license": "MIT"
}
```

- [ ] **Step 2: Write README.md stub**

Contains: purpose, Windows-only note, `pnpm dlx fresh-launcher-cli --help`, and usage example for Wired.

- [ ] **Step 3: Write .gitignore**

`node_modules/`, `*.lnk`.

- [ ] **Step 4: Install**

Run: `cd C:\Users\hermit\webdev\fresh-launcher && pnpm install`
Expected: `node_modules` created, no errors.

- [ ] **Step 5: Commit**

```bash
git init && git add package.json README.md .gitignore && git commit -m "feat: scaffold pnpm CLI package"
```

---

### Task 2: Arg parser + validation module

**Files:**
- Create: `src/args.mjs`
- Test: `test/args.test.mjs`

**Interfaces:**
- Consumes: `process.argv` slice.
- Produces: `parseArgs(argv: string[]) -> { target, args, output, appId, icon, cwd }`; `validate(opts) -> void` (throws `Error` with message).

- [ ] **Step 1: Write failing tests**

```js
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseArgs, validate } from '../src/args.mjs';

test('parseArgs reads all flags', () => {
  const o = parseArgs(['--target','C:/fresh.exe','--output','Wired.lnk','--app-id','Hermit.FreshEditor.Wired','--icon','C:/a.ico','--cwd','C:/webdev/Wired','--args','--no-restore']);
  assert.equal(o.target, 'C:/fresh.exe');
  assert.equal(o.appId, 'Hermit.FreshEditor.Wired');
  assert.deepEqual(o.args, ['--no-restore']);
});

test('validate rejects appid with spaces', () => {
  assert.throws(() => validate({ appId: 'Hermit Fresh' }), /AppUserModelID/);
});

test('validate rejects appid without dot', () => {
  assert.throws(() => validate({ appId: 'HermitFresh' }), /AppUserModelID/);
});

test('validate rejects too-long appid', () => {
  assert.throws(() => validate({ appId: 'A'.repeat(129) }), /128/);
});
```

- [ ] **Step 2: Run tests**

Run: `pnpm test`
Expected: FAIL — module not found.

- [ ] **Step 3: Implement parseArgs and validate**

`parseArgs` supports `--target`, `--output`, `--app-id`, `--icon`, `--cwd`, `--args` (remaining flags joined until next `--`), `--help`. `validate` checks `appId` regex `/^[A-Za-z0-9]+(\.[A-Za-z0-9]+){1,3}$/` and length <=128, checks target/icon existence with `existsSync`, checks `output` ends with `.lnk`.

- [ ] **Step 4: Run tests**

Run: `pnpm test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/args.mjs test/args.test.mjs && git commit -m "feat: CLI arg parsing and validation"
```

---

### Task 3: PowerShell COM writer

**Files:**
- Create: `src/writer.mjs`
- Test: `test/writer.test.mjs`

**Interfaces:**
- Consumes: opts from Task 2.
- Produces: `buildScript(opts: Opts) -> string` (pure); `writeShortcut(opts: Opts, exec?: fn) -> void` (injectable exec for tests).

- [ ] **Step 1: Write failing tests**

```js
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildScript } from '../src/writer.mjs';

test('script sets WScript.Shell properties', () => {
  const s = buildScript({ target:'C:/f.exe', args:['--no-restore'], output:'C:/W.lnk', icon:'C:/a.ico', cwd:'C:/w' });
  assert.match(s, /TargetPath = 'C:\/f\.exe'/);
  assert.match(s, /Arguments = '--no-restore'/);
  assert.match(s, /IconLocation = 'C:\/a\.ico,0'/);
});

test('script contains AppID property store write', () => {
  const s = buildScript({ appId:'Hermit.FreshEditor.Wired' });
  assert.match(s, /System\.AppUserModel\.ID/);
  assert.match(s, /Hermit\.FreshEditor\.Wired/);
});
```

- [ ] **Step 2: Run tests**

Run: `pnpm test`
Expected: FAIL.

- [ ] **Step 3: Implement buildScript + writeShortcut**

`buildScript` emits PowerShell: `$ws = New-Object -ComObject WScript.Shell; $lnk = $ws.CreateShortcut(...); $lnk.TargetPath=...; $lnk.Arguments=...; $lnk.IconLocation='<icon>,0'; $lnk.WorkingDirectory=...; $lnk.Save();` then a second block using `Shell.Application` + `Folder.GetDetailsOf`/COM `IPropertyStore` to set `System.AppUserModel.ID` on the `.lnk`. Escape `'` as `''` in all values. `writeShortcut` calls `execFileSync('powershell', ['-NoProfile','-NonInteractive','-Command', script])` by default; injectable.

- [ ] **Step 4: Run tests**

Run: `pnpm test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/writer.mjs test/writer.test.mjs && git commit -m "feat: PowerShell COM shortcut writer"
```

---

### Task 4: CLI entrypoint + Wired integration smoke

**Files:**
- Create: `bin/fresh-launcher.mjs`
- Test: `test/cli.test.mjs`

**Interfaces:**
- Consumes: parseArgs/validate (Task 2), writeShortcut (Task 3).
- Produces: executable `fresh-launcher` bin.

- [ ] **Step 1: Write failing test**

```js
test('--help prints usage and exits 0', () => {
  const r = spawnSync(process.execPath, ['bin/fresh-launcher.mjs','--help'], { encoding:'utf8' });
  assert.equal(r.status, 0);
  assert.match(r.stdout, /fresh-launcher/);
});
```

- [ ] **Step 2: Run test**

Run: `pnpm test`
Expected: FAIL.

- [ ] **Step 3: Implement bin entrypoint**

Shebang, call parseArgs/validate, on help print usage and exit 0, else call writeShortcut, log created path. Catch errors → `console.error(e.message); process.exitCode = 1`.

- [ ] **Step 4: Run test**

Run: `pnpm test`
Expected: PASS.

- [ ] **Step 5: Real smoke test against Wired**

Run:
```
node bin/fresh-launcher.mjs --target "C:\Users\hermit\AppData\Local\Microsoft\WinGet\Packages\sinelaw.fresh-editor_Microsoft.Winget.Source_8wekyb3d8bbwe\fresh.exe" --output "C:\Users\hermit\Desktop\Wired.lnk" --app-id Hermit.FreshEditor.Wired --icon "C:\Users\hermit\AppData\Roaming\fresh\fresh.ico" --cwd "C:\Users\hermit\webdev\Wired" --args "--no-restore"
```
Expected: `.lnk` exists on Desktop; PowerShell exits 0. If icon file missing, substitute any existing `.ico` and record its path in README.

- [ ] **Step 6: Commit**

```bash
git add bin/fresh-launcher.mjs test/cli.test.mjs README.md && git commit -m "feat: CLI bin and Wired smoke test"
```

---

### Task 5: README completion

**Files:** Modify: `README.md`

- [ ] **Step 1: Fill README with exact Wired example from Task 4 Step 5**, list flags, note: AppID on shortcut groups the taskbar button; if fresh still groups with other consoles, window-level `SHGetPropertyStoreForWindow` helper is a separate follow-up (out of scope).

- [ ] **Step 2: Commit**

```bash
git add README.md && git commit -m "docs: README with Wired example"
```

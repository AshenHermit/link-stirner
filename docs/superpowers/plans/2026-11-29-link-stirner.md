# link-stirner (stirlink) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Windows-only Rust CLI/TUI `stirlink.exe` that manages JSON-defined desktop launchers with custom icons and distinct taskbar identity, plus tag-triggered GitHub Release/WinGet automation.

**Architecture:** Single Rust binary crate at repo root. Commands mutate per-link JSON configs under `%APPDATA%\stirlink\links\` and write Desktop `.lnk` files via COM. Shortcuts target the fixed installed exe `%LOCALAPPDATA%\stirlink\stirlink.exe` with `--launch <id>`; that mode starts the app, finds its window among descendants, and sets four AppUserModel window properties. TUI calls the same command functions as the CLI.

**Tech Stack:** Rust 1.100, `clap` (derive), `serde`/`serde_json`, `windows` crate (COM shell), `image` + `ico`, `dialoguer` + `console`, `which`, `chrono` or `time` for timestamps.

**Spec:** `docs/superpowers/specs/2026-11-29-link-stirner-design.md`

## Global Constraints

- Windows-only; branch `link-stirner`; remote `https://github.com/AshenHermit/link-stirner.git`.
- Existing Node files (`bin/`, `src/`, `test/`, `package.json`, `pnpm-lock.yaml`) are NOT modified or deleted by this plan.
- Binary name: `stirlink.exe`. Crate name: `stirlink`. Rust edition 2021, `rust-version = "1.100"`.
- Config dir: `%APPDATA%\stirlink\links\<id>.json`; icons: `%APPDATA%\stirlink\icons\<id>.ico`; install dir: `%LOCALAPPDATA%\stirlink\stirlink.exe`.
- IDs match `^[a-z0-9-]+$`; default AppID `Stirlink.<PascalCase(id)>`, ≤128 chars, no spaces.
- Shortcut must be `.lnk`; Desktop resolved via `SHGetKnownFolderPath(FOLDERID_Desktop)`.
- Four window properties use fmtid `9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3`, pids: ID=5, RelaunchCommand=2, RelaunchDisplayNameResource=4, RelaunchIconResource=3; set all four together.
- PNG icons convert to multi-image ICO sized 16/32/48/64/128/256; existing `.ico` copied verbatim.
- Exit codes: 0 ok, 1 usage/config error, 2 system/COM error.
- No admin rights, no PATH registration, no daemon, no helper `.ps1`.

## Review Focus

- **Multi-process window matching (VS Code):** spawned PID differs from window owner → descendant PID snapshot + image-path fallback finds the right HWND; test in Task 6 with a fake descendant window tree.
- **Broken shortcut after release/repo move:** target must be fixed install path, not build path → `install`/`sync`/`doctor` pin target; test in Task 5.
- **PNG with odd dimensions / alpha:** must still produce valid multi-image ICO → test in Task 4 with 37×19 PNG.
- **Missing icon or exe on `create`:** clear error before writing config → test in Task 3.
- **AppID with spaces or >128 chars:** rejected → test in Task 3.
- **Duplicate `create`:** refuses unless `--force` → test in Task 3.
- **`remove` idempotency:** missing link gives clean message, no error exit → test in Task 7.
- **No-args TUI input errors:** invalid selection re-prompts rather than panicking → manual E2E in Task 8.

---

### Task 1: Cargo scaffold and CLI skeleton

**Files:**
- Create: `Cargo.toml`, `Cargo.lock`, `.gitignore` (modify only to add `/target` line), `src/main.rs`, `src/cli.rs`
- Test: `tests/cli_parse.rs`

**Interfaces:**
- Consumes: nothing (first task).
- Produces: `cli::parse_args() -> Cli`, `Cli` with enum `Command::{Create{id,name,icon,exec,args,cwd,force}, Remove{id}, Edit{id,...}, List, Run{id}, Sync, Doctor, Install{from: Option<PathBuf>}, Launch{id}}`; `cli::Args` helper `fn app_id(&self, id: &str) -> String`.

- [ ] **Step 1: Write failing test for subcommand parsing**

```rust
// tests/cli_parse.rs
#[test]
fn parses_create_with_all_flags() {
    let cli = stirlink::cli::parse_from(vec![
        "stirlink", "create", "vscode-work", "--name", "Work Project",
        "--icon", "work.ico", "--exec", "code", "--args", "C:\\Projects\\Work",
        "--cwd", "C:\\Projects\\Work",
    ]);
    match cli.command {
        stirlink::cli::Command::Create { id, name, exec, .. } => {
            assert_eq!(id, "vscode-work");
            assert_eq!(name, "Work Project");
            assert_eq!(exec, "code");
        }
        _ => panic!("expected Create"),
    }
}
#[test]
fn parses_bare_invocation_as_none() {
    assert!(matches!(stirlink::cli::parse_from(vec!["stirlink"]).command, stirlink::cli::Command::Interactive));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test cli_parse`
Expected: compile error — crate/stirlink::cli missing.

- [ ] **Step 3: Implement scaffold**

`Cargo.toml` deps: clap (derive), serde, serde_json, windows (features `Win32_Foundation`, `Win32_System_Com`, `Win32_UI_WindowsAndMessaging`, `Win32_System_Diagnostics_ToolHelp`, `Win32_Storage_FileSystem`), image, ico, dialoguer, console, which, chrono (with serde). Add `src/lib.rs` re-exporting `pub mod cli;` so integration tests can import it. `main.rs` dispatches to `cli::parse_args()` and prints TODO for every command (real bodies come later).

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test cli_parse`
Expected: PASS (2 tests).

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock .gitignore src/lib.rs src/main.rs src/cli.rs tests/cli_parse.rs
git commit -m "feat: scaffold stirlink Rust crate and CLI parsing"
```

---

### Task 2: Config store and validation

**Files:**
- Create: `src/config.rs`, `tests/config.rs`

**Interfaces:**
- Consumes: `cli::Command::Create`/`Edit` flag values (Task 1).
- Produces: `config::Link { id, name, icon: PathBuf, exec: String, args: String, cwd: Option<PathBuf>, app_id: String, window_match: Option<String>, created_at: String }` with `#[derive(Serialize, Deserialize, Clone, Debug)]` and `#[serde(default)]` on `window_match`; `config::load(id: &str) -> Result<Link, ConfigError>`; `config::save(link: &Link, overwrite: bool) -> Result<(), ConfigError>`; `config::list() -> Result<Vec<Link>, ConfigError>`; `config::dirs() -> (PathBuf /*links*/, PathBuf /*icons*/)`; `ConfigError` enum with `NotFound`, `Exists`, `Invalid(String)`, `Io(std::io::Error)`.

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn save_load_roundtrip() {
    let link = sample_link();
    stirlink::config::save(&link, false).unwrap();
    assert_eq!(stirlink::config::load(&link.id).unwrap().name, "Work Project");
}
#[test]
fn rejects_duplicate_without_force() {
    let link = sample_link();
    stirlink::config::save(&link, false).unwrap();
    assert!(matches!(stirlink::config::save(&link, false), Err(stirlink::config::ConfigError::Exists)));
    stirlink::config::save(&link, true).unwrap();
}
#[test]
fn rejects_invalid_id_and_app_id() {
    assert!(matches!(stirlink::config::validate_id("Bad ID"), Err(_)));
    assert!(matches!(stirlink::config::validate_app_id("Has Space"), Err(_)));
    assert!(matches!(stirlink::config::validate_app_id(&"a".repeat(129)), Err(_)));
}
```
Tests use a temp dir by setting env `APPDATA` to a unique temp path before first use; `load`/`save` must read that env each call (not once at startup).

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test config`
Expected: compile error — `config` module missing.

- [ ] **Step 3: Implement config module**

`dirs()` builds from `std::env::var_os("APPDATA")`, creates dirs on save. `validate_id` regex-equivalent manual char check. `validate_app_id`: non-empty, ≤128, no whitespace. `save` writes pretty JSON to `<links>/<id>.json` with atomic rename via temp file. `load` maps missing file to `NotFound`, malformed JSON to `Invalid`. `list` reads `*.json`, skipping malformed with warning to stderr.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test config`
Expected: PASS (3 tests).

- [ ] **Step 5: Commit**

```bash
git add src/config.rs src/lib.rs tests/config.rs
git commit -m "feat: add JSON config store with validation"
```

---

### Task 3: `create` command — validation, icon prep, PATH resolution

**Files:**
- Create: `src/icon.rs`, `src/resolve.rs`, `src/commands/create.rs`, `src/commands/mod.rs`, `tests/create.rs`

**Interfaces:**
- Consumes: `config::{Link, save, dirs, validate_app_id}`, `cli::Command::Create`.
- Produces: `icon::prepare(src: &Path, id: &str) -> Result<PathBuf, IconError>` (returns cached ICO path); `resolve::resolve_exe(name: &str) -> Result<PathBuf, ResolveError>` (prefers `.exe` over shims); `commands::create::run(params) -> Result<(), CmdError>`.

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn resolve_exe_prefers_code_exe_over_bin_shim() {
    // create temp dir with `bin/code` (script) and root `Code.exe`, prepend to PATH
    let p = stirlink::resolve::resolve_exe("code").unwrap();
    assert!(p.to_string_lossy().ends_with("Code.exe"));
}
#[test]
fn create_rejects_missing_icon_before_writing_config() {
    // APPDATA temp, icon path nonexistent
    assert!(stirlink::commands::create::run(sample_create_params().icon(missing)).is_err());
    assert!(stirlink::config::list().unwrap().is_empty());
}
#[test]
fn create_rejects_app_id_with_space() { /* assert error */ }
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test create`
Expected: compile error — modules missing.

- [ ] **Step 3: Implement icon + resolve + create**

`icon::prepare`: if extension `.ico`, copy to `<icons>/<id>.ico`; else `image::open`, resize Lanczos3 to each size in `[16,32,48,64,128,256]`, write via `ico::IcoDir`. `resolve::resolve_exe`: call `where.exe <name>`, collect lines, prefer `.exe`, else sibling `.exe` for `.cmd`/`.bat`, else first line; error if none. `create::run`: validate id/app_id, check config not exists (unless force), check icon file exists, resolve exe, prepare icon, build `Link`, `config::save`. Shortcut writing comes in Task 5; for now return Ok after save.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test create`
Expected: PASS (3 tests).

- [ ] **Step 5: Commit**

```bash
git add src/icon.rs src/resolve.rs src/commands/mod.rs src/commands/create.rs src/lib.rs tests/create.rs
git commit -m "feat: implement create validation, icon conversion, exe resolution"
```

---

### Task 4: PNG→ICO multi-image correctness

**Files:**
- Modify: `src/icon.rs`, `tests/create.rs` (add tests)

**Interfaces:**
- Consumes: `icon::prepare` from Task 3.
- Produces: unchanged signature; ICO file with 6 entries.

- [ ] **Step 1: Write failing test with odd-size PNG**

Generate a 37×19 PNG in-memory with `image::RgbaImage`, write to temp, call `prepare`, open resulting ICO with `ico` crate, assert 6 entries and sizes `[16,32,48,64,128,256]`.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test create png_to_multi_ico -- --nocapture`
Expected: FAIL (currently only copies/doesn't handle PNG or wrong entry count).

- [ ] **Step 3: Fix icon conversion**

Ensure `IcoDir::add_image` is called with raw PNG-encoded bytes per size (ico crate expects PNG data for Vista+ entries). Resize with `image::imageops::resize(..., FilterType::Lanczos3)`.

- [ ] **Step 4: Run test**

Run: `cargo test --test create`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/icon.rs tests/create.rs
git commit -m "fix: produce valid multi-image ICO from arbitrary PNG sizes"
```

---

### Task 5: Shortcut writer + install path + `sync`

**Files:**
- Create: `src/shortcut.rs`, `src/commands/sync.rs`, `tests/shortcut.rs`

**Interfaces:**
- Consumes: `config::Link`, `config::list`, `icon::prepare`.
- Produces: `shortcut::create_or_replace(link: &Link) -> Result<PathBuf, ShortcutError>` returning Desktop `.lnk` path; `shortcut::desktop_dir() -> Result<PathBuf, ShortcutError>`; `shortcut::install_exe(from: &Path) -> Result<PathBuf, ShortcutError>` copying to `%LOCALAPPDATA%\stirlink\stirlink.exe` and returning that path; `shortcut::installed_exe() -> PathBuf`; `commands::sync::run() -> Result<usize, CmdError>` rewriting all links, returning count.

- [ ] **Step 1: Write failing tests (cross-platform-safe parts)**

```rust
#[test]
fn installed_exe_path_is_fixed() {
    let p = stirlink::shortcut::installed_exe();
    assert!(p.to_string_lossy().contains("stirlink"));
    assert!(p.to_string_lossy().ends_with("stirlink.exe"));
}
#[test]
fn install_exe_copies_source() {
    let tmp = unique_temp_file();
    let dst = stirlink::shortcut::install_exe(&tmp).unwrap();
    assert_eq!(std::fs::read(&tmp).unwrap(), std::fs::read(&dst).unwrap());
}
```
COM `.lnk` writing verified manually on Windows in Step 6 via UIA/shell property check (test harness can't read COM from test thread reliably).

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test shortcut`
Expected: compile error — `shortcut` module missing.

- [ ] **Step 3: Implement shortcut writer**

Using `windows` crate: `CoInitializeEx(COINIT_APARTMENTTHREADED)`, `CoCreateInstance(&CLSID_ShellLink, ..., &IShellLinkW)`, `SetPath(installed_exe())`, `SetArguments(format!("--launch {}", link.id))`, `SetIconLocation(<cached ico>, 0)`, `SetWorkingDirectory(link.cwd.unwrap_or_default())`, `QueryInterface::<IPropertyStore>` set `PKEY_AppUserModel_ID` (fmtid/pid above, LPWSTR variant), `QueryInterface::<IPersistFile>::Save(desktop\<sanitized name>.lnk, true)`. All unsafe COM isolated in this file with comments. On non-Windows, stub with `#[cfg(not(windows))]` returning error — tests above still run on non-Windows for path logic.

- [ ] **Step 4: Run test and manual Windows verification**

Run: `cargo test --test shortcut`
Expected: PASS (2 tests).
Manual: build exe, run `stirlink install --self`, `stirlink create ...`, confirm `Desktop\<name>.lnk` exists and shell shows custom icon.

- [ ] **Step 5: Commit**

```bash
git add src/shortcut.rs src/commands/sync.rs src/commands/mod.rs src/lib.rs tests/shortcut.rs
git commit -m "feat: write desktop .lnk via COM with fixed install target"
```

---

### Task 6: `--launch` mode — window detection and four properties

**Files:**
- Create: `src/window.rs`, `src/commands/launch.rs`, `tests/window.rs`

**Interfaces:**
- Consumes: `config::load`, `resolve::resolve_exe`, `shortcut::installed_exe`.
- Produces: `window::set_taskbar_identity(hwnd: isize, app_id: &str, icon_path: &Path, command: &str, display_name: &str) -> Result<(), WindowError>`; `window::find_window(pid: u32, exe_path: &Path, hint: Option<&str>, timeout_ms: u32) -> Result<isize, WindowError>`; `commands::launch::run(id: &str) -> Result<(), CmdError>`. `Link::window_match` already defined in Task 2.

- [ ] **Step 1: Write failing test for descendant matching logic**

Extract pure helper `window::match_candidates(entries: &[(u32 /*pid*/, u32 /*parent*/, String /*exe*/, String /*title*/)], root_pid: u32, exe: &str, hint: Option<&str>) -> Vec<u32>` and test with a fake tree where window owner pid 9000 has parent 8999 whose parent is spawned pid 100. Assert returned vec contains 9000. Also test hint filters to matching title.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test window`
Expected: compile error / wrong result.

- [ ] **Step 3: Implement window module**

`CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS)` + `Process32FirstW/NextW` to build `(pid, parent)` map; walk descendants of spawned pid. `EnumWindows` + `GetWindowThreadProcessId` + `IsWindowVisible` to collect candidates whose pid is in descendant set OR whose process image path equals `exe` (fallback for reparenting). Apply `window_match` substring to window class/title. Pick largest visible by `GetWindowRect` area. Poll until timeout. `set_taskbar_identity`: `SHGetPropertyStoreForWindow` + `IPropertyStore::SetValue` for pids 5,2,4,3 with VT_LPWSTR, then `Commit`. `launch::run`: load config, resolve exe, `CreateProcessW` with `STARTUPINFO.wShowWindow = SW_HIDE` for self? — no: child gets SW_SHOW; launcher itself hides via `.lnk` `SW_SHOWMINIMIZED`/startup info is handled by shortcut flags. Start child, find window, set props, return.

- [ ] **Step 4: Run tests and manual Windows E2E**

Run: `cargo test --test window` → PASS.
Manual: regenerate VS Code `.lnk` via `stirlink create vscode-work --exec code --args "C:\Users\hermit\webdev\Wired" --icon ... --name "Code Wired"`, launch from Desktop, confirm UIA button name `Code Wired`, AppID `Stirlink.VscodeWork`, and taskbar screenshot shows custom icon (compare with `tb-full-props-zoom.png` from prior session).

- [ ] **Step 5: Commit**

```bash
git add src/window.rs src/commands/launch.rs src/commands/mod.rs src/config.rs src/lib.rs tests/window.rs
git commit -m "feat: set taskbar identity via four window properties from --launch"
```

---

### Task 7: `remove`, `edit`, `list`, `doctor`

**Files:**
- Create: `src/commands/remove.rs`, `src/commands/edit.rs`, `src/commands/list.rs`, `src/commands/doctor.rs`, `tests/commands.rs`

**Interfaces:**
- Consumes: config store, shortcut writer, resolve.
- Produces: `commands::remove::run(id) -> Result<(), CmdError>`; `commands::edit::run(id, changes) -> Result<(), CmdError>`; `commands::list::run() -> Result<(), CmdError>`; `commands::doctor::run() -> Result<DoctorReport, CmdError>` with `DoctorReport { total, missing_exe: Vec<String>, missing_icon: Vec<String>, missing_shortcut: Vec<String>, stale_target: Vec<String> }`.

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn remove_missing_is_idempotent() {
    assert!(stirlink::commands::remove::run("does-not-exist").is_ok());
}
#[test]
fn doctor_reports_missing_exe() { /* config with exec "definitely-not-a-real-exe-xyz" */ }
#[test]
fn edit_updates_name_and_rewrites_shortcut() { /* ... */ }
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test commands`
Expected: compile error.

- [ ] **Step 3: Implement commands**

`remove`: delete config, cached icon, Desktop shortcut; missing config → Ok with "not found" printed. `edit`: load, apply only provided fields, revalidate, re-save with overwrite, rewrite shortcut. `list`: table id / name / exec / app_id. `doctor`: for each config check `resolve_exe`, icon exists, Desktop `.lnk` exists and target equals `installed_exe()`; report lines with ✓/✗.

- [ ] **Step 4: Run test**

Run: `cargo test --test commands`
Expected: PASS (3 tests).

- [ ] **Step 5: Commit**

```bash
git add src/commands/remove.rs src/commands/edit.rs src/commands/list.rs src/commands/doctor.rs src/commands/mod.rs src/lib.rs tests/commands.rs
git commit -m "feat: add remove, edit, list, doctor commands"
```

---

### Task 8: No-args mini TUI

**Files:**
- Create: `src/tui.rs`, `tests/tui.rs` (pure prompt-builder tests only)

**Interfaces:**
- Consumes: all command `run` functions.
- Produces: `tui::run() -> Result<(), CmdError>` presenting Select menu of commands then prompting only needed fields and dispatching.

- [ ] **Step 1: Write failing test for prompt plan**

Extract `tui::prompt_plan(command: &str) -> Vec<&'static str>` returning ordered field names; assert `create` → `["id","name","icon","exec","args"]`, `remove` → `["id"]`, `list` → `[]`.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test tui`
Expected: compile error.

- [ ] **Step 3: Implement TUI**

`dialoguer::Select` for action; for each field from `prompt_plan`, `Input` with defaults from existing config when editing; re-prompt on empty required value (no panic). Call same command functions as CLI. Wire `main.rs`: if `Command::Interactive`, call `tui::run()`.

- [ ] **Step 4: Run tests + manual E2E**

Run: `cargo test --test tui` → PASS.
Manual: run `stirlink.exe` with no args, arrow to `list`, Enter, confirm output; Ctrl+C exits cleanly.

- [ ] **Step 5: Commit**

```bash
git add src/tui.rs src/main.rs src/lib.rs tests/tui.rs
git commit -m "feat: add guided mini-TUI for no-argument launch"
```

---

### Task 9: GitHub Actions release + WinGet

**Files:**
- Create: `.github/workflows/release.yml`, `README.md` (new root README for the Rust project, replacing nothing), `docs/winget.md`

**Interfaces:**
- Consumes: built `stirlink.exe`.
- Produces: tag `v*` → Release with zip; WinGet manifest update PR.

- [ ] **Step 1: Write workflow**

`.github/workflows/release.yml`: `on: push.tags: ['v*']`; `runs-on: windows-latest`; checkout; install `x86_64-pc-windows-msvc` target; `cargo build --release`; zip `target/release/stirlink.exe` + README + LICENSE; `gh release create ${{ github.ref_name }} ... --title ... --generate-notes`; then `wingetcreate update AshenHermit.link-stirner --version ${{ github.ref_name }} --urls <release zip url> --submit` guarded by `secrets.WINGET_PAT` present. Document in `docs/winget.md` that initial manifest PR must be opened manually once and merged before auto-updates work.

- [ ] **Step 2: Verify YAML parses**

Run local check with `python -c "import yaml,sys; yaml.safe_load(open('.github/workflows/release.yml'))"` (if python unavailable, inspect manually). Expected: no parse error.

- [ ] **Step 3: Write README usage**

Commands table exactly as spec; examples from user's message; note PNG→ICO, Desktop output, `--force`, install path, WinGet first-submit note.

- [ ] **Step 4: Commit**

```bash
git add .github/workflows/release.yml README.md docs/winget.md
git commit -m "feat: add tag-triggered release and WinGet workflow"
```

---

### Task 10: Full verification and review handoff

**Files:** none (verification only)

- [ ] **Step 1: Run full suite**

Run: `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
Expected: clean, all tests pass.

- [ ] **Step 2: Manual E2E on Windows**

`cargo build --release`, `stirlink install --self`, create `fresh-personal` and `vscode-work` links from user examples, verify Desktop `.lnk`s, `list`, `doctor`, `run`, TUI no-args, and taskbar icon screenshot for VS Code.

- [ ] **Step 3: Commit any fixes found**

Only if fixes needed; message `fix: ...`.

- [ ] **Step 4: Hand off**

Report: branch, commits, test count, E2E evidence, and ask user about merge/push/promote branch.

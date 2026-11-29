# Rename Shortcut On Edit Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** On `edit name`, rename the existing Desktop `.lnk` with `MoveFileExW` so Explorer preserves its position, with `(2)`/`(3)` suffixes on name collision.

**Architecture:** Add a path-injectable rename helper to `src/shortcut.rs` that probes free destination names and renames the real file (Windows: `MoveFileExW` flags 0; non-Windows: `fs::rename`). Change `edit.rs` to write the updated shortcut into the OLD path, then rename that file to the new path; on config-save failure roll back both content and filename.

**Tech Stack:** Rust, `windows` 0.62.2 (`MoveFileExW`), std::fs on non-Windows, cargo test.

**Spec:** `docs/superpowers/specs/2026-11-29-rename-shortcut-design.md`

## Global Constraints
- `.lnk` filename format stays `<sanitized name> (<id>).lnk`.
- `create`/`sync` behavior unchanged.
- Tests use a private temp Desktop via `run_with_desktop`; never touch the real Desktop.
- Do not commit untracked `docs/assets/stirnerball.blend`.
- Branch `link-stirner` with open PR #1; build with temp `CARGO_TARGET_DIR` because original target dir is locked.

## Review Focus
- Collision: if `New Name (id).lnk` exists, must create `New Name (id) (2).lnk` without overwriting the existing shortcut — test in Task 1.
- Rename failure: if `MoveFileExW` fails, config/shortcut state must remain consistent — test in Task 2.
- Non-Windows: stub rename uses `fs::rename` and same suffix logic; tests run on this host — Task 1.
- Description/IconLocation: renamed file must carry NEW name's properties, not stale ones — Task 2 assertion using `read_icon_location`/`read_target`.
- Reserved names: `shortcut_filename` sanitization unchanged; id keeps names unique — covered by existing `shortcut_filename_sanitizes_reserved_chars` test.

---

### Task 1: Rename helper with collision suffix

**Files:**
- Modify: `src/shortcut.rs` (add `rename_shortcut(old: &Path, desired: &Path) -> Result<PathBuf, ShortcutError>` near `create_or_replace_in`, lines ~174-199)
- Test: `tests/shortcut.rs` (unit or integration test; use temp dir)

**Interfaces:**
- Consumes: `ShortcutError` (existing).
- Produces: `rename_shortcut(old, desired)` returning the actual destination path (possibly with ` (2)` suffix). Used by Task 2 in `edit.rs`.

- [ ] **Step 1: Write failing test**

In `tests/shortcut.rs`, add `rename_shortcut_avoids_collision`:
- create temp dir; write `Old (id).lnk` and a foreign file `New (id).lnk`.
- call `stirlink::shortcut::rename_shortcut(&old, &desired)`.
- assert returned path filename == `New (id) (2).lnk`, old path gone, foreign file bytes unchanged, new file bytes equal old bytes.

- [ ] **Step 2: Run test to verify it fails**

Run `cargo test --test shortcut rename_shortcut_avoids_collision`
Expected: `error[E0425]: cannot find function rename_shortcut in module stirlink::shortcut`

- [ ] **Step 3: Implement `rename_shortcut`**

In `src/shortcut.rs` add:
```rust
pub fn rename_shortcut(old: &Path, desired: &Path) -> Result<PathBuf, ShortcutError>
```
Algorithm: if `desired` exists, append ` (N)` (N from 2 upward) before `.lnk` extension until free. Windows: `MoveFileExW(HSTRING(old), HSTRING(candidate), MOVEFILE_FLAGS(0))`, map error to `ShortcutError::Com`; non-Windows: `fs::rename(old, &candidate)?`. Return candidate.

- [ ] **Step 4: Run test to verify it passes**

Run `cargo test --test shortcut rename_shortcut_avoids_collision`
Expected: PASS

- [ ] **Step 5: Commit**

`git add src/shortcut.rs tests/shortcut.rs && git commit -m "feat: add collision-safe shortcut rename helper"`

### Task 2: Use rename in edit with rollback

**Files:**
- Modify: `src/commands/edit.rs:144-159` (replace write-new-then-remove-old block)
- Test: `tests/commands.rs` (add `edit_name_renames_existing_shortcut` and `edit_name_collision_suffix`)

**Interfaces:**
- Consumes: `rename_shortcut(old, desired) -> Result<PathBuf, ShortcutError>` from Task 1; `shortcut_path`, `read_target` existing.
- Produces: updated edit behavior; no new public API.

- [ ] **Step 1: Write failing tests**

In `tests/commands.rs` add:
1. `edit_name_renames_existing_shortcut`: fixture link `edit-me`, old name `Old Name`. Record `old_path`. Call `edit::run_with_desktop` with `.name("New Name")`. Assert old path gone, `shortcut_path(&updated, desktop)` exists, `read_target` ends with `stirlink.exe`, `read_icon_location` equals `updated.icon`, and no extra `.lnk` files in desktop (count == 1).
2. `edit_name_collision_suffix`: after fixture, create a foreign file at `shortcut_path(&updated_new_link, desktop)`. Call edit. Assert foreign bytes unchanged and a `... (2).lnk` exists with updated target.

- [ ] **Step 2: Run tests to verify they fail**

Run `cargo test --test commands edit_name`
Expected: FAIL — current code removes old and writes new path, no suffix; first test may pass but collision test fails.

- [ ] **Step 3: Implement rename flow**

In `edit.rs` replace lines 144-159 with:
- compute `old_path = shortcut_path(&original, desktop)`, `new_path = shortcut_path(&link, desktop)`.
- if paths equal: `shortcut::create_or_replace_in(&link, desktop)?` (existing bytes refresh).
- else: write updated properties into `old_path` via `shortcut::create_or_replace_in_with_target`-style seam that accepts a target path override — add a new `write_shell_link_to(link, path)` seam in `shortcut.rs` if needed, or generalize `create_or_replace_in` with an explicit path parameter. Then `rename_shortcut(&old_path, &new_path)?`. On `config::save` error, rename back to `old_path` and rewrite original bytes.

- [ ] **Step 4: Run tests to verify they pass**

Run `cargo test --test commands edit_name`
Expected: PASS

- [ ] **Step 5: Full suite + commit**

Run `cargo fmt && cargo test && cargo clippy -- -D warnings`
Expected: all green.
`git add src/shortcut.rs src/commands/edit.rs tests/commands.rs docs/superpowers/specs/2026-11-29-rename-shortcut-design.md docs/superpowers/plans/2026-11-29-rename-shortcut.md && git commit -m "fix: rename shortcut on edit to preserve desktop position"`

### Task 3: Verify on real Desktop + push PR

**Files:** none (verification + push)

- [ ] **Step 1: Build and install release**

`CARGO_TARGET_DIR=<temp> cargo build --release --target x86_64-pc-windows-msvc` then `install --self` from temp release.

- [ ] **Step 2: Real-Desktop verification**

Using installed exe, `edit <id> --name "<new>"` on a test link, confirm old `.lnk` path gone, new path exists, and desktop icon count unchanged. Do not use user's real links without permission; create a temp link for verification.

- [ ] **Step 3: Push PR update**

`git push origin link-stirner` and report PR #1 updated.

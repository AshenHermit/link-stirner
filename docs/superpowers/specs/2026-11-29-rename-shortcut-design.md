# Design: preserve Desktop icon position on `edit name`

## Intent
When a link's display name changes, Windows Explorer currently sees a brand-new
`.lnk` (write new, delete old) and places it at the end of the Desktop, losing
the user's icon position. The user explicitly wants the `.lnk` **renamed**, and
a collision suffix when the target name is already taken.

## Decisions (approved in conversation)
- `.lnk` filename format stays `<sanitized name> (<id>).lnk`.
- On `edit name`, write updated properties into the existing shortcut, then
  rename the file with `MoveFileExW` instead of create+delete.
- If the destination name exists, append ` (2)`, ` (3)`, ... before `.lnk`
  until a free name is found; never overwrite another link's shortcut.
- `create`/`sync` keep their current behavior.

## Approaches
1. **Rename with `MoveFileExW` (chosen)** — Explorer treats it as the same item;
   preserves Desktop position and selection. Needs explicit collision handling.
2. **Keep id-only filename** — position never changes, but contradicts the
   required `<name> (<id>).lnk` format and the Desktop label would not follow
   the name. Rejected.
3. **Write new + delete old (current)** — simplest, but loses position. Rejected.

## Goals
- Renaming a link moves the existing `.lnk` to the new name; position preserved.
- On collision the new file gets a numeric suffix and existing shortcuts are
  untouched.
- Failure path restores the previous shortcut bytes and filename.

## Non-goals
- Changing `create`/`sync` naming.
- Clearing `cwd` or editing `app_id` via TUI.

## Implementation
- `src/shortcut.rs`: add `rename_shortcut(old, new) -> Result<PathBuf, ShortcutError>`
  using `MoveFileExW(old, candidate, MOVEFILE_REPLACE_EXISTING?)` — no replace;
  probe candidates with `Path::exists()` and call `MoveFileExW` with flags 0.
  Non-Windows stub: `fs::rename` with same suffix logic.
- `src/commands/edit.rs`: after writing updated `.lnk` to the old path (so
  Description/IconLocation are current), call `rename_shortcut` when
  `old_path != new_path`, instead of writing directly to `new_path` and
  removing `old_path`. On config-save error roll back both content and filename.
- Tests (TDD, RED first): rename keeps one file with new name + correct
  contents; collision produces `... (2).lnk`; rollback restores old path.

## Constraints
- Windows-only rename API; tests run on non-Windows stub too.
- Do not touch user Desktop positions outside tests — integration tests use a
  private temp Desktop via `run_with_desktop`.
- Do not commit untracked `docs/assets/stirnerball.blend`.

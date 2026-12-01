//! `edit` command: apply optional field changes to an existing link, then
//! revalidate, re-save and rewrite its Desktop shortcut.

use std::path::{Path, PathBuf};

use crate::cli::Command;
use crate::commands::CmdError;
use crate::config::{self, ConfigError, Link};
use crate::shortcut;
use crate::icon::{self, is_url};
use crate::resolve;

/// Fields that may be changed by an `edit` operation.
///
/// `None` means "leave unchanged"; an explicit `Some(...)` replaces the
/// stored value. `icon` is a source image path: it is prepared into the
/// cached ICO just like `create` does. `cwd` uses `Some` to set a working
/// directory; clearing it is intentionally not exposed by the CLI.
#[derive(Clone, Debug, Default)]
pub struct EditParams {
    pub name: Option<String>,
    pub icon: Option<PathBuf>,
    pub exec: Option<String>,
    pub args: Option<String>,
    pub cwd: Option<PathBuf>,
}

impl EditParams {
    /// Empty change set: every stored field is preserved.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<PathBuf>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn exec(mut self, exec: impl Into<String>) -> Self {
        self.exec = Some(exec.into());
        self
    }

    pub fn args(mut self, args: impl Into<String>) -> Self {
        self.args = Some(args.into());
        self
    }

    pub fn cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    /// Whether no fields were supplied.
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.icon.is_none()
            && self.exec.is_none()
            && self.args.is_none()
            && self.cwd.is_none()
    }
}

impl From<Command> for EditParams {
    fn from(command: Command) -> Self {
        match command {
            Command::Edit {
                id: _,
                name,
                icon,
                exec,
                args,
                cwd,
            } => Self {
                name,
                icon,
                exec,
                args,
                cwd,
            },
            _ => panic!("EditParams::from requires Command::Edit"),
        }
    }
}

/// Edit a link using the real Desktop directory.
pub fn run(id: &str, changes: EditParams) -> Result<(), CmdError> {
    let desktop = shortcut::desktop_dir()?;
    run_with_desktop(id, changes, &desktop)
}

/// Edit a link, writing its `.lnk` into `desktop` instead of the real one.
pub fn run_with_desktop(id: &str, changes: EditParams, desktop: &Path) -> Result<(), CmdError> {
    config::validate_id(id)?;

    let mut link: Link = config::load(id).map_err(|err| match err {
        ConfigError::NotFound => CmdError::Invalid(format!("link not found: {id}")),
        err => err.into(),
    })?;

    // Kept so a failed config save can restore the previous shortcut bytes.
    let original = link.clone();

    // A name-only edit must never touch the .lnk bytes: rewriting an
    // existing shortcut via IPersistFile::Save makes Explorer treat it as
    // delete+create, which drops its Desktop icon position. Renaming the
    // file is enough — the visible label comes from the filename.
    let name_only = changes.name.is_some()
        && changes.icon.is_none()
        && changes.exec.is_none()
        && changes.args.is_none()
        && changes.cwd.is_none();

    if let Some(name) = changes.name {
        link.name = name;
    }
    if let Some(source) = changes.icon {
        // A URL icon is downloaded during `icon::prepare`; only local paths
        // must exist on disk ahead of time.
        if !is_url(&source) && !source.is_file() {
            return Err(CmdError::Invalid(format!(
                "icon file does not exist: {}",
                source.display()
            )));
        }
        link.icon = icon::prepare(&source, id)?;
    }
    if let Some(exec) = changes.exec {
        // Fail before saving if the new executable cannot be resolved.
        let resolved = resolve::resolve_exe(&exec)?;
        link.exec = exec;
        // Keep the dedicated-console mode in sync with the new binary, just
        // like `create` does; otherwise editing exec leaves a stale flag.
        link.via_conhost = resolve::is_console_executable(&resolved);
    }
    if let Some(args) = changes.args {
        link.args = args;
    }
    if let Some(cwd) = changes.cwd {
        link.cwd = Some(cwd);
    }

    // Revalidate the same invariants `create` enforces.
    if link.name.trim().is_empty() {
        return Err(CmdError::Invalid("name must not be empty".to_string()));
    }
    if link.exec.trim().is_empty() {
        return Err(CmdError::Invalid("exec must not be empty".to_string()));
    }
    if link.args.trim().is_empty() {
        return Err(CmdError::Invalid("args must not be empty".to_string()));
    }
    config::validate_app_id(&link.app_id)?;

    // Refresh the shortcut at its *current* path, then rename that same file
    // if the display name changed. Renaming preserves the Desktop icon's
    // position; write-new + delete-old would make Explorer treat it as new.
    let old_path = shortcut::shortcut_path(&original, desktop);
    let desired_path = shortcut::shortcut_path(&link, desktop);
    let actual_path = if name_only {
        shortcut::rename_shortcut(&old_path, &desired_path)?
    } else if old_path == desired_path {
        shortcut::create_or_replace_at(&link, &desired_path)?;
        desired_path
    } else {
        shortcut::create_or_replace_at(&link, &old_path)?;
        shortcut::rename_shortcut(&old_path, &desired_path)?
    };

    if let Err(err) = config::save(&link, true) {
        // Compensate: restore both filename and bytes so config and Desktop
        // stay consistent after a failed save.
        if actual_path != old_path {
            let _ = shortcut::rename_shortcut(&actual_path, &old_path);
        }
        let _ = shortcut::create_or_replace_at(&original, &old_path);
        return Err(err.into());
    }

    println!("updated link: {id}");
    Ok(())
}

//! `create` command: validate inputs, prepare the icon, resolve the exe,
//! persist a link config and write the Desktop shortcut.

use std::path::PathBuf;

use crate::cli::{Args, Command};
use crate::commands::CmdError;
use crate::config::{self, Link};
#[cfg(windows)]
use crate::shortcut;
use crate::icon::{self, is_url};
use crate::resolve;

/// Parsed inputs for a create operation, usable from CLI and TUI alike.
#[derive(Clone, Debug)]
pub struct CreateParams {
    pub id: String,
    pub name: String,
    pub icon: Option<PathBuf>,
    pub exec: String,
    pub args: String,
    pub cwd: Option<PathBuf>,
    pub force: bool,
    /// Launch through `conhost.exe` in a dedicated console window.
    pub via_conhost: bool,
    /// Explicit AppUserModel ID; derived from `id` when absent.
    pub app_id: Option<String>,
}

impl CreateParams {
    /// Build params for `id`. `id` is required; `name`, `exec` and `args`
    /// start empty and are rejected by [`run`] until supplied.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: String::new(),
            icon: None,
            exec: String::new(),
            args: String::new(),
            cwd: None,
            force: false,
            via_conhost: false,
            app_id: None,
        }
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    pub fn icon(mut self, icon: impl Into<PathBuf>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn exec(mut self, exec: impl Into<String>) -> Self {
        self.exec = exec.into();
        self
    }

    pub fn args(mut self, args: impl Into<String>) -> Self {
        self.args = args.into();
        self
    }

    pub fn cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    pub fn force(mut self, force: bool) -> Self {
        self.force = force;
        self
    }

    pub fn app_id(mut self, app_id: impl Into<String>) -> Self {
        self.app_id = Some(app_id.into());
        self
    }
}

impl From<Command> for CreateParams {
    fn from(command: Command) -> Self {
        match command {
            Command::Create {
                id,
                name,
                icon,
                exec,
                args,
                cwd,
                force,
                via_conhost,
            } => Self {
                id,
                name,
                icon,
                exec,
                args,
                cwd,
                force,
                via_conhost,
                app_id: None,
            },
            _ => panic!("CreateParams::from requires Command::Create"),
        }
    }
}

/// Derive the default AppUserModel ID using the CLI's canonical rule.
fn default_app_id(id: &str) -> String {
    Args {
        id: None,
        name: None,
        icon: None,
        exec: None,
        args: None,
        cwd: None,
    }
    .app_id(id)
}

/// Validate inputs, prepare the cached icon, resolve the exe and persist a link.
pub fn run(params: CreateParams) -> Result<(), CmdError> {
    config::validate_id(&params.id)?;

    let app_id = params.app_id.unwrap_or_else(|| default_app_id(&params.id));
    config::validate_app_id(&app_id)?;

    if params.name.trim().is_empty() {
        return Err(CmdError::Invalid("name must not be empty".to_string()));
    }
    if params.exec.trim().is_empty() {
        return Err(CmdError::Invalid("exec must not be empty".to_string()));
    }
    if params.args.trim().is_empty() {
        return Err(CmdError::Invalid("args must not be empty".to_string()));
    }

    // Refuse to clobber an existing config unless --force was requested.
    if !params.force && config::load(&params.id).is_ok() {
        return Err(config::ConfigError::Exists.into());
    }

    let icon_src = params
        .icon
        .ok_or_else(|| CmdError::Invalid("icon is required".to_string()))?;
    // A URL icon is downloaded during `icon::prepare`; only local paths must
    // exist on disk ahead of time.
    if !is_url(&icon_src) && !icon_src.is_file() {
        return Err(CmdError::Invalid(format!(
            "icon file does not exist: {}",
            icon_src.display()
        )));
    }

    // Resolve before writing anything so a bad exe never leaves a config behind.
    let exe = resolve::resolve_exe(&params.exec)?;
    // Console apps need a dedicated conhost window to get their own taskbar
    // button. Auto-detect the PE subsystem so TUI/CLI creation works without
    // an explicit flag; GUI apps keep the normal launch path.
    let via_conhost = params.via_conhost || resolve::is_console_executable(&exe);
    let cached_icon = icon::prepare(&icon_src, &params.id)?;

    let link = Link {
        id: params.id,
        name: params.name,
        icon: cached_icon,
        exec: params.exec,
        args: params.args,
        cwd: params.cwd,
        app_id,
        via_conhost,
        window_match: None,
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    config::save(&link, params.force)?;
    // On non-Windows the shortcut writer is a stub; skip it so config tests
    // stay portable. Windows always writes the .lnk as part of create.
    #[cfg(windows)]
    shortcut::create_or_replace(&link)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::default_app_id;

    #[test]
    fn default_app_id_is_pascal_case_and_valid() {
        assert_eq!(default_app_id("vscode-work"), "Stirlink.VscodeWork");
        assert_eq!(default_app_id("a"), "Stirlink.A");
        assert_eq!(default_app_id("my-tool-2"), "Stirlink.MyTool2");

        let long = default_app_id(&"a".repeat(65));
        assert!(long.starts_with("Stirlink.A"));
        assert!(long.len() <= 128);
        assert!(!long.chars().any(char::is_whitespace));

        // Ids longer than the AppUserModelID budget are rejected downstream.
        assert!(crate::config::validate_app_id(&default_app_id(&"a".repeat(200))).is_err());
    }
}

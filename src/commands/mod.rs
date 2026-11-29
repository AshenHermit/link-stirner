//! Command implementations shared by the CLI and the interactive TUI.

pub mod create;
pub mod sync;

use std::fmt;

use crate::config::ConfigError;
use crate::icon::IconError;
use crate::resolve::ResolveError;
use crate::shortcut::ShortcutError;

/// Errors returned by command implementations.
#[derive(Debug)]
pub enum CmdError {
    /// Invalid user input.
    Invalid(String),
    /// Configuration store failure.
    Config(ConfigError),
    /// Icon preparation failure.
    Icon(IconError),
    /// Executable resolution failure.
    Resolve(ResolveError),
    /// Desktop shortcut failure.
    Shortcut(ShortcutError),
}

impl fmt::Display for CmdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(msg) => write!(f, "{msg}"),
            Self::Config(err) => write!(f, "{err}"),
            Self::Icon(err) => write!(f, "{err}"),
            Self::Resolve(err) => write!(f, "{err}"),
            Self::Shortcut(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for CmdError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config(err) => Some(err),
            Self::Icon(err) => Some(err),
            Self::Resolve(err) => Some(err),
            Self::Shortcut(err) => Some(err),
            Self::Invalid(_) => None,
        }
    }
}

impl From<ConfigError> for CmdError {
    fn from(err: ConfigError) -> Self {
        Self::Config(err)
    }
}

impl From<IconError> for CmdError {
    fn from(err: IconError) -> Self {
        Self::Icon(err)
    }
}

impl From<ResolveError> for CmdError {
    fn from(err: ResolveError) -> Self {
        Self::Resolve(err)
    }
}

impl From<ShortcutError> for CmdError {
    fn from(err: ShortcutError) -> Self {
        Self::Shortcut(err)
    }
}

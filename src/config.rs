//! JSON link store. Config lives under `%APPDATA%\stirlink` on Windows.
//!
//! Environment is read on every call so callers that change `APPDATA` (tests,
//! portable setups) are honoured without restarting the process.

use std::fmt;
use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Persisted launcher definition.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Link {
    pub id: String,
    pub name: String,
    pub icon: PathBuf,
    pub exec: String,
    pub args: String,
    pub cwd: Option<PathBuf>,
    pub app_id: String,
    /// When true, launch through conhost.exe so a console app gets its own
    /// `ConsoleWindowClass` window and taskbar button. Defaults to false for
    /// GUI apps (e.g. VS Code).
    #[serde(default)]
    pub via_conhost: bool,
    /// Optional window-title hint for focus matching; absent in legacy configs.
    #[serde(default)]
    pub window_match: Option<String>,
    pub created_at: String,
}

/// Errors from the config store.
#[derive(Debug)]
pub enum ConfigError {
    /// No config file for the requested id.
    NotFound,
    /// Config file already exists and overwrite was not requested.
    Exists,
    /// Invalid input or unreadable JSON.
    Invalid(String),
    /// Filesystem failure.
    Io(io::Error),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => write!(f, "link not found"),
            Self::Exists => write!(f, "link already exists (use --force to overwrite)"),
            Self::Invalid(msg) => write!(f, "invalid configuration: {msg}"),
            Self::Io(err) => write!(f, "config I/O error: {err}"),
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for ConfigError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// `(links, icons)` directories, derived from `APPDATA` each call.
///
/// Falls back to the current directory when `APPDATA` is unset (non-Windows
/// hosts / tests that did not set it) so the API never panics.
pub fn dirs() -> (PathBuf, PathBuf) {
    let root = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let links = root.join("stirlink").join("links");
    let icons = root.join("stirlink").join("icons");
    (links, icons)
}

/// Validate a link id against `^[a-z0-9-]+$`. No length cap in the spec.
pub fn validate_id(id: &str) -> Result<(), ConfigError> {
    if id.is_empty() {
        return Err(ConfigError::Invalid("id must not be empty".to_string()));
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(ConfigError::Invalid(
            "id may contain only lowercase letters, digits and '-'".to_string(),
        ));
    }
    Ok(())
}

/// Validate a Windows AppUserModelID: non-empty, <=128 chars, no whitespace.
pub fn validate_app_id(app_id: &str) -> Result<(), ConfigError> {
    if app_id.is_empty() || app_id.len() > 128 {
        return Err(ConfigError::Invalid(
            "app_id must be 1..=128 characters".to_string(),
        ));
    }
    if app_id.chars().any(char::is_whitespace) {
        return Err(ConfigError::Invalid(
            "app_id must not contain whitespace".to_string(),
        ));
    }
    Ok(())
}

fn config_path(id: &str) -> Result<PathBuf, ConfigError> {
    validate_id(id)?;
    let (links, _) = dirs();
    Ok(links.join(format!("{id}.json")))
}

/// Load a link by id. Missing file -> `NotFound`; bad JSON -> `Invalid`.
pub fn load(id: &str) -> Result<Link, ConfigError> {
    let path = config_path(id)?;
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Err(ConfigError::NotFound),
        Err(err) => return Err(ConfigError::Io(err)),
    };
    serde_json::from_slice(&bytes).map_err(|err| ConfigError::Invalid(err.to_string()))
}

/// Save a link atomically. Refuse to clobber unless `overwrite` is true.
pub fn save(link: &Link, overwrite: bool) -> Result<(), ConfigError> {
    validate_app_id(&link.app_id)?;

    let path = config_path(&link.id)?;
    let (links, icons) = dirs();
    fs::create_dir_all(&links)?;
    fs::create_dir_all(&icons)?;

    if path.exists() && !overwrite {
        return Err(ConfigError::Exists);
    }

    let json =
        serde_json::to_string_pretty(link).map_err(|err| ConfigError::Invalid(err.to_string()))?;

    // Write to a sibling temp file, then rename over the target. On Windows
    // rename fails if the destination exists, so remove it first when overwriting.
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json.as_bytes())?;
    if overwrite && path.exists() {
        fs::remove_file(&path)?;
    }
    if let Err(err) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(ConfigError::Io(err));
    }
    Ok(())
}

/// List all readable link configs. Malformed files are skipped with a warning.
pub fn list() -> Result<Vec<Link>, ConfigError> {
    let (links, _) = dirs();
    let entries = match fs::read_dir(&links) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(ConfigError::Io(err)),
    };

    let mut result = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                eprintln!("warning: skipping unreadable config entry: {err}");
                continue;
            }
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let parsed = fs::read(&path).map_err(ConfigError::Io).and_then(|bytes| {
            serde_json::from_slice::<Link>(&bytes)
                .map_err(|err| ConfigError::Invalid(err.to_string()))
        });
        match parsed {
            Ok(link) => result.push(link),
            Err(err) => eprintln!(
                "warning: skipping malformed config {}: {err}",
                path.display()
            ),
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_id_matches_lowercase_digit_hyphen_regex() {
        assert!(validate_id("vscode-work1").is_ok());
        assert!(validate_id("a").is_ok());
        assert!(validate_id("a-b-c-123").is_ok());
        // Spec has no length cap: a >64-char valid-format id must be accepted.
        assert!(validate_id("a".repeat(65).as_str()).is_ok());

        assert!(validate_id("").is_err());
        assert!(validate_id("Uppercase").is_err());
        assert!(validate_id("under_score").is_err());
        assert!(validate_id("Bad ID").is_err());
    }

    #[test]
    fn validate_app_id_accepts_normal_ids() {
        assert!(validate_app_id("Stirlink.VscodeWork").is_ok());
        assert!(validate_app_id("a".repeat(128).as_str()).is_ok());
    }

    #[test]
    fn validate_rejects_bad_paths() {
        assert!(validate_id("../evil").is_err());
        assert!(validate_id("a/b").is_err());
        assert!(validate_id("").is_err());
    }
}

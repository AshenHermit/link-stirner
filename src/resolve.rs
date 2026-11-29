//! Resolve an executable name through `where.exe`, preferring real `.exe`
//! files over `.cmd`/`.bat` shims.

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Errors from executable resolution.
#[derive(Debug)]
pub enum ResolveError {
    /// `where.exe` could not be started.
    Spawn(std::io::Error),
    /// No matching executable found.
    NotFound(String),
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn(err) => write!(f, "failed to run where.exe: {err}"),
            Self::NotFound(name) => write!(f, "could not resolve executable: {name}"),
        }
    }
}

impl std::error::Error for ResolveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Spawn(err) => Some(err),
            _ => None,
        }
    }
}

fn has_extension(path: &Path, ext: &str) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|value| value.eq_ignore_ascii_case(ext))
}

/// Find a sibling `.exe` for a `.cmd`/`.bat` shim.
///
/// Looks in the shim's own directory and its parent, matching the stem
/// case-insensitively (e.g. `bin/code` -> `Code.exe` next to `bin`).
fn sibling_exe(shim: &Path) -> Option<PathBuf> {
    let stem = shim.file_stem()?.to_str()?.to_ascii_lowercase();
    let parent = shim.parent()?;
    let candidates = [parent, parent.parent()?];
    for dir in candidates {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(text) = name.to_str() else { continue };
            if has_extension(&entry.path(), "exe")
                && text
                    .rsplit_once('.')
                    .map(|(base, _)| base.eq_ignore_ascii_case(&stem))
                    .unwrap_or(false)
            {
                return Some(entry.path());
            }
        }
    }
    None
}

/// Resolve `name` via `where.exe`, preferring a real `.exe` over shims.
pub fn resolve_exe(name: &str) -> Result<PathBuf, ResolveError> {
    let output = Command::new("where.exe")
        .arg(name)
        .output()
        .map_err(ResolveError::Spawn)?;
    if !output.status.success() {
        return Err(ResolveError::NotFound(name.to_string()));
    }

    let lines: Vec<PathBuf> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect();
    if lines.is_empty() {
        return Err(ResolveError::NotFound(name.to_string()));
    }

    if let Some(exe) = lines.iter().find(|p| has_extension(p, "exe")) {
        return Ok(exe.clone());
    }

    if let Some(shim) = lines
        .iter()
        .find(|p| has_extension(p, "cmd") || has_extension(p, "bat"))
    {
        if let Some(exe) = sibling_exe(shim) {
            return Ok(exe);
        }
    }

    Ok(lines[0].clone())
}

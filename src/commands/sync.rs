//! `sync` command: rewrite every Desktop shortcut from stored configs.

use crate::commands::CmdError;
use crate::config;
use crate::shortcut;

/// Rewrite all links; returns the number of shortcuts written.
pub fn run() -> Result<usize, CmdError> {
    let links = config::list()?;
    let mut written = 0;
    for link in &links {
        shortcut::create_or_replace(link)?;
        written += 1;
    }
    Ok(written)
}

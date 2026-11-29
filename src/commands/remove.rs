//! `remove` command: delete a link's config, cached icon and Desktop shortcut.
//!
//! Removal is idempotent: a missing config prints a "not found" line and
//! succeeds. The `*_with_desktop` seam lets tests pass a temp directory
//! instead of the real Desktop.

use std::fs;
use std::path::Path;

use crate::commands::CmdError;
use crate::config::{self, ConfigError};
use crate::shortcut;

/// Remove a link using the real Desktop directory.
pub fn run(id: &str) -> Result<(), CmdError> {
    let desktop = shortcut::desktop_dir()?;
    run_with_desktop(id, &desktop)
}

/// Remove a link, deleting its `.lnk` from `desktop` instead of the real one.
pub fn run_with_desktop(id: &str, desktop: &Path) -> Result<(), CmdError> {
    let link = match config::load(id) {
        Ok(link) => link,
        Err(ConfigError::NotFound) => {
            println!("link not found: {id}");
            return Ok(());
        }
        Err(err) => return Err(err.into()),
    };

    let (links, icons) = config::dirs();
    let config_path = links.join(format!("{id}.json"));
    let icon_path = icons.join(format!("{id}.ico"));
    let lnk_path = shortcut::shortcut_path(&link, desktop);

    for path in [&config_path, &icon_path, &lnk_path] {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(CmdError::Config(err.into())),
        }
    }

    println!("removed link: {id}");
    Ok(())
}

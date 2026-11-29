//! `list` command: print a plain table of stored links.

use crate::commands::CmdError;
use crate::config;

/// Print all links as an aligned `id / name / exec / app_id` table.
pub fn run() -> Result<(), CmdError> {
    let mut links = config::list()?;
    links.sort_by(|a, b| a.id.cmp(&b.id));

    if links.is_empty() {
        println!("no links configured");
        return Ok(());
    }

    let id_w = links.iter().map(|l| l.id.len()).max().unwrap_or(2).max(2);
    let name_w = links
        .iter()
        .map(|l| l.name.chars().count())
        .max()
        .unwrap_or(4)
        .max(4);
    let exec_w = links
        .iter()
        .map(|l| l.exec.chars().count())
        .max()
        .unwrap_or(4)
        .max(4);
    // app_id is the last column, so it needs no padding.
    println!(
        "{:<id_w$}  {:<name_w$}  {:<exec_w$}  app_id",
        "id", "name", "exec"
    );
    for link in &links {
        println!(
            "{:<id_w$}  {:<name_w$}  {:<exec_w$}  {}",
            link.id, link.name, link.exec, link.app_id
        );
    }
    Ok(())
}

//! `doctor` command: report config, cached-icon and Desktop-shortcut health.
//!
//! [`run`] prints one ✓/✗ line per check plus a summary. [`run_with_desktop`]
//! returns the structured report and accepts an explicit Desktop directory so
//! tests never touch the real Desktop.

use std::path::Path;

use crate::commands::CmdError;
use crate::config;
use crate::resolve;
use crate::shortcut;

/// Structured health report. Every vector holds the ids that failed a check.
#[derive(Clone, Debug, Default)]
pub struct DoctorReport {
    pub total: usize,
    pub missing_exe: Vec<String>,
    pub missing_icon: Vec<String>,
    pub missing_shortcut: Vec<String>,
    pub stale_target: Vec<String>,
}

/// Run health checks against the real Desktop and print the report.
pub fn run() -> Result<DoctorReport, CmdError> {
    let desktop = shortcut::desktop_dir()?;
    let report = run_with_desktop(&desktop)?;
    print_report(&report);
    Ok(report)
}

/// Run health checks against `desktop` without printing.
pub fn run_with_desktop(desktop: &Path) -> Result<DoctorReport, CmdError> {
    let links = config::list()?;
    let installed = shortcut::try_installed_exe()?;
    let mut report = DoctorReport {
        total: links.len(),
        ..DoctorReport::default()
    };

    for link in &links {
        if resolve::resolve_exe(&link.exec).is_err() {
            report.missing_exe.push(link.id.clone());
        }
        if !link.icon.is_file() {
            report.missing_icon.push(link.id.clone());
        }

        let lnk = shortcut::shortcut_path(link, desktop);
        if !lnk.is_file() {
            report.missing_shortcut.push(link.id.clone());
        } else {
            match shortcut::read_target(&lnk) {
                Ok(target) if target != installed => report.stale_target.push(link.id.clone()),
                Ok(_) => {}
                Err(err) => {
                    // An unreadable .lnk is a broken shortcut, not a system
                    // failure that should abort the whole report.
                    eprintln!("warning: cannot read shortcut {}: {err}", lnk.display());
                    report.missing_shortcut.push(link.id.clone());
                }
            }
        }
    }
    Ok(report)
}

/// Print one line per check with ✓/✗ and a short summary.
fn print_report(report: &DoctorReport) {
    println!("doctor: {} link(s) checked", report.total);
    print_check("executable resolvable", &report.missing_exe, report.total);
    print_check("cached icon present", &report.missing_icon, report.total);
    print_check(
        "desktop shortcut present",
        &report.missing_shortcut,
        report.total,
    );
    print_check(
        "shortcut target current",
        &report.stale_target,
        report.total,
    );
}

fn print_check(label: &str, failed: &[String], total: usize) {
    for id in failed {
        println!("  ✗ {label}: {id}");
    }
    let ok = total.saturating_sub(failed.len());
    if ok > 0 {
        println!("  ✓ {label}: {ok} ok");
    }
}

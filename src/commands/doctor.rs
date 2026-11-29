//! `doctor` command: report config, cached-icon and Desktop-shortcut health.
//!
//! [`run`] prints one ✓/✗ line per check plus a summary. [`run_with_desktop`]
//! returns the structured report and accepts an explicit Desktop directory so
//! tests never touch the real Desktop.

use std::path::{Path, PathBuf};

use crate::commands::CmdError;
use crate::config;
use crate::resolve;
use crate::shortcut;

/// Structured health report. Every vector holds the ids that failed a check.
#[derive(Clone, Debug, Default)]
pub struct DoctorReport {
    pub total: usize,
    /// Windows version as `major.minor.build`, or `n/a` off Windows.
    pub windows_version: String,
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
///
/// An unavailable install directory is not fatal: the executable and icon
/// checks still run, and target verification is skipped with a warning.
pub fn run_with_desktop(desktop: &Path) -> Result<DoctorReport, CmdError> {
    let installed = match shortcut::try_installed_exe() {
        Ok(path) => Some(path),
        Err(err) => {
            eprintln!("warning: cannot verify shortcut targets: {err}");
            None
        }
    };
    run_with_installed(desktop, installed)
}

/// Health-check seam with an injectable installed-launcher path. `None`
/// disables target comparison without aborting the rest of the report.
pub fn run_with_installed(
    desktop: &Path,
    installed: Option<PathBuf>,
) -> Result<DoctorReport, CmdError> {
    let links = config::list()?;
    let mut report = DoctorReport {
        total: links.len(),
        windows_version: windows_version(),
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
        } else if let Some(installed) = &installed {
            match shortcut::read_target(&lnk) {
                Ok(target) if !same_path(&target, installed) => {
                    report.stale_target.push(link.id.clone())
                }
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

/// Real OS version from `RtlGetVersion` (ntdll), which is not subject to the
/// `GetVersionExW` manifest/compatibility shims. Returns `n/a` when the call
/// fails or the binary is not running on Windows.
#[cfg(windows)]
fn windows_version() -> String {
    use windows::Wdk::System::SystemServices::RtlGetVersion;
    use windows::Win32::System::SystemInformation::OSVERSIONINFOW;

    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a correctly sized, writable structure with its size
    // field set; RtlGetVersion only writes to that structure.
    let status = unsafe { RtlGetVersion(&mut info) };
    if status.0 < 0 {
        return "n/a".to_string();
    }
    format!(
        "{}.{}.{}",
        info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber
    )
}

#[cfg(not(windows))]
fn windows_version() -> String {
    "n/a".to_string()
}

/// Version line printed by [`print_report`]. Kept separate so it can be tested
/// without capturing stdout.
fn version_line(report: &DoctorReport) -> String {
    format!("doctor: Windows {}", report.windows_version)
}

/// Compare two launcher paths using Windows path semantics: case-insensitive,
/// ignoring a `\\?\` verbatim prefix. Exact equality is used elsewhere.
#[cfg(windows)]
fn same_path(a: &Path, b: &Path) -> bool {
    fn normalize(path: &Path) -> String {
        let text = path.to_string_lossy();
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        text.replace('/', "\\").to_ascii_lowercase()
    }
    normalize(a) == normalize(b)
}

#[cfg(not(windows))]
fn same_path(a: &Path, b: &Path) -> bool {
    a == b
}

/// Print one line per check with ✓/✗ and a short summary.
fn print_report(report: &DoctorReport) {
    println!("{}", version_line(report));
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

#[cfg(test)]
mod tests {
    use super::{version_line, windows_version, DoctorReport};

    #[test]
    fn report_carries_real_os_version() {
        let version = windows_version();
        assert!(!version.is_empty());
        if cfg!(windows) {
            assert_ne!(version, "n/a");
            let parts: Vec<&str> = version.split('.').collect();
            assert_eq!(parts.len(), 3, "{version}");
            assert!(parts
                .iter()
                .all(|part| !part.is_empty() && part.parse::<u32>().is_ok()));
        } else {
            assert_eq!(version, "n/a");
        }

        let mut report = DoctorReport::default();
        assert_eq!(report.windows_version, "");
        report.windows_version = version;
        assert_eq!(
            version_line(&report),
            format!("doctor: Windows {}", report.windows_version)
        );
    }
}

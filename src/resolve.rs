//! Resolve an executable name through `where.exe`, preferring real `.exe`
//! files over `.cmd`/`.bat` shims.

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

/// Errors from executable resolution.
#[derive(Debug)]
pub enum ResolveError {
    /// `where.exe` could not be started.
    Spawn(std::io::Error),
    /// `where.exe` reported no matches (exit code 1, empty stdout).
    NotFound(String),
    /// `where.exe` failed for another reason; stderr is preserved verbatim.
    Failed {
        name: String,
        code: Option<i32>,
        stderr: String,
    },
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn(err) => write!(f, "failed to run where.exe: {err}"),
            Self::NotFound(name) => write!(f, "could not resolve executable: {name}"),
            Self::Failed { name, code, stderr } => {
                let stderr = stderr.trim();
                match (code, stderr.is_empty()) {
                    (Some(code), false) => {
                        write!(f, "where.exe failed for {name} (exit {code}): {stderr}")
                    }
                    (Some(code), true) => {
                        write!(f, "where.exe failed for {name} (exit {code})")
                    }
                    (None, false) => write!(f, "where.exe failed for {name}: {stderr}"),
                    (None, true) => write!(f, "where.exe failed for {name}"),
                }
            }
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
/// case-insensitively (e.g. `bin/code.cmd` -> `Code.exe` next to `bin`).
/// Only real files are considered; when several match, an exact stem-case
/// match wins, then lexicographic file-name order.
fn sibling_exe(shim: &Path) -> Option<PathBuf> {
    let stem = shim.file_stem()?.to_str()?.to_string();
    let lower = stem.to_ascii_lowercase();
    let parent = shim.parent()?;
    let mut matches = Vec::new();
    for dir in [parent, parent.parent()?] {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if !kind.is_file() || !has_extension(&entry.path(), "exe") {
                continue;
            }
            let Some(text) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            let Some((base, _)) = text.rsplit_once('.') else {
                continue;
            };
            if base.eq_ignore_ascii_case(&lower) {
                matches.push((base == stem, text, entry.path()));
            }
        }
    }
    matches.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    matches.into_iter().next().map(|(_, _, path)| path)
}

/// Classify a non-zero `where.exe` exit without losing the real error.
fn nonzero_error(name: &str, status: ExitStatus, stdout: &[u8], stderr: &[u8]) -> ResolveError {
    let has_results = String::from_utf8_lossy(stdout)
        .lines()
        .any(|line| !line.trim().is_empty());
    // `where.exe` exits 1 with empty stdout when nothing matches. Any other
    // non-zero exit (or output despite failure) is a genuine error.
    if !has_results && status.code() == Some(1) {
        return ResolveError::NotFound(name.to_string());
    }
    ResolveError::Failed {
        name: name.to_string(),
        code: status.code(),
        stderr: String::from_utf8_lossy(stderr).into_owned(),
    }
}

/// Resolve `name` via `where.exe`, preferring a real `.exe` over shims.
pub fn resolve_exe(name: &str) -> Result<PathBuf, ResolveError> {
    // `where.exe` only searches PATH patterns; it rejects explicit absolute
    // paths with exit code 2 on Windows. Accept a path that already points at
    // a real file before invoking it.
    let explicit = Path::new(name);
    if explicit.components().count() > 1 && explicit.is_file() {
        return Ok(explicit.to_path_buf());
    }

    let output = Command::new("where.exe")
        .arg(name)
        .output()
        .map_err(ResolveError::Spawn)?;

    if !output.status.success() {
        return Err(nonzero_error(
            name,
            output.status,
            &output.stdout,
            &output.stderr,
        ));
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

/// Windows PE subsystem value (2 = GUI, 3 = console). Pure and testable.
fn pe_subsystem(bytes: &[u8]) -> Option<u16> {
    let read_u16 = |at: usize| -> Option<u16> {
        let raw = bytes.get(at..at + 2)?;
        Some(u16::from_le_bytes([raw[0], raw[1]]))
    };
    let read_u32 = |at: usize| -> Option<u32> {
        let raw = bytes.get(at..at + 4)?;
        Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
    };
    if bytes.first() != Some(&b'M') || bytes.get(1) != Some(&b'Z') {
        return None;
    }
    let pe = read_u32(0x3c)? as usize;
    if bytes.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    // COFF header is 20 bytes; the optional header follows it. Subsystem sits
    // at offset 68 in both PE32 (0x10b) and PE32+ (0x20b).
    let optional = pe + 24;
    match read_u16(optional)? {
        0x10b | 0x20b => read_u16(optional + 68),
        _ => None,
    }
}

/// Does `exe` target the Windows console subsystem? Used to give console apps
/// a dedicated window automatically, without requiring `--via-conhost`.
pub fn is_console_executable(exe: &Path) -> bool {
    std::fs::read(exe)
        .ok()
        .and_then(|bytes| pe_subsystem(&bytes))
        == Some(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("stirlink-sibling-{tag}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sibling_exe_matches_shim_stem_case_insensitively() {
        let root = temp_dir("case");
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("code.cmd"), "@echo shim").unwrap();
        std::fs::write(root.join("Codec.exe"), b"MZ").unwrap();
        std::fs::write(root.join("Code.exe"), b"MZ").unwrap();
        assert_eq!(
            sibling_exe(&bin.join("code.cmd"))
                .unwrap()
                .file_name()
                .unwrap(),
            "Code.exe"
        );
    }

    #[test]
    fn sibling_exe_is_deterministic_across_directories() {
        // Windows filesystems are case-insensitive: two names differing only
        // by case cannot coexist in one directory. Put candidates in separate
        // directories instead. The shim's own directory is searched before
        // its parent, and an exact stem-case match wins over a mixed-case one.
        let root = temp_dir("determinism");
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("code.cmd"), "@echo shim").unwrap();
        std::fs::write(root.join("Code.exe"), b"MZ").unwrap();
        std::fs::write(bin.join("code.exe"), b"MZ").unwrap();
        assert_eq!(
            sibling_exe(&bin.join("code.cmd"))
                .unwrap()
                .file_name()
                .unwrap(),
            "code.exe"
        );

        std::fs::remove_file(bin.join("code.exe")).unwrap();
        assert_eq!(
            sibling_exe(&bin.join("code.cmd"))
                .unwrap()
                .file_name()
                .unwrap(),
            "Code.exe"
        );
    }

    #[test]
    fn sibling_exe_ignores_directories_and_unrelated_exes() {
        let root = temp_dir("files-only");
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("code.bat"), "@echo shim").unwrap();
        std::fs::create_dir_all(bin.join("Code.exe")).unwrap();
        assert!(sibling_exe(&bin.join("code.bat")).is_none());
    }

    fn pe_image(subsystem: u16) -> Vec<u8> {
        let mut bytes = vec![0u8; 160];
        bytes[0] = b'M';
        bytes[1] = b'Z';
        bytes[0x3c..0x40].copy_from_slice(&64u32.to_le_bytes());
        bytes[64..68].copy_from_slice(b"PE\0\0");
        // Optional header starts at 88; both PE32 and PE32+ store Subsystem
        // at offset 68 within it.
        bytes[88..90].copy_from_slice(&0x20bu16.to_le_bytes());
        bytes[156..158].copy_from_slice(&subsystem.to_le_bytes());
        bytes
    }

    #[test]
    fn pe_subsystem_distinguishes_console_from_gui() {
        assert_eq!(super::pe_subsystem(&pe_image(3)), Some(3));
        assert_eq!(super::pe_subsystem(&pe_image(2)), Some(2));
    }

    #[test]
    fn pe_subsystem_rejects_truncated_or_invalid_headers() {
        assert_eq!(super::pe_subsystem(&pe_image(3)[..100]), None);
        let mut bad = pe_image(3);
        bad[64] = b'X';
        assert_eq!(super::pe_subsystem(&bad), None);
    }

    #[test]
    fn explicit_existing_path_resolves_without_where() {
        let dir = temp_dir("explicit");
        let exe = dir.join("MyApp.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        assert_eq!(resolve_exe(&exe.to_string_lossy()).unwrap(), exe);
    }

    #[test]
    fn where_error_is_not_classified_as_not_found() {
        // `/INVALID` is parsed by where.exe as an option, not a search pattern.
        let err = resolve_exe("/INVALID").unwrap_err();
        assert!(
            matches!(err, ResolveError::Failed { .. }),
            "expected Failed, got {err:?}"
        );
        assert!(err.to_string().contains("where.exe failed"));
    }
}

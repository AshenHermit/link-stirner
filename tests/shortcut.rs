//! Cross-platform-safe tests for install-path logic. COM shortcut writing is
//! verified manually on Windows (see task-5-report.md).

use std::path::PathBuf;

/// A unique temp file used as the source of an install copy.
fn unique_temp_file() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "stirlink-install-src-{}-{nanos}.exe",
        std::process::id()
    ));
    std::fs::write(&path, b"MZ-stirlink-test-source").unwrap();
    path
}

#[test]
fn installed_exe_path_is_fixed() {
    let p = stirlink::shortcut::installed_exe();
    assert!(p.to_string_lossy().contains("stirlink"));
    assert!(p.to_string_lossy().ends_with("stirlink.exe"));
}

#[test]
fn install_exe_copies_source() {
    let tmp = unique_temp_file();
    let dst = stirlink::shortcut::install_exe(&tmp).unwrap();
    assert_eq!(std::fs::read(&tmp).unwrap(), std::fs::read(&dst).unwrap());
}

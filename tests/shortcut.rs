//! Cross-platform-safe tests for install-path logic. COM shortcut writing is
//! verified manually on Windows (see task-5-report.md).

use std::path::PathBuf;

/// Temp source file and isolated install dir, removed on drop even on panic.
struct TempInstallFixture {
    source: PathBuf,
    install_dir: PathBuf,
}

impl TempInstallFixture {
    fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "stirlink-install-test-{}-{nanos}",
            std::process::id()
        ));
        let install_dir = root.join("install");
        std::fs::create_dir_all(&install_dir).unwrap();
        let source = root.join("source.exe");
        std::fs::write(&source, b"MZ-stirlink-test-source").unwrap();
        Self {
            source,
            install_dir,
        }
    }
}

impl Drop for TempInstallFixture {
    fn drop(&mut self) {
        let root = self.source.parent().unwrap();
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn installed_exe_path_is_fixed() {
    let p = stirlink::shortcut::installed_exe();
    assert!(p.to_string_lossy().contains("stirlink"));
    assert!(p.to_string_lossy().ends_with("stirlink.exe"));
}

#[test]
fn install_exe_copies_source() {
    let fixture = TempInstallFixture::new();
    // Redirect the copy target through the path-injectable seam so the real
    // %LOCALAPPDATA%\stirlink\stirlink.exe is never touched.
    let dst = stirlink::shortcut::install_exe_to(&fixture.source, &fixture.install_dir).unwrap();
    assert_eq!(dst, fixture.install_dir.join("stirlink.exe"));
    assert_eq!(
        std::fs::read(&fixture.source).unwrap(),
        std::fs::read(&dst).unwrap()
    );
}

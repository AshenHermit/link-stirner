//! Cross-platform-safe tests for install-path logic. COM shortcut writing is
//! verified manually on Windows (see task-5-report.md).

use std::path::{Path, PathBuf};

use stirlink::config::Link;

fn link(id: &str, name: &str) -> Link {
    Link {
        id: id.to_string(),
        name: name.to_string(),
        icon: PathBuf::from("icon.ico"),
        exec: "code".to_string(),
        args: String::new(),
        cwd: None,
        app_id: "Hermit.Test".to_string(),
        via_conhost: false,
        window_match: None,
        created_at: "2026-01-01".to_string(),
    }
}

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
fn shortcut_filename_uses_display_name_and_id() {
    let desktop = Path::new("C:\\Users\\hermit\\Desktop");
    let path = stirlink::shortcut::shortcut_path(&link("vscode-work", "Work Project"), desktop);
    assert_eq!(
        path,
        desktop.join("Work Project (vscode-work).lnk"),
        "display name must appear in the .lnk filename; id keeps it unique"
    );
}

#[test]
fn rename_shortcut_avoids_collision() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "stirlink-rename-test-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let old = dir.join("Old (id).lnk");
    let desired = dir.join("New (id).lnk");
    std::fs::write(&old, b"old bytes").unwrap();
    std::fs::write(&desired, b"foreign bytes").unwrap();

    let actual = stirlink::shortcut::rename_shortcut(&old, &desired).unwrap();

    assert_eq!(actual.file_name().unwrap(), "New (id) (2).lnk");
    assert!(!old.exists(), "source must be gone after rename");
    assert_eq!(std::fs::read(&desired).unwrap(), b"foreign bytes");
    assert_eq!(std::fs::read(&actual).unwrap(), b"old bytes");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(windows)]
#[test]
fn shortcut_hides_launcher_console() {
    let fixture = TempInstallFixture::new();
    let path = stirlink::shortcut::create_or_replace_in_with_target(
        &link("hide-console", "Hide Console"),
        &fixture.install_dir,
        &fixture.source,
    )
    .unwrap();
    // ShowCommand lives at byte 60 of the ShellLink header. Read the saved
    // bytes rather than a COM getter: callers only care what Explorer sees.
    let bytes = std::fs::read(&path).unwrap();
    let show = i32::from_le_bytes(bytes[60..64].try_into().unwrap());
    assert_eq!(
        show, 0,
        "shortcut must launch the console app hidden (SW_HIDE)"
    );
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

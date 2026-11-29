//! Integration tests for the `create` command: exe resolution and validation.

use std::path::PathBuf;
use std::sync::OnceLock;

use stirlink::commands::create::CreateParams;

/// Unique APPDATA per test binary so parallel test runs cannot share state.
fn appdata() -> &'static PathBuf {
    static APPDATA: OnceLock<PathBuf> = OnceLock::new();
    APPDATA.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "stirlink-create-test-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("APPDATA", &dir);
        dir
    })
}

fn sample_create_params() -> CreateParams {
    appdata();
    CreateParams::new("vscode-work")
        .name("Work Project")
        .exec("code")
        .args("C:\\Projects\\Work")
}

#[test]
fn resolve_exe_prefers_code_exe_over_bin_shim() {
    // A canonical VS Code install exposes `bin/code` (shim) and root `Code.exe`.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("stirlink-path-test-{nanos}"));
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("code"), "@echo shim\r\n").unwrap();
    std::fs::write(root.join("Code.exe"), b"MZ").unwrap();

    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let mut path = vec![root.clone().into_os_string()];
    path.push(old_path.clone());
    std::env::set_var(
        "PATH",
        std::ffi::OsString::from_iter(path.iter().map(|p| p.as_os_str())),
    );

    let resolved = stirlink::resolve::resolve_exe("code").unwrap();
    std::env::set_var("PATH", old_path);

    assert!(
        resolved.to_string_lossy().ends_with("Code.exe"),
        "expected real Code.exe, got {}",
        resolved.display()
    );
}

#[test]
fn create_rejects_missing_icon_before_writing_config() {
    let missing = appdata().join("does-not-exist.png");
    assert!(!missing.exists());
    assert!(stirlink::commands::create::run(sample_create_params().icon(missing)).is_err());
    assert!(stirlink::config::list().unwrap().is_empty());
}

#[test]
fn create_rejects_app_id_with_space() {
    let params = sample_create_params().app_id("Stirlink. Bad ID");
    assert!(stirlink::commands::create::run(params).is_err());
    assert!(stirlink::config::list().unwrap().is_empty());
}

//! Integration tests for the `create` command: exe resolution and validation.
//!
//! Environment is process-global, so every test that reads or writes `PATH`,
//! `APPDATA` or the config store holds one shared lock for its whole body.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread;

use stirlink::commands::create::CreateParams;

fn env_lock() -> MutexGuard<'static, ()> {
    static ENV_LOCK: Mutex<()> = Mutex::new(());
    ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Unique APPDATA per test binary; call only while holding `env_lock`.
fn appdata_unlocked() -> &'static PathBuf {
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

fn has_config(id: &str) -> bool {
    stirlink::config::list()
        .unwrap()
        .iter()
        .any(|link| link.id == id)
}

fn valid_icon(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    let image = ico::IconImage::from_rgba_data(1, 1, vec![255, 0, 0, 255]);
    dir.add_entry(ico::IconDirEntry::encode(&image).unwrap());
    dir.write(std::fs::File::create(&path).unwrap()).unwrap();
    path
}

/// Run a closure with `PATH` restricted to `dir` and System32, restoring it
/// afterwards. Holds the environment lock for the whole mutation.
fn with_temp_path<T>(dir: &Path, action: impl FnOnce() -> T) -> T {
    let _guard = env_lock();
    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    let system32 = PathBuf::from(windir).join("System32");
    let new_path = format!("{};{}", dir.display(), system32.display());
    std::env::set_var("PATH", new_path);
    let result = action();
    std::env::set_var("PATH", old_path);
    result
}

fn sample_create_params(id: &str) -> CreateParams {
    CreateParams::new(id)
        .name("Work Project")
        .exec("where.exe")
        .args("C:\\Projects\\Work")
}

#[test]
fn resolve_exe_prefers_code_exe_over_bin_shim() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("stirlink-path-test-{nanos}"));
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("code"), "@echo shim\r\n").unwrap();
    std::fs::write(root.join("Code.exe"), b"MZ").unwrap();

    let resolved = with_temp_path(&root, || stirlink::resolve::resolve_exe("code").unwrap());
    assert!(
        resolved.to_string_lossy().ends_with("Code.exe"),
        "expected real Code.exe, got {}",
        resolved.display()
    );
}

#[test]
fn resolve_exe_resolves_cmd_shim_to_sibling_exe() {
    // Canonical VS Code layout: PATH points at `bin`, which has `code.cmd`
    // but no `.exe`; the real binary is the parent's `Code.exe`.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("stirlink-shim-path-{nanos}"));
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("code.cmd"), "@echo shim\r\n").unwrap();
    std::fs::write(root.join("Code.exe"), b"MZ").unwrap();

    let resolved = with_temp_path(&bin, || stirlink::resolve::resolve_exe("code").unwrap());
    assert!(
        resolved.to_string_lossy().ends_with("Code.exe"),
        "expected sibling Code.exe for the shim, got {}",
        resolved.display()
    );
}

#[test]
fn create_rejects_missing_icon_before_writing_config() {
    let _guard = env_lock();
    let appdata = appdata_unlocked();
    let id = "missing-icon-test";
    let missing = appdata.join("does-not-exist.png");
    assert!(!missing.exists());
    assert!(stirlink::commands::create::run(sample_create_params(id).icon(missing)).is_err());
    assert!(!has_config(id));
}

#[test]
fn create_rejects_app_id_with_space() {
    let _guard = env_lock();
    let appdata = appdata_unlocked();
    let id = "bad-app-id-test";
    // A valid icon is supplied so the failure is specifically the AppID.
    let icon = valid_icon(appdata, "bad-app-id.ico");
    let params = sample_create_params(id)
        .icon(icon)
        .app_id("Stirlink. Bad ID");
    let err = stirlink::commands::create::run(params).unwrap_err();
    assert!(
        err.to_string().contains("whitespace"),
        "unexpected error: {err}"
    );
    assert!(!has_config(id));
}

#[test]
fn create_rejects_empty_args() {
    let _guard = env_lock();
    let appdata = appdata_unlocked();
    let id = "empty-args-test";
    let icon = valid_icon(appdata, "empty-args.ico");
    let params = sample_create_params(id).args("").icon(icon);
    let err = stirlink::commands::create::run(params).unwrap_err();
    assert!(
        err.to_string().contains("args must not be empty"),
        "unexpected error: {err}"
    );
    assert!(!has_config(id));
}

#[test]
fn png_to_multi_ico_has_six_png_entries_at_expected_sizes() {
    let _guard = env_lock();
    let appdata = appdata_unlocked();

    // Odd source dimensions; every generated entry must still be square and
    // PNG-encoded (ico reserves PNG payloads for Vista+ icon entries).
    let mut rgba = image::RgbaImage::new(37, 19);
    for (x, y, pixel) in rgba.enumerate_pixels_mut() {
        *pixel = image::Rgba([(x * 7) as u8, (y * 13) as u8, 200, 255]);
    }
    let source = appdata.join("odd-size-source.png");
    rgba.save_with_format(&source, image::ImageFormat::Png)
        .unwrap();

    let cached = stirlink::icon::prepare(&source, "png-to-multi-ico").unwrap();
    let dir = ico::IconDir::read(std::fs::File::open(&cached).unwrap()).unwrap();
    let entries = dir.entries();
    assert_eq!(
        entries.len(),
        6,
        "expected 6 icon entries, got {}",
        entries.len()
    );

    let sizes: Vec<(u32, u32)> = entries
        .iter()
        .map(|entry| (entry.width(), entry.height()))
        .collect();
    assert_eq!(
        sizes,
        [
            (16, 16),
            (32, 32),
            (48, 48),
            (64, 64),
            (128, 128),
            (256, 256)
        ]
    );

    for (index, entry) in entries.iter().enumerate() {
        assert!(entry.is_png(), "entry {index} must be PNG-encoded");
        let decoded = entry.decode().unwrap();
        assert_eq!((decoded.width(), decoded.height()), sizes[index]);
    }
}

#[test]
fn create_detects_console_subsystem_automatically() {
    let _guard = env_lock();
    let appdata = appdata_unlocked();

    // Real system binaries: where.exe is a console-subsystem image, notepad.exe
    // is a GUI-subsystem image. No flag must be needed for the console case.
    let icon = valid_icon(appdata, "console-detect.ico");

    for (id, exe, expected) in [
        ("console-detect-test", "where.exe", true),
        ("gui-detect-test", "notepad.exe", false),
    ] {
        let params = CreateParams::new(id)
            .name("Detected")
            .icon(&icon)
            .exec(exe)
            .args("--restore");
        stirlink::commands::create::run(params).unwrap();
        assert_eq!(
            stirlink::config::load(id).unwrap().via_conhost,
            expected,
            "{id}"
        );
    }
}

#[test]
fn create_uses_derived_pascal_case_app_id() {
    let _guard = env_lock();
    let appdata = appdata_unlocked();
    let id = "vscode-work";
    let icon = valid_icon(appdata, "derived-app-id.ico");
    stirlink::commands::create::run(sample_create_params(id).icon(icon)).unwrap();

    let link = stirlink::config::load(id).unwrap();
    assert_eq!(link.app_id, "Stirlink.VscodeWork");
    assert!(link.app_id.len() <= 128);
    assert!(!link.app_id.chars().any(char::is_whitespace));
    assert!(link.icon.is_file(), "cached icon must exist");
}

/// Serves a small PNG on an ephemeral loopback port and returns the port.
#[cfg(windows)]
fn serve_png() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();

    let img = image::RgbaImage::new(8, 8);
    let mut png = Vec::new();
    img.write_to(
        &mut std::io::Cursor::new(&mut png),
        image::ImageFormat::Png,
    )
    .unwrap();
    let response = format!(
        "HTTP/1.0 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\r\n",
        png.len()
    );

    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let mut total = 0;
        loop {
            let n = stream.read(&mut buf[total..]).unwrap_or(0);
            if n == 0 || total + n >= buf.len() {
                break;
            }
            total += n;
            if total >= 4 && &buf[total - 4..total] == b"\r\n\r\n" {
                break;
            }
        }
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.write_all(&png);
        let _ = stream.flush();
    });

    port
}

#[cfg(windows)]
#[test]
fn prepare_downloads_url_icon() {
    let _guard = env_lock();
    let _appdata = appdata_unlocked();

    let port = serve_png();
    let url = PathBuf::from(format!("http://127.0.0.1:{port}/icon.png"));

    let cached = stirlink::icon::prepare(&url, "url-icon-test").unwrap();
    assert!(cached.is_file(), "cached icon must exist: {}", cached.display());

    let dir = ico::IconDir::read(std::fs::File::open(&cached).unwrap()).unwrap();
    let entries: Vec<_> = dir.entries().iter().cloned().collect();
    assert_eq!(
        entries.len(),
        6,
        "expected 6 icon entries, got {}",
        entries.len()
    );
    for entry in &entries {
        assert!(entry.is_png(), "icon entry must be PNG-encoded");
    }
}

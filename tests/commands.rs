//! Integration tests for `remove`, `edit`, `list` and `doctor`.
//!
//! Every test redirects `APPDATA` to a private temp directory and passes an
//! explicit temp "Desktop" through the command seams, so neither the real
//! config store nor the real Desktop is ever touched. The process-global
//! environment lock is shared with all other tests that mutate `APPDATA`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use stirlink::commands::doctor::DoctorReport;
use stirlink::commands::edit::EditParams;
use stirlink::config::{self, Link};

fn env_lock() -> MutexGuard<'static, ()> {
    static ENV_LOCK: Mutex<()> = Mutex::new(());
    ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "stirlink-commands-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("appdata")).unwrap();
        std::fs::create_dir_all(root.join("desktop")).unwrap();
        Self { root }
    }

    fn appdata(&self) -> PathBuf {
        self.root.join("appdata")
    }

    fn desktop(&self) -> PathBuf {
        self.root.join("desktop")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn sample_link(id: &str, name: &str, exec: &str) -> Link {
    Link {
        id: id.to_string(),
        name: name.to_string(),
        icon: PathBuf::new(),
        exec: exec.to_string(),
        args: "--arg".to_string(),
        cwd: None,
        app_id: format!("Stirlink.{id}"),
        via_conhost: false,
        window_match: None,
        created_at: "2026-11-29T00:00:00Z".to_string(),
    }
}

fn write_fixture_link(fixture: &Fixture, link: &Link) -> Link {
    std::fs::create_dir_all(fixture.appdata().join("stirlink").join("icons")).unwrap();
    let icon = fixture
        .appdata()
        .join("stirlink")
        .join("icons")
        .join(format!("{}.ico", link.id));
    std::fs::write(&icon, b"ICO").unwrap();
    let mut link = link.clone();
    link.icon = icon;
    config::save(&link, true).unwrap();
    stirlink::shortcut::create_or_replace_in(&link, &fixture.desktop()).unwrap();
    link
}

fn shortcut_exists(fixture: &Fixture, link: &Link) -> bool {
    stirlink::shortcut::shortcut_path(link, &fixture.desktop()).is_file()
}

#[test]
fn remove_missing_is_idempotent() {
    let _guard = env_lock();
    let fixture = Fixture::new("remove-missing");
    std::env::set_var("APPDATA", fixture.appdata());

    // Twice, to prove missing configs are a no-op both on first and repeat call.
    stirlink::commands::remove::run_with_desktop("does-not-exist", &fixture.desktop()).unwrap();
    stirlink::commands::remove::run_with_desktop("does-not-exist", &fixture.desktop()).unwrap();
}

#[test]
fn remove_deletes_config_icon_and_shortcut() {
    let _guard = env_lock();
    let fixture = Fixture::new("remove-existing");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = sample_link("remove-me", "Remove Me", "where.exe");
    let link = write_fixture_link(&fixture, &link);

    assert!(shortcut_exists(&fixture, &link));
    stirlink::commands::remove::run_with_desktop("remove-me", &fixture.desktop()).unwrap();

    assert!(config::load("remove-me").is_err());
    assert!(!shortcut_exists(&fixture, &link));
    assert!(!link.icon.exists());
}

#[test]
fn doctor_reports_missing_exe() {
    let _guard = env_lock();
    let fixture = Fixture::new("doctor-missing-exe");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = sample_link(
        "doctor-missing",
        "Doctor Missing",
        "definitely-not-a-real-exe-xyz",
    );
    let _link = write_fixture_link(&fixture, &link);

    let report: DoctorReport =
        stirlink::commands::doctor::run_with_desktop(&fixture.desktop()).unwrap();
    assert_eq!(report.total, 1);
    assert_eq!(
        report.missing_exe,
        vec!["doctor-missing".to_string()],
        "report: {report:?}"
    );
    assert!(report.missing_icon.is_empty());
    assert!(report.missing_shortcut.is_empty());
    assert!(report.stale_target.is_empty());
}

#[test]
fn doctor_reports_missing_icon_and_shortcut_and_stale_target() {
    let _guard = env_lock();
    let fixture = Fixture::new("doctor-assets");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = sample_link("doctor-assets", "Doctor Assets", "where.exe");
    let link = write_fixture_link(&fixture, &link);

    // Break the cached icon, the .lnk, then restore the .lnk with a stale target.
    std::fs::remove_file(&link.icon).unwrap();
    let lnk = stirlink::shortcut::shortcut_path(&link, &fixture.desktop());
    std::fs::remove_file(&lnk).unwrap();
    let report = stirlink::commands::doctor::run_with_desktop(&fixture.desktop()).unwrap();
    assert_eq!(report.missing_icon, vec![link.id.clone()]);
    assert_eq!(report.missing_shortcut, vec![link.id.clone()]);

    stirlink::shortcut::create_or_replace_in_with_target(
        &link,
        &fixture.desktop(),
        Path::new("C:\\ stale\\stirlink.exe"),
    )
    .unwrap();
    let report = stirlink::commands::doctor::run_with_desktop(&fixture.desktop()).unwrap();
    assert_eq!(report.stale_target, vec![link.id.clone()]);
}

#[test]
fn edit_updates_name_and_rewrites_shortcut() {
    let _guard = env_lock();
    let fixture = Fixture::new("edit-name");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = sample_link("edit-me", "Old Name", "where.exe");
    let link = write_fixture_link(&fixture, &link);

    let changes = EditParams::new().name("New Name: v2");
    stirlink::commands::edit::run_with_desktop("edit-me", changes, &fixture.desktop()).unwrap();

    let updated = config::load("edit-me").unwrap();
    assert_eq!(updated.name, "New Name: v2");
    assert_eq!(updated.exec, link.exec);
    assert_eq!(updated.args, link.args);
    assert_eq!(updated.app_id, link.app_id);
    assert_eq!(updated.created_at, link.created_at);

    // A rename renames the .lnk and removes the old file.
    let old = stirlink::shortcut::shortcut_path(&link, &fixture.desktop());
    let expected = stirlink::shortcut::shortcut_path(&updated, &fixture.desktop());
    assert_eq!(old.file_name().unwrap(), "Old Name (edit-me).lnk");
    assert_eq!(expected.file_name().unwrap(), "New Name_ v2 (edit-me).lnk");
    assert!(!old.exists(), "stale shortcut must be removed after rename");
    assert!(
        expected.is_file(),
        "missing rewritten shortcut: {}",
        expected.display()
    );
    assert!(
        stirlink::shortcut::read_target(&expected)
            .unwrap()
            .ends_with("stirlink.exe"),
        "rewritten shortcut must target the installed launcher"
    );
}

#[test]
fn edit_applies_only_provided_fields() {
    let _guard = env_lock();
    let fixture = Fixture::new("edit-fields");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = sample_link("edit-fields", "Fields", "where.exe");
    let _link = write_fixture_link(&fixture, &link);

    let changes = EditParams::new()
        .exec("cmd.exe")
        .args("new args")
        .cwd(fixture.root.clone());
    stirlink::commands::edit::run_with_desktop("edit-fields", changes, &fixture.desktop()).unwrap();
    let updated = config::load("edit-fields").unwrap();
    assert_eq!(updated.name, "Fields");
    assert_eq!(updated.exec, "cmd.exe");
    assert_eq!(updated.args, "new args");
    assert_eq!(updated.cwd, Some(fixture.root.clone()));
}

#[test]
fn edit_icon_updates_cached_file_and_shortcut_icon_location() {
    let _guard = env_lock();
    let fixture = Fixture::new("edit-icon");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = sample_link("edit-icon", "Icon Link", "where.exe");
    let _link = write_fixture_link(&fixture, &link);
    let source = fixture.root.join("replacement.ico");
    std::fs::write(&source, b"NEW-ICON-BYTES").unwrap();

    let changes = EditParams::new().icon(&source);
    stirlink::commands::edit::run_with_desktop("edit-icon", changes, &fixture.desktop()).unwrap();

    let updated = config::load("edit-icon").unwrap();
    assert_eq!(std::fs::read(&updated.icon).unwrap(), b"NEW-ICON-BYTES");
    let shortcut = stirlink::shortcut::shortcut_path(&updated, &fixture.desktop());
    assert_eq!(
        stirlink::shortcut::read_icon_location(&shortcut).unwrap(),
        updated.icon,
        ".lnk IconLocation must follow the edited icon"
    );
}

#[test]
fn edit_recomputes_via_conhost_when_exec_changes() {
    let _guard = env_lock();
    let fixture = Fixture::new("edit-conhost");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = sample_link("edit-conhost", "Exec Link", "notepad.exe");
    let _link = write_fixture_link(&fixture, &link);
    assert!(!config::load("edit-conhost").unwrap().via_conhost);

    stirlink::commands::edit::run_with_desktop(
        "edit-conhost",
        EditParams::new().exec("where.exe"),
        &fixture.desktop(),
    )
    .unwrap();
    assert!(
        config::load("edit-conhost").unwrap().via_conhost,
        "console executable must get a dedicated console"
    );

    stirlink::commands::edit::run_with_desktop(
        "edit-conhost",
        EditParams::new().exec("notepad.exe"),
        &fixture.desktop(),
    )
    .unwrap();
    assert!(
        !config::load("edit-conhost").unwrap().via_conhost,
        "GUI executable must not be launched through conhost"
    );
}

#[test]
fn edit_name_renames_existing_shortcut() {
    let _guard = env_lock();
    let fixture = Fixture::new("edit-rename");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = sample_link("edit-rename", "Old Name", "where.exe");
    let stored = write_fixture_link(&fixture, &link);
    let old = stirlink::shortcut::shortcut_path(&stored, &fixture.desktop());
    assert!(old.is_file());
    // A name-only edit must rename the existing file, not rewrite then
    // rename: Explorer treats a rewrite as delete+create and drops the
    // icon's position on the Desktop.
    let bytes_before = std::fs::read(&old).unwrap();

    stirlink::commands::edit::run_with_desktop(
        "edit-rename",
        EditParams::new().name("New Name"),
        &fixture.desktop(),
    )
    .unwrap();

    let updated = config::load("edit-rename").unwrap();
    let new = stirlink::shortcut::shortcut_path(&updated, &fixture.desktop());
    assert!(!old.exists(), "old .lnk must be gone after rename");
    assert!(new.is_file(), "renamed .lnk must exist");
    assert_eq!(
        std::fs::read(&new).unwrap(),
        bytes_before,
        "name-only edit must rename the existing .lnk without rewriting it"
    );
    assert!(stirlink::shortcut::read_target(&new)
        .unwrap()
        .to_string_lossy()
        .ends_with("stirlink.exe"));
    assert_eq!(
        stirlink::shortcut::read_icon_location(&new).unwrap(),
        updated.icon
    );
    assert_eq!(
        std::fs::read_dir(&fixture.desktop())
            .unwrap()
            .filter(|e| e
                .as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == "lnk"))
            .count(),
        1,
        "rename must not leave a duplicate .lnk"
    );
}

#[test]
fn edit_name_collision_suffix() {
    let _guard = env_lock();
    let fixture = Fixture::new("edit-collision");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = sample_link("edit-collision", "Old Name", "where.exe");
    let _old = write_fixture_link(&fixture, &link);
    let mut renamed = link.clone();
    renamed.name = "New Name".to_string();
    let desired = stirlink::shortcut::shortcut_path(&renamed, &fixture.desktop());
    std::fs::write(&desired, b"foreign bytes").unwrap();

    stirlink::commands::edit::run_with_desktop(
        "edit-collision",
        EditParams::new().name("New Name"),
        &fixture.desktop(),
    )
    .unwrap();

    assert_eq!(std::fs::read(&desired).unwrap(), b"foreign bytes");
    let suffix = desired.with_file_name(format!(
        "{} (2).lnk",
        desired.file_stem().unwrap().to_string_lossy()
    ));
    assert!(suffix.is_file(), "collision must produce a (2) suffix");
}

#[test]
fn edit_rejects_unresolvable_exec_without_mutating_config() {
    let _guard = env_lock();
    let fixture = Fixture::new("edit-bad-exec");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = sample_link("edit-bad", "Bad Exec", "where.exe");
    let _link = write_fixture_link(&fixture, &link);

    let changes = EditParams::new().exec("definitely-not-a-real-exe-xyz");
    assert!(
        stirlink::commands::edit::run_with_desktop("edit-bad", changes, &fixture.desktop())
            .is_err()
    );
    assert_eq!(config::load("edit-bad").unwrap().exec, "where.exe");
}

#[test]
fn list_is_callable_with_empty_store() {
    let _guard = env_lock();
    let fixture = Fixture::new("list-empty");
    std::env::set_var("APPDATA", fixture.appdata());
    let _ = fixture;
    // `list::run` prints a table; it must not fail on an empty/missing store.
    // Output is intentionally not captured: its format is a presentation detail.
    stirlink::commands::list::run().unwrap();
}

#[test]
fn shortcut_path_uses_name_with_id_suffix() {
    let _guard = env_lock();
    let fixture = Fixture::new("id-filenames");
    std::env::set_var("APPDATA", fixture.appdata());
    let one = sample_link("link-one", "Same Display Name", "where.exe");
    let two = sample_link("link-two", "Same Display Name", "where.exe");

    let p1 = stirlink::shortcut::shortcut_path(&one, &fixture.desktop());
    let p2 = stirlink::shortcut::shortcut_path(&two, &fixture.desktop());
    assert_eq!(p1.file_name().unwrap(), "Same Display Name (link-one).lnk");
    assert_eq!(p2.file_name().unwrap(), "Same Display Name (link-two).lnk");
    assert_ne!(p1, p2, "distinct ids must never share a shortcut file");

    // Sanitizer itself is unchanged and still collapses reserved characters.
    assert_eq!(
        stirlink::shortcut::shortcut_filename("Work: Project?"),
        "Work_ Project"
    );
}

#[test]
fn remove_one_link_keeps_sibling_with_same_display_name() {
    let _guard = env_lock();
    let fixture = Fixture::new("collision-remove");
    std::env::set_var("APPDATA", fixture.appdata());
    let one = write_fixture_link(
        &fixture,
        &sample_link("collision-one", "Shared Name", "where.exe"),
    );
    let two = write_fixture_link(
        &fixture,
        &sample_link("collision-two", "Shared Name", "where.exe"),
    );
    let p1 = stirlink::shortcut::shortcut_path(&one, &fixture.desktop());
    let p2 = stirlink::shortcut::shortcut_path(&two, &fixture.desktop());
    assert!(p1.is_file() && p2.is_file());

    stirlink::commands::remove::run_with_desktop("collision-one", &fixture.desktop()).unwrap();
    assert!(!p1.exists(), "removed link's shortcut must be deleted");
    assert!(p2.exists(), "sibling link's shortcut must survive");
    assert!(config::load("collision-two").is_ok());
}

#[test]
fn edit_rename_rewrites_shortcut_and_does_not_touch_sibling() {
    let _guard = env_lock();
    let fixture = Fixture::new("collision-edit");
    std::env::set_var("APPDATA", fixture.appdata());
    let one = write_fixture_link(
        &fixture,
        &sample_link("rename-one", "Original Name", "where.exe"),
    );
    let two = write_fixture_link(
        &fixture,
        &sample_link("rename-two", "Original Name", "where.exe"),
    );
    let p1 = stirlink::shortcut::shortcut_path(&one, &fixture.desktop());
    let p2 = stirlink::shortcut::shortcut_path(&two, &fixture.desktop());

    stirlink::commands::edit::run_with_desktop(
        "rename-one",
        EditParams::new().name("Renamed: Name"),
        &fixture.desktop(),
    )
    .unwrap();

    assert_eq!(config::load("rename-one").unwrap().name, "Renamed: Name");
    let renamed =
        stirlink::shortcut::shortcut_path(&config::load("rename-one").unwrap(), &fixture.desktop());
    assert!(!p1.exists(), "old filename must be removed on rename");
    assert!(renamed.is_file(), "renamed shortcut must exist");
    assert!(p2.is_file(), "sibling shortcut must not be deleted");
    assert_eq!(
        std::fs::read_dir(&fixture.desktop())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("lnk"))
            .count(),
        2,
        "rename must not create a second .lnk per link"
    );
}

#[test]
fn doctor_without_installed_exe_still_produces_report() {
    let _guard = env_lock();
    let fixture = Fixture::new("doctor-no-install");
    std::env::set_var("APPDATA", fixture.appdata());
    let link = write_fixture_link(
        &fixture,
        &sample_link("no-install", "No Install", "where.exe"),
    );
    assert!(stirlink::shortcut::shortcut_path(&link, &fixture.desktop()).is_file());

    let report = stirlink::commands::doctor::run_with_installed(&fixture.desktop(), None).unwrap();
    assert_eq!(report.total, 1);
    assert!(report.missing_exe.is_empty());
    assert!(report.missing_icon.is_empty());
    assert!(report.missing_shortcut.is_empty());
    assert!(
        report.stale_target.is_empty(),
        "target checks must be skipped, not failed, when install path is unavailable"
    );
}

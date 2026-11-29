use std::path::PathBuf;
use std::sync::OnceLock;

use stirlink::config::Link;

/// Unique APPDATA per test binary so parallel test runs cannot share state.
fn appdata() -> &'static PathBuf {
    static APPDATA: OnceLock<PathBuf> = OnceLock::new();
    APPDATA.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "stirlink-config-test-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("APPDATA", &dir);
        dir
    })
}

fn sample_link(id: &str) -> Link {
    appdata();
    Link {
        id: id.to_string(),
        name: "Work Project".to_string(),
        icon: PathBuf::from("work.ico"),
        exec: "code".to_string(),
        args: "C:\\Projects\\Work".to_string(),
        cwd: Some(PathBuf::from("C:\\Projects\\Work")),
        app_id: "Stirlink.VscodeWork".to_string(),
        via_conhost: false,
        window_match: None,
        created_at: "2026-11-29T00:00:00Z".to_string(),
    }
}

#[test]
fn save_load_roundtrip() {
    let link = sample_link("roundtrip");
    stirlink::config::save(&link, false).unwrap();
    let loaded = stirlink::config::load(&link.id).unwrap();
    assert_eq!(loaded.name, "Work Project");
    assert_eq!(loaded.id, link.id);
    assert_eq!(loaded.exec, "code");
    assert_eq!(loaded.window_match, None);
}

#[test]
fn rejects_duplicate_without_force() {
    let link = sample_link("duplicate");
    stirlink::config::save(&link, false).unwrap();
    assert!(matches!(
        stirlink::config::save(&link, false),
        Err(stirlink::config::ConfigError::Exists)
    ));
    stirlink::config::save(&link, true).unwrap();
}

#[test]
fn rejects_invalid_id_and_app_id() {
    assert!(matches!(stirlink::config::validate_id("Bad ID"), Err(_)));
    assert!(matches!(
        stirlink::config::validate_app_id("Has Space"),
        Err(_)
    ));
    assert!(matches!(
        stirlink::config::validate_app_id(&"a".repeat(129)),
        Err(_)
    ));
}

#[test]
fn validate_id_follows_lowercase_digit_hyphen_regex() {
    // ^[a-z0-9-]+$ — no length cap, uppercase/underscore forbidden.
    assert!(stirlink::config::validate_id("vscode-work1").is_ok());
    assert!(stirlink::config::validate_id("a".repeat(65).as_str()).is_ok());
    assert!(stirlink::config::validate_id("Uppercase").is_err());
    assert!(stirlink::config::validate_id("under_score").is_err());
    assert!(stirlink::config::validate_id("").is_err());
}

#[test]
fn load_missing_file_maps_to_not_found() {
    appdata();
    assert!(matches!(
        stirlink::config::load("does-not-exist"),
        Err(stirlink::config::ConfigError::NotFound)
    ));
}

#[test]
fn list_skips_malformed_json() {
    appdata();
    let good = sample_link("list-good");
    stirlink::config::save(&good, false).unwrap();
    let (links, _) = stirlink::config::dirs();
    std::fs::write(links.join("broken.json"), "{ not json").unwrap();
    let listed = stirlink::config::list().unwrap();
    assert!(listed.iter().any(|l| l.id == good.id));
    assert!(!listed.iter().any(|l| l.id == "broken"));
}

#[test]
fn window_match_defaults_to_none_when_absent_in_json() {
    appdata();
    let (links, _) = stirlink::config::dirs();
    std::fs::create_dir_all(&links).unwrap();
    std::fs::write(
        links.join("legacy.json"),
        r#"{"id":"legacy","name":"Legacy","icon":"x.ico","exec":"x","args":"","app_id":"Stirlink.Legacy","created_at":"2026-01-01T00:00:00Z"}"#,
    )
    .unwrap();
    let loaded = stirlink::config::load("legacy").unwrap();
    assert_eq!(loaded.window_match, None);
}

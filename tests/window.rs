//! Pure window-candidate matching tests. Win32 calls stay behind cfg(windows);
//! these fake-tree tests run on every host.

use stirlink::window::match_candidates;

fn entry(pid: u32, parent: u32, exe: &str, title: &str) -> (u32, u32, String, String) {
    (pid, parent, exe.to_string(), title.to_string())
}

#[test]
fn descendant_window_owner_is_matched_through_grandparent() {
    let entries = vec![
        entry(100, 1, "code.exe", "launcher"),
        entry(8999, 100, "code.exe", "helper"),
        entry(9000, 8999, "code.exe", "Visual Studio Code"),
        entry(7000, 1, "other.exe", "Unrelated window"),
    ];
    let found = match_candidates(&entries, 100, "code.exe", None);
    assert!(
        found.contains(&9000),
        "grandchild window owner must match: {found:?}"
    );
    assert!(!found.contains(&7000), "unrelated process must not match");
    assert!(
        !found.contains(&100),
        "spawned pid without a window is not a candidate"
    );
}

#[test]
fn hint_filters_candidates_by_title_substring() {
    let entries = vec![
        entry(100, 1, "code.exe", "code"),
        entry(200, 100, "code.exe", "Wired - Visual Studio Code"),
        entry(300, 100, "code.exe", "Other - Visual Studio Code"),
    ];
    let found = match_candidates(&entries, 100, "code.exe", Some("Wired"));
    assert_eq!(found, vec![200]);

    let none = match_candidates(&entries, 100, "code.exe", Some("Absent"));
    assert!(none.is_empty());
}

#[test]
fn reparented_process_matches_by_exe_path() {
    // Reparented child: no ancestry link back to the spawned pid, but the
    // image path still equals the resolved exe.
    let entries = vec![
        entry(100, 1, "code.exe", "launcher"),
        entry(5500, 1, "C:\\Apps\\Code\\Code.exe", "Code - Wired"),
        entry(6000, 1, "C:\\Apps\\Other\\Other.exe", "Other"),
    ];
    let found = match_candidates(&entries, 100, "C:\\Apps\\Code\\Code.exe", None);
    assert_eq!(found, vec![5500]);
}

#[test]
fn exe_matching_is_case_insensitive() {
    let entries = vec![
        entry(100, 1, "Code.EXE", "launcher"),
        entry(200, 100, "code.exe", "Window"),
    ];
    let found = match_candidates(&entries, 100, "code.exe", None);
    assert_eq!(found, vec![200]);
}

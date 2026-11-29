//! Pure prompt-builder tests for the mini TUI. No interactive input is used.

#[test]
fn prompt_plan_create_lists_fields_in_order() {
    assert_eq!(
        stirlink::tui::prompt_plan("create"),
        vec!["id", "name", "icon", "exec", "args"]
    );
}

#[test]
fn prompt_plan_remove_asks_only_for_id() {
    assert_eq!(stirlink::tui::prompt_plan("remove"), vec!["id"]);
}

#[test]
fn prompt_plan_list_needs_no_fields() {
    assert!(stirlink::tui::prompt_plan("list").is_empty());
}

#[test]
fn edit_change_accepting_padded_value_is_not_a_change() {
    // Stored values may carry whitespace from CLI `--name " x "`.
    assert_eq!(stirlink::tui::edit_change("  x  ", " x "), None);
    assert_eq!(stirlink::tui::edit_change(" x ", "x"), None);
}

#[test]
fn edit_change_returns_trimmed_new_value() {
    assert_eq!(
        stirlink::tui::edit_change(" new value ", "old"),
        Some("new value".to_string())
    );
    assert_eq!(
        stirlink::tui::edit_change("new", " old "),
        Some("new".to_string())
    );
}

#[test]
fn edit_change_empty_icon_answer_means_keep_current() {
    // Edit's icon default is empty ("keep current"), not the cached ICO path.
    assert_eq!(stirlink::tui::edit_change("", ""), None);
    assert_eq!(
        stirlink::tui::edit_change(r" C:\new.ico ", ""),
        Some(r"C:\new.ico".to_string())
    );
}

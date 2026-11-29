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

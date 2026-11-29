#[test]
fn parses_create_with_all_flags() {
    let cli = stirlink::cli::parse_from(vec![
        "stirlink",
        "create",
        "vscode-work",
        "--name",
        "Work Project",
        "--icon",
        "work.ico",
        "--exec",
        "code",
        "--args",
        "C:\\Projects\\Work",
        "--cwd",
        "C:\\Projects\\Work",
    ]);
    match cli.command {
        stirlink::cli::Command::Create { id, name, exec, .. } => {
            assert_eq!(id, "vscode-work");
            assert_eq!(name, "Work Project");
            assert_eq!(exec, "code");
        }
        _ => panic!("expected Create"),
    }
}

#[test]
fn parses_create_via_conhost_flag() {
    let cli = stirlink::cli::parse_from(vec![
        "stirlink",
        "create",
        "fresh-personal",
        "--exec",
        "fresh",
        "--args",
        "--restore",
        "--via-conhost",
    ]);
    match cli.command {
        stirlink::cli::Command::Create { via_conhost, .. } => assert!(via_conhost),
        _ => panic!("expected Create"),
    }
}

#[test]
fn parses_bare_invocation_as_none() {
    assert!(matches!(
        stirlink::cli::parse_from(vec!["stirlink"]).command,
        stirlink::cli::Command::Interactive
    ));
}

#[test]
fn parses_hidden_launch_flag_from_shortcut() {
    let cli = stirlink::cli::parse_from(vec!["stirlink", "--launch", "vscode-work"]);
    match cli.command {
        stirlink::cli::Command::Launch { id } => assert_eq!(id, "vscode-work"),
        _ => panic!("expected Launch"),
    }
}

#[test]
fn parses_install_self_flag() {
    let cli = stirlink::cli::parse_from(vec!["stirlink", "install", "--self"]);
    match cli.command {
        stirlink::cli::Command::Install { from, self_flag } => {
            assert!(self_flag);
            assert!(from.is_none());
        }
        _ => panic!("expected Install"),
    }
}

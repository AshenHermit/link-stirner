use std::path::Path;

use stirlink::cli::{parse_args, Command};

fn main() {
    let cli = parse_args();
    match cli.command {
        Command::Create { id, name, icon, exec, args, cwd, force } => todo_command(
            "create",
            &format!(
                "id={id} name={name} icon={} exec={exec} args={args} cwd={} force={force}",
                opt_path(icon.as_deref()),
                opt_path(cwd.as_deref()),
            ),
        ),
        Command::Remove { id } => todo_command("remove", &format!("id={id}")),
        Command::Edit { id, name, icon, exec, args, cwd } => todo_command(
            "edit",
            &format!(
                "id={id} name={} icon={} exec={} args={} cwd={}",
                opt_str(name.as_deref()),
                opt_path(icon.as_deref()),
                opt_str(exec.as_deref()),
                opt_str(args.as_deref()),
                opt_path(cwd.as_deref()),
            ),
        ),
        Command::List => todo_command("list", ""),
        Command::Run { id } => todo_command("run", &format!("id={id}")),
        Command::Sync => todo_command("sync", ""),
        Command::Doctor => todo_command("doctor", ""),
        Command::Install { from, self_flag } => todo_command(
            "install",
            &format!("from={} self={self_flag}", opt_path(from.as_deref())),
        ),
        Command::Launch { id } => todo_command("launch", &format!("id={id}")),
        Command::Interactive => todo_command("interactive", ""),
    }
}

fn todo_command(name: &str, details: &str) {
    if details.is_empty() {
        println!("TODO: {name} not implemented yet");
    } else {
        println!("TODO: {name} not implemented yet: {details}");
    }
}

fn opt_str(value: Option<&str>) -> String {
    value.unwrap_or("<none>").to_string()
}

fn opt_path(value: Option<&Path>) -> String {
    value.map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "<none>".to_string())
}

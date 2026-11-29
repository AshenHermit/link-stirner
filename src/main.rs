use std::process::ExitCode;

use stirlink::cli::{parse_args, Command};
use stirlink::commands::create::CreateParams;
use stirlink::commands::sync;
use stirlink::commands::CmdError;
use stirlink::shortcut;

fn main() -> ExitCode {
    let cli = parse_args();
    // Hidden `--launch` mode is only ever started from a shortcut. Detach
    // from the console Explorer allocated for the CUI launcher so no blank
    // window flashes and no child process inherits visible std handles.
    #[cfg(windows)]
    if matches!(cli.command, Command::Launch { .. }) {
        unsafe {
            let _ = windows::Win32::System::Console::FreeConsole();
        }
    }
    let result = match cli.command {
        command @ Command::Create { .. } => {
            stirlink::commands::create::run(CreateParams::from(command))
        }
        Command::Sync => sync::run().map(|count| {
            println!("rewrote {count} shortcut(s)");
        }),
        Command::Remove { id } => stirlink::commands::remove::run(&id),
        Command::Edit {
            id,
            name,
            icon,
            exec,
            args,
            cwd,
        } => stirlink::commands::edit::run(
            &id,
            stirlink::commands::edit::EditParams {
                name,
                icon,
                exec,
                args,
                cwd,
            },
        ),
        Command::List => stirlink::commands::list::run(),
        Command::Doctor => stirlink::commands::doctor::run().map(|_| ()),
        Command::Run { id } | Command::Launch { id } => stirlink::commands::launch::run(&id),
        Command::Install { from, self_flag } => {
            let source = match (from, self_flag) {
                (Some(path), false) => path,
                (None, true) => match std::env::current_exe() {
                    Ok(path) => path,
                    Err(err) => {
                        eprintln!("cannot determine running executable: {err}");
                        return ExitCode::from(1);
                    }
                },
                _ => {
                    eprintln!("install requires --from <path> or --self");
                    return ExitCode::from(1);
                }
            };
            shortcut::install_exe(&source)
                .map(|dst| {
                    println!("installed to {}", dst.display());
                })
                .map_err(CmdError::from)
        }
        Command::Interactive => stirlink::tui::run(),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        // System/COM failures map to 2; input/config failures map to 1.
        Err(CmdError::Shortcut(err)) => {
            eprintln!("error: {err}");
            ExitCode::from(2)
        }
        Err(CmdError::Window(err)) => {
            eprintln!("error: {err}");
            ExitCode::from(2)
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(1)
        }
    }
}

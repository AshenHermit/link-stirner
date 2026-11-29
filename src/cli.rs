use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Top-level parsed CLI state.
#[derive(Debug, Parser)]
#[command(name = "stirlink", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// All supported commands. Bare invocation maps to `Interactive`.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create a new launcher link.
    Create {
        id: String,
        #[arg(long, default_value = "")]
        name: String,
        #[arg(long)]
        icon: Option<PathBuf>,
        #[arg(long, default_value = "")]
        exec: String,
        #[arg(long, default_value = "", allow_hyphen_values = true)]
        args: String,
        #[arg(long)]
        cwd: Option<PathBuf>,
        #[arg(long)]
        force: bool,
        /// Launch the app in its own conhost.exe window (console apps).
        #[arg(long)]
        via_conhost: bool,
    },
    /// Remove an existing link.
    Remove { id: String },
    /// Edit an existing link.
    Edit {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        icon: Option<PathBuf>,
        #[arg(long)]
        exec: Option<String>,
        #[arg(long)]
        args: Option<String>,
        #[arg(long)]
        cwd: Option<PathBuf>,
    },
    /// List all links.
    List,
    /// Run a link's executable.
    Run { id: String },
    /// Rewrite all desktop shortcuts from configs.
    Sync,
    /// Report configuration and shortcut health.
    Doctor,
    /// Install the launcher binary.
    Install {
        #[arg(long)]
        from: Option<PathBuf>,
        #[arg(long = "self", conflicts_with = "from")]
        self_flag: bool,
    },
    /// Internal mode used by desktop shortcuts.
    Launch { id: String },
    /// Interactive mini-TUI (bare invocation).
    #[command(hide = true)]
    Interactive,
}

/// Shared field parsers and helpers.
#[derive(Debug, Parser)]
pub struct Args {
    #[arg(long)]
    pub id: Option<String>,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long)]
    pub icon: Option<PathBuf>,
    #[arg(long)]
    pub exec: Option<String>,
    #[arg(long)]
    pub args: Option<String>,
    #[arg(long)]
    pub cwd: Option<PathBuf>,
}

impl Args {
    /// Derive the Windows AppUserModel ID from a link id.
    pub fn app_id(&self, id: &str) -> String {
        let mut out = String::from("Stirlink.");
        let mut upper = true;
        for c in id.chars() {
            if c.is_ascii_alphanumeric() {
                if upper {
                    out.extend(c.to_uppercase());
                } else {
                    out.push(c);
                }
                upper = false;
            } else {
                upper = true;
            }
        }
        out
    }
}

/// Parse process arguments (including argv[0]).
///
/// Bare invocation is treated as the hidden `Interactive` subcommand.
pub fn parse_from<I, T>(argv: I) -> Cli
where
    I: IntoIterator<Item = T>,
    T: Into<String>,
{
    let mut args: Vec<String> = argv.into_iter().map(Into::into).collect();
    // Desktop .lnk files pass `--launch <id>`; normalize to the `launch <id>`
    // subcommand so the hidden mode works from a shortcut as well as the CLI.
    if let Some(pos) = args.iter().position(|a| a == "--launch") {
        if let Some(id) = args.get(pos + 1) {
            let id = id.clone();
            args.truncate(1);
            args.push("launch".to_string());
            args.push(id);
        }
    }
    if args.len() <= 1 {
        args.push("interactive".to_string());
    }
    Cli::parse_from(args)
}

/// Parse the current process arguments.
pub fn parse_args() -> Cli {
    parse_from(std::env::args())
}

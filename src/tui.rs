//! Guided mini-TUI for bare `stirlink` invocation.
//!
//! The menu and field prompts only collect input. Every action dispatches to
//! the same command functions the CLI uses, so there is no second execution
//! path to keep in sync. Dialoguer IO failures (EOF, no terminal, Ctrl+C on
//! platforms where it surfaces as an IO error) end the session cleanly.

use std::path::PathBuf;

use dialoguer::{Input, Select};

use crate::commands::{create, doctor, edit, launch, list, remove, sync, CmdError};
use crate::config::{self, Link};

/// Actions shown by the main menu, in display order. The last entry exits.
const ACTIONS: [&str; 8] = [
    "create", "remove", "edit", "list", "run", "sync", "doctor", "exit",
];

/// Ordered field names required by a command. Pure and side-effect free so it
/// can be unit tested without a terminal.
pub fn prompt_plan(command: &str) -> Vec<&'static str> {
    match command {
        "create" => vec!["id", "name", "icon", "exec", "args"],
        "remove" => vec!["id"],
        _ => Vec::new(),
    }
}

/// Run the interactive menu until the user picks `exit` or input ends.
pub fn run() -> Result<(), CmdError> {
    loop {
        let choice = match Select::new()
            .with_prompt("What would you like to do?")
            .items(&ACTIONS)
            .default(0)
            .interact()
        {
            Ok(index) => index,
            // EOF / not-a-terminal / interrupted input: leave quietly.
            Err(_) => return Ok(()),
        };

        if choice == ACTIONS.len() - 1 {
            return Ok(());
        }

        let action = ACTIONS[choice];
        match execute(action) {
            Ok(()) => {}
            Err(RunError::Input) => return Ok(()),
            Err(RunError::Command(err)) => return Err(err),
        }
    }
}

/// Internal: why a single menu iteration stopped.
enum RunError {
    /// User aborted prompting (EOF / Ctrl+C / no terminal).
    Input,
    /// A command function failed; propagate to main for exit-code mapping.
    Command(CmdError),
}

impl From<CmdError> for RunError {
    fn from(err: CmdError) -> Self {
        Self::Command(err)
    }
}

fn execute(action: &str) -> Result<(), RunError> {
    match action {
        "create" => {
            let values = collect_fields(prompt_plan(action), None)?;
            let params = create::CreateParams::new(&values["id"])
                .name(&values["name"])
                .icon(&values["icon"])
                .exec(&values["exec"])
                .args(&values["args"]);
            create::run(params)?;
        }
        "remove" => {
            let values = collect_fields(prompt_plan(action), None)?;
            remove::run(&values["id"])?;
        }
        "edit" => edit_link()?,
        "list" => list::run()?,
        // Menu keeps the brief's "run" label but goes straight to the real
        // launch path: CLI `run <id>` is still a TODO stub, so this is the
        // working equivalent rather than a second execution path.
        "run" => {
            let id = ask("id", None)?;
            launch::run(&id)?;
        }
        "sync" => {
            let count = sync::run()?;
            println!("rewrote {count} shortcut(s)");
        }
        "doctor" => {
            doctor::run()?;
        }
        _ => unreachable!("unknown menu action: {action}"),
    }
    Ok(())
}

/// Prompt for a single field. `required` values are re-asked on empty input.
/// `None` from dialoguer means the input stream ended: abort the session.
fn ask(field: &str, default: Option<&str>) -> Result<String, RunError> {
    loop {
        let mut input = Input::<String>::new().with_prompt(field).allow_empty(true);
        if let Some(value) = default {
            input = input.default(value.to_string());
        }
        let value = match input.interact_text() {
            Ok(value) => value,
            Err(_) => return Err(RunError::Input),
        };
        let value = value.trim().to_string();
        if value.is_empty() && default.is_none() {
            eprintln!("{field} is required; please try again.");
            continue;
        }
        return Ok(value);
    }
}

/// Collect fields into a map keyed by field name. When `link` is present,
/// existing values become defaults and empty answers keep them unchanged.
fn collect_fields(
    fields: Vec<&'static str>,
    link: Option<&Link>,
) -> Result<std::collections::HashMap<&'static str, String>, RunError> {
    let mut values = std::collections::HashMap::new();
    for field in fields {
        let default = link.map(|link| field_default(link, field));
        let answer = ask(field, default.as_deref())?;
        values.insert(field, answer);
    }
    Ok(values)
}

/// Default prompt text for a field from an existing link.
fn field_default(link: &Link, field: &str) -> String {
    match field {
        "id" => link.id.clone(),
        "name" => link.name.clone(),
        "icon" => link.icon.to_string_lossy().into_owned(),
        "exec" => link.exec.clone(),
        "args" => link.args.clone(),
        _ => String::new(),
    }
}

/// Default shown by an edit prompt. `icon` deliberately has no default:
/// `link.icon` is the cached ICO under `%APPDATA%\stirlink\icons`, but
/// `edit::run` treats the `icon` input as a *source* image and calls
/// `icon::prepare` on it. Showing the cached path would invite re-preparing a
/// generated ICO; an empty answer means "keep the current icon".
fn edit_default(link: &Link, field: &str) -> String {
    if field == "icon" {
        return String::new();
    }
    field_default(link, field)
}

/// Pure change detection for an edit answer. Both sides are trimmed: stored
/// values with stray whitespace must not look "changed" when accepted, and an
/// answer padded with whitespace must not be silently treated as unchanged.
/// Returns the trimmed new value, or `None` when the field should be left
/// alone. An empty icon answer naturally yields `None` because its default is
/// the empty string.
pub fn edit_change(answer: &str, current: &str) -> Option<String> {
    let answer = answer.trim();
    if answer == current.trim() {
        None
    } else {
        Some(answer.to_string())
    }
}

/// Edit prompts with current values as defaults and submits only fields the
/// user actually changed.
fn edit_link() -> Result<(), RunError> {
    let id = ask("id", None)?;
    let link = match config::load(&id) {
        Ok(link) => link,
        Err(err) => return Err(CmdError::from(err).into()),
    };

    let mut changes = edit::EditParams::new();
    // Read each field separately so unchanged values stay `None`.
    for field in ["name", "icon", "exec", "args"] {
        let current = edit_default(&link, field);
        let answer = ask(field, Some(&current))?;
        let changed = match edit_change(&answer, &current) {
            Some(value) => value,
            None => continue,
        };
        match field {
            "name" => changes = changes.name(changed),
            "icon" => changes = changes.icon(PathBuf::from(changed)),
            "exec" => changes = changes.exec(changed),
            "args" => changes = changes.args(changed),
            _ => unreachable!(),
        }
    }

    if changes.is_empty() {
        println!("no changes");
        return Ok(());
    }
    edit::run(&id, changes)?;
    Ok(())
}

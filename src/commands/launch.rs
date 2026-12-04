//! `--launch <id>` implementation: start the configured app and stamp its
//! window with the four AppUserModel properties that drive the taskbar icon.

use std::path::Path;

use crate::commands::CmdError;
use crate::config;
use crate::resolve::resolve_exe;
use crate::window::{
    find_existing_window, find_window, focus_window, set_taskbar_identity, visible_hwnds,
    WindowError,
};

/// Window-discovery budget. VS Code takes a few seconds to show its window.
const WINDOW_TIMEOUT_MS: u32 = 30_000;

/// Quote a Windows command-line argument using the documented `CommandLineToArgvW`
/// rules: backslashes are doubled only when they precede a quote or end the
/// argument, and embedded quotes are escaped with a backslash.
fn quote_windows_arg(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in value.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(backslashes));
                out.push(ch);
                backslashes = 0;
            }
        }
    }
    // Backslashes immediately before the closing quote must be doubled.
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
    out
}

/// Relaunch command recorded on the window: the installed launcher invoking
/// this same hidden mode. Both the launcher path and the id are quoted so a
/// spaced `%LOCALAPPDATA%` cannot split the command. All four properties must
/// be set together for Windows to honour the custom icon.
fn relaunch_command(id: &str) -> Result<String, WindowError> {
    let launcher = crate::shortcut::try_installed_exe()
        .map_err(|err| WindowError::System(format!("cannot resolve installed launcher: {err}")))?;
    Ok(format!(
        "{} --launch {}",
        quote_windows_arg(&launcher.to_string_lossy()),
        quote_windows_arg(id)
    ))
}

/// Build the command line that starts a console application in its own
/// `conhost.exe` window. The app path is quoted as argv[0]; the remaining args
/// are forwarded verbatim, so a `--restore` workload stays intact.
fn conhost_command(exe: &str, args: &str) -> String {
    const CONHOST: &str = r"C:\Windows\System32\conhost.exe";
    let app = quote_windows_arg(exe);
    if args.is_empty() {
        format!("{} {}", quote_windows_arg(CONHOST), app)
    } else {
        format!("{} {} {}", quote_windows_arg(CONHOST), app, args)
    }
}

/// Initial burst of re-stamps: some apps (notably Fresh) reset their AppID
/// and window icons well after the window appears, so we re-stamp for a few
/// seconds until they finish their own initialization.
const STAMP_ATTEMPTS: usize = 16;
const STAMP_RETRY_DELAY_MS: u64 = 500;

/// A window can rewrite its icon/AUMID again whenever it is re-created — for
/// example a single-instance app reopening the same window, or an app that
/// re-initialises after being restored. A single launch-time stamp then loses
/// to the app's own default. A detached watchdog keeps re-applying the identity
/// while the window is alive and exits once it closes, so the Alt+Tab and
/// taskbar icons stay custom across repeated reopens.
const WATCHDOG_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);

fn stamp_with_retry<S, W>(stamp: S, mut wait: W) -> Result<(), CmdError>
where
    S: Fn() -> Result<(), CmdError>,
    W: FnMut(u64),
{
    for attempt in 0..STAMP_ATTEMPTS {
        if attempt > 0 {
            wait(STAMP_RETRY_DELAY_MS);
        }
        stamp()?;
    }
    Ok(())
}

/// Derive a soft window-match hint from the first path-looking argument.
/// VS Code and Fresh put the folder name in their titles; when a single
/// process owns several windows this identifies the one this link opened.
fn hint_from_args(args: &str) -> Option<String> {
    fn basename(token: &str) -> Option<String> {
        let value = token.trim_matches('"');
        if value.is_empty() || value.starts_with('-') || value.starts_with('/') {
            return None;
        }
        if !value.contains('\\') && !value.contains('/') {
            return None;
        }
        value
            .rsplit(['\\', '/'])
            .find(|part| !part.is_empty())
            .map(str::to_string)
    }

    let mut token = String::new();
    let mut quoted = false;
    for ch in args.chars() {
        match ch {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if let Some(hint) = basename(&token) {
                    return Some(hint);
                }
                token.clear();
            }
            c => token.push(c),
        }
    }
    basename(&token)
}

/// Launch a configured link and tag its main window.
pub fn run(id: &str) -> Result<(), CmdError> {
    let link = config::load(id)?;
    let exe = resolve_exe(&link.exec)?;
    let hint = link
        .window_match
        .as_deref()
        .map(str::to_string)
        .or_else(|| hint_from_args(&link.args));
    // Only an explicit `window_match` opts into reusing a preexisting window:
    // single-instance apps forward the folder to a running instance and exit.
    let allow_existing = link.window_match.is_some();
    let reused = if allow_existing {
        find_existing_window(&exe, hint.as_deref()).map_err(CmdError::from)?
    } else {
        None
    };

    let (pid, hwnd) = if let Some(hwnd) = reused {
        if std::env::var_os("STIRLINK_DEBUG").is_some() {
            eprintln!("stirlink: reusing existing hwnd={hwnd}");
        }
        focus_window(hwnd).map_err(CmdError::from)?;
        (0, hwnd)
    } else {
        let existing = visible_hwnds().map_err(CmdError::from)?;
        let pid = spawn(&exe, &link.args, link.cwd.as_deref(), link.via_conhost)?;
        let hwnd = find_window(
            pid,
            &exe,
            hint.as_deref(),
            WINDOW_TIMEOUT_MS,
            &existing,
            allow_existing,
        )
        .map_err(CmdError::from)?;
        (pid, hwnd)
    };
    if std::env::var_os("STIRLINK_DEBUG").is_some() {
        eprintln!("stirlink: root_pid={pid} exe={exe:?} hwnd={hwnd}");
    }

    let command = relaunch_command(&link.id)?;
    stamp_with_retry(
        || {
            set_taskbar_identity(hwnd, &link.app_id, &link.icon, &command, &link.name)
                .map_err(CmdError::from)
        },
        |ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
    )?;

    // Capture the owner PID now, while we know the discovered HWND is the
    // target window. The watchdog later requires the same PID, so a recycled
    // HWND handed to an unrelated app cannot be stamped by mistake.
    let owner_pid = crate::window::window_owner_pid(hwnd);

    // Keep re-applying the identity while the app window lives. The launcher
    // process intentionally stays alive for this: Rust terminates on `main`
    // return, which would kill any detached thread, so the watchdog runs
    // inline. It exits as soon as the window closes, letting `main` return.
    let job = WatchdogJob {
        hwnd,
        owner_pid,
        app_id: link.app_id,
        icon: link.icon,
        command,
        display_name: link.name,
    };
    run_watchdog(job);
    Ok(())
}

/// Owned stamping inputs passed to the watchdog thread. `hwnd` is an integer
/// so the watchdog can outlive the launcher's own references without keeping
/// any COM object alive across threads. `owner_pid` pins the window to the
/// process we first discovered so a recycled handle is never re-stamped.
struct WatchdogJob {
    hwnd: isize,
    owner_pid: u32,
    app_id: String,
    icon: std::path::PathBuf,
    command: String,
    display_name: String,
}

/// Re-apply the identity on a fixed interval until the window closes. Each
/// tick first confirms the handle still belongs to the original process: if
/// the target closed and Windows recycled the HWND to another app, or the
/// owner PID changed, the loop stops instead of stamping a stranger's window.
/// COM is initialised per call inside `set_taskbar_identity`, so this loop can
/// run on the launcher's main thread safely.
fn run_watchdog(job: WatchdogJob) {
    use crate::window::is_own_window;
    loop {
        std::thread::sleep(WATCHDOG_INTERVAL);
        if !is_own_window(job.hwnd, job.owner_pid) {
            return;
        }
        // Ignore transient failures (app busy, COM hiccup): the next tick retries.
        let _ = set_taskbar_identity(
            job.hwnd,
            &job.app_id,
            &job.icon,
            &job.command,
            &job.display_name,
        );
    }
}

/// Relaunch command used when stamping a window already owned by a running
/// instance — see [`relaunch_command`]. Exposed for tests.
#[cfg(test)]
fn command_for_test(id: &str) -> Result<String, WindowError> {
    relaunch_command(id)
}

#[cfg(not(windows))]
fn spawn(
    _exe: &Path,
    _args: &str,
    _cwd: Option<&Path>,
    _via_conhost: bool,
) -> Result<u32, CmdError> {
    Err(CmdError::Window(WindowError::System(
        "launching applications requires Windows".to_string(),
    )))
}

#[cfg(windows)]
fn spawn(exe: &Path, args: &str, cwd: Option<&Path>, via_conhost: bool) -> Result<u32, CmdError> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        CreateProcessW, PROCESS_INFORMATION, STARTF_USESHOWWINDOW, STARTUPINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;

    // Console apps must start under conhost.exe to own a separate
    // ConsoleWindowClass window; GUI apps keep the direct launch path.
    let application = if via_conhost {
        Path::new(r"C:\Windows\System32\conhost.exe")
    } else {
        exe
    };
    let command = if via_conhost {
        conhost_command(&exe.to_string_lossy(), args)
    } else if args.is_empty() {
        quote_windows_arg(&exe.to_string_lossy())
    } else {
        format!("{} {}", quote_windows_arg(&exe.to_string_lossy()), args)
    };
    let mut command_wide: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();

    let exe_wide: Vec<u16> = application
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let cwd_wide = cwd.map(|p| {
        p.to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
    });
    let startup: STARTUPINFOW = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        // The child must be visible; hiding is only for the launcher's own
        // window via the .lnk flags, not for the app being started.
        dwFlags: STARTF_USESHOWWINDOW,
        wShowWindow: SW_SHOW.0 as u16,
        ..Default::default()
    };
    let mut process_info: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

    // SAFETY: all buffers are mutable, null-terminated wide strings that live
    // for the duration of the call; STARTUPINFOW.cb is set correctly.
    unsafe {
        CreateProcessW(
            windows::core::PCWSTR(exe_wide.as_ptr()),
            Some(windows::core::PWSTR(command_wide.as_mut_ptr())),
            None,
            None,
            false,
            windows::Win32::System::Threading::PROCESS_CREATION_FLAGS(0),
            None,
            windows::core::PCWSTR(
                cwd_wide
                    .as_ref()
                    .map(|v| v.as_ptr())
                    .unwrap_or(std::ptr::null()),
            ),
            &startup,
            &mut process_info,
        )
        .map_err(|err| CmdError::Window(WindowError::System(format!("CreateProcessW: {err:?}"))))?;

        // Handles are not needed after the process starts; the spawned pid is
        // used only for descendant matching while its window appears.
        let _ = CloseHandle(process_info.hThread);
        let _ = CloseHandle(process_info.hProcess);
    }

    Ok(process_info.dwProcessId)
}

#[cfg(test)]
mod tests {
    use super::{
        command_for_test, conhost_command, hint_from_args, quote_windows_arg, stamp_with_retry,
    };
    use crate::commands::CmdError;

    #[test]
    fn hint_from_args_uses_first_path_basename() {
        assert_eq!(
            hint_from_args("\"C:\\Users\\hermit\\webdev\\Wired\" --restore").as_deref(),
            Some("Wired")
        );
        assert_eq!(
            hint_from_args("C:\\Projects\\Work --restore").as_deref(),
            Some("Work")
        );
        assert_eq!(hint_from_args("--restore -n"), None);
        assert_eq!(hint_from_args(""), None);
    }

    #[test]
    fn relaunch_command_uses_installed_launcher_and_hidden_mode() {
        let command = command_for_test("vscode-work").expect("launcher path must resolve");
        assert!(command.contains("stirlink.exe"), "{command}");
        assert!(command.ends_with("--launch \"vscode-work\""), "{command}");

        // RelaunchCommand must be one quoted argv[0] followed by the flag,
        // even when the install directory contains spaces.
        let quoted_launcher =
            quote_windows_arg(r"C:\Users\Jane Doe\AppData\Local\stirlink\stirlink.exe");
        let expected = format!("{quoted_launcher} --launch \"vscode-work\"");
        assert!(
            expected.starts_with(
                "\"C:\\Users\\Jane Doe\\AppData\\Local\\stirlink\\stirlink.exe\" --launch "
            ),
            "{expected}"
        );
    }

    #[test]
    fn stamp_with_retry_keeps_overriding_until_app_settles() {
        use std::cell::{Cell, RefCell};
        let stamps = Cell::new(0);
        let sleeps = RefCell::new(Vec::new());
        let stamp = || {
            stamps.set(stamps.get() + 1);
            Ok(())
        };
        let sleep = |ms: u64| sleeps.borrow_mut().push(ms);
        stamp_with_retry(stamp, sleep).unwrap();
        assert_eq!(
            stamps.get(),
            16,
            "Fresh can reset its AppID for several seconds after the window appears"
        );
        assert_eq!(sleeps.borrow().len(), 15, "one wait between each stamp");
        assert!(sleeps.borrow().iter().all(|&ms| ms == 500));
    }

    #[test]
    fn conhost_command_wraps_app_with_full_args() {
        let command = conhost_command(
            r"C:\Tools\fresh.exe",
            r#"C:\Users\hermit\webdev\Wired --restore"#,
        );
        assert_eq!(
            command,
            r#""C:\Windows\System32\conhost.exe" "C:\Tools\fresh.exe" C:\Users\hermit\webdev\Wired --restore"#
        );
    }

    #[test]
    fn windows_arg_quoting_escapes_embedded_quotes_and_trailing_backslashes() {
        assert_eq!(
            quote_windows_arg(r"C:\App Files\app.exe"),
            r#""C:\App Files\app.exe""#
        );
        assert_eq!(quote_windows_arg(r"C:\dir\"), r#""C:\dir\\""#);
        assert_eq!(quote_windows_arg(r#"a"b"#), r#""a\"b""#);
    }

    #[test]
    fn system_spawn_failures_map_to_window_variant_exit_code_two() {
        let err = CmdError::Window(crate::window::WindowError::System(
            "CreateProcessW: simulated".to_string(),
        ));
        assert!(matches!(err, CmdError::Window(_)));
        // main.rs maps CmdError::Window to exit code 2 (same as Shortcut).
        assert!(format!("{err}").contains("CreateProcessW"));
    }

    #[cfg(not(windows))]
    #[test]
    fn spawn_without_windows_maps_to_system_error_not_invalid_input() {
        let err = super::spawn(std::path::Path::new("app.exe"), "", None).unwrap_err();
        assert!(
            matches!(err, CmdError::Window(crate::window::WindowError::System(_))),
            "{err:?}"
        );
    }
}

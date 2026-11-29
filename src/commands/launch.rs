//! `--launch <id>` implementation: start the configured app and stamp its
//! window with the four AppUserModel properties that drive the taskbar icon.

use std::path::Path;

use crate::commands::CmdError;
use crate::config;
use crate::resolve::resolve_exe;
use crate::window::{find_window, set_taskbar_identity};

/// Window-discovery budget. VS Code takes a few seconds to show its window.
const WINDOW_TIMEOUT_MS: u32 = 30_000;

/// Relaunch command recorded on the window: the installed launcher invoking
/// this same hidden mode. All four properties must be set together for Windows
/// to honour the custom icon.
fn relaunch_command(id: &str) -> String {
    let launcher = crate::shortcut::try_installed_exe()
        .unwrap_or_else(|_| crate::shortcut::installed_exe());
    format!("{} --launch {id}", launcher.to_string_lossy())
}

/// Launch a configured link and tag its main window.
pub fn run(id: &str) -> Result<(), CmdError> {
    let link = config::load(id)?;
    let exe = resolve_exe(&link.exec)?;
    let pid = spawn(&exe, &link.args, link.cwd.as_deref())?;

    let hwnd = find_window(
        pid,
        &exe,
        link.window_match.as_deref(),
        WINDOW_TIMEOUT_MS,
    )
    .map_err(CmdError::from)?;

    set_taskbar_identity(
        hwnd,
        &link.app_id,
        &link.icon,
        &relaunch_command(&link.id),
        &link.name,
    )
    .map_err(CmdError::from)?;
    Ok(())
}

/// Relaunch command used when stamping a window already owned by a running
/// instance — see [`relaunch_command`]. Exposed for tests.
#[cfg(test)]
fn command_for_test(id: &str) -> String {
    relaunch_command(id)
}

#[cfg(not(windows))]
fn spawn(_exe: &Path, _args: &str, _cwd: Option<&Path>) -> Result<u32, CmdError> {
    Err(CmdError::Invalid(
        "launching applications requires Windows".to_string(),
    ))
}

#[cfg(windows)]
fn spawn(exe: &Path, args: &str, cwd: Option<&Path>) -> Result<u32, CmdError> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW, STARTF_USESHOWWINDOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;

    let mut command = OsString::from(exe.as_os_str());
    if !args.is_empty() {
        command.push(" ");
        command.push(args);
    }
    let mut command_wide: Vec<u16> = command
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let exe_wide: Vec<u16> = exe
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
        .map_err(|err| CmdError::Invalid(format!("CreateProcessW: {err:?}")))?;

        // Handles are not needed after the process starts; the spawned pid is
        // used only for descendant matching while its window appears.
        let _ = CloseHandle(process_info.hThread);
        let _ = CloseHandle(process_info.hProcess);
    }

    Ok(process_info.dwProcessId)
}

#[cfg(test)]
mod tests {
    use super::command_for_test;

    #[test]
    fn relaunch_command_uses_installed_launcher_and_hidden_mode() {
        let command = command_for_test("vscode-work");
        assert!(command.contains("stirlink.exe"), "{command}");
        assert!(command.ends_with("--launch vscode-work"), "{command}");
    }
}

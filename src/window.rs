//! Locate a spawned app's main window and stamp its taskbar identity.
//!
//! The pure tree-matching helper [`match_candidates`] runs on every host;
//! Win32 calls (Toolhelp, EnumWindows, COM property store) are isolated in
//! `#[cfg(windows)]` blocks with non-Windows stubs so the rest of the crate
//! stays portable.

use std::fmt;
#[cfg(not(windows))]
use std::path::Path;

/// Errors from window discovery and taskbar-identity stamping.
#[derive(Debug)]
pub enum WindowError {
    /// Input problem, e.g. an empty executable path.
    Invalid(String),
    /// No visible window appeared before the timeout elapsed.
    NotFound(String),
    /// Win32 or COM failure (Windows only).
    System(String),
}

impl fmt::Display for WindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(msg) => write!(f, "invalid window request: {msg}"),
            Self::NotFound(msg) => write!(f, "window not found: {msg}"),
            Self::System(msg) => write!(f, "window system error: {msg}"),
        }
    }
}

impl std::error::Error for WindowError {}

/// One row of the fake/parent process tree: `(pid, parent_pid, image, title)`.
pub type ProcessEntry = (u32, u32, String, String);

/// Is `pid` a (transitive) child of `root_pid` in the process snapshot?
/// Pure and testable; independent of image name, so an unrelated instance of
/// the same executable is never mistaken for the process we launched.
pub fn is_descendant(entries: &[ProcessEntry], pid: u32, root_pid: u32) -> bool {
    if pid == root_pid {
        return false;
    }
    let mut ancestor = entries
        .iter()
        .find(|&&(p, _, _, _)| p == pid)
        .map(|&(_, parent, _, _)| parent)
        .unwrap_or(0);
    let mut seen = 0usize;
    while ancestor != 0 && seen <= entries.len() {
        if ancestor == root_pid {
            return true;
        }
        let next = entries
            .iter()
            .find(|&&(p, _, _, _)| p == ancestor)
            .map(|&(_, parent, _, _)| parent)
            .unwrap_or(0);
        if next == ancestor || next == 0 {
            break;
        }
        ancestor = next;
        seen += 1;
    }
    false
}

/// Pure, testable candidate selection.
///
/// A candidate is a window-owning pid that is a descendant of `root_pid`
/// (transitively, via the `parent` column) **or** whose image path equals
/// `exe` (case-insensitive) — the latter covers processes reparented by the
/// OS after launch. `hint`, when present, keeps only entries whose image or
/// title contains the substring (case-insensitive).
pub fn match_candidates(
    entries: &[ProcessEntry],
    root_pid: u32,
    exe: &str,
    hint: Option<&str>,
) -> Vec<u32> {
    let mut result = Vec::new();
    let needle = hint.unwrap_or("").to_ascii_lowercase();

    for &(pid, _, ref image, ref title) in entries {
        if pid == root_pid {
            continue;
        }
        let descendant = is_descendant(entries, pid, root_pid);
        let same_exe = image.eq_ignore_ascii_case(exe) && !exe.is_empty();
        if !descendant && !same_exe {
            continue;
        }
        if !needle.is_empty()
            && !image.to_ascii_lowercase().contains(&needle)
            && !title.to_ascii_lowercase().contains(&needle)
        {
            continue;
        }
        result.push(pid);
    }
    result
}

#[cfg(not(windows))]
pub fn visible_hwnds() -> Result<std::collections::HashSet<isize>, WindowError> {
    Ok(std::collections::HashSet::new())
}

#[cfg(not(windows))]
pub fn find_existing_window(
    _exe_path: &Path,
    _hint: Option<&str>,
) -> Result<Option<isize>, WindowError> {
    Ok(None)
}

/// Bring a reused window to the foreground. No-op off Windows.
#[cfg(not(windows))]
pub fn focus_window(_hwnd: isize) -> Result<(), WindowError> {
    Ok(())
}

#[cfg(not(windows))]
pub fn find_window(
    _pid: u32,
    _exe_path: &Path,
    _hint: Option<&str>,
    _timeout_ms: u32,
    _existing: &std::collections::HashSet<isize>,
    _allow_existing: bool,
) -> Result<isize, WindowError> {
    Err(WindowError::System(
        "window detection requires Windows".to_string(),
    ))
}

#[cfg(not(windows))]
pub fn set_taskbar_identity(
    _hwnd: isize,
    _app_id: &str,
    _icon_path: &Path,
    _command: &str,
    _display_name: &str,
) -> Result<(), WindowError> {
    Err(WindowError::System(
        "window properties require Windows".to_string(),
    ))
}

/// Whether a window handle still refers to a live window owned by `pid`. Off
/// Windows, nothing can be watched, so the watchdog stops immediately.
#[cfg(not(windows))]
pub fn is_own_window(_hwnd: isize, _pid: u32) -> bool {
    false
}

/// Owner PID of a window handle. Off Windows this is always 0.
#[cfg(not(windows))]
pub fn window_owner_pid(_hwnd: isize) -> u32 {
    0
}

#[cfg(windows)]
mod win {
    use super::{is_descendant, ProcessEntry, WindowError};
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::{Path, PathBuf};
    use std::time::Instant;

    use windows::core::{GUID, HSTRING, PWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, HWND, INVALID_HANDLE_VALUE, LPARAM, RECT, TRUE, WPARAM,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PropVariantClear, PROPVARIANT, PROPVARIANT_0_0_0,
    };
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemAlloc, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Variant::VT_LPWSTR;
    use windows::Win32::UI::Shell::PropertiesSystem::{
        IPropertyStore, SHGetPropertyStoreForWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, HICON, ICON_BIG, ICON_SMALL, ICON_SMALL2, IsWindow,
        IsWindowVisible,
        LoadImageW, SendMessageTimeoutW, SetClassLongPtrW, SetForegroundWindow, ShowWindow,
        GCLP_HICON, GCLP_HICONSM, IMAGE_ICON, LR_LOADFROMFILE, SMTO_ABORTIFHUNG, SW_RESTORE,
        WM_SETICON,
    };

    /// Known property-store format id for AppUserModel properties.
    const APP_USER_MODEL_FMTID: GUID = GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3);

    fn system_err(op: &str) -> WindowError {
        // SAFETY: GetLastError is thread-local; call immediately after failure.
        let err = unsafe { GetLastError() };
        WindowError::System(format!("{op}: 0x{:08X}", err.0))
    }

    /// Walk the process snapshot and build `(pid, parent, image, title)` rows.
    /// Titles are filled afterwards from windows; image is the exe basename.
    fn process_entries() -> Result<Vec<ProcessEntry>, WindowError> {
        // SAFETY: TH32CS_SNAPPROCESS creates a snapshot handle; close it below.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
            .map_err(|err| WindowError::System(format!("CreateToolhelp32Snapshot: {err}")))?;
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(system_err("CreateToolhelp32Snapshot"));
        }

        let mut entries = Vec::new();
        let mut proc_entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        proc_entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        // SAFETY: PROCESSENTRY32W.dwSize is set correctly; the snapshot handle
        // is valid for the duration of both calls.
        let mut ok = unsafe { Process32FirstW(snapshot, &mut proc_entry) }.is_ok();
        while ok {
            let image = wide_to_string(&proc_entry.szExeFile);
            entries.push((
                proc_entry.th32ProcessID,
                proc_entry.th32ParentProcessID,
                image,
                String::new(),
            ));
            // SAFETY: same valid snapshot and struct as Process32FirstW.
            ok = unsafe { Process32NextW(snapshot, &mut proc_entry) }.is_ok();
        }
        // SAFETY: snapshot handle no longer used.
        unsafe { CloseHandle(snapshot) }
            .map_err(|err| WindowError::System(format!("CloseHandle(snapshot): {err}")))?;
        Ok(entries)
    }

    fn wide_to_string(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        OsString::from_wide(&buf[..len])
            .to_string_lossy()
            .into_owned()
    }

    fn wide_vec(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Full image path of a process, used for the reparenting fallback.
    fn process_image_path(pid: u32) -> Option<PathBuf> {
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Module32FirstW, MODULEENTRY32W, TH32CS_SNAPMODULE,
        };
        // SAFETY: snapshot handle closed below.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid) }.ok()?;
        if snap == INVALID_HANDLE_VALUE {
            unsafe {
                let _ = CloseHandle(snap);
            };
            return None;
        }
        let mut module: MODULEENTRY32W = unsafe { std::mem::zeroed() };
        module.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
        // SAFETY: dwSize initialised; snapshot valid.
        let ok = unsafe { Module32FirstW(snap, &mut module) }.is_ok();
        // SAFETY: handle no longer needed.
        unsafe {
            let _ = CloseHandle(snap);
        };
        if !ok {
            return None;
        }
        Some(PathBuf::from(wide_to_string(&module.szExePath)))
    }

    struct WindowInfo {
        hwnd: HWND,
        title: String,
        class: String,
        area: i64,
    }

    #[derive(Clone, Copy)]
    struct WindowCandidate {
        hwnd: HWND,
        area: i64,
        descendant: bool,
        same_image: bool,
        /// First observed after this launch (not present in the pre-launch
        /// snapshot). Single-process apps can own several unrelated windows.
        is_new: bool,
        /// Title or class matches the link's project-folder hint.
        hint_match: bool,
    }

    /// Prefer a window owned by a descendant of the launched process. The
    /// same-image fallback exists only for reparented processes; using it as
    /// an equal candidate would let an unrelated instance of the same exe
    /// (often a larger, older window) steal the stamp.
    fn choose_window(candidates: &[WindowCandidate], allow_existing: bool) -> Option<usize> {
        fn best(
            candidates: &[WindowCandidate],
            tier: fn(&WindowCandidate) -> bool,
        ) -> Option<usize> {
            candidates
                .iter()
                .enumerate()
                // A window present before this launch belongs to a previous
                // link. Stamping it steals the first link's taskbar identity
                // and leaves this launch's window unstamped. Only the window
                // created by this launch (new, or owned by a descendant) is
                // eligible, even when its title matches the hint.
                .filter(|(_, c)| (c.is_new || c.descendant) && tier(c) && c.area > 0)
                // A title/class hint is stronger than "new", which is
                // stronger than raw size. Size alone let an unrelated,
                // maximized VS Code window steal the stamp.
                .max_by_key(|(_, c)| (c.hint_match, c.is_new, c.area))
                .map(|(i, _)| i)
        }
        let best_descendant = best(candidates, |c| c.descendant);
        if best_descendant.is_some() {
            return best_descendant;
        }
        let best_new = best(candidates, |c| c.same_image);
        if best_new.is_some() {
            return best_new;
        }
        // Single-instance apps (e.g. Zed) exit immediately after forwarding
        // the path to a running instance, so no new window ever appears. A
        // link that explicitly sets `window_match` opts into restamping that
        // one uniquely matching preexisting window.
        if allow_existing {
            let mut matches = candidates
                .iter()
                .enumerate()
                .filter(|(_, c)| c.hint_match && c.same_image && c.area > 0);
            if let Some((index, _)) = matches.next() {
                if matches.next().is_none() {
                    return Some(index);
                }
            }
        }
        None
    }

    /// Pick a reusable window that already belongs to this app. Prefer the
    /// largest visible match so repeated launches of a single-instance app
    /// focus an existing project window instead of creating another one.
    fn choose_existing(candidates: &[WindowCandidate]) -> Option<usize> {
        candidates
            .iter()
            .enumerate()
            .filter(|(_, c)| c.same_image && c.hint_match && c.area > 0)
            .max_by_key(|(_, c)| c.area)
            .map(|(i, _)| i)
    }

    #[cfg(test)]
    mod win_tests {
        use super::{choose_existing, choose_window, WindowCandidate};
        use windows::Win32::Foundation::HWND;

        fn candidate(area: i64, descendant: bool, same_image: bool) -> WindowCandidate {
            candidate_flags(area, descendant, same_image, false, false)
        }

        fn candidate_flags(
            area: i64,
            descendant: bool,
            same_image: bool,
            is_new: bool,
            hint_match: bool,
        ) -> WindowCandidate {
            WindowCandidate {
                hwnd: HWND(std::ptr::null_mut()),
                area,
                descendant,
                same_image,
                is_new,
                hint_match,
            }
        }

        #[test]
        fn new_window_wins_over_larger_existing_window() {
            // VS Code keeps several top-level windows in one process. The
            // window created by this launch must win even if another window
            // from the same process is larger.
            let candidates = [
                candidate_flags(900, true, true, false, false),
                candidate_flags(100, true, true, true, false),
            ];
            assert_eq!(choose_window(&candidates, false), Some(1));
        }

        #[test]
        fn hint_match_wins_over_larger_window_without_match() {
            // With two VS Code windows, the one whose title mentions the
            // project folder is ours even when the other one is maximized.
            let candidates = [
                candidate_flags(900, true, true, false, false),
                candidate_flags(100, true, true, false, true),
            ];
            assert_eq!(choose_window(&candidates, false), Some(1));
        }

        #[test]
        fn descendant_window_wins_over_larger_same_image_window() {
            let candidates = [
                candidate(100, true, true),
                candidate(900, false, true),
                candidate(200, true, true),
            ];
            assert_eq!(choose_window(&candidates, false), Some(2));
        }

        #[test]
        fn same_image_fallback_used_for_new_window_when_no_descendant_exists() {
            // A reparented process is still identifiable by image, but only
            // among windows that appeared after this launch.
            let candidates = [
                candidate_flags(100, false, true, true, false),
                candidate_flags(900, false, true, true, false),
            ];
            assert_eq!(choose_window(&candidates, false), Some(1));
        }

        #[test]
        fn preexisting_window_is_never_stamped_even_if_hint_matches() {
            // Two links launch the same console app. The second launch must
            // stamp the window it just created, never an already-open window
            // whose title happens to match the link's hint: restamping the
            // old window removes the first link's taskbar icon and leaves the
            // new window unstamped.
            let candidates = [
                candidate_flags(515_367, false, true, false, true),
                candidate_flags(515_367, true, true, true, false),
            ];
            assert_eq!(choose_window(&candidates, false), Some(1));
            // No new window at all: discovery must keep waiting, not grab an
            // old one that was present before the launch.
            assert_eq!(
                choose_window(&[candidate_flags(515_367, false, true, false, true)], false),
                None
            );
        }

        #[test]
        fn explicit_window_match_can_restamp_single_instance_window() {
            // Zed forwards the folder to a running instance and exits, so the
            // only matching window preexists the launch. An explicit match
            // opts into stamping it; ambiguous matches are still rejected.
            let one = [candidate_flags(515_367, false, true, false, true)];
            assert_eq!(choose_window(&one, false), None);
            assert_eq!(choose_window(&one, true), Some(0));
            let two = [
                candidate_flags(100, false, true, false, true),
                candidate_flags(200, false, true, false, true),
            ];
            assert_eq!(choose_window(&two, true), None);
        }

        #[test]
        fn choose_existing_reuses_largest_matching_window_only() {
            // A single-instance app can leave several project windows open.
            // Reuse the largest visible match; ambiguity from separate
            // non-matching windows must not produce a random pick.
            let one = [
                candidate_flags(100, false, true, false, true),
                candidate_flags(900, false, true, false, false),
            ];
            assert_eq!(choose_existing(&one), Some(0));
            let none = [candidate_flags(0, false, true, false, true)];
            assert_eq!(choose_existing(&none), None);
        }

        #[test]
        fn zero_area_placeholder_is_ignored() {
            // conhost/fresh briefly shows a `PseudoConsoleWindow` with a
            // 0x0 rect before the real console window is mapped. Stamping it
            // is useless and prematurely stops discovery.
            let candidates = [
                candidate(0, true, true),
                candidate_flags(900, false, true, true, false),
            ];
            assert_eq!(choose_window(&candidates, false), Some(1));
            assert_eq!(choose_window(&[candidate(0, true, true)], false), None);
        }
    }

    /// Collect all visible top-level windows with owning pid and area.
    fn visible_windows() -> Result<Vec<(u32, WindowInfo)>, WindowError> {
        struct Ctx {
            windows: Vec<(u32, WindowInfo)>,
        }
        unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
            let ctx = &mut *(lparam.0 as *mut Ctx);
            if IsWindowVisible(hwnd) == TRUE {
                let mut pid = 0u32;
                // SAFETY: non-null out param; hwnd from EnumWindows.
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                let title_len = GetWindowTextLengthW(hwnd) as usize;
                let mut title_buf = vec![0u16; title_len + 1];
                GetWindowTextW(hwnd, &mut title_buf);
                let mut class_buf = [0u16; 256];
                GetClassNameW(hwnd, &mut class_buf);
                let mut rect = RECT::default();
                let area = if GetWindowRect(hwnd, &mut rect).is_ok() {
                    let w = (rect.right - rect.left).max(0) as i64;
                    let h = (rect.bottom - rect.top).max(0) as i64;
                    w.saturating_mul(h)
                } else {
                    0
                };
                ctx.windows.push((
                    pid,
                    WindowInfo {
                        hwnd,
                        title: wide_to_string(&title_buf),
                        class: wide_to_string(&class_buf),
                        area,
                    },
                ));
            }
            TRUE
        }

        let mut ctx = Ctx {
            windows: Vec::new(),
        };
        // SAFETY: callback reads only the stack-allocated ctx via lparam and
        // returns immediately; EnumWindows waits for it to return.
        unsafe { EnumWindows(Some(callback), LPARAM(&mut ctx as *mut Ctx as isize)) }
            .map_err(|err| WindowError::System(format!("EnumWindows: {err}")))?;
        Ok(ctx.windows)
    }

    /// Snapshot visible windows before launching. Used to tell a window
    /// created by this launch apart from the app's other open windows.
    pub fn visible_hwnds() -> Result<std::collections::HashSet<isize>, WindowError> {
        Ok(visible_windows()?
            .into_iter()
            .map(|(_, info)| info.hwnd.0 as isize)
            .collect())
    }

    /// Find an already-open window belonging to `exe_path` whose title or
    /// class matches `hint`. Only used for links that explicitly set
    /// `window_match`, so ordinary apps still get a fresh launch.
    pub fn find_existing_window(
        exe_path: &Path,
        hint: Option<&str>,
    ) -> Result<Option<isize>, WindowError> {
        let exe = exe_path.to_string_lossy().into_owned();
        let needle = hint.unwrap_or("").to_ascii_lowercase();
        let candidates: Vec<WindowCandidate> = visible_windows()?
            .into_iter()
            .filter_map(|(owner, info)| {
                let same_image = process_image_path(owner)
                    .map(|p| p.to_string_lossy().eq_ignore_ascii_case(&exe))
                    .unwrap_or(false);
                if !same_image {
                    return None;
                }
                let hint_match = !needle.is_empty()
                    && (info.title.to_ascii_lowercase().contains(&needle)
                        || info.class.to_ascii_lowercase().contains(&needle));
                Some(WindowCandidate {
                    hwnd: info.hwnd,
                    area: info.area,
                    descendant: false,
                    same_image,
                    is_new: false,
                    hint_match,
                })
            })
            .collect();
        if std::env::var_os("STIRLINK_DEBUG").is_some() {
            eprintln!(
                "stirlink: existing candidates: {:?}",
                candidates
                    .iter()
                    .map(|c| (c.hwnd.0 as isize, c.hint_match, c.area))
                    .collect::<Vec<_>>()
            );
        }
        Ok(choose_existing(&candidates).map(|i| candidates[i].hwnd.0 as isize))
    }

    /// Restore and foreground a window reused instead of spawning a new one.
    pub fn focus_window(hwnd: isize) -> Result<(), WindowError> {
        let handle = HWND(hwnd as *mut std::ffi::c_void);
        // SAFETY: hwnd came from EnumWindows and is still valid for this call.
        unsafe {
            let _ = ShowWindow(handle, SW_RESTORE);
            let _ = SetForegroundWindow(handle);
        }
        Ok(())
    }

    /// Whether `hwnd` still refers to a live window owned by `pid`. The PID
    /// check matters for the icon watchdog: Windows recycles HWND values, so a
    /// bare `IsWindow` can return TRUE for an unrelated app that received the
    /// recycled handle after the target closed. Requiring the same owner PID
    /// (also recycled, but rarely in the same two-second window) keeps the
    /// watchdog from stamping a stranger's window.
    pub fn is_own_window(hwnd: isize, pid: u32) -> bool {
        if hwnd == 0 {
            return false;
        }
        let handle = HWND(hwnd as *mut std::ffi::c_void);
        // SAFETY: IsWindow tolerates any handle value; a stale handle returns
        // FALSE without touching memory we do not own.
        if !unsafe { IsWindow(Some(handle)) }.as_bool() {
            return false;
        }
        let mut owner = 0u32;
        // SAFETY: non-null out param; handle validated by IsWindow just above.
        unsafe { GetWindowThreadProcessId(handle, Some(&mut owner)) };
        owner == pid
    }

    /// PID owning `hwnd`, captured right after discovery so the watchdog can
    /// later confirm the handle still belongs to the same process. Returns 0
    /// when the handle is invalid.
    pub fn window_owner_pid(hwnd: isize) -> u32 {
        if hwnd == 0 {
            return 0;
        }
        let mut owner = 0u32;
        // SAFETY: hwnd came from EnumWindows; the out param is non-null.
        unsafe { GetWindowThreadProcessId(HWND(hwnd as *mut std::ffi::c_void), Some(&mut owner)) };
        owner
    }

    pub fn find_window(
        pid: u32,
        exe_path: &Path,
        hint: Option<&str>,
        timeout_ms: u32,
        existing: &std::collections::HashSet<isize>,
        allow_existing: bool,
    ) -> Result<isize, WindowError> {
        let exe = exe_path.to_string_lossy().into_owned();
        let deadline = Instant::now() + std::time::Duration::from_millis(timeout_ms as u64);

        loop {
            let entries = process_entries()?;
            // Keep ancestry separate from same-image processes: otherwise an
            // older, larger window from another instance of the same exe can
            // steal the taskbar stamp.
            let descendant_set: std::collections::HashSet<u32> = entries
                .iter()
                .filter(|&&(candidate, _, _, _)| is_descendant(&entries, candidate, pid))
                .map(|&(candidate, _, _, _)| candidate)
                .collect();

            let mut candidates_for_window: Vec<WindowCandidate> = Vec::new();
            for (owner, info) in visible_windows()? {
                let descendant = descendant_set.contains(&owner);
                let same_image = process_image_path(owner)
                    .map(|p| {
                        p.to_string_lossy()
                            .eq_ignore_ascii_case(&exe_path.to_string_lossy())
                    })
                    .unwrap_or(false);
                if !descendant && !same_image {
                    continue;
                }
                let hint_match = hint
                    .map(|h| {
                        let lower = h.to_ascii_lowercase();
                        info.title.to_ascii_lowercase().contains(&lower)
                            || info.class.to_ascii_lowercase().contains(&lower)
                    })
                    .unwrap_or(false);
                candidates_for_window.push(WindowCandidate {
                    hwnd: info.hwnd,
                    area: info.area,
                    descendant,
                    same_image,
                    is_new: !existing.contains(&(info.hwnd.0 as isize)),
                    hint_match,
                });
            }

            // Hint is soft: prefer matching windows, but never fail discovery
            // when an app titles its window from a file name instead.
            if hint.is_some() && candidates_for_window.iter().any(|c| c.hint_match) {
                candidates_for_window.retain(|c| c.hint_match);
            }

            if std::env::var_os("STIRLINK_DEBUG").is_some() {
                eprintln!(
                    "stirlink: candidates: {:?}",
                    candidates_for_window
                        .iter()
                        .map(|c| (
                            c.hwnd.0 as isize,
                            c.descendant,
                            c.same_image,
                            c.is_new,
                            c.hint_match,
                            c.area
                        ))
                        .collect::<Vec<_>>()
                );
            }
            if let Some(index) = choose_window(&candidates_for_window, allow_existing) {
                return Ok(candidates_for_window[index].hwnd.0 as isize);
            }
            if Instant::now() >= deadline {
                return Err(WindowError::NotFound(format!(
                    "no visible window for pid {pid}, exe {exe}, hint {hint:?} after {timeout_ms}ms"
                )));
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    /// Install the link's icon as the window's own icon. AppUserModel
    /// properties change the taskbar button, but the small icon in the title
    /// bar (and the one Alt+Tab can show for a window) is a separate HICON set
    /// with `WM_SETICON`. A multi-size ICO carries 16/32 px entries, so load
    /// explicit sizes rather than relying on the shell to pick one.
    ///
    /// `SendMessageTimeout` avoids hanging the launcher when the target window
    /// is busy; `ICON_SMALL2` covers the Alt+Tab representation on newer
    /// Windows. The loaded icons are left alive because the window keeps
    /// referencing them for its lifetime.
    fn set_window_icon(hwnd: HWND, icon_path: &Path) -> Result<(), WindowError> {
        let path = HSTRING::from(icon_path.to_string_lossy().as_ref());
        let load = |size: i32| -> Result<HICON, WindowError> {
            let handle =
                unsafe { LoadImageW(None, &path, IMAGE_ICON, size, size, LR_LOADFROMFILE) }
                    .map_err(|err| WindowError::System(format!("LoadImageW({size}): {err:?}")))?;
            if handle.0.is_null() {
                return Err(WindowError::System(format!(
                    "LoadImageW({size}) returned a null icon"
                )));
            }
            Ok(HICON(handle.0))
        };

        let small = load(16)?;
        let big = load(32)?;

        // WM_SETICON is the only cross-process way to change a window's icon
        // slots. The Win11 task switcher and taskbar read these slots in the
        // WM_GETICON -> class -> exe order, so a successful WM_SETICON wins
        // until the app itself rewrites the slot (common on window re-creation
        // when a single-instance app reopens). The launch command therefore
        // re-applies this on a watchdog loop; see `commands::launch`.
        for &(which, icon) in &[
            (ICON_SMALL, small),
            (ICON_BIG, big),
            (ICON_SMALL2, small),
        ] {
            let mut result: usize = 0;
            let ret = unsafe {
                SendMessageTimeoutW(
                    hwnd,
                    WM_SETICON,
                    WPARAM(which as usize),
                    LPARAM(icon.0 as isize),
                    SMTO_ABORTIFHUNG,
                    2_000,
                    Some(&mut result),
                )
            };
            if ret.0 == 0 {
                return Err(WindowError::System(format!(
                    "SendMessageTimeoutW(WM_SETICON, {which}) failed"
                )));
            }
        }

        // Window-class icons. Tools like FancyWM draw a window's tile icon by
        // reading `GetClassLongPtr(GCL_HICON)` / `GCL_HICONSM` from the class
        // (FancyWM/Utilities/WindowExtensions.cs `GetIcon`), NOT the window's
        // WM_GETICON slots. WM_SETICON above only touches the per-window icon,
        // so the class slot would fall back to the exe icon and FancyWM would
        // keep showing the app's default. Stamp the class too so every reader
        // (taskbar, Alt+Tab, FancyWM tiles) agrees.
        //
        // SAFETY: hwnd is a live handle from EnumWindows; the returned previous
        // class icon is intentionally dropped. A zero return just means the
        // class had no icon set before, which is not an error.
        unsafe {
            SetClassLongPtrW(hwnd, GCLP_HICON, big.0 as isize);
            SetClassLongPtrW(hwnd, GCLP_HICONSM, small.0 as isize);
        }
        Ok(())
    }

    /// Set all four AppUserModel window properties together. The last three
    /// are a pair/group: setting RelaunchIconResource alone is ignored by
    /// Windows, so every call writes all of them and commits once. The window's
    /// own icon is stamped as well so the title bar and Alt+Tab match the
    /// taskbar button.
    pub fn set_taskbar_identity(
        hwnd: isize,
        app_id: &str,
        icon_path: &Path,
        command: &str,
        display_name: &str,
    ) -> Result<(), WindowError> {
        let icon = format!("{},0", icon_path.to_string_lossy());

        // SAFETY: COM must be initialised on this thread for shell COM calls.
        // S_OK means we own the init; S_FALSE means COM was already up.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr.is_err() {
            return Err(WindowError::System(format!("CoInitializeEx: {hr:?}")));
        }
        let own_init = hr == windows::core::HRESULT(0);

        let result = (|| -> Result<(), WindowError> {
            // SAFETY: SHGetPropertyStoreForWindow expects a valid HWND; caller
            // supplies one obtained from EnumWindows.
            let store: IPropertyStore =
                unsafe { SHGetPropertyStoreForWindow(HWND(hwnd as *mut std::ffi::c_void)) }
                    .map_err(|err| {
                        WindowError::System(format!("SHGetPropertyStoreForWindow: {err:?}"))
                    })?;

            let pairs: [(u32, &str); 4] =
                [(5, app_id), (2, command), (4, display_name), (3, &icon)];
            for (pid, value) in pairs {
                let key = windows::Win32::Foundation::PROPERTYKEY {
                    fmtid: APP_USER_MODEL_FMTID,
                    pid,
                };
                let wide = wide_vec(value);
                // SAFETY: CoTaskMemAlloc buffer is copied into and owned by
                // PROPVARIANT until PropVariantClear frees it.
                unsafe {
                    let bytes = wide.len() * 2;
                    let buffer = CoTaskMemAlloc(bytes) as *mut u16;
                    if buffer.is_null() {
                        return Err(WindowError::System(format!(
                            "CoTaskMemAlloc failed for property {pid}"
                        )));
                    }
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), buffer, wide.len());
                    let mut prop: PROPVARIANT = std::mem::zeroed();
                    let inner = &mut *prop.Anonymous.Anonymous;
                    inner.vt = VT_LPWSTR;
                    inner.Anonymous = PROPVARIANT_0_0_0 {
                        pwszVal: PWSTR(buffer),
                    };
                    let set = store.SetValue(&key, &prop);
                    let _ = PropVariantClear(&mut prop);
                    set.map_err(|err| {
                        WindowError::System(format!("SetValue(pid {pid}): {err:?}"))
                    })?;
                }
            }
            // SAFETY: store is a valid IPropertyStore obtained above; all
            // values have been set before committing.
            unsafe { store.Commit() }
                .map_err(|err| WindowError::System(format!("IPropertyStore::Commit: {err:?}")))?;
            set_window_icon(HWND(hwnd as *mut std::ffi::c_void), icon_path)?;
            Ok(())
        })();

        if own_init {
            // SAFETY: balanced only when this call initialised COM.
            unsafe { CoUninitialize() };
        }
        result
    }
}

#[cfg(windows)]
pub use win::{
    find_existing_window, find_window, focus_window, is_own_window, set_taskbar_identity,
    visible_hwnds, window_owner_pid,
};

#[cfg(test)]
mod tests {
    use super::{is_descendant, ProcessEntry};

    #[test]
    fn descendant_excludes_unrelated_same_image_process() {
        let entries: Vec<ProcessEntry> = vec![
            (100, 0, "stirlink.exe".into(), String::new()),
            (200, 100, "conhost.exe".into(), String::new()),
            (300, 200, "fresh.exe".into(), String::new()),
            (400, 0, "fresh.exe".into(), String::new()),
        ];
        assert!(is_descendant(&entries, 300, 100));
        assert!(!is_descendant(&entries, 400, 100));
    }
}

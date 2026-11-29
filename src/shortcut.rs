//! Desktop shortcut writer and fixed install location.
//!
//! `.lnk` files always target `%LOCALAPPDATA%\stirlink\stirlink.exe` with
//! `--launch <id>`, so moving the repo or rebuilding elsewhere cannot break
//! an existing shortcut. All COM interaction lives in `write_shell_link` on
//! Windows; other hosts get stubs so the path logic stays testable.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::Link;

/// Errors from shortcut creation and installation.
#[derive(Debug)]
pub enum ShortcutError {
    /// Invalid input, e.g. a link name that cannot form a filename.
    Invalid(String),
    /// Filesystem failure.
    Io(io::Error),
    /// COM/shell failure (Windows only).
    Com(String),
}

impl fmt::Display for ShortcutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(msg) => write!(f, "invalid shortcut input: {msg}"),
            Self::Io(err) => write!(f, "shortcut I/O error: {err}"),
            Self::Com(msg) => write!(f, "shortcut COM error: {msg}"),
        }
    }
}

impl std::error::Error for ShortcutError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for ShortcutError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// Fixed install path: `%LOCALAPPDATA%\stirlink\stirlink.exe`.
///
/// Fallible form used by writers so a failed known-folder query never yields
/// a shortcut pointing at a literal `%LOCALAPPDATA%` directory.
pub fn try_installed_exe() -> Result<PathBuf, ShortcutError> {
    #[cfg(windows)]
    {
        Ok(
            known_folder(&windows::Win32::UI::Shell::FOLDERID_LocalAppData)?
                .join("stirlink")
                .join("stirlink.exe"),
        )
    }
    #[cfg(not(windows))]
    {
        // Non-Windows hosts have no shell known folders; tests only need path
        // logic, so a literal fallback is kept for this stub.
        Ok(std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("%LOCALAPPDATA%"))
            .join("stirlink")
            .join("stirlink.exe"))
    }
}

/// Fixed install path, panicking only if the host cannot resolve it.
/// Prefer [`try_installed_exe`] in fallible code paths.
pub fn installed_exe() -> PathBuf {
    try_installed_exe().expect("cannot resolve install directory")
}

/// Desktop directory from the shell known folder API.
#[cfg(windows)]
pub fn desktop_dir() -> Result<PathBuf, ShortcutError> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Desktop)
}

#[cfg(not(windows))]
pub fn desktop_dir() -> Result<PathBuf, ShortcutError> {
    Err(ShortcutError::Com(
        "desktop shortcuts require Windows".to_string(),
    ))
}

/// Query a known folder path and free the shell-allocated buffer.
#[cfg(windows)]
fn known_folder(id: *const windows::core::GUID) -> Result<PathBuf, ShortcutError> {
    use std::os::windows::ffi::OsStringExt;

    // SAFETY: `SHGetKnownFolderPath` writes a freshly allocated null-terminated
    // wide string into `raw`; we copy it before freeing with `CoTaskMemFree`.
    unsafe {
        let raw = windows::Win32::UI::Shell::SHGetKnownFolderPath(
            id,
            windows::Win32::UI::Shell::KNOWN_FOLDER_FLAG(0),
            None,
        )
        .map_err(|err| ShortcutError::Com(format!("SHGetKnownFolderPath: {err}")))?;
        let path = PathBuf::from(std::ffi::OsString::from_wide(raw.as_wide()));
        windows::Win32::System::Com::CoTaskMemFree(Some(raw.as_ptr() as *const std::ffi::c_void));
        Ok(path)
    }
}

/// Copy `from` (typically `std::env::current_exe()` for `install --self`) to
/// the fixed install path. Copying onto the running executable is a no-op.
pub fn install_exe(from: &Path) -> Result<PathBuf, ShortcutError> {
    let dst = try_installed_exe()?;
    let dir = dst
        .parent()
        .ok_or_else(|| ShortcutError::Invalid("install path has no parent".to_string()))?;
    install_exe_to(from, dir)
}

/// Copy `from` into `install_dir` as `stirlink.exe`; path-injectable seam
/// used by tests so they never touch the real install location.
pub fn install_exe_to(from: &Path, install_dir: &Path) -> Result<PathBuf, ShortcutError> {
    let dst = install_dir.join("stirlink.exe");
    if from == dst {
        return Ok(dst);
    }
    fs::create_dir_all(install_dir)?;
    fs::copy(from, &dst)?;
    Ok(dst)
}

/// Sanitize a display name into a safe `.lnk` filename component.
///
/// Kept for display-name cleanup and legacy callers. Shortcut files are keyed
/// by link id (see [`shortcut_path`]) so distinct links can never collide
/// merely because their display names sanitize to the same text.
pub fn shortcut_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '.' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let clean = clean.trim().trim_matches('_');
    if clean.is_empty() {
        "stirlink".to_string()
    } else {
        clean.to_string()
    }
}

/// `.lnk` path for `link` inside `desktop`.
///
/// The display name is visible in the filename, with the id in parentheses so
/// two links whose names sanitize to the same text never collide. The id is
/// restricted to `[a-z0-9-]+` by [`crate::config::validate_id`], so it is
/// filesystem-safe. The `.lnk` targets `--launch <id>`, keeping file, target
/// and identity coupled.
pub fn shortcut_path(link: &Link, desktop: &Path) -> PathBuf {
    desktop.join(format!(
        "{} ({}).lnk",
        shortcut_filename(&link.name),
        link.id
    ))
}

/// Create (or overwrite) the Desktop `.lnk` for `link`, returning its path.
pub fn create_or_replace(link: &Link) -> Result<PathBuf, ShortcutError> {
    let desktop = desktop_dir()?;
    create_or_replace_in(link, &desktop)
}

/// Create (or overwrite) a `.lnk` for `link` in an explicit directory.
///
/// This is the seam used by `edit`/`remove`/`doctor` and by tests, which pass
/// a temp directory instead of the real Desktop.
pub fn create_or_replace_in(link: &Link, desktop: &Path) -> Result<PathBuf, ShortcutError> {
    let path = shortcut_path(link, desktop);
    create_or_replace_at(link, &path)
}

/// Write `link`'s `.lnk` bytes to an explicit path. `edit` uses this to update
/// the *old* filename in place before renaming it, preserving icon position.
pub fn create_or_replace_at(link: &Link, path: &Path) -> Result<PathBuf, ShortcutError> {
    write_shell_link(link, path, None)?;
    Ok(path.to_path_buf())
}

/// Test seam: write a `.lnk` with an explicit target (to simulate a stale one).
pub fn create_or_replace_in_with_target(
    link: &Link,
    desktop: &Path,
    target: &Path,
) -> Result<PathBuf, ShortcutError> {
    let path = shortcut_path(link, desktop);
    write_shell_link(link, &path, Some(target))?;
    Ok(path)
}

/// Rename a `.lnk` to `desired`, adding ` (2)`, ` (3)`вЂ¦ before the extension
/// when the target already exists. Returns the actual destination path.
///
/// Renaming (instead of write-new + delete-old) lets the shell keep the
/// Desktop icon's position and selection.
pub fn rename_shortcut(old: &Path, desired: &Path) -> Result<PathBuf, ShortcutError> {
    let stem = desired
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("stirlink");
    let ext = desired
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("lnk");
    let parent = desired.parent().unwrap_or_else(|| Path::new(""));

    let mut candidate = desired.to_path_buf();
    let mut suffix = 2usize;
    while candidate.exists() {
        candidate = parent.join(format!("{stem} ({suffix}).{ext}"));
        suffix += 1;
    }

    move_file(old, &candidate)?;
    // Tell the shell this was a rename, not a delete + create. Without this
    // Explorer re-adds the icon at the end of the Desktop grid and loses
    // the user's chosen position. Only notify on Windows: elsewhere there
    // is no shell view to update.
    #[cfg(windows)]
    {
        use windows::core::HSTRING;
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_RENAMEITEM, SHCNF_PATHW};
        let old_w = HSTRING::from(old.to_string_lossy().as_ref());
        let new_w = HSTRING::from(candidate.to_string_lossy().as_ref());
        unsafe {
            SHChangeNotify(
                SHCNE_RENAMEITEM,
                SHCNF_PATHW,
                Some(old_w.as_ptr() as *const core::ffi::c_void),
                Some(new_w.as_ptr() as *const core::ffi::c_void),
            );
        }
    }
    Ok(candidate)
}

#[cfg(windows)]
fn move_file(old: &Path, new: &Path) -> Result<(), ShortcutError> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS};

    let old_w = HSTRING::from(old.to_string_lossy().as_ref());
    let new_w = HSTRING::from(new.to_string_lossy().as_ref());
    // SAFETY: both HSTRINGs are valid null-terminated wide strings; flags 0
    // fails cleanly if the destination appeared between the existence check
    // and this call.
    unsafe { MoveFileExW(&old_w, &new_w, MOVE_FILE_FLAGS(0)) }
        .map_err(|err| ShortcutError::Com(format!("MoveFileExW: {err:?}")))
}

#[cfg(not(windows))]
fn move_file(old: &Path, new: &Path) -> Result<(), ShortcutError> {
    fs::rename(old, new)?;
    Ok(())
}

/// Read the launcher target stored in a `.lnk`.
#[cfg(windows)]
pub fn read_target(path: &Path) -> Result<PathBuf, ShortcutError> {
    use std::os::windows::ffi::OsStringExt;

    use windows::core::{Interface, HSTRING};
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    // SAFETY: COM must be initialized on this thread before any COM call.
    // S_OK means we own initialization; S_FALSE and RPC_E_CHANGED_MODE mean
    // COM was already usable on this thread, so calls may proceed but must
    // not be balanced with CoUninitialize.
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let own_init = hr == windows::core::HRESULT(0);
    if !hr.is_ok() && hr != RPC_E_CHANGED_MODE {
        return Err(ShortcutError::Com(format!("CoInitializeEx: {hr:?}")));
    }

    let result = (|| -> Result<PathBuf, ShortcutError> {
        // SAFETY: standard in-process ShellLink coclass instantiation.
        let shell_link: IShellLinkW =
            unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
                .map_err(|err| ShortcutError::Com(format!("CoCreateInstance: {err}")))?;
        // SAFETY: HSTRING outlives the call; IPersistFile copies the path.
        let persist: IPersistFile = shell_link
            .cast()
            .map_err(|err| ShortcutError::Com(format!("cast(IPersistFile): {err}")))?;
        let path_w = HSTRING::from(path.to_string_lossy().as_ref());
        unsafe { persist.Load(&path_w, STGM(0)) }
            .map_err(|err| ShortcutError::Com(format!("IPersistFile::Load: {err:?}")))?;
        let mut buf = [0u16; 32768];
        // SAFETY: buffer is large enough and remains alive for the call.
        // SLGP_RAWPATH avoids resolving the target through the shell, which
        // can rewrite relative/environment paths and cause false stale reports.
        unsafe {
            shell_link.GetPath(
                &mut buf,
                std::ptr::null_mut(),
                windows::Win32::UI::Shell::SLGP_RAWPATH.0 as u32,
            )
        }
        .map_err(|err| ShortcutError::Com(format!("IShellLinkW::GetPath: {err:?}")))?;
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Ok(PathBuf::from(std::ffi::OsString::from_wide(&buf[..end])))
    })();

    // SAFETY: only uninitialize when this invocation initialized COM.
    if own_init {
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
    result
}

/// Read the icon location stored in a `.lnk`.
#[cfg(windows)]
pub fn read_icon_location(path: &Path) -> Result<PathBuf, ShortcutError> {
    use std::os::windows::ffi::OsStringExt;

    use windows::core::{Interface, HSTRING};
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let own_init = hr == windows::core::HRESULT(0);
    if !hr.is_ok() && hr != RPC_E_CHANGED_MODE {
        return Err(ShortcutError::Com(format!("CoInitializeEx: {hr:?}")));
    }

    let result = (|| -> Result<PathBuf, ShortcutError> {
        let shell_link: IShellLinkW =
            unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
                .map_err(|err| ShortcutError::Com(format!("CoCreateInstance: {err}")))?;
        let persist: IPersistFile = shell_link
            .cast()
            .map_err(|err| ShortcutError::Com(format!("cast(IPersistFile): {err}")))?;
        let path_w = HSTRING::from(path.to_string_lossy().as_ref());
        unsafe { persist.Load(&path_w, STGM(0)) }
            .map_err(|err| ShortcutError::Com(format!("IPersistFile::Load: {err:?}")))?;
        let mut buf = [0u16; 32768];
        let mut index = 0i32;
        // SAFETY: buffer outlives the call; `GetIconLocation` writes a
        // null-terminated path into it.
        unsafe { shell_link.GetIconLocation(&mut buf, &mut index) }
            .map_err(|err| ShortcutError::Com(format!("GetIconLocation: {err:?}")))?;
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Ok(PathBuf::from(std::ffi::OsString::from_wide(&buf[..end])))
    })();

    if own_init {
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
    result
}

/// Non-Windows stand-in: `.lnk` files are plain text with `target` on line 1,
/// `args` on line 2 and the icon path on line 3.
#[cfg(not(windows))]
pub fn read_target(path: &Path) -> Result<PathBuf, ShortcutError> {
    let text = fs::read_to_string(path)?;
    let target = text
        .lines()
        .next()
        .ok_or_else(|| ShortcutError::Invalid("empty shortcut stub".to_string()))?;
    Ok(PathBuf::from(target))
}

#[cfg(not(windows))]
pub fn read_icon_location(path: &Path) -> Result<PathBuf, ShortcutError> {
    let text = fs::read_to_string(path)?;
    let icon = text
        .lines()
        .nth(2)
        .ok_or_else(|| ShortcutError::Invalid("shortcut stub has no icon line".to_string()))?;
    Ok(PathBuf::from(icon))
}

#[cfg(not(windows))]
fn write_shell_link(
    link: &Link,
    path: &Path,
    target_override: Option<&Path>,
) -> Result<(), ShortcutError> {
    let target = target_override
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| {
            try_installed_exe()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
    let icon = crate::config::dirs()
        .1
        .join(format!("{}.ico", link.id))
        .to_string_lossy()
        .into_owned();
    fs::write(
        path,
        format!("{}\n--launch {}\n{}\n", target, link.id, icon),
    )?;
    Ok(())
}

#[cfg(windows)]
fn write_shell_link(
    link: &Link,
    path: &Path,
    target_override: Option<&Path>,
) -> Result<(), ShortcutError> {
    use windows::core::{Interface, GUID, HSTRING, PWSTR};
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::StructuredStorage::{
        PropVariantClear, PROPVARIANT, PROPVARIANT_0_0_0,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemAlloc, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::Variant::VT_LPWSTR;
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    // SAFETY: COM must be initialized on this thread before any COM call.
    // S_OK means we own the initialization and must uninitialize; S_FALSE means
    // COM was already initialized and must be left alone.
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if hr.is_err() {
        return Err(ShortcutError::Com(format!("CoInitializeEx: {hr:?}")));
    }
    // S_FALSE means COM was already initialized; only S_OK implies we must
    // balance it with CoUninitialize.
    let own_init = hr == windows::core::HRESULT(0);

    let result = (|| -> Result<(), ShortcutError> {
        // SAFETY: CLSID_ShellLink is the in-process shell link coclass;
        // `CoCreateInstance` hands us a ref-counted IShellLinkW.
        let shell_link: IShellLinkW =
            unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
                .map_err(|err| ShortcutError::Com(format!("CoCreateInstance: {err}")))?;

        let target = match target_override {
            Some(path) => path.to_path_buf(),
            None => try_installed_exe()?,
        };
        let args = format!("--launch {}", link.id);
        // `create` caches the ICO as `<icons>/<id>.ico`; derive it from the
        // current config dir so a moved APPDATA never leaves a stale icon.
        let (_, icons) = crate::config::dirs();
        let icon = icons.join(format!("{}.ico", link.id));
        let cwd = link
            .cwd
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        let target_w = HSTRING::from(target.to_string_lossy().as_ref());
        let args_w = HSTRING::from(args.as_str());
        let icon_w = HSTRING::from(icon.to_string_lossy().as_ref());
        let cwd_w = HSTRING::from(cwd.as_str());
        let description_w = HSTRING::from(link.name.as_str());

        // SAFETY: all HSTRINGs outlive the calls; IShellLinkW copies the strings.
        unsafe {
            shell_link.SetPath(&target_w).map_err(com_err("SetPath"))?;
            shell_link
                .SetDescription(&description_w)
                .map_err(com_err("SetDescription"))?;
            shell_link
                .SetArguments(&args_w)
                .map_err(com_err("SetArguments"))?;
            shell_link
                .SetIconLocation(&icon_w, 0)
                .map_err(com_err("SetIconLocation"))?;
            shell_link
                .SetWorkingDirectory(&cwd_w)
                .map_err(com_err("SetWorkingDirectory"))?;
            // The launcher is a console binary, so Explorer allocates a
            // console for every .lnk launch. Hide it: the hidden `--launch`
            // mode has no user-facing output, and a visible blank window (or
            // a GUI child's log) looks like an extra app on the taskbar.
            shell_link
                .SetShowCmd(windows::Win32::UI::WindowsAndMessaging::SW_HIDE)
                .map_err(com_err("SetShowCmd"))?;

            // AppUserModelID makes Windows group the shortcut with the app's
            // windows (set on those windows by the `--launch` mode).
            let props: IPropertyStore = shell_link
                .cast()
                .map_err(|err| ShortcutError::Com(format!("cast(IPropertyStore): {err}")))?;
            let key = PROPERTYKEY {
                fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3),
                pid: 5,
            };
            let app_id_wide: Vec<u16> = link
                .app_id
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let mut value: PROPVARIANT = std::mem::zeroed();
            let bytes = app_id_wide.len() * 2;
            let buffer = CoTaskMemAlloc(bytes) as *mut u16;
            if buffer.is_null() {
                return Err(ShortcutError::Com("CoTaskMemAlloc failed".to_string()));
            }
            std::ptr::copy_nonoverlapping(app_id_wide.as_ptr(), buffer, app_id_wide.len());
            // ManuallyDrop union fields need explicit deref for mutation.
            let inner = &mut *value.Anonymous.Anonymous;
            inner.vt = VT_LPWSTR;
            inner.Anonymous = PROPVARIANT_0_0_0 {
                pwszVal: PWSTR(buffer),
            };
            let set = props.SetValue(&key, &value);
            // PropVariantClear frees the buffer even when SetValue fails.
            let _ = PropVariantClear(&mut value);
            set.map_err(com_err("SetValue(AppUserModelID)"))?;
            props.Commit().map_err(com_err("IPropertyStore::Commit"))?;

            let persist: IPersistFile = shell_link
                .cast()
                .map_err(|err| ShortcutError::Com(format!("cast(IPersistFile): {err}")))?;
            let path_w = HSTRING::from(path.to_string_lossy().as_ref());
            persist
                .Save(&path_w, true)
                .map_err(com_err("IPersistFile::Save"))?;

            // Overwriting `<id>.ico` keeps the same path, so Explorer's icon
            // cache would otherwise keep showing the old image. A global
            // association-change notification flushes it after a successful
            // write; it is cheap enough for an explicit create/edit/sync.
            windows::Win32::UI::Shell::SHChangeNotify(
                windows::Win32::UI::Shell::SHCNE_ASSOCCHANGED,
                windows::Win32::UI::Shell::SHCNF_IDLIST,
                None,
                None,
            );
        }
        Ok(())
    })();

    // SAFETY: only called when this invocation successfully initialized COM.
    if own_init {
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
    result
}

#[cfg(windows)]
fn com_err(op: &'static str) -> impl FnOnce(windows::core::Error) -> ShortcutError {
    move |err| ShortcutError::Com(format!("{op}: {err:?}"))
}

#[cfg(test)]
mod tests {
    use super::shortcut_filename;

    #[test]
    fn shortcut_filename_sanitizes_reserved_chars() {
        assert_eq!(shortcut_filename("Work: Project?"), "Work_ Project");
        assert_eq!(shortcut_filename(".."), "stirlink");
        assert_eq!(shortcut_filename("VS Code"), "VS Code");
    }
}

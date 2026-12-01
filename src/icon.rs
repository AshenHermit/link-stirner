//! Icon preparation: ICO files are copied verbatim; other images are resized
//! and encoded as a multi-size ICO cached under `%APPDATA%\stirlink\icons`.
//!
//! The icon source may be a local image path or an `http(s)` URL. URLs are
//! downloaded to a temporary file before being prepared; the temporary file is
//! removed once preparation finishes.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config;

/// Sizes written into a generated multi-image ICO.
pub const ICON_SIZES: [u32; 6] = [16, 32, 48, 64, 128, 256];

/// URL schemes stirlink may fetch as an icon source.
const URL_SCHEMES: &[&str] = &["http://", "https://"];

/// Errors from icon preparation.
#[derive(Debug)]
pub enum IconError {
    /// Supplied id is not a safe cache filename.
    Invalid(String),
    /// Image could not be decoded or encoded.
    Image(String),
    /// Filesystem failure.
    Io(io::Error),
    /// The icon could not be downloaded from its URL.
    Download(String),
}

impl fmt::Display for IconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(msg) => write!(f, "invalid icon input: {msg}"),
            Self::Image(msg) => write!(f, "icon image error: {msg}"),
            Self::Io(err) => write!(f, "icon I/O error: {err}"),
            Self::Download(msg) => write!(f, "icon download error: {msg}"),
        }
    }
}

impl std::error::Error for IconError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for IconError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<config::ConfigError> for IconError {
    fn from(err: config::ConfigError) -> Self {
        Self::Invalid(err.to_string())
    }
}

/// Returns `true` when `src` is an `http://` or `https://` URL.
pub(crate) fn is_url(src: &Path) -> bool {
    let s = src.to_string_lossy();
    URL_SCHEMES.iter().any(|scheme| s.starts_with(*scheme))
}

#[cfg(windows)]
mod wininet {
    use super::*;
    use windows::Win32::Networking::WinInet::*;

    pub(super) fn download_icon(url: &Path, icons: &Path) -> Result<PathBuf, IconError> {
        let url_str = url.to_string_lossy();
        let wide_url: Vec<u16> = url_str.encode_utf16().chain(Some(0)).collect();

        // Initialize WinINet
        let agent = "stirlink/0.5.5\0".encode_utf16().collect::<Vec<u16>>();
        let session = unsafe {
            InternetOpenW(
                windows::core::PCWSTR(agent.as_ptr()),
                INTERNET_OPEN_TYPE_PRECONFIG.0,
                None,
                None,
                0,
            )
        };
        if session.is_null() {
            return Err(IconError::Download("InternetOpen failed".into()));
        }

        // Open URL - use secure flags only for HTTPS
        let is_https = url_str.starts_with("https://");
        let mut flags = INTERNET_FLAG_RELOAD | INTERNET_FLAG_NO_CACHE_WRITE;
        if is_https {
            flags |= INTERNET_FLAG_SECURE
                | INTERNET_FLAG_IGNORE_CERT_CN_INVALID
                | INTERNET_FLAG_IGNORE_CERT_DATE_INVALID;
        }
        let request = unsafe {
            InternetOpenUrlW(
                session,
                windows::core::PCWSTR(wide_url.as_ptr()),
                None,
                flags,
                None,
            )
        };
        if request.is_null() {
            unsafe { let _ = InternetCloseHandle(session); }
            return Err(IconError::Download(format!(
                "InternetOpenUrl failed for {url_str}"
            )));
        }

        // Read response
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            let mut read = 0u32;
            let ok = unsafe {
                InternetReadFile(
                    request,
                    buffer.as_mut_ptr() as *mut _,
                    buffer.len() as u32,
                    &mut read,
                )
            };
            if ok.is_err() || read == 0 {
                break;
            }
            bytes.extend_from_slice(&buffer[..read as usize]);
        }

        unsafe {
            let _ = InternetCloseHandle(request);
            let _ = InternetCloseHandle(session);
        }

        if bytes.is_empty() {
            return Err(IconError::Download(format!(
                "empty response from {url_str}"
            )));
        }

        let tmp = icons.join(format!("stirlink-download-{}.tmp", std::process::id()));
        fs::write(&tmp, &bytes)?;
        Ok(tmp)
    }
}

#[cfg(not(windows))]
mod wininet {
    use super::*;

    pub(super) fn download_icon(_url: &Path, _icons: &Path) -> Result<PathBuf, IconError> {
        Err(IconError::Download(
            "URL icons are only supported on Windows".into(),
        ))
    }
}

/// Download `url` to a temporary file in the icons cache dir and return its
/// path. The caller is responsible for removing the temporary file once the
/// image has been prepared.
fn download_icon(url: &Path, icons: &Path) -> Result<PathBuf, IconError> {
    wininet::download_icon(url, icons)
}

/// Prepare `src` as a cached ICO named `<icons>/<id>.ico` and return its path.
///
/// `src` may be a local image path or an `http(s)` URL. URLs are downloaded to
/// a temporary file before being prepared; the temporary file is removed
/// afterwards.
///
/// Existing `.ico` files are copied verbatim. All other images are loaded with
/// `image`, resized with Lanczos3 to each of [`ICON_SIZES`], and written as a
/// multi-image ICO using the `ico` crate.
pub fn prepare(src: &Path, id: &str) -> Result<PathBuf, IconError> {
    config::validate_id(id)?;

    let (_, icons) = config::dirs();
    fs::create_dir_all(&icons)?;
    let cached = icons.join(format!("{id}.ico"));

    // Resolve the source to a local file. A URL is downloaded to a temp file
    // that is removed once preparation finishes.
    let (image_src, is_temp) = if is_url(src) {
        (download_icon(src, &icons)?, true)
    } else {
        (src.to_path_buf(), false)
    };

    let result = (|| {
        let is_ico = image_src
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ico"));

        if is_ico {
            fs::copy(&image_src, &cached)?;
            return Ok(cached);
        }

        let source = image::ImageReader::open(&image_src)
            .map_err(|err| IconError::Image(err.to_string()))?
            .with_guessed_format()
            .map_err(|err| IconError::Image(err.to_string()))?
            .decode()
            .map_err(|err| IconError::Image(err.to_string()))?;
        let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
        for &size in &ICON_SIZES {
            let resized = source
                .resize_exact(size, size, image::imageops::FilterType::Lanczos3)
                .to_rgba8();
            let icon = ico::IconImage::from_rgba_data(size, size, resized.into_raw());
            let entry = ico::IconDirEntry::encode_as_png(&icon)
                .map_err(|err| IconError::Image(err.to_string()))?;
            dir.add_entry(entry);
        }

        let file = fs::File::create(&cached)?;
        dir.write(file)
            .map_err(|err| IconError::Image(err.to_string()))?;
        Ok(cached)
    })();

    if is_temp {
        let _ = fs::remove_file(&image_src);
    }
    result
}
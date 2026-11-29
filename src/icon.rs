//! Icon preparation: ICO files are copied verbatim; other images are resized
//! and encoded as a multi-size ICO cached under `%APPDATA%\stirlink\icons`.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config;

/// Sizes written into a generated multi-image ICO.
pub const ICON_SIZES: [u32; 6] = [16, 32, 48, 64, 128, 256];

/// Errors from icon preparation.
#[derive(Debug)]
pub enum IconError {
    /// Supplied id is not a safe cache filename.
    Invalid(String),
    /// Image could not be decoded or encoded.
    Image(String),
    /// Filesystem failure.
    Io(io::Error),
}

impl fmt::Display for IconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(msg) => write!(f, "invalid icon input: {msg}"),
            Self::Image(msg) => write!(f, "icon image error: {msg}"),
            Self::Io(err) => write!(f, "icon I/O error: {err}"),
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

/// Prepare `src` as a cached ICO named `<icons>/<id>.ico` and return its path.
///
/// Existing `.ico` files are copied verbatim. All other images are loaded with
/// `image`, resized with Lanczos3 to each of [`ICON_SIZES`], and written as a
/// multi-image ICO using the `ico` crate.
pub fn prepare(src: &Path, id: &str) -> Result<PathBuf, IconError> {
    config::validate_id(id)?;

    let (_, icons) = config::dirs();
    fs::create_dir_all(&icons)?;
    let cached = icons.join(format!("{id}.ico"));

    let is_ico = src
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ico"));

    if is_ico {
        fs::copy(src, &cached)?;
        return Ok(cached);
    }

    let source = image::open(src).map_err(|err| IconError::Image(err.to_string()))?;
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
}

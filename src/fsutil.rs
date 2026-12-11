//! Small filesystem helpers shared across commands.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Writes a file by writing a hidden temp file and renaming it into place.
///
/// The rename is atomic, so sync tools (OneDrive, Syncthing) never pick up a
/// half-written file.
pub fn write_atomic(path: &Path, contents: &str) -> Result<()> {
    let dir = path.parent().context("path has no parent")?;
    let name = path.file_name().context("path has no file name")?;
    let tmp = dir.join(format!(".{}.mund-tmp", name.to_string_lossy()));

    // `with_context` adds a readable message on top of the raw OS error.
    fs::write(&tmp, contents).with_context(|| format!("writing {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("writing {}", path.display()))?;

    Ok(())
}

/// Returns `dir/name`, or `dir/stem-2.ext`, `dir/stem-3.ext`, … if it's taken.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }

    let as_path = Path::new(name);
    let stem = as_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_string());
    let ext = as_path
        .extension()
        .map(|e| e.to_string_lossy().into_owned());

    // `(2..)` is an endless range; `find` stops at the first free name.
    (2..)
        .map(|n| match &ext {
            Some(ext) => dir.join(format!("{stem}-{n}.{ext}")),
            None => dir.join(format!("{stem}-{n}")),
        })
        .find(|c| !c.exists())
        .expect("an endless range always finds a free name")
}

/// Moves a file or folder, creating the destination's parent folder if needed.
///
/// A plain rename fails across filesystems (say, from a USB drive), so in that
/// case we fall back to copy + delete.
pub fn move_path(src: &Path, dest: &Path) -> Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }

    if fs::rename(src, dest).is_ok() {
        return Ok(());
    }

    if src.is_dir() {
        copy_dir(src, dest)?;
        fs::remove_dir_all(src)?;
    } else {
        fs::copy(src, dest)
            .with_context(|| format!("moving {} to {}", src.display(), dest.display()))?;
        fs::remove_file(src)?;
    }

    Ok(())
}

/// Recursively copies a folder.
fn copy_dir(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;

    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dest.join(entry.file_name());

        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }

    Ok(())
}

/// Dotfiles and OS clutter that should never be treated as user content.
pub fn is_hidden(name: &str) -> bool {
    name.starts_with('.') || name == "Thumbs.db" || name == "desktop.ini"
}

/// Every non-hidden file under `dir`, recursively, in sorted order.
pub fn walk_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();

    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };

    // `flatten` skips entries the OS couldn't read instead of failing the whole walk.
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        if is_hidden(&entry.file_name().to_string_lossy()) {
            continue;
        }

        let path = entry.path();
        if path.is_dir() {
            out.extend(walk_files(&path));
        } else {
            out.push(path);
        }
    }

    out
}

/// `512 B`, `2.1 KB`, `3.4 MB`, and so on.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];

    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut size = bytes as f64 / 1024.0;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }

    format!("{size:.1} {}", UNITS[unit])
}

/// `path` relative to `base` for display, or the full path if it isn't under `base`.
pub fn display_rel(path: &Path, base: &Path) -> String {
    path.strip_prefix(base)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

//! The inbox: a folder where anything can be dumped (notes, images, PDFs, thoughts).
//!
//! Loose files get triaged by the agent. A subfolder named after a project
//! (`inbox/starlight/` or `inbox/7/`) routes to that project without any AI.

use anyhow::Result;
use jiff::ZonedDateTime;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

use crate::project::{Placement, Project};
use crate::store::Store;
use crate::{clock, fsutil};

/// A rough file type, so the agent knows what it can open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Image,
    Pdf,
    Document,
    Audio,
    Video,
    Archive,
    Other,
}

impl Kind {
    pub fn of(path: &Path) -> Kind {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();

        match ext.as_str() {
            "md" | "markdown" | "txt" | "csv" | "json" | "yaml" | "yml" | "html" | "htm"
            | "xml" | "org" | "rst" | "log" => Kind::Text,
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "svg" | "bmp" | "tiff" => {
                Kind::Image
            }
            "pdf" => Kind::Pdf,
            "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "key" | "pages"
            | "numbers" | "rtf" => Kind::Document,
            "mp3" | "m4a" | "wav" | "ogg" | "flac" => Kind::Audio,
            "mp4" | "mov" | "mkv" | "webm" | "avi" => Kind::Video,
            "zip" | "tar" | "gz" | "tgz" | "7z" | "rar" => Kind::Archive,
            _ => Kind::Other,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Image => "image",
            Kind::Pdf => "pdf",
            Kind::Document => "document",
            Kind::Audio => "audio",
            Kind::Video => "video",
            Kind::Archive => "archive",
            Kind::Other => "other",
        }
    }
}

/// One file in the inbox.
#[derive(Debug, Serialize)]
pub struct Item {
    /// Path relative to the inbox, e.g. `starlight/diagram.png`.
    pub path: String,
    pub kind: Kind,
    pub size: u64,
    /// "2d ago", from the file's modified time.
    pub age: String,
    /// The start of a text file, so many items can be triaged in one call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

/// A subfolder of the inbox and the project it routes to, if any.
#[derive(Debug, Serialize)]
pub struct Folder {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub routes_to: Option<String>,
    pub items: Vec<Item>,
}

#[derive(Debug, Serialize)]
pub struct Listing {
    pub inbox: String,
    pub items: Vec<Item>,
    pub folders: Vec<Folder>,
}

impl Listing {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.folders.iter().all(|f| f.items.is_empty())
    }
}

/// How many characters of a text file to show in a listing.
const PREVIEW_CHARS: usize = 240;

/// Lists everything in the inbox: loose files and subfolders.
pub fn scan(store: &Store, now: &ZonedDateTime) -> Result<Listing> {
    let mut listing = Listing {
        inbox: store.inbox_dir.display().to_string(),
        items: Vec::new(),
        folders: Vec::new(),
    };

    if !store.inbox_dir.exists() {
        return Ok(listing);
    }

    let mut entries: Vec<_> = fs::read_dir(&store.inbox_dir)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if fsutil::is_hidden(&name) {
            continue;
        }

        let path = entry.path();

        if path.is_dir() {
            let routes_to = store.resolve_exact(&name)?.map(|p| p.label());
            let items = fsutil::walk_files(&path)
                .iter()
                .map(|file| item(file, &store.inbox_dir, now))
                .collect();

            listing.folders.push(Folder {
                name,
                routes_to,
                items,
            });
        } else {
            listing.items.push(item(&path, &store.inbox_dir, now));
        }
    }

    Ok(listing)
}

/// Builds the listing entry for one file.
fn item(path: &Path, inbox: &Path, now: &ZonedDateTime) -> Item {
    let metadata = fs::metadata(path).ok();
    let kind = Kind::of(path);

    let age = metadata
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(clock::from_system)
        .map(|when| clock::relative(when, now))
        .unwrap_or_default();

    Item {
        path: fsutil::display_rel(path, inbox),
        kind,
        size: metadata.map(|m| m.len()).unwrap_or(0),
        age,
        preview: (kind == Kind::Text).then(|| preview(path)).flatten(),
    }
}

/// The first few hundred characters of a text file, whitespace collapsed.
fn preview(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;

    // Only look at the start of the file; `from_utf8_lossy` tolerates odd bytes.
    let head = &bytes[..bytes.len().min(4096)];
    let text = String::from_utf8_lossy(head);

    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }

    let mut short: String = collapsed.chars().take(PREVIEW_CHARS).collect();
    if collapsed.chars().count() > PREVIEW_CHARS {
        short.push('…');
    }

    Some(short)
}

/// What `route` did for one project.
pub struct Routed {
    pub project: String,
    pub moved: Vec<String>,
    pub project_dir: PathBuf,
}

/// Moves the contents of every subfolder that names a project into that project.
pub fn route(store: &Store, now: &ZonedDateTime) -> Result<Vec<Routed>> {
    let mut results = Vec::new();

    if !store.inbox_dir.exists() {
        return Ok(results);
    }

    let mut folders: Vec<PathBuf> = fs::read_dir(&store.inbox_dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    folders.sort();

    for folder in folders {
        let name = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();

        if fsutil::is_hidden(&name) {
            continue;
        }

        // `let ... else { continue }`: skip folders that don't name a project.
        let Some(mut project) = store.resolve_exact(&name)? else {
            continue;
        };

        let files = fsutil::walk_files(&folder);
        let source = format!("inbox/{name}/");
        let moved = attach_all(&mut project, &files, now, Some(&source))?;

        // The folder is empty now (apart from OS clutter like .DS_Store).
        if fsutil::walk_files(&folder).is_empty() {
            fs::remove_dir_all(&folder)?;
        }

        if !moved.is_empty() {
            results.push(Routed {
                project: project.label(),
                moved,
                project_dir: project.dir.clone(),
            });
        }
    }

    Ok(results)
}

/// Moves files into a project (auto placement) and logs one `attach` entry.
/// `source` says where they came from, for the log ("inbox/starlight/").
pub fn attach_all(
    project: &mut Project,
    files: &[PathBuf],
    now: &ZonedDateTime,
    source: Option<&str>,
) -> Result<Vec<String>> {
    let mut moved = Vec::new();

    for file in files {
        moved.push(project.attach_file(file, Placement::Auto, now)?);
    }

    if !moved.is_empty() {
        let body = match source {
            Some(source) => format!("Filed from {source}: {}", moved.join(", ")),
            None => format!("Filed: {}", moved.join(", ")),
        };
        project.record(now, "attach", &body)?;
    }

    Ok(moved)
}

/// Moves an inbox item to `<root>/.trash/<date>/` instead of deleting it.
pub fn discard(store: &Store, path: &Path, now: &ZonedDateTime) -> Result<PathBuf> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "item".into());

    let dir = store.trash_dir().join(clock::date(now));
    let dest = fsutil::unique_path(&dir, &name);
    fsutil::move_path(path, &dest)?;

    Ok(dest)
}

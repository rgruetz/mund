//! One project on disk: a folder like `0007-starlight-migration/` holding
//! `project.md` (frontmatter + sections), `log.md`, `notes/` and `resources/`.

use anyhow::{Context, Result, anyhow, bail};
use jiff::ZonedDateTime;
use jiff::civil::DateTime;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{clock, fsutil, log, markdown};

// ---------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------

/// Where a project stands. The first four count as "open".
///
/// `derive` asks the compiler to write common trait impls for us:
/// `Copy` lets us pass a `Status` around by value, `PartialEq` enables `==`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Exploring,
    Active,
    Paused,
    Blocked,
    Done,
    Abandoned,
}

impl Status {
    pub const ALL: [Status; 6] = [
        Status::Exploring,
        Status::Active,
        Status::Paused,
        Status::Blocked,
        Status::Done,
        Status::Abandoned,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Status::Exploring => "exploring",
            Status::Active => "active",
            Status::Paused => "paused",
            Status::Blocked => "blocked",
            Status::Done => "done",
            Status::Abandoned => "abandoned",
        }
    }

    /// Case-insensitive, so a hand-typed `Active` still works.
    pub fn parse(s: &str) -> Result<Status> {
        let wanted = s.trim().to_lowercase();

        Status::ALL
            .into_iter()
            .find(|status| status.as_str() == wanted)
            .ok_or_else(|| {
                let all: Vec<_> = Status::ALL.iter().map(|s| s.as_str()).collect();
                anyhow!("unknown status '{s}'. Use one of: {}", all.join(", "))
            })
    }

    pub fn is_open(self) -> bool {
        !matches!(self, Status::Done | Status::Abandoned)
    }

    /// Sort order for `mund list`: what needs attention first.
    pub fn rank(self) -> u8 {
        match self {
            Status::Active => 0,
            Status::Blocked => 1,
            Status::Exploring => 2,
            Status::Paused => 3,
            Status::Done => 4,
            Status::Abandoned => 5,
        }
    }
}

// Implementing `Display` lets a `Status` be used directly in `format!("{status}")`.
impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

// Hand-written serde impls so YAML holds the plain lowercase word and parsing
// stays case-insensitive.
impl Serialize for Status {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Status {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Status::parse(&raw).map_err(serde::de::Error::custom)
    }
}

// ---------------------------------------------------------------------------
// Frontmatter
// ---------------------------------------------------------------------------

/// The YAML frontmatter at the top of `project.md`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meta {
    pub id: u32,

    pub title: String,

    pub status: Status,

    /// What the project is waiting on. Only set while `status: blocked`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_on: Option<String>,

    #[serde(default)]
    pub tags: Vec<String>,

    /// Other names the project goes by ("starlight" for "Starlight migration").
    #[serde(default)]
    pub aliases: Vec<String>,

    /// Date created, `2026-12-10`.
    #[serde(default)]
    pub created: String,

    /// Last time mund wrote to the project (RFC 3339).
    #[serde(default)]
    pub updated: String,

    /// Any extra keys a person added by hand. `flatten` collects them here so
    /// they survive a load/save round trip instead of being silently dropped.
    #[serde(flatten)]
    pub extra: serde_yaml_ng::Mapping,
}

// ---------------------------------------------------------------------------
// Project
// ---------------------------------------------------------------------------

/// Section names used in `project.md`, in template order.
pub const SECTION_SUMMARY: &str = "Summary";
pub const SECTION_STATE: &str = "Current state";
pub const SECTION_QUESTIONS: &str = "Open questions";
pub const SECTION_NEXT: &str = "Next steps";
pub const SECTION_RESOURCES: &str = "Resources";

/// Where an attached file goes inside the project folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// `.md` / `.txt` go to `notes/`, everything else to `resources/`.
    Auto,
    Note,
    Resource,
}

/// A loaded project: its folder, frontmatter, and the markdown below the frontmatter.
#[derive(Debug, Clone)]
pub struct Project {
    pub dir: PathBuf,
    pub meta: Meta,
    pub body: String,
}

impl Project {
    /// Reads `project.md` from a project folder.
    pub fn load(dir: &Path) -> Result<Project> {
        let path = dir.join("project.md");
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;

        let (yaml, body) = markdown::split_frontmatter(&text)
            .ok_or_else(|| anyhow!("{}: missing the --- frontmatter block", path.display()))?;

        let meta: Meta = serde_yaml_ng::from_str(yaml)
            .with_context(|| format!("{}: invalid frontmatter", path.display()))?;

        Ok(Project {
            dir: dir.to_path_buf(),
            meta,
            body: body.to_string(),
        })
    }

    /// Writes `project.md` back to disk.
    pub fn save(&self) -> Result<()> {
        let yaml = serde_yaml_ng::to_string(&self.meta)?;

        // Make sure there's a blank line between the frontmatter and the body.
        let body = if self.body.starts_with('\n') {
            self.body.clone()
        } else {
            format!("\n{}", self.body)
        };

        fsutil::write_atomic(
            &self.dir.join("project.md"),
            &format!("---\n{yaml}---\n{body}"),
        )
    }

    /// The folder name, e.g. `0007-starlight-migration`.
    pub fn dir_name(&self) -> String {
        self.dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The folder name without the number, e.g. `starlight-migration`.
    pub fn slug(&self) -> String {
        let name = self.dir_name();
        match parse_dir_name(&name) {
            Some((_, slug)) => slug.to_string(),
            None => name,
        }
    }

    /// `#7 Starlight migration`: how projects are named in CLI output.
    pub fn label(&self) -> String {
        format!("#{} {}", self.meta.id, self.meta.title)
    }

    pub fn log_path(&self) -> PathBuf {
        self.dir.join("log.md")
    }

    pub fn log_entries(&self) -> Result<Vec<log::Entry>> {
        log::read(&self.log_path())
    }

    /// Saves `project.md` with a fresh `updated:` and appends a log entry.
    ///
    /// Almost every write command ends by calling this, so the history
    /// and the "last touched" time can't drift apart.
    pub fn record(&mut self, now: &ZonedDateTime, kind: &str, body: &str) -> Result<()> {
        self.touch(now)?;
        log::append(&self.log_path(), &self.meta.title, now, kind, body)
    }

    /// Saves `project.md` with a fresh `updated:` but no log entry.
    pub fn touch(&mut self, now: &ZonedDateTime) -> Result<()> {
        self.meta.updated = clock::rfc3339(now);
        self.save()
    }

    /// The later of `updated:` and the newest log entry.
    ///
    /// Agents sometimes edit prose directly, but they're told to log
    /// afterwards, so between the two this stays honest.
    pub fn last_touched(&self, entries: &[log::Entry]) -> Option<DateTime> {
        let updated = clock::parse_loose(&self.meta.updated);
        let logged = entries.iter().map(|e| e.when).max();

        // `Option` values compare with `None` lowest, so `max` picks the real time.
        updated.max(logged)
    }

    /// Moves a file or folder into the project and returns its new path
    /// relative to the project folder (e.g. `notes/2026-12-10-kickoff.md`).
    pub fn attach_file(
        &self,
        src: &Path,
        placement: Placement,
        now: &ZonedDateTime,
    ) -> Result<String> {
        let name = src
            .file_name()
            .context("can't attach a path without a file name")?
            .to_string_lossy()
            .into_owned();

        let as_note = match placement {
            Placement::Note => true,
            Placement::Resource => false,
            Placement::Auto => src.is_file() && is_note_file(src),
        };

        let (folder, file_name) = if as_note {
            ("notes", dated_name(&name, now))
        } else {
            ("resources", name)
        };

        let dest = fsutil::unique_path(&self.dir.join(folder), &file_name);
        fsutil::move_path(src, &dest)?;

        Ok(fsutil::display_rel(&dest, &self.dir))
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The starting `project.md` body for a new project.
pub fn template(title: &str, summary: Option<&str>) -> String {
    let summary = summary.map(str::trim).unwrap_or("");

    let mut body = format!("\n# {title}\n\n## {SECTION_SUMMARY}\n\n");
    if !summary.is_empty() {
        body.push_str(summary);
        body.push_str("\n\n");
    }

    for section in [
        SECTION_STATE,
        SECTION_QUESTIONS,
        SECTION_NEXT,
        SECTION_RESOURCES,
    ] {
        body.push_str(&format!("## {section}\n\n"));
    }

    // Exactly one trailing newline.
    format!("{}\n", body.trim_end())
}

/// `"Starlight: Phase 2!"` becomes `"starlight-phase-2"`. Capped at 48 characters.
pub fn slugify(s: &str) -> String {
    let mut slug = String::new();

    for c in s.chars() {
        if c.is_alphanumeric() {
            slug.extend(c.to_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }

    let mut slug = slug.trim_end_matches('-').to_string();

    // Cut long slugs at a word boundary so folder names stay readable.
    if slug.chars().count() > 48 {
        let cut: String = slug.chars().take(48).collect();
        slug = match cut.rfind('-') {
            Some(i) if i > 16 => cut[..i].to_string(),
            _ => cut,
        };
    }

    slug
}

/// Splits `0007-starlight-migration` into `(7, "starlight-migration")`.
pub fn parse_dir_name(name: &str) -> Option<(u32, &str)> {
    let (number, slug) = name.split_once('-')?;

    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    Some((number.parse().ok()?, slug))
}

/// Text notes go to `notes/`; everything else counts as a resource.
pub fn is_note_file(path: &Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    matches!(ext.as_str(), "md" | "markdown" | "txt")
}

/// Prefixes a note's filename with today's date unless it already starts with one.
/// `Kickoff Notes.md` becomes `2026-12-10-kickoff-notes.md`.
pub fn dated_name(name: &str, now: &ZonedDateTime) -> String {
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_else(|| "md".into());

    if starts_with_date(&stem) {
        return name.to_string();
    }

    let slug = slugify(&stem);
    let slug = if slug.is_empty() {
        "note".to_string()
    } else {
        slug
    };

    format!("{}-{slug}.{ext}", clock::date(now))
}

/// True for strings starting with `YYYY-MM-DD`.
fn starts_with_date(s: &str) -> bool {
    let bytes = s.as_bytes();

    bytes.len() >= 10
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(u8::is_ascii_digit)
}

/// Fails with a readable message if `text` is empty after trimming.
pub fn require_text(text: &str, what: &str) -> Result<()> {
    if text.trim().is_empty() {
        bail!("{what} is empty");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slugify("Starlight: Phase 2!"), "starlight-phase-2");
        assert_eq!(slugify("  --hi--  "), "hi");
        assert_eq!(slugify("Café déjà vu"), "café-déjà-vu");
        assert!(slugify(&"word ".repeat(30)).len() <= 48);
    }

    #[test]
    fn dir_names() {
        assert_eq!(parse_dir_name("0007-starlight"), Some((7, "starlight")));
        assert_eq!(parse_dir_name("notes-x"), None);
        assert_eq!(parse_dir_name("0007"), None);
    }

    #[test]
    fn status_parsing() {
        assert_eq!(Status::parse("Active").unwrap(), Status::Active);
        assert!(Status::parse("someday").is_err());
        assert!(Status::Blocked.is_open());
        assert!(!Status::Done.is_open());
    }

    #[test]
    fn dated_names() {
        let now: ZonedDateTime = "2026-12-10T15:42:00+00:00[UTC]".parse().unwrap();

        assert_eq!(
            dated_name("Kickoff Notes.md", &now),
            "2026-12-10-kickoff-notes.md"
        );
        assert_eq!(
            dated_name("2026-01-02 call.txt", &now),
            "2026-01-02 call.txt"
        );
        assert_eq!(dated_name("!!!.md", &now), "2026-12-10-note.md");
    }

    #[test]
    fn frontmatter_round_trip_keeps_unknown_keys() {
        let yaml = "id: 7\ntitle: Starlight\nstatus: Active\ntags: [a]\ncolor: blue\nowner:\n  name: Ray\n";
        let meta: Meta = serde_yaml_ng::from_str(yaml).unwrap();
        assert_eq!(meta.status, Status::Active);

        let out = serde_yaml_ng::to_string(&meta).unwrap();
        assert!(out.contains("color: blue"));
        assert!(out.contains("owner:"));
        assert!(out.contains("status: active"));
    }
}

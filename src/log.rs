//! A project's `log.md`: an append-only history, newest entry last.
//!
//! Each entry is a heading plus free-form markdown:
//!
//! ```text
//! ## 2026-12-10 15:42 · decision
//! Going with self-hosting; managed hosting was ruled out on cost.
//! ```

use anyhow::{Result, bail};
use jiff::ZonedDateTime;
use jiff::civil::DateTime;
use serde::Serialize;
use std::fs;
use std::path::Path;

use crate::{clock, fsutil};

/// The entry kinds mund knows about. Agents pick one per log entry.
pub const KINDS: &[&str] = &[
    "note",
    "progress",
    "decision",
    "proposal",
    "blocker",
    "status",
    "attach",
    "checkpoint",
    "created",
];

/// Validates a kind given on the command line (case-insensitive).
pub fn check_kind(kind: &str) -> Result<String> {
    let kind = kind.trim().to_lowercase();

    if !KINDS.contains(&kind.as_str()) {
        bail!(
            "unknown log kind '{kind}'. Use one of: {}",
            KINDS.join(", ")
        );
    }

    Ok(kind)
}

/// One parsed log entry.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    /// The timestamp exactly as written, e.g. `2026-12-10 15:42`.
    pub stamp: String,

    pub kind: String,

    pub body: String,

    /// The parsed timestamp. `#[serde(skip)]` leaves it out of `--json` output.
    #[serde(skip)]
    pub when: DateTime,
}

/// Recognizes an entry heading (the part after `## `). Anything else is body text.
fn parse_heading(rest: &str) -> Option<(String, DateTime, String)> {
    let rest = rest.trim();

    // `.get(..16)` is a safe slice: it returns `None` instead of panicking.
    let stamp = rest.get(..16)?;
    let when = clock::parse_log_stamp(stamp)?;

    let kind = rest[16..]
        .trim()
        .trim_start_matches(['·', '-', '|', ':'])
        .trim()
        .to_lowercase();
    let kind = if kind.is_empty() {
        "note".to_string()
    } else {
        kind
    };

    Some((stamp.to_string(), when, kind))
}

/// Parses all entries from the text of a `log.md`, oldest first.
pub fn parse(text: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("## ")
            && let Some((stamp, when, kind)) = parse_heading(rest)
        {
            entries.push(Entry {
                stamp,
                kind,
                body: String::new(),
                when,
            });
            continue;
        }

        // Lines before the first entry (the `# Log` title) are ignored.
        if let Some(current) = entries.last_mut() {
            current.body.push_str(line);
            current.body.push('\n');
        }
    }

    for entry in &mut entries {
        entry.body = entry.body.trim().to_string();
    }

    entries
}

/// Reads and parses a log file. A missing file just means no history yet.
pub fn read(path: &Path) -> Result<Vec<Entry>> {
    if !path.exists() {
        return Ok(Vec::new());
    }

    Ok(parse(&fs::read_to_string(path)?))
}

/// Appends an entry, creating the file (with a `# Log: <title>` header) if needed.
pub fn append(path: &Path, title: &str, now: &ZonedDateTime, kind: &str, body: &str) -> Result<()> {
    let mut text = if path.exists() {
        fs::read_to_string(path)?
    } else {
        format!("# Log: {title}\n")
    };

    if !text.ends_with('\n') {
        text.push('\n');
    }

    // The leading blank line keeps a gap between entries.
    text.push_str(&format!(
        "\n## {} · {kind}\n{}\n",
        clock::log_stamp(now),
        body.trim()
    ));

    fsutil::write_atomic(path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_entries() {
        let text = "# Log: X\n\n## 2026-12-10 15:42 · decision\nGo.\n\nMore.\n\n## 2026-12-11 09:00 · note\nHi\n## not a stamp\nstill body\n";
        let entries = parse(text);

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].kind, "decision");
        assert_eq!(entries[0].body, "Go.\n\nMore.");
        assert_eq!(entries[1].body, "Hi\n## not a stamp\nstill body");
    }

    #[test]
    fn rejects_unknown_kinds() {
        assert!(check_kind("Decision").is_ok());
        assert!(check_kind("vibes").is_err());
    }
}

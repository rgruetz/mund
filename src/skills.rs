//! The agent skill. Its files (in `skills/mund/` in this repo) are compiled into
//! the binary, so installing mund is still a single file. `mund skills install`
//! writes them into each agent's skills folder.
//!
//! The skill follows the open Agent Skills format (SKILL.md), which both
//! Claude Code and Codex read. Keep it provider-neutral.

use anyhow::{Context, Result, bail};
use include_dir::{Dir, DirEntry, include_dir};
use std::fs;
use std::path::{Path, PathBuf};

use crate::markdown;

/// The whole `skills/mund` folder, embedded at compile time.
static SKILL: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/skills/mund");

/// Agents mund knows how to install for.
pub const AGENTS: &[&str] = &["claude", "codex"];

/// This binary's version, stamped into the installed SKILL.md.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The user-level skills folder for an agent.
///
/// Codex reads `~/.agents/skills` (the shared Agent Skills location), so
/// other agents that follow the standard pick the skill up there too.
pub fn skills_root(agent: &str, home: &Path) -> Result<PathBuf> {
    match agent {
        "claude" => Ok(home.join(".claude").join("skills")),
        "codex" => Ok(home.join(".agents").join("skills")),
        other => bail!(
            "unknown agent '{other}'. Known agents: {}. Use --dir for anything else.",
            AGENTS.join(", ")
        ),
    }
}

/// The agent's global instructions file, for the optional pointer note.
pub fn instructions_file(agent: &str, home: &Path) -> Result<PathBuf> {
    match agent {
        "claude" => Ok(home.join(".claude").join("CLAUDE.md")),
        "codex" => Ok(home.join(".codex").join("AGENTS.md")),
        other => bail!("unknown agent '{other}'"),
    }
}

/// Agents that look installed, judged by their home folders existing.
pub fn detect(home: &Path) -> Vec<String> {
    let mut found = Vec::new();

    if home.join(".claude").exists() {
        found.push("claude".to_string());
    }
    if home.join(".codex").exists() || home.join(".agents").exists() {
        found.push("codex".to_string());
    }

    found
}

pub fn validate_agent(agent: &str) -> Result<String> {
    let agent = agent.trim().to_lowercase();

    if !AGENTS.contains(&agent.as_str()) {
        bail!(
            "unknown agent '{agent}'. Known agents: {}",
            AGENTS.join(", ")
        );
    }

    Ok(agent)
}

/// Writes the skill to `<skills_root>/mund/`, replacing an older mund install.
pub fn install(skills_root: &Path) -> Result<PathBuf> {
    let dest = skills_root.join("mund");

    if dest.exists() {
        // Never clobber a folder we didn't write.
        if installed_version(skills_root).is_none() {
            bail!(
                "{} exists but doesn't look like a mund skill; not touching it",
                dest.display()
            );
        }
        fs::remove_dir_all(&dest)?;
    }

    write_dir(&SKILL, &dest)?;
    Ok(dest)
}

/// Recursively writes an embedded folder to disk.
fn write_dir(dir: &Dir, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;

    for entry in dir.entries() {
        match entry {
            DirEntry::Dir(sub) => {
                let name = sub
                    .path()
                    .file_name()
                    .context("embedded dir without name")?;
                write_dir(sub, &dest.join(name))?;
            }

            DirEntry::File(file) => {
                let name = file
                    .path()
                    .file_name()
                    .context("embedded file without name")?;
                let text = String::from_utf8_lossy(file.contents()).replace("{{VERSION}}", VERSION);
                fs::write(dest.join(name), text)?;
            }
        }
    }

    Ok(())
}

/// The version recorded in an installed SKILL.md, or `None` if there isn't
/// a mund skill there.
pub fn installed_version(skills_root: &Path) -> Option<String> {
    let text = fs::read_to_string(skills_root.join("mund").join("SKILL.md")).ok()?;
    let (yaml, _) = markdown::split_frontmatter(&text)?;
    let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(yaml).ok()?;

    if value.get("name")?.as_str()? != "mund" {
        return None;
    }

    let version = value.get("metadata")?.get("version")?.as_str()?;
    Some(version.to_string())
}

/// Topics available through `mund guide <topic>`.
pub fn guide_topics() -> Vec<String> {
    SKILL
        .get_dir("references")
        .map(|dir| {
            dir.files()
                .filter_map(|f| f.path().file_stem())
                .map(|s| s.to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// The skill text for agents that can run commands but don't support skills:
/// the SKILL.md body, or one of its reference files.
pub fn guide(topic: Option<&str>) -> Result<String> {
    let path = match topic {
        None => "SKILL.md".to_string(),
        Some(topic) => format!("references/{topic}.md"),
    };

    let Some(file) = SKILL.get_file(&path) else {
        bail!(
            "no guide topic '{}'. Topics: {}",
            topic.unwrap_or(""),
            guide_topics().join(", ")
        );
    };

    let text = String::from_utf8_lossy(file.contents()).replace("{{VERSION}}", VERSION);

    // Drop SKILL.md's frontmatter: it's for skill loaders, not for reading.
    let body = match markdown::split_frontmatter(&text) {
        Some((_, body)) => body.trim_start().to_string(),
        None => text,
    };

    Ok(body)
}

/// Markers around the optional note in an agent's global instructions file,
/// so re-running `mund init --agent-note` updates it instead of duplicating it.
const NOTE_START: &str = "<!-- mund:start -->";
const NOTE_END: &str = "<!-- mund:end -->";

const NOTE_BODY: &str = "My projects and initiatives are tracked with mund (the `mund` CLI and its skill). \
Whenever I talk about one of my projects, even just mentioning news, a decision or a blocker, use the mund skill \
(or run `mund guide`) and keep that project's record current.";

/// Adds (or refreshes) the pointer note in an agent's global instructions file.
pub fn write_note(path: &Path) -> Result<()> {
    let existing = fs::read_to_string(path).unwrap_or_default();
    let block = format!("{NOTE_START}\n{NOTE_BODY}\n{NOTE_END}");

    let updated = match (existing.find(NOTE_START), existing.find(NOTE_END)) {
        // Replace the old block in place.
        (Some(start), Some(end)) if end > start => {
            format!(
                "{}{block}{}",
                &existing[..start],
                &existing[end + NOTE_END.len()..]
            )
        }

        // Append, separated from whatever is already there.
        _ => {
            let mut text = existing.trim_end().to_string();
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            format!("{text}{block}\n")
        }
    };

    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, updated)?;

    Ok(())
}

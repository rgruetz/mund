//! Commands that read or change a single project (or list them all).

use anyhow::{Result, bail};
use jiff::civil::DateTime;
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use super::input_text;
use crate::log::{self, Entry};
use crate::project::{
    self, Placement, Project, SECTION_NEXT, SECTION_RESOURCES, SECTION_STATE, Status,
};
use crate::store::{NewProject, Store};
use crate::{clock, fsutil, inbox, markdown};

// ---------------------------------------------------------------------------
// new
// ---------------------------------------------------------------------------

pub fn new(
    title: String,
    status: &str,
    tags: Vec<String>,
    aliases: Vec<String>,
    summary: Option<String>,
    from: Vec<String>,
    force: bool,
) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let status = Status::parse(status)?;

    if status == Status::Blocked {
        bail!("create the project first, then run `mund status <project> blocked --on \"...\"`");
    }

    // Check every --from path before creating anything, so a typo doesn't
    // leave a half-set-up project behind.
    let inputs: Vec<PathBuf> = from
        .iter()
        .map(|given| store.find_input(given))
        .collect::<Result<_>>()?;

    let mut project = store.create(
        NewProject {
            title,
            status,
            tags,
            aliases,
            summary,
            force,
        },
        &now,
    )?;

    println!("Created {} ({status}).", project.label());
    println!("folder: {}", project.dir.display());

    if !inputs.is_empty() {
        let moved = inbox::attach_all(&mut project, &inputs, &now, None)?;
        println!("Moved in:");
        for path in moved {
            println!("  {path}");
        }
    }

    Ok(ExitCode::SUCCESS)
}

// ---------------------------------------------------------------------------
// list
// ---------------------------------------------------------------------------

/// One line of `mund list`.
#[derive(Serialize)]
struct Row {
    id: u32,
    title: String,
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    blocked_on: Option<String>,
    last_touched: Option<String>,
    last_touched_relative: String,
    next_step: Option<String>,
    folder: String,

    /// Used only for sorting.
    #[serde(skip)]
    touched: Option<DateTime>,
}

pub fn list(statuses: &[String], all: bool, json: bool) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();

    // `collect::<Result<Vec<_>>>()` stops at the first bad status and returns its error.
    let wanted: Vec<Status> = statuses
        .iter()
        .map(|s| Status::parse(s))
        .collect::<Result<_>>()?;

    let mut rows = Vec::new();

    for project in store.projects()? {
        let status = project.meta.status;
        let include = if wanted.is_empty() {
            all || status.is_open()
        } else {
            wanted.contains(&status)
        };
        if !include {
            continue;
        }

        let entries = project.log_entries()?;
        let touched = project.last_touched(&entries);
        let next_step = markdown::tasks(&project.body, SECTION_NEXT)
            .into_iter()
            .find(|t| !t.done)
            .map(|t| t.text);

        rows.push(Row {
            id: project.meta.id,
            title: project.meta.title.clone(),
            status,
            blocked_on: project.meta.blocked_on.clone(),
            last_touched: touched.map(|t| t.to_string()),
            last_touched_relative: touched
                .map(|t| clock::relative(t, &now))
                .unwrap_or_else(|| "never".into()),
            next_step,
            folder: project.dir.display().to_string(),
            touched,
        });
    }

    // Status first (active, blocked, exploring, paused, …), then most recently touched.
    rows.sort_by(|a, b| {
        a.status
            .rank()
            .cmp(&b.status.rank())
            .then(b.touched.cmp(&a.touched))
    });

    if json {
        println!("{}", serde_json::to_string_pretty(&rows)?);
        return Ok(ExitCode::SUCCESS);
    }

    if rows.is_empty() {
        if wanted.is_empty() && !all {
            println!("No open projects. Create one with `mund new \"Title\"`.");
        } else {
            println!("No matching projects.");
        }
        return Ok(ExitCode::SUCCESS);
    }

    for row in rows {
        let detail = match (&row.blocked_on, &row.next_step) {
            (Some(on), _) if row.status == Status::Blocked => format!("  (blocked on: {on})"),
            (_, Some(next)) => format!("  (next: {next})"),
            _ => String::new(),
        };

        println!(
            "{:<6}{:<11}{:<11}{}{detail}",
            format!("#{}", row.id),
            row.status.as_str(),
            row.last_touched_relative,
            row.title,
        );
    }

    Ok(ExitCode::SUCCESS)
}

// ---------------------------------------------------------------------------
// show
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct SectionOut {
    name: String,
    content: String,
}

#[derive(Serialize)]
struct FileOut {
    path: String,
    size: u64,
}

/// `--json` shape for `mund show`. The `'a` lifetime lets it borrow from the
/// loaded project instead of copying everything.
#[derive(Serialize)]
struct ShowOut<'a> {
    id: u32,
    title: &'a str,
    status: Status,
    blocked_on: Option<&'a str>,
    tags: &'a [String],
    aliases: &'a [String],
    created: &'a str,
    last_touched: Option<String>,
    folder: String,
    sections: Vec<SectionOut>,
    next_steps: Vec<String>,
    recent_decisions: Vec<&'a Entry>,
    files: Vec<FileOut>,
    log: &'a [Entry],
    log_total: usize,
}

/// How many of each list `show` prints before summarizing the rest.
const SHOW_MAX_DECISIONS: usize = 5;
const SHOW_MAX_FILES: usize = 30;

pub fn show(query: &str, log_count: usize, json: bool) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let project = store.resolve(query)?;

    let entries = project.log_entries()?;
    let touched = project.last_touched(&entries);
    let tasks = markdown::tasks(&project.body, SECTION_NEXT);
    let open_steps: Vec<String> = tasks
        .iter()
        .filter(|t| !t.done)
        .map(|t| t.text.clone())
        .collect();
    let checked = tasks.iter().filter(|t| t.done).count();
    let files = project_files(&project);

    // The newest few decisions, printed oldest first.
    let mut decisions: Vec<&Entry> = entries
        .iter()
        .rev()
        .filter(|e| e.kind == "decision")
        .take(SHOW_MAX_DECISIONS)
        .collect();
    decisions.reverse();

    let recent = &entries[entries.len().saturating_sub(log_count)..];

    if json {
        let out = ShowOut {
            id: project.meta.id,
            title: &project.meta.title,
            status: project.meta.status,
            blocked_on: project.meta.blocked_on.as_deref(),
            tags: &project.meta.tags,
            aliases: &project.meta.aliases,
            created: &project.meta.created,
            last_touched: touched.map(|t| t.to_string()),
            folder: project.dir.display().to_string(),
            sections: markdown::sections(&project.body)
                .into_iter()
                .map(|(name, content)| SectionOut { name, content })
                .collect(),
            next_steps: open_steps,
            recent_decisions: decisions,
            files: files
                .into_iter()
                .map(|(path, size)| FileOut { path, size })
                .collect(),
            log: recent,
            log_total: entries.len(),
        };

        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(ExitCode::SUCCESS);
    }

    // Header ------------------------------------------------------------------

    let meta = &project.meta;
    println!("{} · {}", project.label(), meta.status);

    if meta.status == Status::Blocked
        && let Some(on) = &meta.blocked_on
    {
        println!("blocked on: {on}");
    }

    let mut facts = Vec::new();
    if !meta.tags.is_empty() {
        facts.push(format!("tags: {}", meta.tags.join(", ")));
    }
    if !meta.aliases.is_empty() {
        facts.push(format!("aliases: {}", meta.aliases.join(", ")));
    }
    if !meta.created.is_empty() {
        facts.push(format!("created {}", meta.created));
    }
    if let Some(t) = touched {
        facts.push(format!(
            "last touched {} ({})",
            clock::relative(t, &now),
            t.strftime("%Y-%m-%d %H:%M")
        ));
    }
    println!("{}", facts.join(" · "));
    println!("folder: {}", project.dir.display());

    // Sections, in the order they appear in project.md --------------------------

    for (name, content) in markdown::sections(&project.body) {
        println!("\n## {name}");

        if name.eq_ignore_ascii_case(SECTION_NEXT) {
            if open_steps.is_empty() {
                println!("(none)");
            }
            for (i, step) in open_steps.iter().enumerate() {
                println!("{}. {step}", i + 1);
            }
            if checked > 0 {
                println!("({checked} checked off)");
            }
        } else if content.is_empty() {
            println!("(empty)");
        } else {
            println!("{content}");
        }
    }

    // Decisions, files and history -------------------------------------------

    if !decisions.is_empty() {
        println!("\n## Recent decisions");
        for entry in &decisions {
            println!("- {}: {}", entry.stamp, first_line(&entry.body, 200));
        }
    }

    if !files.is_empty() {
        println!("\n## Files");
        for (path, size) in files.iter().take(SHOW_MAX_FILES) {
            println!("- {path} ({})", fsutil::human_size(*size));
        }
        if files.len() > SHOW_MAX_FILES {
            println!("- …and {} more", files.len() - SHOW_MAX_FILES);
        }
    }

    if !recent.is_empty() {
        println!("\n## Log (last {} of {})", recent.len(), entries.len());
        for entry in recent {
            println!("{} · {}", entry.stamp, entry.kind);
            for line in entry.body.lines() {
                // Indent the body under its heading, without trailing spaces on blank lines.
                if line.trim().is_empty() {
                    println!();
                } else {
                    println!("  {line}");
                }
            }
        }
    }

    Ok(ExitCode::SUCCESS)
}

/// Files in `notes/` and `resources/`, relative to the project folder.
fn project_files(project: &Project) -> Vec<(String, u64)> {
    let mut out = Vec::new();

    for folder in ["notes", "resources"] {
        for file in fsutil::walk_files(&project.dir.join(folder)) {
            let size = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
            out.push((fsutil::display_rel(&file, &project.dir), size));
        }
    }

    out
}

/// The first line of `text`, cut to `max` characters.
fn first_line(text: &str, max: usize) -> String {
    let line = text.lines().next().unwrap_or("");

    if line.chars().count() <= max {
        return line.to_string();
    }

    let cut: String = line.chars().take(max).collect();
    format!("{cut}…")
}

// ---------------------------------------------------------------------------
// status, log, checkpoint
// ---------------------------------------------------------------------------

pub fn status(
    query: &str,
    status: &str,
    message: Option<String>,
    on: Option<String>,
) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let mut project = store.resolve(query)?;

    let new = Status::parse(status)?;
    let old = project.meta.status;

    // `blocked` must say what it's waiting on; nothing else may.
    if new == Status::Blocked {
        match on.as_deref().map(str::trim) {
            Some(on) if !on.is_empty() => project.meta.blocked_on = Some(on.to_string()),
            _ => bail!("say what it's blocked on: --on \"legal sign-off\""),
        }
    } else {
        if on.is_some() {
            bail!("--on only applies to the blocked status");
        }
        project.meta.blocked_on = None;
    }

    if old == new && new != Status::Blocked {
        println!("{} is already {new}.", project.label());
        return Ok(ExitCode::SUCCESS);
    }

    project.meta.status = new;

    let mut body = format!("{old} → {new}");
    if new == Status::Blocked
        && let Some(on) = &project.meta.blocked_on
    {
        body.push_str(&format!(" (blocked on: {on})"));
    }
    if let Some(message) = &message {
        body.push_str(&format!("\n\n{}", message.trim()));
    }

    project.record(&now, "status", &body)?;
    println!("{} is now {new}.", project.label());

    if matches!(new, Status::Done | Status::Abandoned) && message.is_none() {
        eprintln!("tip: record why with -m \"...\" so future you knows.");
    }

    Ok(ExitCode::SUCCESS)
}

pub fn log(query: &str, message: Option<String>, kind: &str, stdin: bool) -> Result<ExitCode> {
    let kind = log::check_kind(kind)?;
    let text = input_text(message, stdin, "log entry")?;

    let store = Store::open()?;
    let now = clock::now();
    let mut project = store.resolve(query)?;

    project.record(&now, &kind, &text)?;
    println!("Logged {kind} to {}.", project.label());

    Ok(ExitCode::SUCCESS)
}

pub fn checkpoint(query: &str, text: Option<String>, stdin: bool) -> Result<ExitCode> {
    let text = input_text(text, stdin, "checkpoint")?;

    let store = Store::open()?;
    let now = clock::now();
    let mut project = store.resolve(query)?;

    // Current state is overwritten, but the log keeps every past checkpoint.
    project.body = markdown::set_section(&project.body, SECTION_STATE, &text);
    project.record(&now, "checkpoint", &text)?;

    println!(
        "Checkpoint saved for {}: Current state updated and logged.",
        project.label()
    );
    Ok(ExitCode::SUCCESS)
}

// ---------------------------------------------------------------------------
// next steps
// ---------------------------------------------------------------------------

pub fn next_list(query: &str) -> Result<ExitCode> {
    let store = Store::open()?;
    let project = store.resolve(query)?;

    let open: Vec<_> = markdown::tasks(&project.body, SECTION_NEXT)
        .into_iter()
        .filter(|t| !t.done)
        .collect();

    if open.is_empty() {
        println!("No open next steps for {}.", project.label());
        return Ok(ExitCode::SUCCESS);
    }

    println!("Next steps for {}:", project.label());
    for (i, task) in open.iter().enumerate() {
        println!("{}. {}", i + 1, task.text);
    }

    Ok(ExitCode::SUCCESS)
}

pub fn next_add(query: &str, steps: Vec<String>) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let mut project = store.resolve(query)?;

    let steps: Vec<String> = steps
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if steps.is_empty() {
        bail!("no next step given");
    }

    for step in &steps {
        project.body = markdown::append_line(&project.body, SECTION_NEXT, &format!("- [ ] {step}"));
    }

    // Adding a step isn't history worth logging; completing one is.
    project.touch(&now)?;

    println!("Added {} next step(s) to {}.", steps.len(), project.label());
    Ok(ExitCode::SUCCESS)
}

pub fn next_done(query: &str, step: &str, message: Option<String>) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let mut project = store.resolve(query)?;

    let open: Vec<_> = markdown::tasks(&project.body, SECTION_NEXT)
        .into_iter()
        .filter(|t| !t.done)
        .collect();
    let numbered = || {
        open.iter()
            .enumerate()
            .map(|(i, t)| format!("  {}. {}", i + 1, t.text))
            .collect::<Vec<_>>()
            .join("\n")
    };

    // A number picks by position; anything else matches part of the text.
    let chosen = if let Ok(n) = step.trim().parse::<usize>() {
        match n.checked_sub(1).and_then(|i| open.get(i)) {
            Some(task) => task.clone(),
            None => bail!("there's no step {n}. Open steps:\n{}", numbered()),
        }
    } else {
        let needle = step.to_lowercase();
        let matches: Vec<_> = open
            .iter()
            .filter(|t| t.text.to_lowercase().contains(&needle))
            .collect();

        match matches.as_slice() {
            [task] => (*task).clone(),
            [] => bail!("no open step matches '{step}'. Open steps:\n{}", numbered()),
            _ => bail!(
                "'{step}' matches several steps; use the number:\n{}",
                numbered()
            ),
        }
    };

    // Completed steps leave the list; the log keeps the record.
    project.body = markdown::remove_task(&project.body, chosen.line);

    let mut body = format!("Done: {}", chosen.text);
    if let Some(message) = message {
        body.push_str(&format!("\n\n{}", message.trim()));
    }
    project.record(&now, "progress", &body)?;

    println!("Checked off \"{}\" on {}.", chosen.text, project.label());
    Ok(ExitCode::SUCCESS)
}

// ---------------------------------------------------------------------------
// notes, files, links
// ---------------------------------------------------------------------------

pub fn note(
    query: &str,
    title: &str,
    text: Option<String>,
    stdin: bool,
    file: Option<String>,
    message: Option<String>,
) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let mut project = store.resolve(query)?;

    let title = title.trim();
    project::require_text(title, "the note title")?;

    let mut slug = project::slugify(title);
    if slug.is_empty() {
        slug = "note".into();
    }
    let notes_dir = project.dir.join("notes");

    let dest = match file {
        // Move an existing file in, renamed after the title.
        Some(given) => {
            let src = store.find_input(&given)?;
            if store.is_inside_projects(&src) {
                bail!("{given} is already inside a project folder");
            }

            let ext = src
                .extension()
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_else(|| "md".into());
            let dest =
                fsutil::unique_path(&notes_dir, &format!("{}-{slug}.{ext}", clock::date(&now)));
            fsutil::move_path(&src, &dest)?;
            dest
        }

        // Write the given text as a new markdown note.
        None => {
            let content = input_text(text, stdin, "note")?;
            let content = if content.starts_with("# ") {
                content
            } else {
                format!("# {title}\n\n{content}")
            };

            fs::create_dir_all(&notes_dir)?;
            let dest = fsutil::unique_path(&notes_dir, &format!("{}-{slug}.md", clock::date(&now)));
            fsutil::write_atomic(&dest, &format!("{content}\n"))?;
            dest
        }
    };

    let rel = fsutil::display_rel(&dest, &project.dir);
    let mut body = format!("Added note \"{title}\": {rel}");
    if let Some(message) = message {
        body.push_str(&format!("\n\n{}", message.trim()));
    }
    project.record(&now, "note", &body)?;

    println!("Added {rel} to {}.", project.label());
    println!("path: {}", dest.display());
    Ok(ExitCode::SUCCESS)
}

pub fn attach(
    query: &str,
    paths: Vec<String>,
    note: bool,
    resource: bool,
    message: Option<String>,
) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let mut project = store.resolve(query)?;

    let placement = match (note, resource) {
        (true, _) => Placement::Note,
        (_, true) => Placement::Resource,
        _ => Placement::Auto,
    };

    // Find every input first so nothing moves unless they all exist.
    let mut sources = Vec::new();
    for given in &paths {
        let src = store.find_input(given)?;
        if store.is_inside_projects(&src) {
            bail!("{given} is already inside a project folder");
        }
        sources.push(src);
    }

    let mut moved = Vec::new();
    for src in &sources {
        moved.push(project.attach_file(src, placement, &now)?);
    }

    let mut body = format!("Attached: {}", moved.join(", "));
    if let Some(message) = message {
        body.push_str(&format!("\n\n{}", message.trim()));
    }
    project.record(&now, "attach", &body)?;

    println!("Moved into {}:", project.label());
    for rel in &moved {
        println!("  {}", project.dir.join(rel).display());
    }
    Ok(ExitCode::SUCCESS)
}

pub fn link(
    query: &str,
    url: &str,
    title: Option<String>,
    message: Option<String>,
) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let mut project = store.resolve(query)?;

    let url = url.trim();
    project::require_text(url, "the URL")?;

    let mut line = match &title {
        Some(title) => format!("- [{}]({url})", title.trim()),
        None => format!("- <{url}>"),
    };
    if let Some(message) = &message {
        line.push_str(&format!(": {}", message.trim()));
    }

    project.body = markdown::append_line(&project.body, SECTION_RESOURCES, &line);

    let name = title.as_deref().unwrap_or(url);
    project.record(&now, "attach", &format!("Linked {name} ({url})"))?;

    println!("Linked {name} on {}.", project.label());
    Ok(ExitCode::SUCCESS)
}

// ---------------------------------------------------------------------------
// path, rename
// ---------------------------------------------------------------------------

pub fn path(query: Option<String>, inbox: bool) -> Result<ExitCode> {
    let store = Store::open()?;

    let path = if inbox {
        store.inbox_dir
    } else if let Some(query) = query {
        store.resolve(&query)?.dir
    } else {
        store.root
    };

    println!("{}", path.display());
    Ok(ExitCode::SUCCESS)
}

pub fn rename(query: &str, title: &str) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let mut project = store.resolve(query)?;

    let new_title = title.trim().to_string();
    project::require_text(&new_title, "the new title")?;
    let old_title = std::mem::replace(&mut project.meta.title, new_title.clone());

    // Keep the `# Title` heading in step with the frontmatter.
    let old_heading = format!("# {old_title}");
    let lines: Vec<String> = project
        .body
        .lines()
        .map(|line| {
            if line.trim_end() == old_heading {
                format!("# {new_title}")
            } else {
                line.to_string()
            }
        })
        .collect();
    project.body = format!("{}\n", lines.join("\n"));

    // Rename the folder to match the new slug; the number stays the same.
    let mut slug = project::slugify(&new_title);
    if slug.is_empty() {
        slug = "project".into();
    }
    let new_dir = project
        .dir
        .with_file_name(format!("{:04}-{slug}", project.meta.id));
    if new_dir != project.dir {
        if new_dir.exists() {
            bail!("{} already exists", new_dir.display());
        }
        fs::rename(&project.dir, &new_dir)?;
        project.dir = new_dir;
    }

    // Update the log's `# Log: <title>` header too.
    let log_path = project.log_path();
    if log_path.exists() {
        let text = fs::read_to_string(&log_path)?;
        let text = text.replacen(
            &format!("# Log: {old_title}"),
            &format!("# Log: {new_title}"),
            1,
        );
        fsutil::write_atomic(&log_path, &text)?;
    }

    project.record(&now, "note", &format!("Renamed from \"{old_title}\"."))?;

    println!("Renamed to {}.", project.label());
    println!("folder: {}", project.dir.display());
    Ok(ExitCode::SUCCESS)
}

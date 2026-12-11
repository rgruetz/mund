//! Inbox commands: list, route, discard, and quick capture.

use anyhow::{Result, bail};
use std::fs;
use std::process::ExitCode;

use super::input_text;
use crate::inbox::{self, Item};
use crate::store::Store;
use crate::{clock, fsutil, project};

pub fn list(json: bool) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let listing = inbox::scan(&store, &now)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&listing)?);
        return Ok(ExitCode::SUCCESS);
    }

    if listing.is_empty() {
        println!("Inbox is empty ({}).", listing.inbox);
        return Ok(ExitCode::SUCCESS);
    }

    println!("Inbox: {}", listing.inbox);

    for item in &listing.items {
        print_item(item, "");
    }

    for folder in &listing.folders {
        match &folder.routes_to {
            Some(project) => println!(
                "\n{}/ → {project} (moves there with `mund inbox route`)",
                folder.name
            ),
            None => println!(
                "\n{}/ (no project by this name; maybe a new project?)",
                folder.name
            ),
        }

        for item in &folder.items {
            print_item(item, "  ");
        }
    }

    Ok(ExitCode::SUCCESS)
}

/// `notes.md  (text, 2.1 KB, 2d ago)` plus a quoted preview for text files.
fn print_item(item: &Item, indent: &str) {
    println!(
        "{indent}{}  ({}, {}, {})",
        item.path,
        item.kind.as_str(),
        fsutil::human_size(item.size),
        item.age
    );

    if let Some(preview) = &item.preview {
        println!("{indent}    \"{preview}\"");
    }
}

pub fn route() -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let results = inbox::route(&store, &now)?;

    if results.is_empty() {
        println!("Nothing to route: no inbox subfolders are named after a project.");
        return Ok(ExitCode::SUCCESS);
    }

    // Full paths, so an agent can open each file and update the project record.
    for routed in results {
        println!("{} ← {} item(s):", routed.project, routed.moved.len());
        for rel in routed.moved {
            println!("  {}", routed.project_dir.join(rel).display());
        }
    }

    Ok(ExitCode::SUCCESS)
}

pub fn discard(items: Vec<String>) -> Result<ExitCode> {
    let store = Store::open()?;
    let now = clock::now();
    let inbox_dir = store.inbox_dir.canonicalize()?;

    // Only inbox items can be discarded; check them all before moving any.
    let mut sources = Vec::new();
    for given in &items {
        let path = store.find_input(given)?;
        let inside_inbox = path
            .canonicalize()
            .is_ok_and(|p| p.starts_with(&inbox_dir) && p != inbox_dir);

        if !inside_inbox {
            bail!("{given} isn't in the inbox; discard only works on inbox items");
        }
        sources.push((given, path));
    }

    for (given, path) in sources {
        let dest = inbox::discard(&store, &path, &now)?;
        println!("Moved {given} to {}", dest.display());
    }

    Ok(ExitCode::SUCCESS)
}

pub fn capture(text: Option<String>, stdin: bool) -> Result<ExitCode> {
    let text = input_text(text, stdin, "thought")?;
    let store = Store::open()?;
    let now = clock::now();

    // Name the file after the first few words: `2026-12-10-1542-call-travis-about.md`.
    let first_words: Vec<&str> = text.split_whitespace().take(6).collect();
    let mut slug = project::slugify(&first_words.join(" "));
    if slug.is_empty() {
        slug = "thought".into();
    }

    fs::create_dir_all(&store.inbox_dir)?;
    let name = format!("{}-{slug}.md", clock::file_stamp(&now));
    let dest = fsutil::unique_path(&store.inbox_dir, &name);
    fsutil::write_atomic(&dest, &format!("{text}\n"))?;

    println!("Captured to {}", dest.display());
    Ok(ExitCode::SUCCESS)
}

//! Setup and maintenance: init, skills, guide, doctor.

use anyhow::Result;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::config::{self, Config};
use crate::project::{self, Status};
use crate::skills;
use crate::store::{Scan, Store};

// ---------------------------------------------------------------------------
// init
// ---------------------------------------------------------------------------

pub fn init(
    root: Option<String>,
    inbox: Option<String>,
    agents: Option<Vec<String>>,
    no_skills: bool,
) -> Result<ExitCode> {
    let home = config::home()?;
    let existing = config::load_optional()?;
    let first_run = existing.is_none();

    // Start from the existing config (re-running init is safe) or the defaults.
    let mut cfg = existing.unwrap_or_else(|| Config {
        root: "~/mund".into(),
        inbox: None,
        agents: Vec::new(),
    });

    if let Some(root) = root {
        cfg.root = data_folder(&absolute(&root)?);
    }
    if let Some(inbox) = inbox {
        cfg.inbox = Some(absolute(&inbox)?);
    }

    match agents {
        Some(list) => {
            cfg.agents = list
                .iter()
                .map(|a| skills::validate_agent(a))
                .collect::<Result<_>>()?;
        }
        None if first_run => cfg.agents = skills::detect(&home),
        None => {}
    }

    config::save(&cfg)?;

    let store = Store::from_config(&cfg)?;
    fs::create_dir_all(&store.projects_dir)?;
    fs::create_dir_all(&store.inbox_dir)?;

    println!("config:   {}", config::config_path()?.display());
    println!("projects: {}", store.projects_dir.display());
    println!("inbox:    {}", store.inbox_dir.display());

    if !no_skills {
        if cfg.agents.is_empty() {
            println!(
                "\nNo agents found (~/.claude, ~/.codex, ~/.agents). Install the skill later with\n\
                 `mund skills install --agent claude,codex` or `mund skills install --dir <skills folder>`."
            );
        }

        for agent in &cfg.agents {
            let dest = skills::install(&skills::skills_root(agent, &home)?)?;
            println!("skill:    {} ({agent})", dest.display());
        }
    }

    Ok(ExitCode::SUCCESS)
}

/// The data folder for `--root`: a `mund` folder inside the one given, so the
/// data doesn't spill into a synced folder's top level. A folder already named
/// `mund` is used as is, so `--root ~/OneDrive/mund` doesn't nest twice.
fn data_folder(root: &str) -> String {
    // Collecting the components drops a trailing `/` and any `/./`.
    let path: PathBuf = Path::new(root).components().collect();

    // `file_name` is `None` for `/` or a path ending in `..`; those get nested.
    if path.file_name().is_some_and(|name| name == "mund") {
        return path.display().to_string();
    }

    path.join("mund").display().to_string()
}

/// The data folder for `--root`: a `mund` folder inside the one given, so the
/// data doesn't spill into a synced folder's top level. A folder already named
/// `mund` is used as is, so `--root ~/OneDrive/mund` doesn't nest twice.
fn data_folder(root: &str) -> String {
    // Collecting the components drops a trailing `/` and any `/./`.
    let path: PathBuf = Path::new(root).components().collect();

    // `file_name` is `None` for `/` or a path ending in `..`; those get nested.
    if path.file_name().is_some_and(|name| name == "mund") {
        return path.display().to_string();
    }

    path.join("mund").display().to_string()
}

/// Turns a relative path into an absolute one; `~/...` and absolute paths pass through.
fn absolute(path: &str) -> Result<String> {
    if path.starts_with('~') || Path::new(path).is_absolute() {
        return Ok(path.to_string());
    }

    Ok(std::env::current_dir()?.join(path).display().to_string())
}

// ---------------------------------------------------------------------------
// skills
// ---------------------------------------------------------------------------

pub fn skills_install(agents: Vec<String>, dir: Option<String>) -> Result<ExitCode> {
    // An explicit folder works for any agent that reads Agent Skills.
    if let Some(dir) = dir {
        let dest = skills::install(&config::expand(&dir)?)?;
        println!("Installed the mund skill to {}", dest.display());
        return Ok(ExitCode::SUCCESS);
    }

    let home = config::home()?;

    let agents: Vec<String> = if agents.is_empty() {
        let configured = config::load_optional()?
            .map(|c| c.agents)
            .unwrap_or_default();

        if configured.is_empty() {
            skills::detect(&home)
        } else {
            configured
        }
    } else {
        agents
            .iter()
            .map(|a| skills::validate_agent(a))
            .collect::<Result<_>>()?
    };

    if agents.is_empty() {
        anyhow::bail!(
            "no agents configured or found; use --agent claude,codex or --dir <skills folder>"
        );
    }

    for agent in agents {
        let dest = skills::install(&skills::skills_root(&agent, &home)?)?;
        println!("Installed the mund skill for {agent}: {}", dest.display());
    }

    Ok(ExitCode::SUCCESS)
}

pub fn skills_status() -> Result<ExitCode> {
    let home = config::home()?;

    for agent in skills::AGENTS {
        let root = skills::skills_root(agent, &home)?;
        let location = root.join("mund");

        let state = match skills::installed_version(&root) {
            Some(v) if v == skills::VERSION => format!("up to date ({v})"),
            Some(v) => format!(
                "outdated ({v}; this mund is {}). Run `mund skills install`.",
                skills::VERSION
            ),
            None => "not installed".to_string(),
        };

        println!("{agent:<8}{state}  {}", location.display());
    }

    Ok(ExitCode::SUCCESS)
}

// ---------------------------------------------------------------------------
// guide
// ---------------------------------------------------------------------------

pub fn guide(topic: Option<String>) -> Result<ExitCode> {
    let text = skills::guide(topic.as_deref())?;
    println!("{}", text.trim_end());

    if topic.is_none() {
        println!(
            "\n(More: `mund guide <topic>`, topics: {})",
            skills::guide_topics().join(", ")
        );
    }

    Ok(ExitCode::SUCCESS)
}

// ---------------------------------------------------------------------------
// doctor
// ---------------------------------------------------------------------------

/// Collects findings so the summary can count them.
#[derive(Default)]
struct Report {
    problems: usize,
    warnings: usize,
}

impl Report {
    fn ok(&self, message: impl AsRef<str>) {
        println!("ok       {}", message.as_ref());
    }

    fn warn(&mut self, message: impl AsRef<str>) {
        self.warnings += 1;
        println!("warning  {}", message.as_ref());
    }

    fn problem(&mut self, message: impl AsRef<str>) {
        self.problems += 1;
        println!("problem  {}", message.as_ref());
    }
}

pub fn doctor() -> Result<ExitCode> {
    let mut report = Report::default();

    let cfg = match config::load() {
        Ok(cfg) => cfg,
        Err(err) => {
            report.problem(format!("{err:#}"));
            return Ok(ExitCode::FAILURE);
        }
    };
    report.ok(format!("config at {}", config::config_path()?.display()));

    let store = Store::from_config(&cfg)?;

    for (label, dir) in [
        ("projects", &store.projects_dir),
        ("inbox", &store.inbox_dir),
    ] {
        if dir.is_dir() {
            report.ok(format!("{label} folder {}", dir.display()));
        } else {
            report.problem(format!(
                "{label} folder missing: {} (run `mund init`)",
                dir.display()
            ));
        }
    }

    // Projects ------------------------------------------------------------------

    // Destructuring pulls both fields out of the `Scan` struct at once.
    let Scan { projects, broken } = store.scan()?;

    for (path, err) in &broken {
        report.problem(format!("{}: {err:#}", path.display()));
    }

    let mut by_id: HashMap<u32, Vec<String>> = HashMap::new();
    for p in &projects {
        by_id.entry(p.meta.id).or_default().push(p.dir_name());

        let folder_id = project::parse_dir_name(&p.dir_name()).map(|(id, _)| id);
        if folder_id != Some(p.meta.id) {
            report.problem(format!(
                "{}: frontmatter says id {} but the folder number differs",
                p.dir_name(),
                p.meta.id
            ));
        }

        if p.meta.status == Status::Blocked && p.meta.blocked_on.is_none() {
            report.warn(format!(
                "{} is blocked but doesn't say on what (blocked_on)",
                p.label()
            ));
        }
    }

    let mut duplicates: Vec<_> = by_id
        .into_iter()
        .filter(|(_, dirs)| dirs.len() > 1)
        .collect();
    duplicates.sort();
    for (id, dirs) in duplicates {
        report.problem(format!(
            "id {id} is used by more than one folder: {}",
            dirs.join(", ")
        ));
    }

    let open = projects.iter().filter(|p| p.meta.status.is_open()).count();
    report.ok(format!("{} projects ({open} open)", projects.len()));

    // Leftovers from sync tools or interrupted writes -------------------------------

    for path in all_files(&store.root) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();

        if name.contains(".sync-conflict-") || name.contains("conflicted copy") {
            report.warn(format!("sync conflict copy: {}", path.display()));
        } else if name.ends_with(".mund-tmp") {
            report.warn(format!(
                "leftover temp file from an interrupted write: {}",
                path.display()
            ));
        }
    }

    // Skills --------------------------------------------------------------------

    let home = config::home()?;
    for agent in &cfg.agents {
        let root = skills::skills_root(agent, &home)?;

        match skills::installed_version(&root) {
            Some(v) if v == skills::VERSION => report.ok(format!("{agent} skill up to date ({v})")),
            Some(v) => report.warn(format!(
                "{agent} skill is {v} but mund is {}; run `mund skills install`",
                skills::VERSION
            )),
            None => report.warn(format!(
                "{agent} skill not installed; run `mund skills install`"
            )),
        }
    }

    println!(
        "\n{} problem(s), {} warning(s).",
        report.problems, report.warnings
    );

    Ok(if report.problems > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// Every file under `dir`, hidden ones included, skipping `.trash` and `.git`.
fn all_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();

    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();

        if path.is_dir() {
            if name != ".trash" && name != ".git" {
                out.extend(all_files(&path));
            }
        } else {
            out.push(path);
        }
    }

    out
}

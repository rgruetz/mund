//! The collection of projects under `<root>/projects`, plus the inbox and trash
//! locations. There's no index or database: every command scans the folder,
//! which is fast for hundreds of projects and can't go stale.

use anyhow::{Result, anyhow, bail};
use jiff::ZonedDateTime;
use std::fs;
use std::path::{Path, PathBuf};

use crate::clock;
use crate::config::{self, Config};
use crate::project::{self, Meta, Project, Status};

pub struct Store {
    pub root: PathBuf,
    pub projects_dir: PathBuf,
    pub inbox_dir: PathBuf,
}

/// The result of scanning the projects folder.
pub struct Scan {
    /// Projects that loaded, sorted by id.
    pub projects: Vec<Project>,

    /// Folders that look like projects but failed to load, with the reason.
    pub broken: Vec<(PathBuf, anyhow::Error)>,
}

/// One way of matching a query against a project (see `Store::resolve`).
/// `Box<dyn Fn>` lets closures of different shapes share one list.
type Matcher<'a> = Box<dyn Fn(&Project) -> bool + 'a>;

/// Words too common to identify a project when matching loosely.
const STOP_WORDS: &[&str] = &["the", "and", "for", "with", "project", "initiative"];

impl Store {
    /// Opens the store described by the config file.
    pub fn open() -> Result<Store> {
        Store::from_config(&config::load()?)
    }

    pub fn from_config(config: &Config) -> Result<Store> {
        let root = config.root_path()?;

        Ok(Store {
            projects_dir: root.join("projects"),
            inbox_dir: config.inbox_path()?,
            root,
        })
    }

    /// Where discarded inbox items go. Agents never delete anything.
    pub fn trash_dir(&self) -> PathBuf {
        self.root.join(".trash")
    }

    /// Loads every project, sorted by id. Folders that fail to load are
    /// returned separately so `doctor` can report them.
    pub fn scan(&self) -> Result<Scan> {
        let mut projects = Vec::new();
        let mut broken = Vec::new();

        if !self.projects_dir.exists() {
            return Ok(Scan { projects, broken });
        }

        for entry in fs::read_dir(&self.projects_dir)?.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();

            // Only `NNNN-slug` folders with a project.md are projects.
            let is_project_dir = path.is_dir()
                && project::parse_dir_name(&name).is_some()
                && path.join("project.md").exists();
            if !is_project_dir {
                continue;
            }

            match Project::load(&path) {
                Ok(project) => projects.push(project),
                Err(err) => broken.push((path, err)),
            }
        }

        projects.sort_by_key(|p| p.meta.id);
        Ok(Scan { projects, broken })
    }

    /// Loads every project, warning (on stderr) about any that can't be read.
    pub fn projects(&self) -> Result<Vec<Project>> {
        let scan = self.scan()?;

        for (path, err) in scan.broken {
            eprintln!("warning: skipping {}: {err:#}", path.display());
        }

        Ok(scan.projects)
    }

    /// The next free id: one more than the highest folder number in use.
    pub fn next_id(&self) -> Result<u32> {
        if !self.projects_dir.exists() {
            return Ok(1);
        }

        let highest = fs::read_dir(&self.projects_dir)?
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                project::parse_dir_name(&name).map(|(id, _)| id)
            })
            .max()
            .unwrap_or(0);

        Ok(highest + 1)
    }

    /// Finds a project from what a person or agent typed: `7`, `#7`, `0007`,
    /// a slug, a title, an alias, or part of one.
    ///
    /// Tries strict matches first and gets looser. When a match is ambiguous it
    /// errors with the candidates, so the agent can ask the user which one.
    pub fn resolve(&self, query: &str) -> Result<Project> {
        let mut projects = self.projects()?;
        let q = query.trim().trim_start_matches('#').trim();

        if q.is_empty() {
            bail!("no project given");
        }

        // A number is always an id.
        if q.chars().all(|c| c.is_ascii_digit()) {
            let id: u32 = q.parse()?;
            let index = projects
                .iter()
                .position(|p| p.meta.id == id)
                .ok_or_else(|| anyhow!("No project #{id}.\n{}", open_list(&projects)))?;

            return Ok(projects.swap_remove(index));
        }

        let lower = q.to_lowercase();
        let slug = project::slugify(q);
        let query_tokens = tokens(q);

        // Each tier is a test, tried in order from strict to loose.
        let tiers: Vec<Matcher> = vec![
            // 1. Exact: slug, folder name, title or alias.
            Box::new(|p: &Project| {
                p.slug() == slug
                    || p.dir_name() == q
                    || p.meta.title.to_lowercase() == lower
                    || p.meta.aliases.iter().any(|a| a.to_lowercase() == lower)
            }),
            // 2. Contains: "starlight" finds "Starlight migration".
            Box::new(|p: &Project| {
                (!slug.is_empty() && p.slug().contains(&slug))
                    || p.meta.title.to_lowercase().contains(&lower)
                    || p.meta
                        .aliases
                        .iter()
                        .any(|a| a.to_lowercase().contains(&lower))
            }),
            // 3. Shared words, open projects only: "the mund starlight thing" finds starlight.
            Box::new(|p: &Project| {
                p.meta.status.is_open() && {
                    let mine = project_tokens(p);
                    query_tokens.iter().any(|t| mine.contains(t))
                }
            }),
        ];

        for tier in &tiers {
            let matches: Vec<usize> = (0..projects.len())
                .filter(|&i| tier(&projects[i]))
                .collect();

            if matches.is_empty() {
                continue;
            }

            if matches.len() == 1 {
                return Ok(projects.swap_remove(matches[0]));
            }

            // Several matches but only one is open: that's almost certainly the one meant.
            let open: Vec<usize> = matches
                .iter()
                .copied()
                .filter(|&i| projects[i].meta.status.is_open())
                .collect();
            if open.len() == 1 {
                return Ok(projects.swap_remove(open[0]));
            }

            let candidates: Vec<String> = matches
                .iter()
                .map(|&i| format!("  {} ({})", projects[i].label(), projects[i].meta.status))
                .collect();
            bail!(
                "'{query}' matches more than one project. Use the number:\n{}",
                candidates.join("\n")
            );
        }

        bail!("No project matches '{query}'.\n{}", open_list(&projects))
    }

    /// Strict lookup used for inbox routing: id, slug, title or alias only.
    /// Loose matching would risk filing things in the wrong project.
    pub fn resolve_exact(&self, query: &str) -> Result<Option<Project>> {
        let q = query.trim().trim_start_matches('#');
        let lower = q.to_lowercase();
        let slug = project::slugify(q);

        let found = self.projects()?.into_iter().find(|p| {
            q.parse::<u32>().is_ok_and(|id| id == p.meta.id)
                || p.slug() == slug
                || p.dir_name() == q
                || p.meta.title.to_lowercase() == lower
                || p.meta.aliases.iter().any(|a| a.to_lowercase() == lower)
        });

        Ok(found)
    }

    /// Creates a new project folder with `project.md` and `log.md`.
    pub fn create(&self, new: NewProject, now: &ZonedDateTime) -> Result<Project> {
        let title = new.title.trim();
        if title.is_empty() {
            bail!("a project needs a title");
        }

        let mut slug = project::slugify(title);
        if slug.is_empty() {
            slug = "project".into();
        }

        // Agents occasionally try to create the same project twice.
        if !new.force
            && let Some(existing) = self
                .projects()?
                .into_iter()
                .find(|p| p.meta.status.is_open() && p.slug() == slug)
        {
            bail!(
                "{} already exists ({}). Pass --force to create another one anyway.",
                existing.label(),
                existing.meta.status
            );
        }

        fs::create_dir_all(&self.projects_dir)?;
        let id = self.next_id()?;
        let dir = self.projects_dir.join(format!("{id:04}-{slug}"));
        fs::create_dir(&dir)?;

        let meta = Meta {
            id,
            title: title.to_string(),
            status: new.status,
            blocked_on: None,
            tags: new.tags,
            aliases: new.aliases,
            created: clock::date(now),
            updated: clock::rfc3339(now),
            extra: Default::default(),
        };

        let mut project = Project {
            dir,
            meta,
            body: project::template(title, new.summary.as_deref()),
        };

        project.record(
            now,
            "created",
            &format!("Created with status {}.", new.status),
        )?;
        Ok(project)
    }

    /// Resolves a path the user or agent gave: relative to the current folder
    /// first, then relative to the inbox (so `kickoff.md` finds `inbox/kickoff.md`).
    pub fn find_input(&self, given: &str) -> Result<PathBuf> {
        let direct = config::expand(given)?;
        if direct.exists() {
            return Ok(direct);
        }

        let in_inbox = self.inbox_dir.join(given);
        if in_inbox.exists() {
            return Ok(in_inbox);
        }

        bail!(
            "'{given}' not found (looked in the current folder and in {})",
            self.inbox_dir.display()
        )
    }

    /// True if `path` is inside the projects folder. Moving those around by
    /// accident would corrupt a project, so commands refuse.
    pub fn is_inside_projects(&self, path: &Path) -> bool {
        match (path.canonicalize(), self.projects_dir.canonicalize()) {
            (Ok(p), Ok(base)) => p.starts_with(base),
            _ => false,
        }
    }
}

/// The inputs for `Store::create`, grouped so the call site stays readable.
pub struct NewProject {
    pub title: String,
    pub status: Status,
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
    pub summary: Option<String>,
    pub force: bool,
}

/// Meaningful words in a string, as slug tokens ("The Starlight project" → ["starlight"]).
fn tokens(s: &str) -> Vec<String> {
    project::slugify(s)
        .split('-')
        .filter(|t| t.chars().count() >= 3 && !STOP_WORDS.contains(t))
        .map(String::from)
        .collect()
}

fn project_tokens(p: &Project) -> Vec<String> {
    let mut all = tokens(&p.meta.title);
    all.extend(tokens(&p.slug()));
    for alias in &p.meta.aliases {
        all.extend(tokens(alias));
    }
    all
}

/// "Open projects: #3 Foo, #7 Bar", appended to not-found errors so the
/// agent can pick the right one without another command.
fn open_list(projects: &[Project]) -> String {
    let open: Vec<String> = projects
        .iter()
        .filter(|p| p.meta.status.is_open())
        .map(|p| format!("  {}", p.label()))
        .collect();

    if open.is_empty() {
        "There are no open projects.".into()
    } else {
        format!("Open projects:\n{}", open.join("\n"))
    }
}

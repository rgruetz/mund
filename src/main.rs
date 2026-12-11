//! mund (short for Mundaneum): an agent-first personal project tracker.
//!
//! This file defines the command line with `clap` and hands each command off
//! to a function in `cmd/`. The real work lives in the other modules.

// `mod` declares the other source files as modules of this crate.
mod clock;
mod cmd;
mod config;
mod fsutil;
mod inbox;
mod log;
mod markdown;
mod project;
mod skills;
mod store;

use clap::{Parser, Subcommand};
use std::process::ExitCode;

/// With clap's derive API, the struct fields become flags and arguments,
/// and the `///` doc comments become the `--help` text.
#[derive(Parser)]
#[command(
    name = "mund",
    version,
    about = "Agent-first personal project tracker. Plain files, a small CLI, a skill for your agent.",
    after_help = "Agents: run `mund guide` for how to use mund on the user's behalf.",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Set up config, data folders and agent skills (safe to re-run)
    Init {
        /// Where to keep your data: mund creates a `mund` folder inside it
        /// (default ~/mund). A folder already named `mund` is used as is.
        /// Put it in a synced folder to back it up.
        #[arg(long)]
        root: Option<String>,

        /// Inbox folder (default: `inbox` inside the data folder)
        #[arg(long)]
        inbox: Option<String>,

        /// Agents to install the skill for, comma-separated (claude, codex).
        /// Defaults to the agents found on this machine.
        #[arg(long, value_delimiter = ',')]
        agents: Option<Vec<String>>,

        /// Don't install agent skills
        #[arg(long)]
        no_skills: bool,

        /// Also add a short pointer to mund in each agent's global instructions
        /// (~/.claude/CLAUDE.md, ~/.codex/AGENTS.md)
        #[arg(long)]
        agent_note: bool,
    },

    /// Create a project
    New {
        title: String,

        /// exploring, active, paused, blocked, done or abandoned
        #[arg(long, default_value = "exploring")]
        status: String,

        /// Tag (repeatable)
        #[arg(long = "tag")]
        tags: Vec<String>,

        /// Another name for the project (repeatable)
        #[arg(long = "alias")]
        aliases: Vec<String>,

        /// One-paragraph summary: what it is and why it matters
        #[arg(long)]
        summary: Option<String>,

        /// Inbox items (or other paths) to move into the new project
        #[arg(long, num_args = 1..)]
        from: Vec<String>,

        /// Create even if an open project with the same name exists
        #[arg(long)]
        force: bool,
    },

    /// List projects (open ones by default)
    List {
        /// Only these statuses, comma-separated
        #[arg(long, value_delimiter = ',')]
        status: Vec<String>,

        /// Include done and abandoned projects
        #[arg(long)]
        all: bool,

        #[arg(long)]
        json: bool,
    },

    /// Everything needed to pick a project back up
    Show {
        /// Project number, name or alias
        project: String,

        /// How many recent log entries to include
        #[arg(long, default_value_t = 5)]
        log: usize,

        #[arg(long)]
        json: bool,
    },

    /// Change a project's status
    Status {
        project: String,

        /// exploring, active, paused, blocked, done or abandoned
        status: String,

        /// Why (strongly encouraged for done and abandoned)
        #[arg(short, long)]
        message: Option<String>,

        /// What it's blocked on (required for blocked)
        #[arg(long)]
        on: Option<String>,
    },

    /// Add an entry to a project's history
    Log {
        project: String,

        /// The entry text (or use --stdin)
        message: Option<String>,

        /// note, progress, decision, proposal, blocker, checkpoint
        #[arg(long, default_value = "note")]
        kind: String,

        /// Read the entry text from stdin
        #[arg(long)]
        stdin: bool,
    },

    /// Show, add or complete next steps
    Next {
        project: String,

        #[command(subcommand)]
        action: Option<NextAction>,
    },

    /// Replace a project's "Current state" (the pickup note) and log it
    Checkpoint {
        project: String,

        /// The new current state (or use --stdin)
        text: Option<String>,

        #[arg(long)]
        stdin: bool,
    },

    /// Add a dated note (meeting notes, write-ups) to a project
    Note {
        project: String,

        /// Note title; becomes part of the filename
        #[arg(long)]
        title: String,

        /// Note content (or use --stdin or --file)
        text: Option<String>,

        #[arg(long)]
        stdin: bool,

        /// Move an existing file in as the note
        #[arg(long, conflicts_with = "stdin")]
        file: Option<String>,

        /// One-line summary for the log
        #[arg(short, long)]
        message: Option<String>,
    },

    /// Move files into a project (text notes go to notes/, the rest to resources/)
    Attach {
        project: String,

        /// Files or folders; inbox-relative names work too
        #[arg(required = true)]
        paths: Vec<String>,

        /// Put everything in notes/
        #[arg(long)]
        note: bool,

        /// Put everything in resources/
        #[arg(long, conflicts_with = "note")]
        resource: bool,

        /// One-line summary for the log
        #[arg(short, long)]
        message: Option<String>,
    },

    /// Add a link to a project's Resources
    Link {
        project: String,

        url: String,

        #[arg(long)]
        title: Option<String>,

        /// Short note shown next to the link
        #[arg(short, long)]
        message: Option<String>,
    },

    /// List the inbox, or route / discard items
    Inbox {
        #[command(subcommand)]
        action: Option<InboxAction>,

        #[arg(long)]
        json: bool,
    },

    /// Drop a quick thought into the inbox
    Capture {
        /// The thought (or use --stdin)
        text: Option<String>,

        #[arg(long)]
        stdin: bool,
    },

    /// Print the data root, the inbox, or a project's folder
    Path {
        project: Option<String>,

        #[arg(long, conflicts_with = "project")]
        inbox: bool,
    },

    /// Rename a project (title and folder)
    Rename { project: String, title: String },

    /// Install or check the agent skill
    Skills {
        #[command(subcommand)]
        action: SkillsAction,
    },

    /// Print instructions for agents (topics: work, inbox, format)
    Guide { topic: Option<String> },

    /// Check the data folder for problems
    Doctor,
}

#[derive(Subcommand)]
enum NextAction {
    /// Add one or more next steps
    Add {
        #[arg(required = true)]
        steps: Vec<String>,
    },

    /// Complete a next step: its number from `mund next`, or part of its text
    Done {
        step: String,

        /// Optional note for the log
        #[arg(short, long)]
        message: Option<String>,
    },
}

#[derive(Subcommand)]
enum InboxAction {
    /// Move items in project-named subfolders (inbox/atlas/, inbox/7/) into those projects
    Route,

    /// Move items to the trash folder (nothing is deleted)
    Discard {
        #[arg(required = true)]
        items: Vec<String>,
    },
}

#[derive(Subcommand)]
enum SkillsAction {
    /// Write the skill into agents' skills folders
    Install {
        /// Agents, comma-separated (default: those in config)
        #[arg(long, value_delimiter = ',')]
        agent: Vec<String>,

        /// Install into this skills folder instead (any Agent Skills-compatible agent)
        #[arg(long, conflicts_with = "agent")]
        dir: Option<String>,
    },

    /// Show where the skill is installed and whether it's current
    Status,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    // Every command returns `anyhow::Result<ExitCode>`; errors print here.
    match run(cli.command) {
        Ok(code) => code,
        Err(err) => {
            // `{:#}` prints the whole chain of context ("reading x: permission denied").
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> anyhow::Result<ExitCode> {
    use cmd::{inbox as ib, projects as pr, setup};

    match command {
        Command::Init {
            root,
            inbox,
            agents,
            no_skills,
            agent_note,
        } => setup::init(root, inbox, agents, no_skills, agent_note),

        Command::New {
            title,
            status,
            tags,
            aliases,
            summary,
            from,
            force,
        } => pr::new(title, &status, tags, aliases, summary, from, force),

        Command::List { status, all, json } => pr::list(&status, all, json),

        Command::Show { project, log, json } => pr::show(&project, log, json),

        Command::Status {
            project,
            status,
            message,
            on,
        } => pr::status(&project, &status, message, on),

        Command::Log {
            project,
            message,
            kind,
            stdin,
        } => pr::log(&project, message, &kind, stdin),

        Command::Next { project, action } => match action {
            None => pr::next_list(&project),
            Some(NextAction::Add { steps }) => pr::next_add(&project, steps),
            Some(NextAction::Done { step, message }) => pr::next_done(&project, &step, message),
        },

        Command::Checkpoint {
            project,
            text,
            stdin,
        } => pr::checkpoint(&project, text, stdin),

        Command::Note {
            project,
            title,
            text,
            stdin,
            file,
            message,
        } => pr::note(&project, &title, text, stdin, file, message),

        Command::Attach {
            project,
            paths,
            note,
            resource,
            message,
        } => pr::attach(&project, paths, note, resource, message),

        Command::Link {
            project,
            url,
            title,
            message,
        } => pr::link(&project, &url, title, message),

        Command::Inbox { action, json } => match action {
            None => ib::list(json),
            Some(InboxAction::Route) => ib::route(),
            Some(InboxAction::Discard { items }) => ib::discard(items),
        },

        Command::Capture { text, stdin } => ib::capture(text, stdin),

        Command::Path { project, inbox } => pr::path(project, inbox),

        Command::Rename { project, title } => pr::rename(&project, &title),

        Command::Skills { action } => match action {
            SkillsAction::Install { agent, dir } => setup::skills_install(agent, dir),
            SkillsAction::Status => setup::skills_status(),
        },

        Command::Guide { topic } => setup::guide(topic),

        Command::Doctor => setup::doctor(),
    }
}

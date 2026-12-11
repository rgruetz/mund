//! End-to-end tests: run the real `mund` binary against a throwaway home folder.
//!
//! Every test gets its own temp `HOME`, so nothing touches the real
//! `~/.config`, `~/.claude` or `~/.agents`. `MUND_NOW` and `TZ` pin the clock.

use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use predicates::prelude::*;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

/// The fixed "now" for tests, in UTC.
const NOW: &str = "2026-12-10T15:42:00Z";

/// A sandbox: temp home + data folder, with `mund init` already run.
struct Sandbox {
    // Held so the temp folder lives as long as the sandbox; deleted on drop.
    _dir: TempDir,
    home: PathBuf,
    data: PathBuf,
}

impl Sandbox {
    fn new() -> Sandbox {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        fs::create_dir_all(&home).unwrap();

        // `init --root <dir>` keeps the data in `<dir>/mund`.
        let root = dir.path().to_str().unwrap().to_string();
        let data = dir.path().join("mund");

        let sandbox = Sandbox {
            _dir: dir,
            home,
            data,
        };
        sandbox.ok(&["init", "--root", &root, "--no-skills"]);
        sandbox
    }

    /// A `mund` command wired to this sandbox.
    fn mund(&self, args: &[&str]) -> Command {
        let mut cmd = cargo_bin_cmd!("mund");
        cmd.env("HOME", &self.home)
            .env_remove("MUND_CONFIG")
            .env_remove("XDG_CONFIG_HOME")
            .env("TZ", "UTC")
            .env("MUND_NOW", NOW)
            .args(args);
        cmd
    }

    /// Runs a command that must succeed and returns its stdout.
    fn ok(&self, args: &[&str]) -> String {
        let output = self.mund(args).output().unwrap();
        assert!(
            output.status.success(),
            "mund {args:?} failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    /// Runs a command that must fail and returns its stderr.
    fn err(&self, args: &[&str]) -> String {
        let output = self.mund(args).output().unwrap();
        assert!(
            !output.status.success(),
            "mund {args:?} unexpectedly succeeded"
        );
        String::from_utf8(output.stderr).unwrap()
    }

    fn project_dir(&self, folder: &str) -> PathBuf {
        self.data.join("projects").join(folder)
    }

    fn read(&self, folder: &str, file: &str) -> String {
        fs::read_to_string(self.project_dir(folder).join(file)).unwrap()
    }

    fn inbox(&self) -> PathBuf {
        self.data.join("inbox")
    }
}

// ---------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------

#[test]
fn init_defaults_to_home_mund_and_is_rerunnable() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    fs::create_dir_all(home.join(".claude")).unwrap();

    let run = |args: &[&str]| {
        cargo_bin_cmd!("mund")
            .env("HOME", &home)
            .env_remove("MUND_CONFIG")
            .env_remove("XDG_CONFIG_HOME")
            .args(args)
            .assert()
            .success();
    };

    run(&["init"]);
    run(&["init"]);

    assert!(home.join("mund/projects").is_dir());
    assert!(home.join("mund/inbox").is_dir());

    // The config keeps `~` so it stays readable, and detected Claude Code.
    let config = fs::read_to_string(home.join(".config/mund/config.yaml")).unwrap();
    assert!(config.contains("root: ~/mund"));
    assert!(config.contains("- claude"));

    // The skill was installed with the binary's version stamped in.
    let skill = fs::read_to_string(home.join(".claude/skills/mund/SKILL.md")).unwrap();
    assert!(skill.contains(&format!("version: \"{}\"", env!("CARGO_PKG_VERSION"))));
}

#[test]
fn init_nests_data_in_a_mund_folder() {
    let sb = Sandbox::new();
    let synced = sb.home.join("OneDrive");

    // The data goes in a `mund` folder, not straight into the folder given.
    sb.ok(&["init", "--root", synced.to_str().unwrap(), "--no-skills"]);
    assert!(synced.join("mund/projects").is_dir());
    assert!(synced.join("mund/inbox").is_dir());
    assert!(!synced.join("projects").exists());

    let config = fs::read_to_string(sb.home.join(".config/mund/config.yaml")).unwrap();
    assert!(config.contains("OneDrive/mund\n"));

    // A folder already named `mund` is used as is, trailing slash or not.
    let named = sb.home.join("Sync/mund");
    sb.ok(&[
        "init",
        "--root",
        &format!("{}/", named.display()),
        "--no-skills",
    ]);
    assert!(named.join("projects").is_dir());
    assert!(!named.join("mund").exists());
    assert_eq!(sb.ok(&["path"]).trim(), named.to_str().unwrap());
}

#[test]
fn commands_explain_missing_setup() {
    let dir = tempfile::tempdir().unwrap();

    cargo_bin_cmd!("mund")
        .env("HOME", dir.path())
        .env_remove("MUND_CONFIG")
        .env_remove("XDG_CONFIG_HOME")
        .args(["list"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("mund init"));
}

#[test]
fn skills_install_for_codex_and_custom_dir() {
    let sb = Sandbox::new();

    sb.ok(&["skills", "install", "--agent", "codex"]);
    assert!(sb.home.join(".agents/skills/mund/SKILL.md").exists());
    assert!(
        sb.home
            .join(".agents/skills/mund/references/work.md")
            .exists()
    );

    let custom = sb.home.join("elsewhere");
    sb.ok(&["skills", "install", "--dir", custom.to_str().unwrap()]);
    assert!(custom.join("mund/SKILL.md").exists());

    // A folder named `mund` that isn't ours is left alone.
    let foreign = sb.home.join("foreign");
    fs::create_dir_all(foreign.join("mund")).unwrap();
    fs::write(foreign.join("mund/notes.txt"), "mine").unwrap();
    let stderr = sb.err(&["skills", "install", "--dir", foreign.to_str().unwrap()]);
    assert!(stderr.contains("doesn't look like a mund skill"));
}

#[test]
fn agent_note_is_added_once() {
    let sb = Sandbox::new();
    fs::create_dir_all(sb.home.join(".claude")).unwrap();
    fs::write(sb.home.join(".claude/CLAUDE.md"), "# Mine\n").unwrap();

    sb.ok(&["init", "--agents", "claude", "--agent-note", "--no-skills"]);
    sb.ok(&["init", "--agent-note", "--no-skills"]);

    let text = fs::read_to_string(sb.home.join(".claude/CLAUDE.md")).unwrap();
    assert!(text.starts_with("# Mine\n"));
    assert_eq!(text.matches("<!-- mund:start -->").count(), 1);
}

#[test]
fn guide_prints_skill_without_frontmatter() {
    let sb = Sandbox::new();

    let out = sb.ok(&["guide"]);
    assert!(out.starts_with("# mund"));
    assert!(!out.contains("description:"));

    assert!(sb.ok(&["guide", "work"]).contains("Being a partner"));
    assert!(sb.err(&["guide", "nope"]).contains("Topics:"));
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

#[test]
fn new_list_show() {
    let sb = Sandbox::new();

    let out = sb.ok(&[
        "new",
        "Atlas migration",
        "--alias",
        "atlas",
        "--tag",
        "work",
        "--status",
        "active",
        "--summary",
        "Move off the legacy CMS.",
    ]);
    assert!(out.contains("Created #1 Atlas migration (active)"));

    let project = sb.read("0001-atlas-migration", "project.md");
    assert!(project.starts_with("---\nid: 1\ntitle: Atlas migration\nstatus: active\n"));
    assert!(project.contains("## Summary\n\nMove off the legacy CMS.\n"));
    for section in [
        "## Current state",
        "## Open questions",
        "## Next steps",
        "## Resources",
    ] {
        assert!(project.contains(section), "missing {section}");
    }

    let log = sb.read("0001-atlas-migration", "log.md");
    assert!(log.contains("## 2026-12-10 15:42 · created"));

    sb.ok(&["new", "Garden shed"]);
    let list = sb.ok(&["list"]);
    let lines: Vec<&str> = list.lines().collect();
    assert!(lines[0].starts_with("#1") && lines[0].contains("active"));
    assert!(lines[1].starts_with("#2") && lines[1].contains("exploring"));

    let show = sb.ok(&["show", "atlas"]);
    assert!(show.starts_with("#1 Atlas migration · active"));
    assert!(show.contains("aliases: atlas"));
    assert!(show.contains("## Open questions\n(empty)"));
}

#[test]
fn duplicate_titles_need_force() {
    let sb = Sandbox::new();

    sb.ok(&["new", "Atlas"]);
    assert!(sb.err(&["new", "atlas"]).contains("--force"));
    sb.ok(&["new", "atlas", "--force"]);
    assert!(sb.project_dir("0002-atlas").exists());
}

#[test]
fn resolving_projects() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Atlas migration", "--alias", "atlas"]);
    sb.ok(&["new", "Atlas notes"]);
    sb.ok(&["new", "Garden shed"]);

    // Numbers, exact aliases and partial titles.
    assert!(sb.ok(&["path", "#2"]).trim().ends_with("0002-atlas-notes"));
    assert!(
        sb.ok(&["path", "0003"])
            .trim()
            .ends_with("0003-garden-shed")
    );
    assert!(
        sb.ok(&["path", "atlas"])
            .trim()
            .ends_with("0001-atlas-migration")
    );
    assert!(
        sb.ok(&["path", "shed"])
            .trim()
            .ends_with("0003-garden-shed")
    );

    // Loose wording still finds a unique open project.
    assert!(
        sb.ok(&["path", "the garden project"])
            .trim()
            .ends_with("0003-garden-shed")
    );

    // Ambiguous: list the candidates instead of guessing.
    let stderr = sb.err(&["path", "atl"]);
    assert!(stderr.contains("more than one project"));
    assert!(stderr.contains("#1 Atlas migration") && stderr.contains("#2 Atlas notes"));

    // Unknown: show what's open.
    let stderr = sb.err(&["path", "zebra"]);
    assert!(stderr.contains("No project matches") && stderr.contains("#3 Garden shed"));

    // An ambiguity is settled when only one candidate is still open.
    sb.ok(&["status", "2", "done", "-m", "merged into #1"]);
    assert!(
        sb.ok(&["path", "atl"])
            .trim()
            .ends_with("0001-atlas-migration")
    );
}

#[test]
fn status_changes() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Shed"]);

    assert!(sb.err(&["status", "shed", "blocked"]).contains("--on"));
    assert!(
        sb.err(&["status", "shed", "someday"])
            .contains("unknown status")
    );

    sb.ok(&[
        "status",
        "shed",
        "blocked",
        "--on",
        "permit",
        "-m",
        "County is slow.",
    ]);
    let project = sb.read("0001-shed", "project.md");
    assert!(project.contains("status: blocked") && project.contains("blocked_on: permit"));
    assert!(sb.ok(&["list"]).contains("(blocked on: permit)"));

    // Leaving blocked clears blocked_on.
    sb.ok(&["status", "shed", "active"]);
    assert!(!sb.read("0001-shed", "project.md").contains("blocked_on"));

    let log = sb.read("0001-shed", "log.md");
    assert!(log.contains("exploring → blocked (blocked on: permit)\n\nCounty is slow."));
    assert!(log.contains("blocked → active"));

    // Done projects drop out of the default list.
    sb.ok(&["status", "shed", "done", "-m", "Built it."]);
    assert!(sb.ok(&["list"]).contains("No open projects"));
    assert!(sb.ok(&["list", "--all"]).contains("Shed"));
    assert!(sb.ok(&["list", "--status", "done"]).contains("Shed"));
}

#[test]
fn log_kinds_and_stdin() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Atlas"]);

    sb.ok(&[
        "log",
        "atlas",
        "--kind",
        "decision",
        "Self-host. Managed ruled out on cost.",
    ]);
    sb.mund(&["log", "atlas", "--kind", "proposal", "--stdin"])
        .write_stdin("Travis suggests a CDN.\n\nSecond paragraph.")
        .assert()
        .success();

    assert!(
        sb.err(&["log", "atlas", "--kind", "vibes", "x"])
            .contains("unknown log kind")
    );
    assert!(sb.err(&["log", "atlas"]).contains("--stdin"));

    let log = sb.read("0001-atlas", "log.md");
    assert!(log.contains("## 2026-12-10 15:42 · decision\nSelf-host."));
    assert!(log.contains("· proposal\nTravis suggests a CDN.\n\nSecond paragraph.\n"));

    let show = sb.ok(&["show", "atlas"]);
    assert!(show.contains("## Recent decisions\n- 2026-12-10 15:42: Self-host."));
}

#[test]
fn next_steps() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Atlas"]);

    sb.ok(&[
        "next",
        "atlas",
        "add",
        "Compare hosting",
        "Ask Dana about DNS",
        "Draft cutover plan",
    ]);
    assert!(sb.ok(&["next", "atlas"]).contains("2. Ask Dana about DNS"));

    // Complete by number, then by text.
    sb.ok(&["next", "atlas", "done", "2", "-m", "TTL is 5 min"]);
    sb.ok(&["next", "atlas", "done", "cutover"]);

    let project = sb.read("0001-atlas", "project.md");
    assert!(project.contains("- [ ] Compare hosting"));
    assert!(!project.contains("Dana") && !project.contains("cutover"));

    let log = sb.read("0001-atlas", "log.md");
    assert!(log.contains("· progress\nDone: Ask Dana about DNS\n\nTTL is 5 min"));

    assert!(
        sb.err(&["next", "atlas", "done", "9"])
            .contains("no step 9")
    );
    assert!(
        sb.err(&["next", "atlas", "done", "zzz"])
            .contains("no open step")
    );

    sb.ok(&["next", "atlas", "add", "Compare costs"]);
    assert!(
        sb.err(&["next", "atlas", "done", "compare"])
            .contains("several steps")
    );

    // The first open step shows up in the list.
    assert!(sb.ok(&["list"]).contains("(next: Compare hosting)"));
}

#[test]
fn checkpoint_replaces_only_current_state() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Atlas", "--summary", "Keep me."]);
    sb.ok(&["next", "atlas", "add", "Keep me too"]);

    sb.mund(&["checkpoint", "atlas", "--stdin"])
        .write_stdin("First state.")
        .assert()
        .success();
    sb.ok(&["checkpoint", "atlas", "Second state.\n\nWith detail."]);

    let project = sb.read("0001-atlas", "project.md");
    assert!(
        project.contains("## Current state\n\nSecond state.\n\nWith detail.\n\n## Open questions")
    );
    assert!(!project.contains("First state."));
    assert!(project.contains("Keep me.") && project.contains("- [ ] Keep me too"));

    // Every checkpoint stays in the log.
    let log = sb.read("0001-atlas", "log.md");
    assert!(
        log.contains("· checkpoint\nFirst state.") && log.contains("· checkpoint\nSecond state.")
    );
}

#[test]
fn hand_edits_survive_cli_writes() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Atlas"]);

    // A person adds a frontmatter key and some prose.
    let path = sb.project_dir("0001-atlas").join("project.md");
    let text = fs::read_to_string(&path).unwrap();
    let text = text.replacen("status: exploring\n", "status: Active\ncolor: blue\n", 1);
    let text = text.replacen(
        "## Open questions\n",
        "## Open questions\n\n- Is DNS ready?\n",
        1,
    );
    fs::write(&path, text).unwrap();

    sb.ok(&["status", "atlas", "paused"]);

    let project = sb.read("0001-atlas", "project.md");
    assert!(project.contains("color: blue"));
    assert!(project.contains("status: paused"));
    assert!(project.contains("- Is DNS ready?"));
}

#[test]
fn notes_attachments_and_links() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Atlas"]);

    sb.mund(&[
        "note",
        "atlas",
        "--title",
        "Kickoff with Travis",
        "--stdin",
        "-m",
        "Agreed on Jan window",
    ])
    .write_stdin("Agreed on a January cutover.")
    .assert()
    .success();
    let note = sb.read("0001-atlas", "notes/2026-12-10-kickoff-with-travis.md");
    assert_eq!(
        note,
        "# Kickoff with Travis\n\nAgreed on a January cutover.\n"
    );

    // Attach by inbox-relative name; text goes to notes/, the rest to resources/.
    fs::write(sb.inbox().join("Vendor Call.md"), "Quote: $200/mo").unwrap();
    fs::write(sb.inbox().join("diagram.png"), "png").unwrap();
    sb.ok(&["attach", "atlas", "Vendor Call.md", "diagram.png"]);
    assert!(
        sb.project_dir("0001-atlas")
            .join("notes/2026-12-10-vendor-call.md")
            .exists()
    );
    assert!(
        sb.project_dir("0001-atlas")
            .join("resources/diagram.png")
            .exists()
    );
    assert!(!sb.inbox().join("diagram.png").exists());

    // Name collisions get a numeric suffix rather than overwriting.
    fs::write(sb.inbox().join("diagram.png"), "png v2").unwrap();
    sb.ok(&["attach", "atlas", "diagram.png"]);
    assert!(
        sb.project_dir("0001-atlas")
            .join("resources/diagram-2.png")
            .exists()
    );

    // Nothing moves if any path is missing.
    fs::write(sb.inbox().join("keep.pdf"), "pdf").unwrap();
    assert!(
        sb.err(&["attach", "atlas", "keep.pdf", "missing.pdf"])
            .contains("not found")
    );
    assert!(sb.inbox().join("keep.pdf").exists());

    sb.ok(&[
        "link",
        "atlas",
        "https://example.com/doc",
        "--title",
        "Design doc",
        "-m",
        "v2",
    ]);
    let project = sb.read("0001-atlas", "project.md");
    assert!(project.contains("## Resources\n\n- [Design doc](https://example.com/doc): v2\n"));

    let show = sb.ok(&["show", "atlas"]);
    assert!(show.contains("- resources/diagram-2.png (6 B)"));
    assert!(show.contains("- notes/2026-12-10-kickoff-with-travis.md"));
}

#[test]
fn inbox_listing_routing_and_discard() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Atlas migration", "--alias", "atlas"]);
    assert!(sb.ok(&["inbox"]).contains("Inbox is empty"));

    let inbox = sb.inbox();
    fs::create_dir_all(inbox.join("atlas/sub")).unwrap();
    fs::create_dir_all(inbox.join("house-reno")).unwrap();
    fs::write(inbox.join("atlas/vendor.md"), "Vendor can host for $200/mo").unwrap();
    fs::write(inbox.join("atlas/sub/shot.png"), "png").unwrap();
    fs::write(inbox.join("atlas/.DS_Store"), "junk").unwrap();
    fs::write(inbox.join("house-reno/quote.txt"), "Kitchen quote").unwrap();
    sb.ok(&["capture", "Ask Travis about the CDN budget"]);

    let listing = sb.ok(&["inbox"]);
    assert!(listing.contains("2026-12-10-1542-ask-travis-about-the-cdn-budget.md  (text"));
    assert!(listing.contains("\"Ask Travis about the CDN budget\""));
    assert!(listing.contains("atlas/ → #1 Atlas migration"));
    assert!(listing.contains("house-reno/ (no project by this name"));

    let routed = sb.ok(&["inbox", "route"]);
    assert!(routed.contains("#1 Atlas migration ← 2 item(s)"));
    assert!(
        !inbox.join("atlas").exists(),
        "routed folder should be removed"
    );
    assert!(
        sb.project_dir("0001-atlas-migration")
            .join("resources/shot.png")
            .exists()
    );
    assert!(
        sb.read("0001-atlas-migration", "log.md")
            .contains("Filed from inbox/atlas/:")
    );

    // Discard moves to .trash, and only for inbox items.
    sb.ok(&["inbox", "discard", "house-reno"]);
    assert!(
        sb.data
            .join(".trash/2026-12-10/house-reno/quote.txt")
            .exists()
    );
    let outside = sb.home.join("outside.txt");
    fs::write(&outside, "x").unwrap();
    assert!(
        sb.err(&["inbox", "discard", outside.to_str().unwrap()])
            .contains("isn't in the inbox")
    );

    // JSON output parses.
    let json: serde_json::Value = serde_json::from_str(&sb.ok(&["inbox", "--json"])).unwrap();
    assert_eq!(json["items"].as_array().unwrap().len(), 1);
}

#[test]
fn new_project_from_inbox_items() {
    let sb = Sandbox::new();
    fs::write(
        sb.inbox().join("idea.md"),
        "A newsletter for the garden club",
    )
    .unwrap();

    // A typo means nothing gets created.
    assert!(
        sb.err(&["new", "Newsletter", "--from", "idea.md", "nope.md"])
            .contains("not found")
    );
    assert!(!sb.project_dir("0001-newsletter").exists());

    sb.ok(&["new", "Newsletter", "--from", "idea.md"]);
    assert!(
        sb.project_dir("0001-newsletter")
            .join("notes/2026-12-10-idea.md")
            .exists()
    );
}

#[test]
fn last_touched_is_relative_to_now() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Atlas"]);

    let later = sb
        .mund(&["list"])
        .env("MUND_NOW", "2026-12-24T09:00:00Z")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&later.stdout).contains("2w ago"));
}

#[test]
fn rename_moves_folder_and_headings() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Shed"]);
    sb.ok(&["rename", "shed", "Backyard shed build"]);

    let folder = "0001-backyard-shed-build";
    assert!(!sb.project_dir("0001-shed").exists());

    let project = sb.read(folder, "project.md");
    assert!(
        project.contains("title: Backyard shed build")
            && project.contains("\n# Backyard shed build\n")
    );

    let log = sb.read(folder, "log.md");
    assert!(log.starts_with("# Log: Backyard shed build"));
    assert!(log.contains("Renamed from \"Shed\"."));
}

#[test]
fn doctor_finds_problems() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Atlas"]);
    sb.ok(&["doctor"]);

    // Copy a project so two folders claim id 1, and leave a sync-conflict file.
    let src = sb.project_dir("0001-atlas");
    let copy = sb.project_dir("0001-atlas-copy");
    fs::create_dir_all(&copy).unwrap();
    fs::copy(src.join("project.md"), copy.join("project.md")).unwrap();
    fs::write(src.join("log.sync-conflict-20261210-ABC.md"), "x").unwrap();

    sb.mund(&["doctor"])
        .assert()
        .failure()
        .stdout(predicate::str::contains(
            "id 1 is used by more than one folder",
        ))
        .stdout(predicate::str::contains("sync conflict copy"));
}

#[test]
fn json_output_parses() {
    let sb = Sandbox::new();
    sb.ok(&["new", "Atlas", "--status", "active"]);
    sb.ok(&["log", "atlas", "--kind", "decision", "Go."]);

    let list: serde_json::Value = serde_json::from_str(&sb.ok(&["list", "--json"])).unwrap();
    assert_eq!(list[0]["title"], "Atlas");
    assert_eq!(list[0]["status"], "active");

    let show: serde_json::Value = serde_json::from_str(&sb.ok(&["show", "1", "--json"])).unwrap();
    assert_eq!(show["recent_decisions"][0]["body"], "Go.");
    assert_eq!(show["log_total"], 2);
}

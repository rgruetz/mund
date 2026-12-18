# mund

**mund** is a personal project tracker built to be used through an AI agent.

It's named after the [Mundaneum](https://en.wikipedia.org/wiki/Mundaneum), Paul Otlet and Henri La Fontaine's early-1900s effort to gather the world's knowledge onto millions of index cards, sometimes called a paper Google. mund does the same on a smaller scale: it gathers up and keeps everything about the projects and initiatives you juggle, so you can set one down for weeks and pick it back up in a minute.

You mostly talk to your agent, not to mund:

- "Where am I at with the Starlight project?"
- "What projects do I have open?"
- "Log to the Starlight project: Travis thinks we should self-host."
- "Add these meeting notes to the Starlight project."
- "Start tracking a project for the garden club newsletter."
- "Pick up the Starlight project where I left off." (the agent becomes a thinking partner)
- "Update the mund project for this." (mid-task, like a coding session)
- "Triage my mund inbox."
- "I'm setting the Starlight project down for a while."

Saying "mund" always works, and helps when a project shares its name with the context (directory, repository, etc.) you're in.

mund works on request. Your agent doesn't check or update it on its own while you're doing other work, so a coding session stays a coding session until you ask.

## How it works

mund has three parts:

1. **Plain files.** Each project is a folder holding a markdown file with YAML frontmatter, an append-only history log, and its notes and attachments. Everything is readable and editable without mund or AI. There's no database.
2. **A small CLI (`mund`).** It does the repeatable, structured work: IDs, status changes, history entries, moving files, listing and summarizing. Agents call it, so the format stays consistent and token use stays low.
3. **An agent skill.** It tells your agent how to use mund. When you ask, the agent records what happened faithfully: decisions, proposals, progress, blockers and next steps. In a working session you start, it acts as a candid partner: it challenges assumptions and helps you make vague next steps concrete, but it only records the next steps you state or agree to. The skill uses the open [Agent Skills](https://agentskills.io) format, so it works with Claude Code, Codex and other compatible agents.

The skill decides; the CLI writes.

## Install

mund supports macOS and Linux, on both Intel/AMD and ARM. It's a single binary, and the agent skill is compiled into it, so there's nothing else to copy.

```sh
curl --proto '=https' --tlsv1.2 -fsSL https://github.com/rgruetz/mund/releases/latest/download/install.sh | sh
```

The [installer](install.sh) is short. It:

- works out which build fits your machine;
- downloads that build from this repo's GitHub release and verifies its SHA-256 checksum;
- copies the single `mund` binary into `~/.local/bin`.

It never uses `sudo` and never edits your shell profile; if `~/.local/bin` isn't on your `PATH`, it tells you what to add. Run the same command to upgrade. If mund is already set up, upgrading also refreshes the agent skill.

Prefer to read it before running it:

```sh
curl --proto '=https' --tlsv1.2 -fsSLO https://github.com/rgruetz/mund/releases/latest/download/install.sh
less install.sh
sh install.sh
```

Installer settings:

- `MUND_VERSION=v0.2.0` installs a specific release.
- `MUND_INSTALL_DIR=~/bin` installs somewhere other than `~/.local/bin`.

For example: `curl … | MUND_VERSION=v0.2.0 sh`

### Manual download

Every [release](https://github.com/rgruetz/mund/releases) has a `mund-<platform>.tar.gz` for each platform, with a `.sha256` checksum next to it. For example, on an Apple Silicon Mac:

```sh
shasum -a 256 -c mund-aarch64-apple-darwin.tar.gz.sha256     # Linux: sha256sum -c
tar -xzf mund-aarch64-apple-darwin.tar.gz
mv mund-aarch64-apple-darwin/mund ~/.local/bin/
```

Release builds are also signed with [GitHub artifact attestations](https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations). This proves a file was built by this repo's release workflow and hasn't been changed since. With the [GitHub CLI](https://cli.github.com):

```sh
gh attestation verify mund-aarch64-apple-darwin.tar.gz --repo rgruetz/mund
```

### From source

With Rust 1.88 or newer:

```sh
cargo install --path . --locked
```

That puts `mund` in `~/.cargo/bin`. `--locked` builds with the exact dependency versions in `Cargo.lock`, the ones mund was tested with. To update after pulling changes, run the same command again (add `--force` if cargo says mund is already installed), then `mund skills install` to refresh the skill for your agents.

## Set up

```sh
mund init --root ~/OneDrive
```

This:

- writes the config to `~/.config/mund/config.yaml`;
- creates a `mund` data folder inside the one you give (`~/OneDrive/mund`), with `projects/` and `inbox/` in it. Without `--root` it's `~/mund`, and a folder already named `mund` is used as is;
- installs the skill for each agent it finds: Claude Code (`~/.claude/skills/mund`) and Codex or other Agent Skills clients (`~/.agents/skills/mund`).

Put the data inside a synced folder (OneDrive, Syncthing, Dropbox) and your projects are backed up and available on your other machines. Run `mund init` once on each machine.

Options:

- `--agents claude,codex` chooses which agents get the skill.
- After upgrading mund, run `mund skills install` to refresh the skill. `mund skills status` shows what's installed.

For an agent that can run shell commands but doesn't support skills, point it at `mund guide`. It prints the same instructions.

## Your data

```text
mund/                 the data folder (~/mund by default)
  projects/
    0007-starlight-migration/
      project.md      what it is, where it stands, open questions, next steps, resources
      log.md          append-only history, newest last
      notes/          dated notes: 2026-12-10-kickoff-with-travis.md
      resources/      attached files: images, PDFs, docs
  inbox/              dump anything here
  .trash/             discarded inbox items (mund never deletes anything)
```

`project.md` looks like this:

```markdown
---
id: 7
title: Starlight migration
status: active
tags:
- work
aliases:
- starlight
created: 2026-11-02
updated: 2026-12-10T15:42:07-06:00
---

# Starlight migration

## Summary

Move the publication off the legacy CMS.

## Current state

Hosting is the open decision. Cutover plan drafted; waiting on DNS details.

## Open questions

- Self-host or managed? Travis recommends self-hosting (Dec 10).

## Next steps

- [ ] Compare cost and ops load for two hosting options

## Resources

- [Design doc](https://example.com/doc)
```

and `log.md` like this:

```markdown
## 2026-12-10 15:42 · proposal
Talked with Travis: he recommends self-hosting the publication.

## 2026-12-11 09:10 · decision
Going with self-hosting. Managed hosting ruled out: cost at our volume.
```

**Statuses:** `exploring`, `active`, `paused` (set down on purpose), `blocked` (waiting on something external, recorded in `blocked_on`), `done`, `abandoned`. The first four count as open.

**IDs:** projects are numbered in creation order (`#7`, folder `0007-…`). You'll usually refer to them by name or alias, and mund resolves it.

**The inbox:** drop anything into it, such as notes, screenshots, PDFs or quick thoughts (`mund capture "..."`). Ask your agent to triage it and each item gets filed into the right project, or proposed as a new one. A subfolder named after a project (`inbox/starlight/` or `inbox/7/`) is filed there automatically.

## CLI reference

| Command | What it does |
|---|---|
| `mund init` | Set up config, folders and agent skills |
| `mund new "Title"` | Create a project (`--summary`, `--alias`, `--tag`, `--status`, `--from <inbox items>`) |
| `mund list` | Open projects with status, last touched and next step (`--all`, `--status`, `--json`) |
| `mund show <project>` | Everything needed to pick a project back up (`--json`) |
| `mund status <project> <status>` | Change status (`-m why`, `--on what` for blocked) |
| `mund log <project> "text"` | Add a history entry (`--kind decision`, `--stdin`) |
| `mund next <project> [add … \| done …]` | List, add or complete next steps |
| `mund checkpoint <project>` | Replace "Current state" with a fresh pickup note |
| `mund note <project> --title T` | Add a dated note (`--stdin` or `--file`) |
| `mund attach <project> <paths…>` | Move files in |
| `mund link <project> <url>` | Add a link |
| `mund inbox` | List the inbox (`route`, `discard`) |
| `mund capture "text"` | Drop a thought into the inbox |
| `mund path [project]` | Print a folder path |
| `mund rename <project> "Title"` | Rename a project |
| `mund skills install \| status` | Manage the agent skill |
| `mund guide [topic]` | Print the agent instructions |
| `mund doctor` | Check for problems: bad files, duplicate IDs, sync conflicts |

Run `mund <command> --help` for details.

## Development

```sh
cargo build
cargo test                                  # unit + end-to-end tests
cargo clippy --all-targets -- -D warnings
cargo fmt
```

| Path | Contents |
|---|---|
| `src/main.rs` | CLI definition (clap) |
| `src/cmd/` | One function per command |
| `src/project.rs` | Project folders, frontmatter, statuses |
| `src/store.rs` | Finding and creating projects; name resolution |
| `src/log.rs` | `log.md` parsing and appending |
| `src/markdown.rs` | Frontmatter and `## Section` helpers |
| `src/inbox.rs` | Inbox listing, routing, discarding |
| `src/skills.rs` | Embedding and installing the agent skill |
| `skills/mund/` | The agent skill itself (compiled into the binary) |
| `tests/cli.rs` | End-to-end tests against a temporary home folder |
| `install.sh` | The one-line installer (shipped with each release) |
| `.github/workflows/` | CI (`ci.yml`) and releases (`release.yml`) |

Agents working on this repo: see [AGENTS.md](AGENTS.md).

### Developing on a machine where you also use mund

You can use mund day to day on the machine you develop it on. Some things to know:

- **Install mund with the one-line installer, not `cargo install`.** That gives you a single `mund` on your `PATH`, the same build your users get. If you ran `cargo install --path .` earlier, remove that copy with `cargo uninstall mund`. Otherwise whichever of `~/.local/bin` and `~/.cargo/bin` comes first on your `PATH` silently wins.
- **Tests never see your real setup.** `cargo test` runs every command against a temporary home folder.
- **Dev builds share your real config and data.** `cargo run -- …` and `target/debug/mund …` read `~/.config/mund/config.yaml`, just like the installed `mund`. They show and change your real projects, which is handy for trying a change on real data. Watch out for `init` and `skills install` from a dev build: they overwrite the skill your agents use. Run `mund skills install` with the installed release to put it back.
- **To keep a dev build away from your real setup,** point it at a throwaway config:

  ```sh
  export MUND_CONFIG=/tmp/mund-dev/config.yaml
  cargo run -- init --root /tmp/mund-dev --no-skills       # data in /tmp/mund-dev/mund
  cargo run -- new "Try something"
  cargo run -- skills install --dir /tmp/mund-dev/skills   # inspect a skill change without installing it
  unset MUND_CONFIG
  ```

  Use `MUND_CONFIG` rather than a fake `HOME`. Cargo and rustup keep their files under `HOME`, so changing it breaks `cargo run`. Keep `--no-skills` on `init`: without it, even a sandboxed `init` installs the dev skill into your real `~/.claude`.
- **Your agents use the installed skill everywhere,** including in sessions where you're working on mund itself.
  - Changes in `skills/mund/` only reach your agents once you install a build that contains them, either from a dev build or with the next release.
  - If you track mund itself as a project in mund, nothing gets recorded there while you develop unless you ask.
- **Versions don't tell builds apart.** A dev build reports the last release's version until release-please bumps it, so `mund skills status` shows a skill installed from a dev build as "up to date".

### Releases

Releases are automated with [release-please](https://github.com/googleapis/release-please) and GitHub Actions, driven by [Conventional Commit](https://www.conventionalcommits.org) messages:

- `feat: …` is a new feature and bumps the minor version (0.1.0 → 0.2.0).
- `fix: …` is a bug fix and bumps the patch version (0.1.0 → 0.1.1).
- `docs:`, `chore:`, `ci:`, `refactor:`, `test:` don't trigger a release on their own.
- A `!` (`feat!: …`) or a `BREAKING CHANGE:` footer marks a breaking change. Before 1.0 that bumps the minor version.

After each push to `main`, release-please keeps a release PR open with the next version and an updated `CHANGELOG.md`. Merging it tags the release and publishes it on GitHub. The workflow then builds `mund` for macOS and Linux (x86_64 and arm64), signs build attestations for them, and attaches the binaries, checksums and `install.sh` to the release, where the one-line installer picks them up. GitHub only offers attestations for public repos on non-Enterprise plans, so that step is skipped while the repo is private.

To check the builds without releasing, run the **Release** workflow by hand from the Actions tab. The binaries are kept as workflow artifacts.

One-time repo setting: Settings → Actions → General → enable "Allow GitHub Actions to create and approve pull requests", so release-please can open its PR.

## Roadmap

Ideas deliberately left out of v1 that may come later: staleness flags, a weekly review, and an activity feed across projects.

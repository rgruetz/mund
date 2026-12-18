# Working on mund

mund (short for Mundaneum) is an agent-first personal project tracker: plain files on disk, a small Rust CLI that does every structured write, and an agent skill (`skills/mund/`) that tells agents how to use it. Read `README.md` for the product overview.

## Commands

```sh
cargo build
cargo test                                  # must pass
cargo clippy --all-targets -- -D warnings   # must be clean
cargo fmt                                   # run before finishing
```

## Commits and releases

- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org) because release-please reads them to pick the next version and write `CHANGELOG.md`. Use `feat:` for user-visible features, `fix:` for bug fixes, and `docs:`, `test:`, `refactor:`, `ci:` or `chore:` for everything else. Mark breaking changes with `!`.
- Don't edit the version in `Cargo.toml`, `CHANGELOG.md` or `.release-please-manifest.json` by hand. Release-please owns them (see "Releases" in the README).
- `rust-version` in `Cargo.toml` is the minimum Rust that builds mund, and CI checks it. Raise it only when the code needs a newer feature, and update the `msrv` job in `.github/workflows/ci.yml` to match.

## Never touch the real user data

mund reads `~/.config/mund/config.yaml` (or `$MUND_CONFIG`) and installs skills into `~/.claude` and `~/.agents`. The maintainer uses mund on this machine, so an unsandboxed dev build reads and writes their real projects and can overwrite the skill their agents use. When trying the binary by hand, always point it at a throwaway config and keep skills out of the real agent folders:

```sh
export MUND_CONFIG=$(mktemp -d)/config.yaml
cargo run -- init --root "$(dirname "$MUND_CONFIG")" --no-skills       # data in <tmp>/mund
cargo run -- skills install --dir "$(dirname "$MUND_CONFIG")/skills"   # only when testing the skill
```

Don't sandbox by changing `HOME`: cargo and rustup keep their files under it, so `cargo` stops working.

The integration tests (`tests/cli.rs`) do this with the `Sandbox` helper. Use it for new tests. `MUND_NOW` (RFC 3339) and `TZ=UTC` pin the clock.

## Code style

- The maintainer is new to Rust. Use generous blank lines between logical steps, a `///` doc comment on every item, and short inline comments that explain non-obvious idioms (`?`, `let … else`, iterator chains, lifetimes, `derive`). Lean toward more comments, but keep each one to four lines or fewer, and explain *why* rather than narrating *what*.
- Errors use `anyhow`. Add `.with_context(...)` on filesystem calls. Messages written for agents should name the fix ("use --on", "run `mund init`").
- Write files only through `fsutil::write_atomic`; the data usually lives in a synced folder.
- Every command that changes a project ends with `Project::record` (log entry plus `updated:`), or with `Project::touch` for changes too small to log.
- Command output is compact plain text that reads well for both people and agents. Read commands also take `--json`.
- Commands that move several files check every input first, so a typo never leaves a half-done move.

## The file format is a contract

People edit `project.md` and `log.md` by hand, and agents edit the prose sections directly. When changing the format:

- stay backward compatible with existing files (parsing is deliberately lenient);
- keep unknown frontmatter keys (`Meta::extra`);
- update `skills/mund/references/format.md`, the README, and the tests together.

## The skill

- `skills/mund/` is embedded in the binary at compile time (`include_dir`), and `build.rs` triggers a rebuild when it changes. `{{VERSION}}` is replaced with the crate version on install.
- It must stay **provider-neutral**. It follows the Agent Skills format: frontmatter contains only `name`, `description` and `metadata`. It doesn't name agent-specific tools, and it refers to reference files both by path and by `mund guide <topic>`.
- Keep the command examples in `SKILL.md` in step with the CLI flags. If you rename a flag, search the skill.
- mund is **on-demand**. The skill acts when the user asks, or inside a working session they opened, and never on its own during other work. Don't make it ambient again: an always-on version (and a pointer in the agents' global instructions) kept checking mund during coding sessions, where every repo looks like "a project".
- **Next steps belong to the user.** The agent adds one only when the user states it or agrees to a suggestion; its own ideas are proposals. Don't let the skill fill them in again: earlier versions made agents invent a next action at every checkpoint and write their guesses into the list.
- The rest of the behavior is deliberate: record faithfully (proposals aren't decisions), keep confirmations to one short line, ask before creating projects or changing status, act as a candid partner in working sessions. Don't water it down.

## Scope (v1)

Out of scope on purpose:
- time features: estimates, "something for an hour", staleness, a weekly review;
- databases or index files;
- git integration;
- ID-collision handling across machines (users sync with OneDrive or Syncthing).

Discuss before adding any of these.

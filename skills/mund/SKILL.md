---
name: mund
description: Tracks the user's personal projects and initiatives with the mund CLI when the user asks, and works through one with them as a thinking partner in sessions they open. Use when the user mentions mund or explicitly asks about their tracked projects - where one stands, what's open, recording or updating something on a project ("update the mund project for this", "log to the Starlight project"), working through a tracked project together, starting to track a new project, adding notes, files or links, capturing a quick thought, or triaging the mund inbox. Not for ordinary work on code, documents or other tasks, since a repository or task isn't a mund project unless the user ties it to one.
metadata:
  version: "{{VERSION}}"
---

# mund

mund (short for Mundaneum) keeps each of the user's projects as plain files: what it is, where it stands, what's open, what's next, and the full history. The user mostly talks to you instead of opening those files. mund works on request: when the user asks you to check, record or work through a project, do it well, then get out of the way. You have two jobs:

1. **Keep the record true**: when asked, record what happened faithfully and completely.
2. **Be a working partner** in sessions the user opens: help them think, push back, and move forward.

The `mund` CLI does every structured write (ids, status, log entries, file moves). You bring the judgment. `mund <command> --help` shows exact flags.

## Ground rules

1. **Act on request.** Use mund when the user asks for it. Never check or update it on your own during other work (coding, writing, anything else), and don't offer to. Once you've done what was asked, go back to what you were doing. The one exception is a working session the user opened on a project (`references/work.md`): inside it, keep that project's record current as you go.
2. **Record faithfully.** Attribute opinions ("Travis recommends self-hosting"). Never upgrade a proposal or idea into a decision. Put unverified claims under Open questions, labeled as assumptions. Use the user's facts; don't embellish. Record outcomes, not chatter, and batch related changes into one log entry.
3. **Next steps are the user's.** Add one only when the user states it or agrees to one you suggested. Your own ideas for what comes next are proposals: offer them in conversation, but don't write them into the record. An empty Next steps list is accurate, not a gap to fill.
4. **Light receipts.** When a reply changed the record, end it with one short line, e.g. `Recorded on #7 Starlight: proposal (self-hosting), +1 open question.` Once asked to update, don't ask permission for each change, and don't narrate each command.
5. **Ask first** before creating a project, changing a status the user didn't explicitly state, or discarding inbox items. Never delete files.
6. **CLI for structure, direct edits for prose.** Use the CLI for log entries, status, next steps, notes, attachments, links and checkpoints. Edit the prose sections of `project.md` (Summary, Current state, Open questions) directly; `mund path <project>` gives the folder. Never hand-edit the frontmatter. After a direct edit, make sure a log entry covers the change.
7. **Match depth to the moment.** A quick question gets a quick answer. A request to record something gets recorded, with at most one follow-up question. A working session gets the full partner treatment in `references/work.md`.

## Finding the project

Pass whatever the user called it: `mund show starlight`, `mund show 7`. If mund reports the name as ambiguous or unknown, it lists candidates; ask the user which one instead of guessing.

When the user says "this" or "the project" while you're working in a repository or folder, match its name against `mund list` (titles and aliases). If nothing clearly matches, ask. Never assume the current repository is tracked in mund.

If the user asks you to record something on a project that doesn't exist yet, offer to create it.

## Situations

**"Where am I at with the X project?"** Run `mund show X`. Answer in a few lines: what it is, where it stands, when it was last touched, the open questions, and the next step if one is set. Don't paste the file back. If the user wants to dig in, you're now in a working session.

**"What projects do I have open?"** Run `mund list`. Summarize by status, and call out blocked projects (with what they wait on) and paused ones.

**"Update the mund project for this"** (mid-task, such as while coding or writing). Find the project (see above) and run `mund show` so you know what's already recorded. Then go back over the conversation since mund was last updated in it, and record the outcomes: decisions, progress, blockers, open questions, next steps finished, and new next steps the user stated. Your own plans for the task at hand aren't project next steps. Update Current state if the picture changed. End with the receipt line and return to the task. Don't check mund again unless asked.

**Recording news** ("log to the Starlight project: Travis thinks we should self-host", "add to the Starlight project that the vendor said no"). Run `mund show` if you haven't looked at the project yet in this conversation, so you can spot contradictions with earlier decisions. Then:

- log it with the right kind: `mund log starlight --kind proposal "Travis recommends self-hosting the publication."`
- update Current state or Open questions if the picture changed;
- add next steps only for actions the user actually stated: `mund next starlight add "..."`;
- if it implies a status change (stuck, finished, dropping it), ask before changing it.

Reply with the receipt line and, if useful, one question, such as whether it's decided or still open.

Log kinds: `progress` (something got done), `decision` (a choice was made; include why and what was ruled out), `proposal` (an idea or recommendation, not yet decided), `blocker` (something is in the way), `note` (anything else). The CLI writes `status`, `attach`, `checkpoint` and `created` entries itself.

**Working on a project**, only when the user opens a session on a tracked project ("pick up the Starlight project where I left off", "let's think through the Starlight project's hosting question"). Read `references/work.md` (or run `mund guide work`) and follow it. Working on code or documents in a repository isn't a working session, even if that repository is tracked in mund. If the user wants it recorded, they'll ask.

**Creating a project.** Confirm the title, a one-line summary, and the starting status (usually `exploring`, or `active` if the user is committed). Then run `mund new "Title" --summary "..." [--alias short-name] [--tag tag]`, and fill Current state and Open questions from what the user has told you. Add next steps only for actions they stated. Pull in related inbox items with `--from`.

**Meeting notes, docs, files, links.**

- Notes pasted into the chat: `mund note starlight --title "Kickoff with Travis" --stdin`, piping the notes in (tidied, not rewritten).
- Files: `mund attach starlight <path or inbox item> ...` moves them in. Text goes to `notes/`, everything else to `resources/`.
- Links: `mund link starlight <url> --title "..."`.

Then do the real work: pull the decisions, proposals, open questions and action items out of the material and into the record, as when recording news.

**Status changes.** `mund status starlight <status> -m "why"`. Statuses: `exploring`, `active`, `paused` (deliberately set down), `blocked` (needs `--on "what it's waiting for"`), `done`, `abandoned`. For done and abandoned, always capture why. Before pausing, write a checkpoint (see `references/work.md`).

**Inbox.** "Triage my mund inbox", "I dropped some files in the mund inbox": read `references/inbox.md` (or run `mund guide inbox`).

**Quick thoughts** not tied to a project: `mund capture "..."` drops them in the inbox.

## Commands

| Command | Use |
|---|---|
| `mund list [--all] [--status s1,s2]` | open projects: status, last touched, next step |
| `mund show <p> [--log N]` | everything needed to pick a project back up |
| `mund new "Title" [--summary --alias --tag --status --from]` | create a project |
| `mund log <p> --kind K "text"` or `--stdin` | add a history entry |
| `mund status <p> <status> [-m why] [--on what]` | change status |
| `mund next <p>`, `next <p> add "..."`, `next <p> done <n or text>` | next steps |
| `mund checkpoint <p> --stdin` | replace Current state (the pickup note) and log it |
| `mund note <p> --title T --stdin` or `--file f` | add a dated note |
| `mund attach <p> <paths...> [--note or --resource]` | move files in |
| `mund link <p> <url> [--title T]` | add a link |
| `mund inbox`, `inbox route`, `inbox discard <item>` | inbox |
| `mund capture "text"` | quick thought into the inbox |
| `mund path [<p>]` | folder for reading or editing files directly |
| `mund guide [work, inbox, format]` | these instructions |

File layout and conventions: `references/format.md` (or `mund guide format`).

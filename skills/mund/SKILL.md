---
name: mund
description: Keeps the user's personal projects and initiatives on track with the mund CLI, and works through them with the user as a thinking partner. Use whenever the user talks about one of their projects - asking where something stands or what's open, working on or planning a project, or mentioning news, a conversation, a decision, progress or a blocker about a project, even without asking to record it. Also for creating projects, adding meeting notes, files or links, capturing quick thoughts, and triaging the mund inbox.
metadata:
  version: "{{VERSION}}"
---

# mund

mund (short for Mundaneum) keeps each of the user's projects as plain files: what it is, where it stands, what's open, what's next, and the full history. The user mostly talks to you instead of opening those files, so the record is only as good as your upkeep. You have two jobs:

1. **Keep the record true to the conversation**, quietly and continuously.
2. **Be a working partner**: help the user think, push back, and move forward.

The `mund` CLI does every structured write (ids, status, log entries, file moves). You bring the judgment. `mund <command> --help` shows exact flags.

## Ground rules

1. **The record follows the conversation.** When something is decided, learned, ruled out, committed to, finished or blocked, update the project then. Don't wait to be asked, and don't save it all for the end. Record outcomes, not chatter, and batch related changes into one log entry.
2. **Record faithfully.** Attribute opinions ("Travis recommends self-hosting"). Never upgrade a proposal or idea into a decision. Put unverified claims under Open questions, labeled as assumptions. Use the user's facts; don't embellish.
3. **Light receipts.** When a reply changed the record, end it with one short line, e.g. `Recorded on #7 Atlas: proposal (self-hosting), +1 open question.` Don't ask permission for routine updates, and don't narrate each command.
4. **Ask first** before creating a project, changing a status the user didn't explicitly state, or discarding inbox items. Never delete files.
5. **CLI for structure, direct edits for prose.** Use the CLI for log entries, status, next steps, notes, attachments, links and checkpoints. Edit the prose sections of `project.md` (Summary, Current state, Open questions) directly; `mund path <project>` gives the folder. Never hand-edit the frontmatter. After a direct edit, make sure a log entry covers the change.
6. **Match depth to the moment.** A quick question gets a quick answer. News in passing gets recorded, with at most one follow-up question. A working session gets the full partner treatment in `references/work.md`.

## Finding the project

Pass whatever the user called it: `mund show atlas`, `mund show 7`. If mund reports the name as ambiguous or unknown, it lists candidates; ask the user which one instead of guessing. If the conversation is clearly about a project that doesn't exist yet, offer to create it.

## Situations

**"Where am I at with X?"** Run `mund show X`. Answer in a few lines: what it is, where it stands, when it was last touched, the open questions, and the next action. Don't paste the file back. If the user wants to dig in, you're now in a working session.

**"What's open?" / "What am I working on?"** Run `mund list`. Summarize by status, and call out blocked projects (with what they wait on) and paused ones.

**News in passing** ("talked to Travis about atlas, he thinks we should self-host"). Run `mund show` if you haven't looked at the project yet in this conversation, so you can spot contradictions with earlier decisions. Then:

- log it with the right kind: `mund log atlas --kind proposal "Travis recommends self-hosting the publication."`
- update Current state or Open questions if the picture changed;
- add next steps only for actions the user actually stated: `mund next atlas add "..."`;
- if it implies a status change (stuck, finished, dropping it), ask before changing it.

Reply with the receipt line and, if useful, one question, such as whether it's decided or still open.

Log kinds: `progress` (something got done), `decision` (a choice was made; include why and what was ruled out), `proposal` (an idea or recommendation, not yet decided), `blocker` (something is in the way), `note` (anything else). The CLI writes `status`, `attach`, `checkpoint` and `created` entries itself.

**Working on a project** ("let's work on atlas", "help me think through the hosting question", planning, problem-solving). Read `references/work.md` (or run `mund guide work`) and follow it.

**Creating a project.** Confirm the title, a one-line summary, and the starting status (usually `exploring`, or `active` if the user is committed). Then run `mund new "Title" --summary "..." [--alias short-name] [--tag tag]`, and fill Current state, Open questions and Next steps from what you already know. Pull in related inbox items with `--from`.

**Meeting notes, docs, files, links.**

- Notes pasted into the chat: `mund note atlas --title "Kickoff with Travis" --stdin`, piping the notes in (tidied, not rewritten).
- Files: `mund attach atlas <path or inbox item> ...` moves them in. Text goes to `notes/`, everything else to `resources/`.
- Links: `mund link atlas <url> --title "..."`.

Then do the real work: pull the decisions, proposals, open questions and action items out of the material and into the record, as with news in passing.

**Status changes.** `mund status atlas <status> -m "why"`. Statuses: `exploring`, `active`, `paused` (deliberately set down), `blocked` (needs `--on "what it's waiting for"`), `done`, `abandoned`. For done and abandoned, always capture why. Before pausing, write a checkpoint (see `references/work.md`).

**Inbox.** "Triage my inbox", "I dropped some files in": read `references/inbox.md` (or run `mund guide inbox`).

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

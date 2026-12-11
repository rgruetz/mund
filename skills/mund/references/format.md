# File format

Everything mund stores is plain text that can be read and edited without mund.

## Layout

```text
mund/                 the data folder (~/mund by default)
  projects/
    0007-starlight-migration/
      project.md      frontmatter + sections (below)
      log.md          append-only history, newest last
      notes/          dated notes: 2026-12-10-kickoff-with-travis.md
      resources/      attached files (images, PDFs, docs)
  inbox/              dump zone; subfolders named after a project route to it
  .trash/             discarded inbox items, by date
```

`mund path` prints the data folder; `mund path <project>` prints a project's folder.

## project.md

```markdown
---
id: 7
title: Starlight migration
status: active
blocked_on: legal sign-off   # only while status is blocked
tags:
- work
aliases:
- starlight
created: 2026-11-02
updated: 2026-12-10T15:42:07-06:00
---

# Starlight migration

## Summary

What this is and why it matters. Changes rarely.

## Current state

Where things stand right now: the pickup note. Rewritten, not appended.

## Open questions

- Hosting: self-host or managed? Travis recommends self-hosting (Dec 10).
- Assumption (unverified): the old API can stay up during cutover.

## Next steps

- [ ] Compare cost and ops load for two hosting options

## Resources

- [Design doc](https://example.com/doc)
```

Statuses: `exploring`, `active`, `paused`, `blocked`, `done`, `abandoned`.

Rules:

- **The CLI owns the frontmatter.** Change it with `mund status`, `mund rename` and friends, never by hand from an agent. Extra keys a person adds are preserved.
- **Prose sections** (Summary, Current state, Open questions) are yours to edit directly. Keep them short and current; history belongs in the log.
- **Next steps** are `- [ ]` bullets. Add and complete them with `mund next`; completed steps leave the list and are logged.
- **Resources** lines come from `mund link`. Attached files live in `notes/` and `resources/`, and `mund show` lists them.

## log.md

```markdown
# Log: Starlight migration

## 2026-12-10 15:42 · proposal
Talked with Travis: he recommends self-hosting the publication.

## 2026-12-11 09:10 · decision
Going with self-hosting. Managed hosting ruled out: cost at our volume.
```

Each entry is `## YYYY-MM-DD HH:MM · kind` followed by markdown. Add entries through `mund log` (or the commands that log for you), and never rewrite past entries.

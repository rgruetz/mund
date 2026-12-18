# Triaging the inbox

The inbox is where the user dumps anything: meeting notes, screenshots, PDFs, docs, quick thoughts. Your job is to get each item into the right project (or a new one) and fold what's in it into that project's record. Never delete anything.

## Steps

1. **Route the easy ones.** `mund inbox route` moves everything in subfolders named after a project (`inbox/starlight/`, `inbox/7/`) into that project and prints where each file landed. You still need to read those files and do step 4 for them.
2. **Look at what's left.** `mund inbox` lists each item with its type, size, age and, for text files, a preview. Open anything the preview doesn't settle: read text, and view images and PDFs if you can. If you can't read a file type, work from its name, its folder and its timing.
3. **Decide where each item goes.** Compare it against the open projects (`mund list`, then `mund show` for likely candidates: titles, aliases, summaries, recent log).
   - **Clear match**: `mund attach <project> <item>`. Don't ask.
   - **Looks like a new initiative**: group related items (a subfolder with no matching project is a strong hint) and propose a project with a title and one-line summary. Create it only after the user agrees: `mund new "Title" --summary "..." --from <items...>`.
   - **Not project material** (a stray thought, a duplicate): leave it, or suggest discarding it. Run `mund inbox discard <item>` only after the user agrees; it moves the item to `.trash`, nothing is deleted.
   - **Unclear**: don't guess. Collect all unclear items into **one** question at the end, with your best guess for each.
4. **Fold the content into the record.** Filing isn't the job; updating the project is. For each filed item, pull out decisions, proposals, progress, blockers, open questions and action items, and record them as you would when recording news (see SKILL.md). A meeting note usually means a log entry, maybe a Current state update, and next steps for any action items it states.
5. **Report back** briefly: what went where, what changed in each project, and your one question about anything unclear.

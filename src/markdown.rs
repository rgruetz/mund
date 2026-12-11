//! Line-based helpers for YAML frontmatter and `## Section` blocks.
//!
//! This is deliberately not a full markdown parser. Files are edited by people
//! and agents alike, so the rules are simple and lenient.

/// Splits `---\n<yaml>---\n<body>` into `(yaml, body)`.
///
/// Returns `None` when the text doesn't start with a frontmatter block.
pub fn split_frontmatter(text: &str) -> Option<(&str, &str)> {
    // Some editors put an invisible byte-order mark at the start of the file.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);

    // The `?` returns `None` from this function early if there's no opening `---`.
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))?;

    // Walk line by line, tracking the byte offset, until the closing `---`.
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\n', '\r']);

        if trimmed == "---" || trimmed == "..." {
            let yaml = &rest[..offset];
            let body = &rest[offset + line.len()..];
            return Some((yaml, body));
        }

        offset += line.len();
    }

    None
}

/// True for the opening or closing line of a fenced code block.
fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

/// The heading text if `line` is a level-2 heading (`## Name`).
fn heading2(line: &str) -> Option<&str> {
    line.trim_end().strip_prefix("## ").map(str::trim)
}

/// Locates a `##` section by name (case-insensitive).
///
/// Returns `(heading line, first content line, end line exclusive)`. A section
/// ends at the next `#` or `##` heading, ignoring headings inside code fences.
fn bounds(lines: &[&str], name: &str) -> Option<(usize, usize, usize)> {
    let mut in_fence = false;
    let mut found: Option<usize> = None;

    for (i, line) in lines.iter().enumerate() {
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }

        match found {
            // Already inside our section: stop at the next heading.
            Some(start) => {
                if line.starts_with("# ") || line.starts_with("## ") {
                    return Some((start, start + 1, i));
                }
            }

            // Still looking for our heading.
            None => {
                if heading2(line).is_some_and(|h| h.eq_ignore_ascii_case(name)) {
                    found = Some(i);
                }
            }
        }
    }

    // The section ran to the end of the file.
    found.map(|s| (s, s + 1, lines.len()))
}

/// Drops blank lines from the start and end of a slice of lines.
///
/// The `'a` lifetime says the returned slice borrows from the same data as
/// the input, so no copying happens.
fn trim_blank<'a>(mut lines: &'a [&'a str]) -> &'a [&'a str] {
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines = &lines[1..];
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines = &lines[..lines.len() - 1];
    }
    lines
}

/// Joins lines back into a body that ends with exactly one newline.
fn finish(lines: Vec<String>) -> String {
    let mut out = lines.join("\n");

    let trimmed_len = out.trim_end().len();
    out.truncate(trimmed_len);
    out.push('\n');

    out
}

/// The trimmed content of a section, or `None` if the section doesn't exist.
///
/// Only tests read a single section today; commands use `sections`.
#[cfg(test)]
pub fn get_section(body: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = body.lines().collect();
    let (_, start, end) = bounds(&lines, name)?;

    Some(trim_blank(&lines[start..end]).join("\n"))
}

/// Every `##` section in document order, as `(name, trimmed content)` pairs.
pub fn sections(body: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = body.lines().collect();

    let mut out = Vec::new();
    let mut in_fence = false;

    // The section currently being read: its name and first content line.
    let mut current: Option<(String, usize)> = None;

    // A closure (inline function) that saves the current section once we hit its end.
    let close = |cur: &Option<(String, usize)>, end: usize, out: &mut Vec<(String, String)>| {
        if let Some((name, start)) = cur {
            let content = trim_blank(&lines[*start..end]).join("\n");
            out.push((name.clone(), content));
        }
    };

    for (i, line) in lines.iter().enumerate() {
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }

        if let Some(h) = heading2(line) {
            close(&current, i, &mut out);
            current = Some((h.to_string(), i + 1));
        } else if line.starts_with("# ") {
            // A top-level heading ends a section but doesn't start a new one.
            close(&current, i, &mut out);
            current = None;
        }
    }

    close(&current, lines.len(), &mut out);
    out
}

/// Replaces a section's content, or appends the section if it doesn't exist.
pub fn set_section(body: &str, name: &str, content: &str) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let content_lines: Vec<&str> = content.lines().collect();
    let content = trim_blank(&content_lines);

    let mut out: Vec<String> = Vec::new();

    match bounds(&lines, name) {
        Some((_, start, end)) => {
            // Everything up to and including the heading.
            out.extend(lines[..start].iter().map(|l| l.to_string()));

            // A blank line, the new content, and a blank line before the next heading.
            out.push(String::new());
            if !content.is_empty() {
                out.extend(content.iter().map(|l| l.to_string()));
                out.push(String::new());
            }

            // Everything after the old content.
            out.extend(lines[end..].iter().map(|l| l.to_string()));
        }

        None => {
            out.extend(trim_blank(&lines).iter().map(|l| l.to_string()));
            out.push(String::new());
            out.push(format!("## {name}"));
            out.push(String::new());
            out.extend(content.iter().map(|l| l.to_string()));
        }
    }

    finish(out)
}

/// Appends one line to a section, right after its last non-blank line.
pub fn append_line(body: &str, name: &str, line: &str) -> String {
    let lines: Vec<&str> = body.lines().collect();

    // `let ... else` binds on success or runs the `else` block, which must return.
    let Some((_, start, end)) = bounds(&lines, name) else {
        return set_section(body, name, line);
    };

    let last_text_line = (start..end).rev().find(|&i| !lines[i].trim().is_empty());
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();

    match last_text_line {
        Some(i) => out.insert(i + 1, line.to_string()),

        // Empty section: replace its blank lines with blank, line, blank.
        None => {
            out.splice(start..end, [String::new(), line.to_string(), String::new()]);
        }
    }

    finish(out)
}

/// One bullet in a checklist section such as "Next steps".
#[derive(Debug, Clone)]
pub struct Task {
    /// Line index within the body, used to remove the task later.
    pub line: usize,
    pub done: bool,
    pub text: String,
}

/// Parses `- [ ] text`, `- [x] text` or a plain `- text` bullet.
///
/// Indented lines are sub-bullets or continuations, not tasks.
fn parse_task(line: &str) -> Option<(bool, String)> {
    if line.starts_with([' ', '\t']) {
        return None;
    }

    let rest = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))?;

    if let Some(text) = rest.strip_prefix("[ ] ") {
        return Some((false, text.trim().to_string()));
    }

    if let Some(text) = rest
        .strip_prefix("[x] ")
        .or_else(|| rest.strip_prefix("[X] "))
    {
        return Some((true, text.trim().to_string()));
    }

    // A plain bullet counts as an open task: people don't always type the box.
    let text = rest.trim();
    (!text.is_empty()).then(|| (false, text.to_string()))
}

/// All top-level bullets in a section, as tasks.
pub fn tasks(body: &str, section: &str) -> Vec<Task> {
    let lines: Vec<&str> = body.lines().collect();

    let Some((_, start, end)) = bounds(&lines, section) else {
        return Vec::new();
    };

    // `filter_map` keeps only the lines where `parse_task` returned `Some`.
    (start..end)
        .filter_map(|i| {
            parse_task(lines[i]).map(|(done, text)| Task {
                line: i,
                done,
                text,
            })
        })
        .collect()
}

/// Removes a task line along with any indented lines nested under it.
pub fn remove_task(body: &str, line: usize) -> String {
    let lines: Vec<&str> = body.lines().collect();

    let mut end = line + 1;
    while end < lines.len() && lines[end].starts_with([' ', '\t']) && !lines[end].trim().is_empty()
    {
        end += 1;
    }

    let out: Vec<String> = lines[..line]
        .iter()
        .chain(&lines[end..])
        .map(|l| l.to_string())
        .collect();

    finish(out)
}

// Unit tests live next to the code they test. `cargo test` runs them;
// `#[cfg(test)]` keeps them out of the release binary.
#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = "\n# T\n\n## Summary\n\nA thing.\n\n## Next steps\n\n- [ ] one\n- [x] two\n- three\n  - sub\n\n## Resources\n";

    #[test]
    fn frontmatter_split() {
        let (yaml, body) = split_frontmatter("---\nid: 1\n---\n\nbody\n").unwrap();
        assert_eq!(yaml, "id: 1\n");
        assert_eq!(body, "\nbody\n");

        assert!(split_frontmatter("no frontmatter").is_none());
    }

    #[test]
    fn get_and_set() {
        assert_eq!(get_section(BODY, "summary").unwrap(), "A thing.");
        assert_eq!(get_section(BODY, "Resources").unwrap(), "");

        let body = set_section(BODY, "Summary", "New.\n\nTwo paras.");
        assert_eq!(get_section(&body, "Summary").unwrap(), "New.\n\nTwo paras.");
        assert!(body.contains("## Next steps\n\n- [ ] one"));

        let body = set_section(BODY, "Open questions", "Why?");
        assert!(body.ends_with("## Open questions\n\nWhy?\n"));
    }

    #[test]
    fn append_into_empty_and_full() {
        let body = append_line(BODY, "Resources", "- [x](y)");
        assert_eq!(get_section(&body, "Resources").unwrap(), "- [x](y)");

        let body = append_line(BODY, "Next steps", "- [ ] four");
        let tasks = tasks(&body, "Next steps");
        assert_eq!(tasks.len(), 4);
        assert_eq!(tasks[3].text, "four");
    }

    #[test]
    fn tasks_and_remove() {
        let found = tasks(BODY, "Next steps");
        assert_eq!(found.iter().filter(|t| !t.done).count(), 2);

        let body = remove_task(BODY, found[2].line);
        assert!(!body.contains("three") && !body.contains("sub"));
        assert!(body.contains("- [x] two"));
    }

    #[test]
    fn sections_in_order() {
        let found = sections(BODY);
        let names: Vec<_> = found.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["Summary", "Next steps", "Resources"]);
    }

    #[test]
    fn headings_in_fences_ignored() {
        let body = "## A\n\n```\n## B\n```\n\n## C\nx\n";
        assert!(get_section(body, "A").unwrap().contains("## B"));
        assert_eq!(get_section(body, "C").unwrap(), "x");
    }
}

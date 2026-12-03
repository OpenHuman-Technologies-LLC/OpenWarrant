// SPDX-License-Identifier: Apache-2.0
//! One bounded rendering of a list of names for a message an agent reads: the
//! names grouped by directory when there are many, at most [`SHOWN`] of them,
//! `… and N more`, and the whole list in a file named in the same line.

use std::collections::BTreeMap;

use camino::Utf8Path;

/// Names shown before the rest are counted.
pub const SHOWN: usize = 10;

/// `items` as one line of at most [`SHOWN`] entries. Beyond that the entries
/// are directories (`vendor/ladybird/** — 850 files`) when the names share
/// them, and the remainder is `… and N more`. The full list goes to
/// `<git>/openwarrant/reports/<run>.txt` and its path ends the line; when it
/// cannot be written the line says so and nothing is hidden silently.
#[must_use]
pub fn cap(items: &[String], root: &Utf8Path, run: &str) -> String {
    if items.len() <= SHOWN {
        return items.join(", ");
    }
    // A group holding one name shows that name, not `dir/**`.
    let mut groups: BTreeMap<String, (usize, &str)> = BTreeMap::new();
    for item in items {
        groups.entry(group_of(item)).or_insert((0, item.as_str())).0 += 1;
    }
    let mut entries: Vec<(String, usize, &str)> = groups
        .into_iter()
        .map(|(g, (n, one))| (g, n, one))
        .collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let shown: Vec<String> = entries
        .iter()
        .take(SHOWN)
        .map(|(g, n, one)| match g.strip_suffix("/**") {
            Some(_) if *n > 1 => format!("{g} — {n} files"),
            Some(_) => (*one).to_owned(),
            None => g.clone(),
        })
        .collect();
    let mut line = shown.join(", ");
    if entries.len() > SHOWN {
        line.push_str(&format!(", … and {} more", entries.len() - SHOWN));
    }
    line.push_str(&format!(" ({} in all", items.len()));
    match write_full(items, root, run) {
        Some(path) => line.push_str(&format!("; full list: {path})")),
        None => line.push_str("; the full list could not be written)"),
    }
    line
}

/// The grouping key: the first two directories (`vendor/ladybird/**`) when
/// more than one name could share them, else the name itself.
fn group_of(item: &str) -> String {
    let parts: Vec<&str> = item.split('/').collect();
    match parts.len() {
        0 | 1 => item.to_owned(),
        2 => format!("{}/**", parts[0]),
        _ => format!("{}/{}/**", parts[0], parts[1]),
    }
}

/// The directory holding most of `items`, for a `git checkout -- <dir>` hint.
#[must_use]
pub fn top_dir(items: &[String]) -> String {
    let mut n: BTreeMap<String, usize> = BTreeMap::new();
    for i in items {
        *n.entry(group_of(i)).or_default() += 1;
    }
    n.into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        .map_or_else(
            || ".".to_owned(),
            |(g, _)| g.strip_suffix("/**").map_or(g.clone(), |d| format!("{d}/")),
        )
}

fn write_full(items: &[String], root: &Utf8Path, run: &str) -> Option<String> {
    let layout = crate::ticket::claim::git_layout(root)?;
    let dir = layout.common_dir.join("openwarrant").join("reports");
    std::fs::create_dir_all(&dir).ok()?;
    let safe: String = run
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let path = dir.join(format!("{safe}-{stamp}.txt"));
    let mut text = items.join("\n");
    text.push('\n');
    std::fs::write(&path, text).ok()?;
    Some(path.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_list_is_printed_whole() {
        let v: Vec<String> = (0..3).map(|i| format!("a{i}")).collect();
        assert_eq!(cap(&v, Utf8Path::new("/nonexistent"), "r"), "a0, a1, a2");
    }

    #[test]
    fn a_long_list_is_grouped_and_bounded() {
        let v: Vec<String> = (0..850)
            .map(|i| format!("vendor/ladybird/x/f{i}.c"))
            .collect();
        let s = cap(&v, Utf8Path::new("/nonexistent"), "r");
        assert!(s.contains("vendor/ladybird/** — 850 files"), "{s}");
        assert!(s.len() < 200, "{s}");
        assert!(s.contains("could not be written"), "{s}");
    }

    #[test]
    fn a_group_of_one_shows_the_file_itself() {
        let mut v: Vec<String> = (0..20).map(|i| format!("vendor/lib/f{i}.c")).collect();
        v.push("docs/guide/one.md".to_owned());
        let s = cap(&v, Utf8Path::new("/nonexistent"), "r");
        assert!(s.contains("vendor/lib/** — 20 files"), "{s}");
        assert!(s.contains("docs/guide/one.md"), "{s}");
        assert!(!s.contains("docs/guide/**"), "{s}");
    }

    #[test]
    fn many_groups_show_ten_then_count() {
        let v: Vec<String> = (0..30).map(|i| format!("d{i:02}/f.c")).collect();
        let s = cap(&v, Utf8Path::new("/nonexistent"), "r");
        assert!(s.contains("… and 20 more"), "{s}");
    }
}

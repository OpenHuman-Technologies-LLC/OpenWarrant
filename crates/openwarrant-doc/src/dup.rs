// SPDX-License-Identifier: Apache-2.0
//! Duplicate checks before a document is written (§6.2, §6.3).
//!
//! **Overlap of `owns` globs.** Two patterns overlap when some path could
//! match both. The rule is conservative: it may refuse two globs that share
//! no path, but never passes two that do.
//! - Two literal paths overlap when equal.
//! - A literal path and a glob overlap when the glob matches the path.
//! - Two globs overlap when the literal prefix of one (everything before its
//!   first `*`, `?` or `[`) is a prefix of the other's. A path matching both
//!   starts with both prefixes, so one must be a prefix of the other.
//!
//! Glob syntax: `*` and `?` stay within one path segment, `**` crosses
//! segments, and `**/` also matches no directory at all.
//!
//! **Similar intent.** Text is normalized into a set of tokens: lowercased,
//! split on every non-alphanumeric character, with a short list of English
//! stop words removed. The score is the larger of two Jaccard indexes
//! (|A ∩ B| / |A ∪ B|): over title tokens alone, and over title plus body.
//! The title index catches a restated title when one body is long and the
//! other empty; the full index catches the same intent under a reworded
//! title. A new document is refused when its score against any open, taken
//! or recently finished document is **above 0.6**: more than three in five
//! distinct words shared. "Fix parser bug" and "Fix parser panic" score 0.5;
//! the restated title in `conformance/format-2/104-*` scores 0.86 on its
//! title. `distinct = "…"` overrides this layer only.

use crate::{Doc, Refusal};
use std::collections::BTreeSet;

/// The similarity threshold as a ratio: refused when score > 3/5.
pub const SIMILAR_ABOVE: (usize, usize) = (3, 5);

const STOP: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "for", "from", "in", "into", "is", "it", "of",
    "on", "or", "so", "that", "the", "this", "to", "with",
];

/// Refuse `new` when it collides with an open or taken document (`open`) by
/// id, slug or `owns`, or, unless it sets `distinct`, when its intent is
/// similar to one in `open` or `finished`. Each refusal names the other id.
pub fn check_new(new: &Doc, open: &[Doc], finished: &[Doc]) -> Result<(), Refusal> {
    let named = |code, detail: String, other: &Doc| {
        Err(Refusal {
            code,
            detail,
            other: Some(other.name().to_owned()),
        })
    };
    for other in open {
        if new.id().is_some() && new.id() == other.id() {
            return named(
                "new.id-collision",
                format!("id {} is taken", other.name()),
                other,
            );
        }
        if new.slug == other.slug {
            return named(
                "new.slug-collision",
                format!("slug {} is used by {}", new.slug, other.name()),
                other,
            );
        }
        for a in new.owns() {
            if let Some(b) = other.owns().into_iter().find(|b| globs_overlap(a, b)) {
                return named(
                    "new.owns-overlap",
                    format!("owns {a} overlaps {b} of {}", other.name()),
                    other,
                );
            }
        }
    }
    if new.distinct().is_some() {
        return Ok(());
    }
    let best = open
        .iter()
        .chain(finished)
        .map(|o| (similarity(new, o), o))
        .max_by(|x, y| cmp(x.0, y.0));
    match best {
        Some(((s, u), other)) if s * SIMILAR_ABOVE.1 > u * SIMILAR_ABOVE.0 => named(
            "new.similar",
            format!(
                "similar to {} (score {:.2} > 0.6); set distinct = \"<why>\" if it is not",
                other.name(),
                s as f64 / u as f64
            ),
            other,
        ),
        _ => Ok(()),
    }
}

fn cmp(a: (usize, usize), b: (usize, usize)) -> std::cmp::Ordering {
    (a.0 * b.1).cmp(&(b.0 * a.1))
}

/// The similarity of two documents as an exact ratio (shared, union).
pub fn similarity(a: &Doc, b: &Doc) -> (usize, usize) {
    let title = |d: &Doc| tokens(d.title().unwrap_or(""));
    // The skeleton `war new` writes is the template's words, not the
    // document's: every new document would otherwise look like every other.
    let skeleton = tokens(crate::next::SKELETON);
    let all = |d: &Doc| &title(d) | &(&tokens(&d.body) - &skeleton);
    let t = jaccard(&title(a), &title(b));
    let f = jaccard(&all(a), &all(b));
    if cmp(t, f).is_ge() { t } else { f }
}

fn tokens(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| !w.is_empty() && !STOP.contains(&w.as_str()))
        .collect()
}

fn jaccard(a: &BTreeSet<String>, b: &BTreeSet<String>) -> (usize, usize) {
    let union = a.union(b).count();
    (a.intersection(b).count(), union.max(1))
}

fn is_glob(p: &str) -> bool {
    p.contains(['*', '?', '['])
}

/// Whether some path could match both patterns (see the module docs).
pub fn globs_overlap(a: &str, b: &str) -> bool {
    match (is_glob(a), is_glob(b)) {
        (false, false) => a == b,
        (false, true) if !b.contains('[') => glob_match(b.as_bytes(), a.as_bytes()),
        (true, false) if !a.contains('[') => glob_match(a.as_bytes(), b.as_bytes()),
        _ => {
            let prefix = |p: &str| p[..p.find(['*', '?', '[']).unwrap_or(p.len())].to_owned();
            let (pa, pb) = (prefix(a), prefix(b));
            pa.starts_with(&pb) || pb.starts_with(&pa)
        }
    }
}

/// Whether `path` is inside `pattern` (§11.1): a glob matches by the rules
/// above; a pattern with no glob character names that file or everything
/// under that directory.
pub fn path_in(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim_end_matches('/');
    if is_glob(pattern) {
        glob_match(pattern.as_bytes(), path.as_bytes())
    } else {
        path == pattern
            || path
                .strip_prefix(pattern)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

fn glob_match(p: &[u8], s: &[u8]) -> bool {
    match p {
        [] => s.is_empty(),
        [b'*', b'*', b'/', rest @ ..] => {
            glob_match(rest, s)
                || (0..s.len()).any(|i| s[i] == b'/' && glob_match(rest, &s[i + 1..]))
        }
        [b'*', b'*', rest @ ..] => (0..=s.len()).any(|i| glob_match(rest, &s[i..])),
        [b'*', rest @ ..] => (0..=s.len())
            .take_while(|&i| !s[..i].contains(&b'/'))
            .any(|i| glob_match(rest, &s[i..])),
        [b'?', rest @ ..] => s.first().is_some_and(|&c| c != b'/') && glob_match(rest, &s[1..]),
        [c, rest @ ..] => s.first() == Some(c) && glob_match(rest, &s[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(id: &str, title: &str, owns: &str, body: &str) -> Doc {
        let text = format!(
            "+++\nid = \"{id}\"\ntitle = \"{title}\"\nowns = [{owns}]\n[done]\nrun = [\"true\"]\n+++\n{body}"
        );
        Doc::parse(&text).unwrap()
    }

    #[test]
    fn globs() {
        assert!(glob_match(b"src/auth/**", b"src/auth/a/b.rs"));
        assert!(glob_match(b"src/**/x.rs", b"src/x.rs"));
        assert!(glob_match(b"src/**/x.rs", b"src/a/b/x.rs"));
        assert!(!glob_match(b"src/**/x.rs", b"src/ax.rs"));
        assert!(glob_match(b"src/*.rs", b"src/a.rs"));
        assert!(!glob_match(b"src/*.rs", b"src/a/b.rs"));
        assert!(!glob_match(b"src/?", b"src//"));
    }

    #[test]
    fn overlap_rule_refuses_and_admits() {
        assert!(globs_overlap("src/auth/**", "src/auth/session.rs"));
        assert!(globs_overlap("src/a.rs", "src/a.rs"));
        assert!(
            globs_overlap("src/auth/**", "src/**/*.rs"),
            "prefix src/ of src/auth/"
        );
        assert!(
            globs_overlap("*.md", "docs/x*"),
            "an empty prefix overlaps everything"
        );
        assert!(!globs_overlap("src/auth/**", "src/authz.rs"));
        assert!(!globs_overlap("src/a*", "src/b*"));
        assert!(!globs_overlap("src/*.rs", "src/a.md"));
        assert!(!globs_overlap("a.rs", "b.rs"));
    }

    #[test]
    fn collisions_name_the_other_document() {
        let open = [doc("OW-AAAC", "Auth tokens", "\"src/auth/**\"", "")];
        let refused = |new: &Doc| check_new(new, &open, &[]).unwrap_err();
        let r = refused(&doc("OW-AAAC", "Different work", "", ""));
        assert_eq!(
            (r.code, r.other.as_deref()),
            ("new.id-collision", Some("OW-AAAC"))
        );
        let mut by_slug = doc("OW-BBBB", "Different work", "", "");
        by_slug.slug = open[0].slug.clone();
        assert_eq!(refused(&by_slug).code, "new.slug-collision");
        let r = refused(&doc(
            "OW-BBBB",
            "Session cookies",
            "\"src/auth/session.rs\"",
            "",
        ));
        assert_eq!(
            (r.code, r.other.as_deref()),
            ("new.owns-overlap", Some("OW-AAAC"))
        );
        check_new(
            &doc("OW-BBBB", "Session cookies", "\"src/web/**\"", ""),
            &open,
            &[],
        )
        .unwrap();
    }

    #[test]
    fn distinct_overrides_similarity_only() {
        let open = [doc(
            "OW-AAAD",
            "Refresh expired auth tokens",
            "\"src/auth/**\"",
            "",
        )];
        let mut new = doc("OW-BBBB", "Refresh expired tokens", "", "");
        assert_eq!(check_new(&new, &open, &[]).unwrap_err().code, "new.similar");
        assert_eq!(
            check_new(&new, &[], &open).unwrap_err().code,
            "new.similar",
            "finished work counts"
        );
        new.header.insert("distinct".into(), "server side".into());
        check_new(&new, &open, &[]).unwrap();
        new.header.insert(
            "owns".into(),
            toml::Value::Array(vec!["src/auth/x.rs".into()]),
        );
        assert_eq!(
            check_new(&new, &open, &[]).unwrap_err().code,
            "new.owns-overlap"
        );
    }

    #[test]
    fn similarity_threshold_is_strict() {
        let s =
            |a: &str, b: &str| similarity(&doc("OW-AAAA", a, "", ""), &doc("OW-BBBB", b, "", ""));
        assert_eq!(s("Fix parser bug", "Fix parser panic"), (2, 4));
        assert_eq!(
            s(
                "Parser refuses duplicate ordinals",
                "Parser refuses duplicate ids"
            ),
            (3, 5),
            "0.6 is not above"
        );
        let open = [doc("OW-AAAA", "Parser refuses duplicate ordinals", "", "")];
        check_new(
            &doc("OW-BBBB", "Parser refuses duplicate ids", "", ""),
            &open,
            &[],
        )
        .unwrap();
        assert_eq!(
            s("The parser, of THE tokens", "parser tokens"),
            (2, 2),
            "case, punctuation, stop words"
        );
    }
}

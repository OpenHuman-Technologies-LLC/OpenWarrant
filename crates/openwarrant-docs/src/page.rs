// SPDX-License-Identifier: Apache-2.0
//! One markdown file's marker blocks, examples, sections and code spans.
//! Fence-aware: a marker shown inside a code fence is text.

use openwarrant_doc::refs::anchor;
use std::ops::Range;

pub const END: &str = "<!-- /ow:gen -->";
const START: &str = "<!-- ow:gen";

/// What fills a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Run(String),
    Extract(String),
    Include(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    pub line: usize,
    /// `run="war --help"`, as written.
    pub marker: String,
    pub source: Source,
    /// The bytes between the marker lines.
    pub body: Range<usize>,
}

/// An `ow:example` fence and the output fence after it.
#[derive(Debug, PartialEq, Eq)]
pub struct Example {
    pub line: usize,
    pub cmd: String,
    pub want: String,
}

#[derive(Debug, Default)]
pub struct Page {
    pub blocks: Vec<Block>,
    pub examples: Vec<Example>,
}

struct Fence<'a> {
    mark: &'a str,
    info: &'a str,
    indent: usize,
}

fn fence(line: &str) -> Option<Fence<'_>> {
    let t = line.trim_start();
    let c = t.chars().next().filter(|c| "`~".contains(*c))?;
    let mark = &t[..t.len() - t.trim_start_matches(c).len()];
    let info = t[mark.len()..].trim();
    (mark.len() >= 3 && !(c == '`' && info.contains('`'))).then_some(Fence {
        mark,
        info,
        indent: line.len() - t.len(),
    })
}

impl Fence<'_> {
    fn closed_by(&self, line: &str) -> bool {
        fence(line).is_some_and(|f| f.info.is_empty() && f.mark.starts_with(self.mark))
    }
}

/// A marker line. Four spaces of indent make it markdown code, so not one.
fn marker(line: &str) -> bool {
    let t = line.trim_start();
    line.len() - t.len() < 4 && t.starts_with(START)
}

fn source(line: &str) -> Result<(String, Source), String> {
    let bad = || format!("want {START} run=\"…\" -->, extract=\"…\" or include=\"…\"");
    let inner = line.trim().strip_prefix(START).ok_or_else(bad)?;
    let inner = inner.strip_suffix("-->").ok_or_else(bad)?.trim();
    let (key, value) = inner.split_once("=\"").ok_or_else(bad)?;
    let value = value.strip_suffix('"').ok_or_else(bad)?.to_owned();
    let source = match key {
        _ if value.trim().is_empty() => return Err(bad()),
        "run" => Source::Run(value),
        "extract" => Source::Extract(value),
        "include" => Source::Include(value),
        _ => return Err(bad()),
    };
    Ok((inner.to_owned(), source))
}

/// Whether a text holds a marker line of either kind, fenced or not.
pub fn has_marker(text: &str) -> bool {
    text.lines().any(|l| marker(l) || l.trim() == END)
}

/// Read a file, or say which line is wrong and why.
pub fn parse(text: &str) -> Result<Page, (usize, String)> {
    let mut page = Page::default();
    let (mut off, mut open): (usize, Option<(Fence, usize, String)>) = (0, None);
    let mut block: Option<Block> = None;
    // An `ow:example` fence whose output fence has not come yet.
    let mut example: Option<Example> = None;
    let no_output = |line| (line, "ow:example has no expected-output fence".to_owned());
    for (i, raw) in text.split_inclusive('\n').enumerate() {
        let (n, start) = (i + 1, off);
        off += raw.len();
        let line = raw.trim_end_matches(['\n', '\r']);
        if let Some(b) = &mut block {
            if line.trim() == END {
                b.body.end = start;
                page.blocks.extend(block.take());
            } else if marker(line) {
                return Err((b.line, format!("no end marker before line {n}")));
            }
        } else if let Some((f, at, body)) = &mut open {
            if !f.closed_by(line) {
                let strip = line.len() - line.trim_start().len();
                body.push_str(&line[strip.min(f.indent)..]);
                body.push('\n');
                continue;
            }
            let is_example = f.info.split_whitespace().any(|w| w == "ow:example");
            let (at, body, lang) = (*at, std::mem::take(body), f.info.split(' ').next());
            match example.take() {
                Some(e) if is_example => return Err(no_output(e.line)),
                Some(e) => page.examples.push(Example { want: body, ..e }),
                None if !is_example => {}
                None if !matches!(lang, Some("sh" | "bash" | "shell" | "ow:example")) => {
                    return Err((at, "ow:example runs sh only".into()));
                }
                None => {
                    example = Some(Example {
                        line: at,
                        cmd: body,
                        want: String::new(),
                    });
                }
            }
            open = None;
        } else if let Some(f) = fence(line) {
            open = Some((f, n, String::new()));
        } else if let Some(e) = example.as_ref().filter(|_| !line.trim().is_empty()) {
            return Err(no_output(e.line));
        } else if line.trim() == END {
            return Err((n, "an end marker with no start".into()));
        } else if marker(line) {
            let (marker, source) = source(line).map_err(|e| (n, e))?;
            block = Some(Block {
                line: n,
                marker,
                source,
                body: off..off,
            });
        }
    }
    match (block, example) {
        (Some(b), _) => Err((b.line, "no end marker".into())),
        (_, Some(e)) => Err(no_output(e.line)),
        _ => Ok(page),
    }
}

/// The lines outside fences, numbered from 1.
fn prose(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut open: Option<Fence> = None;
    text.lines().enumerate().filter_map(move |(i, line)| {
        if let Some(f) = &open {
            if f.closed_by(line) {
                open = None;
            }
            return None;
        }
        open = fence(line);
        open.is_none().then_some((i + 1, line))
    })
}

/// The text under the heading whose anchor is `want`, up to the next heading
/// of its level or above.
pub fn section(text: &str, want: &str) -> Option<String> {
    let (want, mut seen) = (anchor(want), std::collections::HashMap::new());
    let (mut from, mut to) = (None, usize::MAX);
    for (n, line) in prose(text) {
        let level = line.bytes().take_while(|b| *b == b'#').count();
        if !(1..=6).contains(&level) || !line[level..].starts_with(' ') {
            continue;
        }
        if let Some((_, l)) = from {
            if level <= l {
                to = n - 1;
                break;
            }
            continue;
        }
        let a = anchor(line[level..].trim().trim_end_matches('#'));
        let nth = seen.entry(a.clone()).or_insert(0);
        if (*nth == 0 && a == want) || (*nth > 0 && format!("{a}-{nth}") == want) {
            from = Some((n, level));
        }
        *nth += 1;
    }
    let (from, _) = from?;
    let lines = text.lines().take(to).skip(from);
    Some(lines.collect::<Vec<_>>().join("\n").trim().to_owned())
}

/// Every one-line code span outside fences.
pub fn spans(text: &str) -> impl Iterator<Item = (usize, &str)> {
    prose(text).flat_map(|(n, line)| {
        let odd = line.split('`').enumerate().filter(|(i, _)| i % 2 == 1);
        odd.map(move |(_, s)| (n, s))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_read_and_fenced_markers_are_text() {
        let t = "a\n<!-- ow:gen run=\"echo \"hi\"\" -->\nold\n<!-- /ow:gen -->\n````md\n```\n<!-- ow:gen run=\"x\" -->\n````\n";
        let p = parse(t).unwrap();
        assert_eq!(p.blocks.len(), 1);
        let b = &p.blocks[0];
        assert_eq!((b.line, &t[b.body.clone()]), (2, "old\n"));
        assert_eq!(b.source, Source::Run("echo \"hi\"".into()));
    }

    #[test]
    fn bad_markers_are_refused_at_their_line() {
        let at = |t: &str| parse(t).unwrap_err().0;
        assert_eq!(at("x\n<!-- ow:gen run=\"a\" -->\nb\n"), 2);
        let two = "<!-- ow:gen run=\"a\" -->\n<!-- ow:gen run=\"b\" -->\n<!-- /ow:gen -->\n";
        assert_eq!(at(two), 1);
        assert_eq!(at("\n<!-- /ow:gen -->\n"), 2);
        assert_eq!(at("<!-- ow:gen exec=\"a\" -->\n<!-- /ow:gen -->\n"), 1);
        assert_eq!(at("<!-- ow:gen run=\"\" -->\n<!-- /ow:gen -->\n"), 1);
    }

    #[test]
    fn an_example_needs_its_output() {
        let p = parse("```sh ow:example\necho a\n```\n\n```text\na\n```\n").unwrap();
        assert_eq!(
            (p.examples[0].cmd.as_str(), p.examples[0].want.as_str()),
            ("echo a\n", "a\n")
        );
        for bad in [
            "```sh ow:example\na\n```\n",
            "```sh ow:example\na\n```\ntext\n```\na\n```\n",
            "```rust ow:example\na\n```\n```\na\n```\n",
        ] {
            assert_eq!(parse(bad).unwrap_err().0, 1, "{bad}");
        }
    }

    #[test]
    fn sections_end_at_their_level() {
        let t = "# A\nx\n## B\nb\n### C\nc\n```\n# not\n```\n## B\nagain\n# D\n";
        assert_eq!(
            section(t, "B").unwrap(),
            "b\n### C\nc\n```\n# not\n```".to_owned()
        );
        assert_eq!(section(t, "b-1").unwrap(), "again");
        assert_eq!(section(t, "Z"), None);
    }
}

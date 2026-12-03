// SPDX-License-Identifier: Apache-2.0
//! ADR amendments as records (OW-ADR-0039): the `war check` rules and
//! `war admin migrate adr-amendments`. The parse is
//! [`openwarrant_core::adr_amendments`]; the context view is
//! [`crate::context::adr`].

use openwarrant_core::AdrRecord;
use openwarrant_core::adr_amendments::{self as am, RULE_OVERSIZE};
use serde::Serialize;

use crate::diagnostic::{Diagnostic, Report};
use crate::repo::{RepoError, Repository};

/// [`check`] over the repository's ADRs; one that will not load is
/// `adr.malformed`'s to report, not this.
pub fn check_repo(repo: &Repository, report: &mut Report) {
    if let Ok(adrs) = repo.load_adrs() {
        check(&adrs.records, report);
    }
}

/// `adr.current-rule-stale`, `adr.amendment-status-inconsistent` (errors)
/// and `adr.oversize` (a warning) over every ADR. Silent on an ADR without
/// amendments or a current rule.
pub fn check(adrs: &[AdrRecord], report: &mut Report) {
    for a in adrs {
        for (rule, message) in am::check(&a.body, crate::context::DEFAULT_BUDGET) {
            let message = format!("{}: {message}", a.local_alias);
            report.push(if rule == RULE_OVERSIZE {
                Diagnostic::warn(rule, a.source.clone(), message)
            } else {
                Diagnostic::error(rule, a.source.clone(), message)
            });
        }
    }
}

/// One ADR the migration would annotate.
#[derive(Debug, Clone, Serialize)]
pub struct Annotated {
    pub source: String,
    /// The drafted record lines, one entry per amendment: `am-N: …`.
    pub drafted: Vec<String>,
    /// Whether a stub `## Current rule` is added.
    pub current_rule_stub: bool,
    /// Written (`--apply`), or only shown.
    pub written: bool,
}

/// `war admin migrate adr-amendments [<ADR>] [--apply]`: draft record lines
/// under each amendment heading that has none, from the heading, and a stub
/// `## Current rule`. A dry run unless `apply`.
///
/// # Errors
/// An ADR that cannot be read or written.
pub fn migrate(
    repo: &Repository,
    only: Option<&str>,
    apply: bool,
) -> Result<(Vec<Annotated>, Report), RepoError> {
    let adrs = repo.load_adrs()?;
    let mut out = Vec::new();
    let mut report = Report::default();
    let only = only.map(|o| o.trim().trim_start_matches("./"));
    for a in adrs
        .records
        .iter()
        .filter(|a| only.is_none_or(|o| o == a.local_alias || o == a.source))
    {
        let path = repo.root.join(&a.source);
        let text = crate::vfs::read_to_string(&path).map_err(|source| RepoError::Io {
            context: format!("could not read {path}"),
            source,
        })?;
        let Some(new) = am::annotate(&text) else {
            continue;
        };
        let before = am::parse(&text);
        let after = am::parse(&new);
        let drafted = after
            .amendments
            .iter()
            .filter(|n| before.amendment(n.n).is_some_and(|b| !b.recorded))
            .map(|n| {
                let mut line = format!(
                    "am-{}: status {}",
                    n.n,
                    n.status.map_or("?", am::AmStatus::as_str)
                );
                if let Some(d) = &n.date {
                    line.push_str(&format!(" · date {d}"));
                }
                let list = |ts: &[am::Target]| {
                    ts.iter()
                        .map(am::Target::show)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                if !n.supersedes.is_empty() {
                    line.push_str(&format!(" · supersedes {}", list(&n.supersedes)));
                }
                if !n.partly_supersedes.is_empty() {
                    line.push_str(&format!(
                        " · partly_supersedes {}",
                        list(&n.partly_supersedes)
                    ));
                }
                line
            })
            .collect();
        let current_rule_stub = before.current_rule.is_none();
        if apply {
            crate::compile::atomic::write_if(
                &path,
                new.as_bytes(),
                &crate::compile::atomic::Prestate::of(text.as_bytes()),
            )
            .map_err(|r| {
                RepoError::Message(format!("{}: {}; nothing was written", a.source, r.rule))
            })?;
        }
        out.push(Annotated {
            source: a.source.clone(),
            drafted,
            current_rule_stub,
            written: apply,
        });
    }
    let known = only.is_none_or(|o| {
        adrs.records
            .iter()
            .any(|a| o == a.local_alias || o == a.source)
    });
    if !known {
        report.push(Diagnostic::error(
            "migrate.adr-unknown",
            only.unwrap_or_default().to_owned(),
            "no ADR has that alias or path",
        ));
    } else {
        report.push(Diagnostic::pass(
            "migrate.adr-amendments",
            format!(
                "{} ADR(s) {}",
                out.len(),
                if apply {
                    "annotated"
                } else {
                    "to annotate (dry run)"
                }
            ),
        ));
    }
    Ok((out, report))
}

/// The terminal rendering.
#[must_use]
pub fn render(found: &[Annotated], apply: bool) -> String {
    if found.is_empty() {
        return "nothing to annotate: every amendment has record lines\n".to_owned();
    }
    let mut s = String::new();
    for a in found {
        s.push_str(&format!(
            "{} {}{}\n",
            if apply { "annotated" } else { "would annotate" },
            a.source,
            if a.current_rule_stub {
                " (+ stub ## Current rule)"
            } else {
                ""
            }
        ));
        for d in &a.drafted {
            s.push_str(&format!("  {d}\n"));
        }
    }
    s.push_str(if apply {
        "Drafted from headings: review the diff, then write the current rule.\n"
    } else {
        "Dry run. `--apply` writes these lines.\n"
    });
    s
}

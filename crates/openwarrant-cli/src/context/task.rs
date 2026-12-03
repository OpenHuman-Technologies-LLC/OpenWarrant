// SPDX-License-Identifier: Apache-2.0
//! Complete task packets over an explicit model and source loader. No model call.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Graph, Refusal};

pub const SCHEMA: &str = "oh.war/task-context/v1";
const MISSING: &str = "context.required-missing";

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceEntry {
    pub id: String,
    pub source: String,
    pub revision: String,
    /// Absent when it is the revision's own digest.
    #[serde(default)]
    pub payload_sha256: String,
    /// Absent for `record`, the usual.
    #[serde(default)]
    pub coverage: String,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Citation {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub source: String,
    pub line: usize,
    pub revision: String,
    pub state: String,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Projection {
    /// Required source text appears once here; citations are metadata only.
    pub markdown: String,
    #[serde(default)]
    pub records: Vec<Citation>,
    #[serde(default)]
    pub diagnostics: Vec<super::Finding>,
    #[serde(default)]
    pub applicability: String,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskPacket {
    pub schema: String,
    pub target: String,
    pub selection_digest: String,
    pub projection: Projection,
    pub source_manifest: Vec<SourceEntry>,
    #[serde(default)]
    pub supplemental_sources: BTreeMap<String, String>,
    #[serde(default)]
    pub qualification_established: bool,
}

fn missing(message: impl Into<String>) -> Refusal {
    Refusal {
        rule: MISSING,
        message: message.into(),
        needed: None,
    }
}

/// Required constraints/dependencies are transitive. Containment never drags
/// unrelated sibling Warrants into a packet through their common parent.
pub fn compile(
    graph: &Graph,
    target: &str,
    mut source: impl FnMut(&str) -> Result<String, String>,
) -> Result<TaskPacket, Refusal> {
    let selected = required_ids(graph, target)?;
    let mut manifest = Vec::new();
    let mut supplemental: BTreeMap<String, String> = BTreeMap::new();
    for id in &selected {
        let unit = graph
            .units
            .get(id)
            .ok_or_else(|| missing(format!("{target}: required record {id} is unavailable")))?;
        let (payload, coverage) = if let Some(text) = &unit.text {
            (
                text.clone(),
                if unit.kind == "x.journal-notes" {
                    "derived-journal-notes"
                } else {
                    "record"
                },
            )
        } else {
            let text = if let Some(text) = supplemental.get(&unit.source) {
                text.clone()
            } else {
                let text = source(&unit.source).map_err(|why| {
                    missing(format!(
                        "{target}: required source {} for {id} is unavailable: {why}",
                        unit.source
                    ))
                })?;
                supplemental.insert(unit.source.clone(), text.clone());
                text
            };
            (text, "whole-source")
        };
        if payload.is_empty() {
            return Err(missing(format!(
                "{target}: required text for {id} is empty"
            )));
        }
        manifest.push(SourceEntry {
            id: id.clone(),
            source: unit.source.clone(),
            revision: unit.revision.clone(),
            payload_sha256: openwarrant_core::format::sha256(payload.as_bytes()),
            coverage: coverage.into(),
        });
    }
    let packet = super::compile_selected(graph, target, &selected)?;
    let projection=Projection {
        markdown:packet.markdown,
        records:packet.records.into_iter().map(|r|Citation{id:r.id,kind:r.kind,source:r.source,line:r.line,revision:r.revision,state:r.state}).collect(),
        diagnostics:packet.diagnostics,
        applicability:"conservative: include declared constraints and their dependencies when stage applicability is not known".into(),
    };
    let binding = serde_jcs::to_vec(
        &serde_json::json!({"projection":packet.selection_digest,"sources":manifest}),
    )
    .map_err(|e| missing(e.to_string()))?;
    let mut digest = SCHEMA.as_bytes().to_vec();
    digest.push(b'\n');
    digest.extend(binding);
    Ok(TaskPacket {
        schema: SCHEMA.into(),
        target: target.into(),
        selection_digest: openwarrant_core::format::sha256(&digest),
        projection,
        source_manifest: manifest,
        supplemental_sources: supplemental,
        qualification_established: false,
    })
}

fn required_ids(
    graph: &Graph,
    target: &str,
) -> Result<std::collections::BTreeSet<String>, Refusal> {
    let seeds = super::resolve(graph, target)?;
    let mut selected = seeds.zero;
    selected.extend(seeds.roots);
    selected.extend(seeds.one.into_keys());
    loop {
        let before = selected.len();
        let current: Vec<_> = selected.iter().cloned().collect();
        for id in current {
            let unit = graph
                .units
                .get(&id)
                .ok_or_else(|| missing(format!("{target}: required record {id} is unavailable")))?;
            if let Some(parent) = &unit.document {
                selected.insert(parent.clone());
                for shared in graph.units.values().filter(|u| {
                    u.document.as_ref() == Some(parent)
                        && !matches!(u.kind.as_str(), "stage" | "milestone" | "item")
                }) {
                    selected.insert(shared.id.clone());
                }
            }
            if unit.work {
                selected.extend(
                    graph
                        .units
                        .values()
                        .filter(|u| u.document.as_deref() == Some(&id))
                        .map(|u| u.id.clone()),
                );
            }
        }
        for edge in &graph.edges {
            if selected.contains(&edge.from)
                && matches!(
                    edge.kind.as_str(),
                    "depends_on" | "implements" | "x.repairs"
                )
            {
                selected.insert(edge.to.clone());
            }
            if selected.contains(&edge.to)
                && matches!(edge.kind.as_str(), "constrains" | "evaluates")
            {
                selected.insert(edge.from.clone());
            }
        }
        if selected.len() == before {
            break;
        }
    }
    // A required relation's revision is part of the contract. This adapter
    // holds one revision per ID; an offline provider may load the pinned one.
    for edge in &graph.edges {
        if selected.contains(&edge.from)
            && selected.contains(&edge.to)
            && let Some(expected) = &edge.to_revision
        {
            let actual = graph.units.get(&edge.to).map(|unit| unit.revision.as_str());
            if actual != Some(expected.as_str()) {
                return Err(missing(format!(
                    "{target}: {} requires {} at {expected}; available revision is {}. Supply the pinned source through the context provider",
                    edge.from,
                    edge.to,
                    actual.unwrap_or("missing")
                )));
            }
        }
    }
    Ok(selected)
}

/// Filesystem adapter. A provider can use `compile` with its own exact sources.
pub fn repository(
    repo: &crate::repo::Repository,
    target: &str,
) -> Result<TaskPacket, crate::repo::RepoError> {
    Ok(given(repo, target)?.packet)
}

/// A packet, with what `war start` keeps beside its claim (t-3c16c W3).
pub struct Given {
    pub packet: TaskPacket,
    /// Each unit's exact text, by id.
    pub text: BTreeMap<String, String>,
    /// What else reaches the work: by a relation, or by declared paths.
    pub reach: Vec<crate::impact::Reach>,
}

/// [`repository`], and what reaches the target from outside its packet.
pub fn given(
    repo: &crate::repo::Repository,
    target: &str,
) -> Result<Given, crate::repo::RepoError> {
    let corpus = crate::corpus::Corpus::new(repo);
    let model = crate::model::build(&corpus)?;
    let mut graph = super::adapter::graph(&corpus, &model);
    for name in ["AGENTS.md", "CLAUDE.md", "CONTEXT.md"] {
        let original = repo.root.join(name);
        if !crate::vfs::exists(&original) {
            continue;
        }
        let canonical = original.canonicalize_utf8().map_err(|e| {
            crate::repo::RepoError::Message(format!("context.required-missing: {name}: {e}"))
        })?;
        let root = repo
            .root
            .canonicalize_utf8()
            .map_err(|e| crate::repo::RepoError::Message(e.to_string()))?;
        let relative=canonical.strip_prefix(&root).map_err(|_|crate::repo::RepoError::Message(format!("context.required-missing: {name} resolves outside this repository; supply it through the trusted context provider")))?;
        let text = crate::vfs::read_regular_to_string(root.as_std_path(), canonical.as_std_path())
            .map_err(|e| {
                crate::repo::RepoError::Message(format!("context.required-missing: {name}: {e}"))
            })?;
        let id = format!("host:{name}");
        graph.add(super::Unit {
            id: id.clone(),
            kind: "instruction".into(),
            source: relative.to_string(),
            line: 1,
            span: [0, text.len()],
            revision: openwarrant_core::format::sha256(text.as_bytes()),
            text: Some(text),
            ..Default::default()
        });
        let seeds = super::resolve(&graph, target)
            .map_err(|e| crate::repo::RepoError::Message(e.to_string()))?;
        for root in seeds.roots {
            graph.edges.push(super::Edge {
                from: id.clone(),
                kind: "constrains".into(),
                to: root,
                to_revision: None,
            });
        }
    }
    let selected =
        required_ids(&graph, target).map_err(|e| crate::repo::RepoError::Message(e.to_string()))?;
    let works: Vec<_> = selected
        .iter()
        .filter_map(|id| graph.units.get(id))
        .filter(|u| u.work)
        .map(|u| (u.id.clone(), u.source.clone()))
        .collect();
    for (alias, document) in works {
        let Some(journal) = super::adapter::evidence_journal(&alias, &document) else {
            continue;
        };
        let path = repo.root.join(&journal);
        if !crate::vfs::exists(&path) {
            continue;
        }
        let notes = (|| -> Result<Option<(String, String)>, String> {
            let raw = crate::vfs::read_anchored_limited(
                repo.root.as_std_path(),
                std::path::Path::new(&journal),
                8 * 1024 * 1024,
            )
            .map_err(|e| e.to_string())?;
            let text = std::str::from_utf8(&raw).map_err(|e| e.to_string())?;
            let parsed = crate::journal_cmd::parse(text).map_err(|e| e.to_string())?;
            let mut projection = String::new();
            for event in parsed
                .events
                .iter()
                .filter(|e| crate::journal_cmd::work_type(&e.event_type) == "work.note_added")
            {
                let Ok(payload) = serde_json::from_str::<serde_json::Value>(&event.payload) else {
                    continue;
                };
                let Some(note) = payload["note"].as_str() else {
                    continue;
                };
                let Some(note_target) = payload["target"].as_str() else {
                    continue;
                };
                if note_target != alias && !selected.contains(note_target) {
                    continue;
                }
                if projection.is_empty() {
                    projection.push_str("# Recorded task notes\n\nDeterministic projection of recorded experience; it grants no authority.\n\n");
                }
                projection.push_str(&format!(
                    "## {} · {} · {}\n\n{}\n\n",
                    event.id, event.actor_ref, event.occurred_at, note
                ));
            }
            Ok((!projection.is_empty())
                .then(|| (openwarrant_core::format::sha256(&raw), projection)))
        })();
        match notes {
            Ok(Some((revision, text))) => {
                let id = format!("runtime-notes:{alias}:{revision}");
                if graph.units.contains_key(&id) {
                    return Err(crate::repo::RepoError::Message("context.required-missing: runtime note projection ID collides with an authored record".into()));
                }
                graph.add(super::Unit {
                    id,
                    kind: "x.journal-notes".into(),
                    title: Some("Recorded task notes".into()),
                    document: Some(alias),
                    source: journal,
                    line: 1,
                    revision,
                    text: Some(text),
                    ..Default::default()
                });
            }
            Ok(None) => {}
            Err(message) => graph.diagnostics.push(super::Finding {
                rule: "context.notes-unavailable".into(),
                record: alias,
                message,
            }),
        }
    }
    let packet = compile(&graph, target, |path| {
        crate::vfs::read_regular_to_string(
            repo.root.as_std_path(),
            repo.root.join(path).as_std_path(),
        )
        .map_err(|e| e.to_string())
    })
    .map_err(|e| crate::repo::RepoError::Message(e.to_string()))?;
    let text = packet
        .source_manifest
        .iter()
        .filter_map(|e| Some((e.id.clone(), graph.units.get(&e.id)?.text.clone()?)))
        .collect();
    let reach = crate::impact::reaching(&model, &graph, target, &packet.source_manifest);
    Ok(Given {
        packet,
        text,
        reach,
    })
}

/// The record header `compile` writes before each record's text in the
/// projection: `> <id> · <kind> · <source>:<line> · sha256:<hex>`.
fn record_header(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("> ")?;
    let mut parts = rest.split(" · ");
    let (id, kind, place, rev) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    (parts.next().is_none() && rev.starts_with("sha256:") && place.contains(':'))
        .then_some((id, kind))
}

/// `war start --json`'s view of a projection: a host instruction file
/// (`AGENTS.md`, `CLAUDE.md`) is named by its path and digest, not inlined,
/// since the agent already holds it, and a section holding nothing but
/// checklist lines (its items follow as records of their own) is dropped.
#[must_use]
pub fn lean_markdown(markdown: &str) -> String {
    let mut out = String::new();
    let mut lines = markdown.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        let Some((_, kind)) = record_header(line.trim_end()) else {
            out.push_str(line);
            continue;
        };
        let mut body = String::new();
        while let Some(next) = lines.peek() {
            if record_header(next.trim_end()).is_some() {
                break;
            }
            body.push_str(lines.next().unwrap_or_default());
        }
        match kind {
            "instruction" => {
                out.push_str(line.trim_end());
                out.push_str(" · not inlined: read the file\n\n");
            }
            // The items are in the answer's `items`, the checks in its `pointers`.
            "item" | "check" => {}
            "section"
                if body.lines().all(|l| {
                    let t = l.trim_start();
                    t.is_empty()
                        || t.starts_with('#')
                        || t.starts_with("- [ ]")
                        || t.starts_with("- [x]")
                }) => {}
            _ => {
                out.push_str(line);
                out.push_str(&body);
            }
        }
    }
    out
}

/// `war start --json`'s answer without what it says twice: the brief's
/// markdown (the text of the same answer), the packet's citation list (its
/// index is in the projection), the empty and the constant fields, and a
/// digest that repeats another. A reader that wants the whole packet asks
/// `war context <id> --json`; over MCP `war_start` keeps all of it.
pub fn lean_start(result: &mut serde_json::Value) {
    if let Some(r) = result.as_object_mut() {
        r.remove("markdown");
    }
    let Some(context) = result.get_mut("context").and_then(|c| c.as_object_mut()) else {
        return;
    };
    if context
        .get("supplemental_sources")
        .and_then(|s| s.as_object())
        .is_some_and(serde_json::Map::is_empty)
    {
        context.remove("supplemental_sources");
    }
    if let Some(p) = context
        .get_mut("projection")
        .and_then(|p| p.as_object_mut())
    {
        p.remove("records");
        p.remove("applicability");
        if p.get("diagnostics")
            .and_then(|d| d.as_array())
            .is_some_and(Vec::is_empty)
        {
            p.remove("diagnostics");
        }
    }
    if let Some(entries) = context
        .get_mut("source_manifest")
        .and_then(|m| m.as_array_mut())
    {
        for e in entries.iter_mut().filter_map(|e| e.as_object_mut()) {
            if e.get("payload_sha256") == e.get("revision") {
                e.remove("payload_sha256");
            }
            if e.get("coverage").and_then(|c| c.as_str()) == Some("record") {
                e.remove("coverage");
            }
        }
    }
}

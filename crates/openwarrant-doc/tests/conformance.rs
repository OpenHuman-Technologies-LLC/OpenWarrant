// SPDX-License-Identifier: Apache-2.0
//! Runs every case in `conformance/format-2/` against its `expected.json`.
//! A key in `expected.json` this runner does not know fails the case, so an
//! expectation can never be silently skipped.

use openwarrant_doc::record::{self, Event};
use openwarrant_doc::{
    Doc, Evaluator, Facts, Git, Phase, check_new, derive, state_after_done, state_to_take,
};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A case is a directory named `NNN-name`; anything else beside them (such
/// as `interop/`, the outward snapshots) is not a case. A numbered directory
/// missing its `expected.json` still fails loudly in `run`.
fn is_case(p: &Path) -> bool {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let b = name.as_bytes();
    p.is_dir() && b.len() > 4 && b[..3].iter().all(u8::is_ascii_digit) && b[3] == b'-'
}

fn cases() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/format-2");
    let mut dirs: Vec<_> = std::fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| is_case(p))
        .collect();
    dirs.sort();
    dirs
}

fn work(case: &Path) -> Vec<Doc> {
    let mut paths: Vec<_> = std::fs::read_dir(case.join("work"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| Doc::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())))
        .collect()
}

fn check(bad: &mut Vec<String>, what: &str, got: Value, want: &Value) {
    if &got != want {
        bad.push(format!("{what}: got {got}, expected {want}"));
    }
}

/// Every mismatch in one case, empty when it conforms.
fn run(case: &Path) -> Vec<String> {
    let exp: Map<String, Value> =
        serde_json::from_str(&std::fs::read_to_string(case.join("expected.json")).unwrap())
            .unwrap();
    let docs = work(case);
    let mut bad = Vec::new();
    let s = |v: &str| Value::String(v.to_owned());
    let ev = |session| Evaluator {
        root: case,
        timeout: Some(Duration::from_secs(30)),
        session,
        performer: "performer",
        ground: None,
    };
    let doc = &docs[0];

    for key in exp.keys() {
        let known = [
            "valid",
            "refusal",
            "conditions",
            "state",
            "state_after_done",
            "evaluated_by_performer",
            "new_refused",
            "names",
            "derived",
            "note",
        ];
        if !known.contains(&key.as_str()) {
            bad.push(format!("unknown expectation {key}"));
        }
    }
    if exp.contains_key("new_refused") {
        for d in &docs {
            if let Err(e) = d.validate(true) {
                bad.push(format!("work document {} invalid: {e}", d.slug));
            }
        }
        let new = Doc::parse(&std::fs::read_to_string(case.join("new.md")).unwrap()).unwrap();
        let outcome = new
            .validate(false)
            .and_then(|()| check_new(&new, &docs, &[]));
        check(
            &mut bad,
            "new_refused",
            Value::Bool(outcome.is_err()),
            &exp["new_refused"],
        );
        if let Some(want) = exp.get("refusal") {
            check(
                &mut bad,
                "refusal",
                outcome.as_ref().err().map_or(Value::Null, |r| s(r.code)),
                want,
            );
        }
        if let Some(want) = exp.get("names") {
            check(
                &mut bad,
                "names",
                outcome
                    .as_ref()
                    .err()
                    .and_then(|r| r.other.as_deref())
                    .map_or(Value::Null, s),
                want,
            );
        }
        return bad;
    }

    if let Some(want) = exp.get("derived") {
        check(&mut bad, "derived", s(&derived(case, &docs)), want);
        return bad;
    }
    assert_eq!(
        docs.len(),
        1,
        "{}: a header case holds one document",
        case.display()
    );
    let valid = doc.validate(true);
    if let Some(want) = exp.get("valid") {
        check(&mut bad, "valid", Value::Bool(valid.is_ok()), want);
    }
    if exp.get("valid") == Some(&Value::Bool(false)) {
        check(
            &mut bad,
            "refusal",
            valid.err().map_or(Value::Null, |r| s(r.code)),
            &exp["refusal"],
        );
        return bad;
    }
    if exp.contains_key("refusal") && !exp.contains_key("evaluated_by_performer") {
        bad.push("a refusal is expected but the header is valid and nothing else refuses".into());
    }
    let start = ev("verifier").evaluate(doc, Phase::Start);
    let done = ev("verifier").evaluate(doc, Phase::Done);
    if let Some(want) = exp.get("conditions") {
        let got = start
            .iter()
            .chain(&done)
            .map(|r| (r.key.clone(), s(&r.outcome.to_string())))
            .collect();
        check(&mut bad, "conditions", Value::Object(got), want);
    }
    if let Some(want) = exp.get("state") {
        check(
            &mut bad,
            "state",
            s(&state_to_take(&start).to_string()),
            want,
        );
    }
    if let Some(want) = exp.get("state_after_done") {
        check(
            &mut bad,
            "state_after_done",
            s(&state_after_done(&done).to_string()),
            want,
        );
    }
    if let Some(want) = exp.get("evaluated_by_performer") {
        let own = ev("performer").evaluate(doc, Phase::Done);
        let agent = own
            .iter()
            .find(|r| r.kind == "prove" && r.refusal.is_some())
            .or(own.first());
        check(
            &mut bad,
            "evaluated_by_performer",
            agent.map_or(Value::Null, |r| s(&r.outcome.to_string())),
            want,
        );
        check(
            &mut bad,
            "refusal",
            agent.and_then(|r| r.refusal).map_or(Value::Null, s),
            &exp["refusal"],
        );
    }
    bad
}

/// The first document's derived state (§7.1), with the `after` id it is blocked on, derived from the case's `work/` and a
/// throwaway git repository holding `record/<id>/*` as event chains, in file
/// order. A chain whose last event closes it is folded into the archive, so
/// the state is read back from there. No lease is held.
fn derived(case: &Path, docs: &[Doc]) -> String {
    let dir = std::env::temp_dir().join(format!(
        "ow-doc-conformance-{}-{}",
        std::process::id(),
        case.file_name().unwrap().to_string_lossy()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let git = Git::new(&dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    let init = std::process::Command::new("git")
        .args(["init", "-q"])
        .arg(&dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .status()
        .unwrap();
    assert!(init.success());
    let mut chains: Vec<_> = std::fs::read_dir(case.join("record"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    chains.sort();
    for chain in chains {
        let id = chain.file_name().unwrap().to_string_lossy().into_owned();
        let mut files: Vec<_> = std::fs::read_dir(&chain)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        for f in files {
            let event = Event::parse(&std::fs::read_to_string(f).unwrap());
            record::append(&git, &id, &event).unwrap();
        }
        if record::closing(&record::events(&git, &id).unwrap()).is_some() {
            record::fold(&git, &id).unwrap();
        }
    }
    let doc = &docs[0];
    let id = doc.id().unwrap();
    let events = record::events(&git, id).unwrap();
    let after: Vec<&str> = doc
        .header
        .get("after")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str())
        .collect();
    let after = record::after_blocker(&git, &after).unwrap();
    let superseded = docs
        .iter()
        .any(|d| d.header.get("supersedes").and_then(|v| v.as_str()) == Some(id));
    let start = Evaluator {
        root: case,
        timeout: Some(Duration::from_secs(30)),
        session: "verifier",
        performer: "performer",
        ground: None,
    }
    .evaluate(doc, Phase::Start);
    let state = derive(&Facts {
        events: &events,
        superseded,
        after,
        start: &start,
        done: None,
        held: false,
    });
    std::fs::remove_dir_all(&dir).unwrap();
    state.to_string()
}

#[test]
fn every_format_2_case_conforms() {
    let cases = cases();
    assert!(cases.len() >= 16, "found {} cases", cases.len());
    let failures: Vec<String> = cases
        .iter()
        .flat_map(|c| {
            run(c)
                .into_iter()
                .map(move |m| format!("{}: {m}", c.file_name().unwrap().to_string_lossy()))
        })
        .collect();
    assert!(
        failures.is_empty(),
        "nonconforming:\n{}",
        failures.join("\n")
    );
}

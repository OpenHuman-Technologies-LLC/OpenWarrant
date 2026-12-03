// SPDX-License-Identifier: Apache-2.0
//! ADR amendments as records (OW-ADR-0039, #451) through the shipped binary:
//! one ADR of 25 amendments where am-15 supersedes am-2 and am-16 partly
//! supersedes am-7. The default context holds the current rule and the
//! amendments in force within its budget, dead text only as stubs;
//! `--history` holds every section's exact bytes; each check fires on its
//! plant and is silent on the clean ADR.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ADR: &str = "docs/adr/atoms/CT-ADR-0001-solver.md";

fn war(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_war"))
        .current_dir(root)
        .env("OPENWARRANT_NO_PROJECTS", "1")
        .env("OPENWARRANT_NO_UPDATE_CHECK", "1")
        .env("OPENWARRANT_NO_CACHE", "1")
        .env("OPENWARRANT_ACTOR", "test")
        .env_remove("SSH_AUTH_SOCK")
        .arg("--root")
        .arg(root)
        .args(args)
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn git(root: &Path, args: &[&str]) {
    let s = Command::new("git")
        .args(["-c", "user.email=t@invalid", "-c", "user.name=t"])
        .args(["-c", "commit.gpgSign=false"])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
}

/// `heading_status` overrides am-10's heading word (the mismatch plant).
fn fixture(am10_heading: &str) -> String {
    let built: Vec<String> = (1..=23)
        .filter(|n| ![2, 20, 21].contains(n))
        .map(|n| format!("am-{n}"))
        .collect();
    let mut s = format!(
        "---\nschema: oh.war/atom/v1\nadr_uuid: 01a239b1-960f-79c5-bec4-5b100977ad19\nlocal_alias: CT-ADR-0001\nrole: adr\njurisdiction: bound\norder: 30\nclassification: internal\nstatus: accepted\n---\n\n# ADR CT-0001: Solver profile\n\n## Status\n\nAccepted 2026-10-01.\n\n## Decision\n\nBASE-DECISION-TEXT the first rule.\n\n## Current rule\nbuilt_from {}\n\nCURRENT-RULE-TEXT the rule as it stands.\n\n",
        built.join(", ")
    );
    for n in 1..=25 {
        let (st, rel) = match n {
            15 => ("accepted", "\nsupersedes am-2"),
            16 => ("accepted", "\npartly_supersedes am-7"),
            20 => ("rejected", ""),
            21 => ("withdrawn", ""),
            24 | 25 => ("proposed", ""),
            _ => ("accepted", ""),
        };
        let head = if n == 10 { am10_heading } else { st };
        s.push_str(&format!(
            "## Amendment {n} ({head} 2026-11-{n:02}) — change {n}\nstatus: {st}\ndate: 2026-11-{n:02}{rel}\n\nAM-{n}-TEXT {}\n\n",
            "detail ".repeat(50)
        ));
    }
    s
}

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ow-adr-am-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q", "."]);
    let out = war(&root, &["init"]);
    assert!(out.status.success(), "{}", text(&out));
    std::fs::create_dir_all(root.join("docs/adr/atoms")).unwrap();
    std::fs::write(root.join(ADR), fixture("accepted")).unwrap();
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "fixture"]);
    root
}

#[test]
fn default_context_is_the_rule_in_force_and_history_is_every_byte() {
    let root = scratch("view");
    let out = war(&root, &["context", "CT-ADR-0001"]);
    assert!(out.status.success(), "{}", text(&out));
    let md = String::from_utf8(out.stdout).unwrap();
    assert!(md.len() <= 16_000, "{} bytes", md.len());
    let listed: Vec<&str> = md
        .lines()
        .filter(|l| l.starts_with('['))
        .filter_map(|l| l.split(' ').nth(1))
        .collect();
    assert_eq!(
        &listed[..4],
        [
            "CT-ADR-0001#lead",
            "CT-ADR-0001#current-rule",
            "CT-ADR-0001#am-23",
            "CT-ADR-0001#am-22"
        ]
    );
    assert!(md.contains("\nCURRENT-RULE-TEXT") && md.contains("\nAM-23-TEXT"));
    // In force but partly superseded: given, and marked.
    assert!(md.contains("\nAM-7-TEXT") && md.contains("[partly superseded by am-16]"));
    // Dead: listed as stubs, their text absent.
    for (n, mark) in [
        (2, "[superseded by am-15]"),
        (20, "[rejected]"),
        (21, "[withdrawn]"),
    ] {
        assert!(
            md.lines()
                .any(|l| l.starts_with(&format!("[S] CT-ADR-0001#am-{n} ")) && l.contains(mark)),
            "am-{n} stub\n{md}"
        );
        assert!(!md.contains(&format!("AM-{n}-TEXT")), "am-{n} text leaked");
    }

    let hist = war(&root, &["context", "CT-ADR-0001", "--history"]);
    assert!(hist.status.success(), "{}", text(&hist));
    let hist = String::from_utf8(hist.stdout).unwrap();
    let source = std::fs::read_to_string(root.join(ADR)).unwrap();
    // Every `##` section, byte for byte.
    let body = source.split_once("\n---\n").unwrap().1;
    for section in body.split("\n## ").skip(1) {
        let section = section.trim_end();
        assert!(
            hist.contains(section),
            "missing from --history: {section:.60}"
        );
    }
    let dated: Vec<usize> = (1..=25)
        .map(|n| hist.find(&format!("\nAM-{n}-TEXT")).unwrap())
        .collect();
    assert!(
        dated.windows(2).all(|w| w[0] < w[1]),
        "amendments in date order"
    );

    let one = war(&root, &["context", "CT-ADR-0001#am-15"]);
    let one = text(&one);
    assert!(one.contains("\nAM-15-TEXT") && one.contains("\nAM-2-TEXT"));
    assert!(!one.contains("AM-3-TEXT"));
    let unknown = war(&root, &["context", "CT-ADR-0001#am-99"]);
    assert!(!unknown.status.success());
    assert!(text(&unknown).contains("context.target-unknown"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn each_check_fires_on_its_plant_and_is_silent_on_the_clean_adr() {
    let root = scratch("check");
    let findings = |root: &Path| -> Vec<String> {
        text(&war(root, &["check"]))
            .lines()
            .filter(|l| l.contains(" adr."))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(findings(&root), Vec::<String>::new());

    std::fs::write(root.join(ADR), fixture("proposed")).unwrap();
    let f = findings(&root);
    assert!(
        f.len() == 1
            && f[0].starts_with("ERROR adr.amendment-status-inconsistent")
            && f[0].contains("am-10"),
        "{f:?}"
    );

    std::fs::write(
        root.join(ADR),
        fixture("accepted").replace(", am-23\n", "\n"),
    )
    .unwrap();
    let f = findings(&root);
    assert!(
        f.len() == 1 && f[0].starts_with("ERROR adr.current-rule-stale") && f[0].contains("am-23"),
        "{f:?}"
    );

    let big = fixture("accepted").replace("AM-5-TEXT", &format!("AM-5-TEXT {}", "x".repeat(9_000)));
    std::fs::write(root.join(ADR), big).unwrap();
    let f = findings(&root);
    assert!(
        f.len() == 1 && f[0].starts_with("WARN adr.oversize"),
        "{f:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

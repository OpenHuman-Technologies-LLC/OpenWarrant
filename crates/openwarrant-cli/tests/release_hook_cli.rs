// SPDX-License-Identifier: Apache-2.0
//! The lean cut (docs/design/lean-cut.md): a handoff is one file, and the
//! release tag is its gate. `war init` installs git's `reference-transaction`
//! hook, and `git tag` itself runs the handoff's checks. Each claim stands
//! beside what it refuses: an unfinished item, a failing check, a dirty tree,
//! a tag that is not HEAD, an unfilled template.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Repo {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
}

fn env(mut c: Command) -> Command {
    c.env("OPENWARRANT_WAR", env!("CARGO_BIN_EXE_war"))
        .env("OPENWARRANT_NO_PROJECTS", "1")
        .env("OPENWARRANT_NO_UPDATE_CHECK", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@localhost")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@localhost")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("SSH_AUTH_SOCK")
        .env_remove("OPENWARRANT_ACTOR");
    c
}

impl Repo {
    fn git(&self, args: &[&str]) -> Output {
        env(Command::new("git"))
            .current_dir(&self.dir)
            .args(args)
            .output()
            .unwrap()
    }
    fn war(&self, args: &[&str]) -> Output {
        env(crate::war_cmd::war())
            .current_dir(&self.dir)
            .args(args)
            .output()
            .unwrap()
    }
    fn write(&self, rel: &str, text: &str) {
        let p = self.dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    fn commit(&self, msg: &str) {
        ok(&self.git(&["add", "-A"]));
        ok(&self.git(&["commit", "-qm", msg]));
    }
    fn tags(&self) -> String {
        String::from_utf8_lossy(&self.git(&["tag", "-l"]).stdout).into_owned()
    }
}

fn text(o: &Output) -> String {
    format!(
        "exit {:?}\n{}{}",
        o.status.code(),
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn ok(o: &Output) -> String {
    assert!(o.status.success(), "{}", text(o));
    text(o)
}

fn no(o: &Output) -> String {
    assert!(!o.status.success(), "{}", text(o));
    text(o)
}

/// A repository on 2.0 with `war init` run and committed, and `hook` a
/// `reference-transaction` hook already there.
fn repo(hook: Option<&str>) -> Repo {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap().join("r");
    std::fs::create_dir_all(&dir).unwrap();
    let r = Repo { _tmp: tmp, dir };
    ok(&r.git(&["init", "-q", "-b", "main"]));
    r.write("README.md", "# r\n");
    r.commit("start");
    if let Some(h) = hook {
        let p = r.dir.join(".git/hooks/reference-transaction");
        std::fs::write(&p, h).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    ok(&r.war(&["init"]));
    r.commit("init");
    r
}

const ITEMS: &str = "Read: the items.\n\nShip a greeting.\n\n## 1. Greet\nWhere: greet.txt\ncheck: test -f greet.txt\n- done\n\n## 2. Wave\ncheck: test -f wave.txt\nOut of scope: anything else\n";

/// `war new --handoff`, then its body replaced by [`ITEMS`] and committed.
fn handoff(r: &Repo) -> (String, PathBuf) {
    let out = ok(&r.war(&["new", "--handoff", "Ship a greeting"]));
    let rel = "work/ship-a-greeting.md";
    let path = r.dir.join(rel);
    let file = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{rel}: {e}\n{out}"));
    let head = &file[..file.rfind("+++\n").unwrap() + 4];
    std::fs::write(&path, format!("{head}{ITEMS}")).unwrap();
    r.commit("handoff");
    (rel.to_owned(), path)
}

fn mark_done(path: &Path) {
    let t = std::fs::read_to_string(path).unwrap();
    std::fs::write(
        path,
        t.replace(
            "Out of scope: anything else\n",
            "Out of scope: anything else\n- done\n",
        ),
    )
    .unwrap();
}

#[test]
fn init_installs_the_hook_and_writes_nothing_for_agents_unless_asked() {
    let r = repo(None);
    let hook = std::fs::read_to_string(r.dir.join(".git/hooks/reference-transaction")).unwrap();
    assert!(hook.contains("# openwarrant: war hook tag"), "{hook}");
    assert!(!r.dir.join("AGENTS.md").exists());
    assert!(!r.dir.join("work/next").exists());
    assert!(!r.dir.join(".mcp.json").exists());
    let out = ok(&r.war(&["init", "--agents"]));
    assert!(out.contains("for agents: wrote"), "{out}");
    let agents = std::fs::read_to_string(r.dir.join("AGENTS.md")).unwrap();
    assert!(agents.contains("<!-- openwarrant:begin -->"), "{agents}");
}

#[test]
fn the_template_is_refused_until_its_item_has_a_check() {
    let r = repo(None);
    ok(&r.war(&["new", "--handoff", "Ship a greeting"]));
    let file = std::fs::read_to_string(r.dir.join("work/ship-a-greeting.md")).unwrap();
    assert!(file.contains("kind = \"handoff\""), "{file}");
    assert!(file.contains("## 1. "), "{file}");
    let out = no(&r.war(&["check"]));
    assert!(
        out.contains("handoff.no-check") || out.contains("check.document"),
        "{out}"
    );
    let report =
        std::fs::read_to_string(r.dir.join(".git/ow/reports/check.txt")).unwrap_or_default();
    assert!(
        out.contains("handoff.no-check") || report.contains("handoff.no-check"),
        "{out}{report}"
    );
}

#[test]
fn a_release_tag_is_refused_until_every_item_is_done_and_every_check_passes() {
    let r = repo(None);
    let (_, path) = handoff(&r);
    // Item 2 has no `- done`: refused, no tag written.
    let out = no(&r.git(&["tag", "v1.0.0"]));
    assert!(
        out.contains("tag.unfinished") && out.contains("item 2 (Wave)"),
        "{out}"
    );
    assert!(!out.contains("item 1 (Greet)"), "item 1 says done: {out}");
    assert_eq!(r.tags(), "");
    // Both done, neither file there: both checks FAIL, by name.
    mark_done(&path);
    r.commit("wave done");
    let out = no(&r.git(&["tag", "-a", "v1.0.0", "-m", "release"]));
    assert!(
        out.contains("FAIL  test -f greet.txt") && out.contains("FAIL  test -f wave.txt"),
        "{out}"
    );
    assert!(out.contains("tag.check"), "{out}");
    assert_eq!(r.tags(), "");
    // A tag that is no release passes untouched.
    ok(&r.git(&["tag", "nightly"]));
    // Both files committed: the tag is made, and says what passed.
    r.write("greet.txt", "hi\n");
    r.write("wave.txt", "o/\n");
    r.commit("greet and wave");
    let out = ok(&r.git(&["tag", "-a", "v1.0.0", "-m", "release"]));
    assert!(
        out.contains("PASS  test -f greet.txt") && out.contains("2 checks PASS"),
        "{out}"
    );
    assert!(r.tags().contains("v1.0.0"));
    // The same tree again: the passes are reused, nothing reruns.
    let out = ok(&r.git(&["tag", "v1.0.1"]));
    assert!(out.contains("passed on this tree before"), "{out}");
    assert!(!out.contains("FAILed on this tree before"), "{out}");
}

#[test]
fn a_pass_after_a_fail_on_the_same_tree_says_so() {
    // Argos 0.8 trial 9 round 2: refused on a tree, then passed on the same
    // tree under another environment. The tag is made; the pass says so.
    let r = repo(None);
    let (_, path) = handoff(&r);
    let t = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, t.replace("test -f wave.txt", "test -f .git/ready")).unwrap();
    mark_done(&path);
    r.write("greet.txt", "hi\n");
    r.commit("done, with a check outside the tree");
    let out = no(&r.git(&["tag", "-a", "v1.0.0", "-m", "release"]));
    assert!(out.contains("FAIL  test -f .git/ready"), "{out}");
    std::fs::write(r.dir.join(".git/ready"), "").unwrap();
    let out = ok(&r.git(&["tag", "-a", "v1.0.0", "-m", "release"]));
    assert!(
        out.contains("PASS  test -f .git/ready") && out.contains("(FAILed on this tree before)"),
        "{out}"
    );
    assert!(!out.contains("greet.txt  0s  (FAILed"), "{out}");
    let pass = std::fs::read_dir(r.dir.join(".git/ow/pass"))
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .find(|p| p.starts_with("test -f .git/ready\n"))
        .unwrap();
    assert!(pass.ends_with("after a FAIL on this tree\n"), "{pass}");
}

#[test]
fn a_release_tag_is_refused_over_a_dirty_tree_and_off_head() {
    let r = repo(None);
    let (_, path) = handoff(&r);
    mark_done(&path);
    r.write("greet.txt", "hi\n");
    r.write("wave.txt", "o/\n");
    r.commit("all done");
    r.write("README.md", "# changed\n");
    let out = no(&r.git(&["tag", "v2.0.0"]));
    assert!(out.contains("tag.dirty"), "{out}");
    ok(&r.git(&["checkout", "--", "README.md"]));
    let out = no(&r.git(&["tag", "v2.0.0", "HEAD~1"]));
    assert!(out.contains("tag.not-head"), "{out}");
    assert_eq!(r.tags(), "");
    ok(&r.git(&["tag", "v2.0.0"]));
}

#[test]
fn brief_prints_the_current_item_and_done_closes_the_handoff() {
    let r = repo(None);
    let (rel, path) = handoff(&r);
    let out = ok(&r.war(&["brief"]));
    assert!(
        out.contains("1 of 2 items done") && out.contains("## 2. Wave"),
        "{out}"
    );
    assert!(!out.contains("## 1. Greet"), "{out}");
    mark_done(&path);
    r.commit("wave done");
    let id = std::fs::read_to_string(&path)
        .unwrap()
        .lines()
        .find_map(|l| {
            l.strip_prefix("id = \"")
                .map(|s| s.trim_end_matches('"').to_owned())
        })
        .unwrap();
    let out = no(&r.war(&["done", &id]));
    assert!(out.contains("FAIL  test -f greet.txt"), "{out}");
    r.write("greet.txt", "hi\n");
    r.write("wave.txt", "o/\n");
    r.commit("greet and wave");
    // `war done` with no id finds it: every item says done.
    let out = ok(&r.war(&["done"]));
    assert!(out.contains(&format!("{id} done")), "{out}");
    assert!(
        !r.dir.join(&rel).exists(),
        "closed: the file is removed (§7.3)"
    );
    // Closed: a later release tag no longer runs its checks.
    std::fs::remove_file(r.dir.join("greet.txt")).unwrap();
    r.commit("greet gone");
    ok(&r.git(&["tag", "v3.0.0"]));
}

#[test]
fn an_existing_hook_runs_first_and_can_still_refuse() {
    let mine = "#!/bin/sh\ncat >/dev/null\n[ \"$1\" = prepared ] || exit 0\n[ -e no-tags ] && exit 1\ntouch \"$(git rev-parse --git-dir)/mine-ran\"\nexit 0\n";
    let r = repo(Some(mine));
    assert!(
        r.dir
            .join(".git/hooks/reference-transaction.openwarrant-chained")
            .exists()
    );
    ok(&r.git(&["tag", "nightly"]));
    assert!(r.dir.join(".git/mine-ran").exists());
    r.write("no-tags", "");
    let out = no(&r.git(&["tag", "nightly-2"]));
    assert!(!r.tags().contains("nightly-2"), "{out}");
}

#[test]
fn new_says_it_committed_the_template_and_a_handoff_may_name_files_to_create() {
    let r = repo(None);
    let out = ok(&r.war(&["new", "--handoff", "Ship a greeting"]));
    assert!(out.contains("committed work/ship-a-greeting.md"), "{out}");
    let r = repo(None);
    let (_, path) = handoff(&r);
    let t = std::fs::read_to_string(&path).unwrap();
    // A path under a directory the repository has, so it is checked at all.
    r.write("docs/a.md", "# a\n");
    let named = t.replace("Where: greet.txt", "Where: `docs/greet.md`, new");
    std::fs::write(&path, named).unwrap();
    r.commit("a file the work will create");
    let out = ok(&r.war(&["check"]));
    assert!(out.starts_with("exit Some(0)\nok: "), "{out}");
    // The same missing file named outside a handoff is still stale.
    r.write("NOTES.md", "See `docs/greet.md`.\n");
    r.commit("notes");
    let out = no(&r.war(&["check"]));
    assert!(
        out.contains("NOTES.md:1 docs/greet.md (no such file)"),
        "{out}"
    );
    assert!(!out.contains("ship-a-greeting.md:"), "{out}");
}

#[test]
fn a_baseline_keeps_each_checks_result_and_the_gate_says_how_it_ended_before() {
    // Argos 0.8 trial 10 round 1: a check that fails before any work, for a
    // reason the work does not touch, cost the implementer 12 steps.
    let r = repo(None);
    let (_, path) = handoff(&r);
    let t = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, t.replace("test -f wave.txt", "test -f README.md")).unwrap();
    r.commit("a check that passes before the work");
    let out = ok(&r.war(&["check", "--baseline"]));
    assert!(out.contains("FAIL  test -f greet.txt"), "{out}");
    assert!(out.contains("PASS  test -f README.md"), "{out}");
    assert!(
        out.contains("1 of 2 checks do not PASS before any work"),
        "{out}"
    );
    assert!(out.contains("is a trap"), "{out}");
    // The baseline is no PASS to reuse: the gate still runs both.
    mark_done(&path);
    std::fs::remove_file(r.dir.join("README.md")).unwrap();
    r.commit("done, with README gone and no greeting");
    let out = no(&r.git(&["tag", "-a", "v1.0.0", "-m", "release"]));
    assert!(
        out.contains("FAIL  test -f greet.txt")
            && out.contains("(it also failed before any work, on tree"),
        "{out}"
    );
    assert!(
        out.contains("FAIL  test -f README.md")
            && out.contains("(it PASSed before the work, on tree"),
        "{out}"
    );
    assert!(!out.contains("passed on this tree before"), "{out}");
    // No handoff with a check: nothing to run, said so.
    let bare = repo(None);
    let out = no(&bare.war(&["check", "--baseline"]));
    assert!(out.contains("baseline.none"), "{out}");
}

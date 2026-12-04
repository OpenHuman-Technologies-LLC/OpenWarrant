// SPDX-License-Identifier: Apache-2.0
//! `war init` — initialize repository configuration and directories (SAS §71.1).

use std::fmt;
use std::fs;

use camino::{Utf8Path, Utf8PathBuf};

pub mod ci;
pub mod guided;
pub mod schema_seed;
use openwarrant_core::{Namespace, RepositoryConfig};

/// The repository configuration file name (§60).
pub const CONFIG_FILE: &str = "openwarrant.toml";

#[derive(Debug)]
pub enum InitError {
    Namespace(openwarrant_core::ConfigError),
    AlreadyInitialized {
        path: Utf8PathBuf,
    },
    RootMissing {
        path: Utf8PathBuf,
    },
    NonUtf8Path,
    Io {
        context: String,
        source: std::io::Error,
    },
    Serialize(toml::ser::Error),
    /// `--baseline` (or the guided answer) names nothing that is a commit in
    /// this history. Refused before anything is written (OW-WAR-0124).
    Baseline {
        named: String,
        why: String,
    },
    /// `--ci` could not write its workflow; said in full.
    Ci(String),
}

impl fmt::Display for InitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Namespace(source) => write!(f, "{source}"),
            Self::AlreadyInitialized { path } => write!(
                f,
                "{path} already exists; refusing to overwrite an initialized repository. \
                 Delete it deliberately if you intend to reinitialize."
            ),
            Self::RootMissing { path } => write!(f, "repository root {path} does not exist"),
            Self::NonUtf8Path => write!(f, "the current directory is not valid UTF-8"),
            Self::Io { context, source } => write!(f, "{context}: {source}"),
            Self::Serialize(source) => write!(f, "could not serialize configuration: {source}"),
            Self::Baseline { named, why } => write!(
                f,
                "--baseline {named:?} is refused: {why}. The adoption baseline is a commit \
                 in this repository's history; nothing was written"
            ),
            Self::Ci(why) => write!(f, "{why}"),
        }
    }
}

impl InitError {
    /// The rule a refusal is named by: `war init --dry-run` says `would
    /// refuse: <rule>`, and the report carries it.
    #[must_use]
    pub fn rule(&self) -> &'static str {
        match self {
            Self::Namespace(_) => "init.namespace",
            Self::AlreadyInitialized { .. } => "init.already-initialized",
            Self::RootMissing { .. } => "init.root-missing",
            Self::NonUtf8Path => "init.non-utf8-path",
            Self::Io { .. } => "init.io",
            Self::Serialize(_) => "init.serialize",
            Self::Baseline { .. } => "init.baseline",
            Self::Ci(_) => "init.ci",
        }
    }
}

impl std::error::Error for InitError {}

pub fn run(
    namespace: &str,
    name: Option<&str>,
    root: Option<Utf8PathBuf>,
) -> Result<(), InitError> {
    run_with(namespace, name, root, Baseline::Head, true).map(|_| ())
}

/// `war init --schemas`: the schemas the binary holds, checked against `root`
/// before anything is written (W1.4). The schemas live in the binary, and a
/// repository holds a copy only when someone asks for one.
pub fn prepare_schemas(root: &Utf8Path) -> Result<schema_seed::Seed, InitError> {
    schema_seed::Seed::prepare(root)
}

/// The first hint plain `war init` prints (t-67ed): most work starts as a
/// ticket, and nothing in that loop needs a signature. The `--program`
/// scaffold does not print it — its three lines are pinned (99-init,
/// 59-adoption), and asking for the scaffold is asking for the authority layer.
pub const START_HINT: &str = "start: ordinary coding needs no ticket and no Warrant. To track work: \
     `war create \"what this work accomplishes\" --item \"...\"`, `war start`, `war done --note \"...\"`; \
     no signature needed. Agents run `war view prime` first.";

/// The namespace `war init` uses when none is given (M9): derived from a
/// name, so a script or an agent's shell never has to invent one and a
/// terminal is never asked. The words of `name` (split at anything that is
/// not a letter or digit, and at a lower-to-upper camelCase step): one word
/// is that word, uppercased, at most eight characters; several are their
/// initials. Letters and digits only, so the result always parses as a
/// namespace; nothing usable gives `WORK`. `letters_only` drops digits, for
/// `--program`, whose namespace prefixes `<NS>-SAS-RQ-001`.
#[must_use]
pub fn derive_namespace(name: &str, letters_only: bool) -> String {
    let keep = |c: char| c.is_ascii_alphabetic() || (!letters_only && c.is_ascii_digit());
    let mut words: Vec<String> = Vec::new();
    for token in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut word = String::new();
        let mut prev_lower = false;
        for c in token.chars() {
            if c.is_ascii_uppercase() && prev_lower && !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
            if keep(c) {
                word.push(c.to_ascii_uppercase());
            }
        }
        if !word.is_empty() {
            words.push(word);
        }
    }
    let derived: String = match words.as_slice() {
        [] => String::new(),
        [one] => one.chars().take(8).collect(),
        many => many.iter().filter_map(|w| w.chars().next()).collect(),
    };
    if derived.is_empty() {
        "WORK".to_owned()
    } else {
        derived
    }
}

/// The project name `war init` uses when `--name` is not given, and where it
/// came from: the git remote's repository name, then a package manifest
/// (Cargo `[workspace.package]` or `[package]`, `package.json`,
/// `pyproject.toml`), then the directory.
#[must_use]
pub fn detect_name(root: &Utf8Path) -> (String, &'static str) {
    if let Some(n) = remote_name(root) {
        return (n, "the git remote");
    }
    if let Some((n, file)) = manifest_name(root) {
        return (n, file);
    }
    (
        root.file_name().unwrap_or("openwarrant").to_owned(),
        "the directory name",
    )
}

fn remote_name(root: &Utf8Path) -> Option<String> {
    let url = git_line(root, &["remote", "get-url", "origin"]).or_else(|| {
        let first = git_line(root, &["remote"])?.lines().next()?.to_owned();
        git_line(root, &["remote", "get-url", &first])
    })?;
    let last = url.trim().trim_end_matches('/').rsplit(['/', ':']).next()?;
    let name = last.strip_suffix(".git").unwrap_or(last).trim();
    (!name.is_empty()).then(|| name.to_owned())
}

fn manifest_name(root: &Utf8Path) -> Option<(String, &'static str)> {
    let read = |f: &str| fs::read_to_string(root.join(f)).ok();
    let usable = |n: &str| (!n.trim().is_empty()).then(|| n.trim().to_owned());
    if let Some(v) = read("Cargo.toml").and_then(|t| toml::from_str::<toml::Value>(&t).ok()) {
        let name = v
            .get("workspace")
            .and_then(|w| w.get("package"))
            .and_then(|p| p.get("name"))
            .or_else(|| v.get("package").and_then(|p| p.get("name")))
            .and_then(toml::Value::as_str)
            .and_then(usable);
        if let Some(n) = name {
            return Some((n, "Cargo.toml"));
        }
    }
    if let Some(v) =
        read("package.json").and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    {
        let name = v["name"]
            .as_str()
            .map(|n| n.rsplit('/').next().unwrap_or(n))
            .and_then(usable);
        if let Some(n) = name {
            return Some((n, "package.json"));
        }
    }
    if let Some(v) = read("pyproject.toml").and_then(|t| toml::from_str::<toml::Value>(&t).ok()) {
        let name = v
            .get("project")
            .and_then(|p| p.get("name"))
            .or_else(|| {
                v.get("tool")
                    .and_then(|t| t.get("poetry"))
                    .and_then(|p| p.get("name"))
            })
            .and_then(toml::Value::as_str)
            .and_then(usable);
        if let Some(n) = name {
            return Some((n, "pyproject.toml"));
        }
    }
    None
}

/// `openwarrant.toml` as `war init` writes it: only the keys that differ
/// from a configuration with every default. `war admin config --effective`
/// prints the rest.
fn minimal_config(config: &RepositoryConfig) -> Result<String, toml::ser::Error> {
    fn prune(v: &mut toml::Value, base: &toml::Value) {
        if let (toml::Value::Table(t), toml::Value::Table(b)) = (&mut *v, base) {
            let keys: Vec<String> = t.keys().cloned().collect();
            for k in keys {
                match b.get(&k) {
                    Some(bv) if t[&k] == *bv => {
                        t.remove(&k);
                    }
                    Some(bv) => {
                        prune(t.get_mut(&k).expect("key listed"), bv);
                        if matches!(&t[&k], toml::Value::Table(x) if x.is_empty())
                            && matches!(bv, toml::Value::Table(_))
                        {
                            t.remove(&k);
                        }
                    }
                    None => zeroes(t.get_mut(&k).expect("key listed")),
                }
            }
        }
    }
    // A table the all-default file omits (`[perform]`): its zero values are
    // what an absent key reads as.
    fn zeroes(v: &mut toml::Value) {
        if let toml::Value::Table(t) = v {
            t.retain(|_, x| {
                zeroes(x);
                !matches!(x, toml::Value::Integer(0) | toml::Value::Boolean(false))
                    && !matches!(x, toml::Value::String(s) if s.is_empty())
                    && !matches!(x, toml::Value::Array(a) if a.is_empty())
                    && !matches!(x, toml::Value::Table(t) if t.is_empty())
            });
        }
    }
    let base = RepositoryConfig::new(
        config.project.name.clone(),
        config.project.namespace.clone(),
    );
    let mut full = toml::Value::try_from(config)?;
    let base = toml::Value::try_from(&base)?;
    prune(&mut full, &base);
    // `schema` and `[project]` always stay: they say what the file is.
    if let (toml::Value::Table(t), toml::Value::Table(b)) = (&mut full, &base) {
        for k in ["schema", "project"] {
            if let Some(v) = b.get(k) {
                let keep = t.entry(k).or_insert_with(|| v.clone());
                if let (toml::Value::Table(kt), toml::Value::Table(bt)) = (keep, v) {
                    for (pk, pv) in bt {
                        kt.entry(pk.clone()).or_insert_with(|| pv.clone());
                    }
                }
            }
        }
    }
    let minimal = toml::to_string_pretty(&full)?;
    // Only what reads back as the same configuration is written short.
    match toml::from_str::<RepositoryConfig>(&minimal) {
        Ok(back) if back == *config => Ok(minimal),
        _ => toml::to_string_pretty(config),
    }
}

/// The directory `war init` acts on: `--root`, else the current directory.
pub fn init_root(root: Option<Utf8PathBuf>) -> Result<Utf8PathBuf, InitError> {
    match root {
        Some(path) => Ok(path),
        None => {
            let cwd = std::env::current_dir().map_err(|source| InitError::Io {
                context: "could not read the current directory".to_owned(),
                source,
            })?;
            Utf8PathBuf::from_path_buf(cwd).map_err(|_| InitError::NonUtf8Path)
        }
    }
}

/// Which commit `war init` records as the adoption baseline (OW-WAR-0124).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Baseline<'a> {
    /// HEAD, when the repository has commits; nothing when it has none.
    Head,
    /// `--baseline <commit>`: resolved to a full id, and refused unless it is
    /// a commit in HEAD's history.
    Named(&'a str),
    /// Record none now. The guided setup asks in its own step, after the
    /// scaffold, and writes `[adoption]` from the answer.
    Deferred,
}

/// What `git` says about the directory `war init` runs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum History {
    /// `git` could not be run at all: not installed, or not on PATH.
    NoGit(String),
    /// Not inside any git work tree.
    Outside,
    /// Inside a work tree — this directory's own, or an enclosing one. With
    /// commits, HEAD's full id and how many commits it has.
    Inside { head: Option<(String, u64)> },
}

fn git(root: &Utf8Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    std::process::Command::new("git")
        .arg("-C")
        .arg(root.as_str())
        .args(args)
        .output()
}

fn git_line(root: &Utf8Path, args: &[&str]) -> Option<String> {
    git(root, args)
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// Read the history `war init` is about to adopt. Reads only.
#[must_use]
pub fn history(root: &Utf8Path) -> History {
    let inside = match git(root, &["rev-parse", "--is-inside-work-tree"]) {
        Ok(out) => out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "true",
        Err(e) => return History::NoGit(e.to_string()),
    };
    if !inside {
        return History::Outside;
    }
    let head = git_line(root, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]).map(|id| {
        // R-002: read once, at init. A count git cannot give is not zero
        // commits; HEAD resolved, so there is at least one.
        let count = git_line(root, &["rev-list", "--count", "HEAD"])
            .and_then(|n| n.parse::<u64>().ok())
            .unwrap_or(1);
        (id, count)
    });
    History::Inside { head }
}

/// Resolve a named commit to its full id, refusing anything that is not a
/// commit in HEAD's history: a baseline outside the history `war admin telemetry`
/// walks would silently hide or invent untracked work.
pub fn resolve_baseline(root: &Utf8Path, named: &str) -> Result<String, InitError> {
    let refuse = |why: &str| InitError::Baseline {
        named: named.to_owned(),
        why: why.to_owned(),
    };
    let trimmed = named.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.contains(char::is_whitespace) {
        return Err(refuse("it is not a commit name"));
    }
    let head = match history(root) {
        History::NoGit(e) => return Err(refuse(&format!("git could not be run ({e})"))),
        History::Outside => return Err(refuse("this directory is not a git repository")),
        History::Inside { head: None } => {
            return Err(refuse(
                "this repository has no commits yet, so there is no history to name",
            ));
        }
        History::Inside {
            head: Some((head, _)),
        } => head,
    };
    let id = git_line(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{trimmed}^{{commit}}"),
        ],
    )
    .ok_or_else(|| refuse("it does not name a commit in this repository"))?;
    let ancestor = git(root, &["merge-base", "--is-ancestor", &id, &head])
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ancestor {
        return Err(refuse(&format!("{id} is not in HEAD's history")));
    }
    Ok(id)
}

/// The conventional places an existing ADR corpus lives, holding at least
/// one file `war admin migrate` would read (`NNNN-*.md`). Found, never imported.
#[must_use]
pub fn adr_dirs(root: &Utf8Path) -> Vec<&'static str> {
    ["docs/adr", "doc/adr", "adr"]
        .into_iter()
        .filter(|dir| {
            root.join(dir).read_dir_utf8().is_ok_and(|rd| {
                rd.filter_map(Result::ok).any(|e| {
                    let name = e.file_name();
                    let b = name.as_bytes();
                    e.path().is_file()
                        && name.ends_with(".md")
                        && b.len() > 5
                        && b[..4].iter().all(u8::is_ascii_digit)
                        && b[4] == b'-'
                })
            })
        })
        .collect()
}

/// The one line that points at an existing ADR corpus. §96's import is a
/// separate, deliberate act; `war init` names the command and runs nothing.
#[must_use]
pub fn migrate_line(dir: &str, baseline: Option<&str>) -> String {
    match baseline {
        Some(id) => format!(
            "existing ADRs in {dir}/: `war admin migrate --corpus {dir} --commit {id}` would import \
             them (§96); nothing was imported"
        ),
        None => format!(
            "existing ADRs in {dir}/: once they are committed, `war admin migrate --corpus {dir} \
             --commit <commit>` would import them (§96); nothing was imported"
        ),
    }
}

/// Record `[adoption] baseline` in an initialized repository that has none —
/// the guided setup's Baseline answer. Written once: a recorded baseline is
/// left as it is. Returns the full id recorded, or `None` when one already
/// was.
pub fn adopt(root: &Utf8Path, named: &str) -> Result<Option<String>, InitError> {
    let id = resolve_baseline(root, named)?;
    let config_path = root.join(CONFIG_FILE);
    let text = fs::read_to_string(&config_path).map_err(|source| InitError::Io {
        context: format!("could not read {config_path}"),
        source,
    })?;
    let recorded = toml::from_str::<toml::Value>(&text)
        .ok()
        .is_some_and(|v| v.get("adoption").is_some());
    if recorded {
        return Ok(None);
    }
    let sep = if text.ends_with('\n') { "\n" } else { "\n\n" };
    fs::write(
        &config_path,
        format!("{text}{sep}[adoption]\nbaseline = \"{id}\"\n"),
    )
    .map_err(|source| InitError::Io {
        context: format!("could not write {config_path}"),
        source,
    })?;
    // The first Warrant's Basis says what the baseline means, when it is
    // still the draft the scaffold wrote.
    let namespace = toml::from_str::<toml::Value>(&text).ok().and_then(|v| {
        v.get("project")?
            .get("namespace")?
            .as_str()
            .map(str::to_owned)
    });
    if let Some(ns) = namespace {
        let dir = root.join("docs/warrants").join(format!("{ns}-WAR-0001"));
        let basis = dir.join("atoms/20-basis.md");
        if !dir.join("authorization.toml").exists()
            && let Ok(body) = fs::read_to_string(&basis)
            && !body.contains("## Adoption baseline")
            && body.contains("\n## Prerequisites\n")
        {
            let section = baseline_block(ADOPT_BASIS, Some(&id));
            let start = section.find("## Adoption baseline").unwrap_or(0);
            let end = section.find("## Prerequisites\n").unwrap_or(section.len());
            let updated = body.replacen(
                "\n## Prerequisites\n",
                &format!("\n{}## Prerequisites\n", &section[start..end]),
                1,
            );
            fs::write(&basis, updated).map_err(|source| InitError::Io {
                context: format!("could not write {basis}"),
                source,
            })?;
        }
    }
    Ok(Some(id))
}

/// Render the template's `{{#baseline}}…{{/baseline}}` block: kept, with the
/// id filled in, when there is a baseline; removed whole, markers and all,
/// when there is none — so a repository with no commits gets the bytes it
/// always got.
fn baseline_block(template: &str, baseline: Option<&str>) -> String {
    const OPEN: &str = "{{#baseline}}\n";
    const CLOSE: &str = "{{/baseline}}\n";
    let (Some(start), Some(end)) = (template.find(OPEN), template.find(CLOSE)) else {
        return template.to_owned();
    };
    match baseline {
        Some(id) => format!(
            "{}{}{}",
            &template[..start],
            template[start + OPEN.len()..end].replace("{{baseline}}", id),
            &template[end + CLOSE.len()..]
        ),
        None => format!("{}{}", &template[..start], &template[end + CLOSE.len()..]),
    }
}

/// `war init` with a chosen baseline. Returns the baseline recorded, if any.
/// `start_hint` prints [`START_HINT`] directly under the `initialized` line,
/// so the ticket start is the first thing a person reads after it.
pub fn run_with(
    namespace: &str,
    name: Option<&str>,
    root: Option<Utf8PathBuf>,
    baseline: Baseline<'_>,
    start_hint: bool,
) -> Result<Option<String>, InitError> {
    run_with_output(namespace, name, root, baseline, start_hint, &mut |line| {
        println!("{line}");
    })
}

/// Capture setup details for the CLI's single JSON response.
pub(crate) fn run_with_messages(
    namespace: &str,
    name: Option<&str>,
    root: Option<Utf8PathBuf>,
    baseline: Baseline<'_>,
    start_hint: bool,
) -> Result<Vec<String>, InitError> {
    let mut messages = Vec::new();
    run_with_output(namespace, name, root, baseline, start_hint, &mut |line| {
        messages.push(line);
    })?;
    Ok(messages)
}

/// What `war init` settles before it writes anything: the root, the
/// configuration it would write and the adoption baseline. Every refusal that
/// does not depend on a write is raised here, so `--dry-run` raises the same.
struct Prepared {
    root: Utf8PathBuf,
    config_path: Utf8PathBuf,
    config: RepositoryConfig,
    recorded: Option<String>,
    found: History,
}

fn prepare(
    namespace: &str,
    name: Option<&str>,
    root: Option<Utf8PathBuf>,
    baseline: Baseline<'_>,
) -> Result<Prepared, InitError> {
    let root = match root {
        Some(path) => path,
        None => {
            let cwd = std::env::current_dir().map_err(|source| InitError::Io {
                context: "could not read the current directory".to_owned(),
                source,
            })?;
            Utf8PathBuf::from_path_buf(cwd).map_err(|_| InitError::NonUtf8Path)?
        }
    };
    if !root.is_dir() {
        return Err(InitError::RootMissing { path: root });
    }
    let config_path = root.join(CONFIG_FILE);
    // Refuse rather than clobber. A repository's namespace is baked into every
    // local alias already written; silently rewriting it would orphan them.
    if config_path.exists() {
        return Err(InitError::AlreadyInitialized { path: config_path });
    }
    let namespace = Namespace::parse(namespace).map_err(InitError::Namespace)?;
    let project_name = match name {
        Some(name) => name.to_owned(),
        None => detect_name(&root).0,
    };
    let mut config = RepositoryConfig::new(project_name, namespace);
    // Validate what we are about to write. `war init` producing a file that
    // `war check` would reject is the kind of inconsistency that teaches people
    // to distrust the tool.
    config.validate().map_err(InitError::Namespace)?;
    // OW-WAR-0124: where governed work begins. Resolved - and a bad
    // `--baseline` refused - before anything is written.
    let found = history(&root);
    let recorded = match (baseline, &found) {
        (Baseline::Named(named), _) => Some(resolve_baseline(&root, named)?),
        (
            Baseline::Head,
            History::Inside {
                head: Some((id, _)),
            },
        ) => Some(id.clone()),
        _ => None,
    };
    config.adoption = recorded
        .clone()
        .map(|baseline| openwarrant_core::config::AdoptionPolicy { baseline });
    Ok(Prepared {
        root,
        config_path,
        config,
        recorded,
        found,
    })
}

/// The text `war init` writes to `openwarrant.toml`: `schema`, `[project]` and
/// only the keys that differ from the defaults. No preset, roles or perform
/// table: those are written when one is chosen (`--vibe`, `--team`,
/// `--regulated`, `war admin preset`) or set (`war admin config`).
fn render_config(config: &RepositoryConfig) -> Result<String, InitError> {
    Ok(format!(
        "# Only keys that differ from the defaults; `war admin config --effective` shows all.\n{}",
        minimal_config(config).map_err(InitError::Serialize)?
    ))
}

fn run_with_output(
    namespace: &str,
    name: Option<&str>,
    root: Option<Utf8PathBuf>,
    baseline: Baseline<'_>,
    start_hint: bool,
    emit: &mut impl FnMut(String),
) -> Result<Option<String>, InitError> {
    let Prepared {
        root,
        config_path,
        config,
        recorded,
        found,
    } = prepare(namespace, name, root, baseline)?;
    let adrs = adr_dirs(&root);

    // AM-001 (the owner's decision of 2026-09-24): a program is a git
    // repository from its first command, so Warrant identity and journal
    // history can be asked. Inside an existing work tree nothing is
    // initialized — never a nested repository. Without git, init goes on and
    // says what cannot be checked; it does not pretend otherwise.
    match &found {
        History::Outside => {
            let out = git(&root, &["init", "-q"]).map_err(|source| InitError::Io {
                context: format!("could not run git init in {root}"),
                source,
            })?;
            if !out.status.success() {
                return Err(InitError::Io {
                    context: format!("git init in {root} failed"),
                    source: std::io::Error::other(
                        String::from_utf8_lossy(&out.stderr).trim().to_owned(),
                    ),
                });
            }
            emit(format!(
                "git init: {root} was not a git repository and now is ({root}/.git), so \
                 Warrant identity and journal history can be checked"
            ));
        }
        History::NoGit(why) => emit(format!(
            "git is not available ({why}); continuing without it. Warrant identity and journal \
             history cannot be checked until {root} is a git repository"
        )),
        History::Inside { .. } => {}
    }

    let rendered = render_config(&config)?;
    fs::write(&config_path, rendered).map_err(|source| InitError::Io {
        context: format!("could not write {config_path}"),
        source,
    })?;

    for dir in [
        &config.paths.sas,
        &config.paths.roadmap,
        &config.paths.adrs,
        &config.paths.warrants,
    ] {
        let path = root.join(Utf8Path::new(dir));
        fs::create_dir_all(&path).map_err(|source| InitError::Io {
            context: format!("could not create {path}"),
            source,
        })?;
    }

    // An adopter's agents read AGENTS.md before their first Warrant. Written
    // once, never over an existing one: a repository may have tuned its copy,
    // and gets the managed block added to it instead (M16), as CLAUDE.md does.
    let mut block_lines = instructions_on_init(&root, config.project.namespace.as_str())?;
    block_lines.extend(opencode_plugin_on_init(&root));
    // M11: journals union-merge and ticket files merge item by item
    // (`.gitattributes`, and this clone's driver). Best effort and silent: a
    // repository without git still initializes, and merges as text.
    let _ = crate::ticket::merge::install(&root);

    // §76.3: silence on sound state is the ideal, but `init` is a mutation and
    // the operator needs to know what was created and where.
    emit(format!(
        "initialized {} ({})",
        config.project.name, config_path
    ));
    if start_hint {
        emit(START_HINT.to_owned());
    }
    for line in &block_lines {
        emit(line.clone());
    }
    if let Some(id) = &recorded {
        let before = git_line(&root, &["rev-list", "--count", id]).unwrap_or_else(|| "?".into());
        emit(format!(
            "adoption baseline {id} ({before} commit(s) of history): nothing up to it is \
             claimed, owned or verified by any Warrant; `war admin telemetry` counts untracked work \
             after it"
        ));
    }
    if baseline != Baseline::Deferred {
        for dir in adrs {
            emit(migrate_line(dir, recorded.as_deref()));
        }
    }
    Ok(recorded)
}

/// `war init --claims-remote <REMOTE>`: `[claims] remote` in
/// `openwarrant.toml`, so claims and notices go through that git remote
/// (docs/TICKETS.md, "Two machines"). Sets the key in an existing `[claims]`
/// table, else appends the table; the rest of the file keeps its bytes.
/// Returns the line to print.
pub fn set_claims_remote(root: &Utf8Path, remote: &str) -> Result<String, InitError> {
    let config_path = root.join(CONFIG_FILE);
    let fail = |why: String| InitError::Io {
        context: format!("could not set [claims] remote in {config_path}"),
        source: std::io::Error::other(why),
    };
    let remote = remote.trim();
    if remote.is_empty() || remote.contains(['"', '\\', '\n']) {
        return Err(fail(format!("`{remote}` is not a git remote name")));
    }
    let text = fs::read_to_string(&config_path).map_err(|e| fail(e.to_string()))?;
    let key = format!("remote = \"{remote}\"");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let header = lines.iter().position(|l| l.trim() == "[claims]");
    match header {
        Some(h) => {
            let end = lines[h + 1..]
                .iter()
                .position(|l| l.trim_start().starts_with('['))
                .map_or(lines.len(), |n| h + 1 + n);
            let at = lines[h + 1..end]
                .iter()
                .position(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == "remote"));
            match at {
                Some(n) => lines[h + 1 + n] = key,
                None => lines.insert(h + 1, key),
            }
        }
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push("[claims]".to_owned());
            lines.push(key);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    let read: toml::Value = toml::from_str(&out).map_err(|e| {
        fail(format!(
            "the rewritten file would not read ({e}); nothing was written"
        ))
    })?;
    if read
        .get("claims")
        .and_then(|c| c.get("remote"))
        .and_then(toml::Value::as_str)
        != Some(remote)
    {
        return Err(fail(
            "the rewritten file does not read [claims] remote back; nothing was written".to_owned(),
        ));
    }
    if out != text {
        fs::write(&config_path, &out).map_err(|e| fail(e.to_string()))?;
    }
    let known = std::process::Command::new("git")
        .args(["-C", root.as_str(), "remote", "get-url", remote])
        .output()
        .is_ok_and(|o| o.status.success());
    let mut line = format!(
        "[claims] remote = \"{remote}\": claims and notices go through that git remote; commit \
         openwarrant.toml so every clone shares it (docs/TICKETS.md, \"Two machines\")"
    );
    if !known {
        line.push_str(&format!(
            ". This clone has no git remote `{remote}` yet: `git remote add {remote} <url>`"
        ));
    }
    Ok(line)
}

/// What `war init` was asked about `[tickets] done_test`.
#[derive(Debug, Clone, Copy)]
pub enum DoneTest<'a> {
    /// `--done-test <COMMAND>`.
    Named(&'a str),
    /// `--done-test`: the test found in the repository, refused when none is.
    Detected,
    /// A first plain `war init`: the test found, and nothing when none is.
    IfDetected,
}

/// `[tickets] done_test` in `openwarrant.toml`: the command `war done` runs
/// on work that declares no check of its own. Sets the key in an existing
/// `[tickets]` table, else appends the table; the rest of the file keeps its
/// bytes. Returns the lines to print (none when nothing was found to record).
pub fn set_done_test(root: &Utf8Path, asked: DoneTest<'_>) -> Result<Vec<String>, InitError> {
    let config_path = root.join(CONFIG_FILE);
    let text = fs::read_to_string(&config_path).map_err(|e| InitError::Io {
        context: format!("could not set [tickets] done_test in {config_path}"),
        source: e,
    })?;
    let Some((out, cmd)) = done_test_rewrite(root, asked, &text)? else {
        return Ok(Vec::new());
    };
    if out != text {
        fs::write(&config_path, &out).map_err(|e| InitError::Io {
            context: format!("could not set [tickets] done_test in {config_path}"),
            source: e,
        })?;
    }
    Ok(vec![format!(
        "[tickets] done_test = {}: `war done` runs it and ticks at observed when it passes, \
         nothing when it fails; delete the line to turn it off",
        toml::Value::String(cmd)
    )])
}

/// `text` with `[tickets] done_test` set as `asked`, and the command; `None`
/// when nothing was found to record. Pure over `text`, so `--dry-run` shows
/// the file `set_done_test` would write.
fn done_test_rewrite(
    root: &Utf8Path,
    asked: DoneTest<'_>,
    text: &str,
) -> Result<Option<(String, String)>, InitError> {
    let config_path = root.join(CONFIG_FILE);
    let fail = |why: String| InitError::Io {
        context: format!("could not set [tickets] done_test in {config_path}"),
        source: std::io::Error::other(why),
    };
    let cmd = match asked {
        DoneTest::Named(cmd) => cmd.trim().to_owned(),
        DoneTest::Detected | DoneTest::IfDetected => match ci::detected_done_test(root) {
            Some(cmd) => cmd,
            None if matches!(asked, DoneTest::IfDetected) => return Ok(None),
            None => {
                return Err(fail(
                    "no test command was found in this repository; name one: `war init \
                     --done-test \"<command>\"`"
                        .to_owned(),
                ));
            }
        },
    };
    if cmd.is_empty() || cmd.contains(['\r', '\n']) {
        return Err(fail(format!(
            "{cmd:?}: a test is one command line; put a longer one in a script"
        )));
    }
    let key = format!("done_test = {}", toml::Value::String(cmd.clone()));
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    match lines.iter().position(|l| l.trim() == "[tickets]") {
        Some(h) => {
            let end = lines[h + 1..]
                .iter()
                .position(|l| l.trim_start().starts_with('['))
                .map_or(lines.len(), |n| h + 1 + n);
            let at = lines[h + 1..end].iter().position(|l| {
                l.split_once('=')
                    .is_some_and(|(k, _)| k.trim() == "done_test")
            });
            match at {
                Some(n) => lines[h + 1 + n] = key,
                None => lines.insert(h + 1, key),
            }
        }
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push("[tickets]".to_owned());
            lines.push(key);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    let read: toml::Value = toml::from_str(&out).map_err(|e| {
        fail(format!(
            "the rewritten file would not read ({e}); nothing was written"
        ))
    })?;
    if read
        .get("tickets")
        .and_then(|c| c.get("done_test"))
        .and_then(toml::Value::as_str)
        != Some(cmd.as_str())
    {
        return Err(fail(
            "the rewritten file does not read [tickets] done_test back; nothing was written"
                .to_owned(),
        ));
    }
    Ok(Some((out, cmd)))
}

/// One file `war init` would create or modify.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PlannedFile {
    pub path: String,
    /// `create` or `modify`.
    pub action: &'static str,
    pub note: String,
}

/// What `war init --dry-run` found: every file a real run would create or
/// modify, the `openwarrant.toml` text, and the lines it would print.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Plan {
    pub files: Vec<PlannedFile>,
    pub config: String,
    pub notes: Vec<String>,
}

impl Plan {
    /// The human text: one `create|modify  path` line each, then the config.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::from("dry run: nothing was written. war init would:\n");
        for f in &self.files {
            out.push_str(&format!("  {:<6} {}  ({})\n", f.action, f.path, f.note));
        }
        for n in &self.notes {
            out.push_str(&format!("  {n}\n"));
        }
        out.push_str("\nopenwarrant.toml would read:\n");
        for l in self.config.lines() {
            out.push_str(&format!("  | {l}\n"));
        }
        out
    }
}

/// `war init --dry-run` for plain `war init` (and its preset, baseline and
/// done-test flags): the plan [`run_with`] and [`apply_preset`] would carry
/// out, with nothing written. It raises the refusals a real run raises, in
/// the same order, from the same code. `env` answers the environment, as for
/// opencode detection.
pub fn plan_init(
    namespace: &str,
    name: Option<&str>,
    root: Option<Utf8PathBuf>,
    baseline: Baseline<'_>,
    preset: Option<crate::preset::Preset>,
    done_test: Option<DoneTest<'_>>,
    env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
) -> Result<Plan, InitError> {
    let Prepared {
        root,
        config,
        found,
        ..
    } = prepare(namespace, name, root, baseline)?;
    let mut files = Vec::new();
    let mut notes = Vec::new();
    let file = |files: &mut Vec<PlannedFile>, path: &str, action, note: &str| {
        files.push(PlannedFile {
            path: path.to_owned(),
            action,
            note: note.to_owned(),
        });
    };
    // Git first, as a real run does.
    let git_config = match &found {
        History::Outside => {
            file(
                &mut files,
                ".git/",
                "create",
                "git init: not a git repository yet",
            );
            Some(".git/config".to_owned())
        }
        History::NoGit(why) => {
            notes.push(format!(
                "git is not available ({why}); continuing without it"
            ));
            None
        }
        History::Inside { .. } => git_line(&root, &["rev-parse", "--git-path", "config"]),
    };
    let mut text = render_config(&config)?;
    file(
        &mut files,
        CONFIG_FILE,
        "create",
        "the configuration, shown below",
    );
    if let Some(p) = preset {
        text = crate::preset::switch(&text, Some(p), false)
            .map_err(|why| InitError::Io {
                context: format!("could not write the {p} preset into {CONFIG_FILE}"),
                source: std::io::Error::other(why),
            })?
            .0;
    }
    if let Some(asked) = done_test
        && let Some((out, _)) = done_test_rewrite(&root, asked, &text)?
    {
        text = out;
    }
    for dir in [
        &config.paths.sas,
        &config.paths.roadmap,
        &config.paths.adrs,
        &config.paths.warrants,
    ] {
        if !root.join(Utf8Path::new(dir)).is_dir() {
            file(&mut files, &format!("{dir}/"), "create", "record directory");
        }
    }
    if root.join("AGENTS.md").exists() {
        notes.push("AGENTS.md exists: it is not replaced".to_owned());
    } else {
        file(&mut files, "AGENTS.md", "create", "agent instructions");
    }
    for f in crate::instructions::ROOT_FILES {
        if root.join(f).is_file() {
            file(
                &mut files,
                f,
                "modify",
                "the managed openwarrant block is added or updated; nothing else in it changes",
            );
        }
    }
    if let Some(why) = opencode_evidence(&root, env)
        && !root.join(OPENCODE_PLUGIN_PATH).exists()
    {
        file(
            &mut files,
            OPENCODE_PLUGIN_PATH,
            "create",
            &format!("opencode detected: {why}"),
        );
        notes.push(OPENCODE_PLUGIN_LINE.to_owned());
    }
    if crate::ticket::merge::gitattributes_would_change(&root) {
        let action = if root.join(".gitattributes").exists() {
            "modify"
        } else {
            "create"
        };
        file(
            &mut files,
            ".gitattributes",
            action,
            "journal and ticket merge drivers",
        );
    }
    if let Some(gc) = git_config {
        file(
            &mut files,
            &gc,
            "modify",
            "git config merge.war-ticket (this clone's driver)",
        );
    }
    if matches!(
        preset,
        Some(crate::preset::Preset::Team | crate::preset::Preset::Regulated)
    ) {
        let auth = root.join("docs/authority");
        if !auth.is_dir() {
            file(&mut files, "docs/authority/", "create", "signing examples");
        }
        for name in ["roles.toml.example", "allowed_signers.example"] {
            if !auth.join(name).exists() {
                file(
                    &mut files,
                    &format!("docs/authority/{name}"),
                    "create",
                    "signing example",
                );
            }
        }
    }
    Ok(Plan {
        files,
        config: text,
        notes,
    })
}

/// `war init --vibe | --team | --regulated` (OW-WAR-0148 M14): after the
/// plain init, `[preset]` and `[roles]` appended to `openwarrant.toml` with
/// the preset's defaults; `--team` and `--regulated` also write the signing
/// examples (`docs/authority/*.example`, never the real files, which are a
/// human's). Returns the lines to print. Called only for a preset the person
/// named: plain `war init` writes none, and a repository with none is held
/// to the built-in vibe preset.
pub fn apply_preset(
    root: Option<Utf8PathBuf>,
    preset: crate::preset::Preset,
) -> Result<Vec<String>, InitError> {
    use crate::preset::Preset;
    let root = init_root(root)?;
    let config_path = root.join(CONFIG_FILE);
    let io = |context: String| move |source: std::io::Error| InitError::Io { context, source };
    let text =
        fs::read_to_string(&config_path).map_err(io(format!("could not read {config_path}")))?;
    let (updated, _) =
        crate::preset::switch(&text, Some(preset), false).map_err(|why| InitError::Io {
            context: format!("could not write the {preset} preset into {config_path}"),
            source: std::io::Error::other(why),
        })?;
    fs::write(&config_path, updated).map_err(io(format!("could not write {config_path}")))?;
    let d = preset.defaults();
    let mut lines = vec![format!(
        "preset {preset}: ticks at least {}, signing {}, PR gate {} (docs/PRESETS.md)",
        d.ticks.as_str(),
        d.signing.as_str(),
        if d.pr_requires_official { "on" } else { "off" },
    )];
    match preset {
        Preset::Vibe => {}
        Preset::Team | Preset::Regulated => {
            let auth = root.join("docs/authority");
            fs::create_dir_all(&auth).map_err(io(format!("could not create {auth}")))?;
            let mut wrote = Vec::new();
            for (name, body) in [
                ("roles.toml.example", ROLES_EXAMPLE),
                ("allowed_signers.example", ALLOWED_SIGNERS_EXAMPLE),
            ] {
                let p = auth.join(name);
                if !p.exists() {
                    fs::write(&p, body).map_err(io(format!("could not write {p}")))?;
                    wrote.push(format!("docs/authority/{name}"));
                }
            }
            lines.push(format!(
                "signing ({}): {}copy them to roles.toml and allowed_signers when a person \
                 signs; `war admin doctor --fix-signing` walks it. Agents never wait on a \
                 signature",
                d.signing.as_str(),
                if wrote.is_empty() {
                    String::new()
                } else {
                    format!("wrote {}; ", wrote.join(" and "))
                }
            ));
        }
    }
    Ok(lines)
}

/// `war init --program`: everything `run` writes, plus a SAS the tool can read,
/// the authority examples, the repository's own gate, and a first Warrant
/// whose atoms are real. `war check` on the result exits 0, and `war sign sas
/// propose 0.1.0` records the SAS — asserted by a test, because a scaffold
/// the tool refuses would teach an adopter to distrust the tool on day one.
pub fn run_program(
    program: &str,
    namespace: &str,
    root: Option<Utf8PathBuf>,
) -> Result<Utf8PathBuf, InitError> {
    run_program_with(program, namespace, root, Baseline::Head)
}

/// `war init --program` with a chosen baseline (OW-WAR-0124).
pub fn run_program_with(
    program: &str,
    namespace: &str,
    root: Option<Utf8PathBuf>,
    baseline: Baseline<'_>,
) -> Result<Utf8PathBuf, InitError> {
    run_program_with_output(program, namespace, root, baseline, &mut |line| {
        println!("{line}");
    })
}

pub(crate) fn run_program_with_messages(
    program: &str,
    namespace: &str,
    root: Option<Utf8PathBuf>,
    baseline: Baseline<'_>,
) -> Result<Vec<String>, InitError> {
    let mut messages = Vec::new();
    run_program_with_output(program, namespace, root, baseline, &mut |line| {
        messages.push(line);
    })?;
    Ok(messages)
}

fn run_program_with_output(
    program: &str,
    namespace: &str,
    root: Option<Utf8PathBuf>,
    baseline: Baseline<'_>,
    emit: &mut impl FnMut(String),
) -> Result<Utf8PathBuf, InitError> {
    // §106 rows are `<PREFIX>-SAS-RQ-NNN` and the prefix must be letters;
    // a namespace with a digit or dash would make every ref unparseable.
    let invalid = |context: String| InitError::Io {
        context,
        source: std::io::Error::new(std::io::ErrorKind::InvalidInput, "refused"),
    };
    if namespace.is_empty() || !namespace.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(invalid(format!(
            "--program needs a namespace of uppercase ASCII letters only, A–Z (it prefixes \
             `{namespace}-SAS-RQ-001`, and a §106 row's prefix must be letters); got {namespace:?}"
        )));
    }
    // The name lands in headings and table cells verbatim; a newline would
    // break both, and an empty name produces a heading with nothing in it.
    if program.trim().is_empty() || program.contains(['\n', '\r', '|']) {
        return Err(invalid(format!(
            "--program needs a non-empty name without a newline or `|`; got {program:?}"
        )));
    }
    let recorded = run_with_output(
        namespace,
        Some(program),
        root.clone(),
        baseline,
        false,
        emit,
    )?;
    let root = match root {
        Some(r) => r,
        None => {
            Utf8PathBuf::from_path_buf(std::env::current_dir().map_err(|source| InitError::Io {
                context: "could not read the current directory".to_owned(),
                source,
            })?)
            .map_err(|_| InitError::NonUtf8Path)?
        }
    };
    let io = |context: String| move |source: std::io::Error| InitError::Io { context, source };
    let program_file: String = program
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let fill = |t: &str, alias: &str| {
        t.replace("{{program}}", program)
            .replace("{{program_file}}", &program_file)
            .replace("{{namespace}}", namespace)
            .replace("{{alias}}", alias)
    };

    // The SAS: the three sections the tool reads, with everything else to write.
    let sas_dir = root.join("docs/sas");
    fs::create_dir_all(sas_dir.join("revisions"))
        .map_err(io(format!("could not create {sas_dir}")))?;
    let sas_path = sas_dir.join(format!("{program_file}_SAS.md"));
    fs::write(&sas_path, fill(PROGRAM_SAS_TEMPLATE, ""))
        .map_err(io(format!("could not write {sas_path}")))?;

    // Authority: the examples, never the real files — those are a human's.
    let auth = root.join("docs/authority");
    fs::create_dir_all(auth.join("responses")).map_err(io(format!("could not create {auth}")))?;
    for (name, text) in [
        ("roles.toml.example", ROLES_EXAMPLE),
        ("allowed_signers.example", ALLOWED_SIGNERS_EXAMPLE),
    ] {
        let p = auth.join(name);
        fs::write(&p, text).map_err(io(format!("could not write {p}")))?;
    }

    // The one gate every adopter has: `war check` itself, from PATH.
    let gates = root.join("docs/gates");
    fs::create_dir_all(&gates).map_err(io(format!("could not create {gates}")))?;
    fs::create_dir_all(root.join("docs/receipts"))
        .map_err(io("could not create docs/receipts".to_owned()))?;
    let gate_path = gates.join("software.repo.war-check@1.0.0.yaml");
    fs::write(
        &gate_path,
        WAR_CHECK_GATE
            .replace(
                r#"argv: ["./target/debug/war", "check", "--generated"]"#,
                r#"argv: ["war", "check", "--generated"]"#,
            )
            .replace(
                "conformance/plant.sh, run by cargo xtask gate",
                "OpenWarrant's conformance battery, at the release this binary was built from",
            ),
    )
    .map_err(io(format!("could not write {gate_path}")))?;

    // The first Warrant, through `war new` and then real atoms.
    let repo =
        crate::repo::Repository::discover(Some(root.clone())).map_err(|e| InitError::Io {
            context: format!("could not open the repository just initialized: {e}"),
            source: std::io::Error::other(e.to_string()),
        })?;
    let dir = crate::new::run(
        &repo,
        &format!("Adopt OpenWarrant in {program}"),
        openwarrant_core::Profile::Delivery,
    )
    .map_err(|e| InitError::Io {
        context: format!("could not create the first Warrant: {e}"),
        source: std::io::Error::other(e.to_string()),
    })?;
    let alias = dir
        .file_name()
        .ok_or_else(|| invalid(format!("{dir}: the Warrant directory has no name")))?
        .to_owned();
    let manifest_path = dir.join("manifest.toml");
    let manifest = fs::read_to_string(&manifest_path)
        .map_err(io(format!("could not read {manifest_path}")))?;
    let uuid = toml::from_str::<toml::Value>(&manifest)
        .ok()
        .and_then(|v| {
            v.get("uuid")
                .and_then(toml::Value::as_str)
                .map(str::to_owned)
        })
        .ok_or_else(|| {
            invalid(format!(
                "{manifest_path}: no `uuid` in the manifest `war plan new` wrote"
            ))
        })?;
    let frontmatter = |role: &str, ordinal: u32| {
        format!(
            "---\nschema: oh.war/atom/v1\nwarrant_uuid: {uuid}\nrole: {role}\njurisdiction: authored\norder: {ordinal}\nclassification: internal\n---\n\n"
        )
    };
    for (file, role, ordinal, body) in [
        ("10-intent.md", "intent", 10, ADOPT_INTENT),
        (
            "20-basis.md",
            "basis",
            20,
            &baseline_block(ADOPT_BASIS, recorded.as_deref()),
        ),
        ("40-work-order.md", "work_order", 40, ADOPT_WORK_ORDER),
        ("60-assurance.md", "assurance", 60, ADOPT_ASSURANCE),
    ] {
        let p = dir.join("atoms").join(file);
        fs::write(&p, frontmatter(role, ordinal) + &fill(body, &alias))
            .map_err(io(format!("could not write {p}")))?;
    }
    let p = dir.join("atoms/45-milestones.yaml");
    fs::write(&p, fill(ADOPT_MILESTONES, &alias)).map_err(io(format!("could not write {p}")))?;
    // Traceability into the SAS just written: the first row, the first phase.
    let refs = format!(
        "\n[[implements]]\nref = \"sas://{namespace}-SAS-RQ-001\"\ncontribution = \"complete\"\n\n[[roadmap]]\nref = \"roadmap://{namespace}-PHASE-1/adopt\"\n"
    );
    fs::write(&manifest_path, manifest + &refs)
        .map_err(io(format!("could not write {manifest_path}")))?;

    emit(format!(
        "scaffolded {program}: {sas_path}, docs/authority/*.example, {gate_path}, {alias}"
    ));
    emit(
        "next: edit the SAS, `war sign sas propose 0.1.0`, then a human signs it — `war view next` says the rest"
        .to_owned(),
    );
    Ok(root)
}

const PROGRAM_SAS_TEMPLATE: &str = include_str!("../../templates/PROGRAM_SAS.md.tmpl");
const ROLES_EXAMPLE: &str = include_str!("../../../../docs/authority/roles.toml.example");
const ALLOWED_SIGNERS_EXAMPLE: &str =
    include_str!("../../../../docs/authority/allowed_signers.example");
const WAR_CHECK_GATE: &str =
    include_str!("../../../../docs/gates/software.repo.war-check@1.0.0.yaml");
const ADOPT_INTENT: &str = include_str!("../../templates/adopt/10-intent.md");
const ADOPT_BASIS: &str = include_str!("../../templates/adopt/20-basis.md");
const ADOPT_WORK_ORDER: &str = include_str!("../../templates/adopt/40-work-order.md");
const ADOPT_MILESTONES: &str = include_str!("../../templates/adopt/45-milestones.yaml");
const ADOPT_ASSURANCE: &str = include_str!("../../templates/adopt/60-assurance.md");

/// The agent instructions this repository ships, parameterised by namespace.
///
/// Short on purpose: an agent reads every byte of it, every session. It holds
/// what the tool cannot say itself; the full rules are
/// `docs/agents/legacy-warrant-workflow.md`, which it links. The additive
/// pointer is the managed block (`war admin agents-md --block`, M16).
pub const AGENTS_MD_TEMPLATE: &str = include_str!("../../templates/AGENTS.md.tmpl");

/// The template filled in: the namespace, and the managed openwarrant block
/// at its end (M16), whose last line inside the markers is the version stamp
/// (`<!-- openwarrant agents-md: written by war X -->`) that `war admin doctor`
/// and `war view prime` read to warn when an older `war` meets text a newer one
/// wrote (`crate::skew`). The block is the one `war admin agents-md --block`
/// writes, so a second `--block` changes nothing.
#[must_use]
pub fn render_agents_md(namespace: &str) -> String {
    AGENTS_MD_TEMPLATE
        .replace("{{namespace}}", namespace)
        .replace(
            "{{openwarrant_block}}",
            &openwarrant_core::instruction::block_text(env!("CARGO_PKG_VERSION")),
        )
}

/// M16, at `war init`: the full AGENTS.md when there is none, and the
/// managed block in each root AGENTS.md or CLAUDE.md that was already there,
/// with nothing else in it changed. Returns the lines to print: one per file
/// the block went into, and one per file left as it was because its block is
/// malformed (init goes on; `war admin agents-md --block` names the fix).
fn instructions_on_init(root: &Utf8Path, namespace: &str) -> Result<Vec<String>, InitError> {
    let wrote = write_agents_md(root, namespace, false)?;
    let existing: Vec<Utf8PathBuf> = crate::instructions::ROOT_FILES
        .iter()
        .filter(|f| !(wrote && **f == "AGENTS.md"))
        .map(|f| root.join(f))
        .filter(|p| p.is_file())
        .collect();
    // One file at a time: a malformed block in one leaves the other's
    // block to be added.
    let mut lines = Vec::new();
    for path in existing {
        match crate::instructions::write_blocks(root, std::slice::from_ref(&path)) {
            Ok(written) => lines.extend(written.iter().filter_map(|w| match w.change {
                "inserted" => Some(format!(
                    "{}: added the openwarrant block at its end (ordinary coding needs no \
                     Warrant; `war view prime` shows tracked work); nothing else in it changed",
                    w.path
                )),
                "updated" => Some(format!(
                    "{}: updated the openwarrant block to war {}",
                    w.path,
                    crate::instructions::version()
                )),
                "deduplicated" => Some(format!(
                    "{}: removed its openwarrant block; it imports AGENTS.md, which carries it",
                    w.path
                )),
                _ => None,
            })),
            Err(crate::instructions::Refused::Blocks(report)) => lines.extend(
                report
                    .diagnostics
                    .iter()
                    .map(|d| format!("left as it is: {} ({})", d.message, d.rule)),
            ),
            Err(crate::instructions::Refused::Io(message)) => {
                lines.push(format!("the openwarrant block was not added: {message}"));
            }
        }
    }
    Ok(lines)
}

/// The opencode plugin that adds `war admin annotate`'s line to a read, grep or
/// glob result (#478). The same bytes as `.opencode/plugins/war-annotate/server.js`.
pub const OPENCODE_PLUGIN: &str = include_str!("../../templates/opencode-annotate.js");

/// Where the annotate plugin goes, relative to the repository root.
pub const OPENCODE_PLUGIN_PATH: &str = ".opencode/plugins/war-annotate/server.js";

/// Whether opencode is in use, and how we know. `env` answers an environment
/// variable, so a test or a plant controls HOME, XDG_CONFIG_HOME and PATH
/// instead of inheriting the developer's own opencode. In order: the
/// repository configures it (`opencode.json`, `opencode.jsonc`,
/// `.opencode/`); the user's opencode config directory exists
/// (`$XDG_CONFIG_HOME/opencode`, else `~/.config/opencode`); an `opencode`
/// executable is on PATH; or the process runs inside opencode (`OPENCODE`,
/// `OPENCODE_SESSION_ID`).
fn opencode_evidence(
    root: &Utf8Path,
    env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<String> {
    let set = |k: &str| env(k).filter(|v| !v.is_empty());
    for f in ["opencode.json", "opencode.jsonc", ".opencode"] {
        if root.join(f).exists() {
            return Some(format!("{f} in the repository"));
        }
    }
    let config_home = set("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| set("HOME").map(|h| std::path::Path::new(&h).join(".config")));
    if let Some(dir) = config_home.map(|c| c.join("opencode"))
        && dir.is_dir()
    {
        return Some(format!("{} exists", dir.display()));
    }
    if let Some(path) = set("PATH") {
        for dir in std::env::split_paths(&path) {
            let exe = dir.join("opencode");
            if is_executable(&exe) {
                return Some(format!("{} is on PATH", exe.display()));
            }
        }
    }
    for k in ["OPENCODE", "OPENCODE_SESSION_ID"] {
        if set(k).is_some() {
            return Some(format!("running inside opencode ({k} is set)"));
        }
    }
    None
}

fn is_executable(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The line `war init` prints when it writes the plugin.
const OPENCODE_PLUGIN_LINE: &str = ".opencode/plugins/war-annotate/server.js: opencode reads and greps now show one line for governed files";

/// At `war init`, when opencode is in use (see [`opencode_evidence`]): write
/// the annotate plugin where opencode discovers it in any project, unless a
/// file is there. Best effort.
fn opencode_plugin_on_init(root: &Utf8Path) -> Option<String> {
    let path = root.join(OPENCODE_PLUGIN_PATH);
    if path.exists() || opencode_evidence(root, &|k| std::env::var_os(k)).is_none() {
        return None;
    }
    fs::create_dir_all(path.parent()?).ok()?;
    fs::write(&path, OPENCODE_PLUGIN).ok()?;
    Some(OPENCODE_PLUGIN_LINE.to_owned())
}

/// Write `AGENTS.md` at the root. Refuses to overwrite unless `force`: an
/// adopter may have edited theirs, and silently replacing it would be the
/// "change a document to make a tool happy" failure the file itself forbids.
/// Returns whether a file was written.
pub fn write_agents_md(root: &Utf8Path, namespace: &str, force: bool) -> Result<bool, InitError> {
    let path = root.join("AGENTS.md");
    if path.exists() && !force {
        return Ok(false);
    }
    fs::write(&path, render_agents_md(namespace)).map_err(|source| InitError::Io {
        context: format!("could not write {path}"),
        source,
    })?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The release install check (`conformance/release/install_check.py`)
    /// requires each of these lines in the AGENTS.md `war init` writes. A
    /// template edit that drops one fails here instead of in a release build.
    #[test]
    fn template_keeps_the_lines_the_release_check_requires() {
        let lines = include_str!("../../../../conformance/release/guidance-lines.txt");
        for line in lines
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            assert!(
                AGENTS_MD_TEMPLATE.contains(line),
                "AGENTS.md.tmpl lost {line:?}, which conformance/release/guidance-lines.txt requires"
            );
        }
    }

    fn scratch(label: &str) -> Utf8PathBuf {
        let mut path = Utf8PathBuf::from_path_buf(std::env::temp_dir()).expect("temp dir is utf-8");
        path.push(format!("openwarrant-init-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("scratch dir");
        path
    }

    /// Detection reads the environment it is given, so the developer's own
    /// opencode (HOME, XDG_CONFIG_HOME, PATH, OPENCODE*) never decides a test.
    fn env_of(pairs: Vec<(&'static str, String)>) -> impl Fn(&str) -> Option<std::ffi::OsString> {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| std::ffi::OsString::from(v))
        }
    }

    #[test]
    fn opencode_is_found_where_it_is_configured_and_only_there() {
        use std::os::unix::fs::PermissionsExt;
        let root = scratch("oc-repo");
        let home = scratch("oc-home");
        let bin = scratch("oc-bin");
        let clean = scratch("oc-clean");
        let none = || {
            env_of(vec![
                ("HOME", home.to_string()),
                ("PATH", clean.to_string()),
            ])
        };
        assert_eq!(opencode_evidence(&root, &none()), None, "nothing set");

        fs::create_dir_all(home.join(".config/opencode")).unwrap();
        assert!(
            opencode_evidence(&root, &none()).is_some(),
            "~/.config/opencode"
        );
        let other = scratch("oc-xdg-other");
        let env = env_of(vec![
            ("HOME", home.to_string()),
            ("XDG_CONFIG_HOME", other.to_string()),
        ]);
        assert_eq!(
            opencode_evidence(&root, &env),
            None,
            "XDG_CONFIG_HOME names another place"
        );
        fs::create_dir_all(other.join("opencode")).unwrap();
        assert!(
            opencode_evidence(&root, &env).is_some(),
            "$XDG_CONFIG_HOME/opencode"
        );

        let exe = bin.join("opencode");
        fs::write(&exe, "#!/bin/sh\n").unwrap();
        let path = env_of(vec![("PATH", bin.to_string())]);
        assert_eq!(opencode_evidence(&root, &path), None, "not executable");
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(opencode_evidence(&root, &path).is_some(), "on PATH");

        for k in ["OPENCODE", "OPENCODE_SESSION_ID"] {
            assert!(opencode_evidence(&root, &env_of(vec![(k, "1".into())])).is_some());
        }
        assert_eq!(
            opencode_evidence(&root, &env_of(vec![("OPENCODE", String::new())])),
            None
        );
        fs::write(root.join("opencode.json"), "{}").unwrap();
        assert!(opencode_evidence(&root, &none()).is_some(), "opencode.json");
    }

    #[test]
    fn the_dry_run_plans_a_fresh_repository_and_refuses_an_initialised_one() {
        let root = scratch("plan");
        let env = |_: &str| None;
        let plan = plan_init(
            "PL",
            Some("Plan"),
            Some(root.clone()),
            Baseline::Head,
            None,
            None,
            &env,
        )
        .expect("plan");
        assert!(
            plan.files
                .iter()
                .any(|f| f.path == CONFIG_FILE && f.action == "create")
        );
        assert!(!plan.config.contains("[preset]") && !plan.config.contains("[perform]"));
        assert!(!root.join(CONFIG_FILE).exists(), "nothing written");
        let team = plan_init(
            "PL",
            Some("Plan"),
            Some(root.clone()),
            Baseline::Head,
            Some(crate::preset::Preset::Team),
            None,
            &env,
        )
        .expect("team plan");
        assert!(team.config.contains("[preset]") && team.config.contains("[roles]"));
        run("PL", Some("Plan"), Some(root.clone())).expect("init");
        let refused = plan_init(
            "PL",
            Some("Plan"),
            Some(root),
            Baseline::Head,
            None,
            None,
            &env,
        )
        .expect_err("already initialised");
        assert_eq!(refused.rule(), "init.already-initialized");
    }

    #[test]
    fn init_writes_config_and_directories() {
        let root = scratch("ok");
        run("OW", Some("OpenWarrant"), Some(root.clone())).expect("init succeeds");

        let config_path = root.join(CONFIG_FILE);
        assert!(config_path.exists(), "config file written");

        let text = fs::read_to_string(&config_path).expect("readable");
        let parsed: RepositoryConfig = toml::from_str(&text).expect("round trips");
        assert_eq!(parsed.project.namespace.as_str(), "OW");
        assert_eq!(parsed.project.name, "OpenWarrant");
        assert_eq!(parsed.validate(), Ok(()));

        for dir in ["docs/sas", "docs/roadmap", "docs/adr", "docs/warrants"] {
            assert!(root.join(dir).is_dir(), "{dir} created");
        }

        let _ = fs::remove_dir_all(&root);
    }

    /// Reinitializing must refuse. Rewriting the namespace would orphan every
    /// alias already minted under the old one.
    #[test]
    fn init_refuses_to_overwrite() {
        let root = scratch("twice");
        run("OW", None, Some(root.clone())).expect("first init succeeds");
        let err = run("XX", None, Some(root.clone())).expect_err("second init refuses");
        assert!(
            matches!(err, InitError::AlreadyInitialized { .. }),
            "expected AlreadyInitialized, got {err:?}"
        );

        // And the original namespace survived the refused call.
        let text = fs::read_to_string(root.join(CONFIG_FILE)).expect("readable");
        let parsed: RepositoryConfig = toml::from_str(&text).expect("parses");
        assert_eq!(parsed.project.namespace.as_str(), "OW");

        let _ = fs::remove_dir_all(&root);
    }

    /// M9: a namespace derived from any directory name parses, so plain
    /// `war init` never refuses for want of one.
    #[test]
    fn a_derived_namespace_always_parses() {
        for (name, want) in [
            ("OpenWarrant", "OW"),
            ("my-game-engine", "MGE"),
            ("engine", "ENGINE"),
            ("openwarrant", "OPENWARR"),
            ("2048 game", "2G"),
            ("s.o2Xc", "SOX"),
            ("---", "WORK"),
            ("日本", "WORK"),
            ("", "WORK"),
        ] {
            let got = derive_namespace(name, false);
            assert_eq!(got, want, "{name:?}");
            assert!(Namespace::parse(&got).is_ok(), "{name:?} -> {got:?}");
        }
        // `--program` wants letters only: digits drop out.
        assert_eq!(derive_namespace("2048 game", true), "GAME");
        assert_eq!(derive_namespace("v2", true), "V");
        assert_eq!(derive_namespace("42", true), "WORK");
        // A user's `--namespace` is still checked: the override is not
        // laundered through the derivation.
        let root = scratch("derived-override");
        assert!(matches!(
            run("lower", None, Some(root.clone())),
            Err(InitError::Namespace(_))
        ));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn init_refuses_a_malformed_namespace() {
        let root = scratch("badns");
        let err = run("lowercase", None, Some(root.clone())).expect_err("refuses");
        assert!(matches!(err, InitError::Namespace(_)), "got {err:?}");
        assert!(
            !root.join(CONFIG_FILE).exists(),
            "nothing written on a refused init"
        );
        let _ = fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod program_tests {
    use super::*;

    /// The scaffold passes the tool that will judge it: `war check` exits 0
    /// (warnings only — no independence, no SAS revision yet), `war sign sas
    /// propose 0.1.0` records the SAS with its three §106 rows, and after
    /// that `sas.unrecorded` is gone.
    #[test]
    fn a_scaffolded_program_passes_check_and_proposes_its_sas() {
        let root = Utf8PathBuf::from_path_buf(std::env::temp_dir())
            .unwrap()
            .join(format!("war-init-program-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        run_program("Demo Program", "DM", Some(root.clone())).expect("scaffolds");
        let repo = crate::repo::Repository::discover(Some(root.clone())).unwrap();
        let report = crate::check::run(&repo, None, false).unwrap();
        assert!(
            report.is_ready(),
            "the scaffold must pass war check: {:?}",
            report
                .diagnostics
                .iter()
                .filter(|d| !matches!(d.severity, crate::diagnostic::Severity::Pass))
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.rule == "sas.unrecorded")
        );
        let proposed = crate::sas::propose(&repo, "0.1.0").unwrap();
        assert!(proposed.is_ready(), "{proposed:?}");
        assert!(root.join("docs/sas/revisions/0.1.0.toml").is_file());
        let after = crate::check::run(&repo, None, false).unwrap();
        assert!(after.is_ready());
        assert!(!after.diagnostics.iter().any(|d| d.rule == "sas.unrecorded"));
        // The first Warrant traces into the SAS just written.
        let manifest =
            fs::read_to_string(root.join("docs/warrants/DM-WAR-0001/manifest.toml")).unwrap();
        assert!(manifest.contains("sas://DM-SAS-RQ-001"));
        assert!(manifest.contains("roadmap://DM-PHASE-1/adopt"));
        // A namespace with a digit cannot prefix a §106 row: refused by name.
        let bad = root.join("bad");
        fs::create_dir_all(&bad).unwrap();
        let err = run_program("X", "D1", Some(bad.clone()))
            .unwrap_err()
            .to_string();
        assert!(err.contains("uppercase ASCII letters only"), "{err}");
        let err = run_program("two\nlines", "DM", Some(bad))
            .unwrap_err()
            .to_string();
        assert!(err.contains("without a newline"), "{err}");
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod adoption_tests {
    use super::*;

    /// With no baseline the block goes, markers and all; with one, only the
    /// markers go and the id is filled in.
    #[test]
    fn the_baseline_block_renders_only_with_a_baseline() {
        let none = baseline_block(ADOPT_BASIS, None);
        // `{{program_file}}` is filled later; only the baseline markers go here.
        assert!(!none.contains("baseline}}"), "{none}");
        assert!(!none.contains("Adoption baseline"));
        assert!(none.contains("\n\n## Prerequisites\n"));
        let some = baseline_block(ADOPT_BASIS, Some("abc123"));
        assert!(!some.contains("baseline}}"), "{some}");
        assert!(some.contains("## Adoption baseline"));
        assert!(some.contains("`abc123`"));
        assert!(some.contains("Nothing before it is claimed, owned or verified by any Warrant"));
    }

    /// The ADR matcher is `war admin migrate`'s: `NNNN-*.md`, nothing else.
    #[test]
    fn only_an_nnnn_corpus_is_pointed_at() {
        let root = Utf8PathBuf::from_path_buf(std::env::temp_dir())
            .unwrap()
            .join(format!("war-init-adr-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("docs/adr")).unwrap();
        fs::write(root.join("docs/adr/README.md"), "x").unwrap();
        assert!(adr_dirs(&root).is_empty());
        fs::write(root.join("docs/adr/0001-x.md"), "x").unwrap();
        assert_eq!(adr_dirs(&root), ["docs/adr"]);
        assert!(
            migrate_line("docs/adr", Some("abc"))
                .contains("war admin migrate --corpus docs/adr --commit abc")
        );
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod agents_md_tests {
    use super::*;

    #[test]
    fn the_template_renders_for_a_namespace_with_no_placeholder_left() {
        let out = render_agents_md("XX");
        assert!(out.contains("XX-WAR-NNNN"));
        assert!(!out.contains("{{"), "unrendered placeholder");
        assert!(out.contains("war sign"), "the loop names the human's act");
        // M9: the first thing an agent reads is that ordinary coding needs
        // nothing from this kit; the safety facts follow, scoped.
        let first = out
            .lines()
            .find(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .unwrap_or_default();
        assert!(
            first.starts_with("Ordinary coding needs no Warrant and no ticket."),
            "{first}"
        );
        let scoped = out
            .find("## Formal profile requirements")
            .expect("the sign-off section");
        let fact = out
            .find("Your own work is checked by someone else")
            .expect("the self-verification fact");
        assert!(scoped < fact, "the facts live in the scoped section");
        // M16: it ends with the managed block, whose stamp skew reads, so
        // `war agents-md --block` on a fresh AGENTS.md changes nothing.
        assert!(out.ends_with(&format!(
            "<!-- openwarrant agents-md: written by war {} -->\n<!-- openwarrant:end -->\n",
            env!("CARGO_PKG_VERSION")
        )));
        assert_eq!(
            crate::skew::agents_md_stamp(&out).as_deref(),
            Some(env!("CARGO_PKG_VERSION"))
        );
        let (again, change) =
            openwarrant_core::instruction::upsert(&out, env!("CARGO_PKG_VERSION")).unwrap();
        assert_eq!(change, openwarrant_core::instruction::Change::Unchanged);
        assert_eq!(again, out);
    }

    /// The template is short, and the rules it leaves out live in the
    /// reference it links; root AGENTS.md routes legacy work there too.
    #[test]
    fn the_template_stays_short_and_links_the_full_rules() {
        let out = render_agents_md("OW");
        // Token cost is a product measure: about 1,000 tokens at most.
        assert!(
            out.len() <= 4_000,
            "AGENTS.md template is {} bytes",
            out.len()
        );
        let repo = camino::Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let reference = "docs/agents/legacy-warrant-workflow.md";
        assert!(out.contains(reference), "the template links the full rules");
        let committed = std::fs::read_to_string(repo.join(reference)).expect(reference);
        for kept in [
            "### Writing the atoms",
            "war sign resolve --dry-run <alias>",
            "Your own work is checked by someone else",
            "`--apply` refuses a proposal nobody reviewed",
        ] {
            assert!(committed.contains(kept), "{reference} lost {kept}");
        }
        let instructions = std::fs::read_to_string(repo.join("AGENTS.md")).expect("AGENTS.md");
        assert!(
            instructions.contains(reference),
            "root must route legacy work"
        );
    }

    #[test]
    fn init_adds_the_block_to_existing_instruction_files() {
        let root = camino::Utf8PathBuf::from_path_buf(std::env::temp_dir())
            .unwrap()
            .join(format!("war-init-block-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let agents = "# Ours\n\n## Build\nmake\n";
        let claude = "Be brief.";
        std::fs::write(root.join("AGENTS.md"), agents).unwrap();
        std::fs::write(root.join("CLAUDE.md"), claude).unwrap();
        let lines = instructions_on_init(&root, "ZZ").unwrap();
        assert_eq!(lines.len(), 2, "{lines:?}");
        let a = std::fs::read_to_string(root.join("AGENTS.md")).unwrap();
        let c = std::fs::read_to_string(root.join("CLAUDE.md")).unwrap();
        assert!(a.starts_with(agents) && a.contains("<!-- openwarrant:begin -->"));
        assert!(c.starts_with(claude) && c.contains("war view prime"));
        assert!(
            !a.contains("ZZ-WAR-NNNN"),
            "an existing AGENTS.md is not replaced"
        );
        // Again: nothing to say, nothing changed.
        assert!(instructions_on_init(&root, "ZZ").unwrap().is_empty());
        assert_eq!(std::fs::read_to_string(root.join("AGENTS.md")).unwrap(), a);
        // A malformed block is left as it is, and init goes on.
        std::fs::write(root.join("CLAUDE.md"), format!("{c}{c}")).unwrap();
        let lines = instructions_on_init(&root, "ZZ").unwrap();
        assert!(lines[0].contains("agents-md.block-duplicate"), "{lines:?}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn init_writes_agents_md_once_and_force_rewrites_it() {
        let root = camino::Utf8PathBuf::from_path_buf(std::env::temp_dir())
            .unwrap()
            .join(format!("war-init-agents-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        run("ZZ", Some("demo"), Some(root.clone())).expect("init");
        let path = root.join("AGENTS.md");
        assert!(path.is_file());
        std::fs::write(&path, "tuned by the adopter\n").unwrap();
        assert!(
            !write_agents_md(&root, "ZZ", false).unwrap(),
            "must not clobber"
        );
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "tuned by the adopter\n"
        );
        assert!(write_agents_md(&root, "ZZ", true).unwrap());
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("ZZ-WAR-NNNN")
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

// ---------------------------------------------------------------------------
// `war init` as a conversation — the line front end (OW-WAR-0112 M4).
// ---------------------------------------------------------------------------

/// `war init --guided`, at a terminal. Drives `guided::Machine`
/// with what the human types; applies each `Effect`; re-reads the tree.
///
/// The invariants the machine cannot hold are held here: the terminal gate
/// (`sign::at_a_terminal()`, checked by the caller and again before any
/// write), and write-once — an authority file that exists is never touched,
/// whatever was answered.
pub fn guided(root: Option<Utf8PathBuf>, program_hint: Option<&str>) -> Result<(), InitError> {
    let root = match root {
        Some(r) => r,
        None => {
            Utf8PathBuf::from_path_buf(std::env::current_dir().map_err(|source| InitError::Io {
                context: "could not read the current directory".to_owned(),
                source,
            })?)
            .map_err(|_| InitError::NonUtf8Path)?
        }
    };
    if !root.is_dir() {
        return Err(InitError::RootMissing { path: root });
    }
    let io = |context: String| move |source: std::io::Error| InitError::Io { context, source };
    let now = {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        crate::gate_cmd::receipt::rfc3339_from_secs(secs)
    };
    let mut m = guided::Machine::new(guided::Facts::read(&root), now);
    let resumed = m.step != guided::Step::Program;
    println!("war init — setting up {}", root);
    if resumed {
        println!("resuming at: {}", m.step.title());
    }
    loop {
        use guided::{Answer, Effect, Step};
        println!();
        println!("{}", m.question());
        if m.step == Step::Done {
            return Ok(());
        }
        let answer = match m.step {
            Step::Program => {
                let default = program_hint
                    .map(str::to_owned)
                    .or_else(|| root.file_name().map(str::to_owned))
                    .unwrap_or_default();
                let Some(name) = ask(&format!("  program name [{default}]: "))? else {
                    return Ok(());
                };
                let name = if name.is_empty() { default } else { name };
                let Some(namespace) = ask("  namespace (A–Z): ")? else {
                    return Ok(());
                };
                Answer::Program {
                    name,
                    namespace: namespace.to_ascii_uppercase(),
                }
            }
            Step::Baseline => {
                let proposed = m.facts.head.clone().unwrap_or_default();
                let Some(named) = ask(&format!("  baseline commit [{proposed}]: "))? else {
                    return Ok(());
                };
                Answer::Baseline(named)
            }
            Step::Signer => {
                let git_name = git_user_name();
                let Some(name) = ask(&format!(
                    "  your name [{}]: ",
                    git_name.as_deref().unwrap_or("")
                ))?
                else {
                    return Ok(());
                };
                let name = if name.is_empty() {
                    git_name.unwrap_or_default()
                } else {
                    name
                };
                let default_principal: String = name
                    .to_ascii_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect();
                let Some(principal) =
                    ask(&format!("  principal, no spaces [{default_principal}]: "))?
                else {
                    return Ok(());
                };
                let principal = if principal.is_empty() {
                    default_principal
                } else {
                    principal
                };
                let keys = loaded_keys();
                if keys.is_empty() {
                    println!(
                        "  (`ssh-add -L` lists no keys; paste one as `<keytype> <base64> [comment]`)"
                    );
                } else {
                    for (i, k) in keys.iter().enumerate() {
                        println!("  [{}] {}", i + 1, shorten(k));
                    }
                }
                let Some(pick) = ask("  which key (number, or paste a line): ")? else {
                    return Ok(());
                };
                let key = match pick.parse::<usize>() {
                    Ok(n) if n >= 1 && n <= keys.len() => keys[n - 1].clone(),
                    _ => pick,
                };
                Answer::Signer {
                    name,
                    principal,
                    key,
                }
            }
            Step::KeyLoaded => {
                let Some(a) = ask("  loaded with -c? [y/N]: ")? else {
                    return Ok(());
                };
                Answer::KeyLoaded(yes(&a))
            }
            Step::Sas | Step::Authorize => {
                let Some(a) = ask("  go ahead? [Y/n]: ")? else {
                    return Ok(());
                };
                if !a.is_empty() && !yes(&a) {
                    println!("stopped; run `war init --guided` again to resume here");
                    return Ok(());
                }
                Answer::Proceed
            }
            Step::SignSas | Step::SignAuthorize => {
                let Some(a) = ask("  sign now? [y/N]: ")? else {
                    return Ok(());
                };
                Answer::SignNow(yes(&a))
            }
            Step::Done => unreachable!("handled above"),
        };
        let effects = match m.answer(answer) {
            Ok(e) => e,
            Err(why) => {
                println!("  refused: {why}");
                continue;
            }
        };
        for effect in effects {
            match effect {
                Effect::Scaffold { program, namespace } => {
                    // The baseline is the next question, not a default.
                    run_program_with(&program, &namespace, Some(root.clone()), Baseline::Deferred)?;
                }
                Effect::Adopt { baseline } => match adopt(&root, &baseline) {
                    Ok(Some(id)) => {
                        println!(
                            "  recorded [adoption] baseline = {id}: nothing up to it is claimed, \
                             owned or verified by any Warrant"
                        );
                        for dir in adr_dirs(&root) {
                            println!("  {}", migrate_line(dir, Some(&id)));
                        }
                    }
                    Ok(None) => println!("  [adoption] is already recorded — left untouched"),
                    // Refused: the tree is unchanged, so the step asks again.
                    Err(why @ InitError::Baseline { .. }) => println!("  refused: {why}"),
                    Err(other) => return Err(other),
                },
                Effect::Write { path, text } => {
                    // The two gates the machine cannot hold: a terminal, and
                    // write-once. Both are checked at the write, not before
                    // the questions, so a pipe that got this far still
                    // writes nothing.
                    if !crate::sign::at_a_terminal() {
                        return Err(InitError::Io {
                            context: format!("{path}: written only from answers at a terminal"),
                            source: std::io::Error::other("no terminal"),
                        });
                    }
                    let full = root.join(&path);
                    if full.exists() {
                        println!("  {path} exists — left untouched (a tool writes it once)");
                        continue;
                    }
                    println!("\n--- {path} ---\n{text}--- end ---");
                    let Some(ok) = ask(&format!("  write {path}? [Y/n]: "))? else {
                        return Ok(());
                    };
                    if !ok.is_empty() && !yes(&ok) {
                        println!("  not written");
                        continue;
                    }
                    if let Some(parent) = full.parent() {
                        fs::create_dir_all(parent)
                            .map_err(io(format!("could not create {parent}")))?;
                    }
                    fs::write(&full, text).map_err(io(format!("could not write {full}")))?;
                    println!("  wrote {path}");
                }
                Effect::ProposeSas { version } => {
                    child(&root, &["sas", "propose", &version])?;
                }
                Effect::Sign { target } => {
                    println!("  running: war sign {target} --ssh-sign");
                    child(&root, &["sign", &target, "--ssh-sign"])?;
                }
                Effect::Prepare { alias } => {
                    child(&root, &["check", &alias])?;
                    child(&root, &["compile"])?;
                    child(&root, &["authorize", &alias])?;
                    m.prepared();
                }
                Effect::Say(text) => println!("{text}"),
                Effect::Stop => {
                    println!("stopped; run `war init --guided` again to resume here");
                    return Ok(());
                }
            }
        }
        let facts = guided::Facts::read(&root);
        m.observe(facts);
    }
}

/// One line from the human. `None` is end of input: a closed stdin stops the
/// conversation rather than spinning on empty answers.
fn ask(text: &str) -> Result<Option<String>, InitError> {
    use std::io::Write;
    let mut out = std::io::stdout();
    out.write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|source| InitError::Io {
            context: "could not write the prompt".to_owned(),
            source,
        })?;
    let mut line = String::new();
    let read = std::io::stdin()
        .read_line(&mut line)
        .map_err(|source| InitError::Io {
            context: "could not read the answer".to_owned(),
            source,
        })?;
    if read == 0 {
        println!();
        return Ok(None);
    }
    Ok(Some(line.trim().to_owned()))
}

fn yes(a: &str) -> bool {
    matches!(a.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

/// `git config user.name`, when git and a name exist; the default answer,
/// never the recorded one.
fn git_user_name() -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["config", "user.name"])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && !s.is_empty()).then_some(s)
}

/// `ssh-add -L`: every loaded public key, one per line, in exactly the shape
/// `allowed_signers` wants after the principal.
fn loaded_keys() -> Vec<String> {
    std::process::Command::new("ssh-add")
        .arg("-L")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| l.starts_with("ssh-") || l.starts_with("sk-"))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn shorten(key: &str) -> String {
    let mut it = key.split_whitespace();
    let kt = it.next().unwrap_or("");
    let b64 = it.next().unwrap_or("");
    let comment = it.collect::<Vec<_>>().join(" ");
    let short = if b64.len() > 20 {
        format!("{}…{}", &b64[..8], &b64[b64.len() - 8..])
    } else {
        b64.to_owned()
    };
    format!("{kt} {short} {comment}").trim_end().to_owned()
}

/// Run this same `war` on the repository, inheriting the terminal — so
/// `war sign` can raise the key's dialog and the human can answer it. The
/// app (M2) does the same; nothing here holds a key.
fn child(root: &Utf8Path, args: &[&str]) -> Result<(), InitError> {
    let exe = std::env::current_exe().map_err(|source| InitError::Io {
        context: "could not find this executable".to_owned(),
        source,
    })?;
    let status = std::process::Command::new(exe)
        .arg("--root")
        .arg(root.as_str())
        .args(args)
        .status()
        .map_err(|source| InitError::Io {
            context: format!("could not run war {}", args.join(" ")),
            source,
        })?;
    if !status.success() {
        println!(
            "  (war {} exited {}; the conversation continues from what the tree says)",
            args.join(" "),
            status.code().unwrap_or(-1)
        );
    }
    Ok(())
}

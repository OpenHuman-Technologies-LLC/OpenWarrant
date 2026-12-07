// SPDX-License-Identifier: Apache-2.0
//! Native question capture, per harness (#515), and the files that install
//! it in a repository.
//!
//! Each harness's own question tool is intercepted and its questions go to
//! the store ([`crate::ask`]); `war hook ask <harness>` reads the harness's
//! payload on stdin, waits for the answers within that harness's hook
//! timeout, and prints what the harness reads back:
//!
//! | harness | tool | how the answer returns | waits |
//! |---|---|---|---|
//! | Claude Code | `AskUserQuestion` (PreToolUse) | `allow` with `updatedInput.answers`: native | 590 s of 600 |
//! | opencode | `question` (plugin replaces `execute`) | the tool's own output: native | 590 s |
//! | Codex | `request_user_input` (PreToolUse) | `deny`, the answer in the reason | 590 s of 600 |
//! | Gemini CLI | `ask_user` (BeforeTool; TUI only) | `deny`, the answer in the reason | 590 s of 600 |
//! | Antigravity | `ask_question` (PreToolUse) | `deny`, the answer in the reason | 25 s of 30 |
//!
//! Where the wait ends first (Antigravity's 30 s), the reason says the
//! question was asked and how to wait for its answer (`war ask --wait
//! <id>`). Capture routes only while an orchestrator is alive, and never the
//! orchestrator's own questions ([`ask::routes`]); otherwise the hook prints
//! nothing and the harness asks as it always did.
//!
//! The files are installed into the repository, never into a user-level
//! configuration (`~/.claude`, `~/.config/opencode`, `~/.codex`,
//! `~/.gemini`). Each carries a marker so `war upgrade` recognizes what is
//! its own: a hook whose command begins `war hook ask`, an MCP server
//! `openwarrant` running `war mcp`, Antigravity's hook named
//! `openwarrant-ask`, the plugin's first line, and the
//! `# openwarrant:begin`/`end` block in `.codex/config.toml`. Everything else
//! in those files is the owner's and is kept byte for byte where untouched.

use crate::Refusal;
use crate::ask::{self, Ask, Opt, Waited};
use crate::lease::Session;
use crate::work::Repo;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

/// The command prefix that marks a hook as this tool's.
pub const HOOK_MARK: &str = "war hook ask";
/// The first line of the opencode plugin.
pub const PLUGIN_MARK: &str = "// openwarrant:capture";
pub const PLUGIN_PATH: &str = ".opencode/plugins/openwarrant-ask.js";
const PLUGIN: &str = include_str!("capture/openwarrant-ask.js");
const AG_NAME: &str = "openwarrant-ask";
const TOML_BEGIN: &str = "# openwarrant:begin";
const TOML_END: &str = "# openwarrant:end";
const CODEX_BLOCK: &str =
    "# openwarrant:begin (war installs this block; war upgrade replaces or removes it)
[features]
default_mode_request_user_input = true

[mcp_servers.openwarrant]
command = \"war\"
args = [\"mcp\"]
# openwarrant:end
";

/// The harnesses `war hook ask` serves, with how long each waits.
pub fn wait_for(harness: &str) -> Option<Duration> {
    Some(Duration::from_secs(match harness {
        "claude" | "opencode" | "codex" | "gemini" => 590,
        "antigravity" => 25,
        _ => return None,
    }))
}

// ── the hook ───────────────────────────────────────────────────────────────

/// The questions in a harness's payload, and its session id when it names
/// one. Shapes are the ones the #515 spike captured.
pub fn questions_of(harness: &str, payload: &Value) -> (Vec<Ask>, Option<String>) {
    let input = match harness {
        "opencode" => payload.clone(),
        "antigravity" => {
            let call = &payload["toolCall"];
            let args = ["args", "arguments", "input", "parameters"]
                .iter()
                .map(|k| &call[*k])
                .find(|v| !v.is_null())
                .cloned()
                .unwrap_or(Value::Null);
            match args {
                Value::String(s) => serde_json::from_str(&s).unwrap_or(Value::Null),
                v => v,
            }
        }
        _ => payload["tool_input"].clone(),
    };
    let session = ["session_id", "sessionID", "conversationId"]
        .iter()
        .find_map(|k| payload[*k].as_str())
        .map(str::to_owned);
    let list: Vec<Value> = match &input["questions"] {
        Value::Array(a) => a.clone(),
        _ if input["question"].is_string() => vec![input.clone()],
        _ => vec![],
    };
    let asks = list
        .iter()
        .filter_map(|q| {
            let text = q["question"].as_str()?.to_owned();
            let mut recommended = None;
            let options: Vec<Opt> = q["options"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|o| {
                            let label = match o {
                                Value::String(s) => s.clone(),
                                _ => o["label"].as_str()?.to_owned(),
                            };
                            if label.to_ascii_lowercase().contains("(recommended)") {
                                recommended.get_or_insert_with(|| label.clone());
                            }
                            Some(Opt {
                                label,
                                description: o["description"].as_str().unwrap_or("").to_owned(),
                            })
                        })
                        .take(ask::MAX_OPTIONS)
                        .collect()
                })
                .unwrap_or_default();
            Some(Ask {
                header: q["header"].as_str().unwrap_or("").to_owned(),
                text,
                options,
                recommended,
                multi: q["multiSelect"].as_bool().unwrap_or(false)
                    || q["multiple"].as_bool().unwrap_or(false),
                human: false,
                work: None,
            })
        })
        .collect();
    (asks, session)
}

/// What a hook run ended with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Not routed: the harness asks as usual.
    Pass,
    /// Every question answered, in order: (question, answer).
    Answered(Vec<(String, String)>),
    /// Asked; at least one answer not yet given within the wait.
    NotYet(Vec<String>),
}

/// Store the payload's questions as `me` and wait up to `budget` for every
/// answer.
pub fn capture(
    repo: &Repo,
    harness: &str,
    payload: &Value,
    mut me: Session,
    budget: Duration,
) -> Result<Outcome, Refusal> {
    let (asks, session) = questions_of(harness, payload);
    if let Some(s) = session.filter(|_| me.harness == harness) {
        me.id = s;
    }
    if asks.is_empty() || !ask::routes(repo, &me) {
        return Ok(Outcome::Pass);
    }
    let mut ids = vec![];
    for a in &asks {
        ids.push(ask::post(repo, &me, a)?);
    }
    let end = Instant::now() + budget;
    let mut got = vec![];
    for q in &ids {
        let left = end.saturating_duration_since(Instant::now());
        match ask::wait(repo, &q.id, left)? {
            Waited::Answered(q, a) => got.push((q.text, a.text)),
            Waited::NotYet(_) => {
                return Ok(Outcome::NotYet(ids.iter().map(|q| q.id.clone()).collect()));
            }
        }
    }
    Ok(Outcome::Answered(got))
}

fn answered_reason(got: &[(String, String)]) -> String {
    let pairs: Vec<String> = got.iter().map(|(q, a)| format!("{q:?} = {a:?}")).collect();
    format!(
        "The user answered through the OpenWarrant orchestrator: {}. Use this as the user's \
         choice and continue; do not ask again.",
        pairs.join("; ")
    )
}

fn not_yet_reason(ids: &[String]) -> String {
    let first = ids.first().map_or("", String::as_str);
    format!(
        "Asked the OpenWarrant orchestrator as {}; the answer will arrive. Run `war ask --wait {first}` \
         (or call war_ask with wait={first}) to receive it; do not ask again.",
        ids.join(", ")
    )
}

/// What `war hook ask <harness>` prints for an outcome. Empty: nothing, so
/// the harness proceeds as usual.
pub fn render(harness: &str, payload: &Value, out: &Outcome) -> String {
    let deny = |reason: String| match harness {
        "claude" | "codex" => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }}),
        "opencode" => json!({ "text": reason }),
        _ => json!({ "decision": "deny", "reason": reason }),
    };
    let v = match out {
        Outcome::Pass if harness == "opencode" => json!({ "passthrough": true }),
        Outcome::Pass => return String::new(),
        Outcome::NotYet(ids) => deny(not_yet_reason(ids)),
        Outcome::Answered(got) => match harness {
            "claude" => {
                let mut input = payload["tool_input"].clone();
                let answers: serde_json::Map<String, Value> = got
                    .iter()
                    .map(|(q, a)| (q.clone(), Value::String(a.clone())))
                    .collect();
                input["answers"] = Value::Object(answers);
                json!({"hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "allow",
                    "updatedInput": input,
                }})
            }
            "opencode" => {
                let answers: Vec<Vec<String>> = got
                    .iter()
                    .map(|(_, a)| a.split(", ").map(str::to_owned).collect())
                    .collect();
                json!({ "answers": answers, "text": answered_reason(got) })
            }
            _ => deny(answered_reason(got)),
        },
    };
    format!("{v}\n")
}

/// The reply of Claude Code's `--permission-prompt-tool` (`war_prompt`):
/// `AskUserQuestion` answered through the store, every other tool refused.
pub fn prompt_reply(repo: &Repo, input: &Value, me: Session) -> Value {
    if input["tool_name"].as_str() != Some("AskUserQuestion") {
        return json!({"behavior": "deny",
            "message": "this prompt tool answers questions only; that tool is not allowed in this run"});
    }
    let payload = json!({ "tool_input": input["input"].clone() });
    let budget = wait_for("claude").unwrap_or_default();
    match capture(repo, "claude", &payload, me, budget) {
        Ok(Outcome::Answered(got)) => {
            let mut upd = input["input"].clone();
            upd["answers"] = Value::Object(
                got.into_iter()
                    .map(|(q, a)| (q, Value::String(a)))
                    .collect(),
            );
            json!({"behavior": "allow", "updatedInput": upd})
        }
        Ok(Outcome::NotYet(ids)) => json!({"behavior": "deny", "message": not_yet_reason(&ids)}),
        Ok(Outcome::Pass) => json!({"behavior": "deny",
            "message": "no orchestrator is taking questions; ask with war_ask, or go on with your best judgment"}),
        Err(r) => json!({"behavior": "deny", "message": r.to_string()}),
    }
}

// ── the installed files ────────────────────────────────────────────────────

/// One installed file: its path, and its new text (None: remove it).
pub type Change = (String, Option<String>);

fn hook_cmd(harness: &str) -> String {
    format!("{HOOK_MARK} {harness}")
}

fn ours_hook(group: &Value) -> bool {
    group["hooks"].as_array().is_some_and(|hs| {
        hs.iter().any(|h| {
            h["command"]
                .as_str()
                .is_some_and(|c| c.starts_with(HOOK_MARK))
        })
    })
}

fn ours_mcp(v: &Value) -> bool {
    v["command"] == "war" && v["args"] == json!(["mcp"])
}

/// `obj[path..]` as an object, created when missing.
fn obj<'a>(v: &'a mut Value, key: &str) -> &'a mut serde_json::Map<String, Value> {
    if !v[key].is_object() {
        v[key] = json!({});
    }
    v[key].as_object_mut().expect("just made an object")
}

/// A JSON settings file with its hook groups under `hooks.<event>`, and an
/// MCP server under `mcpServers`, set (`on`) or taken out.
fn json_file(
    old: Option<&str>,
    on: bool,
    event: &str,
    group: Option<Value>,
    mcp: Option<Value>,
) -> Result<Option<String>, String> {
    let mut v: Value = match old {
        Some(t) if !t.trim().is_empty() => serde_json::from_str(t).map_err(|e| e.to_string())?,
        _ => json!({}),
    };
    if !v.is_object() {
        return Err("not a JSON object".into());
    }
    if let Some(g) = group {
        let hooks = obj(&mut v, "hooks");
        let list = hooks.entry(event).or_insert_with(|| json!([]));
        if let Some(a) = list.as_array_mut() {
            a.retain(|x| !ours_hook(x));
            if on {
                a.push(g);
            }
            if a.is_empty() {
                hooks.remove(event);
            }
        }
        if hooks.is_empty() {
            v.as_object_mut().expect("object").remove("hooks");
        }
    }
    if let Some(m) = mcp {
        let servers = obj(&mut v, "mcpServers");
        let theirs = servers.get("openwarrant").is_some_and(|s| !ours_mcp(s));
        if !theirs {
            servers.remove("openwarrant");
            if on {
                servers.insert("openwarrant".into(), m);
            }
        }
        if servers.is_empty() {
            v.as_object_mut().expect("object").remove("mcpServers");
        }
    }
    Ok(if v.as_object().is_some_and(serde_json::Map::is_empty) {
        None
    } else {
        Some(serde_json::to_string_pretty(&v).expect("serializes") + "\n")
    })
}

fn antigravity_file(old: Option<&str>, on: bool) -> Result<Option<String>, String> {
    let mut v: Value = match old {
        Some(t) if !t.trim().is_empty() => serde_json::from_str(t).map_err(|e| e.to_string())?,
        _ => json!({}),
    };
    let o = v.as_object_mut().ok_or("not a JSON object")?;
    o.remove(AG_NAME);
    if on {
        o.insert(
            AG_NAME.into(),
            json!({"PreToolUse": [{"matcher": "ask_question", "hooks": [
                {"type": "command", "command": hook_cmd("antigravity"), "timeout": 30}
            ]}]}),
        );
    }
    Ok(if o.is_empty() {
        None
    } else {
        Some(serde_json::to_string_pretty(&v).expect("serializes") + "\n")
    })
}

/// `.codex/config.toml`: the marked block set or taken out. A file whose own
/// tables would clash with the block (`[features]`, `[mcp_servers.openwarrant]`)
/// is left alone.
fn codex_config(old: Option<&str>, on: bool) -> Result<Option<String>, String> {
    let text = old.unwrap_or("");
    let lines: Vec<&str> = text.lines().collect();
    let b = lines.iter().position(|l| l.starts_with(TOML_BEGIN));
    let e = lines.iter().position(|l| l.trim() == TOML_END);
    let outside: Vec<&str> = match (b, e) {
        (Some(b), Some(e)) if b < e => lines[..b].iter().chain(&lines[e + 1..]).copied().collect(),
        (None, None) => lines.clone(),
        _ => return Err("a broken openwarrant block".into()),
    };
    let mut rest = outside.join("\n");
    if !rest.is_empty() {
        rest.push('\n');
    }
    if on {
        let clash = outside.iter().any(|l| {
            let l = l.trim();
            l == "[features]"
                || l.starts_with("features.")
                || l == "[mcp_servers.openwarrant]"
                || l.starts_with("[mcp_servers.openwarrant.")
        });
        if clash {
            return Err("its own [features] or [mcp_servers.openwarrant] would clash".into());
        }
        let sep = if rest.is_empty() || rest.ends_with("\n\n") {
            ""
        } else {
            "\n"
        };
        return Ok(Some(format!("{rest}{sep}{CODEX_BLOCK}")));
    }
    Ok(if rest.trim().is_empty() {
        None
    } else {
        Some(format!("{}\n", rest.trim_end_matches('\n')))
    })
}

/// The capture files for `root`: what to write or remove so they are
/// installed (`on`) or gone. Only changes are listed. A file that does not
/// parse is left alone and named in the second list.
pub fn plan(root: &Path, on: bool) -> (Vec<Change>, Vec<String>) {
    let read = |rel: &str| std::fs::read_to_string(root.join(rel)).ok();
    let mcp = json!({"command": "war", "args": ["mcp"]});
    let group = |matcher: &str, harness: &str, timeout: u64| {
        json!({"matcher": matcher, "hooks": [
            {"type": "command", "command": hook_cmd(harness), "timeout": timeout}
        ]})
    };
    type Edit = Box<dyn Fn(Option<&str>) -> Result<Option<String>, String>>;
    let gem_group = json!({"matcher": "ask_user", "hooks": [
        {"name": "openwarrant-ask", "type": "command", "command": hook_cmd("gemini"), "timeout": 600_000}
    ]});
    let gem_mcp = json!({"command": "war", "args": ["mcp"], "timeout": 600_000});
    let files: Vec<(&str, Edit)> = vec![
        (".claude/settings.json", {
            let g = group("AskUserQuestion", "claude", 600);
            Box::new(move |o| json_file(o, on, "PreToolUse", Some(g.clone()), None))
        }),
        (".mcp.json", {
            let m = mcp.clone();
            Box::new(move |o| json_file(o, on, "", None, Some(m.clone())))
        }),
        (
            PLUGIN_PATH,
            Box::new(move |o| match o {
                Some(t) if !t.starts_with(PLUGIN_MARK) => {
                    Err("a plugin of the same name that is not this tool's".into())
                }
                _ => Ok(on.then(|| PLUGIN.to_owned())),
            }),
        ),
        (".codex/hooks.json", {
            let g = group("request_user_input", "codex", 600);
            Box::new(move |o| json_file(o, on, "PreToolUse", Some(g.clone()), None))
        }),
        (".codex/config.toml", Box::new(move |o| codex_config(o, on))),
        (
            ".agents/hooks.json",
            Box::new(move |o| antigravity_file(o, on)),
        ),
        (".gemini/settings.json", {
            Box::new(move |o| {
                json_file(
                    o,
                    on,
                    "BeforeTool",
                    Some(gem_group.clone()),
                    Some(gem_mcp.clone()),
                )
            })
        }),
    ];
    let (mut changes, mut skipped) = (vec![], vec![]);
    for (rel, edit) in files {
        let old = read(rel);
        match edit(old.as_deref()) {
            Ok(new) if new != old => changes.push((rel.to_owned(), new)),
            Ok(_) => {}
            Err(why) => skipped.push(format!("{rel}: {why}")),
        }
    }
    (changes, skipped)
}

/// Write `changes` under `root`; a removal also removes the directories it
/// emptied, up to `root`.
pub fn apply(root: &Path, changes: &[Change]) -> Result<(), Refusal> {
    let io = |rel: &str, e: std::io::Error| Refusal::new("capture.io", format!("{rel}: {e}"));
    for (rel, text) in changes {
        let path = root.join(rel);
        match text {
            Some(t) => {
                if let Some(d) = path.parent() {
                    std::fs::create_dir_all(d).map_err(|e| io(rel, e))?;
                }
                std::fs::write(&path, t).map_err(|e| io(rel, e))?;
            }
            None => {
                if path.exists() {
                    std::fs::remove_file(&path).map_err(|e| io(rel, e))?;
                }
                let mut d = path.parent();
                while let Some(dir) = d {
                    if dir == root || std::fs::remove_dir(dir).is_err() {
                        break;
                    }
                    d = dir.parent();
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_claude_payload_reads_and_its_answer_is_native() {
        let p: Value = serde_json::from_str(
            r#"{"session_id":"s1","tool_name":"AskUserQuestion","tool_input":{"questions":[
            {"question":"Which colour?","header":"Colour","options":[
            {"label":"Red (Recommended)","description":"warm"},{"label":"Green","description":"calm"}],
            "multiSelect":false}]},"tool_use_id":"t1"}"#,
        )
        .unwrap();
        let (asks, s) = questions_of("claude", &p);
        assert_eq!(s.as_deref(), Some("s1"));
        assert_eq!(asks[0].recommended.as_deref(), Some("Red (Recommended)"));
        assert_eq!(asks[0].options[1].description, "calm");
        let out = render(
            "claude",
            &p,
            &Outcome::Answered(vec![("Which colour?".into(), "Green".into())]),
        );
        let v: Value = serde_json::from_str(&out).unwrap();
        let h = &v["hookSpecificOutput"];
        assert_eq!(h["permissionDecision"], "allow");
        assert_eq!(h["updatedInput"]["answers"]["Which colour?"], "Green");
        assert_eq!(h["updatedInput"]["questions"][0]["header"], "Colour");
        assert_eq!(render("claude", &p, &Outcome::Pass), "");
    }

    #[test]
    fn deny_only_harnesses_carry_the_answer_in_the_reason() {
        let got = Outcome::Answered(vec![("Q?".into(), "Blue".into())]);
        let v: Value = serde_json::from_str(&render("codex", &json!({}), &got)).unwrap();
        let r = v["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap();
        assert!(r.contains("\"Q?\" = \"Blue\""), "{r}");
        assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "deny");
        for h in ["gemini", "antigravity"] {
            let v: Value = serde_json::from_str(&render(h, &json!({}), &got)).unwrap();
            assert_eq!(v["decision"], "deny");
            assert!(v["reason"].as_str().unwrap().contains("Blue"));
        }
        let later = render(
            "antigravity",
            &json!({}),
            &Outcome::NotYet(vec!["q-1".into()]),
        );
        assert!(later.contains("war ask --wait q-1"), "{later}");
    }

    #[test]
    fn installed_files_merge_with_the_owners_and_come_back_out() {
        let mine = r#"{"permissions":{"allow":["Bash(ls)"]},"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"./mine.sh"}]}]}}"#;
        let g = json!({"matcher":"AskUserQuestion","hooks":[{"type":"command","command":"war hook ask claude","timeout":600}]});
        let on = json_file(Some(mine), true, "PreToolUse", Some(g.clone()), None)
            .unwrap()
            .unwrap();
        assert!(on.contains("./mine.sh") && on.contains("war hook ask claude"));
        let again = json_file(Some(&on), true, "PreToolUse", Some(g.clone()), None)
            .unwrap()
            .unwrap();
        assert_eq!(again, on, "idempotent");
        let off = json_file(Some(&on), false, "PreToolUse", Some(g.clone()), None)
            .unwrap()
            .unwrap();
        assert!(off.contains("./mine.sh") && !off.contains("war hook ask"));
        let alone = json_file(None, true, "PreToolUse", Some(g.clone()), None).unwrap();
        assert_eq!(
            json_file(alone.as_deref(), false, "PreToolUse", Some(g), None).unwrap(),
            None,
            "a file only this tool wrote goes"
        );
        assert!(json_file(Some("[1]"), true, "PreToolUse", None, None).is_err());
    }

    #[test]
    fn the_codex_block_upserts_and_refuses_a_clash() {
        let on = codex_config(Some("model = \"x\"\n"), true)
            .unwrap()
            .unwrap();
        assert!(on.starts_with("model = \"x\"\n\n# openwarrant:begin"));
        assert_eq!(codex_config(Some(&on), true).unwrap().unwrap(), on);
        assert_eq!(
            codex_config(Some(&on), false).unwrap().unwrap(),
            "model = \"x\"\n"
        );
        assert!(codex_config(Some("[features]\nx = true\n"), true).is_err());
        assert_eq!(codex_config(Some(CODEX_BLOCK), false).unwrap(), None);
    }

    #[test]
    fn no_installed_text_says_the_words() {
        let all = format!(
            "{PLUGIN}{CODEX_BLOCK}{}{}",
            not_yet_reason(&["q-1".into()]),
            answered_reason(&[("a".into(), "b".into())])
        )
        .to_ascii_lowercase();
        for w in ["sign", "authoriz", "role"] {
            assert!(!all.contains(w), "{w}");
        }
    }
}

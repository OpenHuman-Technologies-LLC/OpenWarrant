// SPDX-License-Identifier: Apache-2.0
//! `war mcp` in a Format 2.0 repository (§14).
//!
//! Every tool here is in front of the model on every turn, so `war mcp` serves
//! only what the CLI cannot do (#532): `war_ask`, which question capture
//! uses, and `war_prompt` for Claude Code's `-p --permission-prompt-tool`.
//! `war mcp --all`, for a harness with no shell, adds the verbs (`war_new`,
//! `war_take`, `war_done`, `war_ls`, `war_log`, `war_drop`) and the
//! orchestrator's `war_questions` and `war_answer`. Each answers with exactly
//! the bytes the CLI prints ([`crate::v2::exec`]), or with the
//! `oh.war/report/v1` envelope when called with `json: true`. There is no
//! signing tool (§9.2); a test below holds the table to that. Plant 419 caps
//! the bytes a client receives.

use std::path::PathBuf;
use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::handler::server::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, ContentBlock, ErrorData as McpError, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{tool, tool_router};
use serde::Deserialize;

use crate::repo::RepoError;
use crate::v2::{Verb, envelope, exec_via};
use openwarrant_doc::ask::{Via, Wait};
use openwarrant_doc::lease;
use openwarrant_doc::verbs::{NewArgs, Reply};
use openwarrant_doc::work::Repo;

pub const INSTRUCTIONS: &str =
    "OpenWarrant 2.0: work items are work/*.md, handled by the `war` CLI.";

/// What `war mcp` serves without `--all`.
const DEFAULT: [&str; 2] = ["war_ask", "war_prompt"];

#[derive(Clone)]
pub struct V2Server {
    root: PathBuf,
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewP {
    pub title: String,
    #[serde(default)]
    pub owns: Vec<String>,
    /// Commands that must pass.
    #[serde(default)]
    pub done: Vec<String>,
    #[serde(default)]
    pub prove: Vec<String>,
    #[serde(default)]
    pub review: bool,
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub open: bool,
    /// Why this is not a duplicate.
    #[serde(default)]
    pub distinct: Option<String>,
    #[serde(default)]
    pub json: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdP {
    pub id: String,
    /// Reprint what this session was already given.
    #[serde(default)]
    pub full: bool,
    #[serde(default)]
    pub json: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DoneP {
    /// Default: the work this session holds.
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub json: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LsP {
    #[serde(default)]
    pub graph: bool,
    #[serde(default)]
    pub full: bool,
    #[serde(default)]
    pub json: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LogP {
    /// Words to match, or one id for its events.
    #[serde(default)]
    pub query: Vec<String>,
    #[serde(default)]
    pub full: bool,
    #[serde(default)]
    pub json: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DropP {
    pub id: String,
    pub why: String,
    #[serde(default)]
    pub json: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct OptP {
    pub label: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AskP {
    #[serde(default)]
    pub question: Option<String>,
    #[serde(default)]
    pub options: Vec<OptP>,
    /// An option's label.
    #[serde(default)]
    pub recommended: Option<String>,
    /// "human": only the owner may answer.
    #[serde(default, rename = "for")]
    pub for_: Option<String>,
    #[serde(default)]
    pub header: Option<String>,
    #[serde(default)]
    pub multi: bool,
    /// How long to block, e.g. 20m.
    #[serde(default)]
    pub wait: Option<String>,
    /// A question already asked.
    #[serde(default)]
    pub resume: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuestionsP {
    /// Block this long, e.g. 20m, until there is one.
    #[serde(default)]
    pub wait: Option<String>,
    #[serde(default)]
    pub json: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnswerP {
    pub id: String,
    /// An option's number or label, or free text.
    pub choice: String,
    /// The owner chose this.
    #[serde(default)]
    pub owner: bool,
    #[serde(default)]
    pub json: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PromptP {
    pub tool_name: String,
    #[serde(default)]
    pub input: serde_json::Value,
}

type ToolResult = Result<CallToolResult, McpError>;

/// A `wait` parameter, in seconds.
fn duration(s: Option<&str>) -> Result<Option<u64>, Reply> {
    s.map(|s| {
        crate::v2::duration(s)
            .map_err(|e| Reply::not(1, "ask.wait", None, format!("ask.wait: {s:?}: {e}")))
    })
    .transpose()
}

/// A parameter schema cut to names, types, descriptions and what is
/// required. Unknown and missing parameters are still refused when called.
fn lean(schema: &mut serde_json::Map<String, serde_json::Value>) {
    for k in [
        "$schema",
        "additionalProperties",
        "default",
        "format",
        "minimum",
    ] {
        schema.remove(k);
    }
    if let Some(t) = schema.get_mut("type")
        && let Some(one) = t
            .as_array()
            .and_then(|a| a.iter().find(|x| *x != "null").cloned())
    {
        *t = one;
    }
    if let Some(p) = schema.get_mut("properties").and_then(|p| p.as_object_mut()) {
        p.values_mut()
            .filter_map(|v| v.as_object_mut())
            .for_each(lean);
    }
    if let Some(i) = schema.get_mut("items").and_then(|i| i.as_object_mut()) {
        lean(i);
    }
}

fn reply_result(command: &str, reply: &Reply, json: bool) -> CallToolResult {
    let mut r = if json {
        let env = envelope(command, reply);
        let mut r = CallToolResult::structured(env.clone());
        r.content = vec![ContentBlock::text(env.to_string())];
        r
    } else {
        CallToolResult::success(vec![ContentBlock::text(reply.text.clone())])
    };
    r.is_error = Some(reply.code == 1);
    r
}

impl V2Server {
    #[must_use]
    pub fn new(root: PathBuf, all: bool) -> Self {
        let mut tool_router = Self::tool_router() + Self::ask_router();
        tool_router
            .map
            .retain(|name, _| all || DEFAULT.contains(&name.as_ref()));
        for route in tool_router.map.values_mut() {
            lean(Arc::make_mut(&mut route.attr.input_schema));
        }
        Self { root, tool_router }
    }

    /// Every tool name, sorted.
    #[must_use]
    pub fn tool_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .tool_router
            .list_all()
            .into_iter()
            .map(|t| t.name.to_string())
            .collect();
        names.sort();
        names
    }

    fn answer(&self, verb: &Verb, json: bool) -> ToolResult {
        let reply = exec_via(&self.root, verb, Via::Mcp);
        let mut r = if json {
            let env = envelope(verb.name(), &reply);
            let mut r = CallToolResult::structured(env.clone());
            r.content = vec![ContentBlock::text(env.to_string())];
            r
        } else {
            CallToolResult::success(vec![ContentBlock::text(reply.text)])
        };
        r.is_error = Some(reply.code != 0);
        Ok(r)
    }
}

#[tool_router(router = tool_router, vis = "pub")]
impl V2Server {
    #[tool(name = "war_new", description = "Write a work document and take it.")]
    fn war_new(&self, Parameters(p): Parameters<NewP>) -> ToolResult {
        let a = NewArgs {
            title: p.title,
            owns: p.owns,
            done: p.done,
            prove: p.prove,
            review: p.review,
            after: p.after,
            open: p.open,
            distinct: p.distinct,
            worktree: None,
            release: false,
            objective: false,
            handoff: false,
        };
        self.answer(&Verb::New(a), p.json)
    }

    #[tool(
        name = "war_take",
        description = "Take open work; returns the document."
    )]
    fn war_take(&self, Parameters(p): Parameters<IdP>) -> ToolResult {
        let v = Verb::Take {
            id: p.id,
            worktree: None,
            full: p.full,
        };
        self.answer(&v, p.json)
    }

    #[tool(
        name = "war_done",
        description = "Run [done]; close the work, or say what fails or waits."
    )]
    fn war_done(&self, Parameters(p): Parameters<DoneP>) -> ToolResult {
        self.answer(
            &Verb::Done {
                id: p.id,
                wait: None,
            },
            p.json,
        )
    }

    #[tool(
        name = "war_ls",
        description = "Open work, its state, and the next ready item.",
        annotations(read_only_hint = true)
    )]
    fn war_ls(&self, Parameters(p): Parameters<LsP>) -> ToolResult {
        let v = Verb::Ls {
            graph: p.graph,
            usage: false,
            full: p.full,
        };
        self.answer(&v, p.json)
    }

    #[tool(
        name = "war_log",
        description = "Finished work, matching words, or one id's events.",
        annotations(read_only_hint = true)
    )]
    fn war_log(&self, Parameters(p): Parameters<LogP>) -> ToolResult {
        let v = Verb::Log {
            query: p.query,
            full: p.full,
        };
        self.answer(&v, p.json)
    }

    #[tool(
        name = "war_drop",
        description = "Close work as dropped, with the reason."
    )]
    fn war_drop(&self, Parameters(p): Parameters<DropP>) -> ToolResult {
        self.answer(
            &Verb::Drop {
                id: p.id,
                why: p.why,
            },
            p.json,
        )
    }
}

#[tool_router(router = ask_router, vis = "pub")]
impl V2Server {
    #[tool(
        name = "war_ask",
        description = "Ask the user a question; blocks until it is answered."
    )]
    async fn war_ask(
        &self,
        Parameters(p): Parameters<AskP>,
        ctx: RequestContext<RoleServer>,
    ) -> ToolResult {
        let asked = match duration(p.wait.as_deref()) {
            Ok(w) => w,
            Err(r) => return Ok(reply_result("ask", &r, false)),
        };
        let root = self.root.clone();
        let a = p.question.map(|text| openwarrant_doc::ask::Ask {
            header: p.header.unwrap_or_default(),
            text,
            options: p
                .options
                .into_iter()
                .map(|o| openwarrant_doc::ask::Opt {
                    label: o.label,
                    description: o.description,
                })
                .collect(),
            recommended: p.recommended,
            multi: p.multi,
            human: p.for_.as_deref() == Some("human"),
            work: None,
        });
        let reply = tokio::task::spawn_blocking(move || {
            let how = Wait {
                asked,
                via: Via::Mcp,
                stop: &|| ctx.ct.is_cancelled(),
            };
            crate::v2::ask_exec(&root, a.as_ref(), p.resume.as_deref(), &how)
        })
        .await
        .map_err(|e| McpError::internal_error(format!("war_ask: {e}"), None))?;
        Ok(reply_result("ask", &reply, false))
    }

    #[tool(
        name = "war_questions",
        description = "Workers' pending questions, and who answers them."
    )]
    async fn war_questions(&self, Parameters(p): Parameters<QuestionsP>) -> ToolResult {
        let wait = match duration(p.wait.as_deref()) {
            Ok(w) => w,
            Err(r) => return Ok(reply_result("questions", &r, p.json)),
        };
        let root = self.root.clone();
        let reply =
            tokio::task::spawn_blocking(move || crate::v2::questions_exec(&root, wait, Via::Mcp))
                .await
                .map_err(|e| McpError::internal_error(format!("war_questions: {e}"), None))?;
        Ok(reply_result("questions", &reply, p.json))
    }

    #[tool(
        name = "war_answer",
        description = "Answer a worker's pending question."
    )]
    fn war_answer(&self, Parameters(p): Parameters<AnswerP>) -> ToolResult {
        let reply = crate::v2::answer_exec(&self.root, &p.id, &p.choice, p.owner);
        Ok(reply_result("answer", &reply, p.json))
    }

    #[tool(
        name = "war_prompt",
        description = "Claude Code's --permission-prompt-tool."
    )]
    async fn war_prompt(&self, Parameters(p): Parameters<PromptP>) -> ToolResult {
        let root = self.root.clone();
        let input = serde_json::json!({"tool_name": p.tool_name, "input": p.input});
        let v = tokio::task::spawn_blocking(move || match Repo::open(&root) {
            Ok(repo) => openwarrant_doc::capture::prompt_reply(&repo, &input, lease::detect()),
            Err(r) => serde_json::json!({"behavior": "deny", "message": r.to_string()}),
        })
        .await
        .map_err(|e| McpError::internal_error(format!("war_prompt: {e}"), None))?;
        Ok(CallToolResult::success(vec![ContentBlock::text(
            v.to_string(),
        )]))
    }
}

#[rmcp::tool_handler(router = self.tool_router)]
impl ServerHandler for V2Server {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions(INSTRUCTIONS);
        info.server_info = rmcp::model::Implementation::new("war", env!("CARGO_PKG_VERSION"));
        info
    }
}

/// Serve on stdio until the client closes the pipe.
pub fn run(root: PathBuf, all: bool) -> Result<(), RepoError> {
    let server = V2Server::new(root, all);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| RepoError::Message(format!("mcp: could not start the runtime: {e}")))?;
    let served = runtime.block_on(async move {
        let service = rmcp::serve_server(server, rmcp::transport::io::stdio())
            .await
            .map_err(|e| RepoError::Message(format!("mcp: initialize failed: {e}")))?;
        service
            .waiting()
            .await
            .map_err(|e| RepoError::Message(format!("mcp: transport task failed: {e}")))?;
        Ok(())
    });
    // The client is gone: a `war_ask` still waiting must not outlive it, nor
    // take the answer.
    runtime.shutdown_background();
    served
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_table_is_what_the_cli_cannot_do() {
        let s = V2Server::new(PathBuf::from("."), false);
        assert_eq!(s.tool_names(), ["war_ask", "war_prompt"]);
    }

    #[test]
    fn a_schema_keeps_its_names_and_types_and_drops_the_rest() {
        let s = V2Server::new(PathBuf::from("."), true);
        for t in s.tool_router.list_all() {
            let text = serde_json::to_string(&t).unwrap();
            for noise in [
                "$schema",
                "\"default\"",
                "null",
                "$ref",
                "additionalProperties",
            ] {
                assert!(!text.contains(noise), "{noise} in {text}");
            }
        }
        let new = s.tool_router.map["war_new"].attr.input_schema.clone();
        assert_eq!(new["properties"]["title"]["type"], "string");
        assert_eq!(new["required"], serde_json::json!(["title"]));
        let ask = s.tool_router.map["war_ask"].attr.input_schema.clone();
        let label = &ask["properties"]["options"]["items"]["properties"]["label"];
        assert_eq!(label["type"], "string");
    }

    #[test]
    fn all_is_the_six_verbs_and_the_question_tools_and_nothing_signs() {
        let s = V2Server::new(PathBuf::from("."), true);
        assert_eq!(
            s.tool_names(),
            [
                "war_answer",
                "war_ask",
                "war_done",
                "war_drop",
                "war_log",
                "war_ls",
                "war_new",
                "war_prompt",
                "war_questions",
                "war_take"
            ]
        );
        // `war_answer` is refused in 1.x, where answering is `war_note`'s
        // and its ladder decides (OW-ADR-0034). 2.0 has neither: there it
        // answers a routed question (#515), and nothing else.
        for refused in super::super::REFUSED_TOOLS
            .iter()
            .filter(|r| **r != "war_answer")
        {
            assert!(!s.tool_names().iter().any(|n| n == refused), "{refused}");
        }
        assert!(!s.tool_names().iter().any(|n| n.contains("sign")));
    }
}

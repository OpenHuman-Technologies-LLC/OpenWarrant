// SPDX-License-Identifier: Apache-2.0
//! `war mcp` in a Format 2.0 repository (§14): `war_new`, `war_take`,
//! `war_done`, `war_ls`, `war_log` and `war_drop`, and the question tools
//! (#515): `war_ask` (blocks until answered or its timeout), `war_questions`,
//! `war_answer`, and `war_prompt` for Claude Code's `-p
//! --permission-prompt-tool`. Each answers with exactly
//! the bytes the CLI prints ([`crate::v2::exec`]), or with the
//! `oh.war/report/v1` envelope when called with `json: true`. There is no
//! signing tool (§9.2); a test below holds the table to that.

use std::path::PathBuf;

use rmcp::ServerHandler;
use rmcp::handler::server::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, ContentBlock, ErrorData as McpError, ServerCapabilities, ServerConfig,
};
use rmcp::{tool, tool_router};
use serde::Deserialize;

use crate::repo::RepoError;
use crate::v2::{Verb, envelope, exec};
use openwarrant_doc::lease;
use openwarrant_doc::verbs::NewArgs;
use openwarrant_doc::work::Repo;

pub const INSTRUCTIONS: &str = "OpenWarrant 2.0. Work items are work/*.md. `war_new` \
writes one and takes it; `war_take` takes open work and returns the document; `war_done` \
runs its [done] checks and closes it, or says what fails or waits. `war_ls` names the next \
ready item. You cannot judge your own `agent` claim, and this server signs nothing. To ask \
the user anything, call `war_ask`: it waits for the answer; if it says no answer yet, call it \
again with `wait`.";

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
    /// Commands that must pass to finish.
    #[serde(default)]
    pub done: Vec<String>,
    #[serde(default)]
    pub after: Vec<String>,
    /// Write without taking.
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
pub struct OptP {
    pub label: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AskP {
    /// The question. Omit when `wait` names one already asked.
    #[serde(default)]
    pub question: Option<String>,
    #[serde(default)]
    pub options: Vec<OptP>,
    /// The label of the option you recommend.
    #[serde(default)]
    pub recommended: Option<String>,
    /// "any" (default) or "human": only the owner may answer.
    #[serde(default, rename = "for")]
    pub for_: Option<String>,
    /// A short tag shown before the question.
    #[serde(default)]
    pub header: Option<String>,
    /// Several options may be chosen.
    #[serde(default)]
    pub multi: bool,
    /// The work item it is about (default: the one this session holds).
    #[serde(default)]
    pub work: Option<String>,
    /// Wait again for this question id instead of asking.
    #[serde(default)]
    pub wait: Option<String>,
    /// Seconds to wait (default 50, at most 3600).
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuestionsP {
    /// Wait up to this many seconds for a question when none is pending.
    #[serde(default)]
    pub wait_secs: Option<u64>,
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
    #[serde(default)]
    pub tool_use_id: Option<String>,
}

type ToolResult = Result<CallToolResult, McpError>;

fn reply_result(
    command: &str,
    reply: &openwarrant_doc::verbs::Reply,
    json: bool,
) -> CallToolResult {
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
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            tool_router: Self::tool_router() + Self::ask_router(),
        }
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
        let reply = exec(&self.root, verb);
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
    #[tool(
        name = "war_new",
        description = "Write a work document (duplicates refused) and take it.",
        annotations(read_only_hint = false)
    )]
    fn war_new(&self, Parameters(p): Parameters<NewP>) -> ToolResult {
        let a = NewArgs {
            title: p.title,
            owns: p.owns,
            done: p.done,
            after: p.after,
            open: p.open,
            distinct: p.distinct,
            worktree: None,
        };
        self.answer(&Verb::New(a), p.json)
    }

    #[tool(
        name = "war_take",
        description = "Take open work; returns the document and its context.",
        annotations(read_only_hint = false)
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
        description = "Run [done]; close the work, or say what fails or waits.",
        annotations(read_only_hint = false)
    )]
    fn war_done(&self, Parameters(p): Parameters<DoneP>) -> ToolResult {
        self.answer(&Verb::Done(p.id), p.json)
    }

    #[tool(
        name = "war_ls",
        description = "Open work, its state, and the next to take.",
        annotations(read_only_hint = true)
    )]
    fn war_ls(&self, Parameters(p): Parameters<LsP>) -> ToolResult {
        let v = Verb::Ls {
            graph: p.graph,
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
        description = "Close work as dropped, with the reason.",
        annotations(read_only_hint = false)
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
        description = "Ask the user (through the orchestrator) a question with options; waits for \
the answer and returns it. If it says no answer yet, call again with wait=<id>.",
        annotations(read_only_hint = false)
    )]
    async fn war_ask(&self, Parameters(p): Parameters<AskP>) -> ToolResult {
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
            work: p.work,
        });
        let secs = p.timeout_secs.unwrap_or(openwarrant_doc::ask::WAIT_SECS);
        let wait = p.wait;
        let reply = tokio::task::spawn_blocking(move || {
            crate::v2::ask_exec(&root, a.as_ref(), wait.as_deref(), secs)
        })
        .await
        .map_err(|e| McpError::internal_error(format!("war_ask: {e}"), None))?;
        Ok(reply_result("ask", &reply, false))
    }

    #[tool(
        name = "war_questions",
        description = "Pending questions from every live worker, one block each with options; \
the first line says who answers. Present each with your own question tool.",
        annotations(read_only_hint = false)
    )]
    async fn war_questions(&self, Parameters(p): Parameters<QuestionsP>) -> ToolResult {
        let root = self.root.clone();
        let reply =
            tokio::task::spawn_blocking(move || crate::v2::questions_exec(&root, p.wait_secs))
                .await
                .map_err(|e| McpError::internal_error(format!("war_questions: {e}"), None))?;
        Ok(reply_result("questions", &reply, p.json))
    }

    #[tool(
        name = "war_answer",
        description = "Answer a pending question: an option's number or label, or free text.",
        annotations(read_only_hint = false)
    )]
    fn war_answer(&self, Parameters(p): Parameters<AnswerP>) -> ToolResult {
        let reply = crate::v2::answer_exec(&self.root, &p.id, &p.choice, p.owner);
        Ok(reply_result("answer", &reply, p.json))
    }

    #[tool(
        name = "war_prompt",
        description = "For `claude -p --permission-prompt-tool`: answers AskUserQuestion through \
the orchestrator; refuses every other tool.",
        annotations(read_only_hint = false)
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
pub fn run(root: PathBuf) -> Result<(), RepoError> {
    let server = V2Server::new(root);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| RepoError::Message(format!("mcp: could not start the runtime: {e}")))?;
    runtime.block_on(async move {
        let service = rmcp::serve_server(server, rmcp::transport::io::stdio())
            .await
            .map_err(|e| RepoError::Message(format!("mcp: initialize failed: {e}")))?;
        service
            .waiting()
            .await
            .map_err(|e| RepoError::Message(format!("mcp: transport task failed: {e}")))?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_the_six_verbs_and_the_question_tools_and_nothing_signs() {
        let s = V2Server::new(PathBuf::from("."));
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

// SPDX-License-Identifier: Apache-2.0
//! `war mcp` in a Format 2.0 repository (§14): `war_new`, `war_take`,
//! `war_done`, `war_ls`, `war_log` and `war_drop`. Each answers with exactly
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
use openwarrant_doc::verbs::NewArgs;

pub const INSTRUCTIONS: &str = "OpenWarrant 2.0. Work items are work/*.md. `war_new` \
writes one and takes it; `war_take` takes open work and returns the document; `war_done` \
runs its [done] checks and closes it, or says what fails or waits. `war_ls` names the next \
ready item. You cannot judge your own `agent` claim, and this server signs nothing.";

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

type ToolResult = Result<CallToolResult, McpError>;

impl V2Server {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            tool_router: Self::tool_router(),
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
    fn the_table_is_the_six_verbs_and_nothing_signs() {
        let s = V2Server::new(PathBuf::from("."));
        assert_eq!(
            s.tool_names(),
            [
                "war_done", "war_drop", "war_log", "war_ls", "war_new", "war_take"
            ]
        );
        for refused in super::super::REFUSED_TOOLS {
            assert!(!s.tool_names().iter().any(|n| n == refused), "{refused}");
        }
        assert!(!s.tool_names().iter().any(|n| n.contains("sign")));
    }
}

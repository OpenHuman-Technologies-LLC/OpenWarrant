// SPDX-License-Identifier: Apache-2.0
//! The one way a test builds a `war` command.
//!
//! A developer's agent session must not leak into a test: `war` keys what a
//! session was already given (`unchanged (...)`) and who holds a claim by
//! these variables, so a test that runs a command twice would differ under a
//! harness. Every command built here has them removed; a test that exercises
//! session behaviour sets one on the command itself, after this.

use std::process::Command;

/// Every variable `session_usage::Harness` (and the claim holder) reads.
const SESSION: [&str; 8] = [
    "CLAUDE_CODE_SESSION_ID",
    "OPENCODE_SESSION_ID",
    "OPENCODE",
    "CODEX_THREAD_ID",
    "CODEX_SESSION_ID",
    "OPENWARRANT_SESSION_ID",
    "KATANA_SESSION_ID",
    "CLAUDECODE",
];

/// `cmd` with the harness session variables removed.
pub fn hermetic(mut cmd: Command) -> Command {
    for name in SESSION {
        cmd.env_remove(name);
    }
    cmd
}

/// The `war` binary under test, with no inherited session.
pub fn war() -> Command {
    hermetic(Command::new(env!("CARGO_BIN_EXE_war")))
}

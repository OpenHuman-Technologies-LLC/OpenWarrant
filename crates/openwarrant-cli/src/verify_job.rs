// SPDX-License-Identifier: Apache-2.0
//! The detached blind verifier (`openwarrant_doc::job`): `war done` starts
//! `war hook verify <dir>` in its own session, so a harness that ends the
//! call that started it does not end the verifier.

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

/// [`openwarrant_doc::job::Starter`]: this binary, `hook verify <dir>`,
/// detached, its stderr in `<dir>/log`.
pub fn start(dir: &Path) -> std::io::Result<()> {
    let log = std::fs::File::create(dir.join("log"))?;
    let mut child = Command::new(std::env::current_exe()?)
        .args(["hook", "verify"])
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .process_group(0)
        .spawn()?;
    // A long-lived caller (`war mcp`) reaps it; a short one leaves it to init.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// `war hook verify <dir>`, run in the repository the job belongs to.
pub fn hook(start: &Path, dir: &Path) -> ExitCode {
    let git = openwarrant_doc::Git::new(start);
    match openwarrant_doc::job::run(&git, dir) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("war hook verify: {e}");
            ExitCode::from(1)
        }
    }
}

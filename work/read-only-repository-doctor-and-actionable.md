+++
id = "OW-71QM"
title = "Read-only repository doctor and actionable readiness diagnostics"
[done]
[[done.prove]]
claim = "malformed configuration produces an actionable doctor report; scope: CLI fixtures with invalid repository TOML and invalid authority TOML."
agent = "Confirm from the change: nonzero exit, specific error diagnostic, valid report envelope;"
[[done.prove]]
claim = "diagnostics do not mutate records or run configured commands; scope: disposable initialized CLI fixture with a backend that writes a marker."
agent = "Confirm from the change: exact file snapshot before/after doctor is equal; marker absent."
[[done.prove]]
claim = "diagnostic coverage does not fabricate authority or admission; scope: CLI JSON fixture reports, absent authority and unknown target."
agent = "Confirm from the change: admission UNKNOWN, execution_authorized false, absent optional"
+++
Provide one read-only CLI report for repository record problems, configuration gaps
and blocked stages, with actionable diagnostic commands. User authorized prompt-only
implementation. This is unverified work; no signing or secure admission claim.

Out of scope: authority activation, host provisioning, executing remediation,
independent verifier execution, and replacing admission across all clients.

Carried over from 1.x OW-WAR-0097 (docs/warrants/OW-WAR-0097); the upgrade commit removed it from the tree, and git log shows it.

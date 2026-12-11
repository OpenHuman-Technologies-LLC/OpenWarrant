+++
id = "OW-PHWY"
title = "View project progress as offline HTML and a locally refreshed dashboard"
[done]
[[done.prove]]
claim = "Offline human-readable artifact; scope: public CLI --html in a repository with explicit work reports."
agent = "Confirm from the change: offline browser renders embedded tracker rows and claimed work state,"
[[done.prove]]
claim = "Local refresh and refusal; scope: public loopback --serve endpoint and browser."
agent = "Confirm from the change: record edits appear on next refresh; failures keep previous content"
[[done.prove]]
claim = "Completion differs from qualification; scope: displayed work reports and existing legacy records."
agent = "Confirm from the change: completed unverified report renders completed/unverified; resolved"
[[done.prove]]
claim = "Independent review and repository checks; scope: exact delivered source and fixtures."
agent = "Confirm from the change: independent review, CLI tests, browser scenarios and cargo xtask gate."
+++
## Problem

The human receives raw progress JSON while the existing HTML view reports legacy
resolution rather than prototype implementation completion.

## Desired Outcome

One read-only HTML viewer works offline and through a loopback server refreshed
from current repository records at a configurable interval. Work-stop responses
link this viewer. Completed work and verification remain separate.

## Scope

CLI viewer adapter, offline snapshot, loopback refresh, explicit agent work-report
display, local evidence links and progress skill guidance.

## Non-goals

No compiler, database, remote hosting, multi-user authentication, write API, signing,
authority inference or implementation of future SDK lifecycle/assurance records.

Carried over from 1.x OW-WAR-0092 (docs/warrants/OW-WAR-0092); the upgrade commit removed it from the tree, and git log shows it.

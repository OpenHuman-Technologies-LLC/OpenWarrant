+++
id = "OW-0E45"
title = "Share reference workflow start checks with read-only admission preview"
owns = ["apps/openwarrant-web/**"]
[done]
[[done.prove]]
claim = "preview does not launch or mutate; scope: disposable HTTP/Git workflow fixtures."
agent = "Confirm from the change: ready report, identical state bytes and absent writer registry."
[[done.prove]]
claim = "start repeats shared checks; scope: exact source, configured identity, completed work, required verification and unknown-cost fixtures."
agent = "Confirm from the change: matching preview and action refusal reasons; prior ready result cannot restart completed work."
[[done.prove]]
claim = "unavailable base remains unknown; scope: nonexistent configured Git commit fixture."
agent = "Confirm from the change: unknown preview, dispatch_permitted false, no attempts."
+++
Expose start requirements before dispatch without granting execution authority. Share checks between reference workflow preview and actual start.

Out of scope: global legacy CLI admission, protected authority cutover, secure approval sessions, independent verification and release qualification.

1.x gave it these paths too, which OW-MQ60 owns: docs/warrants/OW-WAR-0098/**, docs/warrants/generated/**.

Carried over from 1.x OW-WAR-0098 (docs/warrants/OW-WAR-0098); the upgrade commit removed it from the tree, and git log shows it.

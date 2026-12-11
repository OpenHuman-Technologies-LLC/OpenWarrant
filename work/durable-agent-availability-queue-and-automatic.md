+++
id = "OW-PGJ0"
title = "Durable agent availability queue and automatic bounded dispatch"
[done]
[[done.prove]]
claim = "visible waiting and one permitted automatic dispatch; scope: configured reference queue, synthetic availability adapter and real Git/process fixture."
agent = "Confirm from the change: unavailable stays queued without attempt; available creates one attempt;"
[[done.prove]]
claim = "queue cannot bypass current requirements; scope: exact configured source/stage, configuration identity and shared admission checks."
agent = "Confirm from the change: changed source/configuration, unmet dependencies, unknown writer,"
[[done.prove]]
claim = "durable uncertainty and cancellation; scope: queue history and dispatch crash boundaries."
agent = "Confirm from the change: consumed ambiguous request is never replayed; retained matching attempt"
[[done.prove]]
claim = "public interface and bounded observations; scope: authenticated local API/browser and operator-configured availability probe."
agent = "Confirm from the change: readable pending reasons; auth/injected command refusal; unknown,"
+++
An explicitly requested Warrant must remain visible while no eligible agent is
available, then start automatically when one becomes available. Today the reference
app supports immediate dispatch only. Build an opt-in durable queue through the
same admission evaluator and writer controls used for direct starts.

Out of scope: inventing human acceptance, paid metering, provider sandboxing,
automatic unknown-writer replacement, or changing legacy signed contracts.

1.x gave it these paths too, which OW-MQ60 owns: docs/warrants/OW-WAR-0109/**, docs/warrants/generated/**.

1.x gave it these paths too, which OW-9VKZ owns: docs/THREAT_MODEL.md.

1.x gave it these paths too, which OW-0E45 owns: apps/openwarrant-web/**.

Carried over from 1.x OW-WAR-0109 (docs/warrants/OW-WAR-0109); the upgrade commit removed it from the tree, and git log shows it.

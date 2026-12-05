---
schema: oh.war/atom/v1
warrant_uuid: 01a0aaaa-2222-7000-8000-000000000002
role: assurance
jurisdiction: authored
order: 60
classification: internal
---

# Assurance

### OBL-001 — the refund path builds and its unit check passes
- **scope:** the crate in src/.
- **evidence:** the unit gate's exit status.
- **gate:** `gate://ops.unit@1.0.0`

### OBL-002 — a second refund of one charge is refused
- **scope:** refunds of one settled charge, in the provider's sandbox.
- **evidence:** a second refund request and the refusal it gets.

+++
id = "OW-VPCT"
title = "Make SDK document authoring interactive and recoverable"
[done]
[[done.prove]]
claim = "the scoped behavior is observed; scope: interactive authoring adapter calling the same SDK operations as noninteractive CLI; Phase 2 ergonomic SDK consumer; P2-INTERACTIVE."
agent = "Confirm from the change: Select fields, edit and preview human-first documents, retain drafts on cancel/failure, and produce identical validated output for equivalent inputs. Interaction cannot silently approve or verify work. Record exact inputs, outputs, exit codes and source/fixture/build revisions through the public boundary."
[[done.prove]]
claim = "the boundary refuses invalid inputs; scope: malformed, incomplete, conflicting, over-limit and authority-confused inputs for the same boundary; every mapped historical refusal remains in its original profile scope."
agent = "Confirm from the change: observed named refusals, unchanged prior output on failed writes, and mutations of real content rather than fixture-name selection. Positive checks alone are insufficient."
[[done.prove]]
claim = "independent evidence supports qualification of the exact result; scope: qualification only, for this exact result and OBL-001/002; not a condition for reporting unverified work complete."
agent = "Confirm from the change: independent reproduction/review, applicable baseline conditions and secure human acceptance of the exact subject. Late review does not invent pre-work facts."
[[done.prove]]
claim = "Warrant records stay structurally valid; scope: this Warrant's authored records/references; no runtime feature or assurance claim."
cmd = "./target/debug/war check --generated"
+++
## Problem

The revised product needs make sdk document authoring interactive and recoverable. Legacy command behavior does not
establish this SDK/provider contract.

## Desired Outcome

Select fields, edit and preview human-first documents, retain drafts on cancel/failure, and produce identical validated output for equivalent inputs. Interaction cannot silently approve or verify work.

## Scope

Phase 2 ergonomic SDK consumer; P2-INTERACTIVE. Owner: OpenWarrant SDK consumers. Primary phase: 2.
Mixed-phase work delivers its standalone SDK subset before provider integration.

## Non-goals

No ownership of a second semantic compiler, no inferred permissions, no historical
signature rewriting. Phase 3 workflow delivery and Phase 4 promotion remain
separate from a Phase 1 library result. No work outside the stated outcome.

## SAS and Roadmap Traceability

SAS RC.3 and its migration map assign this scope. WAR-SAS-RQ-050 remains the
legacy trace for bounded obligations, not an assertion that RC.3 is accepted.

Carried over from 1.x OW-WAR-0088 (docs/warrants/OW-WAR-0088); the upgrade commit removed it from the tree, and git log shows it.

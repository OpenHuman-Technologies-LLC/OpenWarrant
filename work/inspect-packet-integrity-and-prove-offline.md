+++
id = "OW-0Z1D"
title = "Inspect packet integrity and prove offline provider packages"
distinct = "carried over from 1.x"
[done]
[[done.prove]]
claim = "the scoped behavior is observed; scope: decode_packet/check_packet_integrity with supplied blobs first; offline provider export in Phase 2; S05 integrity subset of T33/T35 (Phase 1); T32–T37 full packages (Phase 2)."
agent = "Confirm from the change: SDK checks schema, hashes, ranges and limits with explicit inputs. Provider constructs and semantically validates portable offline packages; integrity alone never establishes required-context coverage. Record exact inputs, outputs, exit codes and source/fixture/build revisions through the public boundary."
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

The revised product needs inspect packet integrity and prove offline provider packages. Legacy command behavior does not
establish this SDK/provider contract.

## Desired Outcome

SDK checks schema, hashes, ranges and limits with explicit inputs. Provider constructs and semantically validates portable offline packages; integrity alone never establishes required-context coverage.

## Scope

S05 integrity subset of T33/T35 (Phase 1); T32–T37 full packages (Phase 2). Owner: LAMU/provider; SDK boundary. Primary phase: 2.
Mixed-phase work delivers its standalone SDK subset before provider integration.

## Non-goals

No ownership of a second semantic compiler, no inferred permissions, no historical
signature rewriting. Phase 3 workflow delivery and Phase 4 promotion remain
separate from a Phase 1 library result. No work outside the stated outcome.

## SAS and Roadmap Traceability

SAS RC.3 and its migration map assign this scope. WAR-SAS-RQ-050 remains the
legacy trace for bounded obligations, not an assertion that RC.3 is accepted.

Carried over from 1.x OW-WAR-0081 (docs/warrants/OW-WAR-0081); the upgrade commit removed it from the tree, and git log shows it.

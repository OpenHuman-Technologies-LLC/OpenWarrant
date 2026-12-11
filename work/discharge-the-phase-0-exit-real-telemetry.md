+++
id = "OW-ZR87"
title = "Discharge the Phase 0 exit: real telemetry distributions, with a baseline"
[done]
[[done.prove]]
claim = "a baseline exists, recorded before any tuning; scope: §94's eighteen measures, against this repository only, at a named"
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "measures that cannot be taken are named, not zeroed; scope: the subset of §94 requiring instrumented authoring."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "§95 detection runs against real history and fabricates nothing; scope: this repository's commit history at a named commit."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "no §100 reduction is claimed; scope: all sixteen §100 metrics."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the telemetry baseline"
agent = "Confirm from the change: the telemetry baseline"
[[done.prove]]
claim = "the §95 fabrication plants"
agent = "Confirm from the change: the §95 fabrication plants"
[[done.prove]]
claim = "7 of §94's 18 measures are takeable; 11 carry a stated reason"
agent = "Confirm from the change: EV-001"
[[done.prove]]
claim = "a private counter reported 0 adequacy counterexamples; the shared parser reports 51"
agent = "Confirm from the change: EV-001"
[[done.prove]]
claim = "§95's fabrication refusal runs from the shipped binary"
agent = "Confirm from the change: EV-002"
[[done.prove]]
claim = "the unmeasurable eleven are blocked on instrumentation, not on effort"
agent = "Confirm from the change: the unmeasurable eleven are blocked on instrumentation, not on effort"
[[done.prove]]
claim = "no §100 delta is claimed, and none can be"
agent = "Confirm from the change: no §100 delta is claimed, and none can be"
+++
## Problem

§98 Phase 0's exit is "real distributions for authoring cost, amendment
types, and failure causes." §94 lists eighteen measures and eight derived
metrics; OW-WAR-0039 delivered the vocabulary and the untracked-work detector.
Nothing has ever been measured with them.

§100 is where this bites. It says OpenWarrant succeeds when it "measurably
reduces" nine things and increases seven others. Every one of those sixteen
claims is comparative, and there is no BEFORE. A system with no baseline cannot
report a reduction; it can only report a number and hope the reader supplies the
comparison.

## Desired Outcome

A recorded baseline taken before any tuning, and a first distribution
measured against it. §94's derived metrics are computed from real events rather
than defined and left empty.

## Scope

§94's measures and derived metrics, §95's untracked-work detection, and
the §100 metrics that depend on a baseline.

## Non-goals

- No tuning. §94 says assurance defaults SHOULD be tuned from measured
  distributions; measuring is this Warrant, tuning is a later one.
- No claim that any §100 metric has improved. A first measurement is a baseline,
  not a trend.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-078` — Partial; §94 governs.
- Discharges §98 Phase 0 exit and §99 criterion 25.

Carried over from 1.x OW-WAR-0041 (docs/warrants/OW-WAR-0041); the upgrade commit removed it from the tree, and git log shows it.

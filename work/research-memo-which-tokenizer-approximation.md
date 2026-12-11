+++
id = "OW-264A"
title = "Research memo: which tokenizer approximation OpenWarrant uses for §33.7 budgets"
[done]
[[done.prove]]
claim = "the memo's numbers are measured, not asserted; scope: every figure in `docs/research/tokenizer-approximation.md`."
cmd = "./target/debug/war document review"
[[done.prove]]
claim = "the decision follows from the numbers; scope: the memo's Decision section against its Measurements section."
cmd = "./target/debug/war document review"
+++
Decide, with numbers from this repository, which approximation of token
count OpenWarrant uses for §33.7 budgets and the projections that report an
estimate — and record the decision where a later reader finds it.

## Out of scope

Calling a tokenizer. No model API is part of this tool, and none will be
called to measure a Dispatch; the question is which local approximation to
name in the method id.

Carried over from 1.x OW-WAR-0065 (docs/warrants/OW-WAR-0065); the upgrade commit removed it from the tree, and git log shows it.

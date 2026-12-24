# The docs module

The optional module of [FORMAT-2.0](FORMAT-2.0.md) §12.2: documentation that is checked against the code. It is the crate `crates/openwarrant-docs`. The core reader does not depend on it, and a repository that does not use it pays nothing for it.

| command | effect |
|---|---|
| `war docs` | refresh every marker block in tracked markdown |
| `war docs --check` | write nothing; fail on a stale block or a changed example |
| `war docs --views <dir>` | write `board.md`, `graph.md` and `changelog.md` into a directory that holds no tracked files |

Exit status: 0 when everything is as it should be, 1 when something is stale, failed or refused, 2 when all that is left is UNKNOWN. The reply names the first ten problems as `path:line`; the rest are in `.git/ow/reports/docs.txt`.

## Safety

**`war docs` and `war docs --check` run commands written in markdown.** Running them on a branch runs whatever that branch's markdown says, as you.
- Nothing else runs those commands: not `war check`, `war ls`, `war log`, `war take`, the MCP server or the blind verifier. `war docs` refuses inside a verifier, and inside a command it is itself running.
- `war done` runs them only for a document whose own `[done]` says `run = ["war docs --check"]`.
- **In CI, do not run `war docs` on a pull request from a fork,** nor anywhere that holds secrets or a write token while checking out someone else's branch (`pull_request_target`). Run it after merge, or on branches of people who can already push.
- Commands run from the repository root through `sh -c`, without the caller's ssh agent.

## Marker blocks

A marker is a line of its own, outside code fences. Everything between it and `<!-- /ow:gen -->` is replaced; nothing else in the file changes. A block with no end marker is refused, and so is a block whose new text holds a marker. Either way the old text stays.

```markdown
<!-- ow:gen run="war --help" -->
<!-- /ow:gen -->

<!-- ow:gen extract="rust:my_crate::module::Item" -->
<!-- /ow:gen -->

<!-- ow:gen include="docs/design/auth.md#Tokens" -->
<!-- /ow:gen -->
```

- **`run`**: a command's stdout, as markdown. A nonzero exit fails. Past the timeout it is UNKNOWN: `[docs] timeout` in `openwarrant.toml` (FORMAT-2.0 §4.8), when the user sets one; absent, there is no limit.
- **`include`**: the text under one heading of a tracked file, without the heading. An include of an include is refused.
- **`extract`**: a declaration and its doc comment, or a file's public items as a list. A target that is gone fails. A missing toolchain is UNKNOWN.

| language | a file or module | one item | read by |
|---|---|---|---|
| `rust` | `src/a.rs`, `my_crate::m` | `my_crate::m::Item`, `src/a.rs#Item` | the source; for `my_crate::…`, also rustdoc JSON when a nightly toolchain and a `Cargo.lock` are there |
| `python` | `pkg/m.py`, `pkg.m` | `pkg.m.func`, `pkg/m.py#Class.method` | `ast`, with python3; imports nothing |
| `ts` | `src/a.ts` | `src/a.ts#Name` | the compiler API of the `tsc` on PATH |
| `go` | `./pkg` | `./pkg#Name` | `go doc`, offline |

Rust text is cut from the source whether or not a nightly is there, so a block does not change with the machine. The exception is an item that a macro writes: only rustdoc can see it, so without a nightly it is UNKNOWN.

## Examples

A fence marked `ow:example`, and the fence after it holding what it prints:

````markdown
```sh ow:example
printf 'hello\n'
```

```text
hello
```
````

`war docs --check` runs it with `sh` and compares stdout. `war docs` does not rewrite it: the expected output is written by hand.

## Symbol references

With a `[docs]` table in `openwarrant.toml` (it may be empty), `war check` also resolves symbols. A code span that is exactly a path into a library crate of the repository, or exactly a dotted name in one of its Python packages, must name something there. It reads source and runs none of it. What the source cannot settle, such as a macro's output or an inherited attribute, is not reported.

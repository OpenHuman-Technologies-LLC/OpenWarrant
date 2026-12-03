// openwarrant annotate: one line appended to the agent's own read/grep/glob
// result when it touched a governed file (an ADR's rule in force, a pinned
// file, a lane or claim that does not allow it). Silent otherwise, and on any
// failure. On compaction it resets the session's seen record. The line is `war admin annotate`; see .claude/hooks/annotate.sh.
import { execFileSync } from "node:child_process";
import { existsSync, statSync } from "node:fs";
import { isAbsolute, join } from "node:path";

const TOOLS = new Set(["read", "grep", "glob"]);

export default {
  id: "openwarrant.annotate",
  async setup(ctx) {
    const root = process.cwd();
    const local = join(root, "target", "debug", "war");
    const war = existsSync(local) ? local : "war";
    const isFile = (p) => {
      try { return statSync(isAbsolute(p) ? p : join(root, p)).isFile(); } catch { return false; }
    };
    // A compacted session keeps its id but loses what `war start` printed:
    // forget the seen record so its next call is full (#484). Unverified live.
    const stop = new AbortController();
    void (async () => {
      try {
        for await (const ev of ctx.event.subscribe({ types: ["session.compaction.ended"], signal: stop.signal })) {
          const id = ev?.data?.sessionID ?? ev?.sessionID;
          if (!id) continue;
          try {
            execFileSync(war, ["admin", "seen", "--reset"], {
              cwd: root, timeout: 5000, stdio: "ignore", env: { ...process.env, OPENCODE_SESSION_ID: String(id) },
            });
          } catch {}
        }
      } catch {}
    })();
    await ctx.tool.hook("execute.after", (e) => {
      try {
        if (e.status !== "completed" || !TOOLS.has(e.tool)) return;
        const found = [e.input?.path, e.input?.filePath];
        for (const part of e.result?.content ?? []) {
          if (part?.type !== "text") continue;
          for (const line of String(part.text).split("\n").slice(0, 400)) {
            const m = line.match(/^(\/[^\s:][^:]*?):?(?:\d+:.*)?$/);
            if (m) found.push(m[1]);
          }
        }
        const paths = [...new Set(found.filter((p) => typeof p === "string" && p))].filter(isFile).slice(0, 20);
        if (!paths.length) return;
        const text = execFileSync(war, ["admin", "annotate", "--", ...paths], {
          cwd: root, encoding: "utf8", timeout: 5000, stdio: ["ignore", "pipe", "ignore"],
        }).trim();
        if (text) e.result = { ...e.result, content: [...(e.result.content ?? []), { type: "text", text }] };
      } catch {}
    });
    return () => stop.abort();
  },
};

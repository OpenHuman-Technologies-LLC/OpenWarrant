// openwarrant annotate: one line appended to the agent's own read/grep/glob
// result when it touched a governed file (an ADR's rule in force, a pinned
// file, a lane or claim that does not allow it). Silent otherwise, and on any
// failure. The line is `war admin annotate`; see .claude/hooks/annotate.sh.
import { execFileSync } from "node:child_process";
import { existsSync, statSync } from "node:fs";
import { isAbsolute, join } from "node:path";

export const WarAnnotate = async ({ directory, worktree }) => {
  const root = worktree || directory || process.cwd();
  const local = join(root, "target", "debug", "war");
  const war = existsSync(local) ? local : "war";
  const isFile = (p) => {
    try { return statSync(isAbsolute(p) ? p : join(root, p)).isFile(); } catch { return false; }
  };
  return {
    "tool.execute.after": async (input, output) => {
      try {
        if (!["read", "grep", "glob"].includes(input.tool)) return;
        const found = [input.args?.filePath, input.args?.path];
        for (const line of String(output.output ?? "").split("\n").slice(0, 400)) {
          const m = line.match(/^(\/[^\s:][^:]*?):?(?:\d+:.*)?$/);
          if (m) found.push(m[1]);
        }
        const paths = [...new Set(found.filter((p) => typeof p === "string" && p))]
          .filter(isFile).slice(0, 20);
        if (!paths.length) return;
        const text = execFileSync(war, ["admin", "annotate", "--", ...paths], {
          cwd: root, encoding: "utf8", timeout: 5000, stdio: ["ignore", "pipe", "ignore"],
        }).trim();
        if (text) output.output = `${output.output}\n${text}`;
      } catch {}
    },
  };
};

export default { id: "openwarrant.annotate", server: WarAnnotate, setup() {} };

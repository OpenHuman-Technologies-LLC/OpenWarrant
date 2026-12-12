// openwarrant:capture v1. `war init --format 2` and `war upgrade` install this file; `war upgrade` replaces or removes it.
// Routes opencode's native `question` tool to the OpenWarrant orchestrator (#515): `war hook ask opencode` stores
// each question, waits for its answer, and the tool returns it as the user's. With no orchestrator running, the
// question is asked as usual.
import { spawn } from "node:child_process";

function war(payload) {
  return new Promise((resolve) => {
    let out = "";
    let p;
    try {
      p = spawn(process.env.OPENWARRANT_WAR || "war", ["hook", "ask", "opencode"], { stdio: ["pipe", "pipe", "ignore"] });
    } catch {
      return resolve(null);
    }
    p.stdout.on("data", (d) => (out += d));
    p.on("error", () => resolve(null));
    p.on("close", () => {
      try {
        resolve(JSON.parse(out));
      } catch {
        resolve(null);
      }
    });
    p.stdin.on("error", () => {});
    p.stdin.end(JSON.stringify(payload));
  });
}

export default {
  id: "openwarrant-ask",
  async setup(ctx) {
    const tools = await ctx.tool.transform((editor) => {
      if (!editor.get("question")) return;
      editor.update("question", (t) => {
        const native = t.execute;
        t.execute = async (input, call) => {
          const r = await war({ sessionID: call?.sessionID, callID: call?.id, questions: input?.questions ?? [] });
          if (!r || r.passthrough) return native.call(t, input, call);
          const answers = r.answers ?? [];
          return { output: { answers }, content: r.text ?? "", metadata: { answers } };
        };
      });
    });
    return async () => {
      await tools.dispose();
    };
  },
};

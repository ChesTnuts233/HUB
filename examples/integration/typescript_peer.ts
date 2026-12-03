/** C12：真实 Node22.14 attached SDK provider/caller。 */
import process from "node:process";
import {
  connectFromEnvironment,
  HubRpcError,
} from "../../sdks/typescript/src/index.ts";
import type { JsonValue } from "../../sdks/typescript/src/index.ts";

const client = await connectFromEnvironment();
let lastEvent: JsonValue = {};
client.capability(
  "echo",
  async (input, context) => {
    const payload = input as { mode?: string; probe: string };
    await context.progress(0.25, "typescript-started");
    await context.log("info", "typescript-c12-log");
    if (payload.mode === "error")
      throw new HubRpcError(-32602, "typescript expected failure", {
        origin: "typescript",
      });
    if (payload.mode === "slow") {
      const deadline = Date.now() + 5000;
      while (Date.now() < deadline) {
        if (context.isCancelled()) {
          await client.publish("c12.cancelled", {
            origin: "typescript",
            probe: payload.probe,
          });
          context.throwIfCancelled();
        }
        await new Promise((resolve) => setTimeout(resolve, 5));
      }
      throw new HubRpcError(-32603, "cancellation was not delivered");
    }
    await context.progress(1, "typescript-finished");
    return { origin: "typescript", probe: payload.probe };
  },
  { description: "C12 SDK integration", streaming: true },
);
client.capability(
  "exercise",
  async (input): Promise<JsonValue> => {
    const payload = input as { case: string; probe: string };
    let progress = 0;
    let logs = 0;
    const cancel = new AbortController();
    const mode = ["cancel", "timeout"].includes(payload.case)
      ? "slow"
      : payload.case;
    const timeout = payload.case === "timeout" ? 400 : 4000;
    try {
      const result = (await client.request(
        "hub.invoke",
        {
          capability: "com.example.c12-python.echo",
          input: { ...payload, mode },
          timeout_ms: timeout,
        },
        {
          timeoutMs: timeout,
          signal: cancel.signal,
          onProgress() {
            progress++;
            if (payload.case === "cancel") cancel.abort();
          },
          onLog() {
            logs++;
          },
        },
      )) as { output: JsonValue };
      return {
        caller: "typescript",
        code: 0,
        output: result.output,
        progress,
        logs,
      };
    } catch (error) {
      if (!(error instanceof HubRpcError)) throw error;
      return {
        caller: "typescript",
        code: error.code,
        data: error.data ?? null,
        progress,
        logs,
      };
    }
  },
  { description: "C12 SDK integration", streaming: true },
);
client.capability(
  "state",
  () => ({ pid: process.pid, session: client.sessionId, event: lastEvent }),
  { description: "C12 SDK integration", streaming: true },
);
client.capability(
  "emit",
  async (payload) => {
    await client.publish("c12.relay", payload);
    return { published: true };
  },
  { description: "C12 SDK integration", streaming: true },
);
await client.registerCapabilities();
await client.subscribe("c12.relay", (data) => {
  lastEvent = data;
});
await new Promise((resolve) => process.once("SIGTERM", resolve));
await client.close();

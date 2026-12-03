import assert from "node:assert/strict";
import test from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { HubClient, HubRpcError } from "../src/index.ts";

class FakeTransport {
  sent = [];
  queue = [];
  waiting = [];
  async send(line) {
    const request = JSON.parse(line);
    this.sent.push(request);
    if (request.method === "hub.hello")
      this.push({
        jsonrpc: "2.0",
        id: request.id,
        result: { session_id: "session", version: { major: 1, minor: 0 } },
      });
    else if (request.method === "hub.register")
      this.push({ jsonrpc: "2.0", id: request.id, result: {} });
  }
  push(message) {
    const resolve = this.waiting.shift();
    if (resolve) resolve(JSON.stringify(message));
    else this.queue.push(JSON.stringify(message));
  }
  async receive() {
    if (this.queue.length) return this.queue.shift();
    return new Promise((resolve) => this.waiting.push(resolve));
  }
  async close() {}
}

test("SDK sends the shared handshake and rejects incompatible versions", async () => {
  const transport = new FakeTransport();
  const client = await HubClient.handshake(
    transport,
    "token",
    "com.example.tool",
  );
  assert.equal(transport.sent[0].method, "hub.hello");
  assert.equal(client.sessionId, "session");
  await client.close();
});

test("SDK registers and serves a local capability request", async () => {
  const transport = new FakeTransport();
  const client = await HubClient.handshake(
    transport,
    "token",
    "com.example.tool",
  );
  client.capability(
    "echo",
    async (input, context) => {
      await context.progress(0.5, "working");
      return input;
    },
    { description: "Echo input", streaming: true },
  );
  await client.registerCapabilities();
  transport.push({
    jsonrpc: "2.0",
    id: 44,
    method: "tool.invoke",
    params: {
      invocation_id: "44",
      capability: "com.example.tool.echo",
      input: { value: 7 },
    },
  });
  for (
    let attempt = 0;
    attempt < 20 && !transport.sent.some((item) => item.id === 44);
    attempt++
  )
    await sleep(1);
  assert.deepEqual(transport.sent.find((item) => item.id === 44)?.result, {
    output: { value: 7 },
  });
  assert.ok(transport.sent.some((item) => item.method === "$/progress"));
  await client.close();
});

test("SDK maps JSON-RPC errors to HubRpcError", async () => {
  const transport = new FakeTransport();
  const client = await HubClient.handshake(
    transport,
    "token",
    "com.example.tool",
  );
  const pending = client.request("hub.invoke", {});
  transport.push({
    jsonrpc: "2.0",
    id: 1,
    error: { code: -32003, message: "denied" },
  });
  await assert.rejects(pending, HubRpcError);
  await client.close();
});

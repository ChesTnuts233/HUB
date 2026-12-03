import assert from "node:assert/strict";
import test from "node:test";
import { PassThrough, Writable } from "node:stream";
import { setTimeout as sleep } from "node:timers/promises";
import { HubClient, StdioLineTransport } from "../src/index.ts";

class Transport {
  sent = [];
  frames = [];
  waiting = [];
  closed = false;
  async send(line) {
    const request = JSON.parse(line);
    this.sent.push(request);
    if (request.method === "hub.hello") {
      const frame = JSON.stringify({
        jsonrpc: "2.0",
        id: request.id,
        result: { session_id: "s", version: { major: 1, minor: 0 } },
      });
      const waiter = this.waiting.shift();
      if (waiter) waiter.resolve(frame);
      else this.frames.push(frame);
    }
  }
  async receive() {
    if (this.frames.length) return this.frames.shift();
    if (this.closed) throw new Error("closed");
    return new Promise((resolve, reject) =>
      this.waiting.push({ resolve, reject }),
    );
  }
  async close() {
    this.closed = true;
    for (const waiter of this.waiting.splice(0))
      waiter.reject(new Error("closed"));
  }
}
async function until(condition) {
  const deadline = Date.now() + 2000;
  while (!condition()) {
    if (Date.now() > deadline) throw new Error("condition timed out");
    await sleep(2);
  }
}

test(
  "a frame resolved immediately before close cannot start a provider afterward",
  { timeout: 2000 },
  async () => {
    const transport = new Transport();
    const hub = await HubClient.handshake(transport, "token", "tool");
    let invoked = false;
    hub.capability("echo", () => {
      invoked = true;
      return null;
    });
    await until(() => transport.waiting.length > 0);
    transport.waiting.shift().resolve(
      JSON.stringify({
        jsonrpc: "2.0",
        id: 7,
        method: "tool.invoke",
        params: { invocation_id: "7", capability: "echo", input: null },
      }),
    );
    await hub.close();
    await sleep(10);
    assert.equal(invoked, false);
  },
);

test(
  "closing while endpoint discovery is pending closes the late transport without handshake",
  { timeout: 3000 },
  async () => {
    const first = new Transport();
    const hub = await HubClient.handshake(first, "token", "tool");
    let resolve;
    let started = false;
    hub.setReconnect(() => {
      started = true;
      return new Promise((done) => {
        resolve = done;
      });
    });
    await first.close();
    await until(() => started);
    await hub.close();
    const late = new Transport();
    resolve({ transport: late, token: "new", toolId: "tool" });
    await until(() => late.closed);
    assert.deepEqual(late.sent, []);
    assert.equal(hub.isConnected, false);
  },
);

test(
  "stdio backpressure has a finite write deadline and close rejects waiting writes",
  { timeout: 2000 },
  async () => {
    const blocked = () =>
      new Writable({ write() {} });
    const timed = new StdioLineTransport(
      new PassThrough(),
      blocked(),
      8192,
      true,
      20,
    );
    await assert.rejects(timed.send("{}"), (error) => error.code === -32004);
    await assert.rejects(timed.send("{}"), (error) => error.code === -32004);
    await timed.close();
    const closing = new StdioLineTransport(
      new PassThrough(),
      blocked(),
      8192,
      true,
    );
    const pending = closing.send("{}");
    const rejected = assert.rejects(pending, /closed/);
    await closing.close();
    await rejected;
  },
);

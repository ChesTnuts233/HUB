import assert from "node:assert/strict";
import test from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { createServer } from "node:net";
import { once } from "node:events";
import { mkdtemp, writeFile } from "node:fs/promises";
import { fileURLToPath, URL } from "node:url";
import { PassThrough } from "node:stream";
import {
  HubClient,
  HubRpcError,
  StdioLineTransport,
  connectFromEndpointFile,
} from "../src/index.ts";

class Peer {
  sent = [];
  queue = [];
  waiting = [];
  closed = false;
  async send(line) {
    if (this.closed) throw new Error("closed");
    const message = JSON.parse(line);
    this.sent.push(message);
    if (message.method === "hub.hello")
      this.push({
        id: message.id,
        result: { session_id: "s", version: { major: 1, minor: 0 } },
      });
    else if (["hub.register", "hub.event.subscribe"].includes(message.method))
      this.push({ id: message.id, result: {} });
  }
  push(message) {
    const line = JSON.stringify({ jsonrpc: "2.0", ...message });
    const waiter = this.waiting.shift();
    if (waiter) waiter.resolve(line);
    else this.queue.push(line);
  }
  async receive() {
    if (this.queue.length) return this.queue.shift();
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
async function until(predicate) {
  const end = Date.now() + 2000;
  while (!predicate()) {
    if (Date.now() >= end) throw new Error("condition timed out");
    await sleep(2);
  }
}

test(
  "provider cancellation and nested RPC remain responsive; structured errors survive",
  { timeout: 4000 },
  async (t) => {
    const peer = new Peer();
    const client = await HubClient.handshake(peer, "token", "com.example.ts");
    t.after(() => client.close());
    client.capability("nested.echo", async (input, ctx) => {
      await ctx.progress(0.5);
      await ctx.log("info", "log");
      const result = await client.invoke("other.echo", input, 1000);
      assert.deepEqual(result, { output: 7 });
      await new Promise((resolve) => {
        if (ctx.signal.aborted) resolve();
        else ctx.signal.addEventListener("abort", resolve, { once: true });
      });
      ctx.throwIfCancelled();
      return null;
    });
    client.capability("deny", () => {
      throw new HubRpcError(-32003, "denied", { scope: "test" });
    });
    await client.registerCapabilities();
    peer.push({
      id: "provider",
      method: "tool.invoke",
      params: {
        invocation_id: "provider",
        capability: "com.example.ts.nested.echo",
        input: 7,
      },
    });
    await until(() => peer.sent.some((item) => item.method === "hub.invoke"));
    const nested = peer.sent.find((item) => item.method === "hub.invoke");
    peer.push({ id: nested.id, result: { output: 7 } });
    peer.push({ method: "tool.cancel", params: { invocation_id: "provider" } });
    await until(() =>
      peer.sent.some((item) => item.id === "provider" && item.error),
    );
    assert.equal(
      peer.sent.find((item) => item.id === "provider" && item.error).error.code,
      -32005,
    );
    assert.ok(peer.sent.some((item) => item.method === "$/progress"));
    assert.ok(peer.sent.some((item) => item.method === "$/log"));
    peer.push({
      id: "denied",
      method: "tool.invoke",
      params: { invocation_id: "denied", capability: "deny", input: null },
    });
    await until(() => peer.sent.some((item) => item.id === "denied"));
    assert.deepEqual(peer.sent.find((item) => item.id === "denied").error, {
      code: -32003,
      message: "denied",
      data: { scope: "test" },
    });
  },
);

test(
  "caller timeout, abort, disconnect and late replies clean pending requests",
  { timeout: 4000 },
  async (t) => {
    const peer = new Peer();
    const client = await HubClient.handshake(peer, "token", "com.example.ts");
    t.after(() => client.close());
    await assert.rejects(
      client.invoke("other.wait", null, 20),
      (error) => error.code === -32004,
    );
    assert.ok(peer.sent.some((item) => item.method === "hub.cancel"));
    const old = peer.sent.find((item) => item.method === "hub.invoke");
    peer.push({ id: old.id, result: { output: "late" } });
    const controller = new globalThis.AbortController();
    const aborted = client.invoke(
      "other.wait",
      null,
      1000,
      undefined,
      controller.signal,
    );
    controller.abort();
    await assert.rejects(aborted, (error) => error.code === -32005);
    const call = client.invoke("other.wait", null, 1000);
    await peer.close();
    await assert.rejects(call, (error) => error.code === -32008);
  },
);

test(
  "out-of-order calls, progress, logs and wildcard events share one reader",
  { timeout: 4000 },
  async (t) => {
    const peer = new Peer();
    const client = await HubClient.handshake(peer, "token", "com.example.ts");
    t.after(() => client.close());
    const events = [],
      progress = [],
      logs = [];
    await client.subscribe("done.*", (value) => events.push(value));
    const first = client.request(
      "hub.invoke",
      { capability: "other.echo", input: 1 },
      {
        onProgress: (value) => progress.push(value),
        onLog: (value) => logs.push(value),
      },
    );
    const second = client.invoke("other.echo", 2);
    const [a, b] = peer.sent.filter((item) => item.method === "hub.invoke");
    peer.push({
      method: "$/progress",
      params: { invocation_id: String(a.id), progress: 0.5 },
    });
    peer.push({
      method: "$/log",
      params: { invocation_id: String(a.id), level: "info", message: "log" },
    });
    peer.push({
      method: "$/event",
      params: { topic: "done.ok", publisher: "other", data: 3 },
    });
    peer.push({ id: b.id, result: { output: 2 } });
    peer.push({ id: a.id, result: { output: 1 } });
    assert.deepEqual(await first, { output: 1 });
    assert.deepEqual(await second, { output: 2 });
    assert.deepEqual(events, [3]);
    assert.deepEqual(progress, [0.5]);
    assert.equal(logs[0].message, "log");
  },
);

test(
  "stdio adapter frames fragmented input and rejects unterminated EOF",
  { timeout: 2000 },
  async () => {
    const input = new PassThrough(),
      output = new PassThrough();
    const transport = new StdioLineTransport(input, output, 1000, true);
    let sent = "";
    output.on("data", (chunk) => {
      sent += chunk;
    });
    input.write('{"value":');
    input.write("7}\n");
    assert.equal(await transport.receive(), '{"value":7}');
    await transport.send("{}");
    assert.equal(sent, "{}\n");
    input.end("partial");
    await assert.rejects(transport.receive(), /Unterminated/);
    await transport.close();
  },
);

test(
  "endpoint restart re-reads token and re-registers handlers and subscriptions",
  { timeout: 6000 },
  async (t) => {
    const root = fileURLToPath(
      new URL("../../../target/test-tmp/", import.meta.url),
    );
    const directory = await mkdtemp(`${root}06-ts-`);
    const path = `${directory}/endpoint.json`;
    const sockets = new Set();
    const observed = [];
    let restart;
    let finish;
    const finished = new Promise((resolve) => {
      finish = resolve;
    });
    const makeServer = (token, session) =>
      createServer((socket) => {
        sockets.add(socket);
        socket.on("close", () => sockets.delete(socket));
        socket.on("error", () => {});
        let buffer = "";
        socket.on("data", (chunk) => {
          buffer += chunk.toString();
          for (;;) {
            const index = buffer.indexOf("\n");
            if (index < 0) break;
            const request = JSON.parse(buffer.slice(0, index));
            buffer = buffer.slice(index + 1);
            observed.push({ session, ...request });
            if (request.method === "hub.hello") {
              assert.equal(request.params.token, token);
              socket.write(
                JSON.stringify({
                  jsonrpc: "2.0",
                  id: request.id,
                  result: {
                    session_id: session,
                    version: { major: 1, minor: 0 },
                  },
                }) + "\n",
              );
            } else if (request.method) {
              if (request.method === "hub.register")
                assert.equal(request.params.provides[0].name, "echo");
              if (request.method === "hub.event.subscribe") {
                if (session === "first") restart = () => socket.destroy();
                else
                  socket.write(
                    JSON.stringify({
                      jsonrpc: "2.0",
                      id: "provider",
                      method: "tool.invoke",
                      params: {
                        invocation_id: "after",
                        capability: "com.example.ts.echo",
                        input: 9,
                      },
                    }) + "\n",
                  );
              }
              socket.write(
                JSON.stringify({ jsonrpc: "2.0", id: request.id, result: {} }) +
                  "\n",
              );
            } else if (request.id === "provider") {
              assert.equal(request.result.output, 9);
              finish();
            }
          }
        });
      });
    const first = makeServer("old", "first"),
      second = makeServer("new", "second");
    first.listen(0, "127.0.0.1");
    second.listen(0, "127.0.0.1");
    await Promise.all([once(first, "listening"), once(second, "listening")]);
    t.after(async () => {
      for (const socket of sockets) socket.destroy();
      await Promise.all([
        new Promise((resolve) => first.close(resolve)),
        new Promise((resolve) => second.close(resolve)),
      ]);
    });
    await writeFile(
      path,
      JSON.stringify({ port: first.address().port, token: "old" }),
    );
    const client = await connectFromEndpointFile(path, "com.example.ts");
    t.after(() => client.close());
    client.capability("echo", (input) => input);
    await client.registerCapabilities();
    await client.subscribe("done.*", () => {});
    await until(() => restart);
    await writeFile(
      path,
      JSON.stringify({ port: second.address().port, token: "new" }),
    );
    restart();
    await finished;
    assert.equal(client.sessionId, "second");
    assert.ok(
      observed.some(
        (item) =>
          item.session === "second" && item.method === "hub.event.subscribe",
      ),
    );
  },
);

test(
  "invalid handshake is bounded and closes its transport",
  { timeout: 1000 },
  async () => {
    const transport = {
      send: async () => {},
      receive: async () => new Promise(() => {}),
      closed: false,
      async close() {
        this.closed = true;
      },
    };
    await assert.rejects(
      HubClient.handshake(
        transport,
        "token",
        "tool",
        { major: 1, minor: 0 },
        20,
      ),
      (error) => error.code === -32004,
    );
    assert.equal(transport.closed, true);
  },
);

test(
  "handshake rejects incompatible versions and preserves authentication details",
  { timeout: 1000 },
  async () => {
    for (const deny of [false, true]) {
      const peer = new Peer();
      peer.send = async (line) => {
        const request = JSON.parse(line);
        peer.push(
          deny
            ? {
                id: request.id,
                error: {
                  code: -32003,
                  message: "denied",
                  data: { reason: "token" },
                },
              }
            : {
                id: request.id,
                result: { session_id: "s", version: { major: 2, minor: 0 } },
              },
        );
      };
      await assert.rejects(
        HubClient.handshake(peer, "token", "tool"),
        (error) => {
          assert.equal(error.code, deny ? -32003 : -32009);
          if (deny) assert.deepEqual(error.data, { reason: "token" });
          return true;
        },
      );
      assert.equal(peer.closed, true);
    }
  },
);

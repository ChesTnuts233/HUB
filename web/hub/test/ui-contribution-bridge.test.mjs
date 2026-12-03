import assert from "node:assert/strict";
import test from "node:test";
import { MessageChannel } from "node:worker_threads";
import {
  createGenerationGuardedStatePublisher,
  UiContributionBridge,
  isContextEntryUrl,
  isUiBridgeEvent,
  isUiMountAvailable,
  validUiMountInput,
  UI_BRIDGE_CHANNEL,
  UI_BRIDGE_VERSION,
} from "../src/data/ui-contribution-bridge.ts";
import { TauriHubProvider } from "../src/data/tauri-provider.ts";

const FRAME_ID = "4f1fbd59-bbd0-4d59-8ef0-4a4f26c0d434";
const CALL_ID = "1af1a3a3-5cb3-4859-921e-21cf2c9a7d09";
const challenge = "a".repeat(64);
function receipt() {
  return {
    kind: "ui-mounted",
    binding: {
      contextId: "ctx-1",
      frameId: FRAME_ID,
      nonce: "b".repeat(64),
      sessionId: "session-1",
      ownerVersion: "1.0.0",
    },
    owner: { kind: "tool", id: "example" },
    contributionId: "panel",
    entryUrl: "http://hub-ui.ctx-1.localhost/panel.html",
    allowedMethods: [
      "catalog.list",
      "catalog.describe",
      "tool.invoke",
      "call.cancel",
    ],
    allowedCapabilities: ["example.echo"],
  };
}
function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}
function offlineError() {
  return Object.assign(new Error("offline"), { code: "offline" });
}
function makeHarness(adapterOverrides = {}, mountedReceipt = receipt()) {
  const windowMessages = [];
  let pluginPort;
  let listener;
  let markReady;
  const stateWaiters = [];
  const stateEvents = [];
  const messageQueue = [];
  const messageWaiters = [];
  const generation = { current: true };
  const ready = new Promise((resolve) => {
    markReady = resolve;
  });
  const frame = {
    contentWindow: {
      postMessage(message, _origin, transfer) {
        windowMessages.push(message);
        if (message.type === "hub.ui.connect") {
          pluginPort = transfer?.[0];
          pluginPort?.addEventListener("message", (event) => {
            const waiter = messageWaiters.shift();
            if (waiter) waiter(event.data);
            else messageQueue.push(event.data);
          });
          pluginPort?.start();
          pluginPort.postMessage({
            channel: UI_BRIDGE_CHANNEL,
            version: UI_BRIDGE_VERSION,
            nonce: challenge,
            type: "hub.ui.port-ready",
          });
        }
      },
    },
    sandbox: { contains: (v) => v === "allow-scripts" },
  };
  const adapter = {
    mount: async () => mountedReceipt,
    request: async ({ call }) => ({
      kind: "ui-result",
      contextId: "ctx-1",
      id: call.id,
      result: { ok: true },
    }),
    unmount: async () => ({
      kind: "ui-unmounted",
      contextId: "ctx-1",
      closed: true,
    }),
    subscribe: async () => () => undefined,
    ...adapterOverrides,
  };
  const bridge = new UiContributionBridge({
    adapter,
    frame,
    receipt: mountedReceipt,
    expectedOrigin: "http://hub-ui.ctx-1.localhost",
    opaqueSandbox: true,
    generation: 1,
    isGenerationCurrent: () => generation.current,
    listenWindow: (cb) => {
      listener = cb;
      return () => {
        listener = undefined;
      };
    },
    onState: (state, message) => {
      stateEvents.push({ state, message, current: generation.current });
      if (state === "connected") markReady();
      for (const waiter of [...stateWaiters])
        if (waiter.expected === state) {
          stateWaiters.splice(stateWaiters.indexOf(waiter), 1);
          waiter.resolve();
        }
    },
    makeChallenge: () => challenge,
    makeChannel: () => new MessageChannel(),
  });
  const target = frame.contentWindow;
  const accept = (data, origin = "null", source = target) =>
    bridge.handleWindowMessage({ source, origin, data });
  const handshake = async () => {
    const accepted = accept({
      channel: UI_BRIDGE_CHANNEL,
      version: UI_BRIDGE_VERSION,
      type: "hub.ui.ready",
      challenge,
    });
    await ready;
    return accepted;
  };
  const send = (payload) => pluginPort.postMessage(payload);
  const nextMessage = () =>
    messageQueue.length
      ? Promise.resolve(messageQueue.shift())
      : new Promise((resolve) => messageWaiters.push(resolve));
  return {
    bridge,
    frame,
    adapter,
    listener,
    accept,
    handshake,
    send,
    nextMessage,
    windowMessages,
    stateEvents,
    setStale: () => {
      generation.current = false;
    },
    waitState: (expected) =>
      new Promise((resolve) => stateWaiters.push({ expected, resolve })),
    close: () => pluginPort?.close(),
    get pluginPort() {
      return pluginPort;
    },
  };
}
const call = (id, method, params) => ({
  channel: UI_BRIDGE_CHANNEL,
  version: UI_BRIDGE_VERSION,
  nonce: challenge,
  id,
  method,
  params,
});

async function triggerReplayFailure(h, unmountStarted) {
  await h.handshake();
  const initialResponse = h.nextMessage();
  h.send(call(CALL_ID, "catalog.list", {}));
  assert.equal((await initialResponse).type, "hub.ui.result");
  h.send(call(CALL_ID, "catalog.list", {}));
  await unmountStarted.promise;
}

test("UI capability gate is desktop-only and requires all three native methods", () => {
  assert.equal(
    isUiMountAvailable(["ui.mount", "ui.request", "ui.unmount"], "desktop"),
    true,
  );
  assert.equal(
    isUiMountAvailable(["ui.mount", "ui.request"], "desktop"),
    false,
  );
  assert.equal(
    isUiMountAvailable(["ui.mount", "ui.request", "ui.unmount"], "demo"),
    false,
  );
  assert.equal(isUiMountAvailable([], "desktop"), false);
  assert.equal(
    isContextEntryUrl("http://hub-ui.ctx-1.localhost/panel.html", "ctx-1"),
    true,
  );
  assert.equal(
    isContextEntryUrl("hub-ui://ctx-1.localhost/panel.html", "ctx-1"),
    true,
  );
  assert.equal(
    isContextEntryUrl("http://hub-ui.ctx-2.localhost/panel.html", "ctx-2"),
    true,
  );
  assert.equal(
    isContextEntryUrl("http://hub-ui.localhost/ctx-1/panel.html", "ctx-1"),
    false,
  );
  assert.equal(
    isContextEntryUrl(
      "http://hub-ui.ctx-1.localhost.evil.invalid/panel.html",
      "ctx-1",
    ),
    false,
  );
  assert.equal(
    isUiBridgeEvent({
      sessionId: "s",
      seq: 1,
      type: "ui.revoked",
      data: {
        contextId: "c",
        frameId: FRAME_ID,
        reason: "context-closed",
        code: "offline",
      },
    }),
    true,
  );
  assert.equal(
    isUiBridgeEvent({
      sessionId: "s",
      seq: 1,
      type: "ui.feedback",
      data: {
        contextId: "c",
        frameId: FRAME_ID,
        id: CALL_ID,
        method: "tool.progress",
        data: { progress: 0.5 },
      },
    }),
    true,
  );
  assert.equal(
    isUiBridgeEvent({
      sessionId: "s",
      seq: 1,
      type: "ui.feedback",
      data: {
        contextId: "c",
        frameId: FRAME_ID,
        id: CALL_ID,
        method: "hub.admin.delete",
        data: {},
      },
    }),
    false,
  );
});

test("the Host state callback publishes only for its current navigation generation", () => {
  let currentGeneration = 7;
  const published = [];
  const onState = createGenerationGuardedStatePublisher(
    7,
    () => currentGeneration,
    (state, message) => published.push({ state, message }),
  );
  assert.equal(onState("connected"), true);
  currentGeneration++;
  assert.equal(onState("offline", "late"), false);
  assert.deepEqual(published, [{ state: "connected", message: undefined }]);
});

test("Tauri provider serializes the public mount/request/unmount contract and filters session events", async () => {
  const requests = [];
  let eventHandler;
  const transport = {
    invoke: async (_command, args) => {
      requests.push(args.request);
      if (args.request.type === "ui.mount") return receipt();
      if (args.request.type === "ui.request")
        return {
          kind: "ui-result",
          contextId: "ctx-1",
          id: args.request.call.id,
          result: { output: "ok" },
        };
      return { kind: "ui-unmounted", contextId: "ctx-1", closed: true };
    },
    listen: async (_event, handler) => {
      eventHandler = handler;
      return () => {
        eventHandler = undefined;
      };
    },
  };
  const provider = new TauriHubProvider(transport);
  const adapter = provider.createUiAdapter();
  const mounted = await adapter.mount({
    owner: { kind: "tool", id: "example" },
    contributionId: "panel",
    frameId: FRAME_ID,
  });
  assert.equal(mounted.binding.contextId, "ctx-1");
  const result = await adapter.request({
    binding: mounted.binding,
    call: { id: CALL_ID, method: "catalog.list", params: {} },
  });
  assert.deepEqual(result.result, { output: "ok" });
  let received = 0;
  const unlisten = await adapter.subscribe(() => {
    received++;
  });
  eventHandler({
    sessionId: "session-1",
    seq: 1,
    type: "ui.revoked",
    data: {
      contextId: "ctx-1",
      frameId: FRAME_ID,
      reason: "context-closed",
      code: "offline",
    },
  });
  eventHandler({
    sessionId: "session-1",
    seq: 2,
    type: "ui.feedback",
    data: {
      contextId: "ctx-1",
      frameId: FRAME_ID,
      id: CALL_ID,
      method: "admin.reset",
      data: {},
    },
  });
  assert.equal(received, 1);
  unlisten();
  await adapter.unmount({ binding: mounted.binding });
  assert.deepEqual(
    requests.map((request) => request.type),
    ["ui.mount", "ui.request", "ui.unmount"],
  );
  assert.equal(requests[1].binding.nonce, mounted.binding.nonce);
});

test("stage 16 action mount carries the trusted owner version and selected tool context without downgrade", async () => {
  const sent = [];
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      sent.push(args.request);
      return {
        ...receipt(),
        owner: { kind: "plugin", id: "org.plugin" },
        contributionId: "inspect",
        contributionKind: "tool_action",
        placement: "tool-context",
        toolContext: { toolId: "org.target", version: "2.0.0" },
        binding: { ...receipt().binding, ownerVersion: "1.4.0" },
      };
    },
    listen: async () => () => {},
  });
  const adapter = provider.createUiAdapter();
  const request = {
    owner: { kind: "plugin", id: "org.plugin" },
    contributionId: "inspect",
    frameId: FRAME_ID,
    contributionKind: "tool_action",
    ownerVersion: "1.4.0",
    toolContext: { toolId: "org.target", version: "2.0.0" },
  };
  assert.equal(validUiMountInput(request), true);
  await adapter.mount(request);
  assert.deepEqual(sent[0], { type: "ui.mount", ...request });
  await assert.rejects(
    adapter.mount({ ...request, ownerVersion: undefined }),
    /trusted kind, owner version/,
  );
  await assert.rejects(
    adapter.mount({ ...request, toolContext: null }),
    /trusted kind, owner version/,
  );
  assert.equal(sent.length, 1);
  assert.equal(
    validUiMountInput({
      ...request,
      contributionKind: "menu",
      toolContext: null,
    }),
    true,
  );
  assert.equal(
    validUiMountInput({
      ...request,
      contributionKind: "menu",
      toolContext: request.toolContext,
    }),
    false,
  );
});

test("handshake binds exact WindowProxy, opaque origin, challenge and transfers one port", async () => {
  const h = makeHarness();
  assert.equal(
    h.accept(
      {
        channel: UI_BRIDGE_CHANNEL,
        version: 1,
        type: "hub.ui.ready",
        challenge,
      },
      "null",
      {},
    ),
    false,
  );
  assert.equal(
    h.accept(
      {
        channel: UI_BRIDGE_CHANNEL,
        version: 1,
        type: "hub.ui.ready",
        challenge,
      },
      "https://attacker.invalid",
    ),
    false,
  );
  assert.equal(
    h.accept({
      channel: UI_BRIDGE_CHANNEL,
      version: 1,
      type: "hub.ui.ready",
      challenge,
      frameId: FRAME_ID,
    }),
    false,
  );
  assert.equal(await h.handshake(), true);
  assert.equal(
    h.accept({
      channel: UI_BRIDGE_CHANNEL,
      version: 1,
      type: "hub.ui.ready",
      challenge,
    }),
    false,
  );
  assert.ok(h.pluginPort);
  assert.equal(h.bridge.state, "connected");
  await h.bridge.dispose();
  h.close();

  const exactOrigin = makeHarness();
  const connected = exactOrigin.waitState("connected");
  assert.equal(
    exactOrigin.accept(
      {
        channel: UI_BRIDGE_CHANNEL,
        version: 1,
        type: "hub.ui.ready",
        challenge,
      },
      "http://hub-ui.ctx-1.localhost",
    ),
    true,
  );
  await connected;
  await exactOrigin.bridge.dispose();
  exactOrigin.close();
});

test("action handshake receives only the receipt-bound informational toolId", async () => {
  const actionReceipt = {
    ...receipt(),
    contributionKind: "tool_action",
    placement: "tool-context",
    toolContext: { toolId: "org.target", version: "2.0.0" },
  };
  const forwarded = [];
  const h = makeHarness(
    {
      request: async (input) => {
        forwarded.push(input);
        return {
          kind: "ui-result",
          contextId: "ctx-1",
          id: input.call.id,
          result: { ok: true },
        };
      },
    },
    actionReceipt,
  );
  const challengeMessage = h.windowMessages[0];
  assert.deepEqual(challengeMessage, {
    channel: UI_BRIDGE_CHANNEL,
    version: UI_BRIDGE_VERSION,
    type: "hub.ui.challenge",
    challenge,
    toolId: "org.target",
  });
  for (const secretField of [
    "nonce",
    "sessionId",
    "ownerVersion",
    "contextId",
    "owner",
    "toolContext",
  ])
    assert.equal(Object.hasOwn(challengeMessage, secretField), false);

  const panel = makeHarness();
  assert.equal(Object.hasOwn(panel.windowMessages[0], "toolId"), false);
  await panel.bridge.dispose();
  panel.close();
  const menu = makeHarness(
    {},
    {
      ...receipt(),
      contributionKind: "menu",
      placement: "main-menu",
      toolContext: null,
    },
  );
  assert.equal(Object.hasOwn(menu.windowMessages[0], "toolId"), false);
  await menu.bridge.dispose();
  menu.close();

  await h.handshake();
  const rejected = h.nextMessage();
  h.send(
    call(CALL_ID, "catalog.describe", {
      capability: "example.echo",
      toolId: "org.other",
    }),
  );
  assert.equal((await rejected).type, "hub.ui.error");
  assert.equal(forwarded.length, 0);
  const result = h.nextMessage();
  h.send(
    call("2af1a3a3-5cb3-4859-921e-21cf2c9a7d10", "catalog.describe", {
      capability: "example.echo",
    }),
  );
  assert.equal((await result).type, "hub.ui.result");
  assert.equal(forwarded.length, 1);
  assert.equal(forwarded[0].binding, actionReceipt.binding);
  assert.deepEqual(forwarded[0].call.params, { capability: "example.echo" });
  assert.equal(forwarded[0].call.params.toolContext, undefined);
  assert.equal(forwarded[0].call.params.ownerVersion, undefined);
  await h.bridge.dispose();
  h.close();
});

test("bridge does not forward native binding and checks allowed method/capability before IPC", async () => {
  let sent = 0;
  const h = makeHarness({
    request: async ({ call }) => {
      sent++;
      return {
        kind: "ui-result",
        contextId: "ctx-1",
        id: call.id,
        result: { output: "pong" },
      };
    },
  });
  await h.handshake();
  const invalidResponse = h.nextMessage();
  h.send(call(CALL_ID, "tool.invoke", { capability: "other.echo", input: {} }));
  assert.equal((await invalidResponse).type, "hub.ui.error");
  assert.equal(sent, 0);
  const response = h.nextMessage();
  h.send(
    call("2af1a3a3-5cb3-4859-921e-21cf2c9a7d10", "tool.invoke", {
      capability: "example.echo",
      input: { text: "hi" },
    }),
  );
  assert.deepEqual((await response).result, { output: "pong" });
  assert.equal(sent, 1);
  assert.equal(JSON.stringify(h.windowMessages).includes("ctx-1"), false);
  assert.equal(JSON.stringify(h.windowMessages).includes("session-1"), false);
  await h.bridge.dispose();
  h.close();
});

test("real snake-case invocation feedback is call-bound and cancel is limited to this bridge", async () => {
  const invocation = deferred();
  const calls = [];
  let startedResolve;
  const started = new Promise((resolve) => {
    startedResolve = resolve;
  });
  const h = makeHarness({
    request: async ({ call }) => {
      calls.push(call.method);
      if (call.method === "tool.invoke") {
        startedResolve();
        return invocation.promise;
      }
      return {
        kind: "ui-result",
        contextId: "ctx-1",
        id: call.id,
        result: null,
      };
    },
  });
  await h.handshake();
  h.send(
    call(CALL_ID, "tool.invoke", { capability: "example.echo", input: {} }),
  );
  await started;
  const event = {
    sessionId: "session-other",
    seq: 1,
    type: "ui.feedback",
    data: {
      contextId: "ctx-1",
      frameId: FRAME_ID,
      id: CALL_ID,
      method: "tool.progress",
      data: { invocation_id: CALL_ID },
    },
  };
  assert.equal(h.bridge.acceptEvent(event), false);
  const feedbackMessage = h.nextMessage();
  assert.equal(
    h.bridge.acceptEvent({ ...event, sessionId: "session-1", seq: 1 }),
    true,
  );
  assert.equal(
    h.bridge.acceptEvent({ ...event, sessionId: "session-1", seq: 1 }),
    false,
  );
  assert.equal((await feedbackMessage).type, "hub.ui.feedback");
  const cancelDenied = h.nextMessage();
  h.send(
    call("3af1a3a3-5cb3-4859-921e-21cf2c9a7d11", "call.cancel", {
      invocationId: "27df6270-3e77-4de5-871a-8bb2f5d154f2",
    }),
  );
  assert.equal((await cancelDenied).type, "hub.ui.error");
  const cancelOk = h.nextMessage();
  h.send(
    call("4af1a3a3-5cb3-4859-921e-21cf2c9a7d12", "call.cancel", {
      invocationId: CALL_ID,
    }),
  );
  assert.equal((await cancelOk).type, "hub.ui.result");
  assert.deepEqual(calls, ["tool.invoke", "call.cancel"]);
  invocation.resolve({
    kind: "ui-result",
    contextId: "ctx-1",
    id: CALL_ID,
    result: { output: true },
  });
  await h.bridge.dispose();
  h.close();
});

test("invoke id is authorized before native dispatch so an early own cancel is allowed", async () => {
  const invocation = deferred();
  const started = deferred();
  const calls = [];
  const h = makeHarness({
    request: ({ call }) => {
      calls.push(call);
      if (call.method === "tool.invoke") {
        started.resolve();
        return invocation.promise;
      }
      return {
        kind: "ui-result",
        contextId: "ctx-1",
        id: call.id,
        result: null,
      };
    },
  });
  await h.handshake();
  h.send(
    call(CALL_ID, "tool.invoke", {
      capability: "example.echo",
      input: {},
    }),
  );
  await started.promise;
  const cancelResult = h.nextMessage();
  h.send(
    call("3af1a3a3-3cb3-4859-921e-21cf2c9a7d11", "call.cancel", {
      invocationId: CALL_ID,
    }),
  );
  assert.equal((await cancelResult).type, "hub.ui.result");
  assert.deepEqual(
    calls.map((item) => item.method),
    ["tool.invoke", "call.cancel"],
  );

  const feedback = h.nextMessage();
  assert.equal(
    h.bridge.acceptEvent({
      sessionId: "session-1",
      seq: 1,
      type: "ui.feedback",
      data: {
        contextId: "ctx-1",
        frameId: FRAME_ID,
        id: CALL_ID,
        method: "tool.progress",
        data: { invocation_id: CALL_ID },
      },
    }),
    true,
  );
  assert.deepEqual((await feedback).data, { invocation_id: CALL_ID });

  const invokeResult = h.nextMessage();
  invocation.resolve({
    kind: "ui-result",
    contextId: "ctx-1",
    id: CALL_ID,
    result: { output: "done" },
  });
  assert.equal((await invokeResult).type, "hub.ui.result");
  assert.equal(
    h.bridge.acceptEvent({
      sessionId: "session-1",
      seq: 2,
      type: "ui.feedback",
      data: {
        contextId: "ctx-1",
        frameId: FRAME_ID,
        id: CALL_ID,
        method: "tool.progress",
        data: { invocation_id: CALL_ID },
      },
    }),
    false,
  );
  const terminalCancel = h.nextMessage();
  h.send(
    call("4af1a3a3-4e77-4de5-871a-8bb2f5d154f2", "call.cancel", {
      invocationId: CALL_ID,
    }),
  );
  assert.equal(calls.length, 2);
  assert.equal((await terminalCancel).type, "hub.ui.error");
  await h.bridge.dispose();
  h.close();
});

test("revocation closes the port and unmount failure stays visible to the caller", async () => {
  const h = makeHarness({
    unmount: async () => {
      throw new Error("offline");
    },
  });
  await h.handshake();
  assert.equal(
    h.bridge.acceptEvent({
      sessionId: "session-1",
      seq: 2,
      type: "ui.revoked",
      data: {
        contextId: "ctx-1",
        frameId: FRAME_ID,
        reason: "context-closed",
        code: "offline",
      },
    }),
    true,
  );
  assert.equal(h.bridge.state, "offline");
  await assert.rejects(h.bridge.dispose(), /offline/);
  h.close();
});

test("revoked connection reports failed native close and explicit cleanup can finish", async () => {
  const h = makeHarness();
  await h.handshake();
  assert.equal(
    h.bridge.acceptEvent({
      sessionId: "session-1",
      seq: 1,
      type: "ui.revoked",
      data: {
        contextId: "ctx-1",
        frameId: FRAME_ID,
        reason: "context-closed",
        code: "offline",
      },
    }),
    true,
  );
  assert.equal(h.bridge.state, "offline");
  assert.equal(
    h.bridge.acceptEvent({
      sessionId: "session-1",
      seq: 2,
      type: "ui.closed",
      data: { contextId: "ctx-1", frameId: FRAME_ID, closed: false },
    }),
    true,
  );
  assert.equal(h.bridge.state, "unavailable");
  await h.bridge.dispose();
  assert.equal(h.bridge.state, "offline");
  h.close();
});

test("revoked context accepts native closed success while stale-generation close is ignored", async () => {
  const h = makeHarness();
  await h.handshake();
  h.bridge.acceptEvent({
    sessionId: "session-1",
    seq: 1,
    type: "ui.revoked",
    data: {
      contextId: "ctx-1",
      frameId: FRAME_ID,
      reason: "context-closed",
      code: "offline",
    },
  });
  assert.equal(
    h.bridge.acceptEvent({
      sessionId: "session-1",
      seq: 2,
      type: "ui.closed",
      data: { contextId: "ctx-1", frameId: FRAME_ID, closed: true },
    }),
    true,
  );
  assert.equal(h.bridge.state, "offline");
  h.setStale();
  assert.equal(
    h.bridge.acceptEvent({
      sessionId: "session-1",
      seq: 3,
      type: "ui.closed",
      data: { contextId: "ctx-1", frameId: FRAME_ID, closed: false },
    }),
    false,
  );
  assert.equal(h.bridge.state, "offline");
  await h.bridge.dispose();
  h.close();
});

test("late unmount receipt from an obsolete generation cannot restore the old context", async () => {
  const unmount = deferred();
  const h = makeHarness({ unmount: () => unmount.promise });
  await h.handshake();
  h.bridge.acceptEvent({
    sessionId: "session-1",
    seq: 1,
    type: "ui.revoked",
    data: {
      contextId: "ctx-1",
      frameId: FRAME_ID,
      reason: "context-closed",
      code: "offline",
    },
  });
  const cleanup = h.bridge.dispose();
  h.setStale();
  unmount.resolve({ kind: "ui-unmounted", contextId: "ctx-1", closed: true });
  await cleanup;
  assert.equal(h.bridge.state, "offline");
  assert.equal(
    h.bridge.acceptEvent({
      sessionId: "session-1",
      seq: 2,
      type: "ui.closed",
      data: { contextId: "ctx-1", frameId: FRAME_ID, closed: false },
    }),
    false,
  );
  h.close();
});

test("automatic fail cleanup keeps current success and error visible", async () => {
  for (const outcome of ["success", "error"]) {
    const unmountStarted = deferred();
    const unmount = deferred();
    const calls = [];
    const h = makeHarness({
      request: async ({ call }) => {
        calls.push(call);
        return {
          kind: "ui-result",
          contextId: "ctx-1",
          id: call.id,
          result: null,
        };
      },
      unmount: () => {
        unmountStarted.resolve();
        return unmount.promise;
      },
    });
    await triggerReplayFailure(h, unmountStarted);
    assert.equal(h.bridge.state, "unavailable");
    assert.equal(calls.length, 1);
    const cleanup = h.bridge.dispose();
    if (outcome === "success") {
      unmount.resolve({
        kind: "ui-unmounted",
        contextId: "ctx-1",
        closed: true,
      });
      await cleanup;
      assert.equal(h.bridge.state, "offline");
    } else {
      unmount.reject(offlineError());
      await assert.rejects(cleanup, /offline/i);
      assert.equal(h.bridge.state, "unavailable");
      assert.equal(h.stateEvents.at(-1).message, "UI connection is offline.");
    }
    h.close();
  }
});

test("automatic fail cleanup success, error, and throw from an old generation cannot notify its host", async () => {
  for (const outcome of ["success", "error", "throw"]) {
    const unmountStarted = deferred();
    const unmount = deferred();
    const h = makeHarness({
      unmount: () => {
        unmountStarted.resolve();
        if (outcome === "throw") throw offlineError();
        return unmount.promise;
      },
    });
    await triggerReplayFailure(h, unmountStarted);
    const cleanup = h.bridge.dispose();
    const oldStateCount = h.stateEvents.length;
    h.setStale();
    if (outcome === "success") {
      unmount.resolve({
        kind: "ui-unmounted",
        contextId: "ctx-1",
        closed: true,
      });
      await cleanup;
    } else if (outcome === "error") {
      unmount.reject(offlineError());
      await assert.rejects(cleanup, /offline/i);
    } else {
      await assert.rejects(cleanup, /offline/i);
    }
    await Promise.resolve();
    assert.equal(h.stateEvents.length, oldStateCount);
    assert.equal(h.bridge.state, "unavailable");
    h.close();
  }
});

test("revocation fails in-flight frame calls once and ignores their late native result", async () => {
  const request = deferred();
  const started = deferred();
  const h = makeHarness({
    request: ({ call }) => {
      started.resolve();
      return request.promise.then(() => ({
        kind: "ui-result",
        contextId: "ctx-1",
        id: call.id,
        result: { stale: true },
      }));
    },
  });
  await h.handshake();
  const response = h.nextMessage();
  h.send(call(CALL_ID, "catalog.list", {}));
  await started.promise;
  h.bridge.acceptEvent({
    sessionId: "session-1",
    seq: 1,
    type: "ui.revoked",
    data: {
      contextId: "ctx-1",
      frameId: FRAME_ID,
      reason: "context-closed",
      code: "offline",
    },
  });
  assert.deepEqual(await response, {
    channel: UI_BRIDGE_CHANNEL,
    version: UI_BRIDGE_VERSION,
    nonce: challenge,
    type: "hub.ui.error",
    id: CALL_ID,
    error: {
      code: "offline",
      message: "Custom UI context is no longer available.",
    },
  });
  request.resolve();
  await request.promise;
  await Promise.resolve();
  await Promise.resolve();
  assert.equal(h.bridge.state, "offline");
  await h.bridge.dispose();
  h.close();
});

test("navigation generation invalidates a late port message and request ids cannot replay", async () => {
  let sent = 0;
  const h = makeHarness({
    request: async ({ call }) => {
      sent++;
      return {
        kind: "ui-result",
        contextId: "ctx-1",
        id: call.id,
        result: true,
      };
    },
  });
  await h.handshake();
  const firstResponse = h.nextMessage();
  h.send(call(CALL_ID, "catalog.list", {}));
  assert.equal((await firstResponse).type, "hub.ui.result");
  const closed = h.waitState("unavailable");
  h.send(call(CALL_ID, "catalog.list", {}));
  await closed;
  assert.equal(h.bridge.state, "unavailable");
  assert.equal(sent, 1);
  await h.bridge.dispose();
  h.close();
});

test("obsolete navigation generation cannot submit through its stale MessagePort", async () => {
  let sent = 0;
  const unmountStarted = deferred();
  const h = makeHarness({
    unmount: async () => {
      unmountStarted.resolve();
      return {
        kind: "ui-unmounted",
        contextId: "ctx-1",
        closed: true,
      };
    },
    request: async ({ call }) => {
      sent++;
      return {
        kind: "ui-result",
        contextId: "ctx-1",
        id: call.id,
        result: null,
      };
    },
  });
  await h.handshake();
  const stateCount = h.stateEvents.length;
  h.setStale();
  h.send(call("5af1a3a3-5cb3-4859-921e-21cf2c9a7d13", "catalog.list", {}));
  await unmountStarted.promise;
  await h.bridge.dispose();
  assert.equal(h.stateEvents.length, stateCount);
  assert.equal(h.bridge.state, "connected");
  assert.equal(sent, 0);
  h.close();
});

test("per-frame in-flight ceiling rejects the ninth outstanding call", async () => {
  const calls = [];
  let eightStarted;
  const started = new Promise((resolve) => {
    eightStarted = resolve;
  });
  const h = makeHarness({
    request: async ({ call }) => {
      calls.push(call);
      if (calls.length === 8) eightStarted();
      return new Promise(() => undefined);
    },
  });
  await h.handshake();
  const ids = Array.from(
    { length: 9 },
    (_, index) =>
      String(index + 1) + "af1a3a3-5cb3-4859-921e-21cf2c9a7d1" + index,
  );
  const rejected = h.nextMessage();
  for (const id of ids) h.send(call(id, "catalog.list", {}));
  await started;
  assert.equal((await rejected).type, "hub.ui.error");
  assert.equal(calls.length, 8);
  await h.bridge.dispose();
  h.close();
});

test("oversized input and frames with same-origin sandbox permission are rejected", async () => {
  let sent = 0;
  const h = makeHarness({
    request: async ({ call }) => {
      sent++;
      return {
        kind: "ui-result",
        contextId: "ctx-1",
        id: call.id,
        result: null,
      };
    },
  });
  await h.handshake();
  const closed = h.waitState("unavailable");
  h.send(
    call("6af1a3a3-5cb3-4859-921e-21cf2c9a7d14", "tool.invoke", {
      capability: "example.echo",
      input: { text: "x".repeat(256 * 1024 + 1) },
    }),
  );
  await closed;
  assert.equal(sent, 0);
  await h.bridge.dispose();
  h.close();

  const adapter = {
    mount: async () => receipt(),
    request: async () => ({
      kind: "ui-result",
      contextId: "ctx-1",
      id: CALL_ID,
      result: null,
    }),
    unmount: async () => ({
      kind: "ui-unmounted",
      contextId: "ctx-1",
      closed: true,
    }),
    subscribe: async () => () => undefined,
  };
  assert.throws(
    () =>
      new UiContributionBridge({
        adapter,
        frame: {
          contentWindow: { postMessage() {} },
          sandbox: {
            contains: (value) =>
              value === "allow-scripts" || value === "allow-same-origin",
          },
        },
        receipt: receipt(),
        expectedOrigin: "http://hub-ui.ctx-1.localhost",
        opaqueSandbox: true,
        generation: 2,
        listenWindow: () => () => undefined,
        makeChallenge: () => challenge,
      }),
    /opaque sandbox/,
  );
});

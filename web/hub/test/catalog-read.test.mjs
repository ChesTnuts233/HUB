import test from "node:test";
import assert from "node:assert/strict";
import { CatalogReadCoordinator } from "../src/data/catalog-read.ts";
import { CatalogUnknownWriteFence } from "../src/data/catalog-actions.ts";

const deferred = () => {
  let resolve;
  let reject;
  const promise = new Promise((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
};

test("catalog read only commits a result for its current provider/session/snapshot generation", async () => {
  const coordinator = new CatalogReadCoordinator();
  const oldRequest = deferred();
  const newRequest = deferred();
  const provider = {};
  let context = { provider, sessionId: "session-a", sequence: 4 };
  const results = [];
  const run = (request) =>
    coordinator.read({
      context,
      isCurrent: (captured) =>
        captured.provider === context.provider &&
        captured.sessionId === context.sessionId &&
        captured.sequence === context.sequence,
      load: () => request.promise,
      onPending: () => {},
      onResult: (value) => results.push(value),
      onError: (error) => {
        throw error;
      },
    });
  const oldRun = run(oldRequest);
  context = { provider, sessionId: "session-a", sequence: 5 };
  const newRun = run(newRequest);
  newRequest.resolve({ kind: "catalog", readAtMs: 5, sources: [], items: [] });
  await newRun;
  oldRequest.resolve({ kind: "catalog", readAtMs: 4, sources: [], items: [] });
  await oldRun;
  assert.deepEqual(
    results.map((result) => result.readAtMs),
    [5],
  );
});

test("catalog read invalidation ignores a late rejection after page or provider change", async () => {
  const coordinator = new CatalogReadCoordinator();
  const request = deferred();
  let errorCount = 0;
  const running = coordinator.read({
    context: { provider: {}, sessionId: "session-a", sequence: 1 },
    isCurrent: () => true,
    load: () => request.promise,
    onPending: () => {},
    onResult: () => assert.fail("invalidated read committed"),
    onError: () => errorCount++,
  });
  coordinator.invalidate();
  request.reject(new Error("late failure"));
  await running;
  assert.equal(errorCount, 0);
});

test("App catalog read/fence ordering does not let an earlier deferred get release a later unknown write", async () => {
  const coordinator = new CatalogReadCoordinator();
  const fence = new CatalogUnknownWriteFence();
  const provider = {};
  const context = { provider, sessionId: "session-a", sequence: 1 };
  const unknown = {
    operationId: "write-1",
    targetKey: "catalog.refresh:source-1",
    status: "unknown",
    submitting: false,
  };
  const request = deferred();
  const token = fence.beginExplicitRead(context, []);
  const earlierRead = coordinator.read({
    context,
    isCurrent: (captured) =>
      captured.provider === context.provider &&
      captured.sessionId === context.sessionId &&
      captured.sequence === context.sequence,
    load: () => request.promise,
    onPending: () => {},
    onResult: () => fence.finishExplicitRead(token, context, [unknown], true),
    onError: () => assert.fail("the explicit read should succeed"),
  });
  fence.observe(context, [unknown]);
  request.resolve({ kind: "catalog", readAtMs: 2, sources: [], items: [] });
  await earlierRead;
  assert.equal(fence.isBlocked(context, [unknown]), true);

  const afterUnknown = deferred();
  const nextToken = fence.beginExplicitRead(context, [unknown]);
  const currentRead = coordinator.read({
    context,
    isCurrent: () => true,
    load: () => afterUnknown.promise,
    onPending: () => {},
    onResult: () =>
      fence.finishExplicitRead(nextToken, context, [unknown], true),
    onError: () => assert.fail("the later explicit read should succeed"),
  });
  afterUnknown.resolve({
    kind: "catalog",
    readAtMs: 3,
    sources: [],
    items: [],
  });
  await currentRead;
  assert.equal(fence.isBlocked(context, [unknown]), false);
});

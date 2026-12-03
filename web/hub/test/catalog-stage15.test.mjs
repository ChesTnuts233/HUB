import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { URL } from "node:url";
import {
  isCatalogResponse,
  isCatalogRefreshed,
  isHubUiEvent,
  operationArgs,
} from "../src/data/desktop-contract.ts";
import {
  CatalogUnknownWriteFence,
  catalogInstallOperationFor,
} from "../src/data/catalog-actions.ts";
import {
  operationTargetKey,
  emptyOperationStore,
  registerOperationSubmission,
  failOperationSubmission,
} from "../src/data/operation-state.ts";
import { eventRequiresSnapshotRefresh } from "../src/data/operation-state.ts";
import { resolveOperationFeedbackNotice } from "../src/data/operation-feedback.ts";
import { TauriHubProvider } from "../src/data/tauri-provider.ts";
import { catalogSourceBodyState } from "../src/data/catalog-presentation.ts";

const sourceId = "11111111-1111-4111-8111-111111111111";
const observationId = "22222222-2222-4222-8222-222222222222";
const revision = "33333333-3333-4333-8333-333333333333";
const toolId = "com.example.runner";
const catalog = {
  kind: "catalog",
  readAtMs: 20,
  sources: [
    {
      sourceId,
      revision,
      config: { kind: "github", location: "https://github.com/example/tools" },
      status: "ready",
      observationId,
      attemptedAtMs: 10,
      observedAtMs: 10,
      stale: false,
      error: null,
      itemCount: 1,
    },
  ],
  items: [
    {
      sourceId,
      observationId,
      toolId,
      version: "1.2.0",
      name: "Runner",
      description: "Candidate",
      category: null,
      platforms: [],
      installed: false,
      currentVersion: null,
      installable: true,
      platformStatus: "supported",
      stale: false,
      preference: { pinned: false, order: 0, visible: true },
    },
  ],
};
const notRefreshedCatalog = {
  kind: "catalog",
  readAtMs: 50,
  sources: [
    {
      sourceId,
      revision,
      config: { kind: "local", location: "D:/HUB/target/test-tmp/new-source" },
      status: "not-refreshed",
      observationId: null,
      attemptedAtMs: null,
      observedAtMs: null,
      stale: true,
      error: null,
      itemCount: 0,
    },
  ],
  items: [],
};

function readNativeCatalogFixture(name) {
  return JSON.parse(
    readFileSync(
      new URL(
        `./fixtures/plan08-native-catalog-states/${name}`,
        import.meta.url,
      ),
      "utf8",
    ),
  );
}

test("catalog response keeps exact source order and valid source observations", () => {
  assert.equal(isCatalogResponse(catalog), true);
  assert.equal(
    isCatalogResponse({
      ...catalog,
      items: [{ ...catalog.items[0], extra: true }],
    }),
    false,
  );
  assert.equal(
    isCatalogResponse({
      ...catalog,
      items: [{ ...catalog.items[0], observationId: revision }],
    }),
    false,
  );
});

test("catalog source body distinguishes a successful empty observation from ready candidates", () => {
  const fixture = (name) => readNativeCatalogFixture(name);
  const notRefreshed = fixture("A-not-refreshed.json");
  const readyCandidate = fixture("B-ready-candidate.json");
  const firstError = fixture("C-first-error.json");
  const readyEmpty = fixture("D-ready-empty.json");
  const retainedCandidate = fixture("E-error-retained-candidate.json");

  assert.equal(catalogSourceBodyState(notRefreshed.sources[0]), "not-checked");
  assert.equal(catalogSourceBodyState(readyCandidate.sources[0]), "items");
  assert.equal(catalogSourceBodyState(firstError.sources[0]), "error");
  assert.equal(catalogSourceBodyState(readyEmpty.sources[0]), "empty");
  assert.equal(
    catalogSourceBodyState(retainedCandidate.sources[0]),
    "retained",
  );
});

test("unknown catalog writes are released only by a successful explicit read begun after the unknown result", () => {
  const fence = new CatalogUnknownWriteFence();
  const providerA = {};
  const providerB = {};
  const contextA = { provider: providerA, sessionId: "session-A" };
  const contextB = { provider: providerB, sessionId: "session-B" };
  const activity = {
    operationId: "write-1",
    targetKey: "catalog.source.add:one",
    status: "unknown",
    submitting: false,
  };

  // A get begun before timeout cannot clear the unknown write even if it resolves later.
  const beforeUnknown = fence.beginExplicitRead(contextA, []);
  fence.observe(contextA, [activity]);
  fence.finishExplicitRead(beforeUnknown, contextA, [activity], true);
  assert.equal(fence.isBlocked(contextA, [activity]), true);

  // Failed queries and results from a previous provider/session do not release the fence.
  const failed = fence.beginExplicitRead(contextA, [activity]);
  fence.finishExplicitRead(failed, contextA, [activity], false);
  assert.equal(fence.isBlocked(contextA, [activity]), true);
  const oldProviderRead = fence.beginExplicitRead(contextA, [activity]);
  fence.isBlocked(contextB, [activity]);
  fence.finishExplicitRead(oldProviderRead, contextA, [activity], true);
  assert.equal(fence.isBlocked(contextB, [activity]), true);

  // A deliberate successful get from the current provider/session confirms prior uncertainty.
  const currentRead = fence.beginExplicitRead(contextB, [activity]);
  fence.finishExplicitRead(currentRead, contextB, [activity], true);
  assert.equal(fence.isBlocked(contextB, [activity]), false);
});

test("Tauri catalog.get sends only its explicit request and parses an immediate receipt without UUID", async () => {
  const calls = [];
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      calls.push(args);
      return catalog;
    },
    listen: async () => () => {},
  });
  assert.deepEqual(await provider.getCatalog(), catalog);
  assert.deepEqual(calls, [{ request: { type: "catalog.get" } }]);
  assert.deepEqual(await provider.execute({ type: "catalog.get" }), catalog);
  assert.deepEqual(calls[1], { request: { type: "catalog.get" } });
});

test("Tauri catalog.get accepts a nonempty source list with native not-refreshed stale state", async () => {
  const calls = [];
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      calls.push(args);
      return notRefreshedCatalog;
    },
    listen: async () => () => {},
  });
  await assert.doesNotReject(provider.getCatalog());
  assert.deepEqual(calls, [{ request: { type: "catalog.get" } }]);
  assert.equal(isCatalogResponse(notRefreshedCatalog), true);
  assert.equal(
    isCatalogResponse({
      ...notRefreshedCatalog,
      sources: [{ ...notRefreshedCatalog.sources[0], stale: false }],
    }),
    false,
  );
});

test("production TauriHubProvider parses all five original native catalog state fixtures", async () => {
  const names = [
    "A-not-refreshed.json",
    "B-ready-candidate.json",
    "C-first-error.json",
    "D-ready-empty.json",
    "E-error-retained-candidate.json",
  ];
  const fixtures = names.map(readNativeCatalogFixture);
  const calls = [];
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      calls.push(args);
      return fixtures[calls.length - 1];
    },
    listen: async () => () => {},
  });
  const responses = [];
  for (let index = 0; index < names.length; index++)
    responses.push(await provider.getCatalog());

  assert.deepEqual(
    calls,
    names.map(() => ({ request: { type: "catalog.get" } })),
  );
  assert.deepEqual(responses, fixtures);
  assert.deepEqual(
    responses.map((response) => ({
      status: response.sources[0].status,
      stale: response.sources[0].stale,
      sourceError: response.sources[0].error,
      itemCount: response.items.length,
      observationId: response.sources[0].observationId,
    })),
    [
      {
        status: "not-refreshed",
        stale: true,
        sourceError: null,
        itemCount: 0,
        observationId: null,
      },
      {
        status: "ready",
        stale: false,
        sourceError: null,
        itemCount: 1,
        observationId: fixtures[1].sources[0].observationId,
      },
      {
        status: "error",
        stale: true,
        sourceError: "source_unavailable",
        itemCount: 0,
        observationId: null,
      },
      {
        status: "ready",
        stale: false,
        sourceError: null,
        itemCount: 0,
        observationId: fixtures[3].sources[0].observationId,
      },
      {
        status: "error",
        stale: true,
        sourceError: "source_unavailable",
        itemCount: 1,
        observationId: fixtures[1].sources[0].observationId,
      },
    ],
  );
  assert.equal(responses[1].items[0].version, "1.2.3");
  assert.equal(responses[4].items[0].version, "1.2.3");
  assert.equal(
    responses[4].sources[0].observedAtMs,
    responses[1].sources[0].observedAtMs,
  );
  assert.equal(
    responses[4].sources[0].attemptedAtMs >
      responses[1].sources[0].attemptedAtMs,
    true,
  );
});

test("catalog.refreshed not-refreshed events require zero count and null observation times", () => {
  const source = readNativeCatalogFixture("A-not-refreshed.json").sources[0];
  const event = {
    type: "catalog.refreshed",
    sessionId: "catalog-event-session",
    sequence: 1,
    data: {
      kind: "catalog-refreshed",
      sourceId: source.sourceId,
      revision: source.revision,
      status: "not-refreshed",
      observationId: null,
      attemptedAtMs: null,
      observedAtMs: null,
      stale: true,
      cached: false,
      error: null,
      itemCount: 0,
    },
  };
  assert.equal(isHubUiEvent(event), true);
  const invalidResults = [
    { itemCount: 1 },
    { attemptedAtMs: 1 },
    { observedAtMs: 1 },
  ].map((invalid) =>
    isHubUiEvent({ ...event, data: { ...event.data, ...invalid } }),
  );
  assert.deepEqual(invalidResults, [false, false, false]);

  const ready = readNativeCatalogFixture("B-ready-candidate.json").sources[0];
  const failed = readNativeCatalogFixture("C-first-error.json").sources[0];
  for (const sourceState of [ready, failed]) {
    const status = sourceState.status === "ready" ? "ready" : "error";
    assert.equal(
      isHubUiEvent({
        ...event,
        data: {
          ...event.data,
          sourceId: sourceState.sourceId,
          revision: sourceState.revision,
          status,
          observationId: sourceState.observationId,
          attemptedAtMs: sourceState.attemptedAtMs,
          observedAtMs: sourceState.observedAtMs,
          stale: sourceState.stale,
          error: sourceState.error,
          itemCount: sourceState.itemCount,
        },
      }),
      true,
      sourceState.status,
    );
  }
});

test("native not-refreshed to fresh candidate uses exact install identity and retained errors cannot reinstall", () => {
  const notRefreshed = readNativeCatalogFixture("A-not-refreshed.json");
  const fresh = readNativeCatalogFixture("B-ready-candidate.json");
  const retained = readNativeCatalogFixture("E-error-retained-candidate.json");
  assert.equal(notRefreshed.sources[0].sourceId, fresh.sources[0].sourceId);
  assert.equal(notRefreshed.sources[0].status, "not-refreshed");
  assert.equal(fresh.sources[0].status, "ready");
  assert.deepEqual(
    catalogInstallOperationFor(fresh.sources[0], fresh.items[0], () => true),
    {
      type: "tool.install",
      source: {
        kind: "catalog",
        sourceId: fresh.sources[0].sourceId,
        observationId: fresh.sources[0].observationId,
        toolId: fresh.items[0].toolId,
        version: "1.2.3",
      },
    },
  );
  assert.equal(
    retained.sources[0].observationId,
    fresh.sources[0].observationId,
  );
  assert.equal(retained.items[0].observationId, fresh.items[0].observationId);
  assert.equal(retained.sources[0].stale, true);
  assert.equal(retained.items[0].stale, true);
  assert.equal(retained.items[0].installable, false);
  assert.equal(
    catalogInstallOperationFor(
      retained.sources[0],
      retained.items[0],
      () => true,
    ),
    null,
  );
  const firstError = readNativeCatalogFixture("C-first-error.json");
  const readyEmpty = readNativeCatalogFixture("D-ready-empty.json");
  assert.equal(firstError.sources[0].status, "error");
  assert.equal(firstError.sources[0].observationId, null);
  assert.equal(readyEmpty.sources[0].status, "ready");
  assert.notEqual(readyEmpty.sources[0].observationId, null);
  assert.equal(readyEmpty.items.length, 0);
});

test("new source refresh preserves stale old observations and only fresh exact candidates install", async () => {
  const initial = notRefreshedCatalog.sources[0];
  assert.equal(isCatalogResponse(notRefreshedCatalog), true);
  const output = {
    kind: "catalog-refreshed",
    sourceId,
    revision,
    status: "ready",
    observationId,
    attemptedAtMs: 60,
    observedAtMs: 60,
    stale: false,
    cached: false,
    error: null,
    itemCount: 1,
  };
  const freshCandidate = {
    ...catalog.items[0],
    sourceId,
    observationId,
    stale: false,
    installable: true,
  };
  const readySource = {
    ...initial,
    status: "ready",
    observationId,
    attemptedAtMs: 60,
    observedAtMs: 60,
    stale: false,
    itemCount: 1,
  };
  assert.equal(
    isCatalogResponse({
      kind: "catalog",
      readAtMs: 61,
      sources: [readySource],
      items: [freshCandidate],
    }),
    true,
  );
  assert.deepEqual(
    catalogInstallOperationFor(readySource, freshCandidate, () => true),
    {
      type: "tool.install",
      source: {
        kind: "catalog",
        sourceId,
        observationId,
        toolId,
        version: freshCandidate.version,
      },
    },
  );
  const emptyRefresh = { ...output, itemCount: 0 };
  assert.equal(isCatalogRefreshed(emptyRefresh), true);
  const failedRefresh = {
    ...output,
    status: "error",
    observationId: "22222222-2222-4222-8222-222222222222",
    attemptedAtMs: 70,
    observedAtMs: 60,
    stale: true,
    error: "timeout",
    itemCount: 1,
  };
  assert.equal(isCatalogRefreshed(failedRefresh), true);
  assert.equal(failedRefresh.observationId, observationId);
  assert.equal(failedRefresh.stale, true);
  const remove = {
    type: "catalog.source.remove",
    operationId: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    sourceId,
    revision,
  };
  assert.deepEqual(operationArgs(remove), { request: remove });
  assert.equal(remove.type === "tool.uninstall", false);
});

test("catalog.refresh preserves a completed error observation instead of treating it as a successful refresh", async () => {
  const operationId = "77777777-7777-4777-8777-777777777777";
  const output = {
    kind: "catalog-refreshed",
    sourceId,
    revision,
    status: "error",
    observationId,
    attemptedAtMs: 21,
    observedAtMs: 10,
    stale: true,
    cached: false,
    error: "timeout",
    itemCount: 1,
  };
  const calls = [];
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      calls.push(args);
      return { kind: "terminal", operationId, status: "completed", output };
    },
    listen: async () => () => {},
  });
  const receipt = await provider.execute({
    type: "catalog.refresh",
    operationId,
    sourceId,
  });
  assert.deepEqual(calls, [
    { request: { type: "catalog.refresh", operationId, sourceId } },
  ]);
  assert.deepEqual(receipt.output, output);
  const wrongSource = new TauriHubProvider({
    invoke: async () => ({
      kind: "terminal",
      operationId,
      status: "completed",
      output: { ...output, sourceId: revision },
    }),
    listen: async () => () => {},
  });
  await assert.rejects(
    wrongSource.execute({ type: "catalog.refresh", operationId, sourceId }),
  );
});

test("catalog source and install requests preserve exact contract identity and prevent duplicate candidate installs", () => {
  const add = {
    type: "catalog.source.add",
    operationId: "44444444-4444-4444-8444-444444444444",
    source: {
      kind: "github",
      location: "https://github.com/example/tools",
      authMode: "anonymous",
    },
  };
  assert.deepEqual(operationArgs(add), { request: add });
  assert.throws(() =>
    operationArgs({ ...add, source: { ...add.source, token: "sentinel" } }),
  );
  const preference = {
    type: "catalog.set-preferences",
    operationId: "88888888-8888-4888-8888-888888888888",
    toolId,
    preference: { pinned: true, visible: false },
  };
  assert.deepEqual(operationArgs(preference), { request: preference });
  const candidate = catalog.items[0];
  const enabled = [];
  const operation = catalogInstallOperationFor(
    catalog.sources[0],
    candidate,
    (value) => {
      enabled.push(value);
      return true;
    },
  );
  assert.deepEqual(operation, {
    type: "tool.install",
    source: {
      kind: "catalog",
      sourceId,
      observationId,
      toolId,
      version: "1.2.0",
    },
  });
  assert.deepEqual(enabled, [operation]);
  assert.equal(
    operationTargetKey(operation),
    `tool.install:catalog:${sourceId}:${observationId}:${toolId}:1.2.0`,
  );
  assert.equal(
    operationTargetKey({
      type: "tool.install",
      source: { ...operation.source, version: "1.3.0" },
    }),
    `tool.install:catalog:${sourceId}:${observationId}:${toolId}:1.3.0`,
  );
  const first = {
    ...operation,
    operationId: "55555555-5555-4555-8555-555555555555",
  };
  const registered = registerOperationSubmission(emptyOperationStore(), first);
  assert.equal(registered.accepted, true);
  assert.equal(
    registerOperationSubmission(registered.store, {
      ...first,
      operationId: "66666666-6666-4666-8666-666666666666",
    }).accepted,
    false,
  );
  const unknownStore = failOperationSubmission(
    registered.store,
    first,
    first.operationId,
    { code: "timeout", message: "outcome not confirmed", unknown: true },
  );
  assert.equal(unknownStore.byId[first.operationId].status, "unknown");
  const fence = new CatalogUnknownWriteFence();
  assert.equal(
    fence.isBlocked(
      { provider: {}, sessionId: "session-1" },
      Object.values(unknownStore.byId),
    ),
    true,
  );
});

test("stale, unsupported, mismatched-observation, and already-installed catalog candidates cannot install", () => {
  const canAttempt = () => true;
  const item = catalog.items[0];
  assert.equal(
    catalogInstallOperationFor(
      { ...catalog.sources[0], stale: true },
      item,
      canAttempt,
    ),
    null,
  );
  assert.equal(
    catalogInstallOperationFor(
      catalog.sources[0],
      { ...item, stale: true },
      canAttempt,
    ),
    null,
  );
  assert.equal(
    catalogInstallOperationFor(
      catalog.sources[0],
      { ...item, observationId: revision },
      canAttempt,
    ),
    null,
  );
  assert.equal(
    catalogInstallOperationFor(
      catalog.sources[0],
      { ...item, platformStatus: "unsupported" },
      canAttempt,
    ),
    null,
  );
  assert.equal(
    catalogInstallOperationFor(
      catalog.sources[0],
      { ...item, installed: true },
      canAttempt,
    ),
    null,
  );
  assert.equal(
    catalogInstallOperationFor(catalog.sources[0], item, () => false),
    null,
  );
});

test("unknown catalog write blocker is based on outcome, not local timestamps", () => {
  const activity = {
    operationId: "99999999-9999-4999-8999-999999999999",
    invocationId: null,
    toolId: null,
    type: "catalog.refresh",
    status: "unknown",
    phase: "unknown",
    cancellable: false,
    cancelReason: null,
    startedAt: "2026-11-15T00:00:00.000Z",
    finishedAt: null,
    logs: [],
    truncated: false,
    dropped: 0,
    submitting: false,
    targetKey: `catalog.refresh:${sourceId}`,
  };
  const fence = new CatalogUnknownWriteFence();
  const context = { provider: {}, sessionId: "session-1" };
  assert.equal(fence.isBlocked(context, [activity]), true);
  assert.equal(
    fence.isBlocked(context, [{ ...activity, submitting: true }]),
    false,
  );
});

test("catalog.refreshed events invalidate the catalog view; a persisted refresh error is not presented as success", () => {
  const event = {
    type: "catalog.refreshed",
    sessionId: "session-1",
    sequence: 2,
    data: {
      kind: "catalog-refreshed",
      sourceId,
      revision,
      status: "error",
      observationId,
      attemptedAtMs: 11,
      observedAtMs: 10,
      stale: true,
      cached: false,
      error: "timeout",
      itemCount: 1,
    },
  };
  assert.equal(
    eventRequiresSnapshotRefresh(event, {
      store: emptyOperationStore(),
      duplicate: false,
      gap: false,
      newSession: false,
    }),
    true,
  );
  const notice = resolveOperationFeedbackNotice(
    { title: "Submitted", body: "Working", operationId: "op" },
    {
      op: {
        operationId: "op",
        invocationId: null,
        toolId: null,
        type: "catalog.refresh",
        status: "completed",
        phase: "completed",
        cancellable: false,
        cancelReason: null,
        startedAt: "",
        finishedAt: "",
        logs: [],
        truncated: false,
        dropped: 0,
        submitting: false,
        output: { kind: "catalog-refreshed", status: "error" },
      },
    },
    (key) => key,
  );
  assert.equal(notice.body, "catalogRefreshErrorSaved");
  assert.equal(notice.tone, "warning");
});

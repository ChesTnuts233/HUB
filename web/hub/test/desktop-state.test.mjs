import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { URL } from "node:url";
import test from "node:test";
import { TextEncoder } from "node:util";
import { setImmediate as yieldTurn } from "node:timers/promises";
import { renderToStaticMarkup } from "react-dom/server";
import { createElement } from "react";
import {
  applyHubEvent,
  applyReceipt,
  beginOperation,
  emptyOperationStore,
  eventRequiresSnapshotRefresh,
  failOperationSubmission,
  findPendingOperationForTarget,
  replayBootstrapEvents,
  registerOperationSubmission,
  reconcileSnapshot,
  shouldCommitSnapshot,
} from "../src/data/operation-state.ts";
import {
  mapDesktopSnapshot,
  mapToolCatalogCapabilityState,
  mapTransactionDaemonState,
  mapTransactionRestartRequired,
  isUiContributionDescriptor,
  isHubExecuteReceipt,
  isPluginSettingsResponse,
  isHubUiEvent,
  operationArgs,
  prepareHubOperation,
} from "../src/data/desktop-contract.ts";
import { mapTauriError, TauriHubProvider } from "../src/data/tauri-provider.ts";
import { HubDataError } from "../src/data/model.ts";
import { toolUpdatePresentation } from "../src/data/tool-update.ts";
import { PluginSettingsPanel } from "../src/PluginSettingsPanel.tsx";
import { StorageUsagePanel } from "../src/StorageUsagePanel.tsx";
import {
  pluginSettingsNeedsExplicitRead,
  pluginSettingsSetOperation,
} from "../src/data/plugin-settings.ts";
import { SnapshotLifecycle } from "../src/data/snapshot-lifecycle.ts";
import {
  hasSettledOperationState,
  mayUpdateOperationNotice,
  resolveOperationFeedbackNotice,
  runOperationRequest,
} from "../src/data/operation-feedback.ts";
import {
  canUpgradeFromSource,
  hasRollbackVersion,
  rollbackOperationFor,
  upgradeOperationFor,
} from "../src/data/tool-actions.ts";
import { schemaValidationMessage, translate } from "../src/i18n.ts";
import {
  filterCatalogView,
  moveCatalogTool,
  orderCatalogTools,
  readCatalogPreferences,
  saveCatalogPreferences,
  setCatalogPreference,
} from "../src/data/catalog-preferences.ts";
import { settingsPatchFromDraft } from "../src/data/settings-form.ts";
import { runSettingsUpdateRequest } from "../src/data/settings-update.ts";
import {
  scheduleStorageUsageExpiry,
  selectStorageUsageObservation,
  StorageUsageCoordinator,
} from "../src/data/storage-usage.ts";
import { describeStorageUsage } from "../src/data/storage-description.ts";
import {
  AUTOSTART_ACTION_TIMEOUT_MS,
  CREDENTIAL_ACTION_TIMEOUT_MS,
  dispatchCredentialSave,
  isGitHubRepositoryUrl,
  isSystemActionAvailable,
  isSystemActionWrite,
  isVisibleGitHubToken,
  runSystemActionRequest,
  systemActionBlockReason,
  systemActionReceiptMatches,
  systemActionKey,
  systemActionTimeoutMs,
} from "../src/data/system-actions.ts";
import {
  EXIT_WAIT_NOTICE_MS,
  exitChoices,
  isAllowedDuringExit,
  readExitConfirmation,
  readNewExitConfirmationEvent,
  runExitConfirmationRequest,
  runExitPreparationRequest,
} from "../src/data/exit-flow.ts";

const invocationId = "d43d6540-17a3-449e-8cb0-66169a447f9b";
const invoke = {
  type: "tool.invoke",
  invocationId,
  capability: "org.tool.run",
  input: {},
};

test("schema and provider presentation labels have explicit Chinese and English copy", () => {
  assert.equal(translate("zh", "inputSchemaLabel"), "输入结构");
  assert.equal(translate("en", "inputSchemaLabel"), "Input schema");
  assert.equal(translate("zh", "outputSchemaLabel"), "输出结构");
  assert.equal(translate("en", "outputSchemaLabel"), "Output schema");
  assert.equal(translate("zh", "adapterDemo"), "浏览器示例");
  assert.equal(translate("en", "adapterDemo"), "Browser demo");
  assert.equal(translate("zh", "interfaceValue"), "桌面界面");
  assert.equal(translate("en", "interfaceValue"), "Desktop interface");
});
const event = (type, sequence, fields = {}) => ({
  type,
  sessionId: "session-a",
  sequence,
  operationId: invocationId,
  invocationId,
  ...fields,
});
const snapshot = (overrides = {}) => ({
  status: "connected",
  sessionId: "session-a",
  sequence: 8,
  tools: [],
  connectedToolIds: [],
  calls: [],
  activeCalls: [],
  operations: [],
  plugins: [],
  settings: {
    status: "connected",
    reconciling: false,
    capabilities: ["tool.invoke"],
    installSources: [],
  },
  ...overrides,
});

test("schema validation feedback has localized required and numeric boundary messages", () => {
  assert.equal(
    schemaValidationMessage("zh", { code: "required", field: "name" }),
    "name为必填项。",
  );
  assert.equal(
    schemaValidationMessage("en", {
      code: "minimum",
      field: "count",
      limit: 1,
    }),
    "count must be at least 1.",
  );
  assert.equal(
    schemaValidationMessage("zh", {
      code: "invalid-number",
      field: "count",
      kind: "integer",
    }),
    "count必须是有效的整数。",
  );
});

test("catalog presentation preferences persist pin, visibility, and ordering without changing source records", () => {
  const values = new Map();
  const storage = {
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => values.set(key, value),
  };
  const tools = [
    { id: "tool-a", sourceRank: 1 },
    { id: "tool-b", sourceRank: 2 },
    { id: "tool-c", sourceRank: 3 },
  ];
  let preferences = readCatalogPreferences(storage);
  preferences = setCatalogPreference(preferences, "pinnedIds", "tool-c", true);
  preferences = setCatalogPreference(preferences, "hiddenIds", "tool-b", true);
  preferences = moveCatalogTool(
    preferences,
    ["tool-a", "tool-c"],
    "tool-c",
    -1,
  );
  assert.equal(saveCatalogPreferences(storage, preferences), true);
  const restored = readCatalogPreferences(storage);
  assert.deepEqual(restored.pinnedIds, ["tool-c"]);
  assert.deepEqual(restored.hiddenIds, ["tool-b"]);
  assert.deepEqual(
    orderCatalogTools(tools, restored).map((tool) => tool.id),
    ["tool-c", "tool-a", "tool-b"],
  );
  assert.deepEqual(
    filterCatalogView(tools, restored, "all").map((tool) => tool.id),
    ["tool-a", "tool-c"],
  );
  assert.deepEqual(
    filterCatalogView(tools, restored, "hidden").map((tool) => tool.id),
    ["tool-b"],
  );
  assert.deepEqual(
    tools.map((tool) => tool.sourceRank),
    [1, 2, 3],
  );
});

test("catalog preference storage failures remain visible to the caller", () => {
  const storage = {
    getItem: () => {
      throw new Error("blocked");
    },
    setItem: () => {
      throw new Error("blocked");
    },
  };
  assert.deepEqual(readCatalogPreferences(storage), {
    pinnedIds: [],
    hiddenIds: [],
    orderedIds: [],
  });
  assert.equal(
    saveCatalogPreferences(storage, {
      pinnedIds: [],
      hiddenIds: [],
      orderedIds: [],
    }),
    false,
  );
});

test("settings.update retains its strict whitelist and immediate native receipt without inventing an operation ID", async () => {
  const request = {
    type: "settings.update",
    settings: { logLevel: "off", idleTimeoutMs: 86_400_000 },
  };
  assert.deepEqual(operationArgs(request), { request });
  assert.throws(
    () => operationArgs({ type: "settings.update", settings: {} }),
    /whitelisted value/,
  );
  assert.throws(
    () =>
      operationArgs({
        type: "settings.update",
        settings: { idleTimeoutMs: 86_400_001 },
      }),
    /whitelisted value/,
  );
  assert.throws(
    () =>
      operationArgs({
        type: "settings.update",
        settings: { logLevel: "verbose" },
      }),
    /whitelisted value/,
  );
  assert.throws(
    () =>
      operationArgs({
        type: "settings.update",
        settings: { logLevel: "info", storagePath: "D:/outside" },
      }),
    /whitelisted value/,
  );

  const receipt = {
    kind: "settings-updated",
    settings: { logLevel: "off", idleTimeoutMs: 86_400_000 },
    restartRequired: true,
  };
  assert.equal(isHubExecuteReceipt(receipt), true);
  assert.equal(
    isHubExecuteReceipt({
      ...receipt,
      settings: { logLevel: "verbose", idleTimeoutMs: 100 },
    }),
    false,
  );
  assert.deepEqual(
    applyReceipt(emptyOperationStore(), receipt),
    emptyOperationStore(),
  );
  const requests = [];
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      requests.push(args);
      return receipt;
    },
    listen: async () => () => {},
  });
  assert.deepEqual(await provider.execute(request), receipt);
  assert.deepEqual(requests, [{ request }]);
  await assert.rejects(
    () => provider.execute({ type: "snapshot.refresh" }),
    (error) => error.code === "invalid_response",
  );
});

test("storage.usage is a strict immediate read with validated complete and partial observations", async () => {
  const keys = ["store", "tools", "data", "plugins", "logs", "desktop"];
  const items = keys.map((key) => ({
    key,
    state: key === "tools" ? "partial" : "missing",
    reason: key === "tools" ? "budget-exhausted" : null,
    logicalBytes: key === "tools" ? null : 0,
    observedBytes: key === "tools" ? 31 : 0,
    files: 0,
    directories: 0,
    rejected: 0,
  }));
  const partial = {
    kind: "storage-usage",
    state: "partial",
    usedBytes: null,
    observedBytes: 31,
    startedAtMs: 100,
    finishedAtMs: 110,
    elapsedMs: 10,
    stale: false,
    byteSemantics: "logical-per-path",
    atomicSnapshot: false,
    scope: keys,
    maximumEntries: 100000,
    maximumDepth: 32,
    cooperativeBudgetMs: 2000,
    visitedEntries: 2,
    items,
  };
  assert.deepEqual(operationArgs({ type: "storage.usage" }), {
    request: { type: "storage.usage" },
  });
  assert.throws(
    () => operationArgs({ type: "storage.usage", path: "D:/outside" }),
    /accepts no fields/,
  );
  assert.equal(isHubExecuteReceipt(partial), true);
  assert.equal(
    isHubExecuteReceipt({ ...partial, operationId: invocationId }),
    false,
  );
  assert.deepEqual(
    applyReceipt(emptyOperationStore(), partial),
    emptyOperationStore(),
  );
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      assert.deepEqual(args, { request: { type: "storage.usage" } });
      return partial;
    },
    listen: async () => () => {},
  });
  assert.deepEqual(await provider.execute({ type: "storage.usage" }), partial);
  const badFull = {
    ...partial,
    state: "complete",
    usedBytes: 0,
    items: items.map((item) => ({
      ...item,
      state: "missing",
      reason: null,
      logicalBytes: 0,
    })),
  };
  assert.equal(isHubExecuteReceipt(badFull), true);
  assert.equal(
    isHubExecuteReceipt({
      ...badFull,
      items: items.map((item) => ({ ...item, state: "partial" })),
    }),
    false,
  );
});

test("storage usage production coordinator is single-flight and ignores results from a newer snapshot", async () => {
  const gate = new StorageUsageCoordinator();
  const context = { provider: {}, sessionId: "s1", sequence: 4 };
  const pending = deferred();
  let current = true;
  let pendingStates = 0;
  const results = [];
  const options = {
    context,
    isCurrent: () => current,
    execute: () => pending.promise,
    onPending: (value) => (pendingStates += value ? 1 : -1),
    onReceipt: (value) => results.push(value),
    onError: (error) => {
      throw error;
    },
  };
  assert.equal(gate.run(options), true);
  assert.equal(gate.run(options), false);
  const receipt = {
    kind: "storage-usage",
    state: "partial",
    finishedAtMs: 110,
  };
  pending.resolve(receipt);
  await yieldTurn();
  assert.equal(results.length, 1);
  assert.equal(pendingStates, 0);
  assert.equal(gate.pending, false);

  const stalePending = deferred();
  assert.equal(
    gate.run({ ...options, execute: () => stalePending.promise }),
    true,
  );
  current = false;
  stalePending.resolve(receipt);
  await yieldTurn();
  assert.equal(results.length, 1);
  assert.equal(gate.pending, false);
});

test("a failed storage query releases the gate without an automatic retry", async () => {
  const gate = new StorageUsageCoordinator();
  const context = { provider: {}, sessionId: "s1", sequence: 1 };
  const failure = deferred();
  let calls = 0;
  let errors = 0;
  const options = {
    context,
    isCurrent: () => true,
    execute: () => {
      calls += 1;
      return failure.promise;
    },
    onPending() {},
    onReceipt() {},
    onError: () => (errors += 1),
  };
  assert.equal(gate.run(options), true);
  failure.reject(new Error("storage_error"));
  await yieldTurn();
  assert.equal(errors, 1);
  assert.equal(calls, 1);
  assert.equal(gate.pending, false);
  const retry = deferred();
  assert.equal(
    gate.run({
      ...options,
      execute: () => {
        calls += 1;
        return retry.promise;
      },
    }),
    true,
  );
  assert.equal(calls, 2, "only the explicit second call starts another query");
  retry.reject(new Error("unavailable"));
  await yieldTurn();
});

test("storage usage view preserves zero, partial and stale semantics with a freshness cutoff", () => {
  const context = { provider: {}, sessionId: "s1", sequence: 2 };
  const receipt = {
    context,
    receipt: {
      kind: "storage-usage",
      state: "complete",
      usedBytes: 0,
      observedBytes: 0,
      startedAtMs: 10,
      finishedAtMs: 20,
      elapsedMs: 10,
      stale: false,
      byteSemantics: "logical-per-path",
      atomicSnapshot: false,
      scope: ["store", "tools", "data", "plugins", "logs", "desktop"],
      maximumEntries: 100000,
      maximumDepth: 32,
      cooperativeBudgetMs: 2000,
      visitedEntries: 0,
      items: [],
    },
  };
  assert.equal(
    selectStorageUsageObservation(undefined, receipt, context, 25).usedBytes,
    0,
  );
  const expiredReceipt = selectStorageUsageObservation(
    undefined,
    receipt,
    context,
    5021,
  );
  assert.equal(expiredReceipt.stale, true);
  assert.equal(expiredReceipt.usedBytes, 0);
  const newerSequenceContext = { ...context, sequence: 3 };
  const oldObservation = selectStorageUsageObservation(
    {
      state: "not-measured",
      usedBytes: null,
      stale: true,
      scope: receipt.receipt.scope,
    },
    receipt,
    newerSequenceContext,
    25,
  );
  assert.equal(oldObservation.state, "complete");
  assert.equal(oldObservation.stale, true);
  const notMeasured = {
    state: "not-measured",
    usedBytes: null,
    stale: true,
    scope: receipt.receipt.scope,
  };
  assert.deepEqual(
    selectStorageUsageObservation(notMeasured, null, context, 25),
    notMeasured,
  );
  const staleSnapshot = { ...receipt.receipt, stale: true };
  assert.equal(
    selectStorageUsageObservation(staleSnapshot, null, context, 25).stale,
    true,
  );
  assert.equal(
    selectStorageUsageObservation(
      { ...receipt.receipt, stale: false },
      null,
      context,
      5021,
    ).stale,
    true,
  );
  assert.equal(
    selectStorageUsageObservation(
      { ...receipt.receipt, state: "partial", usedBytes: null, stale: true },
      { ...receipt, receipt: { ...receipt.receipt, finishedAtMs: 30 } },
      context,
      40,
    ).usedBytes,
    0,
  );
  let callback;
  let scheduledDelay;
  let cancelled;
  let expired = false;
  const cancelTimer = scheduleStorageUsageExpiry(
    { ...receipt.receipt, stale: false },
    20,
    () => {
      expired = true;
    },
    (fn, delay) => {
      callback = fn;
      scheduledDelay = delay;
      return "timer";
    },
    (handle) => {
      cancelled = handle;
    },
  );
  assert.equal(scheduledDelay, 5001);
  callback();
  assert.equal(expired, true);
  cancelTimer();
  assert.equal(cancelled, "timer");
  let noTimer = false;
  scheduleStorageUsageExpiry(
    { ...receipt.receipt, stale: true },
    20,
    () => {},
    () => {
      noTimer = true;
      return 1;
    },
  );
  assert.equal(noTimer, false);
});

test("storage summary follows the selected observation and keeps connected unknown distinct from waiting", () => {
  const context = { provider: {}, sessionId: "s1", sequence: 2 };
  const path = "D:/HUB/target/test-tmp/storage";
  const scope = ["store", "tools", "data", "plugins", "logs", "desktop"];
  const notMeasured = {
    state: "not-measured",
    usedBytes: null,
    stale: true,
    scope,
  };
  const connectedChinese = describeStorageUsage(
    path,
    notMeasured,
    (key) => translate("zh", key),
  );
  const connectedEnglish = describeStorageUsage(
    path,
    notMeasured,
    (key) => translate("en", key),
  );
  assert.match(connectedChinese, /尚未统计/);
  assert.match(connectedEnglish, /Not measured/);
  assert.doesNotMatch(connectedEnglish, /Not connected/);
  assert.match(translate("zh", "storageHelp"), /用户显式触发/);
  assert.match(translate("en", "storageHelp"), /user-triggered/);

  const receipt = {
    context,
    receipt: {
      kind: "storage-usage",
      state: "complete",
      usedBytes: 153 * 1024,
      observedBytes: 153 * 1024,
      startedAtMs: 10,
      finishedAtMs: 20,
      elapsedMs: 10,
      stale: false,
      byteSemantics: "logical-per-path",
      atomicSnapshot: false,
      scope,
      maximumEntries: 100000,
      maximumDepth: 32,
      cooperativeBudgetMs: 2000,
      visitedEntries: 2,
      items: [],
    },
  };
  const selected = selectStorageUsageObservation(undefined, receipt, context, 25);
  const measured = describeStorageUsage(
    path,
    selected,
    (key) => translate("en", key),
  );
  assert.match(measured, /153 KB/);
  assert.doesNotMatch(measured, /Not connected|Not measured/);
  assert.match(
    renderToStaticMarkup(createElement("p", null, measured)),
    /153 KB/,
  );

  const partial = describeStorageUsage(
    path,
    { ...receipt.receipt, state: "partial", usedBytes: null, stale: true },
    (key) => translate("en", key),
  );
  assert.match(partial, /measurement is partial/);
  assert.doesNotMatch(partial, /153 KB|0 B/);
  const stale = describeStorageUsage(
    path,
    { ...receipt.receipt, stale: true },
    (key) => translate("zh", key),
  );
  assert.match(stale, /153 KB/);
  assert.match(stale, /过期/);
});

test("snapshot storage observation and tool configuration map only native declared facts", () => {
  const wire = {
    status: "connected",
    sessionId: "storage-session",
    sequence: 9,
    connectedTools: [],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [],
    tools: [
      {
        id: "org.example.tool",
        name: "Tool",
        description: "Text",
        category: "Tools",
        version: "1.0",
        latestVersion: null,
        state: "installed",
        publisher: null,
        source: { kind: "local", location: null, revision: null },
        canUpgrade: false,
        installedVersions: [],
        capabilities: [],
        dependencies: [],
        configuration: {
          schemaAvailable: false,
          editable: false,
          reason: "tool-settings-schema-not-declared",
        },
      },
    ],
    settings: {
      status: "connected",
      capabilities: ["storage.usage"],
      installSources: [],
      storageUsage: {
        state: "not-measured",
        usedBytes: null,
        stale: true,
        scope: ["store", "tools", "data", "plugins", "logs", "desktop"],
      },
    },
  };
  const mapped = mapDesktopSnapshot(wire);
  assert.deepEqual(mapped.settings.storageUsage, wire.settings.storageUsage);
  assert.equal(
    mapped.tools[0].configuration.reason,
    "tool-settings-schema-not-declared",
  );
  assert.throws(
    () =>
      mapDesktopSnapshot({
        ...wire,
        settings: {
          ...wire.settings,
          storageUsage: { ...wire.settings.storageUsage, usedBytes: 0 },
        },
      }),
    /Invalid desktop snapshot/,
  );
});

test("storage usage production panel distinguishes zero from partial observations and unavailable capability", () => {
  const t = (key) => translate("en", key);
  const common = {
    pending: false,
    error: null,
    available: true,
    providerMode: "desktop",
    language: "en",
    t,
    onRefresh() {},
  };
  const complete = {
    state: "complete",
    usedBytes: 0,
    observedBytes: 0,
    startedAtMs: 10,
    finishedAtMs: 20,
    elapsedMs: 10,
    stale: false,
    byteSemantics: "logical-per-path",
    atomicSnapshot: false,
    scope: ["store", "tools", "data", "plugins", "logs", "desktop"],
    maximumEntries: 100000,
    maximumDepth: 32,
    cooperativeBudgetMs: 2000,
    visitedEntries: 0,
    items: ["store", "tools", "data", "plugins", "logs", "desktop"].map(
      (key) => ({
        key,
        state: "missing",
        reason: null,
        logicalBytes: 0,
        observedBytes: 0,
        files: 0,
        directories: 0,
        rejected: 0,
      }),
    ),
  };
  const zeroHtml = renderToStaticMarkup(
    createElement(StorageUsagePanel, { ...common, observation: complete }),
  );
  assert.match(zeroHtml, /0 B/);
  const partial = {
    ...complete,
    state: "partial",
    usedBytes: null,
    observedBytes: 50,
    items: complete.items.map((item, index) =>
      index === 0
        ? {
            ...item,
            state: "partial",
            reason: "budget-exhausted",
            logicalBytes: null,
            observedBytes: 50,
          }
        : item,
    ),
  };
  const partialHtml = renderToStaticMarkup(
    createElement(StorageUsagePanel, { ...common, observation: partial }),
  );
  assert.match(partialHtml, /not a total or strict lower bound/i);
  assert.doesNotMatch(partialHtml, /Complete logical usage:/);
  const unavailableHtml = renderToStaticMarkup(
    createElement(StorageUsagePanel, {
      ...common,
      available: false,
      observation: undefined,
    }),
  );
  assert.match(unavailableHtml, /does not provide directory usage/i);
  assert.match(unavailableHtml, /disabled/);
});

test("settings form builds only changed whitelist fields and enforces native bounds", () => {
  const current = { configuredLogLevel: "debug", idleTimeoutMs: 900000 };
  assert.deepEqual(
    settingsPatchFromDraft(current, {
      logLevel: "off",
      idleTimeoutMs: "900000",
    }),
    { ok: true, settings: { logLevel: "off" } },
  );
  assert.deepEqual(
    settingsPatchFromDraft(current, {
      logLevel: "debug",
      idleTimeoutMs: "86400000",
    }),
    { ok: true, settings: { idleTimeoutMs: 86_400_000 } },
  );
  assert.deepEqual(
    settingsPatchFromDraft(current, {
      logLevel: "debug",
      idleTimeoutMs: "900000",
    }),
    { ok: false, issue: "no-changes" },
  );
  for (const invalid of ["", "0", "1.5", "86400001"]) {
    assert.deepEqual(
      settingsPatchFromDraft(current, {
        logLevel: "debug",
        idleTimeoutMs: invalid,
      }),
      { ok: false, issue: "idle-timeout" },
    );
  }
  assert.deepEqual(
    settingsPatchFromDraft(current, {
      logLevel: "verbose",
      idleTimeoutMs: "900000",
    }),
    { ok: false, issue: "log-level" },
  );
});

test("settings update production request clears pending on receipt, rejection, and invalid receipt", async () => {
  const receipt = {
    kind: "settings-updated",
    settings: { logLevel: "debug", idleTimeoutMs: 900_000 },
    restartRequired: true,
  };
  const events = [];
  await runSettingsUpdateRequest({
    execute: async () => receipt,
    setPending: (pending) => events.push(["pending", pending]),
    onReceipt: (value) => events.push(["receipt", value.restartRequired]),
    onError: (error) => events.push(["error", error.code]),
    onSettled: () => events.push(["settled"]),
  });
  assert.deepEqual(events, [
    ["pending", true],
    ["receipt", true],
    ["settled"],
    ["pending", false],
  ]);

  const failureEvents = [];
  await runSettingsUpdateRequest({
    execute: async () => {
      throw new Error("storage_error");
    },
    setPending: (pending) => failureEvents.push(["pending", pending]),
    onReceipt: () => failureEvents.push(["receipt"]),
    onError: (error) => failureEvents.push(["error", error.message]),
    onSettled: () => failureEvents.push(["settled"]),
  });
  assert.deepEqual(failureEvents, [
    ["pending", true],
    ["error", "storage_error"],
    ["settled"],
    ["pending", false],
  ]);

  const invalidEvents = [];
  await runSettingsUpdateRequest({
    execute: async () => ({ kind: "refreshed" }),
    setPending: (pending) => invalidEvents.push(["pending", pending]),
    onReceipt: () => invalidEvents.push(["receipt"]),
    onError: (error) => invalidEvents.push(["error", error.code]),
    onSettled: () => invalidEvents.push(["settled"]),
  });
  assert.deepEqual(invalidEvents, [
    ["pending", true],
    ["error", "invalid_response"],
    ["settled"],
    ["pending", false],
  ]);
});

test("system actions validate repository and token input and carry authMode only", () => {
  assert.equal(isSystemActionAvailable("credential.save", []), false);
  assert.equal(
    isSystemActionAvailable("credential.save", ["credential.save"]),
    true,
  );
  assert.equal(isGitHubRepositoryUrl("https://github.com/owner/repo"), true);
  for (const invalid of [
    "http://github.com/owner/repo",
    "https://github.com/owner/repo/tree/main",
    "https://user:secret@github.com/owner/repo",
    "https://github.com/owner/repo?token=x",
  ])
    assert.equal(isGitHubRepositoryUrl(invalid), false, invalid);
  assert.equal(isVisibleGitHubToken("ghp_visible-token!"), true);
  for (const invalid of ["", "has space", "line\nbreak", "a\u007f"])
    assert.equal(isVisibleGitHubToken(invalid), false);
  const install = operationArgs({
    type: "tool.install",
    operationId: "e3d6a991-4a65-4e55-9587-9f2f53d8b169",
    source: {
      kind: "github",
      url: "https://github.com/owner/repo",
      authMode: "anonymous",
    },
  });
  assert.deepEqual(install.request.source, {
    kind: "github",
    url: "https://github.com/owner/repo",
    authMode: "anonymous",
  });
  assert.throws(
    () =>
      operationArgs({
        type: "credential.save",
        repository: "https://github.com/owner/repo",
        token: "ghp_valid-token",
        extra: "must reject",
      }),
    /visible ASCII token/,
  );
});

test("credential .git aliases share deferred pending and unknown scope until explicit query", async () => {
  const plain = {
    type: "credential.save",
    repository: "https://github.com/owner/repo",
    token: "synthetic-sentinel",
  };
  const gitAlias = {
    ...plain,
    repository: "https://github.com/owner/repo.git",
  };
  const plainKey = systemActionKey(plain);
  const aliasKey = systemActionKey(gitAlias);
  assert.equal(aliasKey, plainKey);
  assert.equal(plainKey, "credential:https://api.github.com/repos/owner/repo");
  assert.notEqual(
    systemActionKey({
      ...plain,
      repository: "https://github.com/owner/Repo.git",
    }),
    plainKey,
    "native scope preserves owner/repository case",
  );

  const state = { pending: true, outcomeUnknown: false, value: null };
  const pendingKeys = new Set([plainKey]);
  let resolveSave;
  let writes = 0;
  const savePending = runSystemActionRequest({
    operation: plain,
    execute: () => {
      writes += 1;
      return new Promise((resolve) => {
        resolveSave = resolve;
      });
    },
    onReceipt: (receipt) => {
      state.value = receipt.present;
      state.outcomeUnknown = false;
    },
    onError: () => assert.fail("unexpected credential save error"),
    onOutcomeUnknown: () => {
      state.value = null;
      state.outcomeUnknown = true;
    },
    onSettled: () => {
      state.pending = false;
      pendingKeys.delete(plainKey);
    },
    schedule: (callback) => {
      void callback;
      return 1;
    },
    cancel: () => {},
  });
  assert.equal(
    systemActionBlockReason(gitAlias, state, pendingKeys),
    "pending",
  );
  assert.equal(writes, 1);
  resolveSave({ kind: "credential-status", present: true });
  await savePending;

  state.outcomeUnknown = true;
  state.value = null;
  assert.equal(
    systemActionBlockReason(gitAlias, state, pendingKeys),
    "outcome-unknown",
  );
  const query = {
    type: "credential.status",
    repository: gitAlias.repository,
  };
  assert.equal(isSystemActionWrite(query), false);
  assert.equal(systemActionBlockReason(query, state, pendingKeys), null);
  await runSystemActionRequest({
    operation: query,
    execute: async () => ({ kind: "credential-status", present: false }),
    onReceipt: (receipt) => {
      state.value = receipt.present;
      state.outcomeUnknown = false;
    },
    onError: (error) => assert.fail(error.code),
    onOutcomeUnknown: (error) => assert.fail(error.code),
    onSettled: () => {},
  });
  assert.equal(systemActionBlockReason(plain, state, pendingKeys), null);
  assert.equal(state.value, false);
});

test("system action requests validate immediate receipts and settle once", async () => {
  const credentialSave = {
    type: "credential.save",
    repository: "https://github.com/owner/repo",
    token: "ghp_visible-token",
  };
  const receipt = { kind: "credential-status", present: true };
  assert.equal(systemActionReceiptMatches(credentialSave, receipt), true);
  assert.equal(
    systemActionReceiptMatches(credentialSave, { ...receipt, present: false }),
    false,
  );
  assert.equal(
    systemActionReceiptMatches(
      { type: "autostart.set", enabled: true },
      {
        kind: "autostart-status",
        enabled: false,
        available: true,
      },
    ),
    false,
  );
  assert.equal(
    systemActionReceiptMatches(
      { type: "autostart.get" },
      {
        kind: "autostart-status",
        enabled: true,
        available: false,
      },
    ),
    false,
  );
  assert.equal(
    systemActionReceiptMatches(
      {
        type: "credential.status",
        repository: "https://github.com/owner/repo",
      },
      receipt,
    ),
    true,
  );
  assert.equal(
    systemActionTimeoutMs({ type: "autostart.get" }),
    AUTOSTART_ACTION_TIMEOUT_MS,
  );
  assert.equal(
    systemActionTimeoutMs({
      type: "credential.status",
      repository: "https://github.com/owner/repo",
    }),
    CREDENTIAL_ACTION_TIMEOUT_MS,
  );

  const events = [];
  await runSystemActionRequest({
    operation: credentialSave,
    execute: async () => receipt,
    onReceipt: (value) => events.push(["receipt", value.present]),
    onError: (error) => events.push(["error", error.code]),
    onOutcomeUnknown: (error) => events.push(["unknown", error.code]),
    onSettled: () => events.push(["settled"]),
  });
  assert.deepEqual(events, [["receipt", true], ["settled"]]);

  const invalidReceipt = [];
  await runSystemActionRequest({
    operation: { type: "autostart.set", enabled: true },
    execute: async () => ({
      kind: "autostart-status",
      enabled: false,
      available: true,
    }),
    onReceipt: () => invalidReceipt.push("receipt"),
    onError: (error) => invalidReceipt.push("error:" + error.code),
    onOutcomeUnknown: (error) => invalidReceipt.push("unknown:" + error.code),
    onSettled: () => invalidReceipt.push("settled"),
  });
  assert.deepEqual(invalidReceipt, ["unknown:invalid_response", "settled"]);

  const failures = [];
  await runSystemActionRequest({
    operation: {
      type: "credential.remove",
      repository: "https://github.com/owner/repo",
    },
    execute: async () => {
      throw new HubDataError("permission", "safe denial", "permission");
    },
    onReceipt: () => failures.push("receipt"),
    onError: (error) => failures.push("error:" + error.code),
    onOutcomeUnknown: (error) => failures.push("unknown:" + error.code),
    onSettled: () => failures.push("settled"),
  });
  assert.deepEqual(failures, ["error:permission", "settled"]);

  const uncertainStorage = [];
  await runSystemActionRequest({
    operation: {
      type: "credential.remove",
      repository: "https://github.com/owner/repo",
    },
    execute: async () => {
      throw new HubDataError("storage", "safe storage error", "storage_error");
    },
    onReceipt: () => uncertainStorage.push("receipt"),
    onError: (error) => uncertainStorage.push("error:" + error.code),
    onOutcomeUnknown: (error) => uncertainStorage.push("unknown:" + error.code),
    onSettled: () => uncertainStorage.push("settled"),
  });
  assert.deepEqual(uncertainStorage, ["unknown:storage_error", "settled"]);
});

test("credential save reaches the adapter only in its explicit request and receipt stays secret-free", async () => {
  const token = "ghp_test-only-never-print";
  const requests = [];
  const receipt = { kind: "credential-status", present: true };
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      requests.push(args);
      return receipt;
    },
    listen: async () => () => {},
  });
  const result = await provider.execute({
    type: "credential.save",
    repository: "https://github.com/owner/repo",
    token,
  });
  assert.equal(requests.length, 1);
  assert.equal(requests[0].request.token, token);
  assert.equal(JSON.stringify(result).includes(token), false);
  assert.deepEqual(
    applyReceipt(emptyOperationStore(), result),
    emptyOperationStore(),
  );
});

test("credential save clears the controlled secret field before dispatch and rejects unavailable writes", () => {
  const events = [];
  const submitted = dispatchCredentialSave({
    repository: " https://github.com/owner/repo ",
    token: "ghp_component-state-only",
    available: true,
    allowWrite: true,
    clearToken: () => events.push("input-cleared"),
    submit: (operation) =>
      events.push(["submit", operation.repository, operation.token]),
  });
  assert.equal(submitted, true);
  assert.deepEqual(events, [
    "input-cleared",
    ["submit", "https://github.com/owner/repo", "ghp_component-state-only"],
  ]);
  assert.equal(
    dispatchCredentialSave({
      repository: "https://github.com/owner/repo",
      token: "ghp_component-state-only",
      available: false,
      allowWrite: true,
      clearToken: () => assert.fail("unavailable write must not dispatch"),
      submit: () => assert.fail("unavailable write must not dispatch"),
    }),
    false,
  );
});

test("system action timeout reports unknown without cancelling the native request", async () => {
  let fireTimeout;
  let rejectNative;
  let nativeSettled = false;
  const events = [];
  const request = runSystemActionRequest({
    operation: { type: "autostart.set", enabled: true },
    execute: () =>
      new Promise((_resolve, reject) => {
        rejectNative = reject;
      }).then((value) => {
        nativeSettled = true;
        return value;
      }),
    onReceipt: () => events.push("receipt"),
    onError: (error) => events.push("error:" + error.code),
    onOutcomeUnknown: (error) => events.push("unknown:" + error.code),
    onSettled: () => events.push("settled"),
    schedule: (callback) => {
      fireTimeout = callback;
      return 1;
    },
    cancel: () => {},
  });
  fireTimeout();
  await request;
  assert.equal(nativeSettled, false);
  assert.deepEqual(events, ["unknown:timeout", "settled"]);
  rejectNative(new Error("later native failure"));
});

test("terminal event arriving before accepted receipt cannot regress to accepted", () => {
  let store = beginOperation(emptyOperationStore(), invoke);
  store = applyHubEvent(
    store,
    event("operation.completed", 1, { output: { ok: true } }),
  ).store;
  store = applyReceipt(
    store,
    {
      kind: "accepted",
      operationId: invocationId,
      invocationId,
      status: "accepted",
      cancellable: true,
    },
    invoke,
  );
  assert.equal(store.byId[invocationId].status, "completed");
  assert.deepEqual(store.byId[invocationId].output, { ok: true });
});

test("cancel request remains pending and a late success remains completed", () => {
  let store = beginOperation(emptyOperationStore(), invoke);
  store = applyReceipt(
    store,
    {
      kind: "accepted",
      operationId: invocationId,
      invocationId,
      status: "accepted",
      cancellable: true,
    },
    invoke,
  );
  store = applyHubEvent(
    store,
    event("operation.phase", 1, {
      status: "running",
      phase: "running",
      cancellable: true,
    }),
  ).store;
  store = applyReceipt(store, {
    kind: "cancel-requested",
    operationId: invocationId,
    invocationId,
    status: "cancel-requested",
    cancellable: false,
  });
  assert.equal(store.byId[invocationId].status, "cancel-requested");
  store = applyHubEvent(
    store,
    event("operation.completed", 2, { output: ["finished"] }),
  ).store;
  assert.equal(store.byId[invocationId].status, "completed");
  assert.deepEqual(store.byId[invocationId].output, ["finished"]);
});

test("events are deduplicated and stale sequence numbers are ignored", () => {
  let store = beginOperation(emptyOperationStore(), invoke);
  store = applyHubEvent(
    store,
    event("operation.log", 4, { level: "info", message: "new" }),
  ).store;
  const stale = applyHubEvent(
    store,
    event("operation.log", 3, { level: "info", message: "old" }),
  );
  assert.equal(stale.duplicate, true);
  assert.deepEqual(
    stale.store.byId[invocationId].logs.map((line) => line.message),
    ["new"],
  );
});

test("operation log retention marks per-entry and aggregate truncation", () => {
  let store = beginOperation(emptyOperationStore(), invoke);
  for (let sequence = 1; sequence <= 24; sequence += 1) {
    store = applyHubEvent(
      store,
      event("operation.log", sequence, {
        level: "info",
        message: `${sequence}:` + "x".repeat(16 * 1024),
      }),
    ).store;
  }
  const activity = store.byId[invocationId];
  assert.equal(activity.truncated, true);
  assert.ok(activity.dropped > 0);
  assert.ok(activity.logs.length < 24);
  assert.ok(
    new TextEncoder().encode(activity.logs.at(-1).message).byteLength <=
      16 * 1024,
  );
});

test("call.logs can render retained logs even when local operation history is empty", () => {
  const logs = { type: "call.logs", invocationId };
  const receipt = {
    kind: "logs",
    operationId: invocationId,
    invocationId,
    entries: [{ level: "warn", message: "retained" }],
    truncated: true,
    dropped: 4,
  };
  const store = applyReceipt(emptyOperationStore(), receipt, logs);
  assert.deepEqual(store.byId[invocationId].logs, receipt.entries);
  assert.equal(store.byId[invocationId].truncated, true);
  assert.equal(store.byId[invocationId].dropped, 4);
});

test("snapshot restores a missed active operation and a new session marks old IDs unknown", () => {
  let store = beginOperation(emptyOperationStore(), invoke);
  store = applyHubEvent(
    store,
    event("operation.phase", 1, {
      status: "running",
      phase: "running",
      cancellable: true,
    }),
  ).store;
  store = reconcileSnapshot(
    store,
    snapshot({
      operations: [
        {
          id: invocationId,
          operationId: invocationId,
          invocationId,
          toolId: "org.tool",
          type: "tool.invoke",
          status: "running",
          phase: "running",
          cancellable: true,
          cancelReason: null,
          startedAt: "2026-11-13T00:00:00Z",
          finishedAt: null,
        },
      ],
      activeCalls: [
        {
          id: invocationId,
          operationId: invocationId,
          invocationId,
          tool: "org.tool",
          caller: "hub",
          capability: "run",
          status: "running",
          durationMs: 500,
          startedAt: "2026-11-13T00:00:00Z",
          cancellable: true,
        },
      ],
    }),
  );
  assert.equal(store.byId[invocationId].status, "running");
  store = reconcileSnapshot(
    store,
    snapshot({ sessionId: "session-b", sequence: 0 }),
  );
  assert.equal(store.byId[invocationId].status, "unknown");
});

test("bootstrap replays queued completion and snapshot.changed after stale snapshot resolves", async () => {
  const initial = snapshot({
    sequence: 10,
    tools: [{ id: "org.installed", version: "1.0.0" }],
  });
  const queued = [];
  let resolveInitial;
  const initialSnapshotPending = new Promise((resolve) => {
    resolveInitial = resolve;
  });
  const startup = (async () => {
    const receivedInitial = await initialSnapshotPending;
    const initialStore = reconcileSnapshot(
      emptyOperationStore(),
      receivedInitial,
    );
    return replayBootstrapEvents(initialStore, queued);
  })();
  queued.push(
    event("operation.completed", 11, { output: { installed: true } }),
    event("snapshot.changed", 12),
  );
  resolveInitial(initial);
  const replayed = await startup;

  assert.equal(replayed.shouldRefreshSnapshot, true);
  assert.equal(replayed.store.sequence, 12);
  const latest = snapshot({ sequence: 12, tools: [] });
  assert.equal(shouldCommitSnapshot(initial, latest, 1, 2), true);
  const renderedSnapshot = shouldCommitSnapshot(initial, latest, 1, 2)
    ? latest
    : initial;
  assert.deepEqual(renderedSnapshot.tools, []);
});

test("queued events already included in initial snapshot are deduplicated without refresh loops", () => {
  const initial = snapshot({ sequence: 20 });
  const store = reconcileSnapshot(emptyOperationStore(), initial);
  const change = event("snapshot.changed", 20);
  const replayed = replayBootstrapEvents(store, [change, change]);

  assert.equal(replayed.shouldRefreshSnapshot, false);
  assert.equal(replayed.store.sequence, 20);
  assert.equal(
    eventRequiresSnapshotRefresh(change, {
      store: replayed.store,
      duplicate: true,
      gap: false,
      newSession: false,
    }),
    false,
  );
});

test("snapshot commits reject stale sequence and out-of-order session responses", () => {
  const current = snapshot({ sequence: 5 });
  assert.equal(
    shouldCommitSnapshot(current, snapshot({ sequence: 4 }), 9, 8),
    false,
  );
  assert.equal(
    shouldCommitSnapshot(current, snapshot({ sequence: 4 }), 9, 10),
    false,
  );
  assert.equal(
    shouldCommitSnapshot(current, snapshot({ sequence: 6 }), 9, 10),
    true,
  );
  const nextSession = snapshot({ sessionId: "session-b", sequence: 0 });
  assert.equal(shouldCommitSnapshot(current, nextSession, 9, 11), true);
  assert.equal(
    shouldCommitSnapshot(nextSession, snapshot({ sequence: 99 }), 11, 10),
    false,
  );
});

test("desktop mapping preserves publisher text, unknown publishers, and null latest versions", () => {
  const wire = {
    status: "connected",
    sessionId: "session-a",
    sequence: 0,
    connectedTools: ["org.tool"],
    tools: [
      {
        id: "org.tool",
        name: "Tool Name",
        description: "Description",
        category: "Tools",
        version: "1.0.0",
        latestVersion: null,
        state: "installed",
        publisher: "Original Publisher GmbH",
        source: { kind: "local", location: "D:/tool", revision: null },
        canUpgrade: false,
        installedVersions: [],
        preference: { pinned: true, order: 7, visible: false },
        capabilities: [],
        dependencies: [],
      },
    ],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [],
    settings: {
      status: "connected",
      logLevel: "info",
      configuredLogLevel: "debug",
      idleTimeoutMs: 900000,
      reconciling: true,
      capabilities: [
        "tool.invoke",
        "directory.get",
        "directory.set-preferences",
      ],
      installSources: ["local", "github"],
    },
  };
  const mapped = mapDesktopSnapshot(wire);
  assert.equal(mapped.tools[0].publisher, "Original Publisher GmbH");
  assert.equal(mapped.tools[0].latestVersion, null);
  assert.equal(mapped.settings.reconciling, true);
  assert.equal(mapped.settings.logLevel, "info");
  assert.equal(mapped.settings.configuredLogLevel, "debug");
  assert.equal(mapped.settings.idleTimeoutMs, 900000);
  assert.deepEqual(mapped.tools[0].preference, {
    pinned: true,
    order: 7,
    visible: false,
  });
  const missingDirectoryPreference = {
    ...wire,
    tools: wire.tools.map((tool) => {
      const copy = { ...tool };
      delete copy.preference;
      return copy;
    }),
  };
  assert.throws(
    () => mapDesktopSnapshot(missingDirectoryPreference),
    /Directory capabilities require a preference/,
  );
  wire.tools[0].publisher = null;
  assert.equal(mapDesktopSnapshot(wire).tools[0].publisher, null);
  assert.deepEqual(operationArgs(invoke), { request: invoke });
});

test("tool update snapshot preserves unknown versus current false and expires locally", () => {
  const wireTool = {
    id: "org.tool",
    name: "Tool",
    description: "Description",
    category: "Tools",
    version: "1.0.0",
    latestVersion: null,
    updateAvailable: null,
    updateCheck: {
      status: "unknown",
      checkedAt: 100,
      expiresAt: 200,
      error: null,
    },
    state: "installed",
    publisher: null,
    source: {
      kind: "github",
      location: "https://github.com/org/tool",
      revision: "stable",
    },
    canUpgrade: true,
    installedVersions: [],
    capabilities: [],
    dependencies: [],
  };
  const wire = {
    status: "connected",
    sessionId: "session-a",
    sequence: 1,
    connectedTools: [],
    tools: [wireTool],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [],
    settings: {
      status: "connected",
      capabilities: ["tool.check-update"],
      installSources: ["github"],
    },
  };
  const mappedUnknown = mapDesktopSnapshot(wire).tools[0];
  assert.equal(mappedUnknown.latestVersion, null);
  assert.equal(mappedUnknown.updateAvailable, null);
  assert.equal(
    toolUpdatePresentation(mappedUnknown, true, 150).availability,
    "unknown",
  );
  assert.equal(
    toolUpdatePresentation(mappedUnknown, false, 150).status,
    "unavailable",
  );
  assert.equal(
    toolUpdatePresentation(mappedUnknown, true, 200).status,
    "stale",
  );
  const mappedCurrent = mapDesktopSnapshot({
    ...wire,
    tools: [
      {
        ...wireTool,
        latestVersion: "0.9.0",
        updateAvailable: false,
        updateCheck: { ...wireTool.updateCheck, status: "current" },
      },
    ],
  }).tools[0];
  assert.equal(mappedCurrent.updateAvailable, false);
  assert.equal(
    toolUpdatePresentation(mappedCurrent, true, 150).availability,
    "current",
  );
  assert.throws(
    () =>
      mapDesktopSnapshot({
        ...wire,
        tools: [
          {
            ...wireTool,
            updateAvailable: false,
            updateCheck: { ...wireTool.updateCheck, status: "unknown" },
          },
        ],
      }),
    /Invalid update-check state/,
  );
});

test("desktop snapshot preserves only disabled panel descriptors and distinguishes absent data", () => {
  const panel = {
    owner: { kind: "tool", id: "org.tool" },
    ownerVersion: "1.2.0",
    contributionId: "settings-panel",
    kind: "panel",
    title: "<img src=x onerror=alert(1)>",
    mountable: false,
    disabledReason: "isolation-pending",
  };
  assert.equal(isUiContributionDescriptor(panel), true);
  assert.equal(
    isUiContributionDescriptor({ ...panel, url: "hub-ui://secret" }),
    false,
  );
  const old = mapDesktopSnapshot({
    status: "connected",
    sessionId: "s",
    sequence: 0,
    connectedTools: [],
    tools: [],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [],
    settings: { status: "connected", capabilities: [], installSources: [] },
  });
  assert.equal(old.uiContributions, undefined);
  assert.equal(old.settings.customUi, undefined);
  const withPanel = mapDesktopSnapshot({
    status: "connected",
    sessionId: "s2",
    sequence: 1,
    connectedTools: [],
    tools: [],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [],
    uiContributions: [panel],
    settings: {
      status: "connected",
      capabilities: [],
      installSources: [],
      customUi: { enabled: false, contributionsError: null },
    },
  });
  assert.deepEqual(withPanel.uiContributions, [
    { ...panel, placement: "panel", eligibleToolIds: [] },
  ]);
  assert.deepEqual(withPanel.settings.customUi, {
    enabled: false,
    contributionsError: null,
    contributionSource: "legacy-panels",
  });
  assert.throws(
    () =>
      mapDesktopSnapshot({
        status: "connected",
        sessionId: "s3",
        sequence: 2,
        connectedTools: [],
        tools: [],
        calls: [],
        activeCalls: [],
        operations: [],
        plugins: [],
        uiContributions: [{ ...panel, entryUrl: "hub-ui://secret" }],
        settings: {
          status: "connected",
          capabilities: [],
          installSources: [],
          customUi: { enabled: false, contributionsError: "unavailable" },
        },
      }),
    /Invalid desktop snapshot/,
  );
});

test("native-produced offline and connected snapshots parse through the production provider with stage 16 and 17 fields preserved", async () => {
  const read = (name) =>
    JSON.parse(
      readFileSync(
        new URL("./fixtures/plan08-native-snapshots/" + name, import.meta.url),
        "utf8",
      ),
    );
  const parseThroughProvider = async (wire) =>
    new TauriHubProvider({
      invoke: async (command) => {
        assert.equal(command, "hub_ui_snapshot");
        return wire;
      },
      listen: async () => () => {},
    }).getSnapshot();
  const offline = await parseThroughProvider(read("snapshot-offline.json"));
  assert.equal(offline.status, "offline");
  assert.deepEqual(offline.settings.customUi, {
    enabled: false,
    isolation: "pending-webview-verification",
    nativeImplemented: true,
  });
  assert.deepEqual(offline.uiContributions, []);
  assert.equal(offline.settings.catalog.state, "error");
  assert.equal(offline.settings.storageUsage.state, "not-measured");

  const initial = await parseThroughProvider(
    read("snapshot-connected-initial.json"),
  );
  assert.equal(initial.status, "connected");
  assert.equal(initial.settings.customUi.nativeImplemented, true);
  assert.equal(
    initial.settings.customUi.isolation,
    "pending-webview-verification",
  );
  assert.equal(initial.settings.customUi.enabled, false);
  assert.equal(initial.settings.customUi.contributionSource, "all-kinds");
  assert.equal(initial.settings.customUi.contributionsError, null);
  assert.equal(initial.settings.capabilities.includes("ui.mount"), false);
  assert.equal(initial.settings.customUi.enabled, false);
  assert.deepEqual(
    new Set(initial.uiContributions.map((entry) => entry.placement)),
    new Set(["panel", "main-menu", "tool-context"]),
  );
  for (const entry of initial.uiContributions) {
    assert.equal(entry.mountable, false);
    assert.equal(entry.disabledReason, "isolation-pending");
    assert.ok(Array.isArray(entry.eligibleToolIds));
    assert.equal(entry.eligibleToolIds.includes("*"), false);
  }
  assert.equal(initial.tools.length, 1);
  assert.ok(
    initial.plugins.some((plugin) => plugin.runtimeState === "running"),
  );
  assert.equal(initial.settings.language, "en");

  const observed = await parseThroughProvider(
    read("snapshot-connected-observed.json"),
  );
  assert.equal(observed.settings.catalog.state, "loaded");
  assert.equal(observed.settings.storageUsage.state, "complete");
  assert.equal(observed.tools[0].updateCheck.status, "current");
  const sampled = observed.tools.find(
    (tool) => tool.resources?.memoryState === "available",
  );
  assert.ok(sampled);
  assert.equal(sampled.resources.cpuPercent, 0);
  assert.equal(sampled.resources.memoryBytes, 7467008);
  assert.equal(sampled.resources.peakWorkingSetBytes, 7467008);
  assert.equal(sampled.resources.memoryScope, "owned-process");
  assert.equal(sampled.resources.osStartedAtMs, null);
  assert.deepEqual(sampled.configuration, {
    schemaAvailable: false,
    editable: false,
    reason: "tool-settings-schema-not-declared",
  });

  const badDescriptor = read("snapshot-connected-initial.json");
  badDescriptor.uiContributions[0].secret = "fixture-secret";
  assert.throws(
    () => mapDesktopSnapshot(badDescriptor),
    /Invalid desktop snapshot/,
  );
  const badCustomUi = read("snapshot-connected-initial.json");
  badCustomUi.settings.customUi.token = "fixture-secret";
  assert.throws(
    () => mapDesktopSnapshot(badCustomUi),
    /Invalid desktop snapshot/,
  );
  for (const placement of [null, "panel", "tool-context"]) {
    const unknownKind = read("snapshot-connected-initial.json");
    unknownKind.uiContributions[0].kind = "unknown-kind";
    unknownKind.uiContributions[0].placement = placement;
    await assert.rejects(
      parseThroughProvider(unknownKind),
      /Invalid desktop snapshot/,
      `unknown kind with placement ${String(placement)} must be rejected`,
    );
  }
  const mismatchedPlacement = read("snapshot-connected-initial.json");
  mismatchedPlacement.uiContributions[0].kind = "tool_action";
  mismatchedPlacement.uiContributions[0].placement = "panel";
  await assert.rejects(
    parseThroughProvider(mismatchedPlacement),
    /Invalid desktop snapshot/,
    "known kinds must use their exact placement",
  );
  const unavailableSource = read("snapshot-connected-initial.json");
  unavailableSource.uiContributions = [];
  unavailableSource.settings.customUi.contributionSource = "unavailable";
  unavailableSource.settings.customUi.contributionsError = "unavailable";
  const unavailable = mapDesktopSnapshot(unavailableSource);
  assert.equal(unavailable.settings.customUi.contributionSource, "unavailable");
  assert.equal(unavailable.uiContributions.length, 0);
});

test("public operation factory assigns IDs by discriminant to every write request", () => {
  const generated = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
  const cases = [
    { type: "tool.install", source: { kind: "local", path: "D:/source" } },
    { type: "tool.upgrade", toolId: "org.tool" },
    { type: "tool.rollback", toolId: "org.tool" },
    { type: "tool.uninstall", toolId: "org.tool" },
    {
      type: "plugin.set-enabled",
      pluginId: "org.plugin",
      enabled: false,
    },
    { type: "storage.gc" },
  ];

  for (const operation of cases) {
    const request = prepareHubOperation(operation, () => generated);
    assert.equal(request.operationId, generated, operation.type);
    assert.deepEqual(operationArgs(request), { request });
  }
  const preparedInstall = prepareHubOperation(cases[0], () => generated);
  const pending = beginOperation(emptyOperationStore(), preparedInstall);
  assert.equal(pending.byId[generated].operationId, generated);
  assert.equal(pending.byId[generated].type, "tool.install");
});

test("tool update check serializes one strict request and reserves only its target through terminal", async () => {
  const generated = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
  const uiOperation = { type: "tool.check-update", toolId: "org.tool" };
  const firstRequest = prepareHubOperation(uiOperation, () => generated);
  assert.equal(firstRequest.operationId, generated);
  assert.deepEqual(operationArgs(firstRequest), {
    request: {
      type: "tool.check-update",
      operationId: generated,
      toolId: "org.tool",
    },
  });
  assert.throws(
    () => operationArgs({ ...firstRequest, force: true }),
    /tool.check-update requires only/,
  );

  const first = registerOperationSubmission(
    emptyOperationStore(),
    firstRequest,
  );
  assert.equal(first.accepted, true);
  const nativeReceipt = deferred();
  const sent = [];
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      sent.push(args.request);
      return nativeReceipt.promise;
    },
    listen: async () => () => undefined,
  });
  let store = first.store;
  const finished = deferred();
  const running = runOperationRequest({
    execute: () => provider.execute(firstRequest),
    refresh: async () => undefined,
    onReceipt: (receipt) => {
      assert.equal(receipt.kind, "accepted");
      assert.equal(receipt.cancellable, false);
      store = applyReceipt(store, receipt, firstRequest);
      finished.resolve();
    },
    onExecuteFailure: (error) => assert.fail(String(error)),
    onRefreshFailure: (error) => assert.fail(String(error)),
  });
  const duplicate = registerOperationSubmission(
    store,
    prepareHubOperation(
      uiOperation,
      () => "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
    ),
  );
  assert.equal(duplicate.accepted, false);
  assert.equal(duplicate.pending.operationId, generated);
  const otherTarget = registerOperationSubmission(
    store,
    prepareHubOperation(
      { type: "tool.check-update", toolId: "org.other" },
      () => "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
    ),
  );
  assert.equal(otherTarget.accepted, true);
  assert.equal(sent.length, 1);
  assert.deepEqual(sent[0], {
    type: "tool.check-update",
    operationId: generated,
    toolId: "org.tool",
  });

  nativeReceipt.resolve({
    kind: "accepted",
    operationId: generated,
    invocationId: null,
    status: "accepted",
    cancellable: false,
    cancelReason: "transaction-not-cancellable",
  });
  await finished.promise;
  await running;
  assert.equal(store.byId[generated].status, "accepted");
  assert.equal(
    registerOperationSubmission(
      store,
      prepareHubOperation(
        uiOperation,
        () => "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
      ),
    ).accepted,
    false,
  );
  store = applyHubEvent(
    store,
    event("operation.completed", 1, {
      operationId: generated,
      output: { kind: "update-checked", updateAvailable: null },
    }),
  ).store;
  assert.equal(
    registerOperationSubmission(
      store,
      prepareHubOperation(
        uiOperation,
        () => "ffffffff-ffff-4fff-8fff-ffffffffffff",
      ),
    ).accepted,
    true,
  );
});

test("update check terminal output and sequenced status events preserve unknown and failure ordering", async () => {
  const id = "11111111-1111-4111-8111-111111111111";
  const successfulOutput = {
    kind: "update-checked",
    toolId: "org.tool",
    installedVersion: "1.0.0",
    latestVersion: null,
    updateAvailable: null,
    updateCheck: {
      status: "unknown",
      checkedAt: 1_000,
      expiresAt: 61_000,
      error: null,
    },
    cached: false,
    availableCount: 0,
  };
  let sentRequest;
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      sentRequest = args.request;
      return {
        kind: "terminal",
        operationId: id,
        status: "completed",
        output: successfulOutput,
      };
    },
    listen: async () => () => undefined,
  });
  const receipt = await provider.execute({
    type: "tool.check-update",
    operationId: id,
    toolId: "org.tool",
  });
  assert.deepEqual(sentRequest, {
    type: "tool.check-update",
    operationId: id,
    toolId: "org.tool",
  });
  assert.equal(receipt.kind, "terminal");
  assert.equal(
    isHubExecuteReceipt({
      kind: "terminal",
      operationId: id,
      status: "completed",
      output: { ...successfulOutput, updateAvailable: false },
    }),
    true,
    "the generic receipt union leaves operation-specific output validation to the provider",
  );
  const invalidStateProvider = new TauriHubProvider({
    invoke: async () => ({
      kind: "terminal",
      operationId: id,
      status: "completed",
      output: { ...successfulOutput, updateAvailable: false },
    }),
    listen: async () => () => undefined,
  });
  await assert.rejects(
    invalidStateProvider.execute({
      type: "tool.check-update",
      operationId: id,
      toolId: "org.tool",
    }),
    (error) =>
      error instanceof HubDataError && error.code === "invalid_response",
  );
  const invalidProvider = new TauriHubProvider({
    invoke: async () => ({
      kind: "terminal",
      operationId: id,
      status: "completed",
      output: { ...successfulOutput, toolId: "org.other" },
    }),
    listen: async () => () => undefined,
  });
  await assert.rejects(
    invalidProvider.execute({
      type: "tool.check-update",
      operationId: id,
      toolId: "org.tool",
    }),
    (error) =>
      error instanceof HubDataError && error.code === "invalid_response",
  );

  let store = registerOperationSubmission(
    emptyOperationStore(),
    prepareHubOperation(
      { type: "tool.check-update", toolId: "org.tool" },
      () => id,
    ),
  ).store;
  const statusEvent = event("tool.update-checked", 1, {
    operationId: id,
    toolId: successfulOutput.toolId,
    installedVersion: successfulOutput.installedVersion,
    latestVersion: successfulOutput.latestVersion,
    updateAvailable: successfulOutput.updateAvailable,
    updateCheck: successfulOutput.updateCheck,
    cached: successfulOutput.cached,
    availableCount: successfulOutput.availableCount,
  });
  assert.equal(isHubUiEvent(statusEvent), true);
  const withStatus = applyHubEvent(store, statusEvent);
  store = withStatus.store;
  assert.equal(eventRequiresSnapshotRefresh(statusEvent, withStatus), true);
  assert.equal(store.byId[id].output.kind, "update-checked");
  const failed = applyHubEvent(
    store,
    event("operation.failed", 2, {
      operationId: id,
      error: { code: "timeout", message: "timed out" },
    }),
  );
  assert.equal(failed.store.byId[id].status, "failed");
  const invalidated = {
    type: "tool.updates-invalidated",
    sessionId: "session-a",
    sequence: 3,
  };
  assert.equal(isHubUiEvent(invalidated), true);
  assert.equal(
    eventRequiresSnapshotRefresh(invalidated, {
      ...failed,
      duplicate: false,
      gap: false,
      newSession: false,
    }),
    true,
  );

  const newest = snapshot({
    sequence: 3,
    tools: [{ id: "org.tool", version: "1.1.0", latestVersion: null }],
  });
  const lateCheckSnapshot = snapshot({
    sequence: 2,
    tools: [{ id: "org.tool", version: "1.0.0", latestVersion: "2.0.0" }],
  });
  assert.equal(shouldCommitSnapshot(newest, lateCheckSnapshot, 3, 4), false);
});

test("production registration blocks duplicate same-target install before receipt and after rerender without a second RPC", async () => {
  const uiOperation = {
    type: "tool.install",
    source: { kind: "local", path: "D:/isolated/source" },
  };
  let store = emptyOperationStore();
  const firstRequest = prepareHubOperation(uiOperation);
  const first = registerOperationSubmission(store, firstRequest);
  assert.equal(first.accepted, true);
  store = first.store;

  const nativeReceipt = deferred();
  const receiptApplied = deferred();
  const sent = [];
  const provider = new TauriHubProvider({
    invoke: async (command, args) => {
      sent.push({ command, request: args.request });
      return nativeReceipt.promise;
    },
    listen: async () => () => undefined,
  });
  const request = runOperationRequest({
    execute: () => provider.execute(firstRequest),
    refresh: async () => undefined,
    onReceipt: (receipt) => {
      store = applyReceipt(store, receipt, firstRequest);
      receiptApplied.resolve();
    },
    onExecuteFailure: (error) => assert.fail(String(error)),
    onRefreshFailure: (error) => assert.fail(String(error)),
  });

  const sameTickDuplicate = registerOperationSubmission(
    store,
    prepareHubOperation(uiOperation),
  );
  assert.equal(sameTickDuplicate.accepted, false);
  assert.equal(sameTickDuplicate.pending.operationId, firstRequest.operationId);
  assert.equal(sent.length, 1);
  assert.equal(sent[0].command, "hub_ui_execute");
  assert.equal(sent[0].request.operationId, firstRequest.operationId);
  assert.ok(findPendingOperationForTarget(store, uiOperation));

  const otherTarget = registerOperationSubmission(
    store,
    prepareHubOperation({
      type: "tool.install",
      source: { kind: "local", path: "D:/isolated/other-source" },
    }),
  );
  assert.equal(otherTarget.accepted, true);

  nativeReceipt.resolve({
    kind: "accepted",
    operationId: firstRequest.operationId,
    status: "accepted",
    cancellable: false,
  });
  await receiptApplied.promise;
  await request;
  assert.equal(store.byId[firstRequest.operationId].status, "accepted");
  assert.equal(
    registerOperationSubmission(store, prepareHubOperation(uiOperation))
      .accepted,
    false,
    "the same target remains pending after acceptance and a React rerender",
  );

  store = applyHubEvent(
    store,
    event("operation.completed", 1, {
      operationId: firstRequest.operationId,
      invocationId: null,
      output: { installed: true },
    }),
  ).store;
  const retryAfterTerminal = registerOperationSubmission(
    store,
    prepareHubOperation(uiOperation),
  );
  assert.equal(retryAfterTerminal.accepted, true);
  const replacement = retryAfterTerminal.store.byId[firstRequest.operationId];
  const replacementPending = Object.values(retryAfterTerminal.store.byId).find(
    (activity) =>
      activity.targetKey === replacement.targetKey &&
      activity.operationId !== firstRequest.operationId &&
      activity.submitting,
  );
  assert.ok(replacementPending);
});

test("GUI5 guard sensitivity: legacy status matcher misses submitting unknown and unguarded begin registers duplicate IDs", () => {
  const uiOperation = { type: "tool.upgrade", toolId: "org.tool" };
  const first = prepareHubOperation(uiOperation);
  const second = prepareHubOperation(uiOperation);
  const once = beginOperation(emptyOperationStore(), first);
  const activity = once.byId[first.operationId];
  assert.equal(activity.status, "unknown");
  assert.equal(activity.submitting, true);
  const oldAppMatcherSawPending = Object.values(once.byId).some(
    (candidate) =>
      candidate.type === uiOperation.type &&
      !["completed", "failed", "cancelled", "unknown"].includes(
        candidate.status,
      ) &&
      candidate.toolId === uiOperation.toolId,
  );
  assert.equal(oldAppMatcherSawPending, false);
  assert.ok(findPendingOperationForTarget(once, uiOperation));

  const unguarded = beginOperation(once, second);
  const targetKey = unguarded.byId[first.operationId].targetKey;
  assert.ok(targetKey);
  const pendingSameTarget = Object.values(unguarded.byId).filter(
    (activity) => activity.targetKey === targetKey && activity.submitting,
  );
  assert.equal(pendingSameTarget.length, 2);
  assert.notEqual(first.operationId, second.operationId);
});

test("pending invocation blocks only its own tool target and leaves cancellation available", () => {
  const invokeOperation = prepareHubOperation({
    type: "tool.invoke",
    capability: "org.tool.run",
    input: {},
  });
  const registered = registerOperationSubmission(
    emptyOperationStore(),
    invokeOperation,
  );
  let store = applyReceipt(
    registered.store,
    {
      kind: "accepted",
      operationId: invokeOperation.invocationId,
      invocationId: invokeOperation.invocationId,
      status: "accepted",
      cancellable: true,
    },
    invokeOperation,
  );
  assert.ok(
    findPendingOperationForTarget(store, {
      type: "tool.invoke",
      capability: "org.tool.other-capability",
      input: {},
    }),
  );
  assert.equal(
    findPendingOperationForTarget(store, {
      type: "tool.invoke",
      capability: "org.other-tool.run",
      input: {},
    }),
    undefined,
  );
  assert.equal(
    findPendingOperationForTarget(store, {
      type: "call.cancel",
      invocationId: invokeOperation.invocationId,
    }),
    undefined,
  );
  const retry = registerOperationSubmission(
    store,
    prepareHubOperation({
      type: "tool.invoke",
      capability: "org.other-tool.run",
      input: {},
    }),
  );
  assert.equal(retry.accepted, true);
  store = retry.store;
  assert.equal(store.byId[invokeOperation.invocationId].cancellable, true);
});

test("unknown non-submitting operations can retry and execute failure releases only its own target reservation", async () => {
  const uiOperation = { type: "tool.upgrade", toolId: "org.tool" };
  const firstRequest = prepareHubOperation(uiOperation);
  const first = registerOperationSubmission(
    emptyOperationStore(),
    firstRequest,
  );
  let store = {
    ...first.store,
    byId: {
      [firstRequest.operationId]: {
        ...first.store.byId[firstRequest.operationId],
        status: "unknown",
        phase: "unknown",
        submitting: false,
      },
    },
  };
  assert.equal(findPendingOperationForTarget(store, uiOperation), undefined);
  assert.equal(
    registerOperationSubmission(store, prepareHubOperation(uiOperation))
      .accepted,
    true,
  );

  const failedRequest = prepareHubOperation({
    type: "tool.upgrade",
    toolId: "org.other",
  });
  const started = registerOperationSubmission(store, failedRequest);
  store = started.store;
  const failure = new Error("isolated execute failed");
  await runOperationRequest({
    execute: async () => {
      throw failure;
    },
    refresh: async () =>
      assert.fail("refresh must not run after execute failure"),
    onReceipt: () => assert.fail("failed execute must not have a receipt"),
    onExecuteFailure: (error) => {
      store = failOperationSubmission(
        store,
        failedRequest,
        failedRequest.operationId,
        {
          code: "offline",
          message: error.message,
        },
      );
    },
    onRefreshFailure: (error) => assert.fail(String(error)),
  });
  assert.equal(store.byId[failedRequest.operationId].status, "failed");
  assert.equal(findPendingOperationForTarget(store, failedRequest), undefined);

  const retry = registerOperationSubmission(
    store,
    prepareHubOperation({
      type: "tool.upgrade",
      toolId: "org.other",
    }),
  );
  assert.equal(retry.accepted, true);
  const afterStaleFailure = failOperationSubmission(
    retry.store,
    failedRequest,
    failedRequest.operationId,
    { code: "offline", message: "late failure callback" },
  );
  assert.equal(afterStaleFailure, retry.store);
  assert.ok(findPendingOperationForTarget(afterStaleFailure, failedRequest));
});

test("native installed tool with unknown latest version still offers an eligible source upgrade", () => {
  const tool = mapDesktopSnapshot({
    status: "connected",
    sessionId: "session-a",
    sequence: 12,
    connectedTools: ["org.tool"],
    tools: [
      {
        id: "org.tool",
        name: "Installed tool",
        description: "Native snapshot",
        category: "Tools",
        version: "1.1.0",
        latestVersion: null,
        restartRequired: false,
        state: "installed",
        publisher: null,
        source: {
          kind: "local",
          location: "D:/isolated/source",
          revision: null,
        },
        canUpgrade: true,
        installedVersions: [
          { version: "1.1.0", current: true, installedAt: null },
          { version: "1.0.0", current: false, installedAt: null },
        ],
        capabilities: [],
        dependencies: [],
      },
    ],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [],
    settings: {
      status: "connected",
      capabilities: ["tool.upgrade", "tool.rollback"],
      installSources: ["local"],
    },
  }).tools[0];
  const requests = [];
  const canAttempt = (operation) => {
    requests.push(operation);
    return operation.type === "tool.upgrade";
  };

  assert.equal(tool.latestVersion, null);
  assert.equal(canUpgradeFromSource(tool, ["local"], canAttempt), true);
  assert.deepEqual(upgradeOperationFor(tool), {
    type: "tool.upgrade",
    toolId: "org.tool",
  });
  assert.deepEqual(requests, [upgradeOperationFor(tool)]);
  assert.equal(hasRollbackVersion(tool), true);
  assert.deepEqual(rollbackOperationFor(tool), {
    type: "tool.rollback",
    toolId: "org.tool",
  });
  assert.equal(canUpgradeFromSource(tool, [], canAttempt), false);
  assert.equal(
    canUpgradeFromSource({ ...tool, source: null }, ["local"], canAttempt),
    false,
  );
  assert.equal(
    canUpgradeFromSource(tool, ["local"], () => false),
    false,
  );
  assert.equal(
    hasRollbackVersion({
      ...tool,
      installedVersions: [
        { version: "1.1.0", current: true, installedAt: null },
      ],
    }),
    false,
  );
});

test("operation notice follows the associated event terminal across receipt and refresh races", () => {
  const copy = (key) => key;
  const notice = {
    operationId: invocationId,
    title: "operationRunning",
    body: "operationSubmitted",
    tone: "info",
  };
  let store = beginOperation(emptyOperationStore(), invoke);
  assert.equal(
    resolveOperationFeedbackNotice(notice, store.byId, copy).title,
    "operationRunning",
  );

  store = applyHubEvent(
    store,
    event("operation.completed", 1, { output: { echo: true } }),
  ).store;
  assert.equal(
    resolveOperationFeedbackNotice(notice, store.byId, copy).title,
    "operationComplete",
  );
  store = applyReceipt(
    store,
    {
      kind: "accepted",
      operationId: invocationId,
      invocationId,
      status: "accepted",
      cancellable: true,
    },
    invoke,
  );
  assert.equal(store.byId[invocationId].status, "completed");
  assert.equal(hasSettledOperationState(store.byId[invocationId]), true);
  assert.equal(
    resolveOperationFeedbackNotice(notice, store.byId, copy).title,
    "operationComplete",
  );

  const anotherId = "b25d6540-17a3-449e-8cb0-66169a447f9b";
  const another = { ...invoke, invocationId: anotherId };
  store = beginOperation(store, another);
  assert.equal(
    resolveOperationFeedbackNotice(notice, store.byId, copy).title,
    "operationComplete",
    "a second pending call must not replace the first operation's terminal notice",
  );
  const secondNotice = { ...notice, operationId: anotherId };
  assert.equal(
    resolveOperationFeedbackNotice(secondNotice, store.byId, copy).title,
    "operationRunning",
  );
});

test("production execute-receipt-refresh coordinator preserves an early terminal over a late accepted receipt and refresh failure", async () => {
  const execute = deferred();
  const refresh = deferred();
  const receiptHandled = deferred();
  let store = beginOperation(emptyOperationStore(), invoke);
  let executeFailure;
  let refreshFailure;
  const request = runOperationRequest({
    execute: () => execute.promise,
    refresh: () => refresh.promise,
    onReceipt: (receipt) => {
      store = applyReceipt(store, receipt, invoke);
      receiptHandled.resolve();
    },
    onExecuteFailure: (error) => {
      executeFailure = error;
    },
    onRefreshFailure: (error) => {
      refreshFailure = error;
    },
  });

  store = applyHubEvent(
    store,
    event("operation.completed", 1, { output: { echo: "early-terminal" } }),
  ).store;
  execute.resolve({
    kind: "accepted",
    operationId: invocationId,
    invocationId,
    status: "accepted",
    cancellable: true,
  });
  await receiptHandled.promise;
  assert.equal(store.byId[invocationId].status, "completed");
  refresh.reject(new Error("refresh failed after terminal event"));
  await request;

  const notice = {
    operationId: invocationId,
    title: "operationRunning",
    body: "operationSubmitted",
    tone: "info",
  };
  assert.equal(executeFailure, undefined);
  assert.match(refreshFailure.message, /refresh failed after terminal event/);
  assert.equal(store.byId[invocationId].status, "completed");
  assert.deepEqual(store.byId[invocationId].output, { echo: "early-terminal" });
  assert.equal(
    resolveOperationFeedbackNotice(notice, store.byId, (key) => key).title,
    "operationComplete",
  );
});

test("older operation callbacks cannot replace a newer operation's notice", () => {
  const firstNotice = {
    operationId: invocationId,
    title: "first",
    body: "first",
  };
  const secondId = "b25d6540-17a3-449e-8cb0-66169a447f9b";
  const secondNotice = { ...firstNotice, operationId: secondId };
  assert.equal(mayUpdateOperationNotice(secondNotice, invocationId), false);
  assert.equal(mayUpdateOperationNotice(secondNotice, secondId), true);
});

test("cancel notice distinguishes accepted request from the native terminal event", () => {
  const copy = (key) => key;
  const notice = {
    operationId: invocationId,
    title: "running",
    body: "running",
  };
  let store = beginOperation(emptyOperationStore(), invoke);
  store = applyReceipt(store, {
    kind: "cancel-requested",
    operationId: invocationId,
    invocationId,
    status: "cancel-requested",
    cancellable: false,
  });
  assert.equal(
    resolveOperationFeedbackNotice(notice, store.byId, copy).title,
    "cancelRequestAccepted",
  );
  store = applyHubEvent(
    store,
    event("operation.cancelled", 1, { status: "cancelled" }),
  ).store;
  assert.equal(
    resolveOperationFeedbackNotice(notice, store.byId, copy).title,
    "operationCancelled",
  );
});

test("failed terminal events produce the native error notice and are not replaced by a later execute rejection", async () => {
  const execute = deferred();
  const notice = {
    operationId: invocationId,
    title: "operationRunning",
    body: "operationSubmitted",
    tone: "info",
  };
  let store = beginOperation(emptyOperationStore(), invoke);
  let executeFailure;
  const request = runOperationRequest({
    execute: () => execute.promise,
    refresh: async () => undefined,
    onReceipt: () => assert.fail("a rejected execute must not have a receipt"),
    onExecuteFailure: (error) => {
      executeFailure = error;
    },
    onRefreshFailure: () =>
      assert.fail("refresh should not run after execute failure"),
  });
  store = applyHubEvent(
    store,
    event("operation.failed", 1, {
      error: {
        code: "invalid_input",
        message: "native validation rejected the call",
      },
    }),
  ).store;
  execute.reject(new Error("late transport rejection"));
  await request;

  const activity = store.byId[invocationId];
  assert.equal(hasSettledOperationState(activity), true);
  assert.equal(activity.status, "failed");
  const visible = resolveOperationFeedbackNotice(
    notice,
    store.byId,
    (key) => key,
  );
  assert.equal(visible.title, "operationFailed");
  assert.equal(visible.body, "native validation rejected the call");
  assert.match(executeFailure.message, /late transport rejection/);
});

test("execute serializes an install form request without an ID using its generated ID for the receipt", async () => {
  let captured;
  const provider = new TauriHubProvider({
    invoke: async (command, args) => {
      captured = { command, args };
      const request = args.request;
      return {
        kind: "accepted",
        operationId: request.operationId,
        status: "accepted",
        cancellable: false,
      };
    },
    listen: async () => () => undefined,
  });
  const formOperation = {
    type: "tool.install",
    source: {
      kind: "local",
      path: "D:/isolated/source",
    },
  };

  const receipt = await provider.execute(formOperation);
  const sent = captured.args.request;
  assert.equal(captured.command, "hub_ui_execute");
  assert.deepEqual(sent.source, formOperation.source);
  assert.match(
    sent.operationId,
    /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/,
  );
  assert.equal(receipt.operationId, sent.operationId);
});

test("operation preparation preserves valid caller IDs and rejects invalid supplied IDs", () => {
  const valid = {
    type: "tool.uninstall",
    toolId: "org.tool",
    operationId: invocationId,
  };
  assert.deepEqual(
    prepareHubOperation(valid, () => {
      throw new Error("an existing ID must not be replaced");
    }),
    valid,
  );
  assert.throws(
    () => prepareHubOperation({ ...valid, operationId: "not-a-uuid" }),
    (error) => error.code === "invalid_input",
  );
  assert.throws(
    () =>
      prepareHubOperation({
        type: "tool.invoke",
        invocationId: "not-a-uuid",
        capability: "org.tool.run",
        input: {},
      }),
    (error) => error.code === "invalid_input",
  );
});

test("read and call-control requests keep their existing target IDs", () => {
  const cancel = { type: "call.cancel", invocationId };
  const logs = { type: "call.logs", invocationId };
  const refresh = { type: "snapshot.refresh" };
  assert.deepEqual(prepareHubOperation(cancel), cancel);
  assert.deepEqual(operationArgs(cancel), { request: cancel });
  assert.deepEqual(operationArgs(logs), { request: logs });
  assert.deepEqual(operationArgs(refresh), { request: refresh });
  assert.equal(
    prepareHubOperation({
      type: "tool.invoke",
      capability: "org.tool.run",
      input: {},
    }).invocationId?.match(
      /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/,
    )?.length,
    1,
  );
});

test("ToolView restartRequired maps catalog state, not a running-version claim", () => {
  const makeTool = (restartRequired) => ({
    id: "org.tool",
    name: "Tool Name",
    description: "Description",
    category: "Tools",
    version: "2.0.0",
    latestVersion: null,
    ...(restartRequired === "missing" ? {} : { restartRequired }),
    state: "installed",
    publisher: null,
    source: { kind: "local", location: "D:/tool", revision: null },
    canUpgrade: false,
    installedVersions: [],
    capabilities: [],
    dependencies: [],
  });
  const mapTool = (tool) =>
    mapDesktopSnapshot({
      status: "connected",
      sessionId: "session-a",
      sequence: 0,
      connectedTools: [],
      tools: [tool],
      calls: [],
      activeCalls: [],
      operations: [],
      plugins: [],
      settings: { status: "connected", capabilities: [], installSources: [] },
    }).tools[0].restartRequired;

  assert.equal(mapTool(makeTool(true)), true);
  assert.equal(mapTool(makeTool(false)), false);
  assert.equal(mapTool(makeTool("missing")), null);
  assert.equal(mapToolCatalogCapabilityState(true), "missing");
  assert.equal(mapToolCatalogCapabilityState(false), "available");
  assert.equal(mapToolCatalogCapabilityState(null), "unknown");
});

test("transaction restartRequired maps daemon restart state separately", () => {
  assert.equal(mapTransactionRestartRequired({ restartRequired: true }), true);
  assert.equal(
    mapTransactionRestartRequired({ restartRequired: false }),
    false,
  );
  assert.equal(mapTransactionRestartRequired({}), null);
  assert.equal(mapTransactionRestartRequired({ restartRequired: "yes" }), null);
  assert.equal(mapTransactionRestartRequired(null), null);
  assert.equal(
    mapTransactionDaemonState({ restartRequired: true }),
    "restart-required",
  );
  assert.equal(
    mapTransactionDaemonState({ restartRequired: false }),
    "owned-daemon-restarted",
  );
  assert.equal(mapTransactionDaemonState({}), "unknown");
});

test("native error codes map to explicit user-facing categories", () => {
  assert.equal(
    mapTauriError({ code: "offline", message: "down" }).kind,
    "offline",
  );
  assert.equal(
    mapTauriError({ code: "permission", message: "denied" }).kind,
    "permission",
  );
  assert.equal(
    mapTauriError({ code: "cancelled", message: "stopped" }).kind,
    "cancelled",
  );
  assert.equal(
    mapTauriError({ code: "unavailable", message: "missing" }).kind,
    "unavailable",
  );
});

test("desktop adapter rejects receipts that change the caller's operation ID", async () => {
  const provider = new TauriHubProvider({
    invoke: async () => ({
      kind: "accepted",
      operationId: "00000000-0000-4000-8000-000000000000",
      invocationId,
      status: "accepted",
      cancellable: true,
    }),
    listen: async () => () => undefined,
  });
  await assert.rejects(
    provider.execute(invoke),
    (error) => error.code === "invalid_response",
  );
});

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

function lifecycleHarness({
  initialStore = emptyOperationStore(),
  initialSnapshot = snapshot({ sequence: 0 }),
  subscriptionQueue = [],
  maxQueue,
} = {}) {
  const requests = [];
  const subscriptionAttempts = [];
  const activeListeners = new Set();
  let listener;
  let subscriptions = 0;
  let unsubscriptions = 0;
  let snapshotCalls = 0;
  let currentSnapshot = initialSnapshot;
  let committedRequestId = 0;
  let operationStore = initialStore;
  const errors = [];
  const subscriptionErrors = [];
  const subscriptionWaiters = [];
  const snapshotWaiters = [];
  const overflow = [];
  const installListener = (callback) => {
    activeListeners.add(callback);
    listener = callback;
    return () => {
      unsubscriptions += 1;
      activeListeners.delete(callback);
      if (listener === callback) listener = [...activeListeners].at(-1);
    };
  };
  const provider = {
    source: "desktop",
    getSnapshot() {
      snapshotCalls += 1;
      const request = requests.shift();
      if (request) return request.promise;
      return Promise.resolve(
        snapshot({
          sequence: currentSnapshot.sequence + 1,
          tools: currentSnapshot.tools,
        }),
      );
    },
    execute: async () => ({ kind: "refreshed" }),
    subscribe(callback) {
      subscriptions += 1;
      const attempt = subscriptionQueue.shift();
      subscriptionAttempts.push(callback);
      return attempt
        ? attempt.promise.then(() => installListener(callback))
        : Promise.resolve(installListener(callback));
    },
  };
  const lifecycle = new SnapshotLifecycle(
    provider,
    {
      getCurrentSnapshot() {
        return currentSnapshot;
      },
      onSnapshot(next, requestId) {
        if (
          shouldCommitSnapshot(
            currentSnapshot,
            next,
            committedRequestId,
            requestId,
            operationStore.sessionId,
            operationStore.sequence,
          )
        ) {
          currentSnapshot = next;
          committedRequestId = requestId;
          operationStore = reconcileSnapshot(operationStore, next);
        } else if (
          next.sessionId === currentSnapshot.sessionId &&
          next.settings.reconciling === true
        ) {
          currentSnapshot = {
            ...currentSnapshot,
            settings: { ...currentSnapshot.settings, reconciling: true },
          };
        }
        for (const waiter of [...snapshotWaiters]) {
          if (waiter.predicate(currentSnapshot)) {
            snapshotWaiters.splice(snapshotWaiters.indexOf(waiter), 1);
            waiter.resolve(currentSnapshot);
          }
        }
        return currentSnapshot;
      },
      onEvent(nextEvent) {
        const applied = applyHubEvent(operationStore, nextEvent);
        operationStore = applied.store;
        return applied;
      },
      onSnapshotError(error) {
        errors.push(error);
      },
      onSubscriptionError(error) {
        subscriptionErrors.push(error);
        if (error === null)
          subscriptionWaiters.splice(0).forEach((resolve) => resolve());
      },
      onBootstrapOverflow(dropped) {
        overflow.push(dropped);
      },
    },
    maxQueue,
  );
  return {
    lifecycle,
    provider,
    requests,
    errors,
    subscriptionErrors,
    whenSubscriptionReady: () =>
      new Promise((resolve) => subscriptionWaiters.push(resolve)),
    whenSnapshot: (predicate) =>
      new Promise((resolve) => {
        const waiter = { predicate, resolve };
        if (predicate(currentSnapshot)) resolve(currentSnapshot);
        else snapshotWaiters.push(waiter);
      }),
    overflow,
    snapshot: () => currentSnapshot,
    operationStore: () => operationStore,
    emit: (nextEvent) =>
      [...activeListeners].forEach((callback) => callback(nextEvent)),
    emitFromAttempt: (index, nextEvent) =>
      subscriptionAttempts[index]?.(nextEvent),
    currentListener: () => listener,
    counts: () => ({
      subscriptions,
      unsubscriptions,
      activeListeners: activeListeners.size,
      snapshotCalls,
    }),
  };
}

test("cold offline snapshot recovers from a native snapshot.changed event without manual refresh", async () => {
  const offline = snapshot({
    status: "offline",
    sequence: 1,
    settings: {
      status: "offline",
      reconciling: false,
      capabilities: [],
      installSources: [],
    },
  });
  const harness = lifecycleHarness({ initialSnapshot: offline });
  const initialRead = deferred();
  harness.requests.push(initialRead);
  const starting = harness.lifecycle.start();
  initialRead.resolve(offline);
  await starting;
  assert.equal(harness.snapshot().status, "offline");
  assert.equal(harness.lifecycle.hasSubscription, true);

  const connectedRead = deferred();
  harness.requests.push(connectedRead);
  const recovered = harness.whenSnapshot(
    (current) => current.status === "connected" && current.sequence === 1,
  );
  harness.emit(event("snapshot.changed", 1));
  harness.emit(event("snapshot.changed", 1));
  assert.equal(harness.counts().snapshotCalls, 2);
  connectedRead.resolve(
    snapshot({
      sequence: 1,
      tools: [{ id: "org.tool", version: "1" }],
    }),
  );
  await recovered;
  await Promise.resolve();
  assert.equal(harness.snapshot().settings.status, "connected");
  assert.equal(harness.snapshot().tools[0].id, "org.tool");
  assert.equal(harness.counts().subscriptions, 1);
  harness.lifecycle.stop();
});

test("snapshot.changed after initial read rejection automatically retries the subscribed lifecycle", async () => {
  const initialRead = deferred();
  const connectedRead = deferred();
  const harness = lifecycleHarness({
    initialSnapshot: snapshot({
      status: "offline",
      sequence: 0,
      settings: {
        status: "offline",
        reconciling: false,
        capabilities: [],
        installSources: [],
      },
    }),
  });
  harness.requests.push(initialRead);
  const starting = harness.lifecycle.start();
  initialRead.reject(
    Object.assign(new Error("cold native snapshot unavailable"), {
      code: "offline",
    }),
  );
  await starting;
  assert.equal(harness.lifecycle.hasSubscription, true);
  assert.equal(harness.errors.filter(Boolean).length, 1);

  harness.requests.push(connectedRead);
  const recovered = harness.whenSnapshot(
    (current) => current.status === "connected" && current.sequence === 1,
  );
  harness.emit(event("snapshot.changed", 1));
  assert.equal(harness.counts().snapshotCalls, 2);
  connectedRead.resolve(snapshot({ sequence: 1 }));
  await recovered;
  await Promise.resolve();
  assert.equal(harness.snapshot().status, "connected");
  assert.equal(harness.operationStore().sequence, 1);
  assert.equal(harness.counts().subscriptions, 1);
  assert.equal(harness.counts().snapshotCalls, 2);
  harness.lifecycle.stop();
});

test("a ready event queued before the first offline read rejects starts one recovery read", async () => {
  const initialRead = deferred();
  const connectedRead = deferred();
  const harness = lifecycleHarness({
    initialSnapshot: snapshot({
      status: "offline",
      sequence: 0,
      settings: {
        status: "offline",
        reconciling: false,
        capabilities: [],
        installSources: [],
      },
    }),
  });
  harness.requests.push(initialRead, connectedRead);
  const starting = harness.lifecycle.start();
  harness.emit(event("snapshot.changed", 1));
  initialRead.reject(
    Object.assign(new Error("cold native snapshot unavailable"), {
      code: "offline",
    }),
  );
  await starting;
  const recovered = harness.whenSnapshot(
    (current) => current.status === "connected" && current.sequence === 1,
  );
  assert.equal(harness.counts().snapshotCalls, 2);
  connectedRead.resolve(snapshot({ sequence: 1 }));
  await recovered;
  await Promise.resolve();
  assert.equal(harness.snapshot().status, "connected");
  assert.equal(harness.counts().snapshotCalls, 2);
  harness.lifecycle.stop();
});

test("failed event-driven recovery waits for the next event instead of retrying in a loop", async () => {
  const initialRead = deferred();
  const firstRecovery = deferred();
  const secondRecovery = deferred();
  const harness = lifecycleHarness({
    initialSnapshot: snapshot({
      status: "offline",
      sequence: 0,
      settings: {
        status: "offline",
        reconciling: false,
        capabilities: [],
        installSources: [],
      },
    }),
  });
  harness.requests.push(initialRead);
  const starting = harness.lifecycle.start();
  initialRead.reject(
    Object.assign(new Error("cold native snapshot unavailable"), {
      code: "offline",
    }),
  );
  await starting;

  harness.requests.push(firstRecovery);
  harness.emit(event("snapshot.changed", 1));
  assert.equal(harness.counts().snapshotCalls, 2);
  firstRecovery.reject(
    Object.assign(new Error("native still starting"), { code: "offline" }),
  );
  await Promise.resolve();
  await Promise.resolve();
  assert.equal(harness.counts().snapshotCalls, 2);

  harness.requests.push(secondRecovery);
  harness.emit(event("snapshot.changed", 2));
  assert.equal(harness.counts().snapshotCalls, 3);
  secondRecovery.resolve(snapshot({ sequence: 2 }));
  const recovered = harness.whenSnapshot(
    (current) => current.status === "connected" && current.sequence === 2,
  );
  await recovered;
  await Promise.resolve();
  assert.equal(harness.counts().snapshotCalls, 3);
  harness.lifecycle.stop();
});

test("permission snapshot failures remain degraded and are not retried as cold startup", async () => {
  const initialRead = deferred();
  const harness = lifecycleHarness({
    initialSnapshot: snapshot({
      status: "offline",
      sequence: 0,
      settings: {
        status: "offline",
        reconciling: false,
        capabilities: [],
        installSources: [],
      },
    }),
  });
  harness.requests.push(initialRead);
  const starting = harness.lifecycle.start();
  initialRead.reject(
    Object.assign(new Error("native permission denied"), {
      code: "permission",
    }),
  );
  await starting;

  harness.emit(event("snapshot.changed", 1));
  await Promise.resolve();
  await Promise.resolve();
  assert.equal(harness.snapshot().status, "offline");
  assert.equal(harness.counts().snapshotCalls, 1);
  assert.equal(harness.lifecycle.hasSubscription, true);
  harness.lifecycle.stop();
});

test("production lifecycle recovers initial rejection, replays queued events, then applies live events", async () => {
  const first = deferred();
  const resync = deferred();
  const bootstrapResync = deferred();
  const harness = lifecycleHarness({
    initialStore: beginOperation(emptyOperationStore(), invoke),
  });
  harness.requests.push(first, resync, bootstrapResync);

  const starting = harness.lifecycle.start();
  assert.equal(harness.counts().subscriptions, 1);
  harness.emit(
    event("operation.completed", 2, { output: { installed: true } }),
  );
  harness.emit(event("snapshot.changed", 3));
  first.reject(new Error("initial snapshot unavailable"));
  await starting;
  assert.equal(harness.errors.filter(Boolean).length, 1);

  const retry = harness.lifecycle.refresh();
  resync.resolve(
    snapshot({ sequence: 1, tools: [{ id: "org.tool", version: "1" }] }),
  );
  await retry;
  assert.equal(harness.operationStore().byId[invocationId].status, "completed");
  assert.equal(harness.counts().subscriptions, 1);
  assert.equal(harness.counts().snapshotCalls, 3);
  assert.equal(harness.requests.length, 0);
  bootstrapResync.resolve(
    snapshot({ sequence: 3, tools: [{ id: "org.tool", version: "2" }] }),
  );
  await bootstrapResync.promise;
  await Promise.resolve();
  assert.equal(harness.snapshot().tools[0].version, "2");
  assert.equal(harness.counts().snapshotCalls, 3);

  const nextResync = deferred();
  harness.requests.push(nextResync);
  harness.emit(event("snapshot.changed", 4));
  assert.equal(harness.requests.length, 0);
  nextResync.resolve(
    snapshot({ sequence: 4, tools: [{ id: "org.tool", version: "2" }] }),
  );
  await nextResync.promise;
  await Promise.resolve();
  assert.equal(harness.snapshot().tools[0].version, "2");
  assert.equal(harness.counts().snapshotCalls, 4);
  harness.lifecycle.stop();
});

test("older event refresh failure cannot mark a newer manual refresh offline", async () => {
  const harness = lifecycleHarness();
  await harness.lifecycle.start();
  const eventRefresh = deferred();
  const manualRefresh = deferred();
  harness.requests.push(eventRefresh, manualRefresh);
  harness.emit(event("snapshot.changed", 2));
  const manual = harness.lifecycle.refresh();
  manualRefresh.resolve(
    snapshot({
      sessionId: "session-b",
      sequence: 2,
      tools: [{ id: "new", version: "2" }],
    }),
  );
  await manual;
  eventRefresh.reject(new Error("stale event refresh failed"));
  const staleEventResult = await eventRefresh.promise.catch(() =>
    harness.snapshot(),
  );
  assert.equal(staleEventResult.sessionId, "session-b");
  assert.equal(harness.snapshot().status, "connected");
  assert.equal(harness.snapshot().tools[0].version, "2");
  assert.equal(harness.errors.filter(Boolean).length, 0);
  harness.lifecycle.stop();
});

test("newer successful refresh fences older failure and provider-stop success", async () => {
  const harness = lifecycleHarness();
  await harness.lifecycle.start();
  const older = deferred();
  const newer = deferred();
  harness.requests.push(older, newer);
  const oldRequest = harness.lifecycle.refresh();
  const newRequest = harness.lifecycle.refresh();
  newer.resolve(
    snapshot({
      sessionId: "session-b",
      sequence: 1,
      tools: [{ id: "new", version: "b" }],
    }),
  );
  await newRequest;
  older.reject(new Error("old request failed"));
  const oldResult = await oldRequest;
  assert.equal(oldResult.sessionId, "session-b");
  assert.equal(harness.snapshot().sessionId, "session-b");
  assert.equal(harness.errors.filter(Boolean).length, 0);

  const staleAfterUnmount = deferred();
  harness.requests.push(staleAfterUnmount);
  const staleRequest = harness.lifecycle.refresh();
  const staleListener = harness.currentListener();
  const callsBeforeStop = harness.counts().snapshotCalls;
  harness.lifecycle.stop();
  staleListener?.(event("snapshot.changed", 9));
  assert.equal(harness.counts().snapshotCalls, callsBeforeStop);
  staleAfterUnmount.resolve(snapshot({ sessionId: "session-c", sequence: 9 }));
  await staleRequest;
  assert.equal(harness.snapshot().sessionId, "session-b");
  assert.equal(harness.counts().unsubscriptions, 1);
});

test("two manual refreshes ignore an older successful snapshot and return current session", async () => {
  const harness = lifecycleHarness();
  await harness.lifecycle.start();
  const older = deferred();
  const newer = deferred();
  harness.requests.push(older, newer);
  const oldRequest = harness.lifecycle.refresh();
  const newRequest = harness.lifecycle.refresh();
  newer.resolve(
    snapshot({
      sessionId: "session-b",
      sequence: 1,
      tools: [{ id: "new", version: "b" }],
    }),
  );
  await newRequest;
  older.resolve(
    snapshot({
      sessionId: "session-a",
      sequence: 99,
      tools: [{ id: "stale", version: "a" }],
    }),
  );
  const staleResult = await oldRequest;
  assert.equal(harness.snapshot().sessionId, "session-b");
  assert.equal(staleResult.sessionId, "session-b");
  assert.equal(harness.snapshot().tools[0].id, "new");
  harness.lifecycle.stop();
});

test("bootstrap event buffer is bounded and forces a visible resync signal", async () => {
  const first = deferred();
  const refresh = deferred();
  const harness = lifecycleHarness({ maxQueue: 2 });
  harness.requests.push(first, refresh);
  const starting = harness.lifecycle.start();
  harness.emit(event("operation.log", 1, { level: "info", message: "a" }));
  harness.emit(event("operation.log", 2, { level: "info", message: "b" }));
  harness.emit(event("operation.log", 3, { level: "info", message: "c" }));
  first.resolve(snapshot({ sequence: 0 }));
  await starting;
  assert.deepEqual(harness.overflow, [1]);
  refresh.resolve(snapshot({ sequence: 3 }));
  await refresh.promise;
  await Promise.resolve();
  assert.equal(harness.operationStore().sequence, 3);
  harness.lifecycle.stop();
});

test("dirty snapshot invalidation survives a reconciling old-cache response", async () => {
  const harness = lifecycleHarness({
    initialStore: beginOperation(emptyOperationStore(), invoke),
    initialSnapshot: snapshot({
      sequence: 0,
      tools: [{ id: "org.tool", version: "1" }],
    }),
  });
  await harness.lifecycle.start();
  const duringTransaction = deferred();
  const afterTransaction = deferred();
  harness.requests.push(duringTransaction, afterTransaction);

  harness.emit(
    event("operation.completed", 2, { output: { installed: true } }),
  );
  harness.emit(event("snapshot.changed", 3));
  assert.equal(harness.counts().snapshotCalls, 2);

  duringTransaction.resolve(
    snapshot({
      sequence: 1,
      tools: [{ id: "org.tool", version: "1" }],
      settings: {
        status: "connected",
        reconciling: true,
        capabilities: ["tool.invoke"],
        installSources: [],
      },
    }),
  );
  await duringTransaction.promise;
  await Promise.resolve();
  assert.equal(harness.snapshot().settings.reconciling, true);
  assert.equal(harness.snapshot().tools[0].version, "1");
  assert.equal(harness.counts().snapshotCalls, 3);

  afterTransaction.resolve(
    snapshot({
      sequence: 4,
      tools: [{ id: "org.tool", version: "2" }],
    }),
  );
  await afterTransaction.promise;
  await Promise.resolve();
  assert.equal(harness.snapshot().settings.reconciling, false);
  assert.equal(harness.snapshot().tools[0].version, "2");
  assert.equal(harness.operationStore().byId[invocationId].status, "completed");
  assert.equal(harness.counts().snapshotCalls, 3);
  harness.lifecycle.stop();
});

test("subscribe rejection stays degraded after snapshot success and explicit retry restores terminal events", async () => {
  const failedListen = deferred();
  const harness = lifecycleHarness({
    initialStore: beginOperation(emptyOperationStore(), invoke),
    subscriptionQueue: [failedListen],
  });
  const starting = harness.lifecycle.start();
  failedListen.reject(new Error("listen denied"));
  await starting;

  assert.equal(harness.snapshot().status, "connected");
  assert.equal(harness.lifecycle.hasSubscription, false);
  assert.ok(harness.subscriptionErrors.at(-1));

  await harness.lifecycle.refresh();
  assert.equal(harness.lifecycle.hasSubscription, true);
  assert.equal(harness.counts().subscriptions, 2);
  assert.equal(harness.counts().activeListeners, 1);
  assert.equal(harness.subscriptionErrors.at(-1), null);

  const eventRefresh = deferred();
  const finalRefresh = deferred();
  harness.requests.push(eventRefresh);
  harness.emit(event("operation.completed", 3, { output: { ok: true } }));
  harness.emit(event("snapshot.changed", 4));
  eventRefresh.resolve(
    snapshot({
      sequence: 2,
      settings: {
        status: "connected",
        reconciling: true,
        capabilities: ["tool.invoke"],
        installSources: [],
      },
    }),
  );
  harness.requests.push(finalRefresh);
  await eventRefresh.promise;
  await Promise.resolve();
  assert.equal(harness.counts().snapshotCalls, 4);
  finalRefresh.resolve(
    snapshot({ sequence: 5, tools: [{ id: "org.tool", version: "2" }] }),
  );
  await finalRefresh.promise;
  await Promise.resolve();
  assert.equal(harness.operationStore().byId[invocationId].status, "completed");
  assert.equal(harness.snapshot().tools[0].version, "2");
  assert.equal(harness.lifecycle.hasSubscription, true);
  assert.equal(harness.counts().activeListeners, 1);
  harness.lifecycle.stop();
});

test("subscription and initial snapshot failures recover through one listener and a later explicit retry", async () => {
  const failedListen = deferred();
  const initialRead = deferred();
  const retryRead = deferred();
  const finalRead = deferred();
  const retryListen = deferred();
  const harness = lifecycleHarness({
    initialStore: beginOperation(emptyOperationStore(), invoke),
    subscriptionQueue: [failedListen, retryListen],
  });
  harness.requests.push(initialRead);
  const starting = harness.lifecycle.start();
  failedListen.reject(new Error("initial listen failed"));
  initialRead.reject(new Error("initial snapshot failed"));
  await starting;
  assert.equal(harness.lifecycle.hasSubscription, false);
  assert.equal(harness.errors.filter(Boolean).length, 1);
  assert.ok(harness.subscriptionErrors.at(-1));

  harness.requests.push(retryRead);
  const listenerReady = harness.whenSubscriptionReady();
  const firstRetry = harness.lifecycle.refresh();
  retryListen.resolve();
  await listenerReady;
  harness.emit(
    event("operation.completed", 2, { output: { recovered: true } }),
  );
  retryRead.reject(new Error("retry snapshot failed"));
  await assert.rejects(firstRetry, /retry snapshot failed/);
  assert.equal(harness.lifecycle.hasSubscription, true);
  assert.equal(harness.counts().subscriptions, 2);
  assert.equal(harness.counts().activeListeners, 1);

  harness.requests.push(finalRead);
  const finalRetry = harness.lifecycle.refresh();
  finalRead.resolve(
    snapshot({
      sequence: 3,
      operations: [
        {
          id: invocationId,
          operationId: invocationId,
          invocationId,
          toolId: "org.tool",
          type: "tool.invoke",
          status: "completed",
          phase: "completed",
          cancellable: false,
          cancelReason: null,
          startedAt: "2026-11-14T00:00:00Z",
          finishedAt: "2026-11-14T00:00:01Z",
        },
      ],
    }),
  );
  await finalRetry;
  assert.equal(harness.lifecycle.hasSubscription, true);
  assert.equal(harness.counts().subscriptions, 2);
  assert.equal(harness.operationStore().byId[invocationId].status, "completed");
  assert.equal(harness.subscriptionErrors.at(-1), null);
  harness.lifecycle.stop();
});

test("concurrent explicit subscription retries share one listen attempt", async () => {
  const failedListen = deferred();
  const pendingListen = deferred();
  const harness = lifecycleHarness({
    subscriptionQueue: [failedListen, pendingListen],
  });
  const starting = harness.lifecycle.start();
  failedListen.reject(new Error("listen failed"));
  await starting;

  const retryA = harness.lifecycle.refresh();
  const retryB = harness.lifecycle.refresh();
  assert.equal(harness.counts().subscriptions, 2);
  pendingListen.resolve();
  await Promise.all([retryA, retryB]);
  assert.equal(harness.lifecycle.hasSubscription, true);
  assert.equal(harness.counts().subscriptions, 2);
  assert.equal(harness.counts().activeListeners, 1);
  harness.lifecycle.stop();
});

test("stopped subscribe success unlistens immediately and cannot replace a new generation", async () => {
  const delayedListen = deferred();
  const harness = lifecycleHarness({ subscriptionQueue: [delayedListen] });
  const staleStart = harness.lifecycle.start();
  assert.equal(harness.counts().subscriptions, 1);
  harness.lifecycle.stop();

  await harness.lifecycle.start();
  assert.equal(harness.lifecycle.hasSubscription, true);
  assert.equal(harness.counts().activeListeners, 1);
  const sequenceBeforeOldCallback = harness.operationStore().sequence;
  delayedListen.resolve();
  await staleStart;
  assert.equal(harness.counts().unsubscriptions, 1);
  assert.equal(harness.counts().activeListeners, 1);
  harness.emitFromAttempt(
    0,
    event("operation.completed", 99, { output: { stale: true } }),
  );
  assert.equal(harness.operationStore().sequence, sequenceBeforeOldCallback);
  assert.equal(harness.lifecycle.hasSubscription, true);
  harness.lifecycle.stop();
});

test("stale subscribe rejection cannot overwrite a healthy later generation", async () => {
  const delayedListen = deferred();
  const harness = lifecycleHarness({ subscriptionQueue: [delayedListen] });
  const staleStart = harness.lifecycle.start();
  harness.lifecycle.stop();
  await harness.lifecycle.start();
  assert.equal(harness.lifecycle.hasSubscription, true);
  assert.equal(harness.subscriptionErrors.at(-1), null);

  delayedListen.reject(new Error("old generation listen failed"));
  await staleStart;
  assert.equal(harness.lifecycle.hasSubscription, true);
  assert.equal(harness.subscriptionErrors.at(-1), null);
  assert.equal(harness.counts().activeListeners, 1);
  harness.lifecycle.stop();
});

test("tool start uses one operation ID through production serialization and accepted state", async () => {
  const fixedId = "123e4567-e89b-42d3-a456-426614174000";
  const request = prepareHubOperation(
    { type: "tool.start", toolId: "org.tool" },
    () => fixedId,
  );
  assert.deepEqual(operationArgs(request), { request });
  assert.equal(request.operationId, fixedId);
  let captured;
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      captured = args.request;
      return {
        kind: "accepted",
        operationId: args.request.operationId,
        status: "accepted",
        cancellable: false,
      };
    },
    listen: async () => () => undefined,
  });
  const receipt = await provider.execute(request);
  let store = registerOperationSubmission(emptyOperationStore(), request).store;
  store = applyReceipt(store, receipt, request);
  assert.equal(captured.operationId, fixedId);
  assert.equal(store.byId[fixedId].toolId, "org.tool");
  assert.equal(store.byId[fixedId].status, "accepted");
  assert.ok(findPendingOperationForTarget(store, request));
  store = applyHubEvent(store, {
    type: "operation.completed",
    sessionId: "session-a",
    sequence: 9,
    operationId: fixedId,
    output: { running: true },
  }).store;
  assert.equal(store.byId[fixedId].status, "completed");
  assert.equal(findPendingOperationForTarget(store, request), undefined);
});

test("folder opening is an immediate request without an operation ID", async () => {
  let captured;
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      captured = args;
      return {
        kind: "folder-open-requested",
        toolId: "org.tool",
        version: "1.2.0",
      };
    },
    listen: async () => () => undefined,
  });
  const receipt = await provider.execute({
    type: "tool.open-folder",
    toolId: "org.tool",
  });
  assert.deepEqual(captured, {
    request: { type: "tool.open-folder", toolId: "org.tool" },
  });
  assert.deepEqual(receipt, {
    kind: "folder-open-requested",
    toolId: "org.tool",
    version: "1.2.0",
  });
  await assert.rejects(
    () =>
      new TauriHubProvider({
        invoke: async () => ({
          kind: "folder-open-requested",
          toolId: "org.other",
          version: "1.2.0",
        }),
        listen: async () => () => undefined,
      }).execute({ type: "tool.open-folder", toolId: "org.tool" }),
    (error) => error.code === "invalid_response",
  );
});

test("exit confirmation reflects native ownership and returns no stop permission for reused service", async () => {
  assert.deepEqual(
    readExitConfirmation({ ownership: "owned", canStop: true }),
    {
      ownership: "owned",
      canStop: true,
    },
  );
  assert.deepEqual(
    readExitConfirmation({ ownership: "reused-or-offline", canStop: false }),
    { ownership: "reused-or-offline", canStop: false },
  );
  assert.equal(
    readExitConfirmation({ ownership: "reused", canStop: "yes" }),
    null,
  );
  const calls = [];
  let confirmation;
  let failure;
  await runExitConfirmationRequest({
    execute: async () => {
      calls.push({ type: "app.request-exit" });
      return {
        kind: "exit-confirmation",
        ownership: "reused-or-offline",
        canStop: false,
      };
    },
    onConfirmation: (value) => (confirmation = value),
    onError: (error) => (failure = error),
  });
  assert.deepEqual(calls, [{ type: "app.request-exit" }]);
  assert.deepEqual(confirmation, {
    ownership: "reused-or-offline",
    canStop: false,
  });
  assert.equal(failure, undefined);
  const sent = [];
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      sent.push(args.request);
      return args.request.type === "app.request-exit"
        ? { kind: "exit-confirmation", ownership: "owned", canStop: true }
        : { kind: "exit-ready", stopOwned: args.request.stopOwned };
    },
    listen: async () => () => undefined,
  });
  assert.deepEqual(await provider.execute({ type: "app.request-exit" }), {
    kind: "exit-confirmation",
    ownership: "owned",
    canStop: true,
  });
  assert.deepEqual(
    await provider.execute({ type: "app.exit", stopOwned: true }),
    { kind: "exit-ready", stopOwned: true },
  );
  assert.deepEqual(sent, [
    { type: "app.request-exit" },
    { type: "app.exit", stopOwned: true },
  ]);
  assert.deepEqual(exitChoices(confirmation), [{ stopOwned: false }]);
  assert.deepEqual(exitChoices({ ownership: "owned", canStop: true }), [
    { stopOwned: false },
    { stopOwned: true },
  ]);
  assert.equal(isAllowedDuringExit({ type: "storage.usage" }), true);
  assert.equal(isAllowedDuringExit({ type: "storage.gc" }), false);
  const event = {
    type: "app.exit-requested",
    sessionId: "session-a",
    sequence: 12,
    ownership: "owned",
    canStop: true,
  };
  const accepted = readNewExitConfirmationEvent(event, null);
  assert.deepEqual(accepted, {
    confirmation: { ownership: "owned", canStop: true },
    cursor: { sessionId: "session-a", sequence: 12 },
  });
  assert.equal(
    readNewExitConfirmationEvent(event, accepted.cursor),
    null,
    "same event cannot reopen a cancelled confirmation",
  );
  assert.ok(
    readNewExitConfirmationEvent(
      { ...event, sessionId: "session-b", sequence: 1 },
      accepted.cursor,
    ),
    "a new session may issue its own exit request",
  );
});

test("exit preparation keeps waiting visible, validates native choice, and can retry after error", async () => {
  const pending = deferred();
  const scheduled = [];
  const cancelledTimers = [];
  const events = [];
  const task = runExitPreparationRequest({
    execute: () => pending.promise,
    stopOwned: true,
    onStillWaiting: () => events.push("waiting"),
    onReady: () => events.push("ready"),
    onError: (error) => events.push(["error", error.code]),
    onSettled: () => events.push("settled"),
    schedule: (callback, delay) => {
      scheduled.push({ callback, delay });
      return 23;
    },
    cancel: (timer) => cancelledTimers.push(timer),
  });
  assert.equal(scheduled[0].delay, EXIT_WAIT_NOTICE_MS);
  scheduled[0].callback();
  pending.resolve({ kind: "exit-ready", stopOwned: false });
  await task;
  assert.deepEqual(events, [
    "waiting",
    ["error", "invalid_response"],
    "settled",
  ]);
  assert.deepEqual(cancelledTimers, [23]);

  const retryEvents = [];
  await runExitPreparationRequest({
    execute: async () => ({ kind: "exit-ready", stopOwned: false }),
    stopOwned: false,
    onStillWaiting: () => retryEvents.push("waiting"),
    onReady: () => retryEvents.push("ready"),
    onError: (error) => retryEvents.push(["error", error.code]),
    onSettled: () => retryEvents.push("settled"),
    schedule: () => 24,
    cancel: () => undefined,
  });
  assert.deepEqual(retryEvents, ["ready", "settled"]);
});

const pluginSchema = {
  type: "object",
  properties: {
    label: { type: "string", default: "not-used-for-saved-config" },
    enabled: { type: "boolean", default: true },
  },
  required: ["label", "enabled"],
  additionalProperties: false,
};

const pluginSettingsGetReceipt = (overrides = {}) => ({
  kind: "plugin-settings",
  pluginId: "org.example.plugin",
  contributionId: "org.example.plugin.preferences",
  ownerVersion: "2.4.0",
  revision: 7,
  savedVersion: "2.4.0",
  schema: pluginSchema,
  value: { label: "saved-label", enabled: false },
  valid: true,
  schemaMatches: true,
  restartRequired: false,
  applyState: "stopped",
  ...overrides,
});

test("plugin settings get uses an explicit instant request and rejects unsafe or mismatched values", async () => {
  let captured;
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      captured = args.request;
      return pluginSettingsGetReceipt();
    },
    listen: async () => () => undefined,
  });
  const loaded = await provider.getPluginSettings({
    pluginId: "org.example.plugin",
    contributionId: "org.example.plugin.preferences",
  });
  assert.deepEqual(captured, {
    type: "plugin.settings.get",
    pluginId: "org.example.plugin",
    contributionId: "org.example.plugin.preferences",
  });
  assert.equal(loaded.revision, 7);
  assert.equal(loaded.schemaMatches, true);
  assert.equal(
    isPluginSettingsResponse(
      pluginSettingsGetReceipt({ pluginId: "org.other.plugin" }),
      "org.example.plugin",
      "org.example.plugin.preferences",
    ),
    false,
  );
  assert.equal(
    isPluginSettingsResponse(
      pluginSettingsGetReceipt({
        schema: {
          ...pluginSchema,
          properties: {
            ...pluginSchema.properties,
            token: { type: "string", writeOnly: true },
          },
        },
      }),
      "org.example.plugin",
      "org.example.plugin.preferences",
    ),
    false,
  );
  assert.equal(
    isPluginSettingsResponse(
      pluginSettingsGetReceipt({ schema: { ...pluginSchema, extra: true } }),
      "org.example.plugin",
      "org.example.plugin.preferences",
    ),
    true,
  );
  assert.equal(
    isPluginSettingsResponse(
      { ...pluginSettingsGetReceipt(), unexpected: true },
      "org.example.plugin",
      "org.example.plugin.preferences",
    ),
    false,
  );
  await assert.rejects(
    () =>
      new TauriHubProvider({
        invoke: async () =>
          pluginSettingsGetReceipt({ contributionId: "org.other.settings" }),
        listen: async () => () => undefined,
      }).getPluginSettings({
        pluginId: "org.example.plugin",
        contributionId: "org.example.plugin.preferences",
      }),
    (error) => error.code === "invalid_response",
  );
});

test("plugin settings write sends full CAS schema/value once and excludes values from operation state", async () => {
  const operationId = "54c5607a-06bd-4cd7-9f69-cf49e1a646ef";
  const loaded = pluginSettingsGetReceipt();
  const sentinel = "ordinary-value-canary";
  const operation = prepareHubOperation(
    pluginSettingsSetOperation(loaded.pluginId, loaded.contributionId, loaded, {
      label: sentinel,
      enabled: true,
    }),
    () => operationId,
  );
  let captured;
  let executeCount = 0;
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      captured = args.request;
      executeCount += 1;
      return {
        kind: "accepted",
        operationId,
        invocationId: null,
        status: "accepted",
        cancellable: false,
        cancelReason: "transaction-not-cancellable",
      };
    },
    listen: async () => () => undefined,
  });
  let store = emptyOperationStore();
  const registered = registerOperationSubmission(store, operation);
  assert.equal(registered.accepted, true);
  store = registered.store;
  const duplicate = registerOperationSubmission(store, {
    ...operation,
    operationId: "54c5607a-06bd-4cd7-9f69-cf49e1a646f1",
  });
  assert.equal(duplicate.accepted, false);
  assert.equal(
    registerOperationSubmission(store, {
      ...operation,
      operationId: "54c5607a-06bd-4cd7-9f69-cf49e1a646f2",
      contributionId: "org.example.plugin.other",
    }).accepted,
    true,
  );
  const receipt = await provider.execute(operation);
  assert.deepEqual(receipt, {
    kind: "accepted",
    operationId,
    invocationId: null,
    status: "accepted",
    cancellable: false,
    cancelReason: "transaction-not-cancellable",
  });
  assert.deepEqual(captured, {
    type: "plugin.settings.set",
    operationId,
    pluginId: loaded.pluginId,
    contributionId: loaded.contributionId,
    settings: {
      ownerVersion: loaded.ownerVersion,
      expectedRevision: loaded.revision,
      expectedSchema: loaded.schema,
      value: { label: sentinel, enabled: true },
    },
  });
  store = applyReceipt(store, receipt, operation);
  assert.equal(store.byId[operationId].status, "accepted");
  assert.equal(JSON.stringify(store).includes(sentinel), false);
  assert.equal(executeCount, 1);
  const completed = applyHubEvent(
    store,
    event("operation.completed", 1, {
      operationId,
      invocationId: null,
      output: {
        kind: "plugin-settings-updated",
        pluginId: loaded.pluginId,
        contributionId: loaded.contributionId,
        ownerVersion: loaded.ownerVersion,
        revision: loaded.revision + 1,
        restartRequired: true,
        applyState: "restart-required",
      },
    }),
  ).store;
  assert.equal(completed.byId[operationId].status, "completed");
  assert.equal(JSON.stringify(completed).includes(sentinel), false);
  assert.equal(findPendingOperationForTarget(completed, operation), undefined);
  assert.equal(
    registerOperationSubmission(completed, operation).accepted,
    true,
  );
});

test("plugin settings unknown, timeout, and CAS conflicts require an explicit read before resubmission", async () => {
  const activity = {
    operationId: "54c5607a-06bd-4cd7-9f69-cf49e1a646ef",
    invocationId: null,
    toolId: "org.example.plugin",
    type: "plugin.settings.set",
    status: "unknown",
    phase: "unknown",
    cancellable: false,
    cancelReason: null,
    startedAt: "2026-11-15T00:00:00.000Z",
    finishedAt: "2026-11-15T00:00:01.000Z",
    logs: [],
    truncated: false,
    dropped: 0,
    submitting: false,
    targetKey:
      "plugin.settings.set:org.example.plugin:org.example.plugin.preferences",
  };
  assert.equal(pluginSettingsNeedsExplicitRead(activity), true);
  assert.equal(
    pluginSettingsNeedsExplicitRead({
      ...activity,
      status: "failed",
      error: { code: "conflict", message: "revision changed" },
    }),
    true,
  );
  assert.equal(
    pluginSettingsNeedsExplicitRead({
      ...activity,
      status: "failed",
      error: { code: "invalid_input", message: "schema changed" },
    }),
    true,
  );
  assert.equal(
    pluginSettingsNeedsExplicitRead({
      ...activity,
      status: "failed",
      error: { code: "permission", message: "denied" },
    }),
    false,
  );
  for (const code of [
    "offline",
    "timeout",
    "invalid_response",
    "storage_error",
  ]) {
    assert.equal(
      pluginSettingsNeedsExplicitRead({
        ...activity,
        status: "failed",
        error: { code, message: "unconfirmed" },
      }),
      true,
      code,
    );
  }
  let executeCount = 0;
  let getCount = 0;
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      if (args.request.type === "plugin.settings.get") {
        getCount += 1;
        return pluginSettingsGetReceipt();
      }
      executeCount += 1;
      throw { code: "timeout", message: "outcome unknown" };
    },
    listen: async () => () => undefined,
  });
  const submit = pluginSettingsSetOperation(
    "org.example.plugin",
    "org.example.plugin.preferences",
    pluginSettingsGetReceipt(),
    { label: "pending-value", enabled: true },
  );
  let failureCount = 0;
  await runOperationRequest({
    execute: () => provider.execute(submit),
    refresh: async () => undefined,
    onReceipt: () => assert.fail("unexpected accepted receipt"),
    onExecuteFailure: () => failureCount++,
    onRefreshFailure: () => assert.fail("unexpected refresh failure"),
  });
  assert.equal(executeCount, 1);
  assert.equal(failureCount, 1);
  assert.equal(getCount, 0);
  await provider.getPluginSettings({
    pluginId: "org.example.plugin",
    contributionId: "org.example.plugin.preferences",
  });
  assert.equal(getCount, 1);
  assert.equal(executeCount, 1);
});

test("plugin snapshot exposes contribution labels only and keeps missing descriptors unknown", () => {
  const wire = {
    status: "connected",
    sessionId: "session-plugin-settings",
    sequence: 1,
    connectedTools: [],
    tools: [],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [
      {
        id: "org.example.plugin",
        name: "Example",
        description: "Example plugin",
        version: "2.4.0",
        state: "enabled",
        extension: "native",
        runtimeState: "running",
        settingsContributions: [
          { id: "org.example.plugin.preferences", title: "Preferences" },
        ],
        settingsError: null,
      },
    ],
    settings: {
      status: "connected",
      capabilities: ["plugin.settings.get", "plugin.settings.set"],
      installSources: [],
    },
  };
  const mapped = mapDesktopSnapshot(wire);
  assert.deepEqual(mapped.plugins[0].settingsContributions, [
    { id: "org.example.plugin.preferences", title: "Preferences" },
  ]);
  assert.equal(mapped.plugins[0].settingsError, null);
  assert.equal("schema" in mapped.plugins[0], false);
  assert.equal("value" in mapped.plugins[0], false);
  const legacy = mapDesktopSnapshot({
    ...wire,
    plugins: [
      {
        ...wire.plugins[0],
        settingsContributions: undefined,
        settingsError: undefined,
      },
    ],
  });
  assert.equal(legacy.plugins[0].settingsContributions, undefined);
});

test("plugin settings panel stays closed and disabled without native settings capabilities", () => {
  const markup = renderToStaticMarkup(
    createElement(PluginSettingsPanel, {
      plugin: {
        id: "org.example.plugin",
        name: "Example",
        description: { zh: "示例", en: "Example" },
        version: "2.4.0",
        state: "enabled",
        extension: "native",
        settingsContributions: [
          { id: "org.example.plugin.preferences", title: "Preferences" },
        ],
      },
      provider: {
        source: "desktop",
        getSnapshot: async () => snapshot(),
        execute: async () => ({ kind: "refreshed" }),
      },
      operationStore: emptyOperationStore(),
      canGet: false,
      canSet: false,
      onAttempt: () => undefined,
      t: (key) => key,
      language: "en",
    }),
  );
  assert.match(markup, /disabled/);
  assert.match(markup, /pluginSettingsCapabilityMissing/);
  assert.doesNotMatch(markup, /<form/);
  assert.doesNotMatch(markup, /pluginSettings-value-canary/);
});

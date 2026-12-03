import assert from "node:assert/strict";
import test from "node:test";
import {
  isHubExecuteReceipt,
  isHubUiEvent,
  mapDesktopSnapshot,
  operationArgs,
} from "../src/data/desktop-contract.ts";
import {
  LanguagePreferenceController,
  applyCurrentLanguageEvent,
  runLanguageSaveRequest,
} from "../src/data/language-preference.ts";
import {
  applyHubEvent,
  emptyOperationStore,
} from "../src/data/operation-state.ts";
import { TauriHubProvider } from "../src/data/tauri-provider.ts";

const snapshotWire = (language, sequence = 1, languageError = null) => ({
  status: "connected",
  sessionId: "desktop-session",
  sequence,
  connectedTools: [],
  tools: [],
  calls: [],
  activeCalls: [],
  operations: [],
  plugins: [],
  settings: {
    status: "connected",
    language,
    languageError,
    capabilities: ["settings.set-language"],
    installSources: [],
  },
});

test("language capability uses an exact immediate request and does not create an operation ID", async () => {
  const request = { type: "settings.set-language", language: "en" };
  assert.deepEqual(operationArgs(request), { request });
  assert.throws(
    () => operationArgs({ ...request, operationId: "invented" }),
    /only language zh or en/,
  );
  assert.throws(
    () => operationArgs({ type: "settings.set-language", language: "fr" }),
    /only language zh or en/,
  );
  const receipt = {
    kind: "language-updated",
    language: "en",
    restartRequired: false,
  };
  assert.equal(isHubExecuteReceipt(receipt), true);
  assert.equal(
    isHubExecuteReceipt({ ...receipt, restartRequired: true }),
    false,
  );

  const sent = [];
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      sent.push(args);
      return receipt;
    },
    listen: async () => () => {},
  });
  assert.deepEqual(await provider.execute(request), receipt);
  assert.deepEqual(sent, [{ request }]);
});

test("native language snapshot keeps null and storage failure distinct without inventing a saved fallback", () => {
  const absent = mapDesktopSnapshot(snapshotWire(null));
  assert.equal(absent.settings.language, null);
  assert.equal(absent.settings.languageError, undefined);
  const error = mapDesktopSnapshot(
    snapshotWire(null, 2, { code: "storage_error", message: "read failed" }),
  );
  assert.equal(error.settings.language, null);
  assert.deepEqual(error.settings.languageError, {
    code: "storage_error",
    message: "read failed",
  });
  assert.throws(() =>
    mapDesktopSnapshot(
      snapshotWire(null, 3, { code: "permission", message: "read failed" }),
    ),
  );
  const controller = new LanguagePreferenceController("native", "zh");
  const fallback = controller.applySnapshot({
    sessionId: "desktop-session",
    sequence: 2,
    language: null,
    languageError: { code: "storage_error", message: "read failed" },
  });
  assert.equal(fallback.selected, "zh");
  assert.equal(fallback.persisted, null);
  assert.equal(fallback.dirty, false);
  assert.equal(controller.beginSave("desktop-session", 2), undefined);
  controller.select("en");
  assert.ok(controller.beginSave("desktop-session", 2));
});

test("language-changed advances only its real session sequence and cannot regress to an older event", () => {
  const controller = new LanguagePreferenceController("native", "zh");
  controller.applySnapshot({
    sessionId: "desktop-session",
    sequence: 5,
    language: "zh",
  });
  const event = {
    type: "settings.language-changed",
    sessionId: "desktop-session",
    sequence: 6,
    language: "en",
  };
  assert.equal(isHubUiEvent(event), true);
  const applied = applyHubEvent(emptyOperationStore(), event);
  assert.equal(applied.store.sequence, 6);
  const changed = controller.applyLanguageEvent(event);
  assert.equal(changed.selected, "en");
  assert.equal(changed.persisted, "en");
  const stale = controller.applyLanguageEvent({
    ...event,
    sequence: 5,
    language: "zh",
  });
  assert.equal(stale.selected, "en");
  assert.equal(stale.persisted, "en");
});

test("App language event path requires the authoritative snapshot session and sequence", () => {
  const controller = new LanguagePreferenceController("native", "zh");
  const snapshot = { sessionId: "session-B", sequence: 10 };
  controller.applySnapshot({ ...snapshot, language: "en" });
  const newSessionEvent = {
    type: "settings.language-changed",
    sessionId: "session-B",
    sequence: 11,
    language: "en",
  };
  const newSessionResult = applyHubEvent(
    { sessionId: "session-A", sequence: 20, byId: {} },
    newSessionEvent,
  );
  assert.equal(newSessionResult.newSession, true);
  assert.equal(
    applyCurrentLanguageEvent(
      controller,
      newSessionEvent,
      newSessionResult,
      snapshot,
    ),
    null,
  );
  const staleCurrentSessionEvent = {
    ...newSessionEvent,
    sessionId: "session-B",
    sequence: 2,
  };
  const staleResult = applyHubEvent(
    { sessionId: "session-B", sequence: 10, byId: {} },
    staleCurrentSessionEvent,
  );
  assert.equal(staleResult.duplicate, true);
  assert.equal(
    applyCurrentLanguageEvent(
      controller,
      staleCurrentSessionEvent,
      staleResult,
      snapshot,
    ),
    null,
  );
  assert.equal(controller.state.selected, "en");
  assert.equal(controller.state.persisted, "en");
});

test("deferred language save keeps the newer draft, and receipt or stale snapshot cannot overwrite it", () => {
  const controller = new LanguagePreferenceController("native", "zh");
  controller.applySnapshot({
    sessionId: "desktop-session",
    sequence: 10,
    language: "zh",
  });
  controller.select("en");
  const token = controller.beginSave("desktop-session", 10);
  assert.ok(token);
  controller.select("zh");
  const afterEvent = controller.applyLanguageEvent({
    sessionId: "desktop-session",
    sequence: 11,
    language: "en",
  });
  assert.equal(afterEvent.selected, "zh");
  assert.equal(afterEvent.persisted, "en");
  assert.equal(afterEvent.dirty, true);
  controller.acceptReceipt(token, "en", "desktop-session");
  const stale = controller.applySnapshot({
    sessionId: "desktop-session",
    sequence: 10,
    language: "zh",
  });
  assert.equal(stale.selected, "zh");
  assert.equal(stale.persisted, "en");
  assert.equal(stale.dirty, true);
});

test("receipt-first save is not rolled back by a late older snapshot and matching event confirms it", () => {
  const controller = new LanguagePreferenceController("native", "zh");
  controller.applySnapshot({
    sessionId: "desktop-session",
    sequence: 20,
    language: "zh",
  });
  controller.select("en");
  const token = controller.beginSave("desktop-session", 20);
  assert.ok(token);
  const receipt = controller.acceptReceipt(token, "en", "desktop-session");
  assert.equal(receipt.persisted, "en");
  const stale = controller.applySnapshot({
    sessionId: "desktop-session",
    sequence: 19,
    language: "zh",
  });
  assert.equal(stale.selected, "en");
  assert.equal(stale.persisted, "en");
  const event = controller.applyLanguageEvent({
    sessionId: "desktop-session",
    sequence: 21,
    language: "en",
  });
  assert.equal(event.status, "saved");
  assert.equal(event.persisted, "en");
});

test("production save coordinator blocks a second click while deferred and preserves event-before-receipt authority", async () => {
  const controller = new LanguagePreferenceController("native", "zh");
  controller.applySnapshot({
    sessionId: "desktop-session",
    sequence: 30,
    language: "zh",
  });
  controller.select("en");
  let resolveReceipt;
  let sends = 0;
  const execute = () => {
    sends++;
    return new Promise((resolve) => {
      resolveReceipt = resolve;
    });
  };
  const input = {
    controller,
    sessionId: "desktop-session",
    sequence: 30,
    getSessionId: () => "desktop-session",
    execute,
  };
  const first = runLanguageSaveRequest(input);
  assert.equal(controller.state.pending, true);
  const second = await runLanguageSaveRequest(input);
  assert.equal(second.kind, "blocked");
  assert.equal(sends, 1);
  const eventState = controller.applyLanguageEvent({
    sessionId: "desktop-session",
    sequence: 31,
    language: "en",
  });
  assert.equal(eventState.status, "saved");
  resolveReceipt({
    kind: "language-updated",
    language: "en",
    restartRequired: false,
  });
  const result = await first;
  assert.equal(result.kind, "saved");
  assert.equal(result.state.persisted, "en");
  assert.equal(result.state.pending, false);
  assert.equal(sends, 1);
});

test("an event confirming a different stored language keeps a late target receipt unknown", async () => {
  const controller = new LanguagePreferenceController("native", "zh");
  controller.applySnapshot({
    sessionId: "desktop-session",
    sequence: 40,
    language: "zh",
  });
  controller.select("en");
  let resolveReceipt;
  const pending = runLanguageSaveRequest({
    controller,
    sessionId: "desktop-session",
    sequence: 40,
    getSessionId: () => "desktop-session",
    execute: () =>
      new Promise((resolve) => {
        resolveReceipt = resolve;
      }),
  });
  controller.applyLanguageEvent({
    sessionId: "desktop-session",
    sequence: 41,
    language: "zh",
  });
  resolveReceipt({
    kind: "language-updated",
    language: "en",
    restartRequired: false,
  });
  const result = await pending;
  assert.equal(result.kind, "unknown");
  assert.equal(result.state.persisted, "zh");
  assert.equal(result.state.status, "unknown");
});

test("unknown language writes require an explicit read before retry and compare the stored result", () => {
  const controller = new LanguagePreferenceController("native", "zh");
  controller.applySnapshot({
    sessionId: "desktop-session",
    sequence: 1,
    language: "zh",
  });
  controller.select("en");
  const token = controller.beginSave("desktop-session", 1);
  assert.ok(token);
  const unknown = controller.fail(token, "timeout", true);
  assert.equal(unknown.status, "unknown");
  assert.equal(controller.beginSave("desktop-session", 1), undefined);
  assert.equal(
    controller.applySnapshot({
      sessionId: "desktop-session",
      sequence: 2,
      language: "zh",
    }).status,
    "unknown",
  );
  const resolvedMismatch = controller.applySnapshot({
    sessionId: "desktop-session",
    sequence: 2,
    language: "zh",
    explicitConfirmation: true,
  });
  assert.equal(resolvedMismatch.status, "idle");
  assert.equal(resolvedMismatch.dirty, true);
  const retry = controller.beginSave("desktop-session", 2);
  assert.ok(retry);
  controller.fail(retry, "storage_error", false);
  assert.equal(controller.state.status, "failed");
});

test("a successful explicit query in a new session resolves an old unknown write without losing its draft", () => {
  const controller = new LanguagePreferenceController("native", "zh");
  controller.applySnapshot({
    sessionId: "session-A",
    sequence: 1,
    language: "zh",
  });
  controller.select("en");
  const token = controller.beginSave("session-A", 1);
  assert.ok(token);
  controller.fail(token, "timeout", true);
  controller.applySnapshot({
    sessionId: "session-B",
    sequence: 1,
    language: "zh",
  });
  assert.equal(controller.state.status, "unknown");
  assert.equal(controller.beginSave("session-B", 1), undefined);
  const failedConfirmation = controller.applySnapshot({
    sessionId: "session-B",
    sequence: 2,
    language: null,
    languageError: { code: "storage_error", message: "read failed" },
    explicitConfirmation: true,
  });
  assert.equal(failedConfirmation.status, "unknown");
  assert.equal(controller.beginSave("session-B", 2), undefined);
  const resolved = controller.applySnapshot({
    sessionId: "session-B",
    sequence: 3,
    language: "zh",
    explicitConfirmation: true,
  });
  assert.equal(resolved.status, "idle");
  assert.equal(resolved.selected, "en");
  assert.equal(resolved.persisted, "zh");
  assert.equal(resolved.dirty, true);
  const retry = controller.beginSave("session-B", 3);
  assert.ok(retry);
  controller.acceptReceipt(token, "en", "session-A");
  assert.equal(controller.state.pending, true);
  assert.equal(controller.state.persisted, "zh");
  const oldEvent = controller.applyLanguageEvent({
    sessionId: "session-A",
    sequence: 100,
    language: "zh",
  });
  assert.equal(oldEvent.persisted, "zh");
});

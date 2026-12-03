import type {
  HubExecuteReceipt,
  HubOperation,
  HubOperationRecord,
  HubSnapshot,
  HubUiEvent,
  OperationPhase,
  OperationStatus,
} from "./model.js";

type OperationReceipt = Extract<
  HubExecuteReceipt,
  { kind: "accepted" | "cancel-requested" | "terminal" | "logs" }
>;

export interface OperationActivity {
  operationId: string;
  invocationId: string | null;
  toolId: string | null;
  type: HubOperation["type"];
  status: OperationStatus;
  phase: OperationPhase;
  cancellable: boolean;
  cancelReason: string | null;
  startedAt: string;
  finishedAt: string | null;
  sequence?: number;
  sessionId?: string;
  progress?: number;
  message?: string;
  logs: Array<{ level: string; message: string }>;
  truncated: boolean;
  dropped: number;
  output?: unknown;
  error?: HubOperationRecord["error"];
  submitting: boolean;
  targetKey?: string;
}

export interface OperationStore {
  sessionId?: string;
  sequence: number;
  byId: Record<string, OperationActivity>;
}

export interface EventApplyResult {
  store: OperationStore;
  duplicate: boolean;
  gap: boolean;
  newSession: boolean;
}

export function shouldCommitSnapshot(
  current: HubSnapshot,
  incoming: HubSnapshot,
  committedRequestId: number,
  requestId: number,
  observedSessionId?: string,
  observedSequence = 0,
): boolean {
  if (requestId < committedRequestId) return false;
  if (
    incoming.sessionId === current.sessionId &&
    incoming.sequence < current.sequence
  )
    return false;
  if (
    observedSessionId === incoming.sessionId &&
    incoming.sequence < observedSequence
  )
    return false;
  return true;
}

export function eventRequiresSnapshotRefresh(
  event: HubUiEvent,
  applied: EventApplyResult,
): boolean {
  if (applied.duplicate) return false;
  return (
    applied.gap ||
    applied.newSession ||
    event.type === "snapshot.changed" ||
    event.type === "tool.update-checked" ||
    event.type === "tool.updates-invalidated" ||
    event.type === "catalog.refreshed" ||
    event.type === "operation.completed" ||
    event.type === "operation.failed" ||
    event.type === "operation.cancelled"
  );
}

export function replayBootstrapEvents(
  store: OperationStore,
  events: HubUiEvent[],
): { store: OperationStore; shouldRefreshSnapshot: boolean } {
  let nextStore = store;
  let shouldRefreshSnapshot = false;
  for (const event of events) {
    const applied = applyHubEvent(nextStore, event);
    nextStore = applied.store;
    shouldRefreshSnapshot ||= eventRequiresSnapshotRefresh(event, applied);
  }
  return { store: nextStore, shouldRefreshSnapshot };
}

const terminalStatuses = new Set<OperationStatus>([
  "completed",
  "failed",
  "cancelled",
]);

export function emptyOperationStore(): OperationStore {
  return { sequence: 0, byId: {} };
}

export function operationIdForRequest(
  operation: HubOperation,
): string | undefined {
  if ("operationId" in operation) return operation.operationId;
  if ("invocationId" in operation) return operation.invocationId;
  return undefined;
}

export function operationTargetKey(
  operation: HubOperation,
): string | undefined {
  switch (operation.type) {
    case "tool.check-update":
      return "tool.check-update:" + operation.toolId;
    case "tool.start":
      return `tool.start:${operation.toolId}`;
    case "tool.install":
      return operation.source.kind === "local"
        ? `tool.install:local:${operation.source.path.trim().replaceAll("/", "\\").toLocaleLowerCase()}`
        : operation.source.kind === "github"
          ? `tool.install:github:${operation.source.url.trim().replace(/\/+$/, "").toLocaleLowerCase()}@${operation.source.revision?.trim() ?? ""}`
          : `tool.install:catalog:${operation.source.sourceId}:${operation.source.observationId}:${operation.source.toolId}:${operation.source.version}`;
    case "catalog.source.add":
      return `catalog.source.add:${JSON.stringify(operation.source)}`;
    case "catalog.source.remove":
      return `catalog.source.remove:${operation.sourceId}`;
    case "catalog.refresh":
      return `catalog.refresh:${operation.sourceId}`;
    case "catalog.set-preferences":
      return `catalog.set-preferences:${operation.toolId}`;
    case "tool.upgrade":
    case "tool.rollback":
    case "tool.uninstall":
      return `${operation.type}:${operation.toolId}`;
    case "tool.invoke": {
      const separator = operation.capability.lastIndexOf(".");
      const toolId =
        separator > 0
          ? operation.capability.slice(0, separator)
          : operation.capability;
      return `tool.invoke:${toolId}`;
    }
    case "plugin.set-enabled":
      return `plugin.set-enabled:${operation.pluginId}`;
    case "plugin.settings.set":
      return `plugin.settings.set:${operation.pluginId}:${operation.contributionId}`;
    case "storage.gc":
      return "storage.gc";
    case "storage.clear-cache":
      return "storage.clear-cache";
    default:
      return undefined;
  }
}

function activityTargetKey(activity: OperationActivity): string | undefined {
  if (activity.targetKey) return activity.targetKey;
  if (activity.type === "storage.gc") return "storage.gc";
  if (activity.type === "storage.clear-cache") return "storage.clear-cache";
  if (activity.toolId) return `${activity.type}:${activity.toolId}`;
  return undefined;
}

function isPendingActivity(activity: OperationActivity): boolean {
  return (
    activity.submitting ||
    activity.status === "accepted" ||
    activity.status === "running" ||
    activity.status === "cancel-requested"
  );
}

export function findPendingOperationForTarget(
  store: OperationStore,
  operation: HubOperation,
): OperationActivity | undefined {
  const targetKey = operationTargetKey(operation);
  if (!targetKey) return undefined;
  return Object.values(store.byId).find(
    (activity) =>
      activity.type === operation.type &&
      (activityTargetKey(activity) === targetKey ||
        (operation.type === "tool.install" &&
          activityTargetKey(activity) === undefined)) &&
      isPendingActivity(activity),
  );
}

export function beginOperation(
  store: OperationStore,
  operation: HubOperation,
  startedAt = new Date().toISOString(),
): OperationStore {
  const operationId = operationIdForRequest(operation);
  if (
    !operationId ||
    operation.type === "call.cancel" ||
    operation.type === "call.logs"
  )
    return store;
  const activity: OperationActivity = {
    operationId,
    invocationId:
      operation.type === "tool.invoke"
        ? (operation.invocationId ?? null)
        : null,
    toolId:
      operation.type === "tool.invoke"
        ? operation.capability.split(".").slice(0, -1).join(".") || null
        : operation.type === "tool.start" ||
            operation.type === "tool.check-update"
          ? operation.toolId
          : operation.type === "tool.install" ||
              operation.type === "tool.upgrade" ||
              operation.type === "tool.rollback" ||
              operation.type === "tool.uninstall"
            ? operation.type === "tool.install"
              ? null
              : operation.toolId
            : operation.type === "plugin.set-enabled"
              ? operation.pluginId
              : operation.type === "plugin.settings.set"
                ? operation.pluginId
                : null,
    type: operation.type,
    status: "unknown",
    phase: "queued",
    cancellable: false,
    cancelReason: null,
    startedAt,
    finishedAt: null,
    logs: [],
    truncated: false,
    dropped: 0,
    submitting: true,
    targetKey: operationTargetKey(operation),
  };
  return pruneStore({
    ...store,
    byId: { ...store.byId, [operationId]: activity },
  });
}

export function registerOperationSubmission(
  store: OperationStore,
  operation: HubOperation,
): { accepted: boolean; store: OperationStore; pending?: OperationActivity } {
  const pending = findPendingOperationForTarget(store, operation);
  if (pending) return { accepted: false, store, pending };
  return { accepted: true, store: beginOperation(store, operation) };
}

export function failOperationSubmission(
  store: OperationStore,
  operation: HubOperation,
  operationId: string,
  error: {
    code: string;
    message: string;
    cancelled?: boolean;
    unknown?: boolean;
  },
): OperationStore {
  const previous = store.byId[operationId];
  if (
    previous &&
    (terminalStatuses.has(previous.status) ||
      (previous.status === "unknown" && !previous.submitting))
  )
    return store;
  const status = error.cancelled
    ? "cancelled"
    : error.unknown
      ? "unknown"
      : "failed";
  const activity = previous ?? pendingActivity(operation, operationId);
  return {
    ...store,
    byId: {
      ...store.byId,
      [operationId]: {
        ...activity,
        status,
        phase: status,
        cancellable: false,
        submitting: false,
        error: { code: error.code, message: error.message },
      },
    },
  };
}

export function applyReceipt(
  store: OperationStore,
  receipt: HubExecuteReceipt,
  request?: HubOperation,
): OperationStore {
  if (
    receipt.kind === "refreshed" ||
    receipt.kind === "settings-updated" ||
    receipt.kind === "language-updated" ||
    receipt.kind === "folder-open-requested" ||
    receipt.kind === "tool-run-source-updated" ||
    receipt.kind === "exit-confirmation" ||
    receipt.kind === "exit-ready" ||
    receipt.kind === "autostart-status" ||
    receipt.kind === "credential-status" ||
    receipt.kind === "storage-usage" ||
    receipt.kind === "catalog"
  )
    return store;
  const operationId = receipt.operationId;
  const current =
    store.byId[operationId] ??
    (request && operationIdForRequest(request) === operationId
      ? pendingActivity(request, operationId)
      : undefined);
  if (!current) return store;
  const next = mergeReceipt(current, receipt);
  return pruneStore({ ...store, byId: { ...store.byId, [operationId]: next } });
}

export function applyHubEvent(
  store: OperationStore,
  event: HubUiEvent,
): EventApplyResult {
  if (store.sessionId && store.sessionId !== event.sessionId)
    return { store, duplicate: false, gap: false, newSession: true };
  if (event.sequence <= store.sequence)
    return { store, duplicate: true, gap: false, newSession: false };
  const gap = store.sequence > 0 && event.sequence > store.sequence + 1;
  const nextStore = {
    ...store,
    sessionId: event.sessionId,
    sequence: event.sequence,
  };
  if (
    event.type === "snapshot.changed" ||
    event.type === "app.exit-requested" ||
    event.type === "settings.language-changed" ||
    event.type === "tool.updates-invalidated" ||
    event.type === "catalog.refreshed" ||
    !event.operationId
  )
    return { store: nextStore, duplicate: false, gap, newSession: false };

  const current = nextStore.byId[event.operationId];
  if (!current)
    return {
      store: nextStore,
      duplicate: false,
      gap,
      newSession: false,
    };
  const next = mergeEvent(current, event);
  return {
    store: pruneStore({
      ...nextStore,
      byId: { ...nextStore.byId, [event.operationId]: next },
    }),
    duplicate: false,
    gap,
    newSession: false,
  };
}

export function reconcileSnapshot(
  store: OperationStore,
  snapshot: HubSnapshot,
): OperationStore {
  const sessionId = snapshot.sessionId;
  const sequence = snapshot.sequence ?? 0;
  if (!sessionId) return store;
  if (store.sessionId === sessionId && sequence < store.sequence) return store;

  const sessionChanged =
    store.sessionId !== undefined && store.sessionId !== sessionId;
  const byId: Record<string, OperationActivity> = { ...store.byId };
  if (sessionChanged) {
    for (const [id, activity] of Object.entries(byId)) {
      if (!terminalStatuses.has(activity.status))
        byId[id] = {
          ...activity,
          status: "unknown",
          phase: "unknown",
          cancellable: false,
          cancelReason: null,
          submitting: false,
          message: "HUB restarted; this old operation ID cannot be resumed.",
        };
    }
  } else {
    for (const [id, activity] of Object.entries(byId)) {
      if (!terminalStatuses.has(activity.status) && !activity.submitting)
        byId[id] = {
          ...activity,
          status: "unknown",
          phase: "unknown",
          cancellable: false,
          cancelReason: null,
          message:
            "Snapshot does not contain this operation; its outcome is unconfirmed.",
        };
    }
  }

  for (const record of snapshot.operations) {
    const activity = activityFromRecord(record, sessionId, sequence);
    byId[record.operationId] = mergeSnapshotActivity(
      byId[record.operationId],
      activity,
    );
  }
  for (const call of snapshot.activeCalls) {
    const id = call.operationId ?? call.invocationId ?? call.id;
    const existing = byId[id];
    byId[id] = {
      ...(existing ?? {}),
      operationId: id,
      invocationId: call.invocationId ?? call.id,
      toolId: call.tool,
      type: "tool.invoke",
      status:
        call.status === "cancel-requested" ? "cancel-requested" : "running",
      phase: "running",
      cancellable: call.cancellable ?? false,
      cancelReason: null,
      startedAt: call.time,
      finishedAt: null,
      logs: existing?.logs ?? [],
      truncated: existing?.truncated ?? false,
      dropped: existing?.dropped ?? 0,
      submitting: false,
    };
  }
  return pruneStore({ sessionId, sequence, byId });
}

export function markStoreOffline(store: OperationStore): OperationStore {
  const byId = Object.fromEntries(
    Object.entries(store.byId).map(([id, activity]) => [
      id,
      terminalStatuses.has(activity.status)
        ? activity
        : {
            ...activity,
            status: "unknown" as const,
            phase: "unknown" as const,
            cancellable: false,
            submitting: false,
            message: "Connection lost; operation outcome is unconfirmed.",
          },
    ]),
  );
  return { ...store, byId };
}

function pendingActivity(
  operation: HubOperation,
  operationId: string,
): OperationActivity {
  return {
    operationId,
    invocationId:
      operation.type === "tool.invoke"
        ? (operation.invocationId ?? null)
        : null,
    toolId:
      operation.type === "tool.start" || operation.type === "tool.check-update"
        ? operation.toolId
        : null,
    type: operation.type,
    status: "unknown",
    phase: "queued",
    cancellable: false,
    cancelReason: null,
    startedAt: new Date().toISOString(),
    finishedAt: null,
    logs: [],
    truncated: false,
    dropped: 0,
    submitting: true,
    targetKey: operationTargetKey(operation),
  };
}

function mergeReceipt(
  current: OperationActivity,
  receipt: OperationReceipt,
): OperationActivity {
  if (receipt.kind === "logs")
    return {
      ...current,
      logs: receipt.entries,
      truncated: receipt.truncated,
      dropped: receipt.dropped,
      submitting: false,
    };
  if (receipt.kind === "accepted") {
    if (terminalStatuses.has(current.status)) return current;
    return {
      ...current,
      operationId: receipt.operationId,
      invocationId: receipt.invocationId ?? current.invocationId,
      status: "accepted",
      phase: current.phase === "running" ? "running" : "queued",
      cancellable: receipt.cancellable,
      cancelReason: receipt.cancelReason ?? null,
      submitting: false,
    };
  }
  if (receipt.kind === "cancel-requested")
    return {
      ...current,
      status: terminalStatuses.has(current.status)
        ? current.status
        : "cancel-requested",
      phase: terminalStatuses.has(current.status) ? current.phase : "running",
      cancellable: false,
      cancelReason: null,
      submitting: false,
    };
  return mergeTerminal(current, receipt.status, receipt.output, receipt.error);
}

function mergeEvent(
  current: OperationActivity,
  event: Exclude<
    HubUiEvent,
    {
      type:
        | "snapshot.changed"
        | "app.exit-requested"
        | "settings.language-changed"
        | "tool.updates-invalidated"
        | "catalog.refreshed";
    }
  >,
): OperationActivity {
  if (event.type === "tool.update-checked")
    return {
      ...current,
      output: {
        kind: "update-checked",
        toolId: event.toolId,
        installedVersion: event.installedVersion,
        latestVersion: event.latestVersion,
        updateAvailable: event.updateAvailable,
        updateCheck: event.updateCheck,
        cached: event.cached,
        availableCount: event.availableCount,
      },
      sequence: event.sequence,
      sessionId: event.sessionId,
    };
  if (event.type === "operation.accepted")
    return mergeReceipt(current, {
      kind: "accepted",
      operationId: event.operationId,
      invocationId: event.invocationId,
      status: event.status,
      cancellable: event.cancellable,
      cancelReason: event.cancelReason,
    });
  if (event.type === "operation.phase") {
    if (terminalStatuses.has(current.status)) return current;
    return {
      ...current,
      status: event.status,
      phase: event.phase,
      cancellable: event.cancellable,
      cancelReason: event.cancelReason ?? null,
      message: event.message ?? undefined,
      sessionId: event.sessionId,
      sequence: event.sequence,
      submitting: false,
    };
  }
  if (event.type === "operation.progress") {
    if (terminalStatuses.has(current.status)) return current;
    return {
      ...current,
      status:
        current.status === "cancel-requested" ? current.status : "running",
      phase: current.status === "cancel-requested" ? current.phase : "running",
      progress: Math.max(0, Math.min(1, event.progress)),
      message: event.message ?? undefined,
      sessionId: event.sessionId,
      sequence: event.sequence,
      submitting: false,
    };
  }
  if (event.type === "operation.log") {
    if (terminalStatuses.has(current.status)) return current;
    const message = truncateUtf8(event.message, 16 * 1024);
    const logs = [...current.logs, { level: event.level, message }];
    let overflow = Math.max(0, logs.length - 200);
    let bytes = logs.reduce(
      (total, line) => total + utf8Bytes(line.level) + utf8Bytes(line.message),
      0,
    );
    while (overflow < logs.length && bytes > 256 * 1024) {
      bytes -=
        utf8Bytes(logs[overflow].level) + utf8Bytes(logs[overflow].message);
      overflow += 1;
    }
    return {
      ...current,
      status:
        current.status === "cancel-requested" ? current.status : "running",
      phase: current.status === "cancel-requested" ? current.phase : "running",
      logs: overflow ? logs.slice(overflow) : logs,
      truncated:
        current.truncated ||
        event.truncated === true ||
        overflow > 0 ||
        message !== event.message,
      dropped: Math.max(current.dropped + overflow, event.dropped ?? 0),
      message,
      sessionId: event.sessionId,
      sequence: event.sequence,
      submitting: false,
    };
  }
  if (event.type === "operation.completed")
    return mergeTerminal(current, "completed", event.output);
  if (event.type === "operation.failed")
    return mergeTerminal(current, "failed", undefined, event.error);
  return mergeTerminal(current, "cancelled", undefined, event.error);
}

function utf8Bytes(value: string): number {
  return new TextEncoder().encode(value).byteLength;
}

function truncateUtf8(value: string, maxBytes: number): string {
  if (utf8Bytes(value) <= maxBytes) return value;
  let result = "";
  let bytes = 0;
  for (const character of value) {
    const size = utf8Bytes(character);
    if (bytes + size > maxBytes) break;
    result += character;
    bytes += size;
  }
  return result;
}

function mergeTerminal(
  current: OperationActivity,
  status: "completed" | "failed" | "cancelled",
  output?: unknown,
  error?: HubOperationRecord["error"],
): OperationActivity {
  if (terminalStatuses.has(current.status)) return current;
  return {
    ...current,
    status,
    phase: status,
    cancellable: false,
    cancelReason: null,
    finishedAt: new Date().toISOString(),
    output,
    error: error ?? undefined,
    progress: status === "completed" ? 1 : current.progress,
    submitting: false,
  };
}

function activityFromRecord(
  record: HubOperationRecord,
  sessionId: string,
  sequence: number,
): OperationActivity {
  return {
    ...record,
    logs: [],
    truncated: false,
    dropped: 0,
    sequence,
    sessionId,
    submitting: false,
  };
}

function mergeSnapshotActivity(
  current: OperationActivity | undefined,
  incoming: OperationActivity,
): OperationActivity {
  if (!current) return incoming;
  if (
    terminalStatuses.has(current.status) &&
    !terminalStatuses.has(incoming.status)
  )
    return current;
  return {
    ...current,
    ...incoming,
    logs: current.logs,
    truncated: current.truncated,
    dropped: current.dropped,
  };
}

function pruneStore(store: OperationStore): OperationStore {
  const entries = Object.entries(store.byId);
  const terminal = entries
    .filter(([, activity]) => terminalStatuses.has(activity.status))
    .sort(
      ([, left], [, right]) => (left.sequence ?? 0) - (right.sequence ?? 0),
    );
  const expired = new Set(
    terminal.slice(0, Math.max(0, terminal.length - 100)).map(([id]) => id),
  );
  if (!expired.size) return store;
  return {
    ...store,
    byId: Object.fromEntries(entries.filter(([id]) => !expired.has(id))),
  };
}

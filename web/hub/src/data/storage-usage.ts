import type { HubStorageUsage, HubStorageUsageObservation } from "./model.js";

export interface StorageUsageContext {
  provider: object;
  sessionId: string;
  sequence: number;
}

export interface StorageUsageResult {
  context: StorageUsageContext;
  receipt: HubStorageUsage;
}

/** storage.usage 是即时查询；此门只防本前端会话重入，不登记操作或重试。 */
export class StorageUsageCoordinator {
  private nextId = 0;
  private activeId: number | null = null;

  get pending(): boolean {
    return this.activeId !== null;
  }

  run(options: {
    context: StorageUsageContext;
    isCurrent: (context: StorageUsageContext) => boolean;
    execute: () => Promise<HubStorageUsage>;
    onPending: (pending: boolean) => void;
    onReceipt: (result: StorageUsageResult) => void;
    onError: (error: unknown) => void;
  }): boolean {
    if (this.activeId !== null) return false;
    const id = ++this.nextId;
    this.activeId = id;
    options.onPending(true);
    void options
      .execute()
      .then((receipt) => {
        if (this.activeId === id && options.isCurrent(options.context))
          options.onReceipt({ context: options.context, receipt });
      })
      .catch((error: unknown) => {
        if (this.activeId === id && options.isCurrent(options.context))
          options.onError(error);
      })
      .finally(() => {
        if (this.activeId !== id) return;
        this.activeId = null;
        options.onPending(false);
      });
    return true;
  }

  invalidate(): void {
    this.nextId += 1;
    this.activeId = null;
  }
}

export function selectStorageUsageObservation(
  snapshot: HubStorageUsageObservation | undefined,
  result: StorageUsageResult | null,
  current: StorageUsageContext,
  nowMs: number,
): HubStorageUsageObservation | undefined {
  const currentReceipt =
    result &&
    result.context.provider === current.provider &&
    result.context.sessionId === current.sessionId &&
    nowMs >= result.receipt.finishedAtMs
      ? result.receipt
      : undefined;
  const snapshotReceipt =
    snapshot && snapshot.state !== "not-measured" ? snapshot : undefined;
  const latest =
    currentReceipt &&
    (!snapshotReceipt ||
      currentReceipt.finishedAtMs >= snapshotReceipt.finishedAtMs)
      ? currentReceipt
      : snapshotReceipt;
  if (latest)
    return {
      ...latest,
      stale:
        latest.stale ||
        (latest === currentReceipt &&
          result!.context.sequence !== current.sequence) ||
        nowMs - latest.finishedAtMs > 5000,
    };
  return snapshot;
}

/** App effect用的本地TTL计时；不触发网络或原生读取。 */
export function scheduleStorageUsageExpiry(
  observation: HubStorageUsageObservation | undefined,
  nowMs: number,
  onExpire: () => void,
  schedule: (callback: () => void, delayMs: number) => unknown = setTimeout,
  cancel: (handle: unknown) => void = (handle) =>
    clearTimeout(handle as ReturnType<typeof setTimeout>),
): () => void {
  if (!observation || observation.state === "not-measured" || observation.stale)
    return () => {};
  const delay = Math.max(0, observation.finishedAtMs + 5000 - nowMs);
  const handle = schedule(onExpire, delay + 1);
  return () => cancel(handle);
}

import type { HubDataProvider, HubSnapshot, HubUiEvent } from "./model.js";
import {
  eventRequiresSnapshotRefresh,
  type EventApplyResult,
} from "./operation-state.js";

export interface SnapshotLifecycleCallbacks {
  getCurrentSnapshot(): HubSnapshot;
  onSnapshot(snapshot: HubSnapshot, requestId: number): HubSnapshot;
  onEvent(event: HubUiEvent): EventApplyResult;
  onSnapshotError(error: unknown): void;
  onSubscriptionError(error: unknown): void;
  onBootstrapOverflow(dropped: number): void;
}

/** App 使用的真实订阅、初始化、重试与快照刷新生命周期。 */
export class SnapshotLifecycle {
  private active = false;
  private generation = 0;
  private requestId = 0;
  private ready = false;
  private snapshotReady = false;
  private recoverableSnapshotFailure = false;
  private recoveryReadTriggered = false;
  private lastOfflineChange?: string;
  private subscribed = false;
  private subscriptionAttempt?: {
    generation: number;
    promise: Promise<boolean>;
  };
  private unlisten?: () => void;
  private readonly queuedEvents: HubUiEvent[] = [];
  private droppedEvents = 0;
  private refreshPending = false;
  private refreshInFlight = false;
  private readonly provider: HubDataProvider;
  private readonly callbacks: SnapshotLifecycleCallbacks;
  private readonly maxBootstrapEvents: number;

  constructor(
    provider: HubDataProvider,
    callbacks: SnapshotLifecycleCallbacks,
    maxBootstrapEvents = 512,
  ) {
    this.provider = provider;
    this.callbacks = callbacks;
    this.maxBootstrapEvents = Math.max(1, Math.floor(maxBootstrapEvents));
  }

  get hasSubscription(): boolean {
    return this.subscribed;
  }

  async start(): Promise<void> {
    if (this.active) return;
    this.active = true;
    const generation = ++this.generation;
    await this.ensureSubscription(generation);
    if (!this.isActive(generation)) return;

    try {
      await this.refreshFor(generation);
    } catch {
      // 初始化失败仍保留订阅；已到达的事件可触发一次快照恢复读取。
      this.retryQueuedEventAfterReadFailure(generation);
    }
  }

  private ensureSubscription(generation: number): Promise<boolean> {
    if (!this.isActive(generation)) return Promise.resolve(false);
    if (this.subscribed) return Promise.resolve(true);
    if (this.subscriptionAttempt?.generation === generation)
      return this.subscriptionAttempt.promise;
    const subscribe = this.provider.subscribe?.bind(this.provider);
    if (!subscribe) {
      if (this.provider.source === "desktop")
        this.callbacks.onSubscriptionError(
          new Error(
            "The desktop provider does not expose an event subscription.",
          ),
        );
      return Promise.resolve(false);
    }

    const attempt = (async () => {
      try {
        const unlisten = await subscribe((event) =>
          this.receive(event, generation),
        );
        if (!this.isActive(generation)) {
          unlisten();
          return false;
        }
        this.unlisten = unlisten;
        this.subscribed = true;
        this.callbacks.onSubscriptionError(null);
        return true;
      } catch (error) {
        if (this.isActive(generation)) {
          this.subscribed = false;
          this.callbacks.onSubscriptionError(error);
        }
        return false;
      }
    })();
    const record = { generation, promise: attempt };
    this.subscriptionAttempt = record;
    void attempt.finally(() => {
      if (this.subscriptionAttempt === record)
        this.subscriptionAttempt = undefined;
    });
    return attempt;
  }

  async refresh(): Promise<HubSnapshot | undefined> {
    if (!this.active) return undefined;
    const generation = this.generation;
    await this.ensureSubscription(generation);
    if (!this.isActive(generation)) return this.callbacks.getCurrentSnapshot();
    return this.refreshFor(generation);
  }

  stop(): void {
    if (!this.active) return;
    this.active = false;
    this.generation += 1;
    this.ready = false;
    this.snapshotReady = false;
    this.recoverableSnapshotFailure = false;
    this.recoveryReadTriggered = false;
    this.lastOfflineChange = undefined;
    this.subscribed = false;
    this.queuedEvents.length = 0;
    this.droppedEvents = 0;
    this.refreshPending = false;
    this.refreshInFlight = false;
    this.unlisten?.();
    this.unlisten = undefined;
  }

  private async refreshFor(generation: number): Promise<HubSnapshot> {
    const requestId = ++this.requestId;
    let snapshot: HubSnapshot;
    try {
      snapshot = await this.provider.getSnapshot();
    } catch (error) {
      if (!this.isCurrentRequest(generation, requestId))
        return this.callbacks.getCurrentSnapshot();
      this.recoverableSnapshotFailure = hasRetryableSnapshotErrorCode(error);
      this.recoveryReadTriggered = false;
      this.callbacks.onSnapshotError(error);
      throw error;
    }
    if (!this.isCurrentRequest(generation, requestId))
      return this.callbacks.getCurrentSnapshot();
    const currentSnapshot = this.callbacks.onSnapshot(snapshot, requestId);
    this.callbacks.onSnapshotError(null);
    this.snapshotReady = true;
    this.recoverableSnapshotFailure = false;
    this.recoveryReadTriggered = false;
    if (snapshot.status === "connected") this.lastOfflineChange = undefined;
    if (this.subscribed && !this.ready) this.activate();
    return currentSnapshot;
  }

  private activate(): void {
    this.ready = true;
    const queued = this.queuedEvents.splice(0);
    const overflowed = this.droppedEvents;
    this.droppedEvents = 0;
    let shouldRefreshSnapshot = overflowed > 0;
    for (const event of queued) {
      const applied = this.callbacks.onEvent(event);
      shouldRefreshSnapshot ||= this.eventRequiresRefresh(event, applied);
    }
    if (overflowed > 0) this.callbacks.onBootstrapOverflow(overflowed);
    if (shouldRefreshSnapshot) this.scheduleSnapshotRefresh();
  }

  private receive(event: HubUiEvent, generation: number): void {
    if (!this.isActive(generation)) return;
    if (!this.ready) {
      if (this.queuedEvents.length === this.maxBootstrapEvents) {
        this.queuedEvents.shift();
        this.droppedEvents += 1;
      }
      this.queuedEvents.push(event);
      this.retryQueuedEventAfterReadFailure(generation);
      return;
    }
    this.applyEvent(event);
  }

  private applyEvent(event: HubUiEvent): void {
    const applied = this.callbacks.onEvent(event);
    if (this.eventRequiresRefresh(event, applied))
      this.scheduleSnapshotRefresh();
  }

  private eventRequiresRefresh(
    event: HubUiEvent,
    applied: EventApplyResult,
  ): boolean {
    if (eventRequiresSnapshotRefresh(event, applied)) {
      if (
        event.type === "snapshot.changed" &&
        this.callbacks.getCurrentSnapshot().status === "offline"
      )
        this.lastOfflineChange = event.sessionId + ":" + event.sequence;
      return true;
    }
    if (
      event.type !== "snapshot.changed" ||
      this.callbacks.getCurrentSnapshot().status !== "offline"
    )
      return false;
    const eventKey = event.sessionId + ":" + event.sequence;
    if (eventKey === this.lastOfflineChange) return false;
    this.lastOfflineChange = eventKey;
    return true;
  }

  private scheduleSnapshotRefresh(): void {
    this.refreshPending = true;
    if (this.refreshInFlight || !this.active) return;
    this.refreshInFlight = true;
    const generation = this.generation;
    void (async () => {
      try {
        while (this.isActive(generation) && this.refreshPending) {
          this.refreshPending = false;
          try {
            await this.refreshFor(generation);
          } catch {
            // 错误已经按请求代际送给界面；不在失败时自行循环重试。
          }
        }
      } finally {
        if (this.isActive(generation)) {
          this.refreshInFlight = false;
          if (this.refreshPending) this.scheduleSnapshotRefresh();
        }
      }
    })();
  }

  private retryQueuedEventAfterReadFailure(generation: number): void {
    if (
      !this.isActive(generation) ||
      !this.subscribed ||
      this.queuedEvents.length === 0 ||
      !this.recoverableSnapshotFailure ||
      this.recoveryReadTriggered
    )
      return;
    this.recoveryReadTriggered = true;
    this.scheduleSnapshotRefresh();
  }

  private isActive(generation: number): boolean {
    return this.active && generation === this.generation;
  }

  private isCurrentRequest(generation: number, requestId: number): boolean {
    return this.isActive(generation) && requestId === this.requestId;
  }
}

function hasRetryableSnapshotErrorCode(error: unknown): boolean {
  if (!error || typeof error !== "object") return false;
  const code = (error as { code?: unknown }).code;
  return code === "offline" || code === "timeout";
}

import type {
  HubCatalogItem,
  HubCatalogSource,
  HubOperation,
} from "./model.js";
import type { OperationActivity } from "./operation-state.js";

export interface CatalogWriteContext {
  provider: object;
  sessionId: string;
}

export interface CatalogExplicitReadFence {
  provider: object;
  sessionId: string;
  blockedAtStart: ReadonlyMap<string, number>;
}

/** 未知写只能被其发生后、同一provider/session的成功显式读取解除。 */
export class CatalogUnknownWriteFence {
  private provider?: object;
  private sessionId?: string;
  private generation = 0;
  private blocked = new Map<string, number>();
  private resolved = new Set<string>();

  observe(context: CatalogWriteContext, activities: OperationActivity[]): void {
    this.align(context);
    const unknown = new Set(
      activities
        .filter((activity) => isUnconfirmedCatalogWrite(activity))
        .map((activity) => activity.operationId),
    );
    for (const id of unknown)
      if (!this.resolved.has(id) && !this.blocked.has(id))
        this.blocked.set(id, ++this.generation);
    for (const id of [...this.blocked.keys()])
      if (!unknown.has(id)) {
        this.blocked.delete(id);
        this.resolved.delete(id);
      }
    for (const id of this.resolved)
      if (!unknown.has(id)) this.resolved.delete(id);
  }

  beginExplicitRead(
    context: CatalogWriteContext,
    activities: OperationActivity[],
  ): CatalogExplicitReadFence {
    this.observe(context, activities);
    return {
      provider: context.provider,
      sessionId: context.sessionId,
      blockedAtStart: new Map(this.blocked),
    };
  }

  finishExplicitRead(
    fence: CatalogExplicitReadFence,
    context: CatalogWriteContext,
    activities: OperationActivity[],
    succeeded: boolean,
  ): void {
    if (
      !succeeded ||
      fence.provider !== context.provider ||
      fence.sessionId !== context.sessionId ||
      this.provider !== context.provider ||
      this.sessionId !== context.sessionId
    )
      return;
    this.observe(context, activities);
    for (const [id, generation] of fence.blockedAtStart)
      if (this.blocked.get(id) === generation) {
        this.blocked.delete(id);
        this.resolved.add(id);
      }
  }

  isBlocked(
    context: CatalogWriteContext,
    activities: OperationActivity[],
  ): boolean {
    this.observe(context, activities);
    return this.blocked.size > 0;
  }

  private align(context: CatalogWriteContext): void {
    if (
      this.provider === context.provider &&
      this.sessionId === context.sessionId
    )
      return;
    this.provider = context.provider;
    this.sessionId = context.sessionId;
    this.blocked.clear();
  }
}

function isUnconfirmedCatalogWrite(activity: OperationActivity): boolean {
  return (
    ((activity.targetKey?.startsWith("catalog.") ?? false) ||
      (activity.targetKey?.startsWith("tool.install:catalog:") ?? false)) &&
    activity.status === "unknown" &&
    !activity.submitting
  );
}

export function catalogInstallOperationFor(
  source: HubCatalogSource,
  item: HubCatalogItem,
  canAttempt: (operation: HubOperation) => boolean,
): HubOperation | null {
  if (
    source.status !== "ready" ||
    item.sourceId !== source.sourceId ||
    source.stale ||
    source.observationId !== item.observationId ||
    item.stale ||
    item.platformStatus !== "supported" ||
    !item.installable ||
    item.installed
  )
    return null;
  const operation: HubOperation = {
    type: "tool.install",
    source: {
      kind: "catalog",
      sourceId: item.sourceId,
      observationId: item.observationId,
      toolId: item.toolId,
      version: item.version,
    },
  };
  return canAttempt(operation) ? operation : null;
}

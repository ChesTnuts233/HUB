import type {
  HubDataProvider,
  HubDirectoryEntry,
  HubDirectoryPreferencePatch,
  HubTool,
} from "./model.js";
import type { CatalogPreferences } from "./catalog-preferences.js";

export type DirectoryStamp = {
  sessionId: string;
  revision: number;
  providerKey?: unknown;
};

/** Serializes immediate native writes and fences complete-item receipts against newer snapshots. */
export class DirectoryPreferenceController {
  private queuedWrites = 0;
  private tail: Promise<void> = Promise.resolve();
  private requestId = 0;
  private readonly provider: Required<
    Pick<HubDataProvider, "getDirectory" | "setDirectoryPreferences">
  >;
  private readonly getStamp: () => DirectoryStamp;
  private readonly apply: (items: HubDirectoryEntry[]) => void;

  constructor(options: {
    provider: Required<
      Pick<HubDataProvider, "getDirectory" | "setDirectoryPreferences">
    >;
    getStamp: () => DirectoryStamp;
    apply: (items: HubDirectoryEntry[]) => void;
  }) {
    this.provider = options.provider;
    this.getStamp = options.getStamp;
    this.apply = options.apply;
  }

  setPreference(
    toolId: string,
    preference: HubDirectoryPreferencePatch,
  ): Promise<void> {
    if (this.queuedWrites >= 32)
      return Promise.reject(new Error("Directory preference queue is full."));
    this.queuedWrites++;
    const requestId = ++this.requestId;
    const task = this.tail
      .then(async () => {
        const started = { ...this.getStamp() };
        try {
          const items = await this.provider.setDirectoryPreferences({
            toolId,
            preference,
          });
          if (this.getStamp().sessionId !== started.sessionId) return;
          if (sameStamp(this.getStamp(), started)) {
            this.apply(items);
            return;
          }
          await this.refreshIfCurrent(started, requestId);
        } catch (error) {
          // 即时写入可能已提交但回执丢失；只查询状态，不自动重放写请求。
          await this.refreshIfCurrent(started, requestId).catch(
            () => undefined,
          );
          throw error;
        }
      })
      .finally(() => {
        this.queuedWrites--;
      });
    this.tail = task.then(
      () => undefined,
      () => undefined,
    );
    return task;
  }

  refresh(): Promise<HubDirectoryEntry[]> {
    const requestId = ++this.requestId;
    const task = this.tail.then(async () => {
      const started = { ...this.getStamp() };
      const items = await this.provider.getDirectory();
      const current = this.getStamp();
      if (sameStamp(current, started) && requestId === this.requestId)
        this.apply(items);
      return items;
    });
    this.tail = task.then(
      () => undefined,
      () => undefined,
    );
    return task;
  }

  private async refreshIfCurrent(
    started: DirectoryStamp,
    requestId: number,
  ): Promise<void> {
    const queryStarted = { ...this.getStamp() };
    const items = await this.provider.getDirectory();
    const current = this.getStamp();
    if (
      current.sessionId === started.sessionId &&
      current.providerKey === started.providerKey &&
      sameStamp(current, queryStarted) &&
      requestId === this.requestId
    )
      this.apply(items);
  }
}

export function catalogPreferencesFromTools(
  tools: readonly HubTool[],
): CatalogPreferences {
  const ordered = [...tools].sort(
    (a, b) =>
      Number(b.preference?.pinned ?? false) -
        Number(a.preference?.pinned ?? false) ||
      (a.preference?.order ?? 0) - (b.preference?.order ?? 0) ||
      a.id.localeCompare(b.id),
  );
  return {
    pinnedIds: tools
      .filter((tool) => tool.preference?.pinned)
      .map((tool) => tool.id),
    hiddenIds: tools
      .filter((tool) => tool.preference?.visible === false)
      .map((tool) => tool.id),
    orderedIds: ordered.map((tool) => tool.id),
  };
}

export function applyDirectoryEntries(
  tools: readonly HubTool[],
  items: readonly HubDirectoryEntry[],
): HubTool[] {
  const byId = new Map(items.map((item) => [item.toolId, item]));
  const toolById = new Map(tools.map((tool) => [tool.id, tool]));
  const ordered: HubTool[] = items.flatMap((item) => {
    const tool = toolById.get(item.toolId);
    return tool ? [{ ...tool, preference: { ...item.preference } }] : [];
  });
  const included = new Set(ordered.map((tool) => tool.id));
  for (const tool of tools)
    if (!included.has(tool.id)) {
      const item = byId.get(tool.id);
      ordered.push(
        item ? { ...tool, preference: { ...item.preference } } : tool,
      );
    }
  return ordered;
}

export function buildDirectoryMigrationPlan(
  tools: readonly HubTool[],
  legacy: CatalogPreferences,
): Array<{
  toolId: string;
  preference: HubDirectoryPreferencePatch;
}> {
  const legacyOrder = new Map(
    legacy.orderedIds.map((id, index) => [id, index]),
  );
  return tools
    .filter(
      (tool) =>
        legacy.pinnedIds.includes(tool.id) ||
        legacy.hiddenIds.includes(tool.id) ||
        legacyOrder.has(tool.id),
    )
    .map((tool, index) => ({
      toolId: tool.id,
      preference: {
        pinned: legacy.pinnedIds.includes(tool.id),
        visible: !legacy.hiddenIds.includes(tool.id),
        order: legacyOrder.get(tool.id) ?? index,
      },
    }));
}

export function sameDirectoryPreference(
  left: HubDirectoryEntry["preference"] | undefined,
  right: HubDirectoryPreferencePatch,
): boolean {
  return Boolean(
    left &&
    Object.entries(right).every(
      ([key, value]) =>
        left[key as keyof HubDirectoryEntry["preference"]] === value,
    ),
  );
}

export type DirectoryMovePatch = { toolId: string; order: number };

/** Creates the same per-tool writes used by the catalog move controls. */
export function planDirectoryMove(
  tools: readonly HubTool[],
  toolId: string,
  direction: -1 | 1,
  visibleIds: readonly string[],
): DirectoryMovePatch[] {
  const index = visibleIds.indexOf(toolId);
  const targetId = visibleIds[index + direction];
  const tool = tools.find((item) => item.id === toolId);
  const target = tools.find((item) => item.id === targetId);
  if (!tool || !target || tool.preference?.pinned !== target.preference?.pinned)
    return [];
  if (tools.length > 10_000) return [];
  const group = tools.filter(
    (item) => item.preference?.pinned === tool.preference?.pinned,
  );
  const movingIndex = group.findIndex((item) => item.id === toolId);
  const rest = group.filter((item) => item.id !== toolId);
  const targetIndex = rest.findIndex((item) => item.id === targetId);
  if (movingIndex < 0 || targetIndex < 0) return [];
  const insertionIndex = targetIndex + (direction === 1 ? 1 : 0);
  rest.splice(insertionIndex, 0, tool);
  return rest.flatMap((item, order) =>
    (item.preference?.order ?? 0) === order ? [] : [{ toolId: item.id, order }],
  );
}

/** Writes a non-atomic move plan in order and stops at the first uncertain result. */
export async function persistDirectoryMove(
  controller: Pick<DirectoryPreferenceController, "setPreference">,
  plan: readonly DirectoryMovePatch[],
): Promise<void> {
  for (const item of plan)
    await controller.setPreference(item.toolId, { order: item.order });
}

export type DirectoryDragPatch = {
  toolId: string;
  preference: HubDirectoryPreferencePatch;
};

/** 拖动工具卡片放置到目标位置后，返回乐观重排后的工具数组。 */
export function reorderToolsByDrag(
  tools: readonly HubTool[],
  fromId: string,
  toId: string,
): HubTool[] {
  if (fromId === toId || tools.length > 10_000) return [...tools];
  const fromIndex = tools.findIndex((item) => item.id === fromId);
  const toIndex = tools.findIndex((item) => item.id === toId);
  if (fromIndex < 0 || toIndex < 0) return [...tools];
  const next = [...tools];
  const [moved] = next.splice(fromIndex, 1);
  next.splice(toIndex, 0, moved);
  return next.map((item, order) => ({
    ...item,
    preference: { pinned: false, visible: true, order },
  }));
}

/** 根据拖拽前后的列表生成最小化的目录顺序持久化计划。 */
export function planDirectoryDragReorder(
  tools: readonly HubTool[],
  fromId: string,
  toId: string,
): DirectoryDragPatch[] {
  if (fromId === toId || tools.length > 10_000) return [];
  const fromIndex = tools.findIndex((item) => item.id === fromId);
  const toIndex = tools.findIndex((item) => item.id === toId);
  if (fromIndex < 0 || toIndex < 0) return [];
  const reordered = [...tools];
  const [moved] = reordered.splice(fromIndex, 1);
  reordered.splice(toIndex, 0, moved);
  return reordered.flatMap((item, order) => {
    const prev = item.preference;
    const unchanged =
      prev?.order === order && prev.pinned === false && prev.visible === true;
    return unchanged
      ? []
      : [
          {
            toolId: item.id,
            preference: { pinned: false, visible: true, order },
          },
        ];
  });
}

export async function persistDirectoryDragReorder(
  controller: Pick<DirectoryPreferenceController, "setPreference">,
  plan: readonly DirectoryDragPatch[],
): Promise<void> {
  for (const item of plan)
    await controller.setPreference(item.toolId, item.preference);
}

function sameStamp(left: DirectoryStamp, right: DirectoryStamp): boolean {
  return (
    left.sessionId === right.sessionId &&
    left.revision === right.revision &&
    left.providerKey === right.providerKey
  );
}

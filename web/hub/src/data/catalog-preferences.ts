export type CatalogPreferences = {
  pinnedIds: string[];
  hiddenIds: string[];
  orderedIds: string[];
};

export type CatalogPreferenceStorage = Pick<Storage, "getItem" | "setItem">;
export type CatalogView = "all" | "pinned" | "hidden";

const key = "hub-catalog-preferences-v1";
const empty: CatalogPreferences = {
  pinnedIds: [],
  hiddenIds: [],
  orderedIds: [],
};

export function readCatalogPreferences(
  storage: CatalogPreferenceStorage,
): CatalogPreferences {
  try {
    const encoded = storage.getItem(key);
    if (!encoded) return { ...empty };
    const value: unknown = JSON.parse(encoded);
    if (!value || typeof value !== "object") return { ...empty };
    const record = value as Record<string, unknown>;
    return {
      pinnedIds: stringList(record.pinnedIds),
      hiddenIds: stringList(record.hiddenIds),
      orderedIds: stringList(record.orderedIds),
    };
  } catch {
    return { ...empty };
  }
}

export function saveCatalogPreferences(
  storage: CatalogPreferenceStorage,
  preferences: CatalogPreferences,
): boolean {
  try {
    storage.setItem(key, JSON.stringify(normalize(preferences)));
    return true;
  } catch {
    return false;
  }
}

export function setCatalogPreference(
  preferences: CatalogPreferences,
  field: "pinnedIds" | "hiddenIds",
  id: string,
  enabled: boolean,
): CatalogPreferences {
  const values = new Set(preferences[field]);
  if (enabled) values.add(id);
  else values.delete(id);
  return { ...preferences, [field]: [...values] };
}

export function moveCatalogTool(
  preferences: CatalogPreferences,
  visibleIds: string[],
  id: string,
  direction: -1 | 1,
): CatalogPreferences {
  const order = [...preferences.orderedIds];
  for (const visibleId of visibleIds) {
    if (!order.includes(visibleId)) order.push(visibleId);
  }
  const index = order.indexOf(id);
  const target = index + direction;
  if (index < 0 || target < 0 || target >= order.length) return preferences;
  [order[index], order[target]] = [order[target], order[index]];
  return { ...preferences, orderedIds: order };
}

export function reorderCatalogTools(
  preferences: CatalogPreferences,
  allIds: readonly string[],
  fromId: string,
  toId: string,
): CatalogPreferences {
  if (fromId === toId) return preferences;
  const order = [...preferences.orderedIds];
  for (const id of allIds) {
    if (!order.includes(id)) order.push(id);
  }
  const fromIndex = order.indexOf(fromId);
  const toIndex = order.indexOf(toId);
  if (fromIndex < 0 || toIndex < 0) return preferences;
  const [moved] = order.splice(fromIndex, 1);
  order.splice(toIndex, 0, moved);
  return {
    pinnedIds: [],
    hiddenIds: [],
    orderedIds: order,
  };
}

export function orderCatalogTools<T extends { id: string }>(
  tools: T[],
  preferences: CatalogPreferences,
): T[] {
  const order = new Map(preferences.orderedIds.map((id, index) => [id, index]));
  return [...tools].sort((left, right) => {
    const leftPinned = preferences.pinnedIds.includes(left.id) ? 0 : 1;
    const rightPinned = preferences.pinnedIds.includes(right.id) ? 0 : 1;
    if (leftPinned !== rightPinned) return leftPinned - rightPinned;
    const leftOrder = order.get(left.id) ?? Number.MAX_SAFE_INTEGER;
    const rightOrder = order.get(right.id) ?? Number.MAX_SAFE_INTEGER;
    return leftOrder - rightOrder;
  });
}

export function filterCatalogView<T extends { id: string }>(
  tools: T[],
  preferences: CatalogPreferences,
  view: CatalogView,
): T[] {
  if (view === "hidden") {
    return tools.filter((tool) => preferences.hiddenIds.includes(tool.id));
  }
  const visible = tools.filter(
    (tool) => !preferences.hiddenIds.includes(tool.id),
  );
  return view === "pinned"
    ? visible.filter((tool) => preferences.pinnedIds.includes(tool.id))
    : visible;
}

function stringList(value: unknown): string[] {
  if (!Array.isArray(value)) return [];
  return [
    ...new Set(
      value.filter((item): item is string => typeof item === "string"),
    ),
  ];
}

function normalize(value: CatalogPreferences): CatalogPreferences {
  return {
    pinnedIds: stringList(value.pinnedIds),
    hiddenIds: stringList(value.hiddenIds),
    orderedIds: stringList(value.orderedIds),
  };
}

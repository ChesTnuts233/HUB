import type { HubCatalogSource } from "./model.js";

export type CatalogSourceBodyState =
  "not-checked" | "retained" | "error" | "empty" | "items";

/** 来源卡片的状态正文选择；候选显示区仍按DataProvider给出的序呈现。 */
export function catalogSourceBodyState(
  source: HubCatalogSource,
): CatalogSourceBodyState {
  if (source.status === "not-refreshed") return "not-checked";
  if (source.status === "error")
    return source.itemCount > 0 ? "retained" : "error";
  return source.itemCount === 0 ? "empty" : "items";
}

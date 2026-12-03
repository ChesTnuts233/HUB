import type { HubStorageUsageObservation } from "./model.js";

type StorageDescriptionCopyKey =
  "storageHelp" | "storageNotMeasured" | "storagePartial" | "storageStale";

/** 供设置摘要复用选定的当前观察；未知与部分结果不折算为零。 */
export function describeStorageUsage(
  storagePath: string | undefined,
  observation: HubStorageUsageObservation | undefined,
  t: (key: StorageDescriptionCopyKey) => string,
): string {
  if (!storagePath) return t("storageHelp");

  let usage: string;
  if (!observation || observation.state === "not-measured") {
    usage = t("storageNotMeasured");
  } else if (observation.state === "partial") {
    usage = t("storagePartial");
  } else if (observation.usedBytes === null) {
    usage = t("storageNotMeasured");
  } else {
    usage = `${formatBytes(observation.usedBytes)}${
      observation.stale ? ` · ${t("storageStale")}` : ""
    }`;
  }

  return `${storagePath} · ${usage}`;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 ** 2) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
}

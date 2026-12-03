import { Button, Notice } from "@hub/ui";
import type {
  HubStorageKey,
  HubStorageUsageObservation,
} from "./data/model.js";
import type { CopyKey, Language } from "./i18n.js";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 ** 2) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
}

export function StorageUsagePanel({
  observation,
  pending,
  errorTitleText,
  errorText,
  available,
  providerMode,
  language,
  t,
  onRefresh,
}: {
  observation: HubStorageUsageObservation | undefined;
  pending: boolean;
  errorTitleText: string | null;
  errorText: string | null;
  available: boolean;
  providerMode: "loading" | "demo" | "desktop" | "unavailable";
  language: Language;
  t: (key: CopyKey) => string;
  onRefresh: () => void;
}) {
  const itemTitles: Record<HubStorageKey, CopyKey> = {
    repos: "storageScopeRepos",
    releases: "storageScopeReleases",
    store: "storageScopeStore",
    tools: "storageScopeTools",
    cache: "storageScopeCache",
    userdata: "storageScopeUserdata",
    data: "storageScopeData",
    plugins: "storageScopePlugins",
    logs: "storageScopeLogs",
    desktop: "storageScopeDesktop",
  };
  const stateTitles = {
    complete: "storageStateComplete",
    missing: "storageStateMissing",
    partial: "storageStatePartial",
    unavailable: "storageStateUnavailable",
  } as const;
  const reasonTitles: Record<string, CopyKey> = {
    "budget-exhausted": "storageReasonBudget",
    "depth-exhausted": "storageReasonDepth",
    "directory-unreadable": "storageReasonDirectoryUnreadable",
    "entry-denied-or-unreadable": "storageReasonEntryUnreadable",
    "directory-denied-or-unreadable": "storageReasonChildDirectoryUnreadable",
    "byte-count-overflow": "storageReasonOverflow",
    "home-or-platform-unavailable": "storageReasonUnavailable",
  };
  const measured = observation && observation.state !== "not-measured";
  const stale = !measured || observation.stale;
  const when =
    measured && observation.finishedAtMs > 0
      ? new Intl.DateTimeFormat(language === "zh" ? "zh-CN" : "en", {
          dateStyle: "medium",
          timeStyle: "short",
        }).format(observation.finishedAtMs)
      : null;
  return (
    <section
      className="storage-usage-panel"
      aria-labelledby="storage-usage-title"
    >
      <div className="settings-info-row">
        <div>
          <strong id="storage-usage-title">{t("storageUsageTitle")}</strong>
          <span>{t("storageUsageHelp")}</span>
          <span role="status">
            {measured
              ? stale
                ? t("storageStale")
                : t("storageFresh")
              : t("storageNotMeasured")}
            {when ? ` · ${when}` : ""}
          </span>
        </div>
        <Button
          size="small"
          variant="secondary"
          disabled={!available || pending}
          onClick={onRefresh}
        >
          {pending ? t("storageQuerying") : t("storageRefresh")}
        </Button>
      </div>
      {!available ? (
        <small className="operation-unavailable">
          {providerMode === "demo"
            ? t("demoActionBody")
            : t("storageQueryUnavailable")}
        </small>
      ) : null}
      {errorText ? (
        <Notice tone="danger" title={errorTitleText ?? undefined}>
          {errorText}
        </Notice>
      ) : null}
      {measured ? (
        <div className="storage-usage-summary">
          {observation.state === "partial" ? (
            <span>{t("storagePartial")}</span>
          ) : null}
          {observation.state === "complete" &&
          !stale &&
          observation.usedBytes !== null ? (
            <span>
              {t("storageUsed")}:{" "}
              <strong>{formatBytes(observation.usedBytes)}</strong>
            </span>
          ) : observation.state === "partial" ? (
            <span>
              {t("storageObserved")}:{" "}
              <strong>{formatBytes(observation.observedBytes)}</strong>
            </span>
          ) : null}
          <div className="storage-usage-scopes">
            <strong>{t("storageScope")}</strong>
            {observation.items.map((item) => (
              <div className="storage-usage-scope" key={item.key}>
                <span>{t(itemTitles[item.key])}</span>
                <span>{t(stateTitles[item.state])}</span>
                <span>
                  {item.logicalBytes === null
                    ? item.state === "partial" && item.observedBytes > 0
                      ? `${t("storageObserved")}: ${formatBytes(item.observedBytes)}`
                      : t("notReported")
                    : formatBytes(item.logicalBytes)}
                </span>
                {item.reason && reasonTitles[item.reason] ? (
                  <small>{t(reasonTitles[item.reason])}</small>
                ) : null}
              </div>
            ))}
          </div>
        </div>
      ) : null}
    </section>
  );
}

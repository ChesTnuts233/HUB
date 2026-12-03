import { Badge, Button } from "@hub/ui";
import type {
  HubResourceMonitoring,
  HubTool,
  HubToolResourceSample,
} from "./data/model.js";
import { translate, type Language } from "./i18n.js";

type CopyKey = Parameters<typeof translate>[1];

export function ToolResourcePanel({
  tool,
  monitoring,
  reconciling,
  language,
  t,
  canRefresh,
  refreshing,
  onRefresh,
}: {
  tool: HubTool;
  monitoring?: HubResourceMonitoring;
  reconciling: boolean;
  language: Language;
  t: (key: CopyKey) => string;
  canRefresh: boolean;
  refreshing: boolean;
  onRefresh: () => void;
}) {
  const sample = tool.resources;
  const state = sample?.state ?? "unknown";
  const supported = monitoring?.supported === true;
  const stateTone =
    state === "available"
      ? "success"
      : state === "warming-up"
        ? "info"
        : "warning";
  return (
    <section className="detail-section" aria-labelledby="tool-resource-title">
      <div className="section-title-row">
        <div>
          <span className="ui-eyebrow">{t("detailOverview")}</span>
          <h2 id="tool-resource-title">{t("resourceMonitoring")}</h2>
        </div>
        <Badge tone={stateTone}>{t(resourceStateKey(state))}</Badge>
      </div>
      {!supported ? (
        <p className="operation-unavailable">
          {t(
            monitoring
              ? "resourceMonitoringUnsupported"
              : "resourceDaemonUnsupported",
          )}
        </p>
      ) : null}
      {sample?.reason ? (
        <p role="status">{t(resourceReasonKey(sample.reason))}</p>
      ) : null}
      {monitoring?.truncated ? (
        <p role="status">{t("resourceSamplesTruncated")}</p>
      ) : null}
      {reconciling ? <p role="status">{t("resourceSnapshotStale")}</p> : null}
      <p>{t("resourceMemoryHelp")}</p>
      <div className="schema-grid">
        <ResourceCell
          label={t("resourceOwnerVersion")}
          value={sample?.ownerVersion ?? t("notReported")}
        />
        <ResourceCell
          label={t("resourceProcessId")}
          value={
            sample?.processId == null
              ? t("notReported")
              : String(sample.processId)
          }
        />
        <ResourceCell
          label={t("resourceRuntimeId")}
          value={sample?.runtimeId ?? t("notReported")}
        />
        <ResourceCell
          label={t("resourceCpuPercent")}
          value={formatCpuPercent(sample?.cpuPercent, language, t)}
        />
        <ResourceCell
          label={t("resourceCpuTime")}
          value={
            sample?.cpuTimeMs == null
              ? t("notReported")
              : `${sample.cpuTimeMs} ms`
          }
        />
        <ResourceCell
          label={t("resourceCpuScope")}
          value={
            sample?.cpuScope === "owned-process-tree"
              ? t("resourceOwnedTree")
              : t("notReported")
          }
        />
        <ResourceCell
          label={t("resourceMemory")}
          value={
            sample?.memoryState !== "available" || sample.memoryBytes == null
              ? t("resourceMemoryUnavailable")
              : formatByteCount(sample.memoryBytes, language)
          }
        />
        <ResourceCell
          label={t("resourcePeakMemory")}
          value={
            sample?.memoryState !== "available" ||
            sample.peakWorkingSetBytes == null
              ? t("resourceMemoryUnavailable")
              : formatByteCount(sample.peakWorkingSetBytes, language)
          }
        />
        <ResourceCell
          label={t("resourceMemoryScope")}
          value={
            sample?.memoryScope === "owned-process"
              ? t("resourceOwnedProcess")
              : t("notReported")
          }
        />
        <ResourceCell
          label={t("resourceMemoryState")}
          value={
            sample?.memoryState === "available"
              ? t("resourceMemoryAvailable")
              : t("resourceMemoryUnknown")
          }
        />
        <ResourceCell
          label={t("resourceMemoryReason")}
          value={
            sample?.memoryReason
              ? t(resourceReasonKey(sample.memoryReason))
              : t("notReported")
          }
        />
        <ResourceCell
          label={t("resourceSpawnObserved")}
          value={formatObservedTime(sample?.spawnObservedAtMs, language, t)}
        />
        <ResourceCell
          label={t("resourceOsStart")}
          value={
            sample?.osStartedAtMs == null &&
            monitoring?.osStartTimeSupported === false
              ? t("resourceOsStartUnavailable")
              : formatObservedTime(sample?.osStartedAtMs, language, t)
          }
        />
        <ResourceCell
          label={t("resourceSampledAt")}
          value={formatObservedTime(sample?.sampledAtMs, language, t)}
        />
        <ResourceCell
          label={t("resourceCpuSource")}
          value={
            monitoring?.cpuSource === "windows-job"
              ? t("resourceWindowsJob")
              : monitoring?.cpuSource === "unavailable"
                ? t("resourceCpuUnavailable")
                : t("notReported")
          }
        />
      </div>
      {monitoring ? (
        <small>
          {t("resourceSamplingNote")} {monitoring.minimumIntervalMs} ms ·{" "}
          {t("resourceCpuNormalization")}
        </small>
      ) : null}
      <Button
        size="small"
        variant="secondary"
        disabled={!canRefresh || refreshing}
        onClick={onRefresh}
      >
        {refreshing ? t("resourceRefreshPending") : t("resourceRefresh")}
      </Button>
    </section>
  );
}

function ResourceCell({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <span>{label}</span>
      <code>{value}</code>
    </div>
  );
}

function resourceStateKey(state: HubToolResourceSample["state"]): CopyKey {
  if (state === "available") return "resourceStateAvailable";
  if (state === "warming-up") return "resourceStateWarming";
  return "resourceStateUnknown";
}

function resourceReasonKey(reason: string): CopyKey {
  const keys: Record<string, CopyKey> = {
    "not-sampled": "resourceReasonNotSampled",
    "runtime-identity-mismatch": "resourceReasonIdentityMismatch",
    "process-exited": "resourceReasonExited",
    "process-liveness-unavailable": "resourceReasonLivenessUnknown",
    "safe-cpu-query-unavailable": "resourceReasonCpuUnavailable",
    "cpu-needs-two-samples": "resourceReasonWarming",
    "daemon-unsupported": "resourceReasonDaemonUnsupported",
    "runtime-version-mismatch": "resourceReasonVersionMismatch",
    "sampling-limit": "resourceReasonSamplingLimit",
    "not-managed": "resourceReasonNotManaged",
    "safe-memory-query-unavailable": "resourceReasonMemoryUnavailable",
    "memory-counter-out-of-range": "resourceReasonMemoryOutOfRange",
  };
  return keys[reason] ?? "notReported";
}

function formatCpuPercent(
  value: number | null | undefined,
  language: Language,
  t: (key: CopyKey) => string,
): string {
  if (value == null) return t("notReported");
  const formatted = new Intl.NumberFormat(
    language === "zh" ? "zh-CN" : "en-US",
    {
      maximumFractionDigits: 1,
    },
  ).format(value);
  return `${formatted}%`;
}

function formatByteCount(value: number, language: Language): string {
  const number = new Intl.NumberFormat(
    language === "zh" ? "zh-CN" : "en-US",
  ).format(value);
  return `${number} B`;
}

function formatObservedTime(
  value: number | null | undefined,
  language: Language,
  t: (key: CopyKey) => string,
): string {
  if (value == null) return t("notReported");
  const date = new Date(value);
  if (!Number.isFinite(date.getTime())) return t("notReported");
  return date.toLocaleString(language === "zh" ? "zh-CN" : "en-US", {
    hour12: false,
  });
}

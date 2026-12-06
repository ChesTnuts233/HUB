import { HubDataError } from "./model.js";
import type {
  HubBridgeError,
  CatalogSourceConfig,
  HubCapability,
  HubCatalog,
  HubCatalogItem,
  HubCatalogRefreshed,
  HubCatalogSource,
  HubCatalogSummary,
  HubDirectoryEntry,
  HubEngineLogEntry,
  HubExecuteReceipt,
  HubInstallSourceKind,
  HubOperation,
  HubCall,
  HubOperationRecord,
  HubPluginSettings,
  HubPluginSettingsUpdated,
  HubResourceMonitoring,
  HubSnapshot,
  HubStorageItem,
  HubStorageKey,
  HubStorageUsage,
  HubStorageUsageObservation,
  HubToolResourceSample,
  HubUiContributionDescriptor,
  HubUiEvent,
  HubUpdateCheck,
  HubUpdateChecked,
  InstallSourceKind,
  OperationPhase,
  OperationStatus,
  ToolRunSource,
} from "./model.js";
import {
  isGitHubRepositoryUrl,
  isVisibleGitHubToken,
} from "./system-actions.js";

/** 命令名和字段遵循 docs/plans/personal-use.md 的桌面 IPC v1 目标合同。 */
export const desktopCommands = {
  snapshot: "hub_ui_snapshot",
  execute: "hub_ui_execute",
  event: "hub-ui-event",
} as const;

export interface DesktopSnapshotWire {
  status: "connected" | "offline" | "unavailable";
  appVersion?: string;
  debugBuild?: boolean;
  sessionId: string;
  sequence: number;
  connectedTools: string[];
  tools: Array<{
    id: string;
    name: string;
    description: string;
    category: string;
    version: string;
    latestVersion: string | null;
    updateAvailable?: boolean | null;
    updateCheck?: HubUpdateCheck;
    restartRequired?: boolean | null;
    state: "installed" | "update" | "available";
    runSource?: ToolRunSource;
    hasRelease?: boolean;
    hasRepo?: boolean;
    shimPath?: string;
    icon?: string | null;
    publisher: string | null;
    source: {
      kind: InstallSourceKind | "unknown";
      location: string | null;
      revision: string | null;
    };
    canUpgrade: boolean;
    installedVersions: Array<{
      version: string;
      current: boolean;
      installedAt: string | null;
    }>;
    updated?: string | null;
    size?: string | null;
    capabilities: Array<{
      name: string;
      description: string;
      inputSchema: unknown;
      outputSchema: unknown;
    }>;
    dependencies: string[];
    preference?: { pinned: boolean; order: number; visible: boolean };
    resources?: HubToolResourceSample;
    configuration?: {
      schemaAvailable: false;
      editable: false;
      reason: "tool-settings-schema-not-declared";
    };
  }>;
  calls: Array<{
    id: string;
    operationId?: string | null;
    invocationId?: string | null;
    tool: string;
    caller: string;
    capability: string;
    status: string;
    durationMs: number;
    startedAt: string;
    cancellable?: boolean;
  }>;
  activeCalls: Array<{
    id: string;
    operationId: string;
    invocationId: string;
    tool: string;
    caller: string;
    capability: string;
    status: "accepted" | "running" | "cancel-requested";
    startedAt: string;
    durationMs: number;
    cancellable: boolean;
  }>;
  operations: HubOperationRecord[];
  engineLogs?: Array<{
    id: string;
    timestamp: string | null;
    level: string;
    source: string;
    message: string;
  }>;
  plugins: Array<{
    id: string;
    name: string;
    description: string;
    version: string;
    state: "enabled" | "disabled";
    extension: string;
    runtimeState: string;
    error?: string | null;
    settingsContributions?: Array<{ id: string; title: string }>;
    settingsError?: string | null;
  }>;
  uiContributions?: unknown[];
  settings: {
    status: "connected" | "offline" | "unavailable";
    reconciling?: boolean | null;
    theme?: "light" | "dark" | null;
    language?: "zh" | "en" | null;
    languageError?: { code: "storage_error"; message: string } | null;
    resourceMonitoring?: HubResourceMonitoring;
    storageUsage?: HubStorageUsageObservation;
    storagePath?: string | null;
    storageUsedBytes?: number | null;
    storageLimitBytes?: number | null;
    logLevel?: string | null;
    configuredLogLevel?: string | null;
    idleTimeoutMs?: number | null;
    settingsError?: { code: string; message: string } | null;
    customUi?: {
      enabled: boolean;
      nativeImplemented?: boolean;
      isolation?: "pending-webview-verification";
      contributionsError?: "unavailable" | null;
      contributionSource?: "all-kinds" | "legacy-panels" | "unavailable";
    };
    capabilities: HubCapability[];
    catalog?: HubCatalogSummary;
    installSources: HubInstallSourceKind[];
  };
}

export interface DesktopCommandTransport {
  invoke<T>(command: string, args?: Record<string, unknown>): Promise<T>;
  listen<T>(event: string, handler: (payload: T) => void): Promise<() => void>;
}

export function mapDesktopSnapshot(wire: DesktopSnapshotWire): HubSnapshot {
  if (
    !wire ||
    (wire.appVersion !== undefined &&
      (typeof wire.appVersion !== "string" ||
        wire.appVersion.length === 0 ||
        wire.appVersion.length > 64)) ||
    (wire.debugBuild !== undefined && typeof wire.debugBuild !== "boolean") ||
    typeof wire.sessionId !== "string" ||
    !Number.isSafeInteger(wire.sequence) ||
    !Array.isArray(wire.connectedTools) ||
    !Array.isArray(wire.tools) ||
    !Array.isArray(wire.calls) ||
    !Array.isArray(wire.activeCalls) ||
    !Array.isArray(wire.operations) ||
    (wire.engineLogs !== undefined &&
      (!Array.isArray(wire.engineLogs) ||
        wire.engineLogs.length > 1000 ||
        !wire.engineLogs.every(isEngineLogEntryWire))) ||
    !Array.isArray(wire.plugins) ||
    !wire.plugins.every(isPluginSnapshotWire) ||
    (wire.uiContributions !== undefined &&
      (!Array.isArray(wire.uiContributions) ||
        !wire.uiContributions.every(isUiContributionDescriptor))) ||
    !wire.settings ||
    (wire.settings.language !== undefined &&
      wire.settings.language !== null &&
      wire.settings.language !== "zh" &&
      wire.settings.language !== "en") ||
    (wire.settings.languageError !== undefined &&
      wire.settings.languageError !== null &&
      (!isPlainRecord(wire.settings.languageError) ||
        !exactKeys(wire.settings.languageError, ["code", "message"]) ||
        wire.settings.languageError.code !== "storage_error" ||
        typeof wire.settings.languageError.message !== "string")) ||
    (wire.settings.resourceMonitoring !== undefined &&
      !isResourceMonitoring(wire.settings.resourceMonitoring)) ||
    (wire.settings.customUi !== undefined &&
      !isCustomUiSettings(wire.settings.customUi)) ||
    (wire.settings.catalog !== undefined &&
      !isCatalogSummary(wire.settings.catalog)) ||
    !Array.isArray(wire.settings.capabilities) ||
    !Array.isArray(wire.settings.installSources) ||
    (wire.settings.storageUsage !== undefined &&
      !isStorageUsageObservation(wire.settings.storageUsage))
  ) {
    throw new Error("Invalid desktop snapshot returned by hub-app.");
  }
  if (
    wire.tools.some(
      (tool) =>
        (tool.runSource !== undefined &&
          tool.runSource !== "release" &&
          tool.runSource !== "dev") ||
        (tool.hasRelease !== undefined &&
          typeof tool.hasRelease !== "boolean") ||
        (tool.hasRepo !== undefined && typeof tool.hasRepo !== "boolean") ||
        (tool.shimPath !== undefined &&
          (typeof tool.shimPath !== "string" ||
            tool.shimPath.length === 0 ||
            tool.shimPath.length > 4096)) ||
        (tool.icon !== undefined &&
          tool.icon !== null &&
          !isSafeToolIconDataUri(tool.icon)) ||
        (tool.resources !== undefined &&
          !isToolResourceSample(tool.resources)) ||
        (tool.configuration !== undefined &&
          !isToolConfiguration(tool.configuration)),
    ) ||
    (wire.settings.resourceMonitoring?.supported === true &&
      wire.tools.some((tool) => tool.resources === undefined))
  )
    throw new Error(
      "Invalid managed tool resource sample in desktop snapshot.",
    );
  if (
    wire.settings.storageUsedBytes !== undefined &&
    wire.settings.storageUsedBytes !== null &&
    (!Number.isSafeInteger(wire.settings.storageUsedBytes) ||
      Number(wire.settings.storageUsedBytes) < 0 ||
      !wire.settings.storageUsage ||
      wire.settings.storageUsage.state === "not-measured" ||
      wire.settings.storageUsage.stale ||
      wire.settings.storageUsage.state !== "complete" ||
      wire.settings.storageUsage.usedBytes !== wire.settings.storageUsedBytes)
  )
    throw new Error(
      "Complete storage bytes require a matching fresh storage observation.",
    );
  if (
    wire.tools.some((tool) =>
      tool.updateCheck !== undefined || tool.updateAvailable !== undefined
        ? !isUpdateCheckSnapshot(tool)
        : false,
    )
  )
    throw new Error("Invalid update-check state in desktop snapshot.");
  if (
    (wire.settings.capabilities.includes("directory.get") ||
      wire.settings.capabilities.includes("directory.set-preferences")) &&
    wire.tools.some((tool) => !isToolPreference(tool.preference))
  ) {
    throw new Error(
      "Directory capabilities require a preference on every snapshot tool.",
    );
  }
  return {
    status: wire.status,
    ...(wire.appVersion === undefined ? {} : { appVersion: wire.appVersion }),
    ...(wire.debugBuild === undefined ? {} : { debugBuild: wire.debugBuild }),
    sessionId: wire.sessionId,
    sequence: wire.sequence,
    connectedToolIds: [...wire.connectedTools],
    tools: wire.tools.map((tool, index) => ({
      id: tool.id,
      name: { zh: tool.name, en: tool.name },
      description: { zh: tool.description, en: tool.description },
      category: { zh: tool.category, en: tool.category },
      version: tool.version,
      latestVersion: tool.latestVersion,
      ...(tool.updateAvailable === undefined
        ? {}
        : { updateAvailable: tool.updateAvailable }),
      ...(tool.updateCheck === undefined
        ? {}
        : {
            updateCheck: {
              ...tool.updateCheck,
              error: tool.updateCheck.error && { ...tool.updateCheck.error },
            },
          }),
      restartRequired: tool.restartRequired ?? null,
      state: tool.state,
      ...(tool.runSource === undefined ? {} : { runSource: tool.runSource }),
      ...(tool.hasRelease === undefined ? {} : { hasRelease: tool.hasRelease }),
      ...(tool.hasRepo === undefined ? {} : { hasRepo: tool.hasRepo }),
      ...(tool.shimPath === undefined ? {} : { shimPath: tool.shimPath }),
      ...(tool.icon === undefined ? {} : { icon: tool.icon }),
      initials: tool.name.slice(0, 2).toLocaleUpperCase(),
      accent: (["blue", "green", "violet", "amber"] as const)[index % 4],
      publisher: tool.publisher,
      source: tool.source,
      canUpgrade: tool.canUpgrade,
      installedVersions: tool.installedVersions.map((version) => ({
        ...version,
      })),
      updated: tool.updated ?? "—",
      size: tool.size ?? "—",
      capabilities: tool.capabilities.map((capability) => ({
        name: capability.name,
        description: { zh: capability.description, en: capability.description },
        input: schemaSummary(capability.inputSchema),
        output: schemaSummary(capability.outputSchema),
        inputSchema: capability.inputSchema,
        outputSchema: capability.outputSchema,
      })),
      dependencies: [...tool.dependencies],
      ...(isToolPreference(tool.preference)
        ? { preference: { ...tool.preference } }
        : {}),
      ...(tool.resources === undefined
        ? {}
        : { resources: { ...tool.resources } }),
      ...(tool.configuration === undefined
        ? {}
        : { configuration: { ...tool.configuration } }),
    })),
    calls: wire.calls.map(mapCall),
    activeCalls: wire.activeCalls.map(mapCall),
    operations: wire.operations.map((operation) => ({ ...operation })),
    ...(wire.engineLogs === undefined
      ? {}
      : {
          engineLogs: wire.engineLogs.map((entry) => ({
            id: entry.id,
            timestamp: entry.timestamp,
            level: entry.level,
            source: entry.source,
            message: entry.message,
          })),
        }),
    plugins: wire.plugins.map((plugin) => ({
      id: plugin.id,
      name: plugin.name,
      description: { zh: plugin.description, en: plugin.description },
      version: plugin.version,
      state: plugin.state,
      extension: plugin.extension,
      runtimeState: plugin.runtimeState,
      error: plugin.error ?? undefined,
      ...(plugin.settingsContributions === undefined
        ? {}
        : {
            settingsContributions: plugin.settingsContributions.map((item) => ({
              ...item,
            })),
          }),
      ...(plugin.settingsError === undefined
        ? {}
        : { settingsError: plugin.settingsError }),
    })),
    ...(wire.uiContributions === undefined
      ? {}
      : {
          uiContributions: wire.uiContributions.map(
            mapUiContributionDescriptor,
          ),
        }),
    settings: {
      status: wire.settings.status,
      reconciling: wire.settings.reconciling === true,
      theme: wire.settings.theme ?? undefined,
      language: wire.settings.language,
      languageError: wire.settings.languageError ?? undefined,
      resourceMonitoring: wire.settings.resourceMonitoring
        ? { ...wire.settings.resourceMonitoring }
        : undefined,
      catalog: wire.settings.catalog
        ? {
            ...wire.settings.catalog,
            ...(wire.settings.catalog.error
              ? { error: { ...wire.settings.catalog.error } }
              : {}),
          }
        : undefined,
      storagePath: wire.settings.storagePath ?? undefined,
      storageUsage: wire.settings.storageUsage
        ? {
            ...wire.settings.storageUsage,
            scope: [...wire.settings.storageUsage.scope],
            ...("items" in wire.settings.storageUsage
              ? {
                  items: wire.settings.storageUsage.items.map((item) => ({
                    ...item,
                  })),
                }
              : {}),
          }
        : undefined,
      storageUsedBytes: wire.settings.storageUsedBytes ?? undefined,
      storageLimitBytes: wire.settings.storageLimitBytes ?? undefined,
      logLevel: wire.settings.logLevel ?? undefined,
      configuredLogLevel: wire.settings.configuredLogLevel ?? undefined,
      idleTimeoutMs: wire.settings.idleTimeoutMs ?? undefined,
      settingsError: wire.settings.settingsError ?? undefined,
      customUi: isCustomUiSettings(wire.settings.customUi)
        ? {
            enabled: wire.settings.customUi.enabled,
            ...(wire.settings.customUi.nativeImplemented === undefined
              ? {}
              : {
                  nativeImplemented: wire.settings.customUi.nativeImplemented,
                }),
            ...(wire.settings.customUi.isolation === undefined
              ? {}
              : { isolation: wire.settings.customUi.isolation }),
            ...(wire.settings.customUi.contributionsError === undefined
              ? {}
              : {
                  contributionsError: wire.settings.customUi.contributionsError,
                }),
            ...(wire.settings.customUi.contributionSource === undefined
              ? wire.uiContributions === undefined ||
                wire.settings.customUi.nativeImplemented === true
                ? {}
                : {
                    contributionSource:
                      wire.settings.customUi.contributionsError ===
                      "unavailable"
                        ? ("unavailable" as const)
                        : ("legacy-panels" as const),
                  }
              : {
                  contributionSource: wire.settings.customUi.contributionSource,
                }),
          }
        : undefined,
      capabilities: [...wire.settings.capabilities],
      installSources: [...wire.settings.installSources],
    },
  };
}

export function isSafeToolIconDataUri(value: unknown): value is string {
  return (
    typeof value === "string" &&
    value.length > 16 &&
    value.length <= 524_288 &&
    /^data:image\/(?:svg\+xml|png|webp|x-icon|jpeg);base64,[A-Za-z0-9+/=]+$/i.test(
      value,
    )
  );
}

export function isDirectoryItems(value: unknown): value is HubDirectoryEntry[] {
  return (
    Array.isArray(value) &&
    new Set(
      value.map((item) => (isPlainRecord(item) ? item.toolId : undefined)),
    ).size === value.length &&
    value.every(
      (item) =>
        isPlainRecord(item) &&
        exactKeys(item, ["toolId", "version", "artifactHash", "preference"]) &&
        typeof item.toolId === "string" &&
        item.toolId.length > 0 &&
        typeof item.version === "string" &&
        (item.artifactHash === null || typeof item.artifactHash === "string") &&
        isToolPreference(item.preference),
    )
  );
}

export function isCatalogResponse(value: unknown): value is HubCatalog {
  if (
    !isPlainRecord(value) ||
    !exactKeys(value, ["kind", "readAtMs", "sources", "items"]) ||
    value.kind !== "catalog" ||
    !Number.isSafeInteger(value.readAtMs) ||
    Number(value.readAtMs) < 0 ||
    !Array.isArray(value.sources) ||
    value.sources.length > 32 ||
    !value.sources.every(isCatalogSource) ||
    !Array.isArray(value.items) ||
    value.items.length > 10000 ||
    !value.items.every(isCatalogItem) ||
    !withinJsonBytes(value, 1_048_576)
  )
    return false;
  const sourceMap = new Map(
    (value.sources as HubCatalogSource[]).map((source) => [
      source.sourceId,
      source,
    ]),
  );
  return (
    value.sources.every(
      (source) =>
        (value.items as HubCatalogItem[]).filter(
          (item) => item.sourceId === source.sourceId,
        ).length === source.itemCount,
    ) &&
    (value.items as HubCatalogItem[]).every((item) => {
      const source = sourceMap.get(item.sourceId);
      return Boolean(
        source &&
        source.observationId === item.observationId &&
        (item.stale ||
          source.status !== "ready" ||
          source.stale ||
          item.platformStatus !== "supported" ||
          item.installed ||
          item.installable),
      );
    })
  );
}

export function isCatalogRefreshed(
  value: unknown,
): value is HubCatalogRefreshed {
  if (
    !isPlainRecord(value) ||
    !exactKeys(value, [
      "kind",
      "sourceId",
      "revision",
      "status",
      "observationId",
      "attemptedAtMs",
      "observedAtMs",
      "stale",
      "cached",
      "error",
      "itemCount",
    ]) ||
    value.kind !== "catalog-refreshed" ||
    !isUuidV4(value.sourceId) ||
    !isUuidV4(value.revision) ||
    !["not-refreshed", "ready", "error"].includes(value.status as string) ||
    !(value.observationId === null || isUuidV4(value.observationId)) ||
    !nullableSafeInteger(value.attemptedAtMs) ||
    !nullableSafeInteger(value.observedAtMs) ||
    typeof value.stale !== "boolean" ||
    typeof value.cached !== "boolean" ||
    !nullableStaticReason(value.error, [
      "source_unavailable",
      "timeout",
      "invalid_response",
      "rate_limited",
      "permission",
    ]) ||
    !Number.isSafeInteger(value.itemCount) ||
    Number(value.itemCount) < 0 ||
    Number(value.itemCount) > 1000
  )
    return false;
  return (
    (value.status === "ready" &&
      value.observationId !== null &&
      value.error === null) ||
    (value.status === "error" &&
      value.error !== null &&
      value.stale === true) ||
    (value.status === "not-refreshed" && isNotRefreshedCatalogState(value))
  );
}

function isNotRefreshedCatalogState(value: Record<string, unknown>): boolean {
  return (
    value.status !== "not-refreshed" ||
    (value.observationId === null &&
      value.error === null &&
      value.itemCount === 0 &&
      value.attemptedAtMs === null &&
      value.observedAtMs === null &&
      value.stale === true)
  );
}

function isCatalogSourceConfig(value: unknown): value is CatalogSourceConfig {
  if (!isPlainRecord(value)) return false;
  if (value.kind === "local")
    return (
      exactKeys(value, ["kind", "location"]) &&
      typeof value.location === "string" &&
      value.location.length > 0 &&
      value.location.length <= 4096 &&
      isAbsoluteSourceLocation(value.location)
    );
  if (value.kind === "github")
    return (
      hasRequiredKeys(
        value,
        ["kind", "location"],
        ["kind", "location", "ref", "authMode"],
      ) &&
      typeof value.location === "string" &&
      isGitHubRepositoryUrl(value.location) &&
      (value.ref === undefined ||
        value.ref === null ||
        (typeof value.ref === "string" &&
          new TextEncoder().encode(value.ref).length <= 200)) &&
      (value.authMode === undefined ||
        value.authMode === "auto" ||
        value.authMode === "anonymous")
    );
  return false;
}

function isAbsoluteSourceLocation(value: string): boolean {
  return (
    value.startsWith("/") ||
    /^[A-Za-z]:[\\/]/.test(value) ||
    /^\\\\[^\\/]+[\\/][^\\/]+/.test(value)
  );
}

function isCatalogSource(value: unknown): value is HubCatalogSource {
  return (
    isPlainRecord(value) &&
    exactKeys(value, [
      "sourceId",
      "revision",
      "config",
      "status",
      "observationId",
      "attemptedAtMs",
      "observedAtMs",
      "stale",
      "error",
      "itemCount",
    ]) &&
    isUuidV4(value.sourceId) &&
    isUuidV4(value.revision) &&
    isCatalogSourceConfig(value.config) &&
    ["not-refreshed", "ready", "error"].includes(value.status as string) &&
    (value.observationId === null || isUuidV4(value.observationId)) &&
    nullableSafeInteger(value.attemptedAtMs) &&
    nullableSafeInteger(value.observedAtMs) &&
    typeof value.stale === "boolean" &&
    nullableStaticReason(value.error, [
      "source_unavailable",
      "timeout",
      "invalid_response",
      "rate_limited",
      "permission",
    ]) &&
    Number.isSafeInteger(value.itemCount) &&
    Number(value.itemCount) >= 0 &&
    Number(value.itemCount) <= 1000 &&
    (value.status !== "ready" ||
      (value.observationId !== null && value.error === null)) &&
    (value.status !== "error" || (value.error !== null && value.stale)) &&
    isNotRefreshedCatalogState(value)
  );
}

function isCatalogItem(value: unknown): value is HubCatalogItem {
  return (
    isPlainRecord(value) &&
    exactKeys(value, [
      "sourceId",
      "observationId",
      "toolId",
      "version",
      "name",
      "description",
      "category",
      "platforms",
      "installed",
      "currentVersion",
      "installable",
      "platformStatus",
      "stale",
      "preference",
    ]) &&
    isUuidV4(value.sourceId) &&
    isUuidV4(value.observationId) &&
    typeof value.toolId === "string" &&
    /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/.test(value.toolId) &&
    typeof value.version === "string" &&
    value.version.length > 0 &&
    typeof value.name === "string" &&
    new TextEncoder().encode(value.name).length <= 256 &&
    typeof value.description === "string" &&
    new TextEncoder().encode(value.description).length <= 2048 &&
    (value.category === null ||
      (typeof value.category === "string" &&
        new TextEncoder().encode(value.category).length <= 128)) &&
    Array.isArray(value.platforms) &&
    value.platforms.length <= 16 &&
    value.platforms.every((platform) => typeof platform === "string") &&
    typeof value.installed === "boolean" &&
    nullableString(value.currentVersion) &&
    typeof value.installable === "boolean" &&
    (value.platformStatus === "supported" ||
      value.platformStatus === "unsupported") &&
    typeof value.stale === "boolean" &&
    isToolPreference(value.preference) &&
    (!value.installable ||
      (!value.stale &&
        value.platformStatus === "supported" &&
        !value.installed))
  );
}

function isCatalogSummary(value: unknown): value is HubCatalogSummary {
  if (!isPlainRecord(value) || value.explicitRefreshOnly !== true) return false;
  if (value.state === "not-loaded")
    return (
      exactKeys(value, [
        "state",
        "sourceCount",
        "itemCount",
        "explicitRefreshOnly",
      ]) &&
      value.sourceCount === null &&
      value.itemCount === null
    );
  if (value.state === "error")
    return (
      exactKeys(value, [
        "state",
        "sourceCount",
        "itemCount",
        "error",
        "explicitRefreshOnly",
      ]) &&
      value.sourceCount === null &&
      value.itemCount === null &&
      isPlainRecord(value.error) &&
      exactKeys(value.error, ["code", "message"]) &&
      value.error.code === "storage_error" &&
      typeof value.error.message === "string"
    );
  return (
    value.state === "loaded" &&
    exactKeys(value, [
      "state",
      "sourceCount",
      "itemCount",
      "notRefreshedCount",
      "errorCount",
      "staleSourceCount",
      "explicitRefreshOnly",
      "maximumSources",
      "maximumSourceItems",
      "maximumCachedItems",
      "maximumCachedBytes",
      "refreshThrottleMs",
      "freshnessMs",
    ]) &&
    Number.isSafeInteger(value.sourceCount) &&
    Number(value.sourceCount) >= 0 &&
    Number(value.sourceCount) <= 32 &&
    Number.isSafeInteger(value.itemCount) &&
    Number(value.itemCount) >= 0 &&
    Number(value.itemCount) <= 10000 &&
    Number.isSafeInteger(value.notRefreshedCount) &&
    Number.isSafeInteger(value.errorCount) &&
    Number.isSafeInteger(value.staleSourceCount) &&
    value.maximumSources === 32 &&
    value.maximumSourceItems === 1000 &&
    value.maximumCachedItems === 10000 &&
    value.maximumCachedBytes === 1_048_576 &&
    value.refreshThrottleMs === 15000 &&
    value.freshnessMs === 300000
  );
}

const resourceReasons = [
  "not-sampled",
  "runtime-identity-mismatch",
  "process-exited",
  "process-liveness-unavailable",
  "safe-cpu-query-unavailable",
  "cpu-needs-two-samples",
  "daemon-unsupported",
  "runtime-version-mismatch",
  "sampling-limit",
  "not-managed",
];

function isToolResourceSample(value: unknown): value is HubToolResourceSample {
  const requiredKeys = [
    "state",
    "reason",
    "ownerVersion",
    "runtimeId",
    "processId",
    "spawnObservedAtMs",
    "osStartedAtMs",
    "sampledAtMs",
    "cpuTimeMs",
    "cpuPercent",
    "cpuScope",
    "memoryBytes",
    "memoryReason",
  ];
  const optionalMemoryKeys = [
    "peakWorkingSetBytes",
    "memoryScope",
    "memoryState",
  ];
  if (
    !isPlainRecord(value) ||
    !hasRequiredKeys(value, requiredKeys, [
      ...requiredKeys,
      ...optionalMemoryKeys,
    ]) ||
    !["available", "warming-up", "unknown"].includes(value.state as string) ||
    !nullableStaticReason(value.reason, resourceReasons) ||
    !nullableString(value.ownerVersion) ||
    !nullableString(value.runtimeId) ||
    !nullableSafeInteger(value.processId, 1) ||
    !nullableSafeInteger(value.spawnObservedAtMs) ||
    !nullableSafeInteger(value.osStartedAtMs) ||
    !nullableSafeInteger(value.sampledAtMs) ||
    !nullableSafeInteger(value.cpuTimeMs) ||
    !nullableFiniteNonNegative(value.cpuPercent) ||
    !(value.cpuScope === null || value.cpuScope === "owned-process-tree") ||
    !nullableSafeInteger(value.memoryBytes) ||
    !nullableStaticReason(value.memoryReason, [
      "not-sampled",
      "runtime-identity-mismatch",
      "process-exited",
      "process-liveness-unavailable",
      "safe-memory-query-unavailable",
      "memory-counter-out-of-range",
    ]) ||
    !isMemoryResourceFields(value)
  )
    return false;
  return true;
}

function isResourceMonitoring(value: unknown): value is HubResourceMonitoring {
  if (!isPlainRecord(value)) return false;
  const baseKeys = [
    "supported",
    "minimumIntervalMs",
    "maxSamples",
    "cpuSource",
    "memorySupported",
    "osStartTimeSupported",
    "truncated",
    "cpuNormalization",
  ];
  const memoryKeys = ["memoryKind", "memoryPeakField", "memoryScope"];
  return (
    hasRequiredKeys(value, baseKeys, [...baseKeys, ...memoryKeys]) &&
    typeof value.supported === "boolean" &&
    value.minimumIntervalMs === 1000 &&
    value.maxSamples === 128 &&
    (value.cpuSource === "windows-job" || value.cpuSource === "unavailable") &&
    typeof value.memorySupported === "boolean" &&
    (value.memorySupported
      ? value.memoryKind === "working-set" &&
        value.memoryPeakField === "peakWorkingSetBytes" &&
        value.memoryScope === "owned-process"
      : (value.memoryKind === undefined ||
          value.memoryKind === "working-set") &&
        (value.memoryPeakField === undefined ||
          value.memoryPeakField === "peakWorkingSetBytes") &&
        (value.memoryScope === undefined ||
          value.memoryScope === "owned-process")) &&
    value.osStartTimeSupported === false &&
    typeof value.truncated === "boolean" &&
    value.cpuNormalization === "single-core"
  );
}

function hasRequiredKeys(
  value: Record<string, unknown>,
  required: string[],
  allowed: string[],
): boolean {
  return (
    required.every((key) => Object.hasOwn(value, key)) &&
    Object.keys(value).every((key) => allowed.includes(key))
  );
}

function isMemoryResourceFields(value: Record<string, unknown>): boolean {
  const fields = ["peakWorkingSetBytes", "memoryScope", "memoryState"];
  const present = fields.filter((key) => Object.hasOwn(value, key)).length;
  if (present === 0) return true;
  if (present !== fields.length) return false;
  if (
    !nullableSafeInteger(value.peakWorkingSetBytes) ||
    !(value.memoryScope === null || value.memoryScope === "owned-process") ||
    (value.memoryState !== "available" && value.memoryState !== "unknown")
  )
    return false;
  if (value.memoryState === "available")
    return (
      value.memoryBytes !== null &&
      value.peakWorkingSetBytes !== null &&
      value.memoryScope === "owned-process" &&
      value.memoryReason === null
    );
  return (
    value.memoryBytes === null &&
    value.peakWorkingSetBytes === null &&
    value.memoryScope === null &&
    typeof value.memoryReason === "string"
  );
}

function isToolConfiguration(value: unknown): boolean {
  return (
    isPlainRecord(value) &&
    exactKeys(value, ["schemaAvailable", "editable", "reason"]) &&
    value.schemaAvailable === false &&
    value.editable === false &&
    value.reason === "tool-settings-schema-not-declared"
  );
}

function nullableString(value: unknown): boolean {
  return value === null || typeof value === "string";
}

function nullableSafeInteger(value: unknown, minimum = 0): boolean {
  return (
    value === null || (Number.isSafeInteger(value) && Number(value) >= minimum)
  );
}

function nullableFiniteNonNegative(value: unknown): boolean {
  return (
    value === null ||
    (typeof value === "number" && value >= 0 && Number.isFinite(value))
  );
}

function nullableStaticReason(value: unknown, allowed: string[]): boolean {
  return (
    value === null || (typeof value === "string" && allowed.includes(value))
  );
}

const storageKeys: HubStorageKey[] = [
  "repos",
  "releases",
  "store",
  "cache",
  "userdata",
  "data",
  "plugins",
  "logs",
  "desktop",
];
const legacyStorageKeys: HubStorageKey[] = [
  "store",
  "tools",
  "data",
  "plugins",
  "logs",
  "desktop",
];
const allowedStorageKeys = new Set<HubStorageKey>([
  ...storageKeys,
  ...legacyStorageKeys,
]);
const storageReasons = [
  "budget-exhausted",
  "depth-exhausted",
  "directory-unreadable",
  "entry-denied-or-unreadable",
  "directory-denied-or-unreadable",
  "byte-count-overflow",
  "home-or-platform-unavailable",
];

function isStorageItem(value: unknown): value is HubStorageItem {
  return (
    isPlainRecord(value) &&
    exactKeys(value, [
      "key",
      "state",
      "reason",
      "logicalBytes",
      "observedBytes",
      "files",
      "directories",
      "rejected",
    ]) &&
    allowedStorageKeys.has(value.key as HubStorageKey) &&
    ["complete", "missing", "partial", "unavailable"].includes(
      value.state as string,
    ) &&
    nullableStaticReason(value.reason, storageReasons) &&
    nullableSafeInteger(value.logicalBytes) &&
    Number.isSafeInteger(value.observedBytes) &&
    Number(value.observedBytes) >= 0 &&
    Number.isSafeInteger(value.files) &&
    Number(value.files) >= 0 &&
    Number.isSafeInteger(value.directories) &&
    Number(value.directories) >= 0 &&
    Number.isSafeInteger(value.rejected) &&
    Number(value.rejected) >= 0 &&
    (value.state === "complete" || value.state === "missing"
      ? value.reason === null && value.logicalBytes !== null
      : value.logicalBytes === null)
  );
}

function isStorageUsageObservation(
  value: unknown,
): value is HubStorageUsageObservation {
  if (!isPlainRecord(value)) return false;
  if (value.state === "not-measured")
    return (
      exactKeys(value, ["state", "usedBytes", "stale", "scope"]) &&
      value.usedBytes === null &&
      value.stale === true &&
      isStorageScope(value.scope)
    );
  if (typeof value.stale !== "boolean") return false;
  return isStorageUsageReceipt({
    ...value,
    kind: "storage-usage",
    stale: false,
  });
}

function matchesStorageKeyList(
  value: unknown[],
  expected: HubStorageKey[],
): boolean {
  return (
    value.length === expected.length &&
    value.every((key, index) => key === expected[index])
  );
}

function isStorageScope(value: unknown): value is HubStorageKey[] {
  return (
    Array.isArray(value) &&
    (matchesStorageKeyList(value, storageKeys) ||
      matchesStorageKeyList(value, legacyStorageKeys))
  );
}

function isStorageUsageReceipt(value: unknown): value is HubStorageUsage {
  if (
    !isPlainRecord(value) ||
    !exactKeys(value, [
      "kind",
      "state",
      "usedBytes",
      "observedBytes",
      "startedAtMs",
      "finishedAtMs",
      "elapsedMs",
      "stale",
      "byteSemantics",
      "atomicSnapshot",
      "scope",
      "maximumEntries",
      "maximumDepth",
      "cooperativeBudgetMs",
      "visitedEntries",
      "items",
    ]) ||
    value.kind !== "storage-usage" ||
    (value.state !== "complete" && value.state !== "partial") ||
    (value.state === "complete"
      ? !Number.isSafeInteger(value.usedBytes) || Number(value.usedBytes) < 0
      : value.usedBytes !== null) ||
    !Number.isSafeInteger(value.observedBytes) ||
    Number(value.observedBytes) < 0 ||
    !Number.isSafeInteger(value.startedAtMs) ||
    Number(value.startedAtMs) < 0 ||
    !Number.isSafeInteger(value.finishedAtMs) ||
    Number(value.finishedAtMs) < Number(value.startedAtMs) ||
    !Number.isSafeInteger(value.elapsedMs) ||
    Number(value.elapsedMs) < 0 ||
    value.stale !== false ||
    value.byteSemantics !== "logical-per-path" ||
    value.atomicSnapshot !== false ||
    !isStorageScope(value.scope) ||
    value.maximumEntries !== 100_000 ||
    value.maximumDepth !== 32 ||
    value.cooperativeBudgetMs !== 2000 ||
    !Number.isSafeInteger(value.visitedEntries) ||
    Number(value.visitedEntries) < 0 ||
    !Array.isArray(value.items)
  )
    return false;
  const scope = value.scope;
  if (
    value.items.length !== scope.length ||
    !value.items.every(isStorageItem) ||
    value.items.some((item, index) => item.key !== scope[index])
  )
    return false;
  const complete = value.items.every(
    (item) => item.state === "complete" || item.state === "missing",
  );
  return (value.state === "complete") === complete;
}

export function isHubUpdateCheck(value: unknown): value is HubUpdateCheck {
  return (
    isPlainRecord(value) &&
    exactKeys(value, ["status", "checkedAt", "expiresAt", "error"]) &&
    [
      "not-checked",
      "available",
      "current",
      "unknown",
      "error",
      "stale",
    ].includes(value.status as string) &&
    (value.checkedAt === null ||
      (Number.isSafeInteger(value.checkedAt) &&
        Number(value.checkedAt) >= 0)) &&
    (value.expiresAt === null ||
      (Number.isSafeInteger(value.expiresAt) &&
        Number(value.expiresAt) >= 0)) &&
    (value.error === null ||
      (isPlainRecord(value.error) &&
        exactKeys(value.error, ["code", "message"]) &&
        typeof value.error.code === "string" &&
        typeof value.error.message === "string"))
  );
}

export function isHubUpdateChecked(value: unknown): value is HubUpdateChecked {
  return (
    isPlainRecord(value) &&
    exactKeys(value, [
      "kind",
      "toolId",
      "installedVersion",
      "latestVersion",
      "updateAvailable",
      "updateCheck",
      "cached",
      "availableCount",
    ]) &&
    value.kind === "update-checked" &&
    typeof value.toolId === "string" &&
    value.toolId.length > 0 &&
    typeof value.installedVersion === "string" &&
    value.installedVersion.length > 0 &&
    (value.latestVersion === null || typeof value.latestVersion === "string") &&
    (value.updateAvailable === null ||
      typeof value.updateAvailable === "boolean") &&
    isHubUpdateCheck(value.updateCheck) &&
    typeof value.cached === "boolean" &&
    Number.isSafeInteger(value.availableCount) &&
    Number(value.availableCount) >= 0 &&
    isConsistentUpdateState(
      value.latestVersion,
      value.updateAvailable,
      value.updateCheck,
    )
  );
}

export function isPluginSettingsResponse(
  value: unknown,
  pluginId: string,
  contributionId: string,
): value is HubPluginSettings {
  if (
    !isPlainRecord(value) ||
    !exactKeys(value, [
      "kind",
      "pluginId",
      "contributionId",
      "ownerVersion",
      "revision",
      "savedVersion",
      "schema",
      "value",
      "valid",
      "schemaMatches",
      "restartRequired",
      "applyState",
    ]) ||
    value.kind !== "plugin-settings" ||
    value.pluginId !== pluginId ||
    value.contributionId !== contributionId ||
    typeof value.ownerVersion !== "string" ||
    value.ownerVersion.length === 0 ||
    !Number.isSafeInteger(value.revision) ||
    Number(value.revision) < 0 ||
    !(value.savedVersion === null || typeof value.savedVersion === "string") ||
    !isPlainRecord(value.schema) ||
    value.schema.type !== "object" ||
    !isPlainRecord(value.value) ||
    typeof value.valid !== "boolean" ||
    typeof value.schemaMatches !== "boolean" ||
    typeof value.restartRequired !== "boolean" ||
    !isPluginSettingsApplyState(value.applyState) ||
    hasSensitivePluginSettingSchema(value.schema) ||
    !withinJsonBytes(value.schema, 65_536) ||
    !withinJsonBytes(value.value, 16_384)
  )
    return false;
  return true;
}

export function isPluginSettingsUpdated(
  value: unknown,
  pluginId?: string,
  contributionId?: string,
): value is HubPluginSettingsUpdated {
  return (
    isPlainRecord(value) &&
    exactKeys(value, [
      "kind",
      "pluginId",
      "contributionId",
      "ownerVersion",
      "revision",
      "restartRequired",
      "applyState",
    ]) &&
    value.kind === "plugin-settings-updated" &&
    typeof value.pluginId === "string" &&
    (pluginId === undefined || value.pluginId === pluginId) &&
    typeof value.contributionId === "string" &&
    (contributionId === undefined || value.contributionId === contributionId) &&
    typeof value.ownerVersion === "string" &&
    Number.isSafeInteger(value.revision) &&
    Number(value.revision) > 0 &&
    typeof value.restartRequired === "boolean" &&
    isPluginSettingsApplyState(value.applyState)
  );
}

function isPluginSettingsApplyState(
  value: unknown,
): value is HubPluginSettings["applyState"] {
  return (
    value === "stopped" ||
    value === "running-current" ||
    value === "restart-required"
  );
}

function withinJsonBytes(value: unknown, maxBytes: number): boolean {
  try {
    return (
      new TextEncoder().encode(JSON.stringify(value)).byteLength <= maxBytes
    );
  } catch {
    return false;
  }
}

function hasSensitivePluginSettingSchema(value: unknown): boolean {
  if (Array.isArray(value)) return value.some(hasSensitivePluginSettingSchema);
  if (!isPlainRecord(value)) return false;
  if (
    value.writeOnly === true ||
    value.readOnly === true ||
    value.format === "password" ||
    value["x-hub-sensitive"] === true ||
    Object.hasOwn(value, "$ref")
  )
    return true;
  return Object.values(value).some(hasSensitivePluginSettingSchema);
}

function isPluginSnapshotWire(value: unknown): boolean {
  if (
    !isPlainRecord(value) ||
    !hasOnlyKeys(value, [
      "id",
      "name",
      "description",
      "version",
      "state",
      "extension",
      "runtimeState",
      "error",
      "settingsContributions",
      "settingsError",
    ]) ||
    typeof value.id !== "string" ||
    typeof value.name !== "string" ||
    typeof value.description !== "string" ||
    typeof value.version !== "string" ||
    (value.state !== "enabled" && value.state !== "disabled") ||
    typeof value.extension !== "string" ||
    typeof value.runtimeState !== "string" ||
    (value.error !== undefined &&
      value.error !== null &&
      typeof value.error !== "string") ||
    (value.settingsError !== undefined &&
      value.settingsError !== null &&
      typeof value.settingsError !== "string")
  )
    return false;
  return (
    value.settingsContributions === undefined ||
    (Array.isArray(value.settingsContributions) &&
      value.settingsContributions.length <= 32 &&
      value.settingsContributions.every(
        (item) =>
          isPlainRecord(item) &&
          exactKeys(item, ["id", "title"]) &&
          typeof item.id === "string" &&
          item.id.length > 0 &&
          typeof item.title === "string" &&
          item.title.length > 0,
      ))
  );
}

function isUpdateCheckSnapshot(
  tool: DesktopSnapshotWire["tools"][number],
): boolean {
  return (
    tool.updateCheck !== undefined &&
    isHubUpdateChecked({
      kind: "update-checked",
      toolId: tool.id,
      installedVersion: tool.version,
      latestVersion: tool.latestVersion,
      updateAvailable: tool.updateAvailable,
      updateCheck: tool.updateCheck,
      cached: false,
      availableCount: 0,
    })
  );
}

function isConsistentUpdateState(
  latestVersion: string | null,
  updateAvailable: boolean | null | undefined,
  updateCheck: HubUpdateCheck,
): boolean {
  if (updateAvailable === undefined) return false;
  if (["not-checked", "unknown", "error", "stale"].includes(updateCheck.status))
    return latestVersion === null && updateAvailable === null;
  if (updateCheck.status === "available")
    return latestVersion !== null && updateAvailable === true;
  return latestVersion !== null && updateAvailable === false;
}

export function isUiContributionDescriptor(
  value: unknown,
): value is HubUiContributionDescriptor {
  if (!isPlainRecord(value) || !isPlainRecord(value.owner)) return false;
  const legacy = exactKeys(value, [
    "owner",
    "ownerVersion",
    "contributionId",
    "kind",
    "title",
    "mountable",
    "disabledReason",
  ]);
  const complete = exactKeys(value, [
    "owner",
    "ownerVersion",
    "contributionId",
    "kind",
    "title",
    "placement",
    "eligibleToolIds",
    "mountable",
    "disabledReason",
  ]);
  if (
    !exactKeys(value.owner, ["kind", "id"]) ||
    (value.owner.kind !== "tool" && value.owner.kind !== "plugin") ||
    typeof value.owner.id !== "string" ||
    value.owner.id.length === 0 ||
    typeof value.ownerVersion !== "string" ||
    value.ownerVersion.length === 0 ||
    typeof value.contributionId !== "string" ||
    value.contributionId.length === 0 ||
    typeof value.title !== "string" ||
    value.mountable !== false ||
    value.disabledReason !== "isolation-pending"
  )
    return false;
  if (legacy) return value.kind === "panel";
  const expectedPlacement =
    value.kind === "panel"
      ? "panel"
      : value.kind === "menu"
        ? "main-menu"
        : value.kind === "tool_action"
          ? "tool-context"
          : null;
  if (expectedPlacement === null) return false;
  return (
    complete &&
    value.placement === expectedPlacement &&
    Array.isArray(value.eligibleToolIds) &&
    value.eligibleToolIds.every(
      (id) => typeof id === "string" && id.length > 0,
    ) &&
    (value.kind === "tool_action" || value.eligibleToolIds.length === 0)
  );
}

function isCustomUiSettings(value: unknown): value is {
  enabled: boolean;
  nativeImplemented?: boolean;
  isolation?: "pending-webview-verification";
  contributionsError?: "unavailable" | null;
  contributionSource?: "all-kinds" | "legacy-panels" | "unavailable";
} {
  if (!isPlainRecord(value)) return false;
  const legacy = exactKeys(value, ["enabled", "contributionsError"]);
  const offlineStage16 = exactKeys(value, [
    "enabled",
    "isolation",
    "nativeImplemented",
  ]);
  const connectedStage16 = exactKeys(value, [
    "enabled",
    "isolation",
    "nativeImplemented",
    "contributionsError",
    "contributionSource",
  ]);
  if (typeof value.enabled !== "boolean") return false;
  if (legacy)
    return (
      value.contributionsError === null ||
      value.contributionsError === "unavailable"
    );
  if (!offlineStage16 && !connectedStage16) return false;
  if (
    value.nativeImplemented !== true ||
    value.isolation !== "pending-webview-verification"
  )
    return false;
  if (offlineStage16) return true;
  return (
    (value.contributionsError === null ||
      value.contributionsError === "unavailable") &&
    (value.contributionSource === "all-kinds" ||
      value.contributionSource === "legacy-panels" ||
      value.contributionSource === "unavailable") &&
    (value.contributionSource !== "unavailable" ||
      value.contributionsError === "unavailable")
  );
}

function mapUiContributionDescriptor(
  value: unknown,
): HubUiContributionDescriptor {
  if (!isUiContributionDescriptor(value))
    throw new Error("Invalid UI contribution descriptor.");
  const descriptor = value;
  const kind = descriptor.kind;
  const placement =
    descriptor.placement ??
    (kind === "panel"
      ? "panel"
      : kind === "menu"
        ? "main-menu"
        : kind === "tool_action"
          ? "tool-context"
          : undefined);
  if (placement === undefined) throw new Error("Unknown UI contribution kind.");
  return {
    owner: { ...descriptor.owner },
    ownerVersion: descriptor.ownerVersion,
    contributionId: descriptor.contributionId,
    kind,
    title: descriptor.title,
    placement,
    eligibleToolIds: Array.isArray(descriptor.eligibleToolIds)
      ? [...descriptor.eligibleToolIds]
      : [],
    mountable: false,
    disabledReason: "isolation-pending",
  };
}

function isToolPreference(
  value: unknown,
): value is { pinned: boolean; order: number; visible: boolean } {
  return (
    isPlainRecord(value) &&
    exactKeys(value, ["pinned", "order", "visible"]) &&
    typeof value.pinned === "boolean" &&
    Number.isSafeInteger(value.order) &&
    Number(value.order) >= 0 &&
    Number(value.order) <= 1_000_000 &&
    typeof value.visible === "boolean"
  );
}

function isPlainRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value && typeof value === "object" && !Array.isArray(value));
}

function exactKeys(value: Record<string, unknown>, keys: string[]): boolean {
  return (
    Object.keys(value).length === keys.length &&
    keys.every((key) => Object.hasOwn(value, key))
  );
}

/** 仅接受合同明确给出的布尔值；缺失或非法值维持未知。 */
export function mapTransactionRestartRequired(output: unknown): boolean | null {
  if (!output || typeof output !== "object" || !("restartRequired" in output))
    return null;
  const value = (output as { restartRequired?: unknown }).restartRequired;
  return typeof value === "boolean" ? value : null;
}

export type ToolCatalogCapabilityState = "missing" | "available" | "unknown";

/** ToolView.restartRequired 表示 catalog 能力是否缺失，不表示运行版本状态。 */
export function mapToolCatalogCapabilityState(
  restartRequired: unknown,
): ToolCatalogCapabilityState {
  if (restartRequired === true) return "missing";
  if (restartRequired === false) return "available";
  return "unknown";
}

export type TransactionDaemonState =
  "restart-required" | "owned-daemon-restarted" | "unknown";

/** output.restartRequired 表示本次事务后的 daemon 装配/重连结果。 */
export function mapTransactionDaemonState(
  output: unknown,
): TransactionDaemonState {
  const restartRequired = mapTransactionRestartRequired(output);
  if (restartRequired === true) return "restart-required";
  if (restartRequired === false) return "owned-daemon-restarted";
  return "unknown";
}

export function isHubUiEvent(value: unknown): value is HubUiEvent {
  if (!value || typeof value !== "object") return false;
  const event = value as Record<string, unknown>;
  if (
    typeof event.sessionId !== "string" ||
    event.sessionId.length === 0 ||
    !Number.isSafeInteger(event.sequence) ||
    Number(event.sequence) < 1 ||
    (event.operationId !== undefined && typeof event.operationId !== "string")
  )
    return false;
  switch (event.type) {
    case "snapshot.changed":
      return true;
    case "settings.language-changed":
      return (
        hasOnlyKeys(event, ["type", "sessionId", "sequence", "language"]) &&
        (event.language === "zh" || event.language === "en")
      );
    case "tool.update-checked":
      return (
        hasOnlyKeys(event, [
          "type",
          "sessionId",
          "sequence",
          "operationId",
          "invocationId",
          "toolId",
          "installedVersion",
          "latestVersion",
          "updateAvailable",
          "updateCheck",
          "cached",
          "availableCount",
        ]) &&
        isHubUpdateChecked({
          kind: "update-checked",
          toolId: event.toolId as string,
          installedVersion: event.installedVersion as string,
          latestVersion: event.latestVersion as string | null,
          updateAvailable: event.updateAvailable as boolean | null,
          updateCheck: event.updateCheck as HubUpdateCheck,
          cached: event.cached as boolean,
          availableCount: event.availableCount as number,
        })
      );
    case "tool.updates-invalidated":
      return exactKeys(event, ["type", "sessionId", "sequence"]);
    case "catalog.refreshed":
      return (
        exactKeys(event, ["type", "sessionId", "sequence", "data"]) &&
        isCatalogRefreshed(event.data)
      );
    case "app.exit-requested":
      return (
        typeof event.ownership === "string" &&
        typeof event.canStop === "boolean"
      );
    case "operation.accepted":
      return (
        typeof event.operationId === "string" &&
        event.status === "accepted" &&
        typeof event.cancellable === "boolean"
      );
    case "operation.phase":
      return (
        typeof event.operationId === "string" &&
        isOperationStatus(event.status) &&
        isOperationPhase(event.phase) &&
        typeof event.cancellable === "boolean"
      );
    case "operation.progress":
      return (
        typeof event.operationId === "string" &&
        typeof event.progress === "number" &&
        Number.isFinite(event.progress)
      );
    case "operation.log":
      return (
        typeof event.operationId === "string" &&
        typeof event.level === "string" &&
        typeof event.message === "string"
      );
    case "operation.completed":
      return typeof event.operationId === "string" && "output" in event;
    case "operation.failed":
      return (
        typeof event.operationId === "string" && isBridgeError(event.error)
      );
    case "operation.cancelled":
      return (
        typeof event.operationId === "string" &&
        typeof event.invocationId === "string" &&
        (event.error === undefined ||
          event.error === null ||
          isBridgeError(event.error))
      );
    default:
      return false;
  }
}

export function operationArgs(operation: HubOperation): {
  request: HubOperation;
} {
  const request = prepareHubOperation(operation);
  if (request.type === "tool.invoke") {
    if (!isUuidV4(request.invocationId))
      throw invalidRequest(
        request.type,
        "tool.invoke requires a UI-generated UUIDv4 invocationId.",
      );
    if (
      request.timeoutMs !== undefined &&
      (!Number.isInteger(request.timeoutMs) ||
        request.timeoutMs < 1 ||
        request.timeoutMs > 300000)
    )
      throw invalidRequest(
        request.type,
        "timeoutMs must be an integer from 1 to 300000.",
      );
  } else if (request.type === "call.cancel" || request.type === "call.logs") {
    if (!isUuidV4(request.invocationId))
      throw invalidRequest(
        request.type,
        "This call operation requires the original UUIDv4 invocationId.",
      );
  } else if (request.type === "tool.start") {
    if (
      !isUuidV4(request.operationId) ||
      typeof request.toolId !== "string" ||
      request.toolId.trim().length === 0 ||
      !hasOnlyKeys(request, ["type", "operationId", "toolId"])
    )
      throw invalidRequest(
        request.type,
        "tool.start requires a lowercase UUIDv4 operationId and toolId.",
      );
  } else if (request.type === "tool.check-update") {
    if (
      !isUuidV4(request.operationId) ||
      typeof request.toolId !== "string" ||
      request.toolId.trim().length === 0 ||
      !hasOnlyKeys(request, ["type", "operationId", "toolId"])
    )
      throw invalidRequest(
        request.type,
        "tool.check-update requires only a lowercase UUIDv4 operationId and toolId.",
      );
  } else if (request.type === "tool.install") {
    const source = request.source as unknown as Record<string, unknown>;
    const validSource =
      request.source?.kind === "github"
        ? typeof source.url === "string" &&
          isGitHubRepositoryUrl(source.url) &&
          (source.authMode === undefined ||
            source.authMode === "auto" ||
            source.authMode === "anonymous") &&
          (source.revision === undefined ||
            source.revision === null ||
            typeof source.revision === "string") &&
          hasOnlyKeys(source, ["kind", "url", "revision", "authMode"])
        : request.source?.kind === "catalog"
          ? exactKeys(source, [
              "kind",
              "sourceId",
              "observationId",
              "toolId",
              "version",
            ]) &&
            source.kind === "catalog" &&
            isUuidV4(source.sourceId) &&
            isUuidV4(source.observationId) &&
            typeof source.toolId === "string" &&
            /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/.test(source.toolId) &&
            typeof source.version === "string" &&
            source.version.length > 0
          : request.source?.kind === "local" &&
            typeof source.path === "string" &&
            source.path.trim().length > 0 &&
            hasOnlyKeys(source, ["kind", "path"]);
    if (
      !isUuidV4(request.operationId) ||
      !validSource ||
      !hasOnlyKeys(request, ["type", "operationId", "source"])
    )
      throw invalidRequest(
        request.type,
        "tool.install requires a valid source and a lowercase UUIDv4 operationId.",
      );
  } else if (request.type === "autostart.get") {
    if (!hasOnlyKeys(request, ["type"]))
      throw invalidRequest(request.type, "autostart.get accepts no fields.");
  } else if (request.type === "autostart.set") {
    if (
      typeof request.enabled !== "boolean" ||
      !hasOnlyKeys(request, ["type", "enabled"])
    )
      throw invalidRequest(
        request.type,
        "autostart.set requires only enabled:boolean.",
      );
  } else if (
    request.type === "credential.status" ||
    request.type === "credential.save" ||
    request.type === "credential.remove"
  ) {
    const allowedKeys =
      request.type === "credential.save"
        ? ["type", "repository", "token"]
        : ["type", "repository"];
    if (
      typeof request.repository !== "string" ||
      !isGitHubRepositoryUrl(request.repository) ||
      !hasOnlyKeys(request, allowedKeys) ||
      (request.type === "credential.save" &&
        (typeof request.token !== "string" ||
          !isVisibleGitHubToken(request.token)))
    )
      throw invalidRequest(
        request.type,
        request.type === "credential.save"
          ? "credential.save requires a GitHub repository and a visible ASCII token."
          : "Credential status and removal require only a GitHub repository.",
      );
  } else if (request.type === "tool.open-folder") {
    const validFolder =
      request.folder === undefined ||
      request.folder === "release" ||
      request.folder === "repo" ||
      request.folder === "userdata" ||
      request.folder === "cache";
    if (
      typeof request.toolId !== "string" ||
      request.toolId.trim().length === 0 ||
      !validFolder ||
      !hasOnlyKeys(request, ["type", "toolId", "folder"])
    )
      throw invalidRequest(
        request.type,
        "tool.open-folder requires toolId and an optional whitelisted folder kind.",
      );
  } else if (request.type === "tool.set-run-source") {
    if (
      typeof request.toolId !== "string" ||
      request.toolId.trim().length === 0 ||
      (request.runSource !== "release" && request.runSource !== "dev") ||
      !hasOnlyKeys(request, ["type", "toolId", "runSource"])
    )
      throw invalidRequest(
        request.type,
        "tool.set-run-source requires toolId and runSource release or dev.",
      );
  } else if (
    request.type === "storage.gc" ||
    request.type === "storage.clear-cache"
  ) {
    if (
      !isUuidV4(request.operationId) ||
      !hasOnlyKeys(request, ["type", "operationId"])
    )
      throw invalidRequest(
        request.type,
        `${request.type} requires only a lowercase UUIDv4 operationId.`,
      );
  } else if (request.type === "app.request-exit") {
    if (!hasOnlyKeys(request, ["type"]))
      throw invalidRequest(request.type, "app.request-exit accepts no fields.");
  } else if (request.type === "app.exit") {
    if (
      typeof request.stopOwned !== "boolean" ||
      !hasOnlyKeys(request, ["type", "stopOwned"])
    )
      throw invalidRequest(
        request.type,
        "app.exit requires only boolean stopOwned.",
      );
  } else if (request.type === "settings.update") {
    const entries = Object.entries(request.settings);
    if (
      entries.length === 0 ||
      entries.some(([key]) => key !== "logLevel" && key !== "idleTimeoutMs") ||
      (request.settings.logLevel !== undefined &&
        !["trace", "debug", "info", "warn", "error", "off"].includes(
          request.settings.logLevel,
        )) ||
      (request.settings.idleTimeoutMs !== undefined &&
        (!Number.isInteger(request.settings.idleTimeoutMs) ||
          request.settings.idleTimeoutMs < 1 ||
          request.settings.idleTimeoutMs > 86_400_000))
    ) {
      throw invalidRequest(
        request.type,
        "settings must contain a whitelisted value and no unknown fields.",
      );
    }
  } else if (request.type === "settings.set-language") {
    if (
      (request.language !== "zh" && request.language !== "en") ||
      !hasOnlyKeys(request, ["type", "language"])
    )
      throw invalidRequest(
        request.type,
        "settings.set-language accepts only language zh or en.",
      );
  } else if (request.type === "storage.usage") {
    if (!hasOnlyKeys(request, ["type"]))
      throw invalidRequest(request.type, "storage.usage accepts no fields.");
  } else if (request.type === "catalog.get") {
    if (!hasOnlyKeys(request, ["type"]))
      throw invalidRequest(request.type, "catalog.get accepts no fields.");
  } else if (request.type === "catalog.source.add") {
    if (
      !isUuidV4(request.operationId) ||
      !isCatalogSourceConfig(request.source) ||
      !hasOnlyKeys(request, ["type", "operationId", "source"])
    )
      throw invalidRequest(
        request.type,
        "catalog.source.add requires a valid source and UUIDv4 operationId.",
      );
  } else if (request.type === "catalog.source.remove") {
    if (
      !isUuidV4(request.operationId) ||
      !isUuidV4(request.sourceId) ||
      !isUuidV4(request.revision) ||
      !hasOnlyKeys(request, ["type", "operationId", "sourceId", "revision"])
    )
      throw invalidRequest(
        request.type,
        "catalog.source.remove requires only source identity, revision and UUIDv4 operationId.",
      );
  } else if (request.type === "catalog.refresh") {
    if (
      !isUuidV4(request.operationId) ||
      !isUuidV4(request.sourceId) ||
      !hasOnlyKeys(request, ["type", "operationId", "sourceId"])
    )
      throw invalidRequest(
        request.type,
        "catalog.refresh requires only sourceId and UUIDv4 operationId.",
      );
  } else if (request.type === "catalog.set-preferences") {
    const preference = request.preference as unknown as Record<string, unknown>;
    if (
      typeof request.toolId !== "string" ||
      !/^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/.test(request.toolId) ||
      !isUuidV4(request.operationId) ||
      !isPlainRecord(preference) ||
      Object.keys(preference).length === 0 ||
      !hasOnlyKeys(preference, ["pinned", "order", "visible"]) ||
      (preference.pinned !== undefined &&
        typeof preference.pinned !== "boolean") ||
      (preference.visible !== undefined &&
        typeof preference.visible !== "boolean") ||
      (preference.order !== undefined &&
        (!Number.isSafeInteger(preference.order) ||
          Number(preference.order) < 0 ||
          Number(preference.order) > 1_000_000)) ||
      !hasOnlyKeys(request, ["type", "operationId", "toolId", "preference"])
    )
      throw invalidRequest(
        request.type,
        "catalog.set-preferences requires a nonempty whitelisted preference patch.",
      );
  } else if (request.type === "plugin.settings.set") {
    if (
      !isUuidV4(request.operationId) ||
      typeof request.pluginId !== "string" ||
      request.pluginId.length === 0 ||
      typeof request.contributionId !== "string" ||
      request.contributionId.length === 0 ||
      !isPlainRecord(request.settings) ||
      !exactKeys(request.settings, [
        "ownerVersion",
        "expectedRevision",
        "expectedSchema",
        "value",
      ]) ||
      typeof request.settings.ownerVersion !== "string" ||
      request.settings.ownerVersion.length === 0 ||
      !Number.isSafeInteger(request.settings.expectedRevision) ||
      Number(request.settings.expectedRevision) < 0 ||
      !isPlainRecord(request.settings.expectedSchema) ||
      request.settings.expectedSchema.type !== "object" ||
      !isPlainRecord(request.settings.value) ||
      hasSensitivePluginSettingSchema(request.settings.expectedSchema) ||
      !withinJsonBytes(request.settings.expectedSchema, 65_536) ||
      !withinJsonBytes(request.settings.value, 16_384) ||
      !hasOnlyKeys(request, [
        "type",
        "operationId",
        "pluginId",
        "contributionId",
        "settings",
      ])
    )
      throw invalidRequest(
        request.type,
        "plugin.settings.set requires a valid revision-bound ordinary settings value and lowercase UUIDv4 operationId.",
      );
  }
  return { request };
}

/** 在任何状态登记和 IPC 序列化之前，为有副作用的操作准备并验证稳定请求 ID。 */
export function prepareHubOperation(
  operation: HubOperation,
  createId: () => string = createUuidV4,
): HubOperation {
  if (operation.type === "tool.invoke") {
    const invocationId = operation.invocationId ?? createId();
    if (!isUuidV4(invocationId))
      throw invalidRequest(
        operation.type,
        "tool.invoke requires a UI-generated UUIDv4 invocationId.",
      );
    return { ...operation, invocationId };
  }

  switch (operation.type) {
    case "tool.start": {
      const operationId = operation.operationId ?? createId();
      if (!isUuidV4(operationId))
        throw invalidRequest(
          operation.type,
          "tool.start requires a lowercase UUIDv4 operationId.",
        );
      return { ...operation, operationId };
    }
    case "tool.check-update": {
      const operationId = operation.operationId ?? createId();
      if (!isUuidV4(operationId))
        throw invalidRequest(
          operation.type,
          "tool.check-update requires a lowercase UUIDv4 operationId.",
        );
      return { ...operation, operationId };
    }
    case "plugin.settings.set": {
      const operationId = operation.operationId ?? createId();
      if (!isUuidV4(operationId))
        throw invalidRequest(
          operation.type,
          "plugin.settings.set requires a lowercase UUIDv4 operationId.",
        );
      return { ...operation, operationId };
    }
    case "catalog.source.add":
    case "catalog.source.remove":
    case "catalog.refresh":
    case "catalog.set-preferences": {
      const operationId = operation.operationId ?? createId();
      if (!isUuidV4(operationId))
        throw invalidRequest(
          operation.type,
          `${operation.type} requires a lowercase UUIDv4 operationId.`,
        );
      return { ...operation, operationId };
    }
    case "tool.install":
    case "tool.upgrade":
    case "tool.rollback":
    case "tool.uninstall":
    case "plugin.set-enabled":
    case "storage.gc":
    case "storage.clear-cache": {
      const operationId = operation.operationId ?? createId();
      if (!isUuidV4(operationId))
        throw invalidRequest(
          operation.type,
          "This operation requires a UI-generated UUIDv4 operationId.",
        );
      return { ...operation, operationId };
    }
    case "call.cancel":
    case "call.logs":
      if (!isUuidV4(operation.invocationId))
        throw invalidRequest(
          operation.type,
          "This call operation requires the original UUIDv4 invocationId.",
        );
      return operation;
    case "snapshot.refresh":
    case "settings.update":
    case "settings.set-language":
    case "tool.open-folder":
    case "tool.set-run-source":
    case "app.request-exit":
    case "app.exit":
    case "autostart.get":
    case "autostart.set":
    case "credential.status":
    case "credential.save":
    case "credential.remove":
    case "storage.usage":
    case "catalog.get":
      return operation;
  }
}

function isUuidV4(value: unknown): value is string {
  return (
    typeof value === "string" &&
    /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(
      value,
    )
  );
}

function hasOnlyKeys(value: object, allowed: string[]): boolean {
  return Object.keys(value).every((key) => allowed.includes(key));
}

function createUuidV4(): string {
  if (typeof globalThis.crypto?.randomUUID === "function")
    return globalThis.crypto.randomUUID();
  const bytes = globalThis.crypto.getRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  const hex = [...bytes].map((value) => value.toString(16).padStart(2, "0"));
  return `${hex.slice(0, 4).join("")}-${hex.slice(4, 6).join("")}-${hex.slice(6, 8).join("")}-${hex.slice(8, 10).join("")}-${hex.slice(10).join("")}`;
}

function invalidRequest(operation: string, message: string): HubDataError {
  return new HubDataError("invalid-input", message, "invalid_input", operation);
}

export function isHubExecuteReceipt(
  value: unknown,
): value is HubExecuteReceipt {
  if (!value || typeof value !== "object" || !("kind" in value)) return false;
  const receipt = value as Record<string, unknown>;
  switch (receipt.kind) {
    case "accepted":
      return (
        typeof receipt.operationId === "string" &&
        receipt.status === "accepted" &&
        typeof receipt.cancellable === "boolean" &&
        (receipt.invocationId === undefined ||
          receipt.invocationId === null ||
          typeof receipt.invocationId === "string")
      );
    case "cancel-requested":
      return (
        typeof receipt.operationId === "string" &&
        isUuidV4(receipt.invocationId) &&
        receipt.status === "cancel-requested" &&
        receipt.cancellable === false
      );
    case "terminal":
      return (
        typeof receipt.operationId === "string" &&
        (receipt.status === "completed" ||
          receipt.status === "failed" ||
          receipt.status === "cancelled")
      );
    case "logs":
      return (
        typeof receipt.operationId === "string" &&
        Array.isArray(receipt.entries) &&
        typeof receipt.truncated === "boolean" &&
        Number.isSafeInteger(receipt.dropped) &&
        Number(receipt.dropped) >= 0 &&
        receipt.entries.every((entry) =>
          Boolean(
            entry &&
            typeof entry === "object" &&
            "level" in entry &&
            typeof entry.level === "string" &&
            "message" in entry &&
            typeof entry.message === "string",
          ),
        )
      );
    case "refreshed":
      return true;
    case "settings-updated": {
      const settings = receipt.settings as Record<string, unknown> | undefined;
      return (
        typeof receipt.restartRequired === "boolean" &&
        Boolean(settings) &&
        ["trace", "debug", "info", "warn", "error", "off"].includes(
          settings?.logLevel as string,
        ) &&
        Number.isSafeInteger(settings?.idleTimeoutMs) &&
        Number(settings?.idleTimeoutMs) >= 1 &&
        Number(settings?.idleTimeoutMs) <= 86_400_000
      );
    }
    case "language-updated":
      return (
        exactKeys(receipt, ["kind", "language", "restartRequired"]) &&
        (receipt.language === "zh" || receipt.language === "en") &&
        receipt.restartRequired === false
      );
    case "folder-open-requested":
      return (
        hasOnlyKeys(receipt, ["kind", "toolId", "version", "folder"]) &&
        typeof receipt.toolId === "string" &&
        typeof receipt.version === "string" &&
        (receipt.folder === undefined ||
          receipt.folder === "release" ||
          receipt.folder === "repo" ||
          receipt.folder === "userdata" ||
          receipt.folder === "cache")
      );
    case "tool-run-source-updated":
      return (
        exactKeys(receipt, ["kind", "toolId", "runSource"]) &&
        typeof receipt.toolId === "string" &&
        receipt.toolId.length > 0 &&
        (receipt.runSource === "release" || receipt.runSource === "dev")
      );
    case "exit-confirmation":
      return (
        typeof receipt.ownership === "string" &&
        typeof receipt.canStop === "boolean"
      );
    case "exit-ready":
      return typeof receipt.stopOwned === "boolean";
    case "autostart-status":
      return typeof receipt.enabled === "boolean" && receipt.available === true;
    case "credential-status":
      return typeof receipt.present === "boolean";
    case "storage-usage":
      return isStorageUsageReceipt(receipt);
    case "catalog":
      return isCatalogResponse(receipt);
    default:
      return false;
  }
}

function mapCall(call: DesktopSnapshotWire["calls"][number]): HubCall {
  return {
    id: call.id,
    operationId: call.operationId ?? undefined,
    invocationId: call.invocationId ?? undefined,
    tool: call.tool,
    caller: call.caller,
    capability: call.capability,
    status: normalizeCallStatus(call.status),
    duration: formatDuration(call.durationMs),
    durationMs: call.durationMs,
    time: call.startedAt,
    cancellable: call.cancellable,
  };
}

function normalizeCallStatus(status: string): HubCall["status"] {
  if (
    status === "accepted" ||
    status === "running" ||
    status === "cancel-requested" ||
    status === "completed" ||
    status === "failed" ||
    status === "cancelled" ||
    status === "unknown"
  )
    return status;
  if (status === "success") return "success";
  return "failed";
}

function isOperationStatus(value: unknown): value is OperationStatus {
  return (
    value === "accepted" ||
    value === "running" ||
    value === "cancel-requested" ||
    value === "completed" ||
    value === "failed" ||
    value === "cancelled" ||
    value === "unknown"
  );
}

function isOperationPhase(value: unknown): value is OperationPhase {
  return (
    value === "queued" ||
    value === "running" ||
    value === "reconciling" ||
    value === "completed" ||
    value === "failed" ||
    value === "cancelled" ||
    value === "unknown"
  );
}

function isBridgeError(value: unknown): value is HubBridgeError {
  return (
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    typeof value.code === "string" &&
    "message" in value &&
    typeof value.message === "string"
  );
}

function schemaSummary(schema: unknown): string {
  if (!schema || typeof schema !== "object") return "JSON";
  const properties = (schema as { properties?: Record<string, unknown> })
    .properties;
  return properties ? Object.keys(properties).join(", ") || "{}" : "JSON";
}

function isEngineLogEntryWire(value: unknown): value is HubEngineLogEntry {
  return (
    isPlainRecord(value) &&
    exactKeys(value, ["id", "timestamp", "level", "source", "message"]) &&
    typeof value.id === "string" &&
    value.id.length > 0 &&
    value.id.length <= 256 &&
    (value.timestamp === null ||
      (typeof value.timestamp === "string" && value.timestamp.length <= 64)) &&
    typeof value.level === "string" &&
    value.level.length > 0 &&
    value.level.length <= 32 &&
    typeof value.source === "string" &&
    value.source.length > 0 &&
    value.source.length <= 256 &&
    typeof value.message === "string" &&
    value.message.length <= 8192
  );
}

function formatDuration(durationMs: number): string {
  const seconds = Math.max(0, Math.floor(durationMs / 1000));
  return `${String(Math.floor(seconds / 60)).padStart(2, "0")}:${String(seconds % 60).padStart(2, "0")}`;
}

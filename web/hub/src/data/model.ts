export type Localized = { zh: string; en: string };
export type ToolState = "installed" | "update" | "available";
export type ToolRunSource = "release" | "dev";
export type ToolFolderKind = "release" | "repo" | "userdata" | "cache";
export type HubStatus = "connected" | "offline" | "loading" | "unavailable";
export type OperationStatus =
  | "accepted"
  | "running"
  | "cancel-requested"
  | "completed"
  | "failed"
  | "cancelled"
  | "unknown";
export type OperationPhase =
  | "queued"
  | "running"
  | "reconciling"
  | "completed"
  | "failed"
  | "cancelled"
  | "unknown";
export type InstallSource =
  | {
      kind: "github";
      url: string;
      revision?: string | null;
      authMode?: "auto" | "anonymous";
    }
  | { kind: "local"; path: string };
export type InstallSourceKind = InstallSource["kind"];
export type HubInstallSourceKind = InstallSourceKind | "catalog";
export type CatalogSourceConfig =
  | { kind: "local"; location: string }
  | {
      kind: "github";
      location: string;
      ref?: string | null;
      authMode?: "auto" | "anonymous";
    };
export type CatalogInstallSource = {
  kind: "catalog";
  sourceId: string;
  observationId: string;
  toolId: string;
  version: string;
};
export type ToolInstallSource = InstallSource | CatalogInstallSource;

export interface HubCatalogSource {
  sourceId: string;
  revision: string;
  config: CatalogSourceConfig;
  status: "not-refreshed" | "ready" | "error";
  observationId: string | null;
  attemptedAtMs: number | null;
  observedAtMs: number | null;
  stale: boolean;
  error: string | null;
  itemCount: number;
}

export interface HubCatalogItem {
  sourceId: string;
  observationId: string;
  toolId: string;
  version: string;
  name: string;
  description: string;
  category: string | null;
  platforms: string[];
  installed: boolean;
  currentVersion: string | null;
  installable: boolean;
  platformStatus: "supported" | "unsupported";
  stale: boolean;
  preference: { pinned: boolean; order: number; visible: boolean };
}

export interface HubCatalog {
  kind: "catalog";
  readAtMs: number;
  sources: HubCatalogSource[];
  items: HubCatalogItem[];
}

export interface HubCatalogSummary {
  state: "not-loaded" | "loaded" | "error";
  sourceCount: number | null;
  itemCount: number | null;
  notRefreshedCount?: number;
  errorCount?: number;
  staleSourceCount?: number;
  error?: { code: "storage_error"; message: string };
  explicitRefreshOnly: true;
  maximumSources?: 32;
  maximumSourceItems?: 1000;
  maximumCachedItems?: 10000;
  maximumCachedBytes?: 1048576;
  refreshThrottleMs?: 15000;
  freshnessMs?: 300000;
}

export interface HubCatalogRefreshed {
  kind: "catalog-refreshed";
  sourceId: string;
  revision: string;
  status: "not-refreshed" | "ready" | "error";
  observationId: string | null;
  attemptedAtMs: number | null;
  observedAtMs: number | null;
  stale: boolean;
  cached: boolean;
  error: string | null;
  itemCount: number;
}

export interface HubTool {
  id: string;
  name: Localized;
  description: Localized;
  category: Localized;
  version: string;
  latestVersion?: string | null;
  updateAvailable?: boolean | null;
  updateCheck?: HubUpdateCheck;
  /** native 提示实例需重启；null/缺失代表运行实例状态未上报。 */
  restartRequired?: boolean | null;
  state: ToolState;
  runSource?: ToolRunSource;
  hasRelease?: boolean;
  hasRepo?: boolean;
  shimPath?: string;
  icon?: string | null;
  initials: string;
  accent: "blue" | "green" | "violet" | "amber";
  publisher: string | Localized | null;
  source?: {
    kind: InstallSourceKind | "unknown";
    location: string | null;
    revision: string | null;
  };
  canUpgrade?: boolean;
  installedVersions?: Array<{
    version: string;
    current: boolean;
    installedAt: string | null;
  }>;
  updated: string;
  size: string;
  capabilities: Array<{
    name: string;
    description: Localized;
    input: string;
    output: string;
    inputSchema?: unknown;
    outputSchema?: unknown;
  }>;
  dependencies: string[];
  preference?: { pinned: boolean; order: number; visible: boolean };
  resources?: HubToolResourceSample;
  configuration?: {
    schemaAvailable: false;
    editable: false;
    reason: "tool-settings-schema-not-declared";
  };
}

export interface HubToolResourceSample {
  state: "available" | "warming-up" | "unknown";
  reason: string | null;
  ownerVersion: string | null;
  runtimeId: string | null;
  processId: number | null;
  spawnObservedAtMs: number | null;
  osStartedAtMs: number | null;
  sampledAtMs: number | null;
  cpuTimeMs: number | null;
  cpuPercent: number | null;
  cpuScope: "owned-process-tree" | null;
  memoryBytes: number | null;
  peakWorkingSetBytes?: number | null;
  memoryScope?: "owned-process" | null;
  memoryState?: "available" | "unknown";
  memoryReason: string | null;
}

export interface HubResourceMonitoring {
  supported: boolean;
  minimumIntervalMs: number;
  maxSamples: number;
  cpuSource: "windows-job" | "unavailable";
  memorySupported: boolean;
  memoryKind?: "working-set";
  memoryPeakField?: "peakWorkingSetBytes";
  memoryScope?: "owned-process";
  osStartTimeSupported: false;
  truncated: boolean;
  cpuNormalization: "single-core";
}

export type HubStorageKey =
  | "repos"
  | "releases"
  | "store"
  | "tools"
  | "cache"
  | "userdata"
  | "data"
  | "plugins"
  | "logs"
  | "desktop";

export interface HubStorageItem {
  key: HubStorageKey;
  state: "complete" | "missing" | "partial" | "unavailable";
  reason: string | null;
  logicalBytes: number | null;
  observedBytes: number;
  files: number;
  directories: number;
  rejected: number;
}

export interface HubStorageUsage {
  kind: "storage-usage";
  state: "complete" | "partial";
  usedBytes: number | null;
  observedBytes: number;
  startedAtMs: number;
  finishedAtMs: number;
  elapsedMs: number;
  stale: false;
  byteSemantics: "logical-per-path";
  atomicSnapshot: false;
  scope: HubStorageKey[];
  maximumEntries: 100000;
  maximumDepth: 32;
  cooperativeBudgetMs: 2000;
  visitedEntries: number;
  items: HubStorageItem[];
}

export type HubStorageUsageObservation =
  | {
      state: "not-measured";
      usedBytes: null;
      stale: true;
      scope: HubStorageKey[];
    }
  | (Omit<HubStorageUsage, "kind" | "stale"> & {
      stale: boolean;
    });

export interface HubUpdateCheck {
  status:
    "not-checked" | "available" | "current" | "unknown" | "error" | "stale";
  checkedAt: number | null;
  expiresAt: number | null;
  error: { code: string; message: string } | null;
}

export interface HubUpdateChecked {
  kind: "update-checked";
  toolId: string;
  installedVersion: string;
  latestVersion: string | null;
  updateAvailable: boolean | null;
  updateCheck: HubUpdateCheck;
  cached: boolean;
  availableCount: number;
}

export interface HubDirectoryEntry {
  toolId: string;
  version: string;
  artifactHash: string | null;
  preference: { pinned: boolean; order: number; visible: boolean };
}

export interface HubUiContributionDescriptor {
  owner: { kind: "tool" | "plugin"; id: string };
  ownerVersion: string;
  contributionId: string;
  kind: "panel" | "menu" | "tool_action";
  placement: "panel" | "main-menu" | "tool-context";
  eligibleToolIds: string[];
  title: string;
  mountable: false;
  disabledReason: "isolation-pending";
}

export type HubDirectoryPreferencePatch = Partial<
  HubDirectoryEntry["preference"]
>;

export interface HubCall {
  id: string;
  operationId?: string;
  invocationId?: string;
  tool: string;
  caller: string;
  capability: string;
  status: OperationStatus | "success";
  duration: string;
  durationMs?: number;
  time: string;
  cancellable?: boolean;
}

export interface HubPlugin {
  id: string;
  name: string;
  description: Localized;
  version: string;
  state: "enabled" | "disabled";
  extension: string;
  runtimeState?: string;
  error?: string;
  settingsContributions?: Array<{ id: string; title: string }>;
  settingsError?: string | null;
}

export interface HubPluginSettings {
  kind: "plugin-settings";
  pluginId: string;
  contributionId: string;
  ownerVersion: string;
  revision: number;
  savedVersion: string | null;
  schema: Record<string, unknown>;
  value: Record<string, unknown>;
  valid: boolean;
  schemaMatches: boolean;
  restartRequired: boolean;
  applyState: "stopped" | "running-current" | "restart-required";
}

export interface HubPluginSettingsUpdated {
  kind: "plugin-settings-updated";
  pluginId: string;
  contributionId: string;
  ownerVersion: string;
  revision: number;
  restartRequired: boolean;
  applyState: "stopped" | "running-current" | "restart-required";
}

export interface HubSettings {
  status: HubStatus;
  reconciling?: boolean;
  theme?: "light" | "dark";
  language?: "zh" | "en" | null;
  languageError?: { code: "storage_error"; message: string } | null;
  resourceMonitoring?: HubResourceMonitoring;
  catalog?: HubCatalogSummary;
  storageUsage?: HubStorageUsageObservation;
  storagePath?: string;
  storageUsedBytes?: number;
  storageLimitBytes?: number;
  logLevel?: string;
  configuredLogLevel?: string;
  idleTimeoutMs?: number;
  settingsError?: { code: string; message: string };
  customUi?: {
    enabled: boolean;
    nativeImplemented?: boolean;
    isolation?: "pending-webview-verification";
    contributionsError?: "unavailable" | null;
    contributionSource?: "all-kinds" | "legacy-panels" | "unavailable";
  };
  capabilities: HubCapability[];
  installSources: HubInstallSourceKind[];
}

export interface HubOperationLog {
  level: string;
  message: string;
}

export interface HubOperationRecord {
  id: string;
  operationId: string;
  invocationId: string | null;
  toolId: string | null;
  type: HubOperation["type"];
  status: OperationStatus;
  phase: OperationPhase;
  cancellable: boolean;
  cancelReason: string | null;
  startedAt: string;
  finishedAt: string | null;
  output?: unknown;
  error?: HubBridgeError | null;
}

export interface HubEngineLogEntry {
  id: string;
  timestamp: string | null;
  level: string;
  source: string;
  message: string;
}

export interface HubSnapshot {
  status: HubStatus;
  appVersion?: string;
  debugBuild?: boolean;
  sessionId: string;
  sequence: number;
  tools: HubTool[];
  connectedToolIds: string[];
  calls: HubCall[];
  activeCalls: HubCall[];
  operations: HubOperationRecord[];
  engineLogs?: HubEngineLogEntry[];
  plugins: HubPlugin[];
  uiContributions?: HubUiContributionDescriptor[];
  settings: HubSettings;
}

export interface HubBridgeError {
  code: string;
  message: string;
  operation?: string;
  rpcCode?: number;
  operationId?: string;
  invocationId?: string;
}

export type HubOperation =
  | { type: "tool.start"; operationId?: string; toolId: string }
  | { type: "tool.check-update"; operationId?: string; toolId: string }
  | { type: "tool.open-folder"; toolId: string; folder?: ToolFolderKind }
  | {
      type: "tool.set-run-source";
      toolId: string;
      runSource: ToolRunSource;
    }
  | { type: "app.request-exit" }
  | { type: "app.exit"; stopOwned: boolean }
  | { type: "autostart.get" }
  | { type: "autostart.set"; enabled: boolean }
  | { type: "credential.status" | "credential.remove"; repository: string }
  | { type: "credential.save"; repository: string; token: string }
  | { type: "tool.install"; operationId?: string; source: ToolInstallSource }
  | { type: "catalog.get" }
  | {
      type: "catalog.source.add";
      operationId?: string;
      source: CatalogSourceConfig;
    }
  | {
      type: "catalog.source.remove";
      operationId?: string;
      sourceId: string;
      revision: string;
    }
  | { type: "catalog.refresh"; operationId?: string; sourceId: string }
  | {
      type: "catalog.set-preferences";
      operationId?: string;
      toolId: string;
      preference: HubDirectoryPreferencePatch;
    }
  | {
      type: "tool.upgrade" | "tool.rollback" | "tool.uninstall";
      operationId?: string;
      toolId: string;
    }
  | {
      type: "tool.invoke";
      invocationId?: string;
      capability: string;
      input: Record<string, unknown>;
      timeoutMs?: number;
    }
  | { type: "call.cancel" | "call.logs"; invocationId: string }
  | {
      type: "plugin.set-enabled";
      operationId?: string;
      pluginId: string;
      enabled: boolean;
    }
  | {
      type: "plugin.settings.set";
      operationId?: string;
      pluginId: string;
      contributionId: string;
      settings: {
        ownerVersion: string;
        expectedRevision: number;
        expectedSchema: Record<string, unknown>;
        value: Record<string, unknown>;
      };
    }
  | { type: "storage.gc"; operationId?: string }
  | { type: "storage.clear-cache"; operationId?: string }
  | {
      type: "settings.update";
      settings: {
        logLevel?: "trace" | "debug" | "info" | "warn" | "error" | "off";
        idleTimeoutMs?: number;
      };
    }
  | { type: "settings.set-language"; language: "zh" | "en" }
  | { type: "storage.usage" }
  | { type: "snapshot.refresh" };

export type HubCapability =
  | HubOperation["type"]
  | "plugin.settings.get"
  | "directory.get"
  | "directory.set-preferences";

export type HubExecuteReceipt =
  | {
      kind: "accepted";
      operationId: string;
      invocationId?: string | null;
      status: "accepted";
      cancellable: boolean;
      cancelReason?: string | null;
    }
  | {
      kind: "cancel-requested";
      operationId: string;
      invocationId: string;
      status: "cancel-requested";
      cancellable: false;
    }
  | {
      kind: "terminal";
      operationId: string;
      invocationId?: string | null;
      status: "completed" | "failed" | "cancelled";
      output?: unknown;
      error?: HubBridgeError | null;
    }
  | {
      kind: "logs";
      operationId: string;
      invocationId: string;
      entries: HubOperationLog[];
      truncated: boolean;
      dropped: number;
    }
  | { kind: "refreshed" }
  | {
      kind: "folder-open-requested";
      toolId: string;
      version: string;
      folder?: ToolFolderKind;
    }
  | {
      kind: "tool-run-source-updated";
      toolId: string;
      runSource: ToolRunSource;
    }
  | { kind: "exit-confirmation"; ownership: string; canStop: boolean }
  | { kind: "exit-ready"; stopOwned: boolean }
  | { kind: "autostart-status"; enabled: boolean; available: true }
  | { kind: "credential-status"; present: boolean }
  | {
      kind: "settings-updated";
      settings: { logLevel: string; idleTimeoutMs: number };
      restartRequired: boolean;
    }
  | {
      kind: "language-updated";
      language: "zh" | "en";
      restartRequired: false;
    }
  | HubStorageUsage
  | HubCatalog;

export type HubOperationResult = HubExecuteReceipt;

export type HubErrorKind =
  | "offline"
  | "permission"
  | "not-found"
  | "invalid-input"
  | "conflict"
  | "cancelled"
  | "storage"
  | "unavailable"
  | "unknown";

export class HubDataError extends Error {
  readonly kind: HubErrorKind;
  readonly code?: string;
  readonly operation?: string;
  readonly operationId?: string;
  readonly invocationId?: string;

  constructor(
    kind: HubErrorKind,
    message: string,
    code?: string,
    operation?: string,
    operationId?: string,
    invocationId?: string,
  ) {
    super(message);
    this.kind = kind;
    this.code = code;
    this.operation = operation;
    this.operationId = operationId;
    this.invocationId = invocationId;
    this.name = "HubDataError";
  }
}

export interface HubDataProvider {
  readonly source: "demo" | "desktop";
  getSnapshot(): Promise<HubSnapshot>;
  execute(operation: HubOperation): Promise<HubOperationResult>;
  subscribe?(listener: (event: HubUiEvent) => void): Promise<() => void>;
  getDirectory?(): Promise<HubDirectoryEntry[]>;
  getCatalog?(): Promise<HubCatalog>;
  setDirectoryPreferences?(input: {
    toolId: string;
    preference: HubDirectoryPreferencePatch;
  }): Promise<HubDirectoryEntry[]>;
  getPluginSettings?(input: {
    pluginId: string;
    contributionId: string;
  }): Promise<HubPluginSettings>;
}

export interface HubUiEventBase {
  sessionId: string;
  sequence: number;
  operationId?: string;
  invocationId?: string | null;
}

export type HubUiEvent =
  | (HubUiEventBase & {
      type: "snapshot.changed";
    })
  | (HubUiEventBase & {
      type: "app.exit-requested";
      ownership: string;
      canStop: boolean;
    })
  | (HubUiEventBase & {
      type: "settings.language-changed";
      language: "zh" | "en";
    })
  | (HubUiEventBase &
      Omit<HubUpdateChecked, "kind"> & { type: "tool.update-checked" })
  | (HubUiEventBase & { type: "tool.updates-invalidated" })
  | (HubUiEventBase & {
      type: "catalog.refreshed";
      data: HubCatalogRefreshed;
    })
  | (HubUiEventBase & {
      type: "operation.accepted";
      operationId: string;
      invocationId?: string | null;
      status: "accepted";
      cancellable: boolean;
      cancelReason?: string | null;
    })
  | (HubUiEventBase & {
      type: "operation.phase";
      operationId: string;
      invocationId?: string | null;
      status: OperationStatus;
      phase: OperationPhase;
      cancellable: boolean;
      cancelReason?: string | null;
      message?: string | null;
    })
  | (HubUiEventBase & {
      type: "operation.progress";
      operationId: string;
      invocationId?: string | null;
      progress: number;
      message?: string | null;
    })
  | (HubUiEventBase & {
      type: "operation.log";
      operationId: string;
      invocationId?: string | null;
      level: string;
      message: string;
      truncated?: boolean;
      dropped?: number;
    })
  | (HubUiEventBase & {
      type: "operation.completed";
      operationId: string;
      invocationId?: string | null;
      output: unknown;
    })
  | (HubUiEventBase & {
      type: "operation.failed";
      operationId: string;
      invocationId?: string | null;
      error: HubBridgeError;
    })
  | (HubUiEventBase & {
      type: "operation.cancelled";
      operationId: string;
      invocationId: string;
      error?: HubBridgeError | null;
    });

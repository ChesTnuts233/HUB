/*
 * 约束简报：
 * 1. 内容层级：
 *    - 主层级：自绘窗口标题（HUB）、当前视图核心列表/详情任务、底部 Console 最新核心日志。
 *    - 次层级：工具版本与能力、调用状态、日志级别与来源、插件与设置表单项。
 *    - 三级信息：工具/调用/插件 ID、精确时间戳、版本号小字。
 * 2. 操作层级：
 *    - 「应用」插件列表页唯一实心主按钮为「添加工具」（一键复制 AI 接入文档至剪贴板）。
 *    - 其余动作按频率采用描边 secondary 或轻量 quiet 按钮。
 * 3. 设计令牌：
 *    - 严格复用 @hub/ui tokens.css 的字号（12–24px）、间距（4/8/12/16/24/32px）、圆角（12px）与冷灰/主色语义变量，浅色与深色均满足 WCAG 对比度。
 */
import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent as ReactDragEvent,
  type MouseEvent as ReactMouseEvent,
} from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Field,
  Icon,
  LogViewer,
  Notice,
  SchemaForm,
  type IconName,
} from "@hub/ui";
import { demoProvider, type HubTool } from "./data/demo-provider.js";
import {
  HubDataError,
  type HubDataProvider,
  type HubEngineLogEntry,
  type HubErrorKind,
  type HubOperation,
  type HubPlugin,
  type HubSnapshot,
} from "./data/model.js";
import {
  createHubDataProvider,
  isDesktopRuntime,
} from "./data/tauri-provider.js";
import {
  mapToolCatalogCapabilityState,
  mapTransactionDaemonState,
  prepareHubOperation,
} from "./data/desktop-contract.js";
import {
  applyHubEvent,
  applyReceipt,
  emptyOperationStore,
  failOperationSubmission,
  findPendingOperationForTarget,
  markStoreOffline,
  reconcileSnapshot,
  registerOperationSubmission,
  shouldCommitSnapshot,
  type OperationActivity,
  type OperationStore,
} from "./data/operation-state.js";
import { SnapshotLifecycle } from "./data/snapshot-lifecycle.js";
import {
  autoUpdateIdentityKey,
  selectAutoUpdateCheckToolIds,
  toolUpdatePresentation,
} from "./data/tool-update.js";
import {
  hasSettledOperationState,
  mayUpdateOperationNotice,
  resolveOperationFeedbackNotice,
  runOperationRequest,
  type OperationFeedbackNotice,
} from "./data/operation-feedback.js";
import {
  canUpgradeFromSource,
  hasRollbackVersion,
  launchOperationFor,
  rollbackOperationFor,
  upgradeOperationFor,
} from "./data/tool-actions.js";
import {
  orderCatalogTools,
  readCatalogPreferences,
  reorderCatalogTools,
  saveCatalogPreferences,
  type CatalogPreferences,
} from "./data/catalog-preferences.js";
import {
  applyDirectoryEntries,
  catalogPreferencesFromTools,
  DirectoryPreferenceController,
  persistDirectoryDragReorder,
  planDirectoryDragReorder,
  reorderToolsByDrag,
} from "./data/directory-preferences.js";
import {
  buildAiToolIntegrationDoc,
  buildAiToolPublishDoc,
  copyTextToClipboard,
} from "./data/ai-integration-doc.js";
import {
  BUILTIN_APPS_PLUGIN_ID,
  BUILTIN_LOGS_PLUGIN_ID,
  collectEngineLogs,
  filterEngineLogs,
  isBuiltinPluginId,
  mergeHubPlugins,
  normalizeLogLevel,
  readBuiltinPluginState,
  saveBuiltinPluginState,
  type BuiltinPluginState,
  type LogLevelFilter,
} from "./data/builtin-plugins.js";
import { UiContributionList } from "./UiContributionList.js";
import { PluginSettingsPanel } from "./PluginSettingsPanel.js";
import { ToolResourcePanel } from "./ToolResourcePanel.js";
import { settingsPatchFromDraft } from "./data/settings-form.js";
import { runSettingsUpdateRequest } from "./data/settings-update.js";
import {
  LanguagePreferenceController,
  applyCurrentLanguageEvent,
  runLanguageSaveRequest,
  type LanguagePreferenceState,
} from "./data/language-preference.js";
import { StorageUsagePanel } from "./StorageUsagePanel.js";
import {
  selectStorageUsageObservation,
  scheduleStorageUsageExpiry,
  StorageUsageCoordinator,
  type StorageUsageResult,
} from "./data/storage-usage.js";
import { describeStorageUsage } from "./data/storage-description.js";
import { selectCurrentRuntimeVersion } from "./data/runtime-version.js";
import {
  emptySystemActionViewState,
  dispatchCredentialSave,
  isGitHubRepositoryUrl,
  isSystemActionAvailable,
  isVisibleGitHubToken,
  runSystemActionRequest,
  systemActionBlockReason,
  systemActionKey,
  type HubSystemAction,
  type SystemActionViewState,
} from "./data/system-actions.js";
import {
  exitChoices,
  readNewExitConfirmationEvent,
  isAllowedDuringExit,
  runExitConfirmationRequest,
  runExitPreparationRequest,
  type ExitConfirmation,
} from "./data/exit-flow.js";
import {
  schemaValidationMessage,
  translate,
  translateCount,
  type Language,
} from "./i18n.js";

type Page = "apps" | "logs" | "plugins" | "settings";
type LogsSubTab = "calls" | "hub-logs";
type Theme = "light" | "dark";
type CopyKey = Parameters<typeof translate>[1];
type NoticeState = OperationFeedbackNotice;

function readPreference<T extends string>(
  key: string,
  allowed: T[],
  fallback: T,
): T {
  try {
    const stored = window.localStorage.getItem(key);
    return allowed.includes(stored as T) ? (stored as T) : fallback;
  } catch {
    return fallback;
  }
}

function browserStorage() {
  try {
    return {
      getItem: (key: string) => window.localStorage.getItem(key),
      setItem: (key: string, value: string) =>
        window.localStorage.setItem(key, value),
    };
  } catch {
    return null;
  }
}

function hasToolUpdate(tool: HubTool): boolean {
  return tool.state === "update" || tool.updateAvailable === true;
}

function ToolMark({ tool, large = false }: { tool: HubTool; large?: boolean }) {
  const hasIcon =
    typeof tool.icon === "string" && tool.icon.startsWith("data:image/");
  return (
    <span
      className={
        "tool-mark tool-mark--" +
        tool.accent +
        (large ? " tool-mark--large" : "") +
        (hasIcon ? " tool-mark--image" : "")
      }
      aria-hidden="true"
    >
      {hasIcon ? (
        <img
          className="tool-mark__img"
          src={tool.icon!}
          alt=""
          draggable={false}
        />
      ) : (
        tool.initials
      )}
    </span>
  );
}

function updateCheckStatusCopyKey(
  status: ReturnType<typeof toolUpdatePresentation>["status"],
): CopyKey {
  switch (status) {
    case "available":
      return "updateCheckAvailable";
    case "current":
      return "updateCheckCurrent";
    case "unknown":
      return "updateCheckUnknown";
    case "error":
      return "updateCheckError";
    case "stale":
      return "updateCheckStale";
    case "not-checked":
      return "updateCheckNotChecked";
    case "unavailable":
      return "updateCheckUnavailable";
    case "not-reported":
      return "updateCheckNotReported";
  }
}

function errorTitle(kind: HubErrorKind, t: (key: CopyKey) => string): string {
  switch (kind) {
    case "offline":
      return t("serviceOffline");
    case "permission":
      return t("permissionDenied");
    case "invalid-input":
      return t("invalidRequest");
    case "not-found":
      return t("resourceMissing");
    case "conflict":
      return t("operationConflict");
    case "cancelled":
      return t("operationCancelled");
    case "unavailable":
      return t("desktopUnavailable");
    default:
      return t("operationFailed");
  }
}

function errorBody(error: HubDataError, t: (key: CopyKey) => string) {
  switch (error.code) {
    case "offline":
    case "invalid_endpoint":
      return t("offlineBody");
    case "permission":
      return t("permissionBody");
    case "not_found":
      return t("notFoundBody");
    case "invalid_input":
      return t("invalidRequest");
    case "timeout":
      return t("timeoutBody");
    case "cancelled":
      return t("operationCancelledBody");
    case "storage_error":
      return t("storageErrorBody");
    case "invalid_response":
    case "invalid_manifest":
      return t("invalidResponseBody");
    case "unavailable":
      return t("capabilityUnavailable");
    case "operation_failed":
    case "rpc_error":
      return t("operationFailedBody");
    default:
      return error.message;
  }
}

function operationIdFor(operation: HubOperation): string | undefined {
  if (
    operation.type === "tool.invoke" ||
    operation.type === "call.cancel" ||
    operation.type === "call.logs"
  )
    return operation.invocationId;
  if (operation.type === "snapshot.refresh") return undefined;
  if ("operationId" in operation) return operation.operationId;
  if ("invocationId" in operation) return operation.invocationId;
  return undefined;
}

function requiresEventSubscription(operation: HubOperation): boolean {
  return (
    operation.type === "tool.start" ||
    operation.type === "tool.check-update" ||
    operation.type === "tool.install" ||
    operation.type === "tool.upgrade" ||
    operation.type === "tool.rollback" ||
    operation.type === "tool.uninstall" ||
    operation.type === "tool.invoke" ||
    operation.type === "plugin.set-enabled" ||
    operation.type === "plugin.settings.set" ||
    operation.type === "catalog.source.add" ||
    operation.type === "catalog.source.remove" ||
    operation.type === "catalog.refresh" ||
    operation.type === "catalog.set-preferences" ||
    operation.type === "storage.gc" ||
    operation.type === "storage.clear-cache" ||
    operation.type === "call.cancel"
  );
}

function isCatalogWriteOperation(operation: HubOperation): boolean {
  return (
    operation.type === "catalog.source.add" ||
    operation.type === "catalog.source.remove" ||
    operation.type === "catalog.refresh" ||
    operation.type === "catalog.set-preferences" ||
    (operation.type === "tool.install" && operation.source.kind === "catalog")
  );
}

function logBadgeTone(
  level: string,
): "neutral" | "warning" | "danger" | "info" {
  const normalized = normalizeLogLevel(level);
  if (normalized === "error") return "danger";
  if (normalized === "warn") return "warning";
  if (normalized === "debug" || normalized === "trace") return "info";
  return "neutral";
}

function formatCompactTime(timestamp: string | null): string {
  if (!timestamp) return "—";
  const match = /T(\d{2}:\d{2}:\d{2}(?:\.\d{3})?)/.exec(timestamp);
  return match ? match[1]! : timestamp;
}

export default function App() {
  const desktopRuntime = isDesktopRuntime();
  const [providerMode, setProviderMode] = useState<
    "loading" | "demo" | "desktop" | "unavailable"
  >(desktopRuntime ? "loading" : "demo");
  const [provider, setProvider] = useState<HubDataProvider>(demoProvider);
  const providerRef = useRef(provider);
  providerRef.current = provider;
  const [snapshot, setSnapshot] = useState<HubSnapshot>(() => ({
    status: desktopRuntime ? "loading" : "connected",
    appVersion: "0.1.0",
    tools: desktopRuntime ? [] : demoProvider.listTools(),
    connectedToolIds: desktopRuntime
      ? []
      : [
          "com.hub.asset-exporter",
          "com.hub.batch-renamer",
          "com.hub.scene-inspector",
        ],
    calls: desktopRuntime ? [] : demoProvider.listCalls(),
    activeCalls: desktopRuntime
      ? []
      : demoProvider.listCalls().filter((call) => call.status === "running"),
    operations: [],
    engineLogs: desktopRuntime
      ? []
      : [
          {
            id: "demo-init-1",
            timestamp: "2026-12-01T00:18:10.120Z",
            level: "info",
            source: "hubd",
            message: "daemon ready (installed_tools=3)",
          },
          {
            id: "demo-init-2",
            timestamp: "2026-12-01T00:19:15.880Z",
            level: "error",
            source: "com.hub.scene-inspector",
            message:
              "call com.hub.scene-inspector.scene.scan failed: missing scene node root",
          },
          {
            id: "demo-init-3",
            timestamp: "2026-12-01T00:20:01.032Z",
            level: "info",
            source: "com.hub.asset-exporter",
            message: "exporting scene package (progress 45%)",
          },
        ],
    plugins: desktopRuntime ? [] : demoProvider.listPlugins(),
    sessionId: desktopRuntime ? "loading" : "demo-preview",
    sequence: 0,
    settings: {
      status: desktopRuntime ? "loading" : "connected",
      capabilities: [],
      installSources: [],
    },
  }));
  const snapshotRef = useRef(snapshot);
  const directoryRevisionRef = useRef(0);
  const directoryProviderRef = useRef<HubDataProvider | null>(null);
  const directoryControllerRef = useRef<DirectoryPreferenceController | null>(
    null,
  );
  const autoCheckedKeysRef = useRef(new Set<string>());
  const autoCheckRunningRef = useRef(false);
  const snapshotRequestIdRef = useRef(0);
  const committedSnapshotRequestIdRef = useRef(0);
  const snapshotLifecycleRef = useRef<SnapshotLifecycle | null>(null);
  const tools = snapshot.tools;
  const calls = snapshot.calls;
  const externalPlugins = snapshot.plugins;

  const [builtinPlugins, setBuiltinPlugins] = useState<BuiltinPluginState>(() =>
    readBuiltinPluginState(browserStorage()),
  );
  const [language, setLanguage] = useState<Language>(() =>
    desktopRuntime
      ? "zh"
      : readPreference("hub-preview-language", ["zh", "en"], "zh"),
  );
  const languageControllerRef = useRef<LanguagePreferenceController | null>(
    null,
  );
  if (!languageControllerRef.current)
    languageControllerRef.current = new LanguagePreferenceController(
      desktopRuntime ? "native" : "local",
      language,
    );
  const [languagePreference, setLanguagePreference] =
    useState<LanguagePreferenceState>(languageControllerRef.current.state);
  const languageSavePendingRef = useRef(false);
  const [languageSavePending, setLanguageSavePending] = useState(false);
  const resourceRefreshPendingRef = useRef(false);
  const resourceRefreshAtRef = useRef(0);
  const [resourceRefreshPending, setResourceRefreshPending] = useState(false);
  const [windowRefreshing, setWindowRefreshing] = useState(false);
  const [windowMaximized, setWindowMaximized] = useState(false);
  const storageUsageCoordinatorRef = useRef<StorageUsageCoordinator | null>(
    null,
  );
  if (!storageUsageCoordinatorRef.current)
    storageUsageCoordinatorRef.current = new StorageUsageCoordinator();
  const [storageUsagePending, setStorageUsagePending] = useState(false);
  const [storageUsageError, setStorageUsageError] =
    useState<HubDataError | null>(null);
  const [storageUsageResult, setStorageUsageResult] =
    useState<StorageUsageResult | null>(null);
  const [storageUsageClock, setStorageUsageClock] = useState(0);
  const [theme, setTheme] = useState<Theme>(() =>
    readPreference("hub-preview-theme", ["light", "dark"], "light"),
  );

  const [page, setPage] = useState<Page>(() =>
    builtinPlugins.appsEnabled
      ? "apps"
      : builtinPlugins.logsEnabled
        ? "logs"
        : "plugins",
  );
  const [detailToolId, setDetailToolId] = useState<string | null>(null);
  const [logsTab, setLogsTab] = useState<LogsSubTab>("calls");
  const [consoleExpanded, setConsoleExpanded] = useState(false);
  const [copiedAiDoc, setCopiedAiDoc] = useState(false);
  const copyResetTimerRef = useRef<number | null>(null);

  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("all");
  const [catalogPreferences, setCatalogPreferences] =
    useState<CatalogPreferences>(() =>
      readCatalogPreferences(
        browserStorage() ?? {
          getItem: () => null,
          setItem: () => {},
        },
      ),
    );
  const [notice, setNotice] = useState<NoticeState | null>(null);
  const [savedPreference, setSavedPreference] = useState(false);
  const [settingsUpdatePending, setSettingsUpdatePending] = useState(false);
  const settingsUpdateInFlightRef = useRef(false);
  const [exitConfirmation, setExitConfirmation] =
    useState<ExitConfirmation | null>(null);
  const [exitPending, setExitPending] = useState(false);
  const [exitStillWaiting, setExitStillWaiting] = useState(false);
  const [exitReady, setExitReady] = useState(false);
  const [exitError, setExitError] = useState("");
  const exitPendingRef = useRef(false);
  const exitConfirmationRequestRef = useRef(false);
  const exitEventCursorRef = useRef<{
    sessionId: string;
    sequence: number;
  } | null>(null);
  const [autostartActionState, setAutostartActionState] =
    useState<SystemActionViewState>(emptySystemActionViewState);
  const [credentialActionStates, setCredentialActionStates] = useState<
    Record<string, SystemActionViewState>
  >({});
  const systemActionPendingRef = useRef(new Set<string>());
  const [providerError, setProviderError] = useState<HubDataError | null>(null);
  const [subscriptionError, setSubscriptionError] =
    useState<HubDataError | null>(null);
  const operationStoreRef = useRef<OperationStore>(emptyOperationStore());
  const [operationStore, setOperationStore] = useState(
    operationStoreRef.current,
  );
  const updateOperationStore = (
    update: (current: OperationStore) => OperationStore,
  ) => {
    const next = update(operationStoreRef.current);
    operationStoreRef.current = next;
    setOperationStore(next);
  };

  useEffect(() => {
    if (page === "apps" && !builtinPlugins.appsEnabled) {
      setPage(builtinPlugins.logsEnabled ? "logs" : "plugins");
    } else if (page === "logs" && !builtinPlugins.logsEnabled) {
      setPage(builtinPlugins.appsEnabled ? "apps" : "plugins");
    }
  }, [page, builtinPlugins.appsEnabled, builtinPlugins.logsEnabled]);

  useEffect(() => {
    return () => {
      if (copyResetTimerRef.current !== null)
        window.clearTimeout(copyResetTimerRef.current);
    };
  }, []);

  useEffect(() => {
    if (!desktopRuntime) return;
    let disposed = false;
    let unlistenResize: (() => void) | undefined;
    const win = getCurrentWindow();
    void win
      .isMaximized()
      .then((value) => {
        if (!disposed) setWindowMaximized(value);
      })
      .catch(() => {});
    void win
      .onResized(async () => {
        try {
          const maximized = await win.isMaximized();
          if (!disposed) setWindowMaximized(maximized);
        } catch {
          // 忽略非桌面环境或窗口关闭期间的读取错误
        }
      })
      .then((unlisten) => {
        if (disposed) unlisten();
        else unlistenResize = unlisten;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlistenResize?.();
    };
  }, [desktopRuntime]);

  const commitSnapshot = (nextSnapshot: HubSnapshot, requestId: number) => {
    const observedOperations = operationStoreRef.current;
    if (
      !shouldCommitSnapshot(
        snapshotRef.current,
        nextSnapshot,
        committedSnapshotRequestIdRef.current,
        requestId,
        observedOperations.sessionId,
        observedOperations.sequence,
      )
    ) {
      const current = snapshotRef.current;
      if (
        nextSnapshot.sessionId === current.sessionId &&
        nextSnapshot.settings.reconciling === true &&
        current.settings.reconciling !== true
      ) {
        const reconcilingSnapshot = {
          ...current,
          settings: { ...current.settings, reconciling: true },
        };
        snapshotRef.current = reconcilingSnapshot;
        setSnapshot(reconcilingSnapshot);
      }
      return false;
    }
    snapshotRef.current = nextSnapshot;
    committedSnapshotRequestIdRef.current = requestId;
    directoryRevisionRef.current++;
    if (providerRef.current.source === "desktop") {
      const controller = languageControllerRef.current;
      const supportsNativeLanguage =
        nextSnapshot.settings.status === "connected" &&
        nextSnapshot.settings.capabilities.includes("settings.set-language");
      if (controller && supportsNativeLanguage) controller.setMode("native");
      if (
        controller &&
        nextSnapshot.settings.status === "connected" &&
        !supportsNativeLanguage &&
        controller.state.mode === "native"
      ) {
        controller.setMode("local");
        const fallback = readPreference(
          "hub-preview-language",
          ["zh", "en"],
          "zh",
        );
        const preference = controller.state.dirty
          ? controller.state
          : controller.markLocalSaved(fallback);
        setLanguagePreference(preference);
        setLanguage(preference.selected);
      }
      if (supportsNativeLanguage) {
        const preference = controller?.applySnapshot({
          sessionId: nextSnapshot.sessionId,
          sequence: nextSnapshot.sequence,
          language: nextSnapshot.settings.language,
          languageError: nextSnapshot.settings.languageError ?? null,
        });
        if (preference) {
          setLanguagePreference(preference);
          setLanguage(preference.selected);
        }
      }
    }
    setSnapshot(nextSnapshot);
    updateOperationStore((current) => reconcileSnapshot(current, nextSnapshot));
    return true;
  };

  const refreshSnapshot = async (
    targetProvider: HubDataProvider = provider,
    isActive: () => boolean = () => true,
  ) => {
    const lifecycle = snapshotLifecycleRef.current;
    if (lifecycle && targetProvider === provider) {
      const refreshed = await lifecycle.refresh();
      return refreshed ?? snapshotRef.current;
    }
    const requestId = ++snapshotRequestIdRef.current;
    try {
      const nextSnapshot = await targetProvider.getSnapshot();
      if (isActive() && requestId === snapshotRequestIdRef.current)
        commitSnapshot(nextSnapshot, requestId);
      return snapshotRef.current;
    } catch (error) {
      if (isActive() && requestId === snapshotRequestIdRef.current)
        markSnapshotOffline();
      throw error;
    }
  };

  const replaceSnapshot = (nextSnapshot: HubSnapshot) => {
    snapshotRef.current = nextSnapshot;
    directoryRevisionRef.current++;
    setSnapshot(nextSnapshot);
  };

  const markSnapshotOffline = () => {
    const current = snapshotRef.current;
    replaceSnapshot({
      ...current,
      status: "offline",
      settings: { ...current.settings, status: "offline" },
    });
  };

  if (
    provider.source === "desktop" &&
    provider.getDirectory &&
    provider.setDirectoryPreferences &&
    directoryProviderRef.current !== provider
  ) {
    directoryProviderRef.current = provider;
    directoryControllerRef.current = new DirectoryPreferenceController({
      provider: {
        getDirectory: provider.getDirectory.bind(provider),
        setDirectoryPreferences:
          provider.setDirectoryPreferences.bind(provider),
      },
      getStamp: () => ({
        sessionId: snapshotRef.current.sessionId,
        revision: directoryRevisionRef.current,
        providerKey: providerRef.current,
      }),
      apply: (items) => {
        const current = snapshotRef.current;
        const next = {
          ...current,
          tools: applyDirectoryEntries(current.tools, items),
        };
        snapshotRef.current = next;
        directoryRevisionRef.current++;
        setSnapshot(next);
      },
    });
  }

  const allOperationActivities = Object.values(operationStore.byId).sort(
    (a, b) => b.startedAt.localeCompare(a.startedAt),
  );
  const operationActivities = [
    ...allOperationActivities.filter(
      (item) => !["completed", "failed", "cancelled"].includes(item.status),
    ),
    ...allOperationActivities
      .filter((item) =>
        ["completed", "failed", "cancelled"].includes(item.status),
      )
      .slice(0, 3),
  ].slice(0, 8);
  const pendingOperation = Object.values(operationStore.byId).some(
    (item) => item.submitting,
  );
  const t = (key: CopyKey) => translate(language, key);
  const appVersion = snapshot.appVersion ?? "0.1.0";

  const allPlugins = useMemo(
    () => mergeHubPlugins(builtinPlugins, externalPlugins, appVersion),
    [builtinPlugins, externalPlugins, appVersion],
  );
  const engineLogs = useMemo(
    () => collectEngineLogs(snapshot, operationStore),
    [snapshot, operationStore],
  );

  const updateCheckCapabilityAvailable =
    providerMode === "desktop" &&
    snapshot.settings.capabilities.includes("tool.check-update");
  const pluginSettingsGetAvailable =
    providerMode === "desktop" &&
    snapshot.status === "connected" &&
    snapshot.settings.capabilities.includes("plugin.settings.get") &&
    provider.getPluginSettings !== undefined;
  const pluginSettingsSetAvailable =
    providerMode === "desktop" &&
    snapshot.status === "connected" &&
    snapshot.settings.capabilities.includes("plugin.settings.set");
  const nativeDirectoryAvailable =
    providerMode === "desktop" &&
    snapshot.settings.capabilities.includes("directory.get") &&
    snapshot.settings.capabilities.includes("directory.set-preferences") &&
    Boolean(directoryControllerRef.current);
  const activeCatalogPreferences = nativeDirectoryAvailable
    ? catalogPreferencesFromTools(tools)
    : catalogPreferences;
  const selectedTool = detailToolId
    ? tools.find((tool) => tool.id === detailToolId)
    : undefined;
  const runningVersion = selectCurrentRuntimeVersion({
    snapshot,
    currentSnapshot: snapshotRef.current,
    provider,
    currentProvider: providerRef.current,
    providerMode,
    selectedToolId: detailToolId ?? "",
    tool: selectedTool,
  });
  const nativeLanguageAvailable =
    providerMode === "desktop" &&
    snapshot.status === "connected" &&
    snapshot.settings.capabilities.includes("settings.set-language");
  const categories = Array.from(
    new Map(
      tools
        .filter((tool) => tool.category.zh.trim().length > 0)
        .map((tool) => [tool.category.zh, tool.category]),
    ).values(),
  );

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    document.documentElement.lang = language === "zh" ? "zh-CN" : "en";
  }, [language, theme]);

  useEffect(() => {
    if (
      providerMode !== "desktop" ||
      snapshot.status !== "connected" ||
      !updateCheckCapabilityAvailable ||
      exitPending ||
      autoCheckRunningRef.current ||
      !snapshotLifecycleRef.current?.hasSubscription
    )
      return;
    const busyIds = new Set(
      Object.values(operationStoreRef.current.byId)
        .filter(
          (item) =>
            item.submitting ||
            item.status === "accepted" ||
            item.status === "running",
        )
        .flatMap((item) => (item.toolId ? [item.toolId] : [])),
    );
    const candidates = selectAutoUpdateCheckToolIds(
      tools,
      updateCheckCapabilityAvailable,
      busyIds,
      autoCheckedKeysRef.current,
    );
    if (!candidates.length) return;
    let cancelled = false;
    autoCheckRunningRef.current = true;
    void (async () => {
      try {
        for (const toolId of candidates) {
          if (cancelled || exitPendingRef.current) break;
          const currentTool = snapshotRef.current.tools.find(
            (item) => item.id === toolId,
          );
          if (!currentTool) continue;
          autoCheckedKeysRef.current.add(autoUpdateIdentityKey(currentTool));
          const submitted = prepareHubOperation({
            type: "tool.check-update",
            toolId,
          });
          const registration = registerOperationSubmission(
            operationStoreRef.current,
            submitted,
          );
          if (!registration.accepted) continue;
          if (registration.store !== operationStoreRef.current)
            updateOperationStore(() => registration.store);
          try {
            const receipt = await providerRef.current.execute(submitted);
            updateOperationStore((current) =>
              applyReceipt(current, receipt, submitted),
            );
            await refreshSnapshot(providerRef.current).catch(() => {});
          } catch (error) {
            const id = operationIdFor(submitted);
            if (id) {
              updateOperationStore((current) =>
                failOperationSubmission(current, submitted, id, {
                  code:
                    error instanceof HubDataError
                      ? (error.code ?? error.kind)
                      : "unknown",
                  message:
                    error instanceof Error ? error.message : String(error),
                  cancelled: false,
                  unknown: false,
                }),
              );
            }
          }
        }
      } finally {
        autoCheckRunningRef.current = false;
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [
    providerMode,
    snapshot.status,
    snapshot.sessionId,
    snapshot.sequence,
    updateCheckCapabilityAvailable,
    exitPending,
    tools,
  ]);

  useEffect(() => {
    let active = true;
    let lifecycle: SnapshotLifecycle | undefined;
    void (async () => {
      try {
        const nextProvider = await createHubDataProvider();
        if (!active) return;
        setProvider(nextProvider);
        setProviderMode(nextProvider.source);
        languageControllerRef.current?.setMode(
          nextProvider.source === "desktop" ? "native" : "local",
        );
        lifecycle = new SnapshotLifecycle(nextProvider, {
          getCurrentSnapshot: () => snapshotRef.current,
          onSnapshot: (nextSnapshot, requestId) => {
            snapshotRequestIdRef.current = Math.max(
              snapshotRequestIdRef.current,
              requestId,
            );
            commitSnapshot(nextSnapshot, requestId);
            return snapshotRef.current;
          },
          onEvent: (event) => {
            if (event.type === "app.exit-requested") {
              const newExitRequest = readNewExitConfirmationEvent(
                event,
                exitEventCursorRef.current,
              );
              if (newExitRequest && !exitPendingRef.current) {
                exitEventCursorRef.current = newExitRequest.cursor;
                setExitConfirmation(newExitRequest.confirmation);
                setExitError("");
                setExitReady(false);
              }
            }
            const applied = applyHubEvent(operationStoreRef.current, event);
            if (event.type === "settings.language-changed") {
              const preference =
                languageControllerRef.current &&
                applyCurrentLanguageEvent(
                  languageControllerRef.current,
                  event,
                  applied,
                  snapshotRef.current,
                );
              if (preference) {
                setLanguagePreference(preference);
                setLanguage(preference.selected);
                setSavedPreference(preference.status === "saved");
              }
            }
            updateOperationStore(() => applied.store);
            return applied;
          },
          onSnapshotError: (error) => {
            if (error === null) {
              setProviderError(null);
              setProviderMode(nextProvider.source);
              return;
            }
            const mapped =
              error instanceof HubDataError
                ? error
                : new HubDataError(
                    "offline",
                    error instanceof Error ? error.message : String(error),
                    "offline",
                  );
            setProviderError(mapped);
            setProviderMode(nextProvider.source);
            markSnapshotOffline();
            updateOperationStore(markStoreOffline);
          },
          onSubscriptionError: (error) => {
            if (error === null) {
              setSubscriptionError(null);
              return;
            }
            const mapped =
              error instanceof HubDataError
                ? error
                : new HubDataError(
                    "unavailable",
                    error instanceof Error ? error.message : String(error),
                  );
            setSubscriptionError(mapped);
          },
          onBootstrapOverflow: (dropped) => {
            setNotice({
              title: t("operationOutcomeUnknown"),
              body: `${t("bootstrapEventsDropped")} (${dropped})`,
              tone: "warning",
            });
          },
        });
        snapshotLifecycleRef.current = lifecycle;
        await lifecycle.start();
      } catch (error) {
        if (!active) return;
        const mapped =
          error instanceof HubDataError
            ? error
            : new HubDataError(
                "unavailable",
                error instanceof Error ? error.message : String(error),
              );
        setProviderError(mapped);
        setProviderMode(isDesktopRuntime() ? "desktop" : "unavailable");
        replaceSnapshot({
          status: mapped.kind === "offline" ? "offline" : "unavailable",
          appVersion: "0.1.0",
          sessionId: "unavailable",
          sequence: 0,
          tools: [],
          calls: [],
          activeCalls: [],
          operations: [],
          engineLogs: [],
          plugins: [],
          connectedToolIds: [],
          settings: {
            status: mapped.kind === "offline" ? "offline" : "unavailable",
            capabilities: [],
            installSources: [],
          },
        });
      }
    })();
    return () => {
      active = false;
      lifecycle?.stop();
      if (snapshotLifecycleRef.current === lifecycle)
        snapshotLifecycleRef.current = null;
    };
  }, []);

  const go = (next: Page) => {
    setNotice(null);
    if (next === "apps") setDetailToolId(null);
    setPage(next);
  };

  const handleGlobalRefresh = async () => {
    if (windowRefreshing) return;
    setWindowRefreshing(true);
    try {
      await refreshSnapshot(provider);
      setProviderError(null);
    } catch (error) {
      const mapped =
        error instanceof HubDataError
          ? error
          : new HubDataError(
              "offline",
              error instanceof Error ? error.message : String(error),
              "offline",
            );
      setProviderError(mapped);
      markSnapshotOffline();
    } finally {
      setWindowRefreshing(false);
    }
  };

  const handleCopyAiIntegrationDoc = async () => {
    const doc = buildAiToolIntegrationDoc({
      language,
      hubHome:
        providerMode === "desktop" ? snapshot.settings.storagePath : undefined,
    });
    const ok = await copyTextToClipboard(doc);
    if (!ok) {
      setNotice({
        title: t("operationFailed"),
        body: t("aiDocCopyFailed"),
        tone: "danger",
      });
      return;
    }
    setCopiedAiDoc(true);
    if (copyResetTimerRef.current !== null)
      window.clearTimeout(copyResetTimerRef.current);
    copyResetTimerRef.current = window.setTimeout(() => {
      setCopiedAiDoc(false);
      copyResetTimerRef.current = null;
    }, 2500);
    setNotice({
      title: t("aiDocCopiedTitle"),
      body: t("aiDocCopiedBody"),
      tone: "info",
    });
  };

  const toggleBuiltinPlugin = (pluginId: string, enabled: boolean) => {
    const next: BuiltinPluginState =
      pluginId === BUILTIN_APPS_PLUGIN_ID
        ? { ...builtinPlugins, appsEnabled: enabled }
        : pluginId === BUILTIN_LOGS_PLUGIN_ID
          ? { ...builtinPlugins, logsEnabled: enabled }
          : builtinPlugins;
    saveBuiltinPluginState(browserStorage(), next);
    setBuiltinPlugins(next);
  };

  const openHubLogsDetail = () => {
    setConsoleExpanded(false);
    if (!builtinPlugins.logsEnabled) {
      setNotice({
        title: t("logsPlugin"),
        body: t("logsPluginDisabledHint"),
        tone: "info",
      });
      setPage("plugins");
      return;
    }
    setNotice(null);
    setLogsTab("hub-logs");
    setPage("logs");
  };

  const attemptBackendAction = (
    operation?: HubOperation,
  ): string | undefined => {
    if (providerMode === "loading") {
      setNotice({
        title: t("loadingStatus"),
        body: t("loadingBody"),
        tone: "info",
      });
      return;
    }
    if (providerMode === "demo") {
      if (operation?.type === "snapshot.refresh") {
        void handleGlobalRefresh();
        return;
      }
      setNotice({
        title: t("operationNotSent"),
        body: t("demoActionBody"),
        tone: "warning",
      });
      return;
    }
    if (providerMode === "unavailable" || !operation) {
      setNotice({
        title: providerError
          ? errorTitle(providerError.kind, t)
          : t("desktopUnavailable"),
        body: providerError?.message ?? t("desktopUnavailableBody"),
        tone: "danger",
      });
      return;
    }
    if (exitPendingRef.current && !isAllowedDuringExit(operation)) {
      setNotice({
        title: t("exitInProgress"),
        body: t("exitDrainBlocksWrites"),
        tone: "warning",
      });
      return;
    }
    if (
      providerMode === "desktop" &&
      requiresEventSubscription(operation) &&
      !snapshotLifecycleRef.current?.hasSubscription
    ) {
      setNotice({
        title: t("liveEventsUnavailable"),
        body: t("liveEventsUnavailableBody"),
        tone: "warning",
      });
      return;
    }
    if (operation.type === "snapshot.refresh") {
      void handleGlobalRefresh();
      return;
    }
    if (!snapshot.settings.capabilities.includes(operation.type)) {
      setNotice({
        title: t("operationUnsupported"),
        body: t("capabilityUnavailable"),
        tone: "warning",
      });
      return;
    }
    if (
      operation.type === "tool.install" &&
      !snapshot.settings.installSources.includes(operation.source.kind)
    ) {
      setNotice({
        title: t("operationUnsupported"),
        body: t(
          operation.source.kind === "local"
            ? "localInstallUnavailable"
            : "capabilityUnavailable",
        ),
        tone: "warning",
      });
      return;
    }
    const submitted = prepareHubOperation(operation);
    if (submitted.type === "storage.usage") {
      const context = {
        provider,
        sessionId: snapshotRef.current.sessionId,
        sequence: snapshotRef.current.sequence,
      };
      const started = storageUsageCoordinatorRef.current!.run({
        context,
        isCurrent: (requestContext) =>
          providerRef.current === requestContext.provider &&
          snapshotRef.current.sessionId === requestContext.sessionId &&
          snapshotRef.current.sequence === requestContext.sequence,
        execute: async () => {
          const receipt = await provider.execute(submitted);
          if (receipt.kind !== "storage-usage")
            throw new HubDataError(
              "unknown",
              "Desktop service returned an invalid storage usage receipt.",
              "invalid_response",
              submitted.type,
            );
          return receipt;
        },
        onPending: setStorageUsagePending,
        onReceipt: (result) => {
          setStorageUsageError(null);
          setStorageUsageResult(result);
          setNotice({
            title: t("storageMeasured"),
            body: t(
              result.receipt.state === "complete"
                ? "storageComplete"
                : "storagePartial",
            ),
            tone: result.receipt.state === "complete" ? "info" : "warning",
          });
        },
        onError: (error) => {
          const mapped =
            error instanceof HubDataError
              ? error
              : new HubDataError(
                  "unknown",
                  error instanceof Error ? error.message : String(error),
                  "storage_unknown",
                  submitted.type,
                );
          setStorageUsageError(mapped);
          setNotice({
            title: errorTitle(mapped.kind, t),
            body: errorBody(mapped, t),
            tone: "danger",
          });
        },
      });
      if (!started)
        setNotice({
          title: t("operationBusy"),
          body: t("storageQueryAlreadyRunning"),
          tone: "warning",
        });
      return;
    }
    if (submitted.type === "tool.open-folder") {
      void provider
        .execute(submitted)
        .then((receipt) => {
          if (receipt.kind !== "folder-open-requested") return;
          setNotice({
            title: t("folderOpenRequested"),
            body: `${t("folderOpenRequestedBody")} ${receipt.version}`,
            tone: "info",
          });
        })
        .catch((error: unknown) => {
          const mapped =
            error instanceof HubDataError
              ? error
              : new HubDataError(
                  "unknown",
                  error instanceof Error ? error.message : String(error),
                );
          setNotice({
            title: errorTitle(mapped.kind, t),
            body: errorBody(mapped, t),
            tone: "danger",
          });
        });
      return;
    }
    if (submitted.type === "tool.set-run-source") {
      void provider
        .execute(submitted)
        .then(async (receipt) => {
          if (receipt.kind !== "tool-run-source-updated") return;
          setNotice({
            title: t("runSourceUpdatedTitle"),
            body: t(
              receipt.runSource === "dev"
                ? "runSourceUpdatedDevBody"
                : "runSourceUpdatedReleaseBody",
            ),
            tone: "info",
          });
          await refreshSnapshot(provider).catch(() => {});
        })
        .catch((error: unknown) => {
          const mapped =
            error instanceof HubDataError
              ? error
              : new HubDataError(
                  "unknown",
                  error instanceof Error ? error.message : String(error),
                );
          setNotice({
            title: errorTitle(mapped.kind, t),
            body: errorBody(mapped, t),
            tone: "danger",
          });
        });
      return;
    }
    if (submitted.type === "settings.update") {
      if (settingsUpdateInFlightRef.current) {
        setNotice({
          title: t("operationBusy"),
          body: t("operationBusy"),
          tone: "warning",
        });
        return;
      }
      settingsUpdateInFlightRef.current = true;
      void runSettingsUpdateRequest({
        execute: () => provider.execute(submitted),
        setPending: setSettingsUpdatePending,
        onReceipt: async (receipt) => {
          const current = snapshotRef.current;
          const withSavedSettings = {
            ...current,
            settings: {
              ...current.settings,
              configuredLogLevel: receipt.settings.logLevel,
              idleTimeoutMs: receipt.settings.idleTimeoutMs,
            },
          };
          snapshotRef.current = withSavedSettings;
          setSnapshot(withSavedSettings);
          setNotice({
            title: t("settingsSaved"),
            body: receipt.restartRequired
              ? t("settingsSavedRestartRequired")
              : t("settingsSaved"),
            tone: receipt.restartRequired ? "warning" : "info",
          });
          try {
            await refreshSnapshot(provider);
            setProviderError(null);
          } catch {
            setNotice({
              title: t("settingsSaved"),
              body: t("settingsSavedRefreshFailed"),
              tone: "warning",
            });
          }
        },
        onError: (error) => {
          const mapped =
            error instanceof HubDataError
              ? error
              : new HubDataError(
                  "unknown",
                  error instanceof Error ? error.message : String(error),
                  "operation_failed",
                  submitted.type,
                );
          setNotice({
            title: errorTitle(mapped.kind, t),
            body: errorBody(mapped, t),
            tone: "danger",
          });
        },
        onSettled: () => {
          settingsUpdateInFlightRef.current = false;
        },
      });
      return;
    }
    const handleRefreshFailure = (error: unknown) => {
      const mapped =
        error instanceof HubDataError
          ? error
          : new HubDataError(
              "offline",
              error instanceof Error ? error.message : String(error),
              "offline",
            );
      setProviderError(mapped);
      markSnapshotOffline();
    };
    if (submitted.type === "call.cancel") {
      const activity = operationStoreRef.current.byId[submitted.invocationId];
      if (activity?.status === "cancel-requested") {
        setNotice({
          title: t("cancelRequestAccepted"),
          body: t("cancelRequestBody"),
          tone: "warning",
          operationId: submitted.invocationId,
        });
        return;
      }
      if (
        !activity ||
        activity.type !== "tool.invoke" ||
        !activity.cancellable ||
        (activity.status !== "running" && activity.status !== "accepted")
      ) {
        setNotice({
          title: t("operationOutcomeUnknown"),
          body: t("operationOutcomeUnknownBody"),
          tone: "warning",
        });
        return;
      }
      void runOperationRequest({
        execute: () => provider.execute(submitted),
        refresh: () => refreshSnapshot(provider),
        onReceipt: (receipt) => {
          updateOperationStore((current) =>
            applyReceipt(current, receipt, submitted),
          );
          setNotice((currentNotice) =>
            !currentNotice ||
            mayUpdateOperationNotice(currentNotice, submitted.invocationId)
              ? {
                  title: t("cancelRequestAccepted"),
                  body: t("cancelRequestBody"),
                  tone: "warning",
                  operationId: submitted.invocationId,
                }
              : currentNotice,
          );
        },
        onExecuteFailure: (error) => {
          const current =
            operationStoreRef.current.byId[submitted.invocationId];
          if (hasSettledOperationState(current)) return;
          setNotice((currentNotice) =>
            mayUpdateOperationNotice(currentNotice, submitted.invocationId)
              ? {
                  ...currentNotice,
                  title: t("operationFailed"),
                  body: error instanceof Error ? error.message : String(error),
                  tone: "danger",
                }
              : currentNotice,
          );
        },
        onRefreshFailure: handleRefreshFailure,
      });
      return;
    }
    const registration = registerOperationSubmission(
      operationStoreRef.current,
      submitted,
    );
    if (!registration.accepted && registration.pending) {
      setNotice({
        title: t("operationBusy"),
        body: t("operationBusy"),
        tone: "warning",
        operationId: registration.pending.operationId,
      });
      return;
    }
    if (registration.store !== operationStoreRef.current)
      updateOperationStore(() => registration.store);
    setNotice({
      title: t("operationRunning"),
      body: t("operationSubmitted"),
      tone: "info",
      operationId: operationIdFor(submitted),
    });
    void runOperationRequest({
      execute: () => provider.execute(submitted),
      refresh: () => refreshSnapshot(provider),
      onReceipt: (receipt) => {
        updateOperationStore((current) =>
          applyReceipt(current, receipt, submitted),
        );
      },
      onExecuteFailure: (error) => {
        const mapped =
          error instanceof HubDataError
            ? error
            : new HubDataError(
                "unknown",
                error instanceof Error ? error.message : String(error),
              );
        const id = operationIdFor(submitted);
        const previous = id ? operationStoreRef.current.byId[id] : undefined;
        const hasSettledState = hasSettledOperationState(previous);
        if (id)
          updateOperationStore((current) =>
            failOperationSubmission(current, submitted, id, {
              code: mapped.code ?? mapped.kind,
              message: mapped.message,
              cancelled: mapped.kind === "cancelled",
              unknown:
                isCatalogWriteOperation(submitted) &&
                (mapped.kind === "offline" || mapped.kind === "unknown"),
            }),
          );
        if (!hasSettledState && id)
          setNotice((currentNotice) =>
            mayUpdateOperationNotice(currentNotice, id)
              ? {
                  ...currentNotice,
                  title: errorTitle(mapped.kind, t),
                  body: errorBody(mapped, t),
                  tone: "danger",
                }
              : currentNotice,
          );
      },
      onRefreshFailure: handleRefreshFailure,
    });
    return operationIdFor(submitted);
  };

  const openTool = (tool: HubTool) => {
    setDetailToolId(tool.id);
    setNotice(null);
    setPage("apps");
  };

  const filteredTools = (
    nativeDirectoryAvailable
      ? tools
      : orderCatalogTools(tools, activeCatalogPreferences)
  ).filter((tool) => {
    const term = query.trim().toLocaleLowerCase();
    const values = [
      tool.name[language],
      tool.id,
      tool.description[language],
      ...tool.capabilities.map(
        (capability) =>
          capability.name + " " + capability.description[language],
      ),
    ];
    return (
      (!term ||
        values.some((value) => value.toLocaleLowerCase().includes(term))) &&
      (category === "all" || tool.category.zh === category)
    );
  });

  const handleReorderTool = async (fromId: string, toId: string) => {
    if (fromId === toId) return;
    if (nativeDirectoryAvailable) {
      const controller = directoryControllerRef.current;
      if (!controller) return;
      const plan = planDirectoryDragReorder(tools, fromId, toId);
      if (!plan.length) return;
      const current = snapshotRef.current;
      const optimistic = {
        ...current,
        tools: reorderToolsByDrag(current.tools, fromId, toId),
      };
      snapshotRef.current = optimistic;
      directoryRevisionRef.current++;
      setSnapshot(optimistic);
      try {
        await persistDirectoryDragReorder(controller, plan);
      } catch {
        setNotice({
          title: t("operationFailed"),
          body: t("directoryMovePartial"),
          tone: "danger",
        });
        await refreshSnapshot(provider).catch(() => {});
      }
      return;
    }
    const next = reorderCatalogTools(
      catalogPreferences,
      tools.map((item) => item.id),
      fromId,
      toId,
    );
    const storage = browserStorage();
    if (!storage || !saveCatalogPreferences(storage, next)) {
      setNotice({
        title: t("operationFailed"),
        body: t("catalogPreferenceSaveFailed"),
        tone: "danger",
      });
      return;
    }
    setCatalogPreferences(next);
  };

  const selectLanguage = (value: Language) => {
    const preference = languageControllerRef.current?.select(value);
    setLanguage(value);
    if (preference) setLanguagePreference(preference);
    setSavedPreference(false);
  };

  const refreshLanguagePreference = async () => {
    if (providerMode !== "desktop") return;
    try {
      await refreshSnapshot(provider);
      const current = snapshotRef.current;
      const preference = languageControllerRef.current?.applySnapshot({
        sessionId: current.sessionId,
        sequence: current.sequence,
        language: current.settings.language,
        languageError: current.settings.languageError ?? null,
        explicitConfirmation: true,
      });
      if (preference) {
        setLanguagePreference(preference);
        setLanguage(preference.selected);
        setSavedPreference(preference.status === "saved");
      }
    } catch (error) {
      const mapped =
        error instanceof HubDataError
          ? error
          : new HubDataError(
              "offline",
              error instanceof Error ? error.message : String(error),
              "offline",
            );
      setNotice({
        title: errorTitle(mapped.kind, t),
        body: errorBody(mapped, t),
        tone: "danger",
      });
    }
  };

  const refreshResourceObservation = async () => {
    if (
      providerMode !== "desktop" ||
      snapshot.settings.resourceMonitoring?.supported !== true ||
      resourceRefreshPendingRef.current
    )
      return;
    const now = Date.now();
    if (now - resourceRefreshAtRef.current < 1000) {
      setNotice({
        title: t("resourceMonitoring"),
        body: t("resourceRefreshThrottled"),
        tone: "warning",
      });
      return;
    }
    resourceRefreshAtRef.current = now;
    resourceRefreshPendingRef.current = true;
    setResourceRefreshPending(true);
    try {
      const current = await refreshSnapshot(provider);
      setNotice({
        title: t("resourceMonitoring"),
        body:
          current.status === "connected"
            ? t("resourceRefreshComplete")
            : t("serviceOffline"),
        tone: current.status === "connected" ? "info" : "warning",
      });
    } catch (error) {
      const mapped =
        error instanceof HubDataError
          ? error
          : new HubDataError(
              "offline",
              error instanceof Error ? error.message : String(error),
              "offline",
            );
      setNotice({
        title: errorTitle(mapped.kind, t),
        body: errorBody(mapped, t),
        tone: "danger",
      });
    } finally {
      resourceRefreshPendingRef.current = false;
      setResourceRefreshPending(false);
    }
  };

  const onSavePreferences = async () => {
    try {
      window.localStorage.setItem("hub-preview-theme", theme);
    } catch {
      setNotice({
        title: t("operationFailed"),
        body: t("preferenceSaveFailed"),
        tone: "danger",
      });
      return;
    }
    const controller = languageControllerRef.current;
    if (!controller) return;
    if (providerMode === "loading" || providerMode === "unavailable") {
      setNotice({
        title: t("desktopUnavailable"),
        body: t("desktopUnavailableBody"),
        tone: "warning",
      });
      return;
    }
    if (
      providerMode === "demo" ||
      (providerMode === "desktop" &&
        snapshot.status === "connected" &&
        !nativeLanguageAvailable)
    ) {
      try {
        window.localStorage.setItem("hub-preview-language", language);
      } catch {
        setNotice({
          title: t("operationFailed"),
          body: t("preferenceSaveFailed"),
          tone: "danger",
        });
        return;
      }
      controller.setMode("local");
      const preference = controller.markLocalSaved(language);
      setLanguagePreference(preference);
      setSavedPreference(true);
      if (providerMode === "desktop")
        setNotice({
          title: t("languageLocalFallback"),
          body: t("languageLocalFallbackBody"),
          tone: "info",
        });
      return;
    }
    if (!nativeLanguageAvailable) {
      setNotice({
        title: t("operationUnsupported"),
        body: t("capabilityUnavailable"),
        tone: "warning",
      });
      return;
    }
    if (languageSavePendingRef.current) return;
    if (languagePreference.status === "unknown") {
      setNotice({
        title: t("languageOutcomeUnknown"),
        body: t("languageRefreshBeforeRetry"),
        tone: "warning",
      });
      return;
    }
    if (!languagePreference.dirty) {
      setSavedPreference(true);
      return;
    }
    languageSavePendingRef.current = true;
    setLanguageSavePending(true);
    try {
      const result = await runLanguageSaveRequest({
        controller,
        sessionId: snapshotRef.current.sessionId,
        sequence: snapshotRef.current.sequence,
        getSessionId: () => snapshotRef.current.sessionId,
        execute: (nextLanguage) =>
          provider.execute({
            type: "settings.set-language",
            language: nextLanguage,
          }),
        onState: setLanguagePreference,
      });
      setLanguage(result.state.selected);
      setSavedPreference(result.kind === "saved");
      if (result.kind === "saved")
        setNotice({
          title: t("languageSaved"),
          body: t("languageSavedTrayNote"),
          tone: "info",
        });
      else if (result.kind === "unknown")
        setNotice({
          title: t("languageOutcomeUnknown"),
          body: t("languageRefreshBeforeRetry"),
          tone: "warning",
        });
      else if (result.kind === "failed") {
        const mapped = new HubDataError(
          (result.errorKind as HubErrorKind | undefined) ?? "unknown",
          result.errorMessage ?? "",
          result.errorCode,
        );
        setNotice({
          title: t("languageSaveFailed"),
          body: errorBody(mapped, t),
          tone: "danger",
        });
      }
    } finally {
      languageSavePendingRef.current = false;
      setLanguageSavePending(false);
    }
  };

  const runSystemAction = (operation: HubSystemAction) => {
    if (providerMode === "loading") {
      setNotice({
        title: t("loadingStatus"),
        body: t("loadingBody"),
        tone: "info",
      });
      return;
    }
    if (providerMode === "demo") {
      setNotice({
        title: t("operationNotSent"),
        body: t("demoActionBody"),
        tone: "warning",
      });
      return;
    }
    if (providerMode !== "desktop") {
      setNotice({
        title: t("desktopUnavailable"),
        body: t("desktopUnavailableBody"),
        tone: "danger",
      });
      return;
    }
    if (exitPendingRef.current && !isAllowedDuringExit(operation)) {
      setNotice({
        title: t("exitInProgress"),
        body: t("exitDrainBlocksWrites"),
        tone: "warning",
      });
      return;
    }
    if (snapshot.status !== "connected") {
      setNotice({
        title: t("serviceOffline"),
        body: t("offlineBody"),
        tone: "warning",
      });
      return;
    }
    if (
      !isSystemActionAvailable(operation.type, snapshot.settings.capabilities)
    ) {
      setNotice({
        title: t("operationUnsupported"),
        body: t("capabilityUnavailable"),
        tone: "warning",
      });
      return;
    }
    const key = systemActionKey(operation);
    const currentState =
      operation.type === "autostart.get" || operation.type === "autostart.set"
        ? autostartActionState
        : (credentialActionStates[key] ?? emptySystemActionViewState);
    const blockReason = systemActionBlockReason(
      operation,
      currentState,
      systemActionPendingRef.current,
    );
    if (blockReason === "pending") {
      setNotice({
        title: t("operationBusy"),
        body: t("systemActionPending"),
        tone: "warning",
      });
      return;
    }
    if (blockReason === "outcome-unknown") {
      setNotice({
        title: t("systemOutcomeUnknown"),
        body: t(
          operation.type === "autostart.set"
            ? "autostartQueryBeforeRetry"
            : "credentialQueryBeforeRetry",
        ),
        tone: "warning",
      });
      return;
    }
    const updateState = (
      updater: (current: SystemActionViewState) => SystemActionViewState,
    ) => {
      if (
        operation.type === "autostart.get" ||
        operation.type === "autostart.set"
      )
        setAutostartActionState(updater);
      else
        setCredentialActionStates((current) => ({
          ...current,
          [key]: updater(current[key] ?? emptySystemActionViewState),
        }));
    };
    systemActionPendingRef.current.add(key);
    updateState((current) => ({
      ...current,
      pending: true,
      errorCode: undefined,
    }));
    void runSystemActionRequest({
      operation,
      execute: () => provider.execute(operation),
      onReceipt: (receipt) => {
        if (receipt.kind === "autostart-status") {
          updateState(() => ({
            pending: false,
            outcomeUnknown: false,
            value: receipt.enabled,
            errorCode: undefined,
          }));
          setNotice({
            title: t(
              operation.type === "autostart.get"
                ? "autostartStatusChecked"
                : "autostartSaved",
            ),
            body: t(
              receipt.enabled
                ? "autostartEnabledBody"
                : "autostartDisabledBody",
            ),
            tone: "info",
          });
          return;
        }
        if (receipt.kind === "credential-status") {
          updateState(() => ({
            pending: false,
            outcomeUnknown: false,
            value: receipt.present,
            errorCode: undefined,
          }));
          setNotice({
            title: t(
              operation.type === "credential.status"
                ? "credentialStatusChecked"
                : operation.type === "credential.save"
                  ? "credentialSaved"
                  : "credentialRemoved",
            ),
            body: t(
              receipt.present
                ? "credentialPresentBody"
                : "credentialMissingBody",
            ),
            tone: "info",
          });
        }
      },
      onOutcomeUnknown: (mapped) => {
        updateState((current) => ({
          ...current,
          pending: false,
          outcomeUnknown: true,
          errorCode: mapped.code ?? "timeout",
        }));
        setNotice({
          title: t("systemOutcomeUnknown"),
          body: `${errorBody(mapped, t)} ${t(
            operation.type === "autostart.get" ||
              operation.type === "autostart.set"
              ? "autostartQueryBeforeRetry"
              : "credentialQueryBeforeRetry",
          )}`,
          tone: "warning",
        });
      },
      onError: (mapped) => {
        updateState((current) => ({
          ...current,
          pending: false,
          errorCode: mapped.code ?? mapped.kind,
        }));
        setNotice({
          title: errorTitle(mapped.kind, t),
          body:
            mapped.kind === "unknown"
              ? t(
                  operation.type === "autostart.get" ||
                    operation.type === "autostart.set"
                    ? "autostartActionFailed"
                    : "credentialActionFailed",
                )
              : errorBody(mapped, t),
          tone: "danger",
        });
      },
      onSettled: () => {
        systemActionPendingRef.current.delete(key);
      },
    });
  };

  const requestExitConfirmation = () => {
    if (providerMode === "demo") {
      setNotice({
        title: t("operationNotSent"),
        body: t("demoActionBody"),
        tone: "warning",
      });
      return;
    }
    if (
      providerMode !== "desktop" ||
      snapshot.status !== "connected" ||
      !snapshot.settings.capabilities.includes("app.request-exit")
    ) {
      setNotice({
        title: t("operationUnsupported"),
        body: t("capabilityUnavailable"),
        tone: "warning",
      });
      return;
    }
    if (exitConfirmationRequestRef.current || exitPendingRef.current) return;
    exitConfirmationRequestRef.current = true;
    setExitError("");
    void runExitConfirmationRequest({
      execute: () => provider.execute({ type: "app.request-exit" }),
      onConfirmation: (confirmation) => {
        setExitConfirmation(confirmation);
        setExitReady(false);
      },
      onError: (error) => {
        const mapped =
          error instanceof HubDataError
            ? error
            : new HubDataError(
                "unknown",
                error instanceof Error ? error.message : String(error),
              );
        setExitError(errorBody(mapped, t));
        setNotice({
          title: errorTitle(mapped.kind, t),
          body: errorBody(mapped, t),
          tone: "danger",
        });
      },
    }).finally(() => {
      exitConfirmationRequestRef.current = false;
    });
  };

  const prepareExit = (stopOwned: boolean) => {
    if (exitPendingRef.current) return;
    exitPendingRef.current = true;
    setExitPending(true);
    setExitStillWaiting(false);
    setExitReady(false);
    setExitError("");
    void runExitPreparationRequest({
      execute: () => provider.execute({ type: "app.exit", stopOwned }),
      stopOwned,
      onStillWaiting: () => setExitStillWaiting(true),
      onReady: () => {
        setExitStillWaiting(false);
        setExitReady(true);
      },
      onError: (error) => {
        const mapped =
          error instanceof HubDataError
            ? error
            : new HubDataError(
                "unknown",
                error instanceof Error ? error.message : String(error),
              );
        setExitError(errorBody(mapped, t));
        setExitStillWaiting(false);
      },
      onSettled: () => {
        exitPendingRef.current = false;
        setExitPending(false);
      },
    });
  };

  const cancelExitConfirmation = () => {
    setExitConfirmation(null);
    setExitError("");
    setExitStillWaiting(false);
    setExitReady(false);
  };

  const canAttempt = (operation: HubOperation) => {
    if (providerMode === "demo") return true;
    if (providerMode !== "desktop") return false;
    if (exitPendingRef.current && !isAllowedDuringExit(operation)) return false;
    if (operation.type === "snapshot.refresh") return true;
    if (
      requiresEventSubscription(operation) &&
      !snapshotLifecycleRef.current?.hasSubscription
    )
      return false;
    if (snapshot.status !== "connected") return false;
    if (!snapshot.settings.capabilities.includes(operation.type)) return false;
    if (findPendingOperationForTarget(operationStore, operation)) return false;
    if (operation.type === "tool.install")
      return snapshot.settings.installSources.includes(operation.source.kind);
    if (operation.type === "call.cancel") {
      const activity = operationStore.byId[operation.invocationId];
      return Boolean(
        activity?.type === "tool.invoke" &&
        activity.cancellable &&
        (activity.status === "accepted" || activity.status === "running"),
      );
    }
    return true;
  };

  const storageContext = {
    provider,
    sessionId: snapshot.sessionId,
    sequence: snapshot.sequence,
  };
  const storageObservation = selectStorageUsageObservation(
    snapshot.settings.storageUsage,
    storageUsageResult,
    storageContext,
    Date.now(),
  );
  const storageObservationFinishedAt =
    storageObservation && storageObservation.state !== "not-measured"
      ? storageObservation.finishedAtMs
      : undefined;
  useEffect(() => {
    return scheduleStorageUsageExpiry(
      storageObservation,
      Date.now(),
      () => setStorageUsageClock(Date.now()),
      (callback, delay) => window.setTimeout(callback, delay),
      (handle) => window.clearTimeout(handle as number),
    );
  }, [
    storageObservationFinishedAt,
    storageObservation?.stale,
    storageUsageClock,
  ]);

  const visibleNotice = resolveOperationFeedbackNotice(
    notice,
    operationStore.byId,
    t,
  );

  const navItems: Array<{ page: Page; icon: IconName; label: string }> = [
    ...(builtinPlugins.appsEnabled
      ? [
          {
            page: "apps" as const,
            icon: "grid" as const,
            label: t("appsPlugin"),
          },
        ]
      : []),
    ...(builtinPlugins.logsEnabled
      ? [
          {
            page: "logs" as const,
            icon: "activity" as const,
            label: t("logsPlugin"),
          },
        ]
      : []),
    { page: "plugins", icon: "puzzle", label: t("plugins") },
    { page: "settings", icon: "settings", label: t("settings") },
  ];

  return (
    <div className="window-frame">
      <WindowTitlebar
        appVersion={appVersion}
        debugBuild={Boolean(snapshot.debugBuild)}
        desktopRuntime={desktopRuntime}
        maximized={windowMaximized}
        refreshing={windowRefreshing || providerMode === "loading"}
        t={t}
        onRefresh={() => void handleGlobalRefresh()}
        onMaximizedChange={setWindowMaximized}
      />
      <div className="workspace-body">
        <aside className="sidebar">
          <nav className="primary-nav" aria-label={t("navigation")}>
            {navItems.map((item) => (
              <button
                key={item.page}
                type="button"
                className={
                  "nav-item" + (page === item.page ? " nav-item--active" : "")
                }
                onClick={() => go(item.page)}
                aria-current={page === item.page ? "page" : undefined}
              >
                <Icon name={item.icon} size={18} />
                <span>{item.label}</span>
              </button>
            ))}
          </nav>
        </aside>
        <main
          className="page-content"
          aria-busy={
            providerMode === "loading" ||
            pendingOperation ||
            snapshot.settings.reconciling === true
          }
        >
          <UiContributionList
            placement="main-menu"
            descriptors={snapshot.uiContributions}
            customUi={snapshot.settings.customUi}
            language={language}
          />
          {providerMode === "unavailable" ? (
            <Notice
              className="page-notice"
              tone="danger"
              title={
                providerError
                  ? errorTitle(providerError.kind, t)
                  : t("desktopUnavailable")
              }
            >
              {providerError?.message ?? t("desktopUnavailableBody")}
            </Notice>
          ) : null}
          {providerMode === "desktop" && snapshot.status === "offline" ? (
            <Notice
              className="page-notice"
              tone="warning"
              title={t("serviceOffline")}
            >
              {t("offlineBody")}
            </Notice>
          ) : null}
          {providerMode === "desktop" && subscriptionError ? (
            <Notice
              className="page-notice"
              tone="warning"
              title={t("liveEventsUnavailable")}
            >
              {t("liveEventsUnavailableBody")}
              <Button
                size="small"
                variant="secondary"
                onClick={() =>
                  attemptBackendAction({ type: "snapshot.refresh" })
                }
              >
                {t("retryLiveEvents")}
              </Button>
            </Notice>
          ) : null}
          {providerMode === "desktop" &&
          snapshot.settings.reconciling === true ? (
            <Notice
              className="page-notice"
              tone="warning"
              title={t("snapshotReconciling")}
            >
              {t("snapshotReconcilingBody")}
            </Notice>
          ) : null}
          {visibleNotice ? (
            <Notice
              className="page-notice"
              tone={visibleNotice.tone}
              title={visibleNotice.title}
            >
              {visibleNotice.body}
            </Notice>
          ) : null}

          {page === "apps" ? (
            detailToolId ? (
              <DetailView
                tool={selectedTool}
                runningVersion={runningVersion}
                language={language}
                t={t}
                onBack={() => setDetailToolId(null)}
                onAttempt={attemptBackendAction}
                onShowNotice={setNotice}
                storagePath={
                  providerMode === "desktop"
                    ? snapshot.settings.storagePath
                    : undefined
                }
                providerMode={providerMode}
                canAttempt={canAttempt}
                updateCheckCapabilityAvailable={updateCheckCapabilityAvailable}
                installSources={snapshot.settings.installSources}
                uiContributions={snapshot.uiContributions}
                customUi={snapshot.settings.customUi}
                resourceMonitoring={snapshot.settings.resourceMonitoring}
                reconciling={snapshot.settings.reconciling === true}
                resourceRefreshPending={resourceRefreshPending}
                onRefreshResources={() => void refreshResourceObservation()}
              />
            ) : (
              <AppsPluginPage
                tools={filteredTools}
                allTools={tools}
                category={category}
                categories={categories}
                query={query}
                language={language}
                copiedAiDoc={copiedAiDoc}
                t={t}
                setQuery={setQuery}
                setCategory={setCategory}
                onCopyAiDoc={() => void handleCopyAiIntegrationDoc()}
                onReorderTool={(fromId, toId) =>
                  void handleReorderTool(fromId, toId)
                }
                onOpen={openTool}
                onAttempt={attemptBackendAction}
                canAttempt={canAttempt}
                providerMode={providerMode}
                installSources={snapshot.settings.installSources}
              />
            )
          ) : null}

          {page === "logs" ? (
            <LogsPluginPage
              activeTab={logsTab}
              onTabChange={setLogsTab}
              calls={calls}
              activeCalls={snapshot.activeCalls ?? []}
              tools={tools}
              operationActivities={operationActivities}
              operationStore={operationStore}
              engineLogs={engineLogs}
              language={language}
              t={t}
              onAttempt={attemptBackendAction}
              canAttempt={canAttempt}
            />
          ) : null}

          {page === "plugins" ? (
            <PluginsPage
              plugins={allPlugins}
              sessionId={snapshot.sessionId}
              provider={provider}
              operationStore={operationStore}
              canReadPluginSettings={pluginSettingsGetAvailable}
              canWritePluginSettings={pluginSettingsSetAvailable}
              language={language}
              t={t}
              onToggleBuiltin={toggleBuiltinPlugin}
              onAttempt={attemptBackendAction}
              canAttempt={canAttempt}
              providerMode={providerMode}
              uiContributions={snapshot.uiContributions}
              customUi={snapshot.settings.customUi}
            />
          ) : null}

          {page === "settings" ? (
            <SettingsPage
              theme={theme}
              language={language}
              languagePreference={languagePreference}
              languageSavePending={languageSavePending}
              nativeLanguageAvailable={nativeLanguageAvailable}
              onRefreshLanguage={() => void refreshLanguagePreference()}
              t={t}
              saved={savedPreference}
              onSave={onSavePreferences}
              onAttempt={attemptBackendAction}
              settings={snapshot.settings}
              storageObservation={storageObservation}
              storageUsagePending={storageUsagePending}
              storageUsageError={storageUsageError}
              autostartActionState={autostartActionState}
              credentialActionStates={credentialActionStates}
              onSystemAction={runSystemAction}
              settingsUpdatePending={settingsUpdatePending}
              providerMode={providerMode}
              canRequestExit={
                providerMode === "desktop" &&
                snapshot.status === "connected" &&
                snapshot.settings.capabilities.includes("app.request-exit")
              }
              onRequestExit={requestExitConfirmation}
              setTheme={(value) => {
                setTheme(value);
                setSavedPreference(false);
              }}
              setLanguage={(value) => {
                selectLanguage(value);
              }}
            />
          ) : null}
        </main>
      </div>

      <ConsoleBar
        logs={engineLogs}
        expanded={consoleExpanded}
        t={t}
        onToggle={() => setConsoleExpanded((open) => !open)}
        onOpenDetails={openHubLogsDetail}
      />

      {exitConfirmation ? (
        <div className="exit-dialog-backdrop">
          <section
            className="exit-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="exit-dialog-title"
            aria-describedby="exit-dialog-description"
          >
            <h2 id="exit-dialog-title">{t("exitDialogTitle")}</h2>
            <p id="exit-dialog-description">
              {exitConfirmation.canStop
                ? t("exitOwnedDescription")
                : exitConfirmation.ownership === "reused-or-offline"
                  ? t("exitReusedDescription")
                  : t("exitUnknownDescription")}
            </p>
            {exitError ? (
              <Notice tone="danger" title={t("operationFailed")}>
                {exitError}
              </Notice>
            ) : null}
            {exitStillWaiting ? (
              <Notice tone="warning" title={t("exitStillWaiting")}>
                {t("exitStillWaitingBody")}
              </Notice>
            ) : null}
            {exitReady ? (
              <Notice tone="info" title={t("exitReady")}>
                {t("exitReadyBody")}
              </Notice>
            ) : null}
            <div className="exit-dialog__actions">
              {exitChoices(exitConfirmation).map((choice) => (
                <Button
                  key={String(choice.stopOwned)}
                  variant={choice.stopOwned ? "secondary" : "primary"}
                  disabled={exitPending || exitReady}
                  onClick={() => prepareExit(choice.stopOwned)}
                >
                  {exitPending
                    ? t("exitPending")
                    : choice.stopOwned
                      ? t("exitStopOwned")
                      : t("exitUiOnly")}
                </Button>
              ))}
              <Button
                variant="quiet"
                disabled={exitPending || exitReady}
                onClick={cancelExitConfirmation}
              >
                {t("cancel")}
              </Button>
            </div>
          </section>
        </div>
      ) : null}
    </div>
  );
}

function HubBrandMark({ debug }: { debug: boolean }) {
  return (
    <svg
      className={
        "window-titlebar__brand-icon" +
        (debug ? " window-titlebar__brand-icon--debug" : "")
      }
      viewBox="0 0 512 512"
      width={18}
      height={18}
      aria-hidden="true"
    >
      <rect
        x="32"
        y="32"
        width="448"
        height="448"
        rx="100"
        fill={debug ? "#A86405" : "#142240"}
      />
      {debug ? (
        <rect
          x="36"
          y="36"
          width="440"
          height="440"
          rx="96"
          fill="#FACC15"
          fillOpacity="0.18"
          stroke="#FDE047"
          strokeWidth="14"
        />
      ) : (
        <rect
          x="35"
          y="35"
          width="442"
          height="442"
          rx="97"
          fill="none"
          stroke="#93C5FD"
          strokeOpacity="0.32"
          strokeWidth="10"
        />
      )}
      <g strokeLinejoin="round">
        <polygon
          points="256.0,127.8 159.9,183.3 170.8,189.6 256.0,140.4"
          fill={debug ? "#ECC944" : "#5791E6"}
        />
        <polygon
          points="256.0,127.8 256.0,140.4 341.2,189.6 352.1,183.3"
          fill={debug ? "#F0D663" : "#73ABF2"}
        />
        <polygon
          points="367.0,320.1 367.0,209.1 356.1,215.4 356.1,313.8"
          fill={debug ? "#E7B823" : "#4073C9"}
        />
        <polygon
          points="367.0,320.1 356.1,313.8 270.9,363.0 270.9,375.6"
          fill={debug ? "#E3AA16" : "#3663BA"}
        />
        <polygon
          points="145.0,320.1 241.1,375.6 241.1,363.0 155.9,313.8"
          fill={debug ? "#E9BE2D" : "#477DD4"}
        />
        <polygon
          points="145.0,320.1 155.9,313.8 155.9,215.4 145.0,209.1"
          fill={debug ? "#EED157" : "#69A1ED"}
        />
        <polygon
          points="256.0,80.9 119.2,159.9 159.9,183.3 256.0,127.8"
          fill={debug ? "#FFFCDE" : "#FFFFFF"}
        />
        <polygon
          points="256.0,80.9 256.0,127.8 352.1,183.3 392.8,159.9"
          fill={debug ? "#FEF5C5" : "#DEF0FF"}
        />
        <polygon
          points="407.6,343.6 407.6,185.6 367.0,209.1 367.0,320.1"
          fill={debug ? "#FCF1B6" : "#CFE6FF"}
        />
        <polygon
          points="407.6,343.6 367.0,320.1 270.9,375.6 270.9,422.5"
          fill={debug ? "#F4DF7E" : "#8FBFF7"}
        />
        <polygon
          points="104.4,343.6 241.1,422.5 241.1,375.6 145.0,320.1"
          fill={debug ? "#F7E796" : "#A6D1FA"}
        />
        <polygon
          points="104.4,343.6 145.0,320.1 145.0,209.1 104.4,185.6"
          fill={debug ? "#FFFAD4" : "#F0FAFF"}
        />
        <polygon
          points="256.0,201.4 208.7,228.7 256.0,256.0 303.3,228.7"
          fill={debug ? "#FFFCDE" : "#FFFFFF"}
        />
        <polygon
          points="303.3,283.3 303.3,228.7 256.0,256.0 256.0,310.6"
          fill={debug ? "#F0D765" : "#70ADF5"}
        />
        <polygon
          points="208.7,283.3 256.0,310.6 256.0,256.0 208.7,228.7"
          fill={debug ? "#FBEFB1" : "#C4E3FF"}
        />
      </g>
    </svg>
  );
}

function WindowTitlebar({
  appVersion,
  debugBuild = false,
  desktopRuntime,
  maximized,
  refreshing,
  t,
  onRefresh,
  onMaximizedChange,
}: {
  appVersion: string;
  debugBuild?: boolean;
  desktopRuntime: boolean;
  maximized: boolean;
  refreshing: boolean;
  t: (key: CopyKey) => string;
  onRefresh: () => void;
  onMaximizedChange: (maximized: boolean) => void;
}) {
  const onTitlebarMouseDown = (event: ReactMouseEvent<HTMLElement>) => {
    if (!desktopRuntime || event.button !== 0) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest("button")) return;
    if (event.detail === 2) {
      const win = getCurrentWindow();
      void win
        .toggleMaximize()
        .then(() => win.isMaximized())
        .then(onMaximizedChange)
        .catch(() => {});
      return;
    }
    void getCurrentWindow()
      .startDragging()
      .catch(() => {});
  };

  const minimizeWindow = () => {
    if (!desktopRuntime) return;
    void getCurrentWindow()
      .minimize()
      .catch(() => {});
  };

  const toggleMaximizeWindow = () => {
    if (!desktopRuntime) return;
    const win = getCurrentWindow();
    void win
      .toggleMaximize()
      .then(() => win.isMaximized())
      .then(onMaximizedChange)
      .catch(() => {});
  };

  const closeWindow = () => {
    if (!desktopRuntime) return;
    void getCurrentWindow()
      .close()
      .catch(() => {});
  };

  return (
    <header
      className="window-titlebar"
      data-tauri-drag-region
      onMouseDown={onTitlebarMouseDown}
    >
      <div className="window-titlebar__left">
        <button
          type="button"
          className={
            "titlebar-refresh" +
            (refreshing ? " titlebar-refresh--spinning" : "")
          }
          onClick={onRefresh}
          aria-label={t("windowRefresh")}
          title={t("windowRefresh")}
        >
          <Icon name="refresh" size={16} />
          <span>{t("windowRefresh")}</span>
        </button>
      </div>
      <div className="window-titlebar__center" data-tauri-drag-region>
        <HubBrandMark debug={debugBuild} />
        <span className="window-titlebar__name" data-tauri-drag-region>
          HUB
        </span>
        <span className="window-titlebar__version" data-tauri-drag-region>
          v{appVersion}
        </span>
        {debugBuild ? (
          <span className="window-titlebar__debug-badge" data-tauri-drag-region>
            DEV
          </span>
        ) : null}
      </div>
      <div className="window-titlebar__right">
        <button
          type="button"
          className="window-control"
          onClick={minimizeWindow}
          aria-label={t("windowMinimize")}
          title={t("windowMinimize")}
        >
          <Icon name="minimize" size={14} />
        </button>
        <button
          type="button"
          className="window-control"
          onClick={toggleMaximizeWindow}
          aria-label={maximized ? t("windowRestore") : t("windowMaximize")}
          title={maximized ? t("windowRestore") : t("windowMaximize")}
        >
          <Icon name={maximized ? "restore" : "maximize"} size={14} />
        </button>
        <button
          type="button"
          className="window-control window-control--close"
          onClick={closeWindow}
          aria-label={t("windowClose")}
          title={t("windowClose")}
        >
          <Icon name="close" size={14} />
        </button>
      </div>
    </header>
  );
}

function ConsoleBar({
  logs,
  expanded,
  t,
  onToggle,
  onOpenDetails,
}: {
  logs: HubEngineLogEntry[];
  expanded: boolean;
  t: (key: CopyKey) => string;
  onToggle: () => void;
  onOpenDetails: () => void;
}) {
  const listRef = useRef<HTMLOListElement | null>(null);
  const latest = logs.at(-1);

  useEffect(() => {
    if (expanded && listRef.current) {
      listRef.current.scrollTop = listRef.current.scrollHeight;
    }
  }, [expanded, logs.length]);

  return (
    <section
      className={"console-bar" + (expanded ? " console-bar--expanded" : "")}
      aria-label={t("consoleTitle")}
    >
      <div className="console-bar__header">
        <button
          type="button"
          className="console-bar__summary"
          aria-expanded={expanded}
          onClick={onToggle}
        >
          <span className="console-bar__title">
            <Icon name="terminal" size={15} />
            <strong>{t("consoleTitle")}</strong>
            <span className="console-bar__count">{logs.length}</span>
          </span>
          {latest ? (
            <span className="console-bar__latest">
              <Badge tone={logBadgeTone(latest.level)}>
                {normalizeLogLevel(latest.level).toUpperCase()}
              </Badge>
              <code className="console-bar__source">[{latest.source}]</code>
              <span className="console-bar__message">{latest.message}</span>
            </span>
          ) : (
            <span className="console-bar__empty">{t("consoleEmpty")}</span>
          )}
        </button>
        <div className="console-bar__actions">
          <button
            type="button"
            className="console-bar__link"
            onClick={onOpenDetails}
          >
            {t("viewInHubLogs")}
          </button>
          <button
            type="button"
            className="console-bar__toggle"
            aria-label={expanded ? t("consoleCollapse") : t("consoleExpand")}
            title={expanded ? t("consoleCollapse") : t("consoleExpand")}
            onClick={onToggle}
          >
            <Icon
              name="chevron"
              size={15}
              className={
                expanded ? "console-chevron--down" : "console-chevron--up"
              }
            />
          </button>
        </div>
      </div>
      {expanded ? (
        <div className="console-bar__drawer">
          {logs.length ? (
            <ol className="console-log-list" ref={listRef}>
              {logs.map((entry) => (
                <li className="console-log-row" key={entry.id}>
                  <time className="console-log-row__time">
                    {formatCompactTime(entry.timestamp)}
                  </time>
                  <Badge tone={logBadgeTone(entry.level)}>
                    {normalizeLogLevel(entry.level).toUpperCase()}
                  </Badge>
                  <code className="console-log-row__source">
                    [{entry.source}]
                  </code>
                  <span className="console-log-row__text">{entry.message}</span>
                </li>
              ))}
            </ol>
          ) : (
            <p className="console-bar__drawer-empty">{t("consoleEmpty")}</p>
          )}
        </div>
      ) : null}
    </section>
  );
}

function AppsPluginPage({
  tools,
  allTools,
  category,
  categories,
  query,
  language,
  copiedAiDoc,
  t,
  setQuery,
  setCategory,
  onCopyAiDoc,
  onReorderTool,
  onOpen,
  onAttempt,
  canAttempt,
  providerMode,
  installSources,
}: {
  tools: HubTool[];
  allTools: HubTool[];
  category: string;
  categories: Array<{ zh: string; en: string }>;
  query: string;
  language: Language;
  copiedAiDoc: boolean;
  t: (key: CopyKey) => string;
  setQuery: (value: string) => void;
  setCategory: (value: string) => void;
  onCopyAiDoc: () => void;
  onReorderTool: (fromId: string, toId: string) => void;
  onOpen: (tool: HubTool) => void;
  onAttempt: (operation?: HubOperation) => void;
  canAttempt: (operation: HubOperation) => boolean;
  providerMode: "loading" | "demo" | "desktop" | "unavailable";
  installSources: HubSnapshot["settings"]["installSources"];
}) {
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [dragOverId, setDragOverId] = useState<string | null>(null);
  const canDragReorder = tools.length > 1;
  const showControls =
    allTools.length > 0 || Boolean(query) || category !== "all";

  return (
    <>
      <div className="page-header">
        <h1>{t("appsPlugin")}</h1>
        <Button
          variant="primary"
          leadingIcon={copiedAiDoc ? "check" : "copy"}
          onClick={onCopyAiDoc}
        >
          {copiedAiDoc ? t("aiDocCopied") : t("copyAiDoc")}
        </Button>
      </div>

      {showControls ? (
        <div className="library-controls">
          <label className="search-field">
            <span className="sr-only">{t("searchLabel")}</span>
            <Icon name="search" size={17} />
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t("search")}
            />
            {query ? (
              <button
                type="button"
                className="search-clear"
                aria-label={t("clearFilters")}
                onClick={() => setQuery("")}
              >
                ×
              </button>
            ) : null}
          </label>
          {categories.length > 1 ? (
            <label className="category-select">
              <Icon name="filter" size={15} />
              <span className="sr-only">{t("category")}</span>
              <select
                value={category}
                onChange={(event) => setCategory(event.target.value)}
              >
                <option value="all">{t("allCategories")}</option>
                {categories.map((item) => (
                  <option key={item.zh} value={item.zh}>
                    {item[language]}
                  </option>
                ))}
              </select>
            </label>
          ) : null}
          <div className="filter-caption">
            <span>{translateCount(language, "toolCount", tools.length)}</span>
          </div>
        </div>
      ) : null}

      {tools.length ? (
        <div className="tool-grid">
          {tools.map((tool) => (
            <ToolCard
              key={tool.id}
              tool={tool}
              language={language}
              t={t}
              draggable={canDragReorder}
              dragging={draggingId === tool.id}
              dragOver={dragOverId === tool.id && draggingId !== tool.id}
              onDragStart={(event) => {
                setDraggingId(tool.id);
                event.dataTransfer.effectAllowed = "move";
                event.dataTransfer.setData("text/plain", tool.id);
              }}
              onDragOver={(event) => {
                if (!canDragReorder) return;
                event.preventDefault();
                event.dataTransfer.dropEffect = "move";
                if (dragOverId !== tool.id) setDragOverId(tool.id);
              }}
              onDragLeave={() => {
                if (dragOverId === tool.id) setDragOverId(null);
              }}
              onDrop={(event) => {
                event.preventDefault();
                const fromId =
                  draggingId || event.dataTransfer.getData("text/plain");
                setDraggingId(null);
                setDragOverId(null);
                if (fromId && fromId !== tool.id) {
                  onReorderTool(fromId, tool.id);
                }
              }}
              onDragEnd={() => {
                setDraggingId(null);
                setDragOverId(null);
              }}
              onOpen={() => onOpen(tool)}
              onAttempt={onAttempt}
              canAttempt={canAttempt}
              installSources={installSources}
              providerMode={providerMode}
            />
          ))}
        </div>
      ) : (
        <Card>
          <EmptyState
            icon={providerMode === "unavailable" ? "alert" : "box"}
            title={
              providerMode === "loading"
                ? t("loadingStatus")
                : providerMode === "unavailable"
                  ? t("desktopUnavailable")
                  : query || category !== "all"
                    ? t("libraryEmptyTitle")
                    : t("noTools")
            }
            action={
              query || category !== "all" ? (
                <Button
                  variant="secondary"
                  onClick={() => {
                    setQuery("");
                    setCategory("all");
                  }}
                >
                  {t("clearFilters")}
                </Button>
              ) : providerMode !== "loading" &&
                providerMode !== "unavailable" ? (
                <Button
                  variant="primary"
                  leadingIcon={copiedAiDoc ? "check" : "copy"}
                  onClick={onCopyAiDoc}
                >
                  {copiedAiDoc ? t("aiDocCopied") : t("copyAiDoc")}
                </Button>
              ) : undefined
            }
          >
            {providerMode === "loading"
              ? t("loadingBody")
              : providerMode === "unavailable"
                ? t("desktopUnavailableBody")
                : query || category !== "all"
                  ? t("libraryEmptyBody")
                  : t("aiDocCopiedBody")}
          </EmptyState>
        </Card>
      )}
    </>
  );
}

function ToolCard({
  tool,
  language,
  t,
  draggable,
  dragging,
  dragOver,
  onDragStart,
  onDragOver,
  onDragLeave,
  onDrop,
  onDragEnd,
  onOpen,
  onAttempt,
  canAttempt,
  installSources,
  providerMode,
}: {
  tool: HubTool;
  language: Language;
  t: (key: CopyKey) => string;
  draggable: boolean;
  dragging: boolean;
  dragOver: boolean;
  onDragStart: (event: ReactDragEvent<HTMLDivElement>) => void;
  onDragOver: (event: ReactDragEvent<HTMLDivElement>) => void;
  onDragLeave: () => void;
  onDrop: (event: ReactDragEvent<HTMLDivElement>) => void;
  onDragEnd: () => void;
  onOpen: () => void;
  onAttempt: (operation?: HubOperation) => void;
  canAttempt: (operation: HubOperation) => boolean;
  installSources: HubSnapshot["settings"]["installSources"];
  providerMode: "loading" | "demo" | "desktop" | "unavailable";
}) {
  const launchOperation = launchOperationFor(tool);
  const upgrade = upgradeOperationFor(tool);
  const updateAvailable = hasToolUpdate(tool);
  const offerUpgrade =
    updateAvailable &&
    (tool.canUpgrade === true ||
      (providerMode === "demo" && tool.state === "update"));
  const upgradeEnabled =
    providerMode === "demo"
      ? tool.state === "update"
      : canUpgradeFromSource(tool, installSources, canAttempt);
  const description = tool.description[language].trim();
  const handleLaunch = () => {
    if (tool.state === "available") {
      onOpen();
      return;
    }
    onAttempt(launchOperation);
  };

  return (
    <div
      className={
        "ui-card tool-card" +
        (draggable ? " tool-card--draggable" : "") +
        (dragging ? " tool-card--dragging" : "") +
        (dragOver ? " tool-card--drag-over" : "")
      }
      draggable={draggable}
      onDragStart={onDragStart}
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
      onDragEnd={onDragEnd}
    >
      <button
        type="button"
        className="tool-card__launch-area"
        onClick={handleLaunch}
        title={`${t("startAction")} ${tool.name[language]}`}
      >
        <span className="tool-card__header">
          <ToolMark tool={tool} />
          <span className="tool-card__heading">
            <span className="tool-card__title-row">
              <span className="tool-card__title-text">
                {tool.name[language]}
              </span>
              {tool.runSource === "dev" ? (
                <Badge tone="info">{t("runSourceDev")}</Badge>
              ) : null}
              {updateAvailable ? (
                <Badge tone="warning">{t("updateAvailable")}</Badge>
              ) : null}
            </span>
            <span className="tool-card__submeta">
              <span>v{tool.version}</span>
              {tool.capabilities.length > 0 ? (
                <span>
                  · {tool.capabilities.length} {t("capabilities")}
                </span>
              ) : null}
            </span>
          </span>
        </span>
        {description ? (
          <span className="tool-card__desc">{description}</span>
        ) : null}
      </button>
      <div className="tool-card__footer">
        <button
          type="button"
          className="tool-card__detail-row"
          onClick={onOpen}
        >
          <span>{t("viewDetails")}</span>
          <Icon name="arrow" size={13} />
        </button>
        {offerUpgrade ? (
          <Button
            size="small"
            variant="secondary"
            disabled={!upgradeEnabled}
            onClick={() => onAttempt(upgrade)}
          >
            {t("upgradeFromSourceAction")}
          </Button>
        ) : null}
      </div>
    </div>
  );
}

function DetailView({
  tool,
  runningVersion,
  language,
  t,
  onBack,
  onAttempt,
  onShowNotice,
  storagePath,
  canAttempt,
  providerMode,
  updateCheckCapabilityAvailable,
  installSources,
  uiContributions,
  customUi,
  resourceMonitoring,
  reconciling,
  resourceRefreshPending,
  onRefreshResources,
}: {
  tool?: HubTool;
  runningVersion: string | null;
  language: Language;
  t: (key: CopyKey) => string;
  onBack: () => void;
  onAttempt: (operation?: HubOperation) => void;
  onShowNotice: (notice: NoticeState) => void;
  storagePath?: string;
  canAttempt: (operation: HubOperation) => boolean;
  providerMode: "loading" | "demo" | "desktop" | "unavailable";
  updateCheckCapabilityAvailable: boolean;
  installSources: HubSnapshot["settings"]["installSources"];
  uiContributions?: HubSnapshot["uiContributions"];
  customUi?: HubSnapshot["settings"]["customUi"];
  resourceMonitoring?: HubSnapshot["settings"]["resourceMonitoring"];
  reconciling: boolean;
  resourceRefreshPending: boolean;
  onRefreshResources: () => void;
}) {
  const [invokeTarget, setInvokeTarget] = useState<string | null>(null);
  const [copiedKey, setCopiedKey] = useState<"shim" | "publish" | null>(null);
  const copyTimerRef = useRef<number | null>(null);
  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null)
        window.clearTimeout(copyTimerRef.current);
    };
  }, []);
  if (!tool)
    return (
      <Card>
        <EmptyState
          icon="alert"
          title={t("toolNotFound")}
          action={<Button onClick={onBack}>{t("backToApps")}</Button>}
        >
          {t("toolNotFoundBody")}
        </EmptyState>
      </Card>
    );

  const updateAvailable = hasToolUpdate(tool);
  const catalogState = mapToolCatalogCapabilityState(tool.restartRequired);
  const startOperation: HubOperation = launchOperationFor(tool);
  const folderOperation: HubOperation = {
    type: "tool.open-folder",
    toolId: tool.id,
  };
  const updatePresentation = toolUpdatePresentation(
    tool,
    updateCheckCapabilityAvailable,
  );
  const canStart = providerMode === "desktop" && canAttempt(startOperation);
  const canOpenFolder =
    providerMode === "desktop" && canAttempt(folderOperation);
  const activeRunSource =
    tool.runSource ?? (tool.hasRelease === false ? "dev" : "release");
  const hasReleaseDir = tool.hasRelease !== false;
  const hasRepoDir = tool.hasRepo === true;
  const showStorageControls =
    tool.runSource !== undefined ||
    tool.hasRelease !== undefined ||
    tool.hasRepo !== undefined ||
    Boolean(tool.shimPath);
  const canSwitchToRelease =
    hasReleaseDir &&
    (providerMode === "demo" ||
      canAttempt({
        type: "tool.set-run-source",
        toolId: tool.id,
        runSource: "release",
      }));
  const canSwitchToDev =
    hasRepoDir &&
    (providerMode === "demo" ||
      canAttempt({
        type: "tool.set-run-source",
        toolId: tool.id,
        runSource: "dev",
      }));

  const markCopied = (key: "shim" | "publish") => {
    setCopiedKey(key);
    if (copyTimerRef.current !== null)
      window.clearTimeout(copyTimerRef.current);
    copyTimerRef.current = window.setTimeout(() => {
      setCopiedKey(null);
      copyTimerRef.current = null;
    }, 2400);
  };

  const handleCopyShim = async () => {
    if (!tool.shimPath) return;
    const ok = await copyTextToClipboard(tool.shimPath);
    if (!ok) {
      onShowNotice({
        title: t("operationFailed"),
        body: t("aiDocCopyFailed"),
        tone: "danger",
      });
      return;
    }
    markCopied("shim");
    onShowNotice({
      title: t("shimPathCopiedTitle"),
      body: `${t("shimPathCopiedBody")} ${tool.shimPath}`,
      tone: "info",
    });
  };

  const handleCopyPublishDoc = async () => {
    const doc = buildAiToolPublishDoc({
      language,
      hubHome: storagePath,
      toolId: tool.id,
      currentVersion: tool.version !== "—" ? tool.version : undefined,
    });
    const ok = await copyTextToClipboard(doc);
    if (!ok) {
      onShowNotice({
        title: t("operationFailed"),
        body: t("aiDocCopyFailed"),
        tone: "danger",
      });
      return;
    }
    markCopied("publish");
    onShowNotice({
      title: t("publishDocCopiedTitle"),
      body: t("publishDocCopiedBody"),
      tone: "info",
    });
  };

  return (
    <div className="detail-layout">
      <div className="detail-main">
        <Card className="detail-hero">
          <Button
            className="back-link"
            variant="quiet"
            size="small"
            leadingIcon="chevron"
            onClick={onBack}
          >
            {t("backToApps")}
          </Button>
          <div className="detail-hero__main">
            <ToolMark tool={tool} large />
            <div className="detail-hero__copy">
              {tool.category[language] ? (
                <div className="detail-hero__eyebrow">
                  {tool.category[language]}
                </div>
              ) : null}
              <h2>{tool.name[language]}</h2>
              <p>{tool.description[language]}</p>
              <div className="detail-tags">
                {updateAvailable ? (
                  <Badge tone="warning">{t("updateAvailable")}</Badge>
                ) : null}
                {activeRunSource === "dev" ? (
                  <Badge tone="info">{t("runSourceDev")}</Badge>
                ) : null}
                <code>{tool.id}</code>
              </div>
            </div>
          </div>
          {tool.state !== "available" ? (
            <>
              <div className="detail-hero__actions">
                <Button
                  size="small"
                  variant="secondary"
                  disabled={!canStart}
                  onClick={() => onAttempt(startOperation)}
                >
                  {t("startAction")}
                </Button>
                <Button
                  size="small"
                  variant="quiet"
                  disabled={!canOpenFolder}
                  onClick={() => onAttempt(folderOperation)}
                >
                  {t("openFolder")}
                </Button>
                {updateAvailable &&
                (tool.canUpgrade === true ||
                  (providerMode === "demo" && tool.state === "update")) ? (
                  <Button
                    size="small"
                    variant="secondary"
                    disabled={
                      providerMode === "demo"
                        ? tool.state !== "update"
                        : !canUpgradeFromSource(
                            tool,
                            installSources,
                            canAttempt,
                          )
                    }
                    onClick={() => onAttempt(upgradeOperationFor(tool))}
                  >
                    {t("upgradeFromSourceAction")}
                  </Button>
                ) : null}
                {hasRollbackVersion(tool) ? (
                  <Button
                    size="small"
                    variant="quiet"
                    disabled={
                      providerMode !== "demo" &&
                      !canAttempt(rollbackOperationFor(tool))
                    }
                    onClick={() => onAttempt(rollbackOperationFor(tool))}
                  >
                    {t("rollbackAction")}
                  </Button>
                ) : null}
                {providerMode === "demo" ||
                canAttempt({ type: "tool.uninstall", toolId: tool.id }) ? (
                  <Button
                    size="small"
                    variant="quiet"
                    onClick={() => {
                      if (window.confirm(t("confirmUninstall")))
                        onAttempt({ type: "tool.uninstall", toolId: tool.id });
                    }}
                  >
                    {t("uninstallAction")}
                  </Button>
                ) : null}
              </div>
              {showStorageControls ? (
                <div className="detail-storage-bar">
                  <div className="detail-storage-bar__mode">
                    <span className="detail-storage-bar__label">
                      {t("runSourceLabel")}
                    </span>
                    <div
                      className="segmented-control segmented-control--compact"
                      role="group"
                      aria-label={t("runSourceLabel")}
                    >
                      <button
                        type="button"
                        aria-pressed={activeRunSource === "release"}
                        className={
                          activeRunSource === "release" ? "selected" : ""
                        }
                        disabled={!canSwitchToRelease}
                        onClick={() => {
                          if (activeRunSource !== "release")
                            onAttempt({
                              type: "tool.set-run-source",
                              toolId: tool.id,
                              runSource: "release",
                            });
                        }}
                      >
                        {t("runSourceRelease")}
                      </button>
                      <button
                        type="button"
                        aria-pressed={activeRunSource === "dev"}
                        className={activeRunSource === "dev" ? "selected" : ""}
                        disabled={!canSwitchToDev}
                        onClick={() => {
                          if (activeRunSource !== "dev")
                            onAttempt({
                              type: "tool.set-run-source",
                              toolId: tool.id,
                              runSource: "dev",
                            });
                        }}
                      >
                        {t("runSourceDev")}
                      </button>
                    </div>
                  </div>
                  <div className="detail-storage-bar__links">
                    <Button
                      size="small"
                      variant="quiet"
                      leadingIcon="folder"
                      disabled={
                        !hasReleaseDir ||
                        (providerMode !== "demo" && !canOpenFolder)
                      }
                      onClick={() =>
                        onAttempt({
                          type: "tool.open-folder",
                          toolId: tool.id,
                          folder: "release",
                        })
                      }
                    >
                      {t("openReleaseFolder")}
                    </Button>
                    <Button
                      size="small"
                      variant="quiet"
                      leadingIcon="folder"
                      disabled={
                        !hasRepoDir ||
                        (providerMode !== "demo" && !canOpenFolder)
                      }
                      onClick={() =>
                        onAttempt({
                          type: "tool.open-folder",
                          toolId: tool.id,
                          folder: "repo",
                        })
                      }
                    >
                      {t("openRepoFolder")}
                    </Button>
                    <Button
                      size="small"
                      variant="quiet"
                      leadingIcon="folder"
                      disabled={providerMode !== "demo" && !canOpenFolder}
                      onClick={() =>
                        onAttempt({
                          type: "tool.open-folder",
                          toolId: tool.id,
                          folder: "userdata",
                        })
                      }
                    >
                      {t("openUserdataFolder")}
                    </Button>
                    <Button
                      size="small"
                      variant="quiet"
                      leadingIcon="folder"
                      disabled={providerMode !== "demo" && !canOpenFolder}
                      onClick={() =>
                        onAttempt({
                          type: "tool.open-folder",
                          toolId: tool.id,
                          folder: "cache",
                        })
                      }
                    >
                      {t("openCacheFolder")}
                    </Button>
                    {tool.shimPath ? (
                      <Button
                        size="small"
                        variant="quiet"
                        leadingIcon={copiedKey === "shim" ? "check" : "copy"}
                        onClick={() => void handleCopyShim()}
                      >
                        {copiedKey === "shim"
                          ? t("shimPathCopied")
                          : t("copyShimPath")}
                      </Button>
                    ) : null}
                    {hasRepoDir ? (
                      <Button
                        size="small"
                        variant="secondary"
                        leadingIcon={copiedKey === "publish" ? "check" : "copy"}
                        onClick={() => void handleCopyPublishDoc()}
                      >
                        {copiedKey === "publish"
                          ? t("publishDocCopied")
                          : t("copyPublishDoc")}
                      </Button>
                    ) : null}
                  </div>
                </div>
              ) : null}
            </>
          ) : null}
        </Card>

        <UiContributionList
          owner={{ kind: "tool", id: tool.id }}
          descriptors={uiContributions}
          customUi={customUi}
          language={language}
        />
        <UiContributionList
          placement="tool-context"
          toolId={tool.id}
          toolVersion={tool.version}
          descriptors={uiContributions}
          customUi={customUi}
          language={language}
        />

        <section className="detail-section">
          <div className="section-title-row">
            <h2>{t("capabilities")}</h2>
            <Badge tone="neutral">{tool.capabilities.length}</Badge>
          </div>
          <div className="capability-list">
            {tool.capabilities.map((capability) => (
              <Card className="capability-card" key={capability.name}>
                <div className="capability-card__header">
                  <span className="capability-icon">
                    <Icon name="spark" size={16} />
                  </span>
                  <div>
                    <h3>{capability.name}</h3>
                    <p>{capability.description[language]}</p>
                  </div>
                </div>
                <div className="schema-grid">
                  <div>
                    <span>{t("inputSchemaLabel")}</span>
                    <code>{capability.input}</code>
                  </div>
                  <div>
                    <span>{t("outputSchemaLabel")}</span>
                    <code>{capability.output}</code>
                  </div>
                </div>
                <Button
                  className="try-capability"
                  size="small"
                  variant="quiet"
                  disabled={
                    providerMode === "desktop" &&
                    !canAttempt({
                      type: "tool.invoke",
                      capability: `${tool.id}.${capability.name}`,
                      input: {},
                    })
                  }
                  aria-expanded={invokeTarget === capability.name}
                  onClick={() => {
                    if (
                      canAttempt({
                        type: "tool.invoke",
                        capability: `${tool.id}.${capability.name}`,
                        input: {},
                      })
                    )
                      setInvokeTarget(
                        invokeTarget === capability.name
                          ? null
                          : capability.name,
                      );
                    else
                      onAttempt({
                        type: "tool.invoke",
                        capability: `${tool.id}.${capability.name}`,
                        input: {},
                      });
                  }}
                >
                  {t("tryCapability")}
                  <Icon name="arrow" size={14} />
                </Button>
                {invokeTarget === capability.name ? (
                  <SchemaForm
                    schema={
                      capability.inputSchema ?? {
                        type: "object",
                        properties: {},
                      }
                    }
                    submitLabel={t("invokeAction")}
                    formatIssue={(issue) =>
                      schemaValidationMessage(language, issue)
                    }
                    onSubmit={(input) =>
                      onAttempt({
                        type: "tool.invoke",
                        capability: `${tool.id}.${capability.name}`,
                        input,
                      })
                    }
                  />
                ) : null}
              </Card>
            ))}
          </div>
        </section>

        {providerMode === "desktop" ? (
          <ToolResourcePanel
            tool={tool}
            monitoring={resourceMonitoring}
            reconciling={reconciling}
            language={language}
            t={t}
            canRefresh={resourceMonitoring?.supported === true}
            refreshing={resourceRefreshPending}
            onRefresh={onRefreshResources}
          />
        ) : null}

        {tool.dependencies.length > 0 ? (
          <section className="detail-section">
            <div className="section-title-row">
              <h2>{t("dependencies")}</h2>
              <Badge tone="neutral">{tool.dependencies.length}</Badge>
            </div>
            <Card className="dependency-card">
              <ul>
                {tool.dependencies.map((dependency) => (
                  <li key={dependency}>
                    <code>{dependency}</code>
                  </li>
                ))}
              </ul>
            </Card>
          </section>
        ) : null}
      </div>

      <aside className="detail-aside">
        <Card className="metadata-card">
          <h3>{t("versionHistory")}</h3>
          <MetaRow label={t("installedVersion")} value={tool.version} />
          <MetaRow
            label={t("runningVersion")}
            value={runningVersion ?? t("notReported")}
          />
          {catalogState === "missing" ? (
            <p className="runtime-restart-note">{t("restartRequired")}</p>
          ) : null}
          {updateCheckCapabilityAvailable && tool.latestVersion ? (
            <MetaRow
              label={t("sourceCandidateVersion")}
              value={tool.latestVersion}
            />
          ) : null}
          {providerMode === "desktop" ? (
            <MetaRow
              label={t("updateCheckStatusLabel")}
              value={t(updateCheckStatusCopyKey(updatePresentation.status))}
            />
          ) : null}
          <MetaRow
            label={t("sourceLabel")}
            value={tool.source?.location ?? t("notReported")}
          />
          {tool.installedVersions?.length ? (
            <div className="installed-version-list">
              <strong>{t("versionHistory")}</strong>
              {tool.installedVersions.map((version) => (
                <MetaRow
                  key={`${tool.id}-${version.version}`}
                  label={`${version.version}${version.current ? t("currentVersionLabel") : ""}`}
                  value={version.installedAt ?? "—"}
                />
              ))}
            </div>
          ) : null}
        </Card>
      </aside>
    </div>
  );
}

function MetaRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="meta-row">
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}

function OperationActivityCard({
  activity,
  t,
  onAttempt,
  canAttempt,
}: {
  activity: OperationActivity;
  t: (key: CopyKey) => string;
  onAttempt: (operation?: HubOperation) => void;
  canAttempt: (operation: HubOperation) => boolean;
}) {
  const phaseLabel: Record<OperationActivity["phase"], CopyKey> = {
    queued: "operationAccepted",
    running: "running",
    reconciling: "running",
    completed: "operationComplete",
    failed: "failed",
    cancelled: "cancelled",
    unknown: "operationOutcomeUnknown",
  };
  const labelKey =
    activity.status === "cancel-requested"
      ? "cancelRequested"
      : activity.status === "accepted"
        ? "operationAccepted"
        : phaseLabel[activity.phase];
  const cancelOperation: HubOperation | undefined = activity.operationId
    ? { type: "call.cancel", invocationId: activity.operationId }
    : undefined;
  const canCancel =
    activity.type === "tool.invoke" &&
    activity.cancellable &&
    (activity.status === "accepted" || activity.status === "running") &&
    cancelOperation !== undefined &&
    canAttempt(cancelOperation);
  const output =
    activity.output === undefined
      ? undefined
      : JSON.stringify(activity.output, null, 2);
  const isToolTransaction =
    activity.type === "tool.install" ||
    activity.type === "tool.upgrade" ||
    activity.type === "tool.rollback" ||
    activity.type === "tool.uninstall";
  const transactionDaemonState = mapTransactionDaemonState(activity.output);

  return (
    <Card className="operation-activity" aria-live="polite">
      <div className="operation-activity__header">
        <div>
          <h2>{t(labelKey)}</h2>
          {activity.operationId ? (
            <code className="operation-activity__id">
              {activity.operationId}
            </code>
          ) : null}
        </div>
        <Badge
          tone={
            activity.phase === "failed"
              ? "danger"
              : activity.phase === "completed"
                ? "success"
                : activity.phase === "unknown"
                  ? "warning"
                  : "info"
          }
        >
          {t(labelKey)}
        </Badge>
      </div>
      {activity.message ? (
        <p className="operation-activity__message">{activity.message}</p>
      ) : null}
      {isToolTransaction && transactionDaemonState === "restart-required" ? (
        <Notice tone="warning" title={t("restartRequired")}>
          {t("transactionRestartRequired")}
        </Notice>
      ) : null}
      {activity.progress !== undefined ? (
        <div className="operation-progress">
          <progress max={1} value={activity.progress} />
          <span>{Math.round(activity.progress * 100)}%</span>
        </div>
      ) : null}
      {activity.logs.length ? (
        <details className="operation-activity__details" open>
          <summary>
            {t("operationLogs")} ({activity.logs.length})
          </summary>
          <LogViewer
            label={t("operationLogs")}
            emptyMessage={t("noOperationLogs")}
            truncated={activity.truncated}
            dropped={activity.dropped}
            truncatedMessage={t("logsTruncatedWithoutCount")}
            droppedMessage={(count) =>
              t("logsTruncatedMessage").replace("{count}", String(count))
            }
            entries={activity.logs.map((entry, index) => ({
              id: `${activity.operationId}-${index}`,
              level: entry.level,
              message: entry.message,
            }))}
          />
        </details>
      ) : null}
      {output !== undefined ? (
        <details className="operation-activity__details">
          <summary>{t("operationOutput")}</summary>
          <pre>{output}</pre>
        </details>
      ) : null}
      {activity.error ? (
        <details className="operation-activity__details">
          <summary>{t("rawErrorDetails")}</summary>
          <pre>
            {activity.error.code}
            {"\n"}
            {activity.error.message}
          </pre>
        </details>
      ) : null}
      {canCancel && cancelOperation ? (
        <div className="operation-activity__actions">
          <Button
            size="small"
            variant="secondary"
            onClick={() => onAttempt(cancelOperation)}
          >
            {t("cancelCall")}
          </Button>
        </div>
      ) : null}
    </Card>
  );
}

function LogsPluginPage({
  activeTab,
  onTabChange,
  calls,
  activeCalls,
  tools,
  operationActivities,
  operationStore,
  engineLogs,
  language,
  t,
  onAttempt,
  canAttempt,
}: {
  activeTab: LogsSubTab;
  onTabChange: (tab: LogsSubTab) => void;
  calls: HubSnapshot["calls"];
  activeCalls: HubSnapshot["calls"];
  tools: HubTool[];
  operationActivities: OperationActivity[];
  operationStore: OperationStore;
  engineLogs: HubEngineLogEntry[];
  language: Language;
  t: (key: CopyKey) => string;
  onAttempt: (operation?: HubOperation) => void;
  canAttempt: (operation: HubOperation) => boolean;
}) {
  const [levelFilter, setLevelFilter] = useState<LogLevelFilter>("all");
  const [sourceFilter, setSourceFilter] = useState("all");
  const [logQuery, setLogQuery] = useState("");

  const mergedCalls = useMemo(() => {
    const map = new Map<string, HubSnapshot["calls"][number]>();
    for (const call of activeCalls) map.set(call.id, call);
    for (const call of calls) {
      if (!map.has(call.id)) map.set(call.id, call);
    }
    return [...map.values()];
  }, [activeCalls, calls]);

  const sources = useMemo(
    () => Array.from(new Set(engineLogs.map((entry) => entry.source))).sort(),
    [engineLogs],
  );
  const filteredHubLogs = useMemo(
    () =>
      filterEngineLogs(engineLogs, {
        level: levelFilter,
        source: sourceFilter,
        query: logQuery,
      }),
    [engineLogs, levelFilter, sourceFilter, logQuery],
  );

  return (
    <>
      <div className="page-header">
        <h1>{t("logsPlugin")}</h1>
      </div>

      <div className="sub-tabs" role="tablist" aria-label={t("logsPlugin")}>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "calls"}
          className={
            "sub-tab" + (activeTab === "calls" ? " sub-tab--active" : "")
          }
          onClick={() => onTabChange("calls")}
        >
          <span>{t("tabToolCalls")}</span>
          <Badge tone="neutral">{mergedCalls.length}</Badge>
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "hub-logs"}
          className={
            "sub-tab" + (activeTab === "hub-logs" ? " sub-tab--active" : "")
          }
          onClick={() => onTabChange("hub-logs")}
        >
          <span>{t("tabHubLogs")}</span>
          <Badge tone="neutral">{engineLogs.length}</Badge>
        </button>
      </div>

      {activeTab === "calls" ? (
        <section className="logs-tab-panel" role="tabpanel">
          {operationActivities.map((activity) => (
            <OperationActivityCard
              key={activity.operationId}
              activity={activity}
              t={t}
              onAttempt={onAttempt}
              canAttempt={canAttempt}
            />
          ))}
          {mergedCalls.length ? (
            <div className="call-list">
              {mergedCalls.map((call) => {
                const target = tools.find((tool) => tool.id === call.tool);
                return (
                  <Card className="call-row" key={call.id}>
                    <div className="call-row__target">
                      <span className={"call-state call-state--" + call.status}>
                        <Icon
                          name={
                            call.status === "running"
                              ? "clock"
                              : call.status === "success"
                                ? "check"
                                : call.status === "cancelled"
                                  ? "clock"
                                  : "alert"
                          }
                          size={15}
                        />
                      </span>
                      <div>
                        <strong>{call.capability}</strong>
                        <span>
                          {call.id} · {localizeSampleTime(call.time, language)}
                        </span>
                      </div>
                    </div>
                    <div className="call-row__meta">
                      <span>
                        {t("caller")}
                        <strong>
                          {tools.find((tool) => tool.id === call.caller)?.name[
                            language
                          ] ?? call.caller}
                        </strong>
                      </span>
                      <span>
                        {t("targetTool")}
                        <strong>{target?.name[language] ?? call.tool}</strong>
                      </span>
                      <span>
                        {t("elapsed")}
                        <strong>{call.duration}</strong>
                      </span>
                    </div>
                    <div className="call-row__actions">
                      <Badge
                        tone={
                          call.status === "running"
                            ? "info"
                            : call.status === "success"
                              ? "success"
                              : call.status === "cancelled"
                                ? "neutral"
                                : "danger"
                        }
                      >
                        {call.status === "running"
                          ? t("running")
                          : call.status === "success"
                            ? t("succeeded")
                            : call.status === "cancelled"
                              ? t("cancelled")
                              : t("failed")}
                      </Badge>
                      {call.status === "running" &&
                      operationStore.byId[
                        call.operationId ?? call.invocationId ?? call.id
                      ]?.type === "tool.invoke" &&
                      canAttempt({
                        type: "call.cancel",
                        invocationId: call.id,
                      }) ? (
                        <Button
                          size="small"
                          variant="quiet"
                          onClick={() =>
                            onAttempt({
                              type: "call.cancel",
                              invocationId: call.id,
                            })
                          }
                        >
                          {t("cancelCall")}
                        </Button>
                      ) : call.status !== "running" &&
                        canAttempt({
                          type: "call.logs",
                          invocationId: call.id,
                        }) ? (
                        <Button
                          size="small"
                          variant="quiet"
                          onClick={() =>
                            onAttempt({
                              type: "call.logs",
                              invocationId: call.id,
                            })
                          }
                        >
                          {t("logs")}
                        </Button>
                      ) : null}
                    </div>
                  </Card>
                );
              })}
            </div>
          ) : (
            <Card>
              <EmptyState icon="activity" title={t("noCalls")}>
                {t("noCallsBody")}
              </EmptyState>
            </Card>
          )}
        </section>
      ) : (
        <section className="logs-tab-panel" role="tabpanel">
          {engineLogs.length > 0 ? (
            <div className="library-controls">
              <label className="search-field">
                <span className="sr-only">{t("logSearchPlaceholder")}</span>
                <Icon name="search" size={17} />
                <input
                  value={logQuery}
                  onChange={(event) => setLogQuery(event.target.value)}
                  placeholder={t("logSearchPlaceholder")}
                />
                {logQuery ? (
                  <button
                    type="button"
                    className="search-clear"
                    aria-label={t("clearFilters")}
                    onClick={() => setLogQuery("")}
                  >
                    ×
                  </button>
                ) : null}
              </label>
              <label className="category-select">
                <span className="sr-only">{t("logLevel")}</span>
                <select
                  aria-label={t("logLevel")}
                  value={levelFilter}
                  onChange={(event) =>
                    setLevelFilter(event.target.value as LogLevelFilter)
                  }
                >
                  <option value="all">{t("logFilterAllLevels")}</option>
                  <option value="error">ERROR</option>
                  <option value="warn">WARN</option>
                  <option value="info">INFO</option>
                  <option value="debug">DEBUG</option>
                </select>
              </label>
              <label className="category-select">
                <span className="sr-only">{t("sourceLabel")}</span>
                <select
                  aria-label={t("sourceLabel")}
                  value={sourceFilter}
                  onChange={(event) => setSourceFilter(event.target.value)}
                >
                  <option value="all">{t("logFilterAllSources")}</option>
                  {sources.map((src) => (
                    <option key={src} value={src}>
                      {src}
                    </option>
                  ))}
                </select>
              </label>
            </div>
          ) : null}

          {filteredHubLogs.length ? (
            <Card className="hub-logs-card">
              <ol className="hub-logs-list">
                {[...filteredHubLogs].reverse().map((entry) => (
                  <li className="hub-logs-row" key={entry.id}>
                    <div className="hub-logs-row__meta">
                      <Badge tone={logBadgeTone(entry.level)}>
                        {normalizeLogLevel(entry.level).toUpperCase()}
                      </Badge>
                      <code className="hub-logs-row__source">
                        {entry.source}
                      </code>
                      <time className="hub-logs-row__time">
                        {formatCompactTime(entry.timestamp)}
                      </time>
                    </div>
                    <pre className="hub-logs-row__message">{entry.message}</pre>
                  </li>
                ))}
              </ol>
            </Card>
          ) : (
            <Card>
              <EmptyState
                icon="terminal"
                title={t("noHubLogs")}
                action={
                  levelFilter !== "all" ||
                  sourceFilter !== "all" ||
                  Boolean(logQuery) ? (
                    <Button
                      variant="secondary"
                      onClick={() => {
                        setLevelFilter("all");
                        setSourceFilter("all");
                        setLogQuery("");
                      }}
                    >
                      {t("clearFilters")}
                    </Button>
                  ) : undefined
                }
              >
                {t("noHubLogsBody")}
              </EmptyState>
            </Card>
          )}
        </section>
      )}
    </>
  );
}

function localizeSampleTime(time: string, language: Language) {
  if (language === "zh") return time;
  const labels: Record<string, string> = {
    刚刚: "just now",
    "2 分钟前": "2 min ago",
    "11 分钟前": "11 min ago",
  };
  return labels[time] ?? time;
}

function PluginsPage({
  plugins,
  sessionId,
  provider,
  operationStore,
  canReadPluginSettings,
  canWritePluginSettings,
  language,
  t,
  onToggleBuiltin,
  onAttempt,
  canAttempt,
  providerMode,
  uiContributions,
  customUi,
}: {
  plugins: HubPlugin[];
  sessionId: string;
  provider: HubDataProvider;
  operationStore: OperationStore;
  canReadPluginSettings: boolean;
  canWritePluginSettings: boolean;
  language: Language;
  t: (key: CopyKey) => string;
  onToggleBuiltin: (pluginId: string, enabled: boolean) => void;
  onAttempt: (operation?: HubOperation) => string | undefined;
  canAttempt: (operation: HubOperation) => boolean;
  providerMode: "loading" | "demo" | "desktop" | "unavailable";
  uiContributions?: HubSnapshot["uiContributions"];
  customUi?: HubSnapshot["settings"]["customUi"];
}) {
  return (
    <>
      <div className="page-header">
        <h1>{t("plugins")}</h1>
        <Badge tone="neutral">
          {translateCount(language, "pluginCount", plugins.length)}
        </Badge>
      </div>
      {plugins.length ? (
        <div className="plugin-grid">
          {plugins.map((plugin, index) => {
            const builtin = isBuiltinPluginId(plugin.id);
            const displayName =
              plugin.id === BUILTIN_APPS_PLUGIN_ID
                ? t("appsPlugin")
                : plugin.id === BUILTIN_LOGS_PLUGIN_ID
                  ? t("logsPlugin")
                  : plugin.name;
            const toggleDisabled =
              !builtin &&
              providerMode === "desktop" &&
              !canAttempt({
                type: "plugin.set-enabled",
                pluginId: plugin.id,
                enabled: plugin.state !== "enabled",
              });

            return (
              <Card className="plugin-card" key={plugin.id}>
                <div className="plugin-card__top">
                  <span className={"plugin-icon plugin-icon--" + (index % 3)}>
                    <Icon
                      name={
                        plugin.id === BUILTIN_APPS_PLUGIN_ID
                          ? "grid"
                          : plugin.id === BUILTIN_LOGS_PLUGIN_ID
                            ? "activity"
                            : index % 3 === 2
                              ? "spark"
                              : "puzzle"
                      }
                      size={18}
                    />
                  </span>
                  <div className="plugin-card__badges">
                    {builtin ? (
                      <Badge tone="info">{t("builtinPluginBadge")}</Badge>
                    ) : null}
                    <Badge
                      tone={plugin.state === "enabled" ? "success" : "neutral"}
                    >
                      {plugin.state === "enabled"
                        ? t("enabled")
                        : t("disabled")}
                    </Badge>
                  </div>
                </div>
                <h2>{displayName}</h2>
                <p>{plugin.description[language]}</p>
                <div className="plugin-card__meta">
                  <code>{plugin.id}</code>
                  {plugin.version ? <span>v{plugin.version}</span> : null}
                </div>
                <div className="plugin-card__footer">
                  <span>
                    {t("extension")}{" "}
                    <strong>{plugin.extension || "core"}</strong>
                  </span>
                  <Button
                    size="small"
                    variant="secondary"
                    disabled={toggleDisabled}
                    onClick={() => {
                      if (builtin) {
                        onToggleBuiltin(plugin.id, plugin.state !== "enabled");
                        return;
                      }
                      onAttempt({
                        type: "plugin.set-enabled",
                        pluginId: plugin.id,
                        enabled: plugin.state !== "enabled",
                      });
                    }}
                  >
                    {plugin.state === "enabled"
                      ? t("disablePlugin")
                      : t("enablePlugin")}
                  </Button>
                </div>
                {!builtin ? (
                  <>
                    <PluginSettingsPanel
                      plugin={plugin}
                      sessionId={sessionId}
                      provider={provider}
                      operationStore={operationStore}
                      canGet={canReadPluginSettings}
                      canSet={canWritePluginSettings}
                      canAttempt={canAttempt}
                      onAttempt={onAttempt}
                      t={t}
                      language={language}
                    />
                    <UiContributionList
                      owner={{ kind: "plugin", id: plugin.id }}
                      descriptors={uiContributions}
                      customUi={customUi}
                      language={language}
                    />
                  </>
                ) : null}
              </Card>
            );
          })}
        </div>
      ) : (
        <Card>
          <EmptyState icon="puzzle" title={t("noPlugins")}>
            {t("noPluginsBody")}
          </EmptyState>
        </Card>
      )}
    </>
  );
}

function SettingsPage({
  theme,
  language,
  languagePreference,
  languageSavePending,
  nativeLanguageAvailable,
  onRefreshLanguage,
  setTheme,
  setLanguage,
  t,
  saved,
  onSave,
  onAttempt,
  autostartActionState,
  credentialActionStates,
  onSystemAction,
  settings,
  storageObservation,
  storageUsagePending,
  storageUsageError,
  settingsUpdatePending,
  providerMode,
  canRequestExit,
  onRequestExit,
}: {
  theme: Theme;
  language: Language;
  languagePreference: LanguagePreferenceState;
  languageSavePending: boolean;
  nativeLanguageAvailable: boolean;
  onRefreshLanguage: () => void;
  setTheme: (value: Theme) => void;
  setLanguage: (value: Language) => void;
  t: (key: CopyKey) => string;
  saved: boolean;
  onSave: () => void;
  onAttempt: (operation?: HubOperation) => void;
  autostartActionState: SystemActionViewState;
  credentialActionStates: Record<string, SystemActionViewState>;
  onSystemAction: (operation: HubSystemAction) => void;
  settings: HubSnapshot["settings"];
  storageObservation: HubSnapshot["settings"]["storageUsage"];
  storageUsagePending: boolean;
  storageUsageError: HubDataError | null;
  settingsUpdatePending: boolean;
  providerMode: "loading" | "demo" | "desktop" | "unavailable";
  canRequestExit: boolean;
  onRequestExit: () => void;
}) {
  const [credentialRepository, setCredentialRepository] = useState("");
  const [credentialToken, setCredentialToken] = useState("");
  const [logLevelDraft, setLogLevelDraft] = useState(
    settings.configuredLogLevel ?? "",
  );
  const [idleTimeoutDraft, setIdleTimeoutDraft] = useState(
    settings.idleTimeoutMs === undefined ? "" : String(settings.idleTimeoutMs),
  );
  const [settingsFormError, setSettingsFormError] = useState("");
  useEffect(() => {
    setLogLevelDraft(settings.configuredLogLevel ?? "");
    setIdleTimeoutDraft(
      settings.idleTimeoutMs === undefined
        ? ""
        : String(settings.idleTimeoutMs),
    );
  }, [settings.configuredLogLevel, settings.idleTimeoutMs]);
  const settingsUpdateAvailable =
    providerMode === "desktop" &&
    settings.status === "connected" &&
    settings.capabilities.includes("settings.update");
  const autostartGetAvailable =
    providerMode === "desktop" &&
    settings.status === "connected" &&
    isSystemActionAvailable("autostart.get", settings.capabilities);
  const autostartSetAvailable =
    providerMode === "desktop" &&
    settings.status === "connected" &&
    isSystemActionAvailable("autostart.set", settings.capabilities);
  const credentialStatusAvailable =
    providerMode === "desktop" &&
    settings.status === "connected" &&
    isSystemActionAvailable("credential.status", settings.capabilities);
  const credentialSaveAvailable =
    providerMode === "desktop" &&
    settings.status === "connected" &&
    isSystemActionAvailable("credential.save", settings.capabilities);
  const credentialRemoveAvailable =
    providerMode === "desktop" &&
    settings.status === "connected" &&
    isSystemActionAvailable("credential.remove", settings.capabilities);
  const credentialQuery = {
    type: "credential.status",
    repository: credentialRepository,
  } as const;
  const credentialKey = systemActionKey(credentialQuery);
  const credentialState =
    credentialActionStates[credentialKey] ?? emptySystemActionViewState;
  const credentialRepositoryValid = isGitHubRepositoryUrl(credentialRepository);
  const credentialWriteAllowed =
    !credentialState.pending && !credentialState.outcomeUnknown;
  const credentialStatusText = credentialState.outcomeUnknown
    ? t("systemOutcomeUnknown")
    : credentialState.value === null
      ? t("notReported")
      : t(credentialState.value ? "credentialPresent" : "credentialMissing");
  const submitCredential = () => {
    dispatchCredentialSave({
      repository: credentialRepository,
      token: credentialToken,
      available: credentialSaveAvailable,
      allowWrite: credentialWriteAllowed,
      clearToken: () => setCredentialToken(""),
      submit: (operation) => onSystemAction(operation),
    });
  };
  const saveBackendSettings = () => {
    setSettingsFormError("");
    const patch = settingsPatchFromDraft(settings, {
      logLevel: logLevelDraft,
      idleTimeoutMs: idleTimeoutDraft,
    });
    if (!patch.ok) {
      setSettingsFormError(
        t(
          patch.issue === "idle-timeout"
            ? "invalidIdleTimeout"
            : patch.issue === "log-level"
              ? "settingsInvalidLogLevel"
              : "settingsNoChanges",
        ),
      );
      return;
    }
    onAttempt({ type: "settings.update", settings: patch.settings });
  };

  return (
    <>
      <div className="page-header">
        <h1>{t("settings")}</h1>
      </div>
      <div className="settings-main">
        <Card className="settings-card">
          <div className="settings-card__heading">
            <span className="settings-icon">
              <Icon name="sun" size={18} />
            </span>
            <div>
              <h2>{t("appearance")}</h2>
            </div>
          </div>
          <div className="settings-row">
            <div>
              <strong>{t("theme")}</strong>
              <span>{t("themeHelp")}</span>
            </div>
            <div
              className="segmented-control"
              role="group"
              aria-label={t("theme")}
            >
              <button
                type="button"
                aria-pressed={theme === "light"}
                className={theme === "light" ? "selected" : ""}
                onClick={() => setTheme("light")}
              >
                <Icon name="sun" size={15} />
                {t("light")}
              </button>
              <button
                type="button"
                aria-pressed={theme === "dark"}
                className={theme === "dark" ? "selected" : ""}
                onClick={() => setTheme("dark")}
              >
                <Icon name="moon" size={15} />
                {t("dark")}
              </button>
            </div>
          </div>
          <div className="settings-row">
            <div>
              <strong>{t("language")}</strong>
              <span>{t("languageHelp")}</span>
            </div>
            <select
              className="language-select"
              value={language}
              onChange={(event) => setLanguage(event.target.value as Language)}
            >
              <option value="zh">{t("chinese")}</option>
              <option value="en">{t("english")}</option>
            </select>
          </div>
          <div className="settings-save">
            <Button variant="primary" onClick={onSave}>
              {languageSavePending ? t("languageSaving") : t("savePreference")}
            </Button>
            {saved ? (
              <span className="saved-message">
                <Icon name="check" size={15} />
                {t("languageSaved")}
              </span>
            ) : null}
            {nativeLanguageAvailable &&
            (languagePreference.status === "unknown" ||
              languagePreference.storageError != null ||
              settings.languageError != null) ? (
              <Button
                size="small"
                variant="secondary"
                disabled={languageSavePending}
                onClick={onRefreshLanguage}
              >
                {t("languageRefresh")}
              </Button>
            ) : null}
          </div>
          <div className="settings-row">
            <div>
              <strong>{t("configuredLogLevel")}</strong>
              <span>{settings.configuredLogLevel ?? t("notReported")}</span>
            </div>
            <select
              className="language-select"
              aria-label={t("configuredLogLevel")}
              value={logLevelDraft}
              disabled={!settingsUpdateAvailable || settingsUpdatePending}
              onChange={(event) => setLogLevelDraft(event.target.value)}
            >
              <option value="">{t("notReported")}</option>
              {["trace", "debug", "info", "warn", "error", "off"].map(
                (level) => (
                  <option key={level} value={level}>
                    {level}
                  </option>
                ),
              )}
            </select>
          </div>
          <SettingsInfoRow
            title={t("runningLogLevel")}
            detail={settings.logLevel ?? t("runningLogLevelUnknown")}
            state={settings.logLevel ?? t("notReported")}
          />
          <div className="settings-row">
            <div>
              <strong>{t("idleTimeout")}</strong>
              <span>{settings.idleTimeoutMs ?? t("notReported")}</span>
            </div>
            <input
              className="language-select"
              type="number"
              min="1"
              max="86400000"
              step="1"
              aria-label={t("idleTimeout")}
              value={idleTimeoutDraft}
              disabled={!settingsUpdateAvailable || settingsUpdatePending}
              onChange={(event) => setIdleTimeoutDraft(event.target.value)}
            />
          </div>
          {settings.settingsError ? (
            <Notice tone="danger" title={t("settingsReadError")}>
              {settings.settingsError.message}
            </Notice>
          ) : null}
          {settingsFormError ? (
            <Notice tone="danger">{settingsFormError}</Notice>
          ) : null}
          {settingsUpdateAvailable ? (
            <div className="settings-save">
              <Button
                variant="secondary"
                disabled={settingsUpdatePending}
                onClick={saveBackendSettings}
              >
                {settingsUpdatePending
                  ? t("operationRunning")
                  : t("saveSystemSettings")}
              </Button>
            </div>
          ) : null}
        </Card>

        <Card className="settings-card">
          <div className="settings-card__heading">
            <span className="settings-icon">
              <Icon name="activity" size={18} />
            </span>
            <div>
              <h2>{t("connection")}</h2>
            </div>
          </div>
          <SettingsInfoRow
            title={t("hubService")}
            detail={
              providerMode === "desktop" && settings.status === "connected"
                ? t("serviceConnectedBody")
                : t("notConnected")
            }
            state={
              providerMode === "desktop" && settings.status === "connected"
                ? t("serviceConnected")
                : t("notConnected")
            }
          />
          <SettingsInfoRow
            title={t("autostart")}
            detail={
              autostartGetAvailable || autostartSetAvailable
                ? t("autostartHelp")
                : t("autostartUnavailable")
            }
            state={
              autostartActionState.outcomeUnknown
                ? t("systemOutcomeUnknown")
                : autostartActionState.value === null
                  ? t("notReported")
                  : t(
                      autostartActionState.value
                        ? "autostartEnabled"
                        : "autostartDisabled",
                    )
            }
            actionLabel={
              autostartActionState.outcomeUnknown ||
              autostartActionState.value === null
                ? t("queryAutostart")
                : t(
                    autostartActionState.value
                      ? "disableAutostart"
                      : "enableAutostart",
                  )
            }
            onAction={
              autostartActionState.pending
                ? undefined
                : autostartActionState.outcomeUnknown ||
                    autostartActionState.value === null
                  ? autostartGetAvailable
                    ? () => onSystemAction({ type: "autostart.get" })
                    : undefined
                  : autostartSetAvailable
                    ? () =>
                        onSystemAction({
                          type: "autostart.set",
                          enabled: !autostartActionState.value,
                        })
                    : undefined
            }
          />
          <SettingsInfoRow
            title={t("exitOptions")}
            detail={
              canRequestExit
                ? t("exitOptionsAvailable")
                : t("exitOptionsUnavailable")
            }
            state={canRequestExit ? t("available") : t("notReported")}
            actionLabel={t("exitOptions")}
            onAction={canRequestExit ? onRequestExit : undefined}
          />
        </Card>

        <Card className="settings-card">
          <div className="settings-card__heading">
            <span className="settings-icon">
              <Icon name="folder" size={18} />
            </span>
            <div>
              <h2>{t("storage")}</h2>
            </div>
          </div>
          <SettingsInfoRow
            title={t("storage")}
            detail={describeStorageUsage(
              settings.storagePath,
              storageObservation,
              t,
            )}
            state={
              settings.storagePath && providerMode === "desktop"
                ? t("serviceConnected")
                : t("waiting")
            }
            secondaryActionLabel={t("storageClearCache")}
            onSecondaryAction={
              settings.capabilities.includes("storage.clear-cache")
                ? () => onAttempt({ type: "storage.clear-cache" })
                : undefined
            }
            actionLabel={t("storageGc")}
            onAction={
              settings.capabilities.includes("storage.gc")
                ? () => onAttempt({ type: "storage.gc" })
                : undefined
            }
          />
          <StorageUsagePanel
            observation={storageObservation}
            pending={storageUsagePending}
            errorTitleText={
              storageUsageError ? errorTitle(storageUsageError.kind, t) : null
            }
            errorText={
              storageUsageError ? errorBody(storageUsageError, t) : null
            }
            available={
              providerMode === "desktop" &&
              settings.status === "connected" &&
              settings.capabilities.includes("storage.usage")
            }
            providerMode={providerMode}
            language={language}
            t={t}
            onRefresh={() => onAttempt({ type: "storage.usage" })}
          />
          <SettingsInfoRow
            title={t("githubCredentials")}
            detail={t("credentialsHelp")}
            state={credentialStatusText}
          />
          <Field
            id="credential-repository"
            label={t("credentialRepository")}
            hint={t("credentialRepositoryHelp")}
          >
            <input
              id="credential-repository"
              className="field__control"
              type="url"
              value={credentialRepository}
              onChange={(event) => setCredentialRepository(event.target.value)}
              placeholder="https://github.com/owner/repository"
              autoComplete="off"
            />
          </Field>
          <div className="settings-save">
            <Button
              disabled={
                !credentialStatusAvailable ||
                !credentialRepositoryValid ||
                credentialState.pending
              }
              onClick={() => onSystemAction(credentialQuery)}
            >
              {credentialState.pending
                ? t("systemActionPending")
                : t("queryCredential")}
            </Button>
            <Button
              disabled={
                !credentialRemoveAvailable ||
                !credentialRepositoryValid ||
                credentialState.value !== true ||
                !credentialWriteAllowed
              }
              onClick={() =>
                onSystemAction({
                  type: "credential.remove",
                  repository: credentialRepository.trim(),
                })
              }
            >
              {t("removeCredential")}
            </Button>
          </div>
          <Field
            id="credential-token"
            label={t("credentialToken")}
            hint={t("credentialTokenHelp")}
          >
            <input
              id="credential-token"
              className="field__control"
              type="password"
              value={credentialToken}
              onChange={(event) => setCredentialToken(event.target.value)}
              disabled={
                !credentialSaveAvailable ||
                !credentialRepositoryValid ||
                !credentialWriteAllowed
              }
              autoComplete="new-password"
              spellCheck={false}
            />
          </Field>
          {credentialToken.length > 0 &&
          !isVisibleGitHubToken(credentialToken) ? (
            <Notice tone="danger">{t("credentialTokenInvalid")}</Notice>
          ) : null}
          <div className="settings-save">
            <Button
              variant="secondary"
              disabled={
                !credentialSaveAvailable ||
                !credentialRepositoryValid ||
                !isVisibleGitHubToken(credentialToken) ||
                !credentialWriteAllowed
              }
              onClick={submitCredential}
            >
              {credentialState.pending
                ? t("systemActionPending")
                : t("saveCredential")}
            </Button>
          </div>
          {credentialState.outcomeUnknown ? (
            <Notice tone="warning" title={t("systemOutcomeUnknown")}>
              {t("credentialQueryBeforeRetry")}
            </Notice>
          ) : null}
        </Card>
      </div>
    </>
  );
}

function SettingsInfoRow({
  title,
  detail,
  state,
  secondaryActionLabel,
  onSecondaryAction,
  actionLabel,
  onAction,
}: {
  title: string;
  detail: string;
  state: string;
  secondaryActionLabel?: string;
  onSecondaryAction?: () => void;
  actionLabel?: string;
  onAction?: () => void;
}) {
  return (
    <div className="settings-info-row">
      <div>
        <strong>{title}</strong>
        <span>{detail}</span>
      </div>
      <div className="settings-info-row__action">
        <Badge tone="neutral">{state}</Badge>
        {secondaryActionLabel ? (
          <Button
            size="small"
            variant="quiet"
            disabled={!onSecondaryAction}
            onClick={onSecondaryAction}
          >
            {secondaryActionLabel}
          </Button>
        ) : null}
        {actionLabel ? (
          <Button
            size="small"
            variant="quiet"
            disabled={!onAction}
            onClick={onAction}
          >
            {actionLabel}
          </Button>
        ) : null}
      </div>
    </div>
  );
}

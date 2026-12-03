import type { HubEngineLogEntry, HubPlugin, HubSnapshot } from "./model.js";
import type { OperationStore } from "./operation-state.js";

export const BUILTIN_APPS_PLUGIN_ID = "com.hub.builtin.apps";
export const BUILTIN_LOGS_PLUGIN_ID = "com.hub.builtin.logs";
const BUILTIN_PLUGIN_STORAGE_KEY = "hub-builtin-ui-plugins";

export interface BuiltinPluginState {
  appsEnabled: boolean;
  logsEnabled: boolean;
}

export interface SimpleStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

export const defaultBuiltinPluginState: BuiltinPluginState = {
  appsEnabled: true,
  logsEnabled: true,
};

export function readBuiltinPluginState(
  storage?: SimpleStorage | null,
): BuiltinPluginState {
  if (!storage) return { ...defaultBuiltinPluginState };
  try {
    const raw = storage.getItem(BUILTIN_PLUGIN_STORAGE_KEY);
    if (!raw) return { ...defaultBuiltinPluginState };
    const parsed = JSON.parse(raw) as Partial<BuiltinPluginState>;
    return {
      appsEnabled:
        typeof parsed.appsEnabled === "boolean" ? parsed.appsEnabled : true,
      logsEnabled:
        typeof parsed.logsEnabled === "boolean" ? parsed.logsEnabled : true,
    };
  } catch {
    return { ...defaultBuiltinPluginState };
  }
}

export function saveBuiltinPluginState(
  storage: SimpleStorage | null | undefined,
  state: BuiltinPluginState,
): boolean {
  if (!storage) return false;
  try {
    storage.setItem(BUILTIN_PLUGIN_STORAGE_KEY, JSON.stringify(state));
    return true;
  } catch {
    return false;
  }
}

export function isBuiltinPluginId(pluginId: string): boolean {
  return (
    pluginId === BUILTIN_APPS_PLUGIN_ID || pluginId === BUILTIN_LOGS_PLUGIN_ID
  );
}

export function builtinUiPlugins(
  state: BuiltinPluginState,
  appVersion = "0.1.0",
): HubPlugin[] {
  return [
    {
      id: BUILTIN_APPS_PLUGIN_ID,
      name: "应用",
      description: {
        zh: "合并工具库、工具详情与 AI 文档接入入口。",
        en: "Unified tool library, tool details, and AI integration guide copy.",
      },
      version: appVersion,
      state: state.appsEnabled ? "enabled" : "disabled",
      extension: "ui",
      runtimeState: state.appsEnabled ? "running" : "disabled",
    },
    {
      id: BUILTIN_LOGS_PLUGIN_ID,
      name: "日志",
      description: {
        zh: "优化显示工具调用记录与 HUB 引擎日志详情；停用不影响引擎核心日志记录与底部 Console。",
        en: "Enhanced viewer for tool call records and HUB engine logs; disabling does not stop core logging.",
      },
      version: appVersion,
      state: state.logsEnabled ? "enabled" : "disabled",
      extension: "ui",
      runtimeState: state.logsEnabled ? "running" : "disabled",
    },
  ];
}

export function mergeHubPlugins(
  state: BuiltinPluginState,
  externalPlugins: HubPlugin[],
  appVersion = "0.1.0",
): HubPlugin[] {
  const builtins = builtinUiPlugins(state, appVersion);
  const filteredExternal = externalPlugins.filter(
    (plugin) => !isBuiltinPluginId(plugin.id),
  );
  return [...builtins, ...filteredExternal];
}

/**
 * 汇总 HUB 引擎核心日志与当前会话实时操作日志，供底部 Console 栏和「日志」插件共用。
 */
export function collectEngineLogs(
  snapshot: HubSnapshot,
  operationStore: OperationStore,
): HubEngineLogEntry[] {
  const baseLogs: HubEngineLogEntry[] = (snapshot.engineLogs ?? []).map(
    (entry) => ({
      ...entry,
      level: normalizeLogLevel(entry.level),
    }),
  );

  const sessionLogs: HubEngineLogEntry[] = [];
  const activities = Object.values(operationStore.byId).sort((a, b) =>
    a.startedAt.localeCompare(b.startedAt),
  );
  for (const activity of activities) {
    const source = activity.toolId ?? activity.type;
    for (let index = 0; index < activity.logs.length; index++) {
      const log = activity.logs[index]!;
      sessionLogs.push({
        id: `op-log-${activity.operationId}-${index}`,
        timestamp: activity.startedAt,
        level: normalizeLogLevel(log.level),
        source,
        message: log.message,
      });
    }
    if (activity.error) {
      sessionLogs.push({
        id: `op-err-${activity.operationId}`,
        timestamp: activity.finishedAt ?? activity.startedAt,
        level: "error",
        source,
        message: `${activity.error.code}: ${activity.error.message}`,
      });
    }
  }

  // 若快照与会话均尚无日志，根据当前连接状态生成一条引擎状态摘要作为初始 Console 行。
  if (baseLogs.length === 0 && sessionLogs.length === 0) {
    if (snapshot.status === "connected") {
      return [
        {
          id: "engine-status-ready",
          timestamp: null,
          level: "info",
          source: "hub",
          message: `HUB engine connected (tools=${snapshot.tools.length}, activeCalls=${snapshot.activeCalls.length})`,
        },
      ];
    }
    if (snapshot.status === "offline") {
      return [
        {
          id: "engine-status-offline",
          timestamp: null,
          level: "warn",
          source: "hub",
          message: "HUB local daemon is offline",
        },
      ];
    }
    return [];
  }

  return [...baseLogs, ...sessionLogs];
}

export type LogLevelFilter = "all" | "error" | "warn" | "info" | "debug";

export function filterEngineLogs(
  logs: HubEngineLogEntry[],
  filters: {
    level: LogLevelFilter;
    source: string;
    query: string;
  },
): HubEngineLogEntry[] {
  const term = filters.query.trim().toLocaleLowerCase();
  return logs.filter((entry) => {
    const normalized = normalizeLogLevel(entry.level);
    if (filters.level !== "all") {
      if (filters.level === "debug") {
        if (normalized !== "debug" && normalized !== "trace") return false;
      } else if (normalized !== filters.level) {
        return false;
      }
    }
    if (filters.source !== "all" && entry.source !== filters.source) {
      return false;
    }
    if (term) {
      const haystack =
        `${entry.source} ${entry.level} ${entry.message} ${entry.timestamp ?? ""}`.toLocaleLowerCase();
      if (!haystack.includes(term)) return false;
    }
    return true;
  });
}

export function normalizeLogLevel(level: string): string {
  const lower = level.trim().toLocaleLowerCase();
  if (lower === "fatal" || lower === "error") return "error";
  if (lower === "warning" || lower === "warn") return "warn";
  if (lower === "debug" || lower === "trace") return lower;
  return "info";
}

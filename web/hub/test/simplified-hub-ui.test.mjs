import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import App from "../src/App.tsx";
import {
  buildAiToolIntegrationDoc,
  buildAiToolPublishDoc,
} from "../src/data/ai-integration-doc.ts";
import {
  BUILTIN_APPS_PLUGIN_ID,
  BUILTIN_LOGS_PLUGIN_ID,
  collectEngineLogs,
  filterEngineLogs,
  mergeHubPlugins,
  readBuiltinPluginState,
  saveBuiltinPluginState,
} from "../src/data/builtin-plugins.ts";
import {
  isHubExecuteReceipt,
  isSafeToolIconDataUri,
  mapDesktopSnapshot,
  operationArgs,
} from "../src/data/desktop-contract.ts";
import { reorderCatalogTools } from "../src/data/catalog-preferences.ts";
import {
  planDirectoryDragReorder,
  reorderToolsByDrag,
} from "../src/data/directory-preferences.ts";
import { emptyOperationStore } from "../src/data/operation-state.ts";
import { TauriHubProvider } from "../src/data/tauri-provider.ts";
import { launchOperationFor } from "../src/data/tool-actions.ts";
import {
  autoUpdateIdentityKey,
  selectAutoUpdateCheckToolIds,
} from "../src/data/tool-update.ts";

test("AI tool integration guide includes HUB_HOME, manifest schema, JSON-RPC handshake, and dev verification commands", () => {
  const zhDoc = buildAiToolIntegrationDoc({
    language: "zh",
    hubHome: "D:/HUB/.hub-test",
  });
  assert.match(zhDoc, /D:\/HUB\/\.hub-test/);
  assert.match(zhDoc, /hub\.tool\.toml/);
  assert.match(zhDoc, /hub\.hello/);
  assert.match(zhDoc, /hub\.register/);
  assert.match(zhDoc, /tool\.invoke/);
  assert.match(zhDoc, /hub dev validate/);
  assert.match(zhDoc, /hub dev link/);
  assert.match(zhDoc, /hub dev call/);

  const enDoc = buildAiToolIntegrationDoc({ language: "en" });
  assert.match(enDoc, /# HUB Tool AI Integration Guide/);
  assert.match(enDoc, /hub\.tool\.toml/);
  assert.match(enDoc, /hub dev validate/);
  assert.match(zhDoc, /repos\/<tool\.id>/);
  assert.match(zhDoc, /HUB_TOOL_DATA_DIR/);
  assert.match(zhDoc, /HUB_TOOL_CACHE_DIR/);
  assert.match(zhDoc, /HUB_TOOL_BIN/);
  assert.match(zhDoc, /skills\/hub-tool-integration\/SKILL\.md/);

  const publishZh = buildAiToolPublishDoc({
    language: "zh",
    hubHome: "D:\\HUB\\.hub-test",
    toolId: "com.example.demo",
    currentVersion: "0.1.0",
  });
  assert.match(
    publishZh,
    /D:\/HUB\/\.hub-test\/skills\/hub-tool-publish\/SKILL\.md/,
  );
  assert.match(publishZh, /D:\/HUB\/\.hub-test\/repos\/com\.example\.demo/);
  assert.match(publishZh, /hub install/);
  assert.match(publishZh, /hub tool use-release com\.example\.demo/);
});

test("built-in UI plugins (应用 & 日志) persist toggle state and merge cleanly with external plugins", () => {
  const backing = new Map();
  const storage = {
    getItem: (key) => backing.get(key) ?? null,
    setItem: (key, value) => backing.set(key, value),
  };

  const initial = readBuiltinPluginState(storage);
  assert.deepEqual(initial, { appsEnabled: true, logsEnabled: true });

  assert.equal(
    saveBuiltinPluginState(storage, { appsEnabled: true, logsEnabled: false }),
    true,
  );
  const reloaded = readBuiltinPluginState(storage);
  assert.deepEqual(reloaded, { appsEnabled: true, logsEnabled: false });

  const external = [
    {
      id: "com.example.external",
      name: "External Plugin",
      description: { zh: "外部扩展", en: "External extension" },
      version: "1.2.0",
      state: "enabled",
      extension: "middleware",
      runtimeState: "running",
    },
  ];
  const merged = mergeHubPlugins(reloaded, external, "0.1.0");
  assert.equal(merged.length, 3);
  assert.equal(merged[0].id, BUILTIN_APPS_PLUGIN_ID);
  assert.equal(merged[0].state, "enabled");
  assert.equal(merged[1].id, BUILTIN_LOGS_PLUGIN_ID);
  assert.equal(merged[1].state, "disabled");
  assert.equal(merged[2].id, "com.example.external");
});

test("core engine logs remain active regardless of Logs plugin state and support level/source/query filtering", () => {
  const snapshot = {
    status: "connected",
    appVersion: "0.1.0",
    sessionId: "s-1",
    sequence: 3,
    tools: [],
    connectedToolIds: [],
    calls: [],
    activeCalls: [],
    operations: [],
    engineLogs: [
      {
        id: "log-1",
        timestamp: "2026-12-01T00:10:00.000Z",
        level: "INFO",
        source: "hubd",
        message: "daemon ready",
      },
      {
        id: "log-2",
        timestamp: "2026-12-01T00:11:00.000Z",
        level: "ERROR",
        source: "com.example.tool",
        message: "failed to parse scene node",
      },
    ],
    plugins: [],
    settings: {
      status: "connected",
      capabilities: [],
      installSources: [],
    },
  };
  const store = {
    ...emptyOperationStore(),
    byId: {
      "op-1": {
        operationId: "op-1",
        type: "tool.invoke",
        toolId: "com.example.tool",
        status: "failed",
        submitting: false,
        cancellable: false,
        startedAt: "2026-12-01T00:12:00.000Z",
        finishedAt: "2026-12-01T00:12:01.000Z",
        logs: [{ level: "warn", message: "retrying connection" }],
        error: { code: "timeout", message: "request timed out" },
      },
    },
  };

  const collected = collectEngineLogs(snapshot, store);
  assert.equal(collected.length, 4);
  assert.equal(collected[0].level, "info");
  assert.equal(collected[1].level, "error");
  assert.equal(collected[2].level, "warn");
  assert.equal(collected[3].level, "error");

  assert.equal(
    filterEngineLogs(collected, { level: "error", source: "all", query: "" })
      .length,
    2,
  );
  assert.equal(
    filterEngineLogs(collected, {
      level: "all",
      source: "hubd",
      query: "ready",
    }).length,
    1,
  );
});

test("mapDesktopSnapshot accepts optional appVersion and engineLogs and rejects malformed engineLogs", () => {
  const baseWire = {
    status: "connected",
    sessionId: "sess-logs",
    sequence: 2,
    connectedTools: [],
    tools: [],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [],
    settings: {
      status: "connected",
      capabilities: [],
      installSources: [],
    },
  };

  const legacyMapped = mapDesktopSnapshot(baseWire);
  assert.equal(legacyMapped.appVersion, undefined);
  assert.equal(legacyMapped.debugBuild, undefined);
  assert.equal(legacyMapped.engineLogs, undefined);

  const enrichedMapped = mapDesktopSnapshot({
    ...baseWire,
    appVersion: "0.1.0",
    debugBuild: true,
    engineLogs: [
      {
        id: "engine-log-0",
        timestamp: "2026-12-01T00:10:00.100Z",
        level: "info",
        source: "hubd",
        message: "daemon ready",
      },
    ],
  });
  assert.equal(enrichedMapped.appVersion, "0.1.0");
  assert.equal(enrichedMapped.debugBuild, true);
  assert.equal(enrichedMapped.engineLogs?.length, 1);
  assert.equal(enrichedMapped.engineLogs?.[0].source, "hubd");

  assert.throws(
    () =>
      mapDesktopSnapshot({
        ...baseWire,
        engineLogs: [{ id: 123 }],
      }),
    /Invalid desktop snapshot/,
  );
});

test("simplified App shell renders custom titlebar, unified navigation, copyable Add Tool action, and bottom Console without redundant chrome", () => {
  const html = renderToStaticMarkup(createElement(App));

  // 自绘窗口标题栏：最左侧刷新、居中品牌图标 + HUB + 右下角小字版本
  assert.match(html, /class="window-titlebar"/);
  assert.match(html, /class="window-titlebar__brand-icon"/);
  assert.match(html, /刷新/);
  assert.match(html, />HUB</);
  assert.match(html, />v0\.1\.0</);

  // 简化导航：应用、日志、插件、设置
  assert.match(html, />应用</);
  assert.match(html, />日志</);
  assert.match(html, />插件</);
  assert.match(html, />设置</);

  // 添加工具与底部 Console 栏
  assert.match(html, />添加工具</);
  assert.match(html, />Console</);

  // 确认移除了面包屑导航及冗余模式字样/提示条
  assert.doesNotMatch(html, /面包屑/);
  assert.doesNotMatch(html, /独立模式/);
  assert.doesNotMatch(html, /示例数据/);
  assert.doesNotMatch(html, /个人工作区/);

  // 确认未发布的 repos 开发态工具显示「开发态」徽标，且移除了冗余的「已安装」、置顶、隐藏、上下箭头与手动检查更新按钮
  assert.match(html, />开发态</);
  assert.match(html, /class="tool-mark__img"/);
  assert.match(html, /tool-card--draggable/);
  assert.match(html, /class="tool-card__detail-row"/);
  assert.doesNotMatch(html, />已安装</);
  assert.doesNotMatch(html, />置顶</);
  assert.doesNotMatch(html, />隐藏</);
  assert.doesNotMatch(html, />检查更新</);
  assert.doesNotMatch(html, />↑</);
  assert.doesNotMatch(html, />↓</);
});

test("tool icon validation, drag-reorder helpers, and automatic update-check selector behave deterministically", () => {
  const validSvgUri =
    "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciLz4=";
  assert.equal(isSafeToolIconDataUri(validSvgUri), true);
  assert.equal(isSafeToolIconDataUri("https://evil.example/icon.svg"), false);
  assert.equal(isSafeToolIconDataUri("javascript:alert(1)"), false);

  const zhDoc = buildAiToolIntegrationDoc({ language: "zh" });
  assert.match(zhDoc, /icon = "icon\.svg"/);

  const sampleTools = [
    {
      id: "tool.a",
      version: "1.0.0",
      state: "installed",
      hasRelease: true,
      source: { kind: "local", location: "D:/a", revision: null },
      updateAvailable: null,
      updateCheck: {
        status: "not-checked",
        checkedAt: null,
        expiresAt: null,
        error: null,
      },
      preference: { pinned: true, visible: false, order: 5 },
    },
    {
      id: "tool.b",
      version: "1.0.0",
      state: "installed",
      hasRelease: true,
      source: {
        kind: "github",
        location: "https://github.com/x/b",
        revision: null,
      },
      updateAvailable: false,
      updateCheck: {
        status: "current",
        checkedAt: 1000,
        expiresAt: 9000,
        error: null,
      },
      preference: { pinned: false, visible: true, order: 1 },
    },
    {
      id: "tool.c",
      version: "0.1.0",
      state: "installed",
      hasRelease: false,
      hasRepo: true,
      source: { kind: "local", location: "D:/repos/c", revision: null },
      updateAvailable: null,
      updateCheck: {
        status: "not-checked",
        checkedAt: null,
        expiresAt: null,
        error: null,
      },
      preference: { pinned: false, visible: true, order: 2 },
    },
  ];

  // 自动更新检查：仅选中已发布且未检查（或已过期）的工具，跳过仅开发态与未过期的工具
  const checked = new Set();
  assert.deepEqual(
    selectAutoUpdateCheckToolIds(sampleTools, true, new Set(), checked, 2000),
    ["tool.a"],
  );
  checked.add(autoUpdateIdentityKey(sampleTools[0]));
  assert.deepEqual(
    selectAutoUpdateCheckToolIds(sampleTools, true, new Set(), checked, 2000),
    [],
  );
  // 过期后自动重新检查
  assert.deepEqual(
    selectAutoUpdateCheckToolIds(sampleTools, true, new Set(), checked, 10000),
    ["tool.b"],
  );

  // 拖拽调整顺序：从后往前拖动并归一化顺序与可见性
  const reordered = reorderToolsByDrag(sampleTools, "tool.c", "tool.a");
  assert.deepEqual(
    reordered.map((item) => [
      item.id,
      item.preference.order,
      item.preference.visible,
    ]),
    [
      ["tool.c", 0, true],
      ["tool.a", 1, true],
      ["tool.b", 2, true],
    ],
  );
  const patches = planDirectoryDragReorder(sampleTools, "tool.c", "tool.a");
  assert.deepEqual(patches, [
    {
      toolId: "tool.c",
      preference: { pinned: false, visible: true, order: 0 },
    },
    {
      toolId: "tool.a",
      preference: { pinned: false, visible: true, order: 1 },
    },
    {
      toolId: "tool.b",
      preference: { pinned: false, visible: true, order: 2 },
    },
  ]);

  const localReordered = reorderCatalogTools(
    {
      pinnedIds: ["tool.a"],
      hiddenIds: ["tool.b"],
      orderedIds: ["tool.a", "tool.b"],
    },
    ["tool.a", "tool.b", "tool.c"],
    "tool.c",
    "tool.a",
  );
  assert.deepEqual(localReordered, {
    pinnedIds: [],
    hiddenIds: [],
    orderedIds: ["tool.c", "tool.a", "tool.b"],
  });

  // 启动动作推导：含无参或枚举默认入参 open 能力的 GUI 工具直接调用 open 唤起窗口，否则回退 tool.start
  assert.deepEqual(
    launchOperationFor({
      id: "dev.docmap.canvas",
      capabilities: [
        {
          name: "open",
          inputSchema: {
            type: "object",
            additionalProperties: false,
            properties: {},
          },
        },
      ],
    }),
    {
      type: "tool.invoke",
      capability: "dev.docmap.canvas.open",
      input: {},
    },
  );
  assert.deepEqual(
    launchOperationFor({
      id: "dev.docmap.editor",
      capabilities: [
        {
          name: "open",
          inputSchema: {
            type: "object",
            required: ["action"],
            properties: {
              action: { enum: ["open", "new", "demo"] },
              nodeId: { type: "string" },
            },
            allOf: [
              {
                if: { properties: { action: { const: "open" } } },
                then: { required: ["nodeId"] },
              },
            ],
          },
        },
      ],
    }),
    {
      type: "tool.invoke",
      capability: "dev.docmap.editor.open",
      input: { action: "new" },
    },
  );
  assert.deepEqual(
    launchOperationFor({
      id: "com.example.daemon",
      capabilities: [],
    }),
    {
      type: "tool.start",
      toolId: "com.example.daemon",
    },
  );
});

test("unified 4-directory storage scope, runSource switch, multi-folder open, and clear-cache contracts validate strictly", async () => {
  const scope9 = [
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
  const makeItems = (keys) =>
    keys.map((key) => ({
      key,
      state: "complete",
      reason: null,
      logicalBytes: 128,
      observedBytes: 128,
      files: 1,
      directories: 1,
      rejected: 0,
    }));

  const receipt9 = {
    kind: "storage-usage",
    state: "complete",
    usedBytes: 128 * 9,
    observedBytes: 128 * 9,
    startedAtMs: 100,
    finishedAtMs: 112,
    elapsedMs: 12,
    stale: false,
    byteSemantics: "logical-per-path",
    atomicSnapshot: false,
    scope: scope9,
    maximumEntries: 100000,
    maximumDepth: 32,
    cooperativeBudgetMs: 2000,
    visitedEntries: 18,
    items: makeItems(scope9),
  };
  assert.equal(isHubExecuteReceipt(receipt9), true);
  assert.equal(
    isHubExecuteReceipt({ ...receipt9, scope: ["repos", "unknown"] }),
    false,
  );

  const mapped = mapDesktopSnapshot({
    status: "connected",
    sessionId: "sess-v4",
    sequence: 5,
    connectedTools: [],
    tools: [
      {
        id: "com.example.dev-only",
        name: "Dev Only",
        description: "Repo tool",
        category: "utility",
        version: "0.1.0",
        latestVersion: null,
        state: "installed",
        runSource: "dev",
        hasRelease: false,
        hasRepo: true,
        shimPath: "D:\\HUB\\.hub\\bin\\com.example.dev-only.exe",
        publisher: null,
        source: {
          kind: "local",
          location: "D:/HUB/.hub/repos/com.example.dev-only",
          revision: null,
        },
        canUpgrade: false,
        installedVersions: [],
        capabilities: [],
        dependencies: [],
      },
    ],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [],
    settings: {
      status: "connected",
      storageUsage: {
        state: "not-measured",
        usedBytes: null,
        stale: true,
        scope: scope9,
      },
      capabilities: [
        "tool.open-folder",
        "tool.set-run-source",
        "storage.clear-cache",
      ],
      installSources: ["local"],
    },
  });
  assert.equal(mapped.tools[0].runSource, "dev");
  assert.equal(mapped.tools[0].hasRelease, false);
  assert.equal(mapped.tools[0].hasRepo, true);
  assert.equal(
    mapped.tools[0].shimPath,
    "D:\\HUB\\.hub\\bin\\com.example.dev-only.exe",
  );

  assert.deepEqual(
    operationArgs({
      type: "tool.open-folder",
      toolId: "com.example.dev-only",
      folder: "userdata",
    }),
    {
      request: {
        type: "tool.open-folder",
        toolId: "com.example.dev-only",
        folder: "userdata",
      },
    },
  );
  assert.throws(() =>
    operationArgs({
      type: "tool.open-folder",
      toolId: "com.example.dev-only",
      folder: "outside",
    }),
  );

  const clearCacheArgs = operationArgs({ type: "storage.clear-cache" });
  assert.equal(clearCacheArgs.request.type, "storage.clear-cache");
  assert.match(clearCacheArgs.request.operationId, /^[0-9a-f-]{36}$/);

  const calls = [];
  const provider = new TauriHubProvider({
    invoke: async (cmd, args) => {
      calls.push([cmd, args]);
      return {
        kind: "tool-run-source-updated",
        toolId: "com.example.dev-only",
        runSource: "dev",
      };
    },
    listen: async () => () => {},
  });
  const switchReceipt = await provider.execute({
    type: "tool.set-run-source",
    toolId: "com.example.dev-only",
    runSource: "dev",
  });
  assert.equal(switchReceipt.kind, "tool-run-source-updated");
  assert.equal(calls.length, 1);
});

import {
  HubDataError,
  type HubDataProvider,
  type HubOperationResult,
  type HubSnapshot,
} from "./model.js";
export type {
  HubCall,
  HubDataProvider,
  HubPlugin,
  HubTool,
  Localized,
  ToolState,
} from "./model.js";
import type {
  HubCall,
  HubEngineLogEntry,
  HubPlugin,
  HubTool,
} from "./model.js";

export interface DemoDataProvider extends HubDataProvider {
  listTools(): HubTool[];
  listCalls(): HubCall[];
  listPlugins(): HubPlugin[];
}

function svgIconDataUri(svg: string): string {
  const bytes = new TextEncoder().encode(svg);
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return `data:image/svg+xml;base64,${btoa(binary)}`;
}

const DEMO_ICONS = {
  atlas: svgIconDataUri(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none"><rect width="64" height="64" rx="15" fill="#2563EB"/><path d="M18 23L32 15L46 23V39L32 47L18 39V23Z" stroke="#FFFFFF" stroke-width="3" stroke-linejoin="round"/><path d="M18 23L32 31L46 23M32 31V47" stroke="#BFDBFE" stroke-width="2.6"/></svg>',
  ),
  pixel: svgIconDataUri(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none"><rect width="64" height="64" rx="15" fill="#7C3AED"/><rect x="15" y="17" width="34" height="12" rx="4" fill="#FFFFFF"/><rect x="15" y="35" width="24" height="12" rx="4" fill="#DDD6FE"/><circle cx="45" cy="41" r="4" fill="#FDE68A"/></svg>',
  ),
  orbit: svgIconDataUri(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none"><rect width="64" height="64" rx="15" fill="#059669"/><circle cx="32" cy="32" r="16" stroke="#A7F3D0" stroke-width="2.8"/><path d="M24 32.5L29.5 38L40.5 26.5" stroke="#FFFFFF" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  ),
  mesh: svgIconDataUri(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none"><rect width="64" height="64" rx="15" fill="#D97706"/><circle cx="20" cy="22" r="4.5" fill="#FFFFFF"/><circle cx="44" cy="22" r="4.5" fill="#FEF3C7"/><circle cx="32" cy="44" r="5" fill="#FFFFFF"/><path d="M23.5 24.5L29.5 40M40.5 24.5L34.5 40M24.5 22H39.5" stroke="#FDE68A" stroke-width="2.6"/></svg>',
  ),
};

const tools: HubTool[] = [
  {
    id: "com.hub.asset-exporter",
    icon: DEMO_ICONS.atlas,
    name: { zh: "Atlas 资产导出", en: "Atlas Asset Exporter" },
    description: {
      zh: "将场景资产整理成可交付的标准目录与清单。",
      en: "Package scene assets into a clean delivery folder and manifest.",
    },
    category: { zh: "内容制作", en: "Content" },
    version: "1.4.2",
    latestVersion: "1.5.0",
    state: "update",
    runSource: "release",
    hasRelease: true,
    hasRepo: true,
    shimPath: "C:\\Users\\demo\\.hub\\bin\\com.hub.asset-exporter.exe",
    canUpgrade: true,
    source: {
      kind: "local",
      location: "D:/examples/atlas-asset-exporter",
      revision: null,
    },
    installedVersions: [
      { version: "1.4.2", current: true, installedAt: "2026-10-28T00:00:00Z" },
      { version: "1.3.5", current: false, installedAt: "2026-09-12T00:00:00Z" },
    ],
    initials: "AT",
    accent: "blue",
    publisher: { zh: "HUB 示例团队", en: "HUB Sample Team" },
    updated: "2026-10-28",
    size: "18.4 MB",
    capabilities: [
      {
        name: "export",
        description: {
          zh: "检查场景并生成交付目录。",
          en: "Check a scene and create its delivery package.",
        },
        input: "source_path: string",
        output: "manifest_path: string",
      },
      {
        name: "inspect",
        description: {
          zh: "列出场景中待处理的资源。",
          en: "List assets that need attention in a scene.",
        },
        input: "scene_id: string",
        output: "asset_count: number",
      },
    ],
    dependencies: ["com.hub.scene-parser ^2.0", "Python >= 3.10"],
  },
  {
    id: "com.hub.batch-renamer",
    icon: DEMO_ICONS.pixel,
    name: { zh: "Pixel 批量重命名", en: "Pixel Batch Renamer" },
    description: {
      zh: "按规则预览并重命名项目文件，保留可读的变更记录。",
      en: "Preview and rename project files with a readable change log.",
    },
    category: { zh: "文件管理", en: "Files" },
    version: "2.1.0",
    state: "installed",
    runSource: "release",
    hasRelease: true,
    hasRepo: false,
    shimPath: "C:\\Users\\demo\\.hub\\bin\\com.hub.batch-renamer.exe",
    source: {
      kind: "github",
      location: "https://github.com/example/pixel-batch-renamer",
      revision: "v2.1.0",
    },
    installedVersions: [
      { version: "2.1.0", current: true, installedAt: "2026-10-12T00:00:00Z" },
    ],
    initials: "PX",
    accent: "violet",
    publisher: { zh: "HUB 示例团队", en: "HUB Sample Team" },
    updated: "2026-10-12",
    size: "6.2 MB",
    capabilities: [
      {
        name: "rename.preview",
        description: {
          zh: "生成重命名预览，不修改源文件。",
          en: "Create a rename preview without changing source files.",
        },
        input: "directory: string",
        output: "changes: array",
      },
    ],
    dependencies: ["Python >= 3.9"],
  },
  {
    id: "com.hub.pipeline-check",
    icon: DEMO_ICONS.orbit,
    name: { zh: "Orbit 流程检查", en: "Orbit Pipeline Check" },
    description: {
      zh: "集中查看提交目录中的命名、结构与必需文件检查项。",
      en: "Review naming, folder structure, and required files before delivery.",
    },
    category: { zh: "质量检查", en: "Quality" },
    version: "—",
    state: "available",
    initials: "OR",
    accent: "green",
    publisher: "Studio Orbit",
    updated: "2026-11-02",
    size: "12.8 MB",
    capabilities: [
      {
        name: "check.delivery",
        description: {
          zh: "检查目录是否满足交付规范。",
          en: "Check whether a folder meets delivery requirements.",
        },
        input: "folder: string",
        output: "findings: array",
      },
    ],
    dependencies: ["com.hub.ruleset ^1.3"],
  },
  {
    id: "com.hub.scene-inspector",
    icon: DEMO_ICONS.mesh,
    name: { zh: "Mesh 场景检查", en: "Mesh Scene Inspector" },
    description: {
      zh: "扫描场景中的命名、引用与孤立节点问题。",
      en: "Scan scenes for naming, reference, and orphan-node issues.",
    },
    category: { zh: "内容制作", en: "Content" },
    version: "0.9.6",
    state: "installed",
    runSource: "dev",
    hasRelease: false,
    hasRepo: true,
    shimPath: "C:\\Users\\demo\\.hub\\bin\\com.hub.scene-inspector.exe",
    initials: "MS",
    accent: "amber",
    publisher: { zh: "HUB 示例团队", en: "HUB Sample Team" },
    updated: "2026-09-19",
    size: "9.1 MB",
    capabilities: [
      {
        name: "scene.scan",
        description: {
          zh: "读取场景摘要与检查结果。",
          en: "Read a scene summary and its findings.",
        },
        input: "scene_file: string",
        output: "findings: array",
      },
    ],
    dependencies: ["Python >= 3.10"],
  },
];

const calls: HubCall[] = [
  {
    id: "inv-8f31",
    tool: "com.hub.asset-exporter",
    caller: "Blender Connector",
    capability: "com.hub.asset-exporter.export",
    status: "running",
    duration: "00:18",
    time: "刚刚",
  },
  {
    id: "inv-8f2d",
    tool: "com.hub.batch-renamer",
    caller: "HUB CLI",
    capability: "com.hub.batch-renamer.rename.preview",
    status: "success",
    duration: "00:02",
    time: "2 分钟前",
  },
  {
    id: "inv-8f19",
    tool: "com.hub.scene-inspector",
    caller: "com.hub.asset-exporter",
    capability: "com.hub.scene-inspector.scene.scan",
    status: "failed",
    duration: "00:05",
    time: "11 分钟前",
  },
];

const plugins: HubPlugin[] = [
  {
    id: "com.hub.plugin.local-source",
    name: "Local Source",
    description: {
      zh: "从本地目录发现并管理工具包。",
      en: "Discover and manage tool packages from local folders.",
    },
    version: "1.0.0",
    state: "enabled",
    extension: "source",
  },
  {
    id: "com.hub.plugin.tcp-transport",
    name: "TCP Transport",
    description: {
      zh: "通过本机回环地址连接工具进程。",
      en: "Connect tool processes over a loopback endpoint.",
    },
    version: "1.1.2",
    state: "enabled",
    extension: "transport",
  },
  {
    id: "com.hub.plugin.mcp-gateway",
    name: "MCP Gateway",
    description: {
      zh: "为兼容的 AI 助手提供 HUB 工具目录。",
      en: "Expose the HUB catalog to compatible AI clients.",
    },
    version: "0.4.0",
    state: "disabled",
    extension: "gateway",
  },
];

const engineLogs: HubEngineLogEntry[] = [
  {
    id: "demo-log-1",
    timestamp: "2026-12-01T00:18:10.120Z",
    level: "info",
    source: "hubd",
    message: "daemon ready (installed_tools=3)",
  },
  {
    id: "demo-log-2",
    timestamp: "2026-12-01T00:18:42.405Z",
    level: "info",
    source: "com.hub.batch-renamer",
    message:
      "call com.hub.batch-renamer.rename.preview from HUB CLI succeeded (2012ms)",
  },
  {
    id: "demo-log-3",
    timestamp: "2026-12-01T00:19:15.880Z",
    level: "error",
    source: "com.hub.scene-inspector",
    message:
      "call com.hub.scene-inspector.scene.scan failed: missing scene node root",
  },
  {
    id: "demo-log-4",
    timestamp: "2026-12-01T00:20:01.032Z",
    level: "info",
    source: "com.hub.asset-exporter",
    message: "exporting scene package (progress 45%)",
  },
];

/** 示例适配器只提供静态预览数据，不调用 hubd 或模拟写操作成功。 */
export const demoProvider: DemoDataProvider = {
  source: "demo",
  listTools: () =>
    tools.map((tool) => ({
      ...tool,
      capabilities: [...tool.capabilities],
      dependencies: [...tool.dependencies],
    })),
  listCalls: () => calls.map((call) => ({ ...call })),
  listPlugins: () => plugins.map((plugin) => ({ ...plugin })),
  async getSnapshot(): Promise<HubSnapshot> {
    return {
      status: "connected",
      appVersion: "0.1.0",
      sessionId: "demo-preview",
      sequence: 0,
      tools: this.listTools(),
      connectedToolIds: [
        "com.hub.asset-exporter",
        "com.hub.batch-renamer",
        "com.hub.scene-inspector",
      ],
      calls: this.listCalls(),
      activeCalls: this.listCalls().filter((call) => call.status === "running"),
      operations: [],
      engineLogs: engineLogs.map((entry) => ({ ...entry })),
      plugins: this.listPlugins(),
      settings: {
        status: "connected",
        capabilities: [],
        installSources: [],
      },
    };
  },
  async execute(): Promise<HubOperationResult> {
    throw new HubDataError(
      "unavailable",
      "Browser preview uses sample data and does not perform HUB operations.",
      "DEMO_ONLY",
    );
  },
};

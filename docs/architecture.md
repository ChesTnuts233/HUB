# HUB 系统架构

## 1. 目标与范围

1. 工具 A 可以经由 HUB 调度工具 B。
2. 提供 AI Skill，让工具能快速实现"通过 HUB 被调度"和"通过 HUB 调度别人"的接口。
3. HUB 只负责中转通信，其余能力全部由插件提供；插件开发同样有 Skill 支持。
4. 可选的 Server 后台负责工具的发布和升级，统一存储安装包、源码和依赖。HUB 不强依赖 Server：没有 Server 时是个人独立使用，有 Server 时面向团队。
5. Server 有管理页面，带操作审计和权限管理，能控制工具在不同用户、不同工种的 HUB 中如何呈现。

约束：

- 目标可接入工具形态包括 Python 脚本、CLI、桌面 GUI 程序和可扩展的 attached 宿主插件；当前 Plan 04/06 不实现具体 DCC 宿主适配器。
- HUB 客户端运行在 Windows 和 macOS。
- 底层用 Rust，界面用 Web 前端。

## 2. 核心设计原则

- **微内核**：内核只做插件宿主、消息总线和生命周期管理。
- **一套协议**：工具和外部插件用同一套 JSON-RPC 协议接入，插件是"有特权的工具"。
- **数据来源可替换**：HUB 通过数据提供者接口取数据，独立模式用本地实现，团队模式用 Server 实现，工具无感知。
- **确定性的事交给命令行**：代码生成、校验、打包由 `hub` 命令完成，Skill 只引导 AI 填业务逻辑。

## 3. 总体结构

```mermaid
flowchart TB
  subgraph Client[用户机器]
    A[工具 A]
    B[工具 B]
    D[DCC 内插件]
    subgraph HUB[HUB 客户端]
      K[内核: 插件宿主 + 消息总线]
      P[插件: 传输 / 运行时 / 来源 / 数据 / 中间件 / 界面 / 网关]
      L[本地存储: SQLite + 内容寻址仓库]
    end
    A --> K
    B --> K
    D --> K
    K --> P
    P --> L
  end
  subgraph Server[Server 后台 可选]
    API[API 服务]
    ST[制品存储]
    DB[(PostgreSQL)]
    ADM[管理页面]
  end
  GH[GitHub]
  P -.团队模式.-> API
  API --> ST
  API --> DB
  ADM --> API
  API --> GH
  P -.独立模式.-> GH
```

## 4. 技术选型

| 模块 | 选型 | 理由 |
|---|---|---|
| HUB 客户端外壳 | Tauri 2 | Rust 内核加 WebView，双平台，体积小 |
| HUB 内核 | Rust，tokio | 独立 crate，可无界面运行 |
| 调度协议 | JSON-RPC 2.0，能力用 JSON Schema 描述 | 各语言易实现，与 MCP 同构 |
| 本地传输 | 回环 TCP 加会话令牌；HUB 拉起的子进程可用 stdio | Python 标准库即可接入 |
| Server | Rust，axum + SeaORM + PostgreSQL | 与内核共享协议和模型 |
| Server 接口 | REST + OpenAPI（utoipa），WebSocket 推送 | 前端客户端自动生成 |
| 前端 | React + TypeScript + Vite + shadcn/ui + TanStack Query | HUB 界面和管理页面共用组件 |
| 本地数据 | SQLite（sqlx） | 独立模式零部署 |
| 制品存储 | 内容寻址仓库，BLAKE3 哈希 | 去重、依赖共享、增量升级 |
| Python 依赖 | uv | 全局缓存加硬链接 |
| 认证 | 本地账号 + OIDC，JWT 加刷新令牌 | 便于对接企业账号 |
| 包签名 | ed25519 | Server 发布时签名，HUB 安装时校验 |
| 仓库组织 | Cargo workspace + pnpm workspace 单仓 | 协议、模型、组件只定义一次 |

## 5. 仓库结构

```
HUB/
├─ crates/
│  ├─ hub-protocol/     协议、清单、Schema、错误码
│  ├─ hub-core/         内核：插件宿主、总线、生命周期
│  ├─ hub-plugins/      内置插件，每个实现一个子 crate
│  ├─ hub-cas/          内容寻址仓库，客户端和 Server 共用
│  ├─ hub-cli/          hub 与 hubd 两个可执行文件
│  ├─ hub-app/          Tauri 外壳
│  ├─ hub-server/       Server
│  └─ hub-sdk-rust/
├─ sdks/python/
├─ sdks/typescript/
├─ web/
│  ├─ ui/               共享组件库
│  ├─ hub/              HUB 界面
│  └─ admin/            管理页面
├─ skills/              三个 Skill
├─ examples/            示例工具与插件
└─ docs/
```

## 6. 工具模型

### 6.1 清单 `hub.tool.toml`

每个工具根目录放一份清单。示例：

```toml
[tool]
id = "com.example.exporter"        # 反向域名，全局唯一
name = "Exporter"
version = "1.2.0"                  # 语义化版本
description = "导出资产"
platforms = ["windows", "macos"]

[runtime]
kind = "python"                    # python | exe | node | dcc
entry = "exporter/main.py"
mode = "oneshot"                   # oneshot | daemon | attached
transport = "tcp"                  # tcp（默认）| stdio（HUB 拉起的子进程）
python = ">=3.9"
# kind = "dcc" 时还需要：host = "maya"，host_versions = ">=2022"

[[provides]]
name = "export"                    # 完整能力名为 <tool.id>.export
description = "把场景导出为文件"
input = "schemas/export.input.json"
output = "schemas/export.output.json"
streaming = false
timeout_ms = 600000

[[requires]]
capability = "com.example.converter.convert"
version = "^2"
optional = false

[dependencies]
python = ["numpy>=1.26"]
tools = ["com.example.converter"]

[events]
publishes = ["com.example.exporter.finished"]
subscribes = []
```

### 6.2 启动模式

| 模式 | 含义 | 典型工具 |
|---|---|---|
| `oneshot` | 每次调用启动一个进程，调用结束即退出 | 脚本、CLI |
| `daemon` | 常驻进程，首次调用时拉起，空闲超时后可回收 | GUI 程序、服务 |
| `attached` | 由外部宿主启动后主动连接 HUB；HUB 保留通用握手与会话支持 | 嵌入式/宿主插件（具体宿主适配器另行规划） |

`attached` 工具未连接时，HUB 按运行时插件的策略处理：可以拉起宿主程序，也可以直接返回 `TOOL_UNAVAILABLE`。

## 7. 调度协议

### 7.1 连接与握手

- 帧格式：每条消息是一行 UTF-8 JSON，以 `\n` 结尾。
- 大数据不走消息体：传文件路径或内容寻址仓库里的 blob 引用。
- HUB 拉起的工具通过环境变量拿到连接信息：`HUB_ENDPOINT`、`HUB_TOKEN`、`HUB_TOOL_ID`、`HUB_INVOCATION_ID`。
- `HUB_TOKEN` 是运行时为当前工具进程签发的独立令牌，绑定工具 ID；连接关闭、进程结束或 runtime 回收时撤销。`endpoint.json` 中的是引导令牌，只用于 HUB CLI 和显式允许的通用 `attached` 工具。
- 宿主内启动的工具（`attached`）读取 `<HUB_HOME>/run/endpoint.json`，该文件只对当前用户可读，内含端口和引导令牌。
- 连接后第一条消息必须是 `hub.hello`，带令牌、工具 id、协议版本；HUB 返回协商后的版本和会话 id。

### 7.2 方法

| 方向 | 方法 | 作用 |
|---|---|---|
| 工具 → HUB | `hub.hello` | 握手与鉴权 |
| 工具 → HUB | `hub.register` | 声明当前连接可提供的能力 |
| 工具 → HUB | `hub.invoke` | 调用另一个工具的能力 |
| 工具 → HUB | `hub.cancel` | 取消自己发起的调用 |
| 工具 → HUB | `hub.event.publish` / `hub.event.subscribe` | 事件发布与订阅 |
| 工具 → HUB | `hub.data.get` / `hub.data.set` / `hub.data.query` | 经 HUB 访问数据提供者 |
| 工具 → HUB | `hub.catalog.list` / `hub.catalog.describe` | 查询可用工具与能力 |
| HUB → 工具 | `tool.invoke` | 执行某个能力 |
| HUB → 工具 | `tool.cancel` | 请求取消 |
| HUB → 工具 | `tool.shutdown` | 请求退出 |
| 双向通知 | `$/progress`、`$/log`、`$/event` | 进度、日志、事件 |
| 插件进程 → HUB | `plugin.hello` | 插件令牌、插件 ID、插件版本及协议版本握手 |
| 插件进程 → HUB | `plugin.describe` | 提交清单声明的扩展实现列表 |
| HUB → 插件进程 | `plugin.lifecycle` | 请求启动或停止已握手的插件 |
| HUB ↔ 插件进程 | `plugin.extension.invoke` | 将扩展点操作和 JSON 输入转发给插件并返回 JSON 结果 |

### 7.3 一次调用的流程

1. A 调用 `hub.invoke`，参数为能力名、输入、可选超时。
2. HUB 校验会话，并检查 A 的清单 `requires` 是否声明了该能力。
3. 调用依次经过中间件链（权限、审计、限流）。
4. HUB 定位 B；未安装则按策略安装，未运行则由运行时插件拉起。
5. HUB 按输入 Schema 校验参数，向 B 发 `tool.invoke`。
6. B 的进度、日志经 HUB 回传给 A；结果按输出 Schema 校验后返回。
7. 调用记录写入本地日志；团队模式下按策略上报 Server。

### 7.4 错误码

沿用 JSON-RPC 标准错误码，业务错误使用 -32000 起的区间：

| 代码 | 名称 |
|---|---|
| -32001 | `TOOL_NOT_FOUND` |
| -32002 | `CAPABILITY_NOT_FOUND` |
| -32003 | `PERMISSION_DENIED` |
| -32004 | `TIMEOUT` |
| -32005 | `CANCELLED` |
| -32006 | `TOOL_START_FAILED` |
| -32007 | `TOOL_CRASHED` |
| -32008 | `TOOL_UNAVAILABLE` |
| -32009 | `PROTOCOL_VERSION_MISMATCH` |
| -32010 | `OFFLINE_UNAVAILABLE` |
| -32011 | `SCHEMA_VALIDATION_FAILED` |

### 7.5 SDK 与命令行

- Python SDK：只依赖标准库，最低支持 Python 3.7，提供可替换的通用主线程调度器；不绑定 DCC SDK 或宿主。
- Rust SDK、TypeScript SDK。
- `hub call <能力名> --input <json>`：任何语言都可通过它调用。
- `hub codegen`：从清单生成带类型的调用桩和能力提供方骨架。

## 8. 插件体系

### 8.1 形态

- **内置插件**：Rust crate，静态编译进 HUB，实现 `Plugin` trait。
- **外部插件**：独立进程，使用第 7 节的协议接入，另带插件清单 `hub.plugin.toml` 声明自己实现的扩展点。
- **界面贡献**：插件在清单里声明面板、菜单、工具卡片动作，前端以隔离的 iframe 加载，通过 postMessage 与 HUB 通信。

插件清单用 runtime = "python"、"node"、"exe" 或兼容模式 "auto" 选择启动器，并以包内相对 entry 指定入口；省略 runtime 时按入口兼容推断。`plugin.dependencies` 声明插件启动依赖。hubd 自动发现已启用插件，依赖优先启动、逆序停止，为每个插件进程生成独立 token，并经 stdio 执行 plugin.hello、plugin.describe 和 plugin.lifecycle 握手；握手后声明的扩展只能通过 plugin.extension.invoke 使用。Transport 扩展通过 connection_id 转发活动连接的 receive/send/close。运行时的工具子进程在 Windows 绑定 KILL_ON_JOB_CLOSE Job Object；Unix 使用独立进程组并启动独立监护进程，在 hubd 异常退出或工具根进程提前退出时回收整个进程组。

第一版不做 WASM 沙箱；外部插件拥有用户级权限。

### 8.2 扩展点

| 扩展点 | 作用 | 首批内置实现 |
|---|---|---|
| `transport` | 工具如何连接 HUB | 回环 TCP、stdio |
| `runtime` | 如何启动和管理工具 | python（uv）、exe；通用 attached 会话协议 |
| `source` | 从哪里获取工具 | 本地目录、GitHub、Server |
| `data_provider` | 目录、配置、用户数据从哪来 | 本地 SQLite、Server |
| `middleware` | 调用链上的拦截 | 权限检查、审计、限流 |
| `ui` | 面板、菜单、工具卡片 | 工具库、运行监控、设置 |
| `gateway` | 对外暴露 HUB 能力 | MCP 网关 |

### 8.3 本地目录布局

`HUB_HOME` 默认是用户主目录下的 `.hub`，可用环境变量覆盖。

```
<HUB_HOME>/
├─ store/        内容寻址仓库
├─ tools/        <tool id>/<version>/，由仓库硬链接物化
├─ envs/         Python 虚拟环境等运行环境
├─ plugins/      外部插件
├─ db/hub.sqlite
├─ run/          endpoint.json、锁文件
└─ logs/
```

## 9. Server 后台

### 9.1 职责

- **工具登记与发布**：上传安装包，或登记 GitHub 仓库，由 Server 拉取指定 tag 或 release 并构建成制品。
- **版本与升级**：通道（稳定、测试）、按用户组灰度、回滚、强制升级标记。
- **统一存储**：管理员指定存储根路径，安装包、源码、依赖都进内容寻址仓库；Server 同时充当 Python 包的缓存代理。
- **数据中转**：工具不直接访问 Server，一律调用 `hub.data.*`，由 HUB 带用户身份转发。
- **实时推送**：新版本、权限变更通过 WebSocket 通知 HUB。

### 9.2 两种运行模式

| | 独立模式 | 团队模式 |
|---|---|---|
| 工具来源 | 本地目录、GitHub | Server 为主，可按策略允许其他来源 |
| 数据 | 本地 SQLite | Server，本地缓存，断线降级 |
| 权限 | 单用户，全部可见 | Server 下发 |
| 审计 | 本地日志 | 上报 Server |

在 HUB 设置里填 Server 地址并登录即切换到团队模式，`data_provider` 和 `source` 插件随之切换。

### 9.3 数据模型（主要表）

| 表 | 内容 |
|---|---|
| `users`、`groups`、`professions`、`memberships` | 用户、用户组、工种及其归属 |
| `roles`、`role_bindings` | 管理权限 |
| `tools`、`tool_versions`、`channels`、`releases` | 工具、版本、通道、发布与灰度 |
| `artifacts`、`blobs` | 制品及其在仓库中的文件 |
| `sources` | GitHub 仓库登记与同步状态 |
| `presentation_policies` | 呈现策略 |
| `tool_data` | 工具经 `hub.data.*` 读写的数据 |
| `devices`、`tokens` | 已登录的 HUB 设备与令牌 |
| `audit_logs` | 审计记录，只追加 |

## 10. 权限、呈现与审计

### 10.1 主体

用户、用户组、工种。一个用户可属于多个组和多个工种。

### 10.2 管理权限

基于角色。内置角色：系统管理员、发布者、审计员、普通成员。权限点覆盖工具管理、发布、存储、用户管理、策略管理、审计查看。

### 10.3 呈现策略

每条策略绑定一个主体和一个工具（或工具分类），可设置：

- 是否可见、是否可安装、是否可被调用。
- 默认通道、是否预装、是否置顶。
- 分类、排序权重、默认配置预设。

合并规则：

1. 具体程度从高到低为用户、用户组、工种、全局默认，高者覆盖低者。
2. 同一层级内有多条时，按策略的优先级数值决定；可见、可安装、可调用三项在同级冲突时取"拒绝"。
3. Server 合并后下发"该用户的目录视图"，HUB 直接渲染，不在客户端计算权限。
4. 调用权限在 Server 签发的目录视图里带签名，HUB 的权限中间件据此放行或拒绝。

### 10.4 审计

- 管理端所有写操作经统一中间件记录：操作人、时间、对象、改前改后、来源 IP、请求 id。
- `audit_logs` 只追加，不提供修改和删除接口。
- 客户端的安装、升级、跨工具调用按策略上报，默认全部上报。
- 管理页面支持按人、对象、时间筛选和导出。

## 11. AI Skill

| Skill | 用途 | 校验命令 |
|---|---|---|
| `hub-tool-integration` | 为已有工具生成清单、能力提供方代码、调用方代码 | `hub dev validate`、`hub dev call` |
| `hub-plugin-creator` | 按扩展点脚手架生成插件 | `hub dev plugin-test` |
| `hub-tool-publish` | 打包并发布到 Server 或 GitHub | `hub publish --dry-run` |

每个 Skill 由说明文档、模板、参考示例组成，流程固定为：读清单规范、运行脚手架、填业务逻辑、运行校验命令直到通过。

## 12. 已确认的决定与待定事项

已确认：

- Server 数据库用 PostgreSQL。
- 本地传输默认用回环 TCP 加令牌，不用命名管道。
- 第一版不做 WASM 沙箱，外部插件以独立进程运行。
- 团队模式下跨工具调用默认上报 Server 审计。

待定：

- DCC 专用适配器不属于当前 Plan 02–08 验收范围；当前保留通用 attached 协议、清单 host metadata 和 SDK 主线程队列抽象，不声明支持 Maya、Blender 或其他具体宿主。
- HUB 根项目许可证为需求方确认的 MIT；skills/refactoring-ui 保持其独立上游 MIT 许可证和 attribution 文件。

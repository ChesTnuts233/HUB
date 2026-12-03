# HUB 程序架构图与流程图

依据：`docs/architecture.md`、`docs/plans/README.md`、`docs/plans/progress.md`（快照 2026-11-13）、`docs/plans/03-07-closeout.md` 以及当前工作区代码。

图例（三张架构类图通用）：

- 实线框：已有实现（多数仅有 Windows 证据，macOS/远端 CI 未实跑）。
- 粗边框：部分实现或验收未关闭。
- 虚线框：计划中，尚未实现。

## 1. 程序架构图（当前实现 + 计划）

```mermaid
flowchart TB
  classDef partial stroke-width:3px
  classDef planned stroke-dasharray:6 4

  subgraph Tools["接入方：工具与 SDK"]
    direction LR
    PY["Python 工具<br/>sdks/python（仅标准库，3.7+）"]
    TS["Node 工具<br/>sdks/typescript"]
    RS["Rust 工具<br/>hub-sdk-rust"]
    ATT["attached 宿主内工具<br/>读 run/endpoint.json 主动连接"]
  end

  subgraph Entry["入口"]
    direction LR
    CLI["hub 命令行<br/>init / codegen / dev / install / call / plugin / store"]
    subgraph APP["桌面端 hub-app（Tauri 2）"]
      WEB["web/hub 界面（React）<br/>复用 web/ui 组件"]
      BR["DesktopBridge<br/>固定操作白名单，令牌只留在原生进程"]
      WEB -->|"typed IPC"| BR
    end
  end

  subgraph HUBD["hubd 守护进程"]
    subgraph CORE["hub-core 内核"]
      RPC["RPC 会话<br/>hub.hello / register / invoke / cancel / event / data / catalog"]
      BUS["调用路由 + 事件总线<br/>requires 校验、Schema 校验、并发排队、超时取消"]
      PH["PluginHost<br/>七类扩展注册表、依赖顺序启停、崩溃退避重启"]
      RPC --> BUS
      BUS --> PH
    end
    subgraph PLG["hub-plugins 内置扩展"]
      TR["transport<br/>回环 TCP + 令牌 / stdio"]
      RT["runtime<br/>ProcessRuntime：python(uv) / exe / attached<br/>进程树回收、空闲回收、每工具令牌"]
      SRC["source<br/>本地目录与归档 / GitHub + Ed25519 验签"]
      DP["data_provider<br/>本地 SQLite：目录、配置、工具数据、调用记录"]
      DEP["依赖解析与安装事务<br/>install.lock + journal"]
    end
    EXT["外部插件进程（stdio）<br/>plugin.hello / describe / lifecycle / extension.invoke"]
    MW["middleware 链<br/>扩展点已有；权限、限流内置实现待做"]
    GW["gateway：MCP 网关（Plan 13）"]
    PH --> TR
    PH --> RT
    PH --> SRC
    PH --> DP
    PH --> MW
    PH --> EXT
    PH -.-> GW
    SRC --> DEP
  end

  subgraph HOME["HUB_HOME 本地数据"]
    direction LR
    CAS["store/<br/>hub-cas 内容寻址仓库（BLAKE3）"]
    TD["tools/ envs/ plugins/"]
    DB[("db/hub.sqlite")]
    RUN["run/endpoint.json<br/>logs/"]
  end

  subgraph SRV["团队模式（可选，Plan 09–12）"]
    direction LR
    API["hub-server<br/>axum + PostgreSQL（目前仅占位 crate）"]
    ADM["web/admin 管理页面（目前仅包壳）"]
    ADM -.-> API
  end

  GH["GitHub"]
  PROTO["hub-protocol<br/>消息、清单、错误码、42 份 JSON Schema 的唯一定义<br/>Python / TypeScript 类型由它生成"]

  PY --> TR
  TS --> TR
  RS --> TR
  ATT --> TR
  TR --> RPC
  CLI -->|"在线：引导令牌走 TCP"| TR
  CLI -->|"离线：安装 / 存储事务"| DEP
  BR -->|"hub-sdk-rust 连接回环端口"| TR
  BR -->|"拉起相邻 hub 可执行文件"| CLI
  RT -->|"拉起子进程并注入 HUB_ENDPOINT / HUB_TOKEN"| Tools
  DEP --> CAS
  DEP --> TD
  DP --> DB
  TR --> RUN
  SRC -->|"独立模式"| GH
  SRC -.->|"团队来源（Plan 11）"| API
  DP -.->|"团队数据（Plan 11）"| API
  API -.-> GH
  PROTO -.- CORE

  class APP,WEB,BR,MW,RT partial
  class GW,API,ADM,SRV planned
```

说明：

- `hub` 与 `hubd` 同属 `hub-cli` crate；桌面端不直接持有业务逻辑，只通过白名单操作转给 hubd 或 `hub --json`。
- `runtime` 标为“部分”是因为 Unix 进程组回收已写但 macOS 未实测；桌面端标为“部分”是因为真实窗口、IPC 与 hubd 的功能闭环尚未验收。
- 调用审计目前由 hubd 订阅内核的调用记录并写入本地 SQLite，不经过 middleware 链。

## 2. crate / 包依赖图

```mermaid
flowchart BT
  classDef planned stroke-dasharray:6 4

  PROTO["hub-protocol"]
  CORE["hub-core"]
  CAS["hub-cas"]
  PLG["hub-plugins"]
  SDKR["hub-sdk-rust"]
  CLI["hub-cli<br/>bin: hub、hubd"]
  APP["hub-app<br/>Tauri 外壳"]
  SERVER["hub-server<br/>占位"]
  SDKP["sdks/python"]
  SDKT["sdks/typescript"]
  UI["web/ui"]
  WHUB["web/hub"]
  WADM["web/admin<br/>包壳"]

  CORE --> PROTO
  CAS --> PROTO
  SDKR --> PROTO
  PLG --> CORE
  PLG --> CAS
  PLG --> PROTO
  CLI --> CORE
  CLI --> PLG
  CLI --> CAS
  CLI --> PROTO
  APP --> CLI
  APP --> SDKR
  APP --> CORE
  APP --> PLG
  APP --> PROTO
  SDKP -.->|"Schema 生成类型"| PROTO
  SDKT -.->|"Schema 生成类型"| PROTO
  WHUB --> UI
  WADM -.-> UI
  APP -.->|"内嵌前端"| WHUB
  SERVER -.->|"计划复用"| PROTO
  SERVER -.->|"计划复用"| CAS

  class SERVER,WADM planned
```

## 3. 流程图：一次跨工具调用（工具 A 经 HUB 调用工具 B）

顺序与 `hub-core` 中 `invoke_inner` 的实际实现一致。

```mermaid
flowchart TD
  S(["工具 A 发出 hub.invoke<br/>能力名、输入、可选超时"]) --> C1{"A 的会话有效？"}
  C1 -- 否 --> E1["PERMISSION_DENIED"]
  C1 -- 是 --> C2{"能力在 A 的清单 requires 中？"}
  C2 -- 否 --> E1
  C2 -- 是 --> MW["依次执行 middleware.before_invoke"]
  MW -- 被拒绝 --> E2["返回中间件给出的错误"]
  MW -- 放行 --> C3{"B 已连接并注册了该能力？"}
  C3 -- 是 --> V1
  C3 -- 否 --> RT["runtime.ensure_running(B)"]
  RT -- 未安装 --> E3["TOOL_NOT_FOUND"]
  RT -- attached 未连接 --> E4["TOOL_UNAVAILABLE"]
  RT -- 拉起子进程 --> W["B 启动：hub.hello + hub.register<br/>使用 HUB 注入的每工具令牌"]
  W -- 超时未注册 --> E5["TOOL_START_FAILED"]
  W -- 注册完成 --> V1{"输入符合能力的输入 Schema？"}
  V1 -- 否 --> E6["SCHEMA_VALIDATION_FAILED"]
  V1 -- 是 --> Q["获取 B 的并发许可<br/>达到上限则排队"]
  Q -- 排队超时 --> E7["TIMEOUT"]
  Q -- 排队中被取消 --> E8["CANCELLED"]
  Q -- 获得许可 --> INV["HUB 向 B 发 tool.invoke"]
  INV --> RUN["B 执行<br/>$/progress、$/log 经 HUB 转回 A"]
  RUN --> R{"结束方式"}
  R -- 到达超时 --> T1["向 B 发 tool.cancel → TIMEOUT"]
  R -- A 调用 hub.cancel --> T2["向 B 发 tool.cancel → CANCELLED"]
  R -- B 断开连接 --> T3["TOOL_CRASHED"]
  R -- 进度或日志超出限额 --> T4["取消调用并返回限额错误"]
  R -- B 返回结果 --> V2{"输出符合输出 Schema？"}
  V2 -- 否 --> E6
  V2 -- 是 --> OK["得到结果"]

  E1 --> REC
  E2 --> REC
  E3 --> REC
  E4 --> REC
  E5 --> REC
  E6 --> REC
  E7 --> REC
  E8 --> REC
  T1 --> REC
  T2 --> REC
  T3 --> REC
  T4 --> REC
  OK --> REC["发出 CallCompleted 事件<br/>调用记录写入本地 SQLite 并等待确认"]
  REC --> END(["向 A 返回结果或错误"])
```

## 4. 流程图：工具安装 / 升级（Plan 07，独立模式）

依据收尾清单 C04–C08 与 `docs/storage.md` 描述的事务顺序整理，属于概括性流程。

```mermaid
flowchart TD
  S(["hub install / upgrade<br/>或桌面端 tool.install"]) --> L["获取 install.lock<br/>先恢复上次中断留下的 journal"]
  L --> SRC{"来源"}
  SRC -- 本地目录或归档 --> P1["读取清单<br/>归档做路径、链接、限额检查"]
  SRC -- GitHub --> P2["按 tag / branch / 默认分支取 release 或源码<br/>流式落临时文件并累计限额"]
  P1 --> SIG
  P2 --> SIG{"签名策略通过？<br/>Ed25519 sidecar 或内嵌签名"}
  SIG -- 否 --> X1["拒绝，原安装保持不变"]
  SIG -- 是 --> DEPS["解析完整依赖图"]
  DEPS -- 循环或版本冲突 --> X1
  DEPS -- 通过 --> ST["写 journal，进入独占暂存目录"]
  ST --> CAS["文件写入 CAS<br/>只取缺失或损坏对象，相同文件共用 blob"]
  CAS --> MAT["由 CAS 硬链接物化到 tools/id/version<br/>跨卷时退回复制"]
  MAT --> ENV["准备运行环境<br/>Python 依赖由 uv 安装到 envs/"]
  ENV --> CM{"根工具、依赖、current、SQLite<br/>同一事务提交成功？"}
  CM -- 失败或进程中断 --> RB["回滚：下次运行按 journal 恢复<br/>结果只会是原有效版本或完整新版本"]
  CM -- 成功 --> NT["更新目录并发出通知<br/>运行中的 daemon 下次启动用新版本"]
  NT --> E(["释放锁，完成"])
  RB --> E
  X1 --> E
```

## 5. 实施计划路线与当前状态

```mermaid
flowchart LR
  classDef partial stroke-width:3px
  classDef planned stroke-dasharray:6 4

  subgraph M1["M1 独立版内核"]
    P01["01 仓库与规范"] --> P02["02 协议与清单"]
    P02 --> P03["03 内核与插件宿主"]
    P03 --> P04["04 传输与运行时"]
    P04 --> P05["05 CLI 与开发工具"]
    P02 --> P06["06 SDK"]
    P03 --> P07["07 存储与来源"]
  end
  subgraph M2["M2 个人版"]
    P08["08 桌面界面"]
  end
  subgraph M3["M3 团队版"]
    P09["09 Server 核心"] --> P10["10 权限 / 呈现 / 审计"]
    P10 --> P11["11 HUB 对接 Server"]
    P10 --> P12["12 管理页面"]
  end
  subgraph M4["M4 增强与交付"]
    P13["13 MCP 网关"]
    P14["14 三个 Skill"]
    P15["15 打包与部署"]
  end

  P05 --> P08
  P07 --> P08
  P02 --> P09
  P07 --> P09
  P08 --> P11
  P04 --> P13
  P05 --> P14
  P06 --> P14
  P11 --> P15
  P12 --> P15

  class P04,P05,P06,P07,P08 partial
  class P09,P10,P11,P12,P13,P14,P15 planned
```

状态口径（来自 `progress.md`）：

| 状态 | Plan | 含义 |
|---|---|---|
| 实线 | 01–03 | 已实现，Windows 已交付路径通过；macOS / 远端 CI 未实跑 |
| 粗边框 | 04–08 | 主体已实现，仍有未关闭项：macOS 进程树（C03）、R1 独立复核（C06）、三语言集成 R4 重跑（C12）、桌面真实窗口与 IPC 闭环（08） |
| 虚线 | 09–15 | 未实现；`hub-server`、`web/admin` 仅占位 |

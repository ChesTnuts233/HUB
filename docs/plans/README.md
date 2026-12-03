# 实施计划总览

每份 plan 可单独交给一个 agent。开工前先读 [../architecture.md](../architecture.md)。

## 列表与依赖

| 编号 | Plan | 前置 |
|---|---|---|
| 01 | [仓库与规范](01-repo-foundation.md) | 无 |
| 02 | [协议与清单](02-protocol-manifest.md) | 01 |
| 03 | [内核与插件宿主](03-core-plugin-host.md) | 02 |
| 04 | [传输与运行时插件](04-transport-runtime.md) | 03 |
| 05 | [命令行与开发工具](05-cli-devtools.md) | 04 |
| 06 | [SDK](06-sdks.md) | 02；联调需要 04 |
| 07 | [本地存储与来源插件](07-storage-sources.md) | 03 |
| 08 | [HUB 桌面界面](08-desktop-ui.md) | 05、07 |
| 09 | [Server 核心](09-server-core.md) | 02、07 中的 `hub-cas` |
| 10 | [权限、呈现策略与审计](10-rbac-presentation-audit.md) | 09 |
| 11 | [HUB 对接 Server](11-hub-server-integration.md) | 08、10 |
| 12 | [管理页面](12-admin-web.md) | 10 |
| 13 | [MCP 网关插件](13-mcp-gateway.md) | 04 |
| 14 | [三个 Skill](14-skills.md) | 05、06；发布类 Skill 需要 09 |
| 15 | [打包与部署](15-packaging-deploy.md) | 11、12 |

```mermaid
flowchart LR
  P01[01] --> P02[02]
  P02 --> P03[03]
  P02 --> P06[06]
  P03 --> P04[04]
  P03 --> P07[07]
  P04 --> P05[05]
  P04 --> P13[13]
  P05 --> P08[08]
  P07 --> P08
  P02 --> P09[09]
  P07 --> P09
  P09 --> P10[10]
  P08 --> P11[11]
  P10 --> P11
  P10 --> P12[12]
  P05 --> P14[14]
  P06 --> P14
  P11 --> P15[15]
  P12 --> P15
```

可并行的组合：06 与 03–05；07 与 04–05；09–10 与 08；12 与 11；13 与 05 之后的任何工作。

## 里程碑

当前优先执行 [Plan 03–07 收尾清单](03-07-closeout.md)，其中列出具体待办、优先级和逐项完成条件。

| 里程碑 | 包含 | 结果 |
|---|---|---|
| M1 独立版内核 | 01–07 | 命令行下可安装工具并完成跨工具调用 |
| M2 个人版 | 08 | 有图形界面的独立版 HUB |
| M3 团队版 | 09–12 | Server、管理页面、权限与审计可用 |
| M4 增强与交付 | 13–15 | MCP 网关、Skill、安装包与部署 |

## 共同约定

所有 plan 都要遵守：

- **平台**：代码必须在 Windows 和 macOS 上构建并通过测试。路径一律用 `std::path` 处理，不写死分隔符。
- **协议只定义一次**：消息、清单、错误码的类型只在 `hub-protocol` 里定义，其他 crate 和 SDK 不得另写一份。TypeScript 类型从 Rust 类型导出的 JSON Schema 生成。
- **Rust**：稳定版工具链；`cargo fmt` 和 `cargo clippy -- -D warnings` 必须通过；库 crate 用 `thiserror` 定义错误，可执行文件用 `anyhow`；日志用 `tracing`。
- **前端**：TypeScript 严格模式；ESLint 和 Prettier 必须通过；组件放 `web/ui`，页面不重复造组件。
- **测试**：每份 plan 的验收标准都要有对应的自动化测试；跨进程场景放在各 crate 的 `tests/` 下做集成测试。
- **文档**：对外行为有变化时同步更新 `docs/`；与 `architecture.md` 有出入时先改文档并说明原因，不要悄悄偏离。
- **不越界**：只做本 plan 范围内的事。发现前置 plan 的缺陷，在自己的交付说明里单列出来，除非它阻塞当前工作才去修。
- **交付说明**：完成后在 `docs/plans/reports/<编号>.md` 写明做了什么、怎么验证的、哪些没做、留给后续的问题。

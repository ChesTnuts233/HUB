# 项目进度快照

快照：**2026-11-13，Asia/Shanghai**（具体读取时间见本次盘点日志）。按当前工作区、各报告最新段落和独立验收报告整理；本次没有构建、测试、下载或修改计划勾选。下表的“开发验证”与“独立验收”分别记录，不能合并成 Plan01–08 全部完成，也不计算完成百分比。

## 空间治理与清理状态

- 用户已手动清理此前增量缓存；构建优化已落地：dev debug=1、test debug=0、均关闭incremental；默认输出收敛到 `target/c04-target`，独立验收使用 `target/reviewer-target`；低于4GiB的空间预检会阻止包装器启动Cargo。详见[构建说明](../building.md)和[优化交付](reports/build-space.md)。
- 本次只读盘点时 D 盘可用 **32,828,522,496 bytes，约30.57GiB**；`target` 全树逻辑Length **35,705,778,054 bytes，约33.25GiB**。逻辑长度可能重复计入硬链接，不保证物理释放量；总量与子目录/PDB不能重复相加。
- 其它旧产物**尚未删除**。优先待用户明确确认的独立目录：`D:/HUB/target/debug`（9,003,951,695 bytes）、`D:/HUB/target/alt-target`（4,353,712,463 bytes）、`D:/HUB/target/sdk-target`（1,116,809,605 bytes），非重叠合计 **14,474,473,763 bytes，约13.48GiB**。现行入口已改用两长期根；未观察到这些旧目录的项目进程映像或路径提及，但没有做穷尽打开文件句柄检查。
- `D:/HUB/target/c12-target` 另有 **3,680,597,713 bytes，约3.43GiB**，是旧C12/R1/Tauri构建输出；可作为额外候选，但保留它有利于留住唯一旧快照桌面二进制，重建Tauri成本较高。若也确认清理，四处非重叠合计约 **16.91GiB**。
- 两长期根不建议整目录删除；依赖缓存/Node与Python运行时、fixture/home/SQLite/CAS、SDK分发与安装验证、浏览器profile及日志默认保留。另有 `target/review-target` 约0.26GiB旧验收构建，因保留意图尚需Lead确认，不并入首组。
- 本轮没有删除、移动、停旧进程或修改配置。OS查询未发现4173监听，历史PID52632也不存在；这只是当前观察，不代表本轮停止了预览。完整元数据、时间、引用与进程核对见[只读盘点日志](reports/logs/build-space-old-artifacts.log)。

## Plan01–15 状态

| Plan | 已实现 | 开发已验证 | 独立验收 | 关键剩余 | 责任人 |
|---|---|---|---|---|---|
| [01 仓库与规范](reports/01.md) | workspace、工具链、CI、MIT与构建入口；本批空间治理已落地 | 旧Windows基础gate；新配置/入口、protocol17项和零依赖dev探针通过 | Windows基础骨架可接收；当前完整workspace未复验 | 新profile/桌面依赖的完整阶段gate、远端CI/macOS；本机just未安装，recipe只静态核对 | 后端负责Rust/CI，前端负责前端配置，Lead协调 |
| [02 协议与清单](reports/02.md) | 唯一typed合同、分帧、清单校验、42份Schema及SDK生成链路 | Windows协议17项及生成一致性；新profile协议17项通过 | 已交付Windows路径通过 | macOS/远端CI；后续改合同仍需生成一致性检查 | 后端；reviewer复验 |
| [03 内核与插件宿主](reports/03.md) | C00–C02：隔离、外部宿主、七类扩展适配、依赖与生命周期、RPC/事件/取消 | Windows宿主与生命周期/core27等通过 | Windows已交付路径接收；core挂起修复已按新快照复验 | 七模板基本操作不等于所有插件业务逐类端到端；跨平台证据待补 | 后端；reviewer复验 |
| [04 传输与运行时](reports/04.md) | TCP/stdio、令牌、Python/exe/attached、Windows进程树；Unix治理已写 | C03 Windows真实双向调用、正常/强制退出通过 | Windows C03通过 | macOS进程树和运行时实测；C03整体未关闭 | 后端 |
| [05 CLI与开发工具](reports/05.md) | C09配置装配、在线插件管理/权限、JSON退出码、init/codegen/plugin-test | Windows真实CLI及三语言生成/合同回归通过 | Windows已交付C09通过 | macOS/CI；plugin-test只覆盖扩展基本一致性，不代表完整业务 | 后端 |
| [06 SDK](reports/06.md) | C10/C11三SDK、生成合同、Python单文件与分发；C12运行器已写 | SDK Rust9/TS15、Node22.14与Python3.7.9/3.12.13/3.14.4分发证据；C12旧版Windows两代24路径通过 | SDK已交付Windows路径通过；C12未独立接收 | R4准确进度/日志次数与旧token向新endpoint真实拒绝新断言仅静态保存，须重跑；macOS/CI；C12未关闭 | 后端；reviewer复验 |
| [07 存储与来源](reports/07.md) | C04–C08：事务/依赖/SQLite、GitHub/签名/凭据适配、CAS归档/缺失传输/GC协调 | Windows真实CLI崩溃/并发/持久化及来源/CAS通过；R1流式限额修复开发CLI七组通过 | C04/C05/C07/C08 Windows已交付路径接收；C06有条件接收；R1独立静态/单测通过 | R1独立同快照CLI七组/构建Clippy曾因磁盘满阻塞，仍开放；macOS、真实第二卷、隔离账号系统凭据 | 后端；reviewer复验 |
| [08 桌面界面](reports/08.md) | 浏览器六视图/组件/主题/双语/SchemaForm与adapter；Tauri壳及受控typed桥部分保存 | 浏览器旧快照交互及1280/375/320截图有证据；R2/R3修复前一快照gate通过，最后CSS未gate；Tauri旧快照build通过 | 浏览器基础分项接收；R2/R3未独立关闭；真实桌面未验收 | 最后CSS质量门/浏览器复验；native两失败修复未重跑；真实窗口/IPC/hubd功能闭环、剩余管理/设置/托盘/自启/隔离UI等 | 前端负责web，后端负责hub-app/桥；reviewer复验 |
| [09 Server核心](reports/09.md) | 仅hub-server占位，无Server API | 无功能验证；本批占位crate构建仅探测profile | 未验收 | PostgreSQL迁移、认证/账号/设备、发布/通道/签名目录、推送、包代理、OpenAPI与真实E2E；Plan07已有Windows CAS基础可复用 | 后端，待Lead排期 |
| [10 权限/呈现/审计](reports/10.md) | 未实现Server侧功能 | 无 | 未验收 | RBAC/作用域/最后管理员、策略合并/预览/签名视图、Server追加审计/脱敏/导出；依赖09 | 后端，待排期 |
| [11 HUB对接Server](reports/11.md) | 未实现团队集成 | 无 | 未验收 | 设备登录、团队来源/数据插件、离线队列/缓存/同步、模式切换；依赖08/10 | 后端与前端分工，待排期 |
| [12 管理页面](reports/12.md) | web/admin包壳，无功能页面 | 无页面功能验证 | 未验收 | 管理API客户端、登录/权限菜单、发布/灰度/用户/策略/审计/设置及真实ServerE2E；依赖10 | 前端负责页面，后端提供API，待排期 |
| [13 MCP网关](reports/13.md) | 无gateway-mcp交付 | 无MCP客户端验证 | 未验收 | MCP stdio/HTTP、工具映射/列表变化、权限暴露/审计和真实客户端；复用已有04而非重做其基础 | 后端，必要UI由前端承担，待排期 |
| [14 三个Skill](reports/14.md) | 计划中的三个Skill未交付；现有Refactoring UI设计Skill不等于本计划 | 无新代理场景验收 | 未验收 | Skill正文/参考/模板、命令一致性与陌生场景实测；发布Skill还依赖09 | 后端，待排期 |
| [15 打包与部署](reports/15.md) | 未实现安装包/可部署产品；MIT已确认 | 无安装/升级/备份恢复验收 | 未验收 | 双平台unsigned安装包与提示、自更新/回滚、Server容器/部署/备份及完整E2E；依赖11/12；平台签名证书仍无，不能豁免制品Ed25519 | 后端负责打包/部署，前端负责相关UI，待排期 |

## 下一步顺序（供Lead安排，未自动启动）

1. **P0：最小恢复验证。** 核对现有空间预检及源码/lock/features/profile/二进制快照；同根串行、只重建受影响目标。先做R1所需hooks构建和独立C06七组，再切默认构建准备C12；不重复全量无关旧gate。额外旧目录清理仍单独等用户精确确认，不妨碍只读进度整理。
2. **P1：修复验收闭环。** reviewer关闭R1前补完整CLI/事务/签名回归；R4运行新版真实hubd两代24路径，确认准确日志/进度及旧token负例；前端对最后CSS重新质量门/构建/固定视口交互，reviewer复核R2/R3。随后重跑native两项修复与最新desktop定向gate，实际打开WebView验收typed IPC、查询/插件管理/工具调用事件及关窗daemon行为。只构建通过不能替代功能闭环。
3. **P2：补平台和剩余产品功能。** macOS/远端CI、真实第二卷（若可安全提供）、隔离账号系统凭据roundtrip；完成Plan08余下真实功能和安全/生命周期验收。C13逐条整理证据，不因本快照勾选关闭。随后才按依赖分批推进09 Server→10权限/策略/审计→11团队与12后台；13 MCP、14 Skill按前置安排，15安装/部署最后验收。

## 证据口径

- 原始依赖见[计划总览](README.md)，C00–C13细项见[收尾清单](03-07-closeout.md)，独立结论以[Windows独立报告](reports/review-completed-windows.md)最新增量节为准；前端与原生桥分别见[report08](reports/08.md)、[后端桥快照](reports/08-backend-integration.md)，职责见[交接表](handoffs/ownership.md)。
- report03/05/07、ownership及旧handoff中的“C12/Plan08尚未展开”“未启动reviewer”等是历史批次语境；现已推进C12/08并进行过独立审查。report09/13/14旧前置缺失描述也不能覆盖当前Windows基础能力已实现的事实。报告文件存在、workspace占位构建或CI已接线都不代表对应功能交付。
- 本快照只整理已有证据，不替代R1–R4独立关闭；不声称macOS/真实凭据/真实跨卷通过，也不授权提交、发布、部署或下一批功能实现。

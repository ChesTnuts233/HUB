# Plan 03–07 收尾清单

更新日期：2026-11-13。本清单仅跟踪 Plan 03–07；前端已获授权独立推进 Plan08 浏览器布局，后端本批不扩展后续计划。本清单依据各原始 plan、最新报告和现有代码制定，优先级表示执行顺序，所有条目均需完成才能关闭本阶段。

已确认：不做宿主专用 DCC adapter；项目 MIT；没有平台代码签名证书。平台签名与 Plan 07 的 Ed25519 制品验签分别处理，后者已取得 C06 Windows 证据，macOS/隔离系统凭据实测仍待完成。

## P0：先保证测试可控

- [x] C00 隔离测试环境与退出路径（03–07 共用）。CLI integration helper 在 spawn 前将 `HUB_HOME` canonicalize 并限制在 `D:/HUB/target`；Cargo gates 使用项目内 `CARGO_HOME`、`CARGO_TARGET_DIR`、`TMP/TEMP`。GitHub mock 的 accept/read/write 有期限，服务任务可取消；CLI/HUB smoke 子进程有 15/20 秒时限，失败回收本次创建的 child。旧 fixture 与旧遗留项均保留，不访问用户目录。
  - 完成条件：错误 HUB_HOME 在启动 CLI 前即被拒绝；模拟服务失败不会无限等待或锁住测试程序。记录旧遗留项与新测试的实际状态。

## P1：打通生产调用与状态一致性

- [x] C01 外部插件真正接入 hubd（Plan 03）。清单明确运行时选择，按清单启动、注入独立令牌、握手并核对声明，注册七类扩展；Transport 活连接转发已接入生产注册表。
  - 完成条件：真实外部插件通过 hubd 被发现和启动，调用实际经过对应扩展实现；错令牌、错声明和未声明扩展被拒绝。独立 plugin-test 通过不能代替生产宿主验收。
- [x] C02 插件与内核生命周期闭环（Plan 03）。依赖顺序启动、逆序退出、初始化失败隔离、崩溃退避重启、断开时挂起调用失败、并发上限与排队均有自动化覆盖；权限/取消/超时/事件/进度测试均通过。
  - 完成条件：自动化覆盖正常调用、超时、取消、断开、拒绝与重启；内核不依赖具体内置插件实现。
- [ ] C03 进程树与真实跨工具调用（Plan 04）。Windows 已通过正常 `hub stop` 与 Child handle 强制结束 hubd 两种路径验证工具和孙进程退出；每工具 token 绑定/会话关闭失效、Python oneshot↔exe daemon 真实 TCP 双向调用均已通过本机 E2E。Unix 已实现独立进程组监护回收，但 macOS runner 尚未实际运行，因此 C03 整体保持未关闭。CI Rust job 在 Windows/macOS matrix 上安装 Python/uv 并运行这些用例。
  - 完成条件：仅对本次隔离测试创建的进程执行故障注入；确认子孙进程均退出，正常关闭也无残留；调用令牌绑定与失效、uv 双工具环境复用有实际覆盖。
- [ ] C04 安装事务、并发与崩溃恢复（Plan 07）。Windows 实现与验收已通过：单 install.lock、journal/独占暂存、根/依赖/current 同事务；首次安装与升级各 6 阶段、回滚 2 阶段、卸载 3 阶段真实 Child 中断后幂等恢复，多 CLI 锁退出释放，daemon 升级旧实例/重启新版本与实际消费者通知。macOS 同套测试未运行，跨平台条目保持未关闭；进程崩溃证据不代表断电。
  - 完成条件：逐阶段注入错误及进程中断，恢复后为原有效版本或完整新版本，无半安装；升级对运行中 daemon 下次启动生效并产生通知。
- [ ] C05 依赖安装与业务持久化（Plan 07）。Windows 已通过全图依赖/菱形冲突/循环/失败回退、共享依赖与回滚 current；schema0/1/2→3中断迁移/未知版本拒绝、配置和数据真实RPC消费/重启/命名空间隔离、目录历史、DB权威插件状态、调用记录背压/ACK/关闭排空/错误可见。macOS 同套测试未运行，跨平台条目保持未关闭。
  - 完成条件：共享依赖、循环依赖、版本冲突和失败回退可复现；重启后数据与当前工具版本一致，命名空间隔离有效。
  - 2026-11-13 C04/C05 证据：见 [Plan07 顶部矩阵](reports/07.md) 与 [storage 恢复表](../storage.md)。真实进程 E2E9、Rust CAS7/CLI15/hubd1/core23/plugins35、lifecycle9、过滤runtime_c03调用审计1通过；默认/测试配置Clippy、build/fmt、默认构建禁用阶段钩子通过，完整日志前缀 `07-backend-c04c05-`。CI Windows/macOS matrix 已接线，远端 CI/macOS 尚未实跑；C06–C09、C12 未展开，未启动 reviewer。

## P2：补齐来源、传输、CLI 和 SDK

- [ ] C06 GitHub 与信任策略完整验收（Plan 07）。Windows 实现与本地真实 CLI 验证完成：无附件源码 fallback 生命周期、tag/branch/default_branch、可信 sidecar/内嵌签名接受及八类拒绝，旧目录/SQLite/current 不变；私有 token 优先级、安全存储注入替身、缺失/错误 token、限流/鉴权区分、同源/跨源重定向与脱敏。Windows/macOS 安全凭据适配与隔离 runner roundtrip 已接线，真实系统凭据/macOS/远端 CI 未运行，整体保持未关闭。
  - R1后端修复（2026-11-13）：HTTP逐块落独占临时文件并累计限额，不再整包驻留；小上限早拒绝、截断/伪造长度、边界接受与原安装不变真实CLI七组通过，取消清理保留无关文件单测通过。日志07-backend-review-r1-*，详见report07顶部；独立reviewer尚未复核关闭R1，平台待项不变。
  - 完成条件：本地模拟 HTTP 服务验证真实 CLI 安装与数据库/文件结果；不合格签名无法落成安装。接入 Windows/macOS 系统凭据后端并用替身测试；真实凭据后端验收在隔离测试账号/runner 执行，不读写当前用户凭据。
  - 2026-11-13 C06 证据：见 [Plan07 顶部 C06 矩阵](reports/07.md) 与 [来源/信任/凭据说明](../storage.md)。最新真实 CLI E2E6、C04/C05 回归9、CAS8/CLI15/hubd1/plugins37（系统 roundtrip 1项 ignored）、lifecycle9、默认/测试配置 Clippy/build、生产忽略替身负例、fmt/lint/CI格式均通过；日志前缀 07-backend-c06-。无协议 Schema 变更；未触碰当前用户凭据，未开展 C07–C09/C12 或 08–15，未启动 reviewer。
- [ ] C07 CAS 归档与缺失对象传输（Plan 07）。Windows 已完成版本化 CAS v1 tar.zst 导入/导出、既有签名/descriptor 保留、真实 CLI 生命周期、只取缺失/损坏对象的可观测 fetcher、路径/重复/链接/损坏/限额拒绝；受控 EXDEV 复制分支通过。macOS/Unix 权限与真实第二卷未运行，不能以注入分支称真实跨卷，整体保持未关闭。
  - 完成条件：归档往返内容/哈希/可执行位一致；复用对象不重复下载；损坏或越界归档拒绝，跨卷回退有实际证据。
- [ ] C08 CAS 独立进程竞争（Plan 07）。Windows 已通过8项真实 CLI/独立进程 E2E：四 put 进程去重、GC 实际阻塞握手、对象/根/安装目录/SQLite commit/卸载暂存/GC关键阶段崩溃，锁释放与恢复、两个已安装工具共享 blob 保留。CasLease 覆盖获取对象至持久根发布，GC 独占后扫描根，固定 install.lock→.gc.lock→.cas.lock 顺序；不靠删锁文件恢复。macOS/远端 CI 未运行，整体保持未关闭。
  - 完成条件：并发写与 GC 不损坏/误删仍受保护对象，两个包含相同文件的工具共用一份 blob，异常退出不留下永久锁。
  - 2026-11-13 C07/C08证据：见 [Plan07 顶部矩阵](reports/07.md) 与 [CAS格式/锁顺序](../storage.md)。CAS14/CLI15/hubd1/plugins37（系统凭据1 ignored）、lifecycle9、C06签名E2E6、C04/C05事务E2E9及默认/测试配置构建与Clippy均通过；日志前缀07-backend-c07c08-。所有数据在target，未碰用户目录/凭据、旧fixture/进程；未提交/发布/部署、未启动reviewer，C09/C12及08–15未展开。
- [ ] C09 CLI 与生产配置收尾（Plan 05）。Windows已完成config.toml真实装配/严格默认与错误/日志过滤/idle回收；SQLite desired与config effective优先级明确，在线插件实际启停/注册注销、依赖拒绝、崩溃重启及状态可见；bootstrap管理显式权限/工具token拒绝、typed合同、全局JSON/逐码真实CLI退出、三语言生成编译/lint/不覆盖及七类plugin-test基本操作通过。macOS/远端CI尚未实际运行，整体保持未勾选。
  - 完成条件：隔离 HUB_HOME 下完成 init→validate→link→call 与 install→upgrade→rollback→uninstall；真实插件启停生效；三语言生成桩可编译或类型检查，错误插件指出失败用例。沿用原计划命令，不添加计划外管理命令。
  - 2026-11-13 C09证据：见[Plan05顶部矩阵](reports/05.md)及[配置说明](../configuration.md)。真实E2E7、逐码退出验证、CLI16/hubd1/core26/plugins37（凭据1ignored）/protocol17、生产宿主4/lifecycle9/daemon升级与审计2；默认/测试构建与Clippy、Schema42/SDK生成一致、Rust SDK9/TS15/Python3.7.9及3.14.4四形态各17通过，日志05-backend-c09-*。CI仅接线，原平台待项/C12未变，后端等待Lead下一批；前端Plan08单独推进，未启动reviewer。
- [x] C10 SDK 行为一致（Plan 06）。补 Rust provider API、所需 stdio adapter、自动发现、处理函数进度/日志/取消、超时、错误映射、重连并重新注册；Python/TypeScript 类型从共享 Schema 生成。
  - 完成条件：三套 SDK 均覆盖握手、提供/调用能力、取消、超时、事件、断开重连；重连后使用新的有效 endpoint/token，示例调用真实 SDK。
- [x] C11 Python 分发与兼容（Plan 06）。生成可独立使用的单文件 SDK，验证通用主线程队列；完成 Python 3.7 和当前版本测试。
  - 完成条件：两版本安装和执行均无第三方运行时依赖，主线程队列执行线程正确，单文件版本与包接口行为一致。
    - 2026-11-13 C10/C11证据：见[Plan06顶部矩阵及运行时补验](reports/06.md)。Rust9tests、TS15tests；Node22.14.0根/过滤pnpm test及示例实际通过；Python3.7.9/3.12.13/3.14.4包/单文件/wheel/离线安装各17tests。实现与声明运行时覆盖完成，C12/macOS仍待验证，独立reviewer未启动。
- [ ] C12 三语言真实集成（Plan 06）。Python→Rust、Rust→TypeScript、TypeScript→Python，经真实 HUB 运行；覆盖进度、错误、取消与 HUB 重启。
  - 完成条件：三角调用在 Windows 与 macOS 均有通过证据，不以单语言或内存测试替代。
  - 2026-11-13 Windows旧证据：真实hubd两代24条路径、至少一次进度、错误详情/提供方取消、同PID新session与注册/订阅恢复。R4指出旧运行未断言日志/准确进度次数、未实际发送旧token至新endpoint；相关静态修复已保存，磁盘恢复前未运行，不宣称这两项通过。日志06-backend-c12-e2e-final/build-final/tests1/sdk-tests/clippy4等，详见[report06顶部](reports/06.md)。CI仅接线，macOS/远端未运行，C12保持未勾选。

## P3：逐项关闭与证据归档

- [ ] C13 整理各计划当前状态。将 reports/03.md–07.md 的当前完成/未完成矩阵置于顶部，旧过程记录保留但明确由新状态取代；同步协议、清单、CLI、SDK、存储和插件文档。
  - 完成条件：每条原始验收标准对应实现与日志；fmt、Clippy、构建、相关测试和 Schema 快照检查通过；Windows/macOS 未运行项明确标记未通过。不得因有报告文件或 workspace build 通过而关闭功能计划。

建议执行顺序：C00 → C01/C02 → C03 → C04/C05 → C06/C07/C08 → C09 → C10/C11 → C12 → C13。可在等待目标平台验证时推进独立条目，但不得跳过完成条件。

## 交付方式

执行者：Orca Worker 后端开发接续原 developer 的后端工作；前端开发负责后续 UI 范围，具体分工见 [正式交接分工](handoffs/ownership.md)。原 developer 已在交接确认后归档，交接快照保留。每次报告列清单编号、实际改动与剩余项。所有 gate 输出写入 docs/plans/reports/logs/，回报一行包含命令、通过/失败、日志路径；失败附最相关错误行。不提交、发布或部署。

本清单不启动 reviewer；后续仍按用户约定，待全部约定计划完成后再进行独立验收。

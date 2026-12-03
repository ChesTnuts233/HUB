# Developer 角色交接快照

日期：2026-11-13。本快照记录被替换任务前的 C04/C05 工作状态；不代表 Plan 07 完成，也不代替 docs/plans/reports/07.md 的过程记录。按最新任务，不再继续功能实现或启动新 gate。

## 范围、归属与实际改动

- 当前责任是 Plan 03–07 的 C04/C05；C00–C02 已交付，C03 Windows 通过、macOS 未实际运行。C06–C13 未关闭，08–15 暂不展开。
- SDK Worker 负责 crates/hub-sdk-rust、sdks/*、examples、docs/sdk-guide.md、docs/plans/reports/06.md 与 06-backend-* 日志。本轮没有编辑这些路径。
- 本轮改动文件：crates/hub-cas/src/lib.rs、crates/hub-plugins/src/data_local.rs、crates/hub-cli/src/lib.rs、crates/hub-cli/src/bin/hubd.rs、crates/hub-cli/tests/install_lifecycle.rs、crates/hub-cli/tests/runtime_c03.rs。gate 输出在 docs/plans/reports/logs/07-c04-* 与 07-c05-*。
- 本轮尚未改 docs/plans/reports/07.md、docs/storage.md 或 docs/plans/03-07-closeout.md 的 C04/C05 状态；接手者需合并真实状态，不能仅凭本文件或已有报告勾选完成。

## C04 已实现

- hub-cas::ProcessLock 以 fs4 OS 文件锁协调同一 HUB_HOME 的 CLI 安装操作；进程崩溃时锁随句柄关闭。CLI install/upgrade/rollback/uninstall 与 hubd 恢复共用 install.lock 单锁，避免多依赖锁死锁。
- SQLite schema v3 新增 install_operations prepared/committed journal 与 upgrade_notifications。操作计划记录版本、开始前目录是否存在及卸载暂存路径。
- 安装/升级先写 prepared，再按 dependency resolver 的依赖计划物化，之后 SQLite 单事务登记所有版本、更新 current pointers、写升级通知、标记 committed。事务失败立即通过恢复删除本次新增目录，旧版本保留。
- prepared install/upgrade 恢复会删掉操作前不存在的计划目录；prepared uninstall 将暂存目录恢复；committed uninstall 继续删除暂存树。恢复完成后删 journal，重复运行幂等。rollback 的 current 切换与 journal 状态放在单事务。
- hubd 启动时在安装锁保护下先恢复，再按 SQLite current 选择工具目录；缺少 current 的旧安装回退到 SemVer 最新目录并补写 current。运行中 daemon 不替换加载中的文件；新版本下次启动生效，hubd 将升级通知写入 logs/hubd.log 后标记已消费。
- 测试覆盖两个独立 CLI 并发安装、prepared upgrade 在独立 CLI 启动时恢复、committed uninstall 独立进程清理、install/upgrade SQLite 打开/登记失败时目录回退、完整 install/upgrade/rollback/uninstall 生命周期。

## C04 未完成或未验证

- 仍无通过 Child handle 在 CAS 对象写入、物化中、SQLite commit/current 切换指令边界强制结束新 CLI，再重启恢复的真实逐阶段 crash-injection。现有独立 CLI 恢复测试是人工写入 prepared/committed journal 后重启，证明恢复路径，不等于真实中断注入。
- 尚无完整 hubd 生命周期测试证明升级期间 daemon 继续使用旧文件、重启后新版本生效且通知被消费者看到。通知持久化/消费已有 provider 测试和实现，但本轮末尾修改未运行验证。
- C08 独立 OS 进程 CAS/GC 竞争未做；孤立不可变 blob 由按安装清单 GC 回收，仍需独立进程竞争证据。

## C05 已实现

- SqliteDataProvider 有隔离配置 get/set/query、插件状态 CRUD、调用记录写/查、安装版本/current/directory query、journal/通知 API。provider 测试覆盖重开数据库后的配置命名空间、插件状态、调用记录与通知状态。
- 本地安装把 resolver 结果登记到 SQLite current；共享依赖的两个独立 CLI 安装测试断言共享目录只一份，且 directory query 有三个版本记录。dependency crate 既有单测覆盖循环、缺失与版本冲突，source-local 测试覆盖安装失败回退。
- hubd 订阅 CoreEvent::CallCompleted 写 SQLite call_records，hub-core 不直接依赖内置插件。真实 Python oneshot↔exe daemon TCP E2E 在停止 hubd 后重新打开 SQLite 并检查调用记录。
- CLI plugin enable/disable 同时写兼容 JSON 和 SQLite；hubd 以 SQLite 状态为优先，迁移旧 JSON 状态。SQLite current 是 hubd 版本选择依据；legacy 目录缺指针时会补写当前版本。

## C05 未完成或未验证

- tool_config 已有 SQLite API 和 reopen 测试，但没有新增公开 config RPC/CLI；若 Plan 07 的配置接入要求运行时消费者，需确认后补接。
- 插件写状态与兼容 JSON 不是跨资源原子事务；插件管理 list 仍读取 JSON，需确认 DB 是否应成为列表查询唯一来源。
- 本轮最后修改尚未验证：hubd 版本 reconciliation/插件状态 legacy migration、rollback 事务失败注入、hubd 当前版本测试，以及 runtime_c03 的调用记录断言均需在 c04-target 重跑。
- call record subscriber 是异步 best-effort；DB 写入失败仅报告 hubd stderr，尚无 shutdown flush/高负载丢记录验证。

## 锁、事务与迁移现状

- 锁路径：HUB_HOME/install.lock，由 hub-cas::ProcessLock OS advisory lock 管理；保留锁文件，不靠删除锁文件解锁。所有工具使用单锁避免依赖锁顺序死锁。
- SQLite schema version 3：version 0/1/2 迁移建立当前指针、journal、升级通知；version 4 作为未知新版本拒绝。尚无每个旧版本与中断迁移矩阵测试。
- install/upgrade 提交点：SQLite 同一事务“登记计划版本 + 更新 current pointers + 写升级通知 + journal=committed”。物化目录在此之前完成，事务失败回滚本次新增目录。uninstall 提交点：SQLite 同事务删当前/安装登记并标 committed，随后删除暂存目录。
- 新主路径用 journal API；record_install 保留给已有登记及 hubd legacy reconciliation，不要误接回 install/upgrade 主提交路径。

## 最近 gates 与剩余验证

- 最近成功：cargo test -p hub-cli --test install_lifecycle｜通过（9 项）｜docs/plans/reports/logs/07-c04-recovery-dependency-test.log。
- 最近成功：cargo test -p hub-cli --test runtime_c03 python_oneshot_and_exe_daemon_call_each_other_over_real_hub_tcp -- --exact｜通过（新增调用记录断言的代码版本）｜docs/plans/reports/logs/07-c05-hubd-call-record-e2e.log。
- 较早成功、早于最后修改：cargo clippy -p hub-cas -p hub-plugins -p hub-cli --all-targets -- -D warnings｜通过｜docs/plans/reports/logs/07-c04-clippy5.log；cargo build -p hub-cas -p hub-plugins -p hub-cli｜通过｜docs/plans/reports/logs/07-c04-build1.log；cargo fmt --all｜通过｜docs/plans/reports/logs/07-c04-fmt-final.log。它们不证明最终工作区通过。
- 修复过的失败日志保留：07-c04-initial-test.log（查询 helper 缺失）、07-c04-cli-provider-test1.log（upgrade 记录提交失败未立即回退）、07-c04-clippy1.log–07-c04-clippy3.log（lint）、07-c04-cli-provider-test6.log（Windows 测试目录删除时 SQLite 句柄仍打开）。后续成功日志见 test7/clippy5；仍需重验最后编辑。
- 最新任务到达时无本轮仍运行的 exec_command session；最近 install lifecycle 与 runtime_c03 命令均返回 exit 0。更早报告中默认 target 的旧测试 exe 占用/可能等待 HTTP 请求状态，本轮未检查、终止或确认自然退出。
- 后续 Cargo 环境：CARGO_HOME=D:/HUB/target/cargo-home、CARGO_TARGET_DIR=D:/HUB/target/c04-target、TMP/TEMP=D:/HUB/target/test-tmp。不要使用 PowerShell $HOME，不要接触用户目录；此前 alt-target gates 只是历史证据。

## C06–C13 后续

- C06：GitHub 源码 fallback CLI 生命周期、sidecar 签名接受/拒绝、tag/ref/token/rate-limit 与系统凭据后端。
- C07：zstd 制品归档、缺失对象传输、路径安全、跨卷复制 fallback。
- C08：CAS 写入/GC/崩溃的独立 OS 进程竞争。
- C09：Plan 05 生产配置、事件/日志、插件启停、JSON/退出码、codegen 和完整命令链路。
- C10/C11 由 SDK 后端 Worker 负责；C12 三语言真实集成；C13 汇总报告/文档/gates。不得覆盖 SDK Worker 路径或 reports/06.md。
- 遵循 docs/plans/03-07-closeout.md 依赖，不提前展开 08–15；C03 macOS 未运行。

## 必须保留的用户决定与边界

- 本阶段不实现 DCC-host adapters；根项目 MIT；当前没有平台代码签名证书。平台签名缺失不豁免制品 Ed25519 验签。
- 保留所有未提交改动，不提交、发布、部署。不要删除旧 fixture（包括 D:/HUB/sample executable）或检查/清理旧进程。
- 用户目录 C:/Users/32867 及其中工具/缓存不得再访问。较早历史轮次报告过默认 Cargo 可能写入 %USERPROFILE%\.cargo；从未检查或清理，不得继续触碰。
- C:/Users/32867/.hub/tools/com.example.lifecycle 现状在 Lead 只读核查中为不存在；没有卸载前快照，无法确认原内容，也没有恢复。不要重建、复制 fixture 回去或访问该目录；按 Lead 要求保留记录，不扩大检查范围。

# Plan08 后端桌面桥：当前保存状态

## 2026-11-14：个人 app 阶段 B 开发终态，等待独立 GUI 验收

本节取代下方历史“native 两失败/本地拒绝/execute 返回()/磁盘暂停”等当前态描述，历史日志仍保留。未修改 core/transport/SDK 实现/协议/根 lock/profile/web；R1–R5 独立关闭保持。本批只完成 Windows 个人 app 原生与 WebView IPC 开发验证，不宣称完整 Plan08、macOS、签名发布或独立个人验收完成。

### 已实现并真实可用

- 三入口 hub_ui_snapshot / hub_ui_execute(request) / hub-ui-event；UI UUID v4 去重与即时 accepted，sessionId/sequence、activeCalls/operations、真实进度/日志/终态、call.cancel 请求与取消终态分开。并发调用互不锁全局 UI，提供方实际收到取消由 observer 验证。
- 当前 capabilities：snapshot.refresh、tool.invoke、call.cancel、call.logs、tool.install、tool.upgrade、tool.rollback、tool.uninstall、plugin.set-enabled、storage.gc；installSources=local/github。未实现的 catalog/tool.start/tool.open-folder/settings.update 不宣告、稳定 unavailable。唯一完整 JSON 合同及预算见 ../personal-use.md。
- 本地明确绝对目录输入真实安装（不冒充原生选择器）、SQLite 来源记录、升级/回滚/卸载/版本历史/验签拒绝；CLI 事务、来源下载、签名/CAS/journal 不重写。未知 publisher/latest=null。GitHub 复用已有 CLI 来源，本批未做真实网络 IPC 生命周期。
- 自持 daemon 的实际 PID/endpoint 身份验证、安装后刷新、自持运行工具卸载前停止、失败后恢复；复用 daemon 拒绝 stop，运行中卸载返回 conflict。事务不可取消，timeout/invalid_response/storage_error 为 unknown，重启按 journal/DB 重查，不伪造旧 operationId 恢复。
- 日志历史 200 条/256KiB、单条16KiB，UTF-8截断及 dropped；活跃32/终态100/seen4096。事务运行中返回缓存并标 reconciling，已修“终态先发、锁后释放”导致旧快照滞留的真实 WebView 失败。

### 最终开发门禁

完整输出位于 logs/，命令均经 target/personal-backend-gate.py 记录源码/lock/profile/features/二进制 hash、时间和 free；Cargo 经 scripts/cargo.py 预检，c04-target、locked/offline/-j1、dev1/test0/incremental=false。

| 命令 | 结果 | 日志（personal-backend- 前缀） |
|---|---|---|
| cargo test -p hub-app --lib --test bridge_real -- --nocapture --test-threads=1 | 3单测+3真实hubd集成通过 | app-native-frozen.log |
| cargo clippy -p hub-app --features desktop --lib --bin hub-app --test bridge_real --example desktop_provider -- -D warnings | 通过 | app-clippy-frozen.log |
| cargo fmt -p hub-app -- --check | 通过 | app-final-fmt3.log |
| cargo build -p hub-app --features desktop --bin hub-app | 最新源码通过，嵌入当前dist | app-desktop-build-final3.log |
| Node22.14 webview_real.mjs | 真实WebView2/IPC/当前DOM安装卸载更新/截图通过 | app-webview-real-final.log |
| cargo test -p hub-cli --lib | 17通过，模板/生成器回归 | root-lint-cli-generator-tests.log |
| Node22.14 pnpm --filter @hub/sdk test | 15通过 | root-lint-sdk-tests.log |
| Node22.14模板语法/真实oneshot init→validate→link→call/拒绝覆盖 | 通过；既有daemon模板链路亦通过 | root-lint-template-check.log / root-lint-template-e2e2.log；daemon链路见template-e2e.log中通过项 |
| Node22.14根pnpm lint / fmt:check | 通过 | root-lint-node22-frozen.log / root-fmt-node22-frozen.log |
| Ruff check / format --check c09_e2e.py | 通过 | root-lint-python-check.log / root-lint-python-format-check2.log |

根 lint 只最小修复 tool.mjs 和 SDK 两个测试文件，不关闭 ESLint 规则或删除背压测试。Tauri 2.8 命令宏产生 used_underscore_binding 误报，仅在 main 二进制源标注宏原因；业务库仍完整 Clippy -D warnings。初次 oneshot 测试 main.mjs/main.js 错误、格式失败、宏 Clippy 与 WebView 初始化/旧快照失败日志均保留，不覆盖冒充通过。

### 当前构建、资产与进程

桌面 exe：D:/HUB/target/c04-target/debug/hub-app.exe，SHA256=0440b30ba839a18e474f75f8599da8da59a6cbf3c6df7eb298ccd673aef39869。
相邻 hub.exe=929fe097bcbf61ad906f5fbf77f35ebc46ef0ba16f81db8f67912db2fbec8fba，hubd.exe=c5292569cf01d5ce622210df5b975351d527801ee9153934a16bc6fbd5dd46a8。
实际 dist：index-BePChHGp.js=7ec98b5191ee56424ee8d49da9aa89d4426b687ce0f6e927fd2592a6c8caec52，index-Bl9Z7Sxv.css=9cc3ba572e30471c2b849fd84810e24d8c1b8e190cd1b3ade9dfd0db9b1383cd；index.html=8fbc0cbf4a203a1994bb5e553059b5baaf320bc4865652df1599217b9477f294。与前端冻结一致，真实页面加载该JS，未用reviewer-web-dist。

普通启动命令、先构建当前前端再构建 app 的明确串行步骤、HUB_HOME 配置与复验命令见 ../personal-use.md。生产 HUB_HOME 不限 target；测试才隔离。窗口关闭隐藏；退出界面保留daemon；托盘“停止本实例 HUB 并退出”只停自持实例，GUI菜单操作尚待独立验证。无公开HTTP管理服务、无webview token/任意shell权限。

最新 WebView 测试 app PID40536 / 初代daemon PID50548 仅是当时本轮身份；所有由本测试启动，逐代核对父进程与隔离home后停止。最终 OWNED_APP_REAPED；native Guard 也已回收自持daemon；本worker无存活Child/exec，不按历史PID处理旧资源。截图位于 D:/HUB/target/test-tmp/personal-webview-ff7d8553-5cf0-4976-99ad-23d7f55b4536/current-installed.png；仅本次应用页面，未截其它用户窗口。00:11只读free=37834387456 bytes（35.235GiB），最终审计见 personal-backend-final-audit.log。

### 明确剩余与协调项

1. 独立个人GUI验收、真实用户点击/输入/取消按钮、窗口隐藏/托盘停止、WebView语言/主题重启、GitHub网络安装尚未验。程序化真实IPC不是完整GUI操作验收。
2. ToolView.restartRequired 和事务 output.restartRequired 为真实新增提示，前端当前mapper未显示，需Lead协调；复用旧daemon时不可把新目录版本当已热生效。
3. 现有 CLI rpc_round_trip 只跳过 $/progress、不跳过 $/log；带日志provider的 hub call 有缺id拒绝证据 personal-backend-app-native4.log。native用SDK调用，本批未越界改CLI解析；交Lead决定最小修复与复验。
4. app重启保留来源/版本，不持久化session日志或旧operationId；unknown须重查，不承诺恰好一次。宏观平台/真实凭据/第二卷/远端CI/签名发布欠项均保留。

本批app与指定lint/test文件稳定冻结，交Lead统一安排前端/独立reviewer。没有清理、提交、发布、部署、开启Server等后续计划。

## 历史：2026-11-13 18:22 保存与阻塞快照

2026-11-13 18:22（Asia/Shanghai）。本报告只记录crates/hub-app原生桥；不代表Plan08整体完成，不替代前端report08或独立审查报告。

## 当前结果

| 条件 | 状态 | 真实证据与边界 |
| --- | --- | --- |
| Tauri桌面二进制 | Windows一次构建通过 | desktop-build2；随后原生请求/测试修复尚未重建，不能把旧二进制当最新源码 |
| 与前端合同对应 | 已保存 | 沿用现有hub_ui_snapshot、hub_ui_execute、hub-ui-event及camelCase；没有修改web。指定worker session工具曾返回NOT_FOUND，未完成实时合同确认 |
| 查询/调用/管理实现 | 已保存，功能验收未通过 | DataProvider目录成员+清单元数据、hub.admin.status/plugin.set、能力输入Schema/进度/日志/完成事件、SQLite历史；受控CLI复用安装事务，不提供任意RPC/shell/path |
| 原生桥真实hubd测试 | 首轮失败，修复已保存待重跑 | 真实目录/Schema查询已到达；测试误把内置装配当外部插件计数，已改实际外部middleware fixture；Serde单位variant未拒绝多余字段，已改空struct variant |
| 真实窗口与IPC验收 | 未执行 | 磁盘空间不足，不能把native build或Rust测试当真实WebView验收 |
| macOS/完整GUI生命周期 | 未执行 | 托盘退出询问、自启、隔离iframe、完整安装/升级/回滚/卸载界面等仍待完成 |

## 安全与实现边界

令牌仅从原生HUB_HOME/run/endpoint.json读取，不返回webview；发现地址仅回环IP，拒绝把凭据发送到远程host。每次管理/调用建立实际引导令牌会话，不单靠com.hub.cli字符串。IPC只接受封闭Operation，原生检查main窗口及应用来源，CSP当前禁止所有iframe；不授予shell/fs/http插件权限。

CLI仅由原生指定相邻hub可执行文件，参数使用Command数组，不经shell；工具ID、GitHub源/ref严格校验，不接受嵌入凭据。未经原生文件选择器授权的local路径安装明确拒绝。工具启动/打开目录、日志历史读取、设置修改暂未接线，返回unavailable；capabilities只声明已写实现。新安装工具的在线catalog/runtime刷新也未验收，不能宣称完整管理链路可用。

工具调用只可取消本桥创建的活跃调用，事件包括operation.progress/failed及新增operation.log/completed；后两者尚需前端合同消费接线，当前前端校验器尚不接收它们。snapshot.changed在操作完成后发送，不伪造示例结果。后台完整内核日志/调用事件订阅和重启重连仍待完善；当前每次请求重新发现。

窗口关闭实现为隐藏，不停止独立hubd；托盘可打开/退出界面，但停止daemon询问、自启尚未完成。WebView数据目录由原生明确设为HUB_HOME/desktop/webview，测试HUB_HOME在target；没有启动实际窗口，因此尚无浏览器缓存写入证据。

## 依赖与磁盘阻塞

Cargo新增可选desktop feature，Tauri2.8.5/tauri-build2.4.1。首次传递依赖解析要求Rust1.90，按现有Rust1.89约束重选后又遇runtime接口不一致，最终锁定runtime2.8.0、runtime-wry2.8.1、utils2.7.0、macros/codegen2.4.0，desktop-build2通过。未提高项目工具链。根lock同时使toml0.8.23解析到0.8.2，R1的来源/CLI测试和生产构建均已在这一lock通过；完整workspace与Tauri最终源码未验收。

环境：CARGO_HOME=target/cargo-home，复用本批独立CARGO_TARGET_DIR=target/c12-target；debug info和incremental关闭，home/temp/cache隔离target。无清理、提交、发布、部署。

18:22只读测得D盘FREE_BYTES=30781440；target/c12-target/debug/deps为3139433137字节，debug/build为396569714字节，incremental为0。它们仅为只读候选尺寸，未获授权、未删除；不扩大此前两个旧incremental目录的清理范围。后续链接、真实WebView缓存及需要复制/入库制品的native测试受磁盘实际阻塞，已停止大构建。需要Lead协调空间后，从已保存修复重跑，不能用旧通过覆盖新源码。

## 独立日志

目录docs/plans/reports/logs/，前缀08-backend-integration-。

| 命令 | 结果 | 后缀 |
| --- | --- | --- |
| cargo build --locked --offline -j 2 -p hub-app --features desktop | 通过旧快照 | desktop-build2 |
| cargo test --locked --offline -j 2 -p hub-app --test bridge_real -- --nocapture | 失败2项；修复已保存未重验 | native-tests |
| cargo fmt -p hub-app | 通过最新保存代码 | fmt-saved |
| 源码/lock SHA256、UTC与只读目录尺寸 | 通过 | state-blocked |

失败原文：assertion failed: serde_json::from_value::<Operation>(request).is_err()；assertion failed: view["plugins"].as_array().unwrap().len() >= 4。此前MSRV/版本冲突、缺原生icon的失败日志全部保留。最新Cargo.lock SHA256为3c764515130aab631478cae386da1e340bbef471f6d94c4ee83caf65b0583139；逐文件hash见state-blocked，不把源码实现视为已验收。

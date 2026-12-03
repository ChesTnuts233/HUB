# Windows 个人可用版里程碑

2026-11-14 00:10（Asia/Shanghai）个人 app 阶段 B 快照。用户优先 Windows 本地个人使用，不以 Server/RBAC/团队/后台/MCP/计划 Skills 为前置。本页是唯一应用层桌面合同与里程碑清单。下述 IPC 已在原生桥实现，并通过隔离真实 hubd 的 Rust 集成测试；当前 bundle 已在真实 WebView2 中通过开发 IPC 生命周期自测；独立个人 GUI 验收仍未执行，前端 mock 不计为 native 通过。HUB 线协议/SDK Schema 不变。

## 当前矩阵

| 功能 | 责任 | 实现与开发证据 | 独立验收/剩余 |
|---|---|---|---|
| 来源/验签/事务/SQLite/CAS/CLI/SDK | 后端 | reports05/06/07 的 Windows 证据 | R1/R2/R3 独立关闭；原平台欠项保留 |
| 慢读、日志预算、取消与清退 | 后端 | core34/plugins40/CLI17/hubd1、真实TCP慢读、严格24路径通过，见 report06 最新节 | R4/R5 已由独立 reviewer 关闭（reviewer-r5-closeout-*），不代表 GUI |
| 六视图/Schema 表单/双语主题 | 前端 | report08 浏览器冻结证据 | R2/R3 浏览器独立关闭；不代表桌面 WebView |
| native 校验/真实 hubd 查询 | 后端 | personal-backend-app-native-final：3 单测 + 3 真实集成通过；旧未知字段/插件数量两失败已重验 | 尚待独立 app / GUI 验收 |
| 本地/GitHub 安装与版本管理 | 后端+前端 | native 本地安装→升级→回滚→调用→卸载、来源/版本持久化、验签拒绝已真实通过；GitHub 复用既有 CLI | 本批未跑真实 GitHub 网络；本地 WebView IPC 生命周期通过，安装不可取消 |
| 可关联/取消的并发工具调用 | 后端+前端 | UI UUID / 即时 accepted / 实际 provider 取消 / 并发 / 超时 / 错误 / 有界日志 / sequence 已在真实 hubd 通过 | 前端接线已冻结；真实 WebView 开发 IPC 通过；独立 GUI 待验 |
| 桌面启动、离线、随附与退出归属 | 后端 | 相邻 hub/hubd；自持 PID 身份验证、刷新旧 Child 回收和拒停复用实例已通过 | 当前 bundle 已真实启动并调用 IPC；托盘/关闭/退出交互仍须真实 GUI 验收 |
| 设置与持久化 | 前端+后端 | 显示偏好允许 WebView localStorage | 桌面重启、底层白名单持久化待验 |
| 完整 Plan08/其他平台/发布 | 原计划责任人 | 不由本里程碑宣称完成 | macOS/CI、界面插件、自启、证书/安装包单列 |

## 桌面 IPC v1 合同（原生桥与 WebView 开发验证通过）

保留 hub_ui_snapshot / hub_ui_execute / hub-ui-event。execute 的 Tauri 参数名仍为 request。只允许主窗口来源、原生保管令牌、loopback 管理连接和固定 CLI；不开放任意 RPC/shell/文件执行。前端先订阅事件，再提交操作；快操作可能先发终态再 resolve 回执，按 UI 自己预先生成的 ID 归并，不假定回执先于事件。

### 请求、即时回执和取消

tool.invoke 新增必填 invocationId（规范小写连字符 UUID v4），可选 timeoutMs（1–300000，默认30000）。native 校验并保留原 ID、会话内去重。活跃并发最多32，会话最多4096个不同操作 ID；超限明确 unavailable，不驱逐旧 ID 后重执行。重启换 session，不跨会话自动重放。

    {"request":{"type":"tool.invoke","invocationId":"d43d6540-17a3-449e-8cb0-66169a447f9b","capability":"com.example.echo.run","input":{"text":"hello"},"timeoutMs":30000}}

验证、登记并启动受管任务后立即返回，不等待能力完成：

    {"kind":"accepted","operationId":"d43d6540-17a3-449e-8cb0-66169a447f9b","invocationId":"d43d6540-17a3-449e-8cb0-66169a447f9b","status":"accepted","cancellable":true}

安装/升级/回滚/卸载、插件启停及 GC 新增必填 UI operationId，使用相同 accepted/状态/事件机制。工具调用 operationId=invocationId。tool.install 的 source 仅支持以下两种：

    {"kind":"github","url":"https://github.com/owner/repo","revision":null}
    {"kind":"local","path":"用户明确选定的绝对目录"}

本批可采用明确本地路径输入及用户点击提交作为授权，不把文本框称作原生选择器。native 验证真实目录/清单及已有路径边界，走已验来源/事务接口，不执行路径文本。catalog 来源明确 unavailable，不新造市场。tool.upgrade/rollback/uninstall 原 toolId 字段不变；rollback 本批使用 CLI 上一已安装版本语义。plugin.set-enabled 保留 pluginId/enabled，补 operationId。

call.cancel 仍按 invocationId，只允许本桥创建的活跃调用。即时回执表示请求送出，不能冒充提供方已取消：

    {"kind":"cancel-requested","operationId":"d43d6540-17a3-449e-8cb0-66169a447f9b","invocationId":"d43d6540-17a3-449e-8cb0-66169a447f9b","status":"cancel-requested","cancellable":false}

只有实际 Cancelled 才发 cancelled 终态；竞态成功仍 completed。已完成且保留的 ID 返回 kind=terminal 及真实 status，未知 ID 返回 not_found。安装事务本阶段不支持取消，accepted/状态明确 cancellable=false、cancelReason=transaction-not-cancellable；不靠杀 CLI 伪造取消，不重写 journal 引擎。每个调用独立 pending，不禁用整个应用。

### 事件与 snapshot

保留 operation.progress/log/completed/failed，新增 operation.accepted/phase/cancelled。所有事件统一附 sessionId（原生启动 UUID）、sequence（会话内递增整数）、operationId；调用事件另附同值 invocationId。先更新 native 状态再发事件，snapshot 与事件共用状态。snapshot.changed 也有 sessionId/sequence。

    {"type":"operation.log","sessionId":"native-session-uuid","sequence":8,"operationId":"d43d6540-17a3-449e-8cb0-66169a447f9b","invocationId":"d43d6540-17a3-449e-8cb0-66169a447f9b","level":"info","message":"working"}

progress 仅转发真实 provider 数值；安装不造百分比。无 CLI 真实阶段信号时只报告 queued/running/reconciling/completed/failed，不声称知道 commit 点。completed.output 是能力实际 JSON，不假定里面再含 output。failed/cancelled 携带下述 error；超时是 failed/error.code=timeout。

snapshot 保留现有 status/connectedTools/tools/calls/plugins/settings，新增 sessionId/sequence、activeCalls、operations。activeCalls 仅真实活跃调用，字段：id（同 invocationId）、operationId、invocationId、tool、caller、capability、status（accepted/running/cancel-requested）、startedAt（UTC ISO8601）、durationMs、cancellable。operations 包含所有活跃项和最近最多100个终态，字段：id/operationId、可空 invocationId/toolId、type/status/phase/cancellable/cancelReason/startedAt/finishedAt/output/error；活跃项不被驱逐。

每操作历史日志最多200条且累计256KiB，单条16KiB；展示截断有 truncated 标记与 dropped 计数，不伪称完整。call.logs 按 invocationId 即时返回 kind=logs、operationId、entries、truncated、dropped。该上限是桌面历史保留，不改变 core 正常通知必须交付、超限明确失败的约定。

重连先取 snapshot 按 sessionId/sequence 对齐；事件不是持久消息队列，不承诺恰好一次或断线完整重放。应用重启 activeCalls 为空。安装事务先走真实 journal 恢复，再查 SQLite/current；只有可证实结果才显示成功/失败，无法关联旧 operationId 就显示 unknown/要求重查，不凭进程消失编造终态。

### 能力、工具信息和错误

settings.capabilities 沿用 operation type 字符串数组，只宣布 native 当时真实支持的操作。第一阶段目标 keys：snapshot.refresh、tool.invoke、call.cancel、call.logs、tool.install、tool.upgrade、tool.rollback、tool.uninstall、plugin.set-enabled、storage.gc。来源另列 settings.installSources，真实接通后才为 local/github。tool.start/tool.open-folder/settings.update 未实现前不列入能力，不能按 provider 列表猜测可用性。snapshot.refresh 回 kind=refreshed；即时查询使用自身 kind，不伪装 accepted。

ToolView 保留原字段，补 publisher:string|null、latestVersion:string|null、source:{kind:local|github|unknown,location:string|null,revision:string|null}、canUpgrade:boolean、installedVersions:[{version,current,installedAt:string|null}]。来源和历史基于实际 SQLite/清单，未知 publisher/latest 为 null，不显示假 update/latest。事务完成后重查真实目录与 runtime/能力，不由 UI 猜安装成功。

BridgeError 扩为 {code,message,operation,rpcCode?,operationId?,invocationId?}。稳定 code：invalid_input/permission/offline/timeout/cancelled/not_found/unavailable/conflict/storage_error/signature_error/invalid_response/operation_failed。未知/未实现操作统一 unavailable 并含 operation。保留真实 rpcCode；-32003→permission、-32004→timeout、-32005→cancelled，工具/能力未找到→not_found。参数先验证，message 脱敏，不向 webview 返回 token/凭据或完整原生堆栈。

## 分段交付与启动边界

1. R5/R4 冻结交 Lead 独立复验；core 冻结期间 app 只消费该快照。
2. app 先做调用 ID/accepted/实际取消/日志/snapshot/错误与旧 native 两项修复重验，再做本地/GitHub 来源及版本/插件管理，跑真实隔离 IPC 生命周期。能力逐项真实宣布。
3. 嵌入当前 web/hub/dist 并记录 bundle hash；前端负责其构建，native 补 beforeBuildCommand 或明确串行步骤。不能用 reviewer-web-dist 或旧 exe 代替。随附/发现相邻 hub/hubd，统一 c04-target，不依赖旧 debug 根。
4. 关窗隐藏、退出界面默认保留 daemon；显式“停止 HUB 并退出”只限本壳确实启动且验证 PID/实例标识的 daemon，复用已有实例不得盲停。产品 HUB_HOME 可配置，测试才隔离 target。
5. open-folder 若实现只按已安装 toolId 解析受控目录；settings.update 仅底层白名单。语言/主题允许真实 WebView localStorage，需桌面重启验证，浏览器 demo 不替代。

原生合同与真实 WebView IPC 已通过下述开发验证；独立个人 GUI 验收尚未执行。本页不修改原独立报告，不将前端 mock、native 测试或 cargo build 视作 WebView 操作成功。

## 阶段 B 已可对接的 native 行为与边界

- 三个 IPC 入口保持不变。execute 的参数名为 request，返回 JSON receipt，调用保留 UI UUID，终态可早于回执。事件与 snapshot 共用 sessionId/sequence。取消先回 cancel-requested，实际 SDK Cancelled 才终态 cancelled；真实 provider 收到取消另外由 observer 的 desktop.cancelled 事件证明。
- 当前 capabilities：snapshot.refresh、tool.invoke、call.cancel、call.logs、tool.install、tool.upgrade、tool.rollback、tool.uninstall、plugin.set-enabled、storage.gc。installSources 为 local/github。catalog、tool.start、tool.open-folder、settings.update 不宣告，返回稳定 unavailable。
- 本地来源是用户明确提交的绝对真实目录文本路径，不是原生文件夹选择器；canonicalize 后走原有清单/来源/签名/journal。来源记在既有 SQLite com.hub.desktop namespace，升级仅对所持 CLI 局部设置 HUB_SOURCE。未知 publisher/latestVersion 仍为 null。
- 每操作保留最多 200 条 / 256KiB 日志，单条 JSON 最多 16KiB，UTF-8 安全截断并给 truncated/dropped。输入最多 1MiB 对象，结果最多 256KiB。活跃≤32、终态≤100、会话去重≤4096 ID，驱逐历史不允许重放。
- 事务串行，固定 CLI 的 stdout/stderr 各限 1MiB，90秒期限。事务中 snapshot 返回上次真实缓存并标 settings.reconciling=true，不伪造 commit 点或百分比。事务 timeout/invalid_response/storage_error 终态为 unknown，待 journal 恢复后重查。
- 新装/升级/回滚后只自动刷新本壳拥有的 daemon。事务 output.restartRequired=true 表示需用户重启；ToolView.restartRequired 表示 catalog 缺失，仅从真实清单读取 schema。**前端当前 mapper 尚未展示这两个新增字段，须协调显示提示。**已有 capability 的旧运行版本不能仅凭目录新版本推断已热生效。
- 运行中卸载先停止自己持有的 daemon；复用其他实例时明确 conflict，要求用户先关闭对应实例，不替用户停止它。身份依据持有 Child 与 endpoint PID/token/port 一致；daemon_info 仅给 ownership/processId/canStop，不返回 token。
- 普通关窗隐藏；托盘“退出界面（hubd继续运行）”保留后台；“停止本实例 HUB 并退出”只限 owned，等待本会话操作、验证身份、回收 Child，失败保持界面可重试。GUI 菜单操作尚待实测。
- app 重启来源/版本仍在 SQLite；session、操作历史与日志不持久，activeCalls 重建为空。无法把旧 operationId 与 journal 一一恢复，不承诺恰好一次；需重查真实目录，无法证明旧结果时 unknown。语言/主题仅前端 localStorage，本批未做真实 WebView 重启验收。

## 当前 Windows 本机构建与启动

仓库根串行执行；前端源码归前端维护，以下前端命令只构建当前 dist。Cargo 不自动运行前端构建，必须先构建资产，再构建桌面壳。没有签名安装包/发布声明。

```powershell
# Node 22.14.0 / pnpm 9.15.5；使用项目已有便携运行时或等版本 PATH
corepack pnpm --filter @hub/desktop-ui build
python -I -B scripts/cargo.py --check-space
python -I -B scripts/cargo.py build --locked --offline -j1 -p hub-cli --bin hub --bin hubd
python -I -B scripts/cargo.py build --locked --offline -j1 -p hub-app --features desktop --bin hub-app
# 隔离体验目录示例；产品 HUB_HOME 可另行配置，不限于 target
$env:HUB_HOME = 'D:/HUB/target/personal-desktop-home'
& D:/HUB/target/c04-target/debug/hub-app.exe
```

hub-app.exe 必须与当前 hub.exe/hubd.exe 相邻，不依赖旧 target/debug 或未记录测试 daemon。无 Server 可启动本地模式；缺随附程序、daemon 离线或权限错误给真实失败，不给浏览器开放 HTTP 管理服务或 token。构建通过不替代窗口/托盘/IPC 实测。

## 阶段 B 开发证据（独立个人验收待运行）

完整日志位于 reports/logs/，失败历史保留。personal-backend-app-native-frozen.log：3 unit + 3 真实 hubd 集成通过，覆盖 UI UUID 去重、accepted、并发、实际 provider 取消、超时/错误、日志上限/序号/终态顺序、插件启停、本地来源版本生命周期、运行工具卸载前停止自身 daemon、来源持久化、签名拒绝与 SQLite/current/目录不污染、复用 bridge 不得停止 daemon。拥有的 Child 均由 Guard 有限回收，日志含 OWNED_DESKTOP_REAPED。

根 lint 最小修复仅三个既有 JS 文件：Node 模板显式导入 node:process/node:console，保留 oneshot 替换语义；SDK 测试显式 URL/globalThis.AbortController，背压负例空 write() 保持原行为。SDK 实现、core/transport/协议/根 lock/profile 未变。15 项 SDK 测试、Node22.14 模板语法、daemon 模板真实命令链路及 oneshot init→validate→link→call→拒绝覆盖通过。新测试初次误用 main.mjs（实际 main.js）失败日志保留，修正后 personal-backend-root-lint-template-e2e2.log 通过。

现有 CLI 待修缺口：rpc_round_trip 只跳过 $/progress、不跳过 $/log，对带日志 provider 的 hub call 可能因缺 id 拒绝；证据 personal-backend-app-native4.log。个人 native 用 SDK 调用不走此 CLI 解析；需 Lead 确认最小 CLI 修复与定向复验范围，不以此否定已验 core 日志转发。真实 GUI、GitHub 网络、macOS/远端CI/真实第二卷/系统凭据/签名发布继续保留未验证。


### 当前 bundle 的真实 WebView IPC 证据

personal-backend-app-webview-real3.log 已通过：启动本轮 hub-app Child、新建隔离 HUB_HOME，真实 WebView2 加载 http://tauri.localhost/assets/index-BePChHGp.js；页面显示 adapter: desktop，Tauri 主窗口 ACL 与事件监听实际通过。不是普通浏览器 demo 或 mock transport。通过即时 UUID 回执、session/sequence、成功两进度一日志、call.logs、取消终态、错误、本地安装→调用→升级→回滚→卸载、真实版本/来源 snapshot。每次 daemon PID 的父进程均核对本轮 app PID；CLI 只对该唯一 home 停止自己的 daemon，再回收持有的 app Child 树，未触碰预览或其它实例。该测试回收不等于托盘正常退出验收。

第一次 WebView 探针在 Tauri 初始化前读取 invoke 失败，改为等待实际初始化；第二次发现事务终态后仍可能读到缓存旧版本，已修为释放事务锁后发布终态/snapshot.changed，并补 native 终态不能 reconciling 的断言。修复后 native-final2 和 webview-real3 通过。失败日志保留。personal-backend-app-webview-real-final.log 也已通过，核对当前前端实际 DOM 随安装/卸载更新并保存本窗口截图；本轮持有Child均回收。最终构建/Clippy/根lint/fmt与hash清单见 reports/08-backend-integration.md 最新节和 personal-backend-final-audit.log。

可复验命令（先按上文构建，并构建测试 provider/插件 fixture）：

    python -I -B scripts/cargo.py build --locked --offline -j1 -p hub-app -p hub-cli --example desktop_provider --bin hub_cli_external_plugin_fixture
    python -I -B scripts/cargo.py test --locked --offline -j1 -p hub-app --lib --test bridge_real -- --nocapture --test-threads=1
    # 本机已有 Node22.14；没有则使用已安装的等版本，不自动下载
    target/06-runtime-node2214/node-v22.14.0-win-x64/node.exe crates/hub-app/tests/webview_real.mjs

CDP 只通过本轮 Child 的环境参数启用，不改变产品 Tauri 配置；普通启动不开放调试端口。测试只连接本轮随机 loopback 端口，不读默认浏览器或用户 profile。真实 GUI 手动输入/取消按钮/窗口隐藏/托盘菜单/语言主题重启/GitHub 网络及独立验收仍待完成，不把程序化 IPC 称为完整个人版验收。


最终 Windows 桌面二进制 target/c04-target/debug/hub-app.exe SHA256：0440b30ba839a18e474f75f8599da8da59a6cbf3c6df7eb298ccd673aef39869。当前web/hub/dist JS/CSS与前端冻结一致；实际编译日志 app-desktop-build-final3、真实WebView日志 app-webview-real-final。源码现稳定冻结待独立个人验收，不自行关闭原计划勾选或声称个人版完成。

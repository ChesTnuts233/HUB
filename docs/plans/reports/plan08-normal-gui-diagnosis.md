# Plan08 正常 candidate GUI 一次观察的只读诊断

日期：2026-11-15。本文是开发侧诊断记录，不替代独立评审、运行时快照或 GUI 验收。

## 结论

尚未定位本次停留状态的确定运行根因，不能据图判定 daemon 从未启动、冷启动必坏或 Wry patch 必错。已确定界面存在可观测性缺口：本地 Tauri provider 对象创建后就显示“桌面服务”，这不是 native connected 回执；首次订阅或快照尚未完成时，仍可出现图中的清单/目录提示。建议下一次验证先捕获已有安全 startup 阶段日志，不先改冻结代码。

## 已确定事实

- 已实际查看 `target/test-tmp/plan08-normal-gui-3c3f7ed7-ae10-4c79-95d4-54de2420002b/hub-window.png`。React 业务界面已经渲染，图有“桌面服务”“独立模式”、空工具库、“服务未报告清单”和未提供持久目录偏好的提示；未见明确 offline 或事件订阅失败提示。不能从 PrintWindow 成功、1450ms 窗口出现推导健康首帧。
- reviewer 已记录精确 candidate app PID41200 / HWND7411436，随后核归属回收；WebView 子代自然退出，外部 IME 未操作。本诊断没有再次启动、点击或查询/操作进程。
- 本次正常 GUI 启动没有被 policy 拒绝；这与此前被拒的 Chrome 动作不同。此前拒绝仍不能绕过。
- 原 `launch-once.ps1` 未设置 `RedirectStandardOutput` / `RedirectStandardError`。PowerShell Transcript 和窗口截图不是 app stderr。缺少安全 startup 错误日志，不能写成“没有日志所以没有失败”。
- 元数据只读核对：本次 home 有 `desktop/webview`、隔离 AppData；fixture/profile 也存在。home 下 `data`、`run`、`tools`、`plugins` 均不存在。这是回收后的当前现场，不能证明历史上未尝试 spawn；没有读取 endpoint、配置原值、SQLite 或凭据。未递归遍历 WebView 缓存。

## 图中文字的真实来源

| 状态/文字 | 冻结源码路径 | 可证明与不能证明的事 |
| --- | --- | --- |
| 独立模式 | `web/hub/src/i18n.ts:14`，`App.tsx` 固定产品模式位置 | 表示无 Server 的独立产品模式，不是 offline 状态。 |
| 桌面服务 badge / 适配器 / 数据来源 | `App.tsx:750` effect，特别是 755–758；约 2000、2041–2063 的渲染分支 | `createHubDataProvider()` 只构造 `TauriHubProvider`；随后 providerMode 即 desktop。不能证明 snapshot 已到达或 daemon connected。 |
| 初始空列表 / 未报告清单 | `App.tsx:326` 初始化，333–355；2141–2155 | desktop 初始 snapshot.status 为 loading，缺 uiContributions/customUi；该 placeholder 也能触发未报告提示。当前真实新 native 快照则提供这些字段，空贡献应为 `[]`。图不能当作旧 daemon 的直接证据。 |
| 未提供持久目录偏好 | `App.tsx:649` 及目录提示分支 | 初始 capabilities 空数组也不满足 nativeDirectoryAvailable，不能据此证明 native 真不支持目录。 |
| loading / offline notice | `App.tsx:2086`、2104 | loading notice 看 providerMode，providerMode 提前 desktop 后即可消失；offline notice 要 snapshot.status 明确为 offline。 |

`snapshot-lifecycle.ts:54` 先 await ensureSubscription，再首次 refresh；`tauri-provider.ts:512` 订阅先 await Tauri event listen。此订阅阶段没有本地超时，若 Promise 未 settle，首次 `hub_ui_snapshot` 尚不会发出；快照 invoke 本身也没有本地超时。这是源码可达路径，不是本轮已观测的卡点。截图与“providerMode 已 desktop、snapshot 仍 loading”的状态相容，但未直接读取 renderer 状态，不能将相容当作实证。

已渲染的 React 界面与 desktop 模式说明相应 JS 分支已执行，并与 Tauri marker 可用相容；不证明 event listen、invoke key 校验、ACL、command 或 native snapshot 序列化已经成功。parser 若拒绝并正常进入 onSnapshotError，通常会显示 offline；本图不足以断言 parser 正在拒绝。

## native 初始化与 IPC 静态合同

`crates/hub-app/src/main.rs` 实际顺序：268 bridge.new → 277–281 WebviewWindowBuilder.build → 282 app.manage(bridge) → 283 install_tray → 285 spawn → 286 bridge.startup。窗口可见不等于已越过 manage/tray/spawn；build 内重入、早到 IPC、tray 前置失败/停留都是待定位的路径，当前没有证据选定其一。startup 失败在 297 输出 `桌面连接失败：{error}`，不是所有 setup 错误都一定经过该分支。

既有 `daemon.rs:18/33/42/99/131` 输出 begin、finished typed outcome、snapshot-changed、child-spawned、hello-ready。子 hubd stdout/stderr 被设为 null，父 app 仅保留受限 typed 失败信息，不能要求从现有记录恢复子进程原始错误。`snapshot.rs:78` 先 await catalog_summary，81 才打 `desktop.snapshot stage=read-start`；没有 read-start 不能反推 command 从未到达。

- 当前 Tauri 2.8.5 / runtime-wry 2.8.1，未配置 devUrl，也未启用 useHttpsScheme；Windows 名义 app origin 为 `http://tauri.localhost`，其它平台为 `tauri://localhost`。main authorize 与导航白名单、vendor script_scope 接受上述 origin。没有发现名义 origin 拼写不匹配，但实际 document URL/Source 尚未捕获。
- Tauri 的 marker、invoke 初始化、metadata、core/IPC 初始化均走 main-frame-only 脚本；vendor Windows patch 另加 top/origin guard，独立 `window.ipc` wrapper 也受 guard。`ipc-protocol.js` 将 invoke key 放在其 IIFE 内，fetch 加 key header，fallback postMessage 带同一 key。所读模板没有证明 guard 造成 key 跨脚本词法丢失。未读取任何运行时 key。
- Wry WebMessage 接收还检查 args.Source 可信且与 sender.Source 相同，失败直接丢弃；fetch IPC 检查 Origin。Tauri 之后仍有 key/ACL。源码审计无法证明本次实际 Source、Origin、key、ACL 结果；相同 URL 不是 frame 证明，8MiB 检查发生在 String 复制之后，UI 隔离门继续关闭。
- Tauri core.js 的 invoke 在 IPC 还未安装时排队并每 50ms 等待，无该等待的本地超时；这可解释“JS 已运行而 native Promise 未完成”的一种可能，不代表本轮已经证实。

## 隔离执行器与成功 headless producer 的差异

正常执行器直接运行 candidate/bin/hub-app.exe，工作目录为本次 fixture；HOME/HUB_HOME/USERPROFILE 指向 fixture/home，APPDATA/LOCALAPPDATA 为其隔离 AppData，TEMP/TMP 为 fixture/temp；WEBVIEW2_USER_DATA_FOLDER 指向 fixture/profile。移除了额外浏览器参数、浏览器可执行路径及 HUB_TOKEN/HUB_ENDPOINT/HUB_GITHUB_TOKEN，没有 CDP、注入、预热。main 又显式 data_directory 为 home/desktop/webview；两处目录存在不证明最终选用哪一个 profile。

main 262 取 current_exe 的相邻 hub.exe，故当前应使用 candidate 随附 CLI，不是 c04 默认启动器。原成功 producer 显式 bridge.new(测试 home, reviewer-target/debug/hub.exe)，直接调用 startup/snapshot，绕过窗口 build、tray、Tauri IPC、ACL 和 renderer。虽然其 CLI/runtime 与 candidate 字节一致，仍不能外推上述 GUI 路径通过。producer 仅隔离 HUB_HOME/TEMP/TMP 等，未复制此次全部 HOME/AppData 环境；此差异可作为排查变量，尚不能认定原因。source-clone 也不等于已安装工具，空工具库本身正常。

## 最小下一步验证建议（本订单未执行）

1. 经 Lead 下达下一次正常启动订单后，用全新 target fixture、同一 candidate 与精确隔离环境，直接正常启动一次；不预热 daemon、不使用 Chrome/CDP/注入。以 ProcessStartInfo 重定向 stdout/stderr，异步持续排空避免管道阻塞，限制捕获体积；日志留本次受控目录，对外只摘 stage/type/outcome/time/PID，不输出 token、endpoint、key、payload 或配置。记录精确 exe hash、PID、HWND及新鲜截图，完成后只管理本次拥有 Child 并 wait。
2. 首要缺失证据是 startup 是否进入以及 typed outcome：begin 能证明跨过 setup 的 spawn；child-spawned/hello-ready/finished 可分启动阶段。若这些完成但界面仍停留，重点转到 listen/首次 snapshot。read-start 能证明 snapshot 已越过 catalog_summary，反方向不成立。
3. 若安全 stderr 仍没有足够定位能力，再向 Lead 提出最小诊断候选，不直接改当前冻结代码：只加 setup 的 build/manage/tray/spawn 前后 marker、native command 入口/authorize typed 结果、前端 listen/snapshot 的开始/settle/错误类别。必须另行冻结身份；不记录 key/载荷/秘密、不注入运行页面、不把新增 marker 伪称本次已有证据。需要的是“native invoke 是否到达”和“JS Promise 是否 settle”的观测，不是再证明 React 能画出来。
4. 如果下一单允许视觉操作，使用该次实际截图识别控件位置，每步先核 PID/HWND 与前台窗口，再点击并重取图；不复用旧全局坐标。UIA 仅 Pane 不等于所有视觉原生操作不可做。本轮未点击。

## 身份与日志

native-final-index SHA256 仍为 `77C6DB2F5A06B0871C4B929416623C8893BA31CA0EC34EF3DE0DA20D9816C9A5`。本次 hash 核 269 baseline 路径全部匹配，另核 currentOnlyBuildConfiguration 2 项、postBuildHashes 265 项全部匹配；F16 freeze 62 项全部匹配。未更改业务/协议/配置/锁/vendor/前端/候选或原 manifest/final-receipt。

candidate hub-app `FE721AEF76B99FBE0482D9D786C0D9658B8B4C828447B3F830E001A3172B519C`；hub `826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED`；hubd `5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3`。原构建收据的 guiExecuted=false 是当时状态，未回写覆盖本次 reviewer 正常启动的独立历史。

完整只读输出均位于 `docs/plans/reports/logs/`：

- `plan08-normal-gui-diagnose-context-read.log`：原启动/观察/清理日志及正常执行器。
- `plan08-normal-gui-diagnose-critical-source.log`、`state-details.log`、`final-source-notes.log`、`home-startup.log`：状态和生产初始化顺序。后三者同样带 `plan08-normal-gui-diagnose-` 前缀。
- `plan08-normal-gui-diagnose-tauri-contract.log`、`tauri-js-read.log`、`remaining-contract.log`：精确缓存/patch/配置源码。后两者同样带该前缀。
- `plan08-normal-gui-diagnose-metadata-corrected.log`：固定目录元数据，未读内容。早期 `diagnose-metadata.log` 路径因脚本转义失真，其不存在结果无效，由 corrected 取代；没有据此改变现场。
- `plan08-normal-gui-diagnose-identity.log`、`freeze-verify.log`：完整 hash；后者同样带该前缀。早期 index-shape 日志对 null 调 GetType 的两处诊断错误已避开，不是产品失败。

本轮无 build/test/smoke/GUI/浏览器/网络动作，无新增 Child，无恢复/重启/清理操作。没有确定本次 runtime 根因，因此不建议依据静态怀疑贸然改冻结业务或 patch。

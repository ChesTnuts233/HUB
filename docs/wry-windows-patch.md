# Wry Windows 本地安全补丁

本补丁仅用于本仓库的 HUB 主壳，不是通用 Wry 行为升级，也不是 iframe 已通过安全验收的声明。公开自定义 UI 能力固定关闭，主 CSP 仍禁止 iframe，没有环境变量旁路。未运行被 policy 拒绝的 Chrome/WebView 动作。

## 来源与可复核差异

- 精确版本 Wry 0.53.5，完整复制自 target/cargo-home/registry/src/index.crates.io-1949cf8c6b5b557f/wry-0.53.5 到 vendor/wry-0.53.5；未改缓存、未下载或升级。
- 原 .crate 的 SHA256 与此前 Cargo.lock checksum 一致：728B7D4C8EC8D81CAB295E0B5B8A4C263C0D41A785FB8F8C4DF284E5411140A2。
- 原缓存 78 个文件、801328 字节逐文件复制后核验相同；原始路径/长度/完整 SHA256 见 plans/reports/logs/plan08-complete-backend-wry-upstream-files.json。LICENSE-APACHE、LICENSE-MIT、LICENSE.spdx、原构建文件/元数据均保留。
- 仅修改 src/webview2/mod.rs（Windows生产接线）、src/lib.rs（一行本地行为说明），新增 src/webview2/script_scope.rs。完整 diff 与最终逐文件 hash 另记同前缀 wry-minimal-frozen.patch/wry-vendor-frozen-files.json；没有扩大其它 crate vendoring。
- 根 Cargo.toml 的 patch.crates-io 仅替换精确 0.53.5，并将 vendor crate 排除为工作区成员。Cargo.lock 只移除该包 registry source/checksum，其余字节重建后与阶段6旧 hash407F6A4B...完全一致；验证见 wry-lock-diff.log。新锁 SHA256=8B19E71175C78F4CDC0086CFF1B4C6FFDD1138FD86CDA881CDB0466E96544B8F。

## 特权通路逐项审计

| 通路 | 本地处理 | 证据与限制 |
| --- | --- | --- |
| WebView2 document-created initialization_scripts | main_only=true 时同时要求 top===window 和精确可信 protocol/host：http:/tauri.localhost 或 tauri:/localhost；false 原字符串不变 | 修上游忽略标记的实际循环。只运行可信顶层；插件顶层、about/data/blob/srcdoc也不获初始化。Node虚拟机执行生产 helper 输出，不等于浏览器通过 |
| 独立 window.ipc bootstrap | 同一生产 helper 包裹，不能漏掉循环外注入 | 内建 chrome.webview 对象仍由平台提供，不能宣称不存在；存在不等于可获 Tauri key/权限 |
| 原生 WebMessageReceived | 浏览器 Source 必须是可信主 origin，且等于 sender 当前顶层地址，再读取消息；消息8MiB上限 | Source非renderer自报，但地址相等仍非 frameId 证明；同URL子frame的安全依赖无初始化key及不授予same-origin sandbox，仍须真实负例 |
| Tauri ipc 自定义协议 fetch | Wry 收集 body 前要求 Origin 是可信主 origin；自定义协议请求 body8MiB总上限 | Tauri仍必须核 invoke-key；不向插件提供该key。浏览器受控 Origin 不等于native frame句柄，不据此声称全部隔离 |
| Tauri invoke-key 与 core:event/ACL | 锁定Tauri所有 bootstrap/metadata/core/IPC/pattern/global脚本标main-only，经新循环受同一保护；原生on_message仍核key；不靠自定义两个命令的authorize覆盖core:event | 当前无全frame特权脚本；以后引入 initialization_script_for_all_frames 必须重新审计。自定义scheme会被视Local，单独ACL不构成隔离。Tracing日志路径不得启用或暴露key |
| 原生 ExecuteScript/事件eval | WebView2顶层执行；主导航白名单限制为可信应用origin | 主壳 on_navigation 拒外部/插件/about/data/blob/srcdoc、重定向目标，on_new_window 明确Deny。真实重定向/初始空页/语言偏好/close-hide须另验 |

补丁特意不是“只加一个 top guard”。包内主frame脚本现在是 if 块，可能改变顶层 let/const 的跨脚本词法可见性和顶层 strict 指令作用；当前Tauri用 window 属性接线，仍需真实主应用冷启动/事件回归。普通显式非main-only脚本保持原字节和行为，不把这个选项当插件可用的特权接口。

## 独立 context origin 与资源

Windows entryUrl 改为 http://hub-ui.<contextUUID>.localhost/<entry>；native 协议等价地址 hub-ui://<contextUUID>.localhost/<entry>。Wry 的协议过滤是 http://hub-ui.*，revert_uri_work_around 只将前缀还原，保留 UUID host；不是虚构每个context注册新scheme。两个有效context有不同HTTP origin；旧共享host+UUID路径明确拒绝。

资源仍仅映射到有效context的可信安装根，拒外链/穿越/reparse/错误MIME。响应不发 Access-Control-Allow-Origin，使用 CORP same-origin、nosniff/no-store，CSP 限制 self 子资源/connect none/frame none；frame-ancestors 只接受可信主站，禁止把B嵌入A再借主站祖先放行。iframe必须无allow-same-origin，仅allow-scripts。

这些是待实测的严格候选策略，不能当已完成浏览器授权。尤其不带allow-same-origin的sandbox具有opaque origin，CORP same-origin可能连合法自带JS/CSS也阻断；必须先验证正常资源加载，再验证已知有效A/B间读取拒绝，不能以所有资源都加载失败当隔离通过，也不能为跑通改CORP为宽松并宣称无风险。handler只有WebView label/URI，仍没有请求发起frameId。

父页必须为每次导航创建代际并独占MessagePort；native binding（包括nonce/session/version）仅留可信父页，握手使用独立channelNonce。任何后续load/navigation停转发、关闭旧port、调用unmount；不得在同iframe导航后自动重新授权。A自导航到已知B文档时原A执行上下文会被替换，但仅靠SOP不能证明B永不短暂显示；真实测试必须核旧port/pending失效且没有B权限，并确认是否需要更强的预导航native frame证明。当前不声称此生命周期已实现。

## 合规执行条件建立后的真实测试（均待验）

1. 主应用首次冷启动、语言偏好/事件/close-hide正常；合法main-only脚本执行，普通非main-only脚本按声明执行。
2. iframe自带JS/CSS/字体/图片正常，MessagePort握手成功；没有Tauri internals/key、window.ipc；直接chrome.webview及ipc fetch均不能执行自定义命令或core:event。
3. 顶层导航到有效插件文档、外部、about:blank/srcdoc/data/blob、可信URL重定向至不可信、window.open：初始化与原生权限拒绝，合法主站资源不受误伤。
4. 同时挂载两个已知有效context A/B：A fetch B、经典script/module、style/img/font、B嵌套iframe、外层自导航到B、srcdoc/data/blob中转；不能只试错UUID。合法A资源仍须成功，拒绝不是“全站坏了”。
5. A冒用B binding/nonce/port、重放旧代、导航后迟到result、卸载/升级/停用/session断连：pending有界失败，无副作用自动重试；unmount ack与closed/permit区别保持。
6. 超大/无key/错误Origin IPC及资源并发边界；排空后其它frame可继续；最终退出真实等待清退。

若现有API与浏览器策略无法同时满足合法资源与可靠frame归属，不能开启功能。替代方案是独立无Tauri IPC的不可信WebView/native frame生命周期管理；它会替换当前MessagePort跨同WebView方案，需要明确重新设计channel和native资源授权，不得悄悄降级安全标准。

## 升级复核点

升级Wry/Tauri/WebView2时重核全部脚本注入入口、for_main_frame_only实际Windows行为、raw IPC、Source/Origin处理、invoke-key和Local ACL、协议host改写、frame导航/新窗、opaque sandbox与CORP/CSP相容性。不得把本地patch自动套新版本或以依赖单元测试替代上述真实浏览器矩阵。

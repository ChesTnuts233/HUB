# HUB 桌面界面与浏览器预览

实际前端栈为 React + TypeScript + Vite，浏览器使用明确标记的样例适配器；Tauri WebView 只通过受控 IPC 选择桌面适配器。浏览器示例不会启动 hubd、安装工具、保存桌面设置或回退成真实数据。

## 启动与构建

仓库当前要求 Node.js 22.14.0 与 pnpm 9.15.5。

```powershell
corepack pnpm --filter @hub/desktop-ui dev
corepack pnpm --filter @hub/desktop-ui build
corepack pnpm --filter @hub/desktop-ui preview
```

dev/preview 仅监听 `127.0.0.1:4173`，端口被占用时退出。构建产物写入 `web/hub/dist`；native 嵌入和真实 WebView 验收必须引用同一冻结资产 hash，具体证据见 `docs/plans/reports/08.md` 及 `docs/plans/reports/logs/plan08-complete-frontend-*`。

## 数据与能力

- `src/data/tauri-provider.ts` 只经 `hub_ui_snapshot`、`hub_ui_execute({request})`、`hub-ui-event` 访问桌面。UI 按快照的 `settings.capabilities` / `installSources` 启用操作；错误、离线和未知状态保留为失败或未知，不伪造成功。
- 真实 `settings.update` 仅提交 `logLevel` 与 `idleTimeoutMs` 白名单字段，解析即时 `settings-updated` 回执，不生成 operation ID；UI 分开显示持久配置值和运行中的日志级别，并按 native 的 `restartRequired` 提示正常重启对应后台服务。语言/主题仍是独立 WebView 本地显示偏好。
- 工具目录的 pin/order/hidden 是 `hub-catalog-preferences-v1` 本地显示偏好，不改 DataProvider 权限、安装状态或团队策略；隐藏项可在“已隐藏工具”视图恢复。
- `tool.start`、`tool.open-folder`、凭据写入、系统自启、正常退出确认、插件贡献设置等按各自 capability 控制；自定义 UI 的三种 contribution placement 从可信 snapshot 显示，但在 UI capability 未广告且隔离未验前保持禁用，不以列表数据推断可挂载。
- `@hub/ui` 共用组件与 `SchemaForm` 位于 `web/ui`。SchemaForm 当前本地阻止 required、数值边界、enum、pattern、JSON 形状和已支持的嵌套输入错误；它不是完整 JSON Schema 标准实现。

## 主题、语言与本地数据

浅色/深色使用 `data-theme` 与 `web/ui/src/tokens.css`。中英文界面复制文案来自 `src/i18n.ts`；工具真实名称、描述和发布者名称按数据源显示。显示偏好及目录显示偏好仅存在本机 WebView localStorage；它们不修改 daemon 配置，也不存放凭据或工具输出。

## 验收边界

构建、Node 组件测试和 adapter 测试不能代替真实 WebView 按钮/输入、托盘/退出、系统凭据/自启、隔离 iframe 安全或公网 GitHub 验收。Plan08 当前详细缺口按原条款记录于后端维护的 `docs/plans/08-completion.md`；本包只更新自身实现说明和 `docs/plans/reports/08.md` 阶段记录。

## 自定义 UI 桥（默认关闭）

`UiContributionHost` 与 `UiContributionBridge` 按 `docs/desktop-api.md` 阶段 6/7/16 的桌面公开 `ui.mount`、`ui.request`、`ui.unmount` 合同实现。App 从 snapshot 展示 panel/menu/tool_action 三种禁用入口；host 只有在 desktop provider 同时明确提供这三项 capability 时才挂载，浏览器 demo 永远关闭。当前 native capability gate 仍关闭，Host 不挂入 App，代码接线不表示 iframe 可用。

父页本地握手消息为：

- parent → frame window：`{channel:"hub.plugin.ui",version:1,type:"hub.ui.challenge",challenge}`；仅 `tool_action` 可附加 `toolId`，其值由父页从已验证的 native mount receipt `toolContext.toolId` 读取，纯用于 frame 界面显示。`panel`/`menu` 不带此字段。
- frame → parent window：`{channel:"hub.plugin.ui",version:1,type:"hub.ui.ready",challenge}`。父页要求 `event.source` 是本 iframe 的 `contentWindow`，opaque sandbox 的 `event.origin` 必须为 `"null"`，且 challenge 与当前导航代际一致。
- parent → frame window（转移唯一 MessagePort）：`{channel:"hub.plugin.ui",version:1,type:"hub.ui.connect",challenge}`；frame → port：`{channel:"hub.plugin.ui",version:1,nonce:challenge,type:"hub.ui.port-ready"}`。
- frame → port request：`{channel:"hub.plugin.ui",version:1,nonce:challenge,id,method,params}`；parent → port result/error/feedback 使用 `hub.ui.result`、`hub.ui.error`、`hub.ui.feedback`。本地 challenge 不等于 native `binding.nonce`。native binding 仅由父页闭包用于 IPC，不进入 frame window 或 MessagePort。

`toolId` 是显示提示，不构成授权：它不用于选择或替换 native binding、owner、tool context/version，也不被桥接器注入到 frame 的 RPC 参数。RPC 仍用父页闭包中的完整 native binding 提交；插件不能靠自行发送另一个 `toolId` 改变当前 action 的 native 上下文。此握手目前仅由生产桥类的 Node `MessageChannel` 测试验证，Host 未挂入 App，真实 iframe/WebView 不可用且未验。

每个 host 只接一条 port；未知字段、重放 ID、非 JSON、大消息、超出 8 个普通在途/10 个含 cancel 在途、速率与反馈预算会拒绝或关闭桥。 `tool.invoke` 仅允许 native `allowedCapabilities`，`call.cancel` 仅限本桥 feedback 曾确认的 invocation。导航、owner/session/provider 变更、撤权都会关闭旧 port；unmount 失败经 `onUnmountFailure` 保留给父页处理。opaque origin 只与准确的 `WindowProxy`、本次 challenge 和生命周期代际组合使用，不接受通配 `null` 来源。

阶段 6 Node tests 使用生产 bridge、Node `MessageChannel` 和 fake/deferred native adapter；它们验证协议/限额/撤销逻辑，不是浏览器 iframe、Wry 注入隔离、两个有效 context 资源互隔或真实 WebView 验收。主 CSP 仍为 `frame-src 'none'`，没有启用 UI caller。

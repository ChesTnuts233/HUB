# 界面插件接口约定

本文定义 HUB 界面装配插件视图时的边界。原生发行/传输/资源管理底层已实施并有headless证据；公开iframe启用门仍固定关闭，本规范不是已启用的运行时能力。各阶段状态以本文末节及desktop-api.md为准。

## 清单声明

工具在 `hub.tool.toml`、插件在 `hub.plugin.toml` 的 `ui` 列表中声明相对包根目录的入口。入口必须通过 `hub-protocol` 清单校验，不能以绝对路径或 `..` 跳出包。两类清单均支持显式 `requires`；缺省为空不会获权，工具自己的 `provides` 与插件的扩展点实现也不能互相冒充。

```toml
entry = "plugin-host.py"

[plugin]
id = "com.example.dashboard"
name = "Example dashboard"
version = "1.0.0"

[[implements]]
extension = "ui"
id = "dashboard"

[[ui]]
kind = "panel"
id = "dashboard.main"
title = "Dashboard"
entry = "ui/index.html"

[[requires]]
capability = "com.example.metrics.read"
version = "^1.0"
```

`kind` 的具体可用值由宿主版本定义；未知值应显示可读的兼容性错误，而非加载任意内容。

## 隔离与消息安全

- 每个贡献入口使用独立 iframe，sandbox 至少启用 `allow-scripts`，不授予 `allow-same-origin`、顶层导航、弹窗或下载权限。
- iframe 只能通过结构化 `postMessage` 调用宿主暴露的方法；不得注入 Tauri API、原生 IPC、访问令牌或文件系统路径。
- 每次挂载生成随机 nonce；双方消息需校验 `source`、nonce、版本和 schema。插件卸载时撤销该 iframe 的全部 pending request 和能力授权。
- 宿主只接受明确列出的只读能力和最小化动作请求；所有写操作仍经 HUB 权限与核心 API 校验。未知方法、超长消息、错误 schema 和过期 nonce 均拒绝。
- 不应把 `postMessage` 的 `origin` 校验当作唯一边界：插件内容来自本地包时可能是 opaque origin；必须校验 `event.source` 与不可预测 nonce。

## 消息形状

插件到宿主：

```json
{"channel":"hub.plugin.ui","version":1,"nonce":"per-port-channel-nonce","id":"10f30121-9076-4c01-b0c7-340d0040bc18","method":"catalog.list","params":{}}
```

宿主回包：

```json
{"channel":"hub.plugin.ui","version":1,"nonce":"per-port-channel-nonce","id":"10f30121-9076-4c01-b0c7-340d0040bc18","result":{"items":[]}}
```

插件只可调用宿主广告给该插件的 capability 列表；不允许插件自行指定任意 JSON-RPC 方法名。响应必须与请求 `id` 匹配，错误使用 `{"code":string,"message":string}`。

## 当前实现状态

两类清单的 `ui` / `requires`、Rust JSONSchema及两种SDK生成类型已同步；新增空字段省略序列化，旧签名包安装及签名字节兼容回归已过。core公开Rust宿主构造器建立独立受限caller，实际走既有Schema/权限/审计和有界反馈；阶段4指定10项已独立接收，范围含管理/data/注册拒绝、跨frame取消及scope过滤，不是WebView验收。阶段5已接hubd可信management发行/撤销端点，普通连接不能自行选择caller或scope；精确snake_case字段、错误与预算见唯一桌面合同的阶段5私有合同。发行结果含native专用单次凭据，绝不能向iframe透传。

阶段6已接native UiManager/UUID transport、公开Operation解码与异步hub-ui资源handler；精确实施合同见desktop-api.md的阶段6（取代早期扁平字段提案）。父页iframe loader/MessagePort/导航代际尚未接线。主CSP仍禁止iframe，ui.mount/ui.request固定unavailable，snapshot不广告；本节不是已启用能力。

Windows安全资源函数继续逐级持有防替换句柄并拒绝reparse/junction、编码穿越、ADS/设备名和包外路径。阶段6scheme handler只调用该生产函数，并在读前后复核current/清单；其它平台仍fail-closed，openat与真实平台回归待做。CSP/MIME/HEAD/403/无缓存头属于实现，不代替真实WebView隔离。

阶段5插件owner运行清单绑定P2已独立定向关闭，详见review-plan08-full.md对应结论；真实plugin/tool脚本和4项Rust通过。发行继续绑定真实运行descriptor/规范根/版本/session及DB/磁盘一致性，同版本权限改变也拒绝，正式停用/重载才接受新身份。不能把这项关闭扩大成iframe安全通过。

私有unmount的空ack只说明已请求撤销；必须等真实EOF/closed才算连接闭合，permit清退证据另用同并发上限新调用核验。后续native退出须显式等待有界清退，不把ack当await完成。

真实hubd回归现已验证：可信发行、真实provider的Schema校验与两progress/一log、独立凭据不可冒充bootstrap、UI禁管理/data、跨frame撤销拒绝、unmount后socket关闭及同concurrency=1 provider恢复、父management断开撤权。只保证progress自身源顺序及反馈闭合先于terminal，不保证跨progress/log全局FIFO；超大result/describe可能关闭该frame连接而非返回typed output错误，后续native须有界终结该context全部pending且不自动重发。nonce、frame导航、MessagePort及真实Tauri ACL负例仍待桌面接线。

阶段6headless证据：真实hubd/provider管理器回归已覆盖nonce/frame/session/version/context错配、重放、权限/Schema、资源穿越、反馈、unmount本地pending终结、旧资源拒绝及同并发provider恢复。真实TCP另验超大输出断线使全部pending失败而其它frame存活、总期限超时不重发和格式错误hello。所有动态只在target隔离，未运行浏览器。

Windows隔离仍有已确认源码阻断：锁定Wry0.53.5在Windows忽略for_main_frame_only标记；Tauri虽标记主frame初始化，实际子frame仍可能得到注入。当前窗口label/URL鉴权不是frame来源证明，custom scheme被视Local也不是安全边界。因此保持禁用，必须补可审主frame-only注入/IPC修复并在合规执行条件下跑真实WebView负例。Chrome启动的既有policy拒绝不得换驱动/工具绕过。

后续阶段7已通过仓库内精确Wry0.53.5补丁的开发/独立headless门禁，取代上段“尚未补源码”的当时状态；原缓存未改。补丁与独立context origin的实现/限制见wry-windows-patch.md。补丁编译通过仍非真实WebView隔离通过：Source同URL不代表frame身份，8MiB检查在复制String之后，opaque sandbox+CORP对合法JS/CSS的相容性及两个有效context的资源/IPC/导航/port代际都待真实执行条件。没有重试被拒浏览器动作。

### 阶段9：父页可用的可信面板描述，启用门继续关闭

snapshot.uiContributions已实接可信hubd的只读ui_panel_descriptors。每项只有owner{kind,id}、ownerVersion、contributionId、kind="panel"、title、mountable=false、disabledReason="isolation-pending"；没有entryURL/路径/凭据/nonce。插件必须与实际启用运行的完整descriptor/root/version/session及DB登记一致；磁盘改version或同version requires不能借旧运行身份生成新描述。工具必须DB current与daemon实际装配版本一致，安装清单校验通过。预算和异常语义只以desktop-api.md的唯一完整合同为准。

描述不是授权，也不保证入口文件/资源/浏览器可用；前端只可显示禁用态贡献入口，不因列表非空而挂载frame。ui.mount/ui.request仍固定unavailable、CSP仍frame-src none，无env旁路。后续启用后也必须重新发行/核验owner和frame代际；native binding与iframe channelNonce分离，不能把本列表当长期凭证或把私有管理合同转iframe。menu/tool_action和贡献Schema设置仍是后续工作，不能以panel列表代完整原08插件功能。

阶段7：仓库内精确Wry0.53.5 patch修init循环、独立raw IPC bootstrap和可信主origin保护，主窗导航白名单/新窗拒绝已接。每context独立entryUrl host，旧共享origin拒绝；精确合同以desktop-api阶段7为准。binding.nonce/session/version只在父页，iframe消息nonce是另生成channelNonce。完整来源/最小diff/限制见wry-windows-patch.md。Node虚拟机仅证明生产helper输出行为，不代表真实WebView隔离；无同源sandbox与CORP正常资源兼容、两个有效context跨读/嵌套/自导航仍待验，handler无frameId，启用门保持关闭。

### 普通插件设置声明（阶段11）

插件可增加以下包内声明；不声明时完全保持旧清单序列化与启动环境兼容。每项是单独命名空间，不可复用其它插件的设置：

```toml
[[settings]]
id = "display"
title = "显示选项"
schema = "settings/display.json"
```

包内 Schema 示例：

```json
{"type":"object","additionalProperties":false,"required":["compact"],"properties":{"compact":{"type":"boolean","default":false}}}
```

Schema 和普通值由可信主界面显式 plugin.settings.get/set 读写，不给不可信 iframe 额外方法。Schema/值只留显式表单内存，不写 localStorage 或日志；密码/令牌必须走系统凭据入口，writeOnly/password/x-hub-sensitive/readOnly 声明会被普通设置拒绝。default 不会由native隐式填入：首次启用前应显式保存满足 required 的完整值。精确字段/预算/错误/事务与退出语义统一见 desktop-api.md 阶段11，不在本文件维护第二套接口。

正式启用时，宿主将全部可信贡献的已校验普通值以 HUB_PLUGIN_SETTINGS 环境变量提供给该插件 Child，例如 {"display":{"compact":false}}。插件可在启动时解析此 JSON；保存不会热改正在运行的进程。主界面据 restartRequired 提示显式停用再启用，之后新Child才读取新值；旧无 settings 插件不注入该变量，且主动移除可能继承的同名变量。保存值独立持久化，不经工具通用KV，插件升级后旧值不被静默丢弃，Schema失配通过显式get呈现。SDK生命周期运行时不变。

阶段11已有真实daemon/原生Operation/SQLite/插件Child的开发回归，不代表设置GUI、macOS或iframe启用已验。描述列表与设置接口都不能解除ui.mount/ui.request固定禁用门；原menu/tool_action贡献仍在后续范围。

阶段11随后已由独立reviewer接收普通配置原生生产链限定范围，真实middleware与SQLite锁下IPC/exit通过；深度/节点/16KiB临界负载、无声明时env_remove仅有静态证据，不虚构成动态通过。

阶段12已将macOS安全资源适配接入生产read_package_file，更新早期“非Windows一律fail-closed”的状态：Mac逐级openat/O_NOFOLLOW保留目录FD，核文件及目录链设备/inode身份，重复读取原字节并检测mtime/ctime/size变化，静态错误不泄露路径。只新增已缓存锁定rustix1.1.6的macOS直接边，无下载/升级。Mac私有描述/发行与普通设置使用该适配；公开iframe安全门仍固定关闭，其它未支持OS仍fail-closed。实际Mac编译/测试/GUI尚无本轮receipt，Windows格式检查不代替Mac运行；POSIX变化检测也不是强制文件冻结。精确限制统一见desktop-api.md阶段12。

### 阶段16：panel、menu、tool_action共用同一受限宿主

本阶段覆盖早期“menu/tool_action尚未接宿主”的代码状态。三种清单项均只有entry页面，没有shell/FS或任意宿主命令。panel用于面板位置，menu用于可信主界面扩展菜单，tool_action用于工具详情/上下文入口；三者复用实际UiManager、可信hubd发行、资源检查与独立caller，类型只决定入口位置，不提升权限。旧panel请求省略新增字段仍兼容，旧清单签名字节不变。

snapshot.uiContributions现在给出真实kind、placement及eligibleToolIds，仍全为mountable:false。插件描述须实际运行完整manifest身份一致；工具描述须DB current与daemon装配一致。工具action只绑定自身；插件action只允许可信requires中明确且已实际装配的目标，缺省空/星号不生成目标。新挂载匹配contributionId+kind+ownerVersion，action另绑定选中工具current版本；旧owner/目标升级、禁用、卸载或运行代际漂移继续撤权，不接受iframe自报权限。精确字段/预算/错误/兼容回退以desktop-api.md阶段16为唯一合同。

可信父页保留binding与工具上下文版本；本阶段没有新增iframe方法或把本地管理凭据交给插件，也没有新增frame握手字段。页面若需获知选中工具，仅信息性toolId握手需另与前端协调，不从不可信回包推导授权。前端菜单/上下文入口渲染与真实WebView另验；生产headless挂载/调用不能代替安全启用验收。公开ui.mount/request仍固定unavailable，CSP frame-src none，无env旁路；Chrome启动policy拒绝不换工具重试，opaque合法资源、双有效frame跨读/IPC/导航与port代际仍待实证。

# 桌面原生接口（Plan08补全）

保留三入口 hub_ui_snapshot、hub_ui_execute({request})、hub-ui-event，仅可信main本地页面可调用。以下区分已实现与待接线：未实现操作不列settings.capabilities。原UUID v4、事务/调用终态、有界日志、session/sequence/取消规则继续有效。

## 本批已实现：底层设置

~~~json
{"type":"settings.update","settings":{"logLevel":"debug","idleTimeoutMs":900000}}
~~~

两字段可单独给，至少一个。logLevel为trace/debug/info/warn/error/off，idleTimeoutMs为1..86400000整数。未知键、路径、令牌、语言主题不进入此接口。保持其它config.toml配置值，锁冲突/格式错误/写入失败返回脱敏storage_error，不截断旧配置。

~~~json
{"kind":"settings-updated","settings":{"logLevel":"debug","idleTimeoutMs":900000},"restartRequired":true}
~~~

即时回执，不伪造accepted/UUID。成功一次snapshot.changed，后台不隐式重启。restartRequired=true表示下次启动配置，须正常重启对应HUB_HOME后台装配，reused需其所有者处理，不证明运行配置。快照settings.configuredLogLevel/idleTimeoutMs是持久值；旧settings.logLevel仍为实际运行查询值（offline为unknown），不可互换。坏配置只给settingsError，不伪造默认已保存。

## 本批已实现：启动、目录与退出请求

| operation | 请求字段 | 实际回执与行为 |
| --- | --- | --- |
| tool.start | operationId（小写UUID v4）,toolId | accepted→terminal；DataProvider当前目录/清单一致后经hub.admin.tool.start，仅等待runtime真实注册，不调用业务能力。15秒启动预算；已有真实会话复用；未连接attached明确失败，不伪启动。新daemon status提供management_capabilities；旧reused daemon未广告该方法时snapshot不列tool.start |
| tool.open-folder | toolId | 即时kind=folder-open-requested,toolId,version；从已装current解析包目录，逐级拒链接/重解析点、核清单身份，只请求Windows Explorer或macOS open。不是任意path/command，也不承诺OS窗口已显示；不支持平台不广告 |
| app.request-exit | 无 | 即时kind=exit-confirmation,ownership,canStop；同序号流事件app.exit-requested含ownership/canStop。只请求确认，不停止/退出。托盘退出先恢复主窗再发该请求，主界面出口用同操作 |
| app.exit | stopOwned:boolean | 等待本壳任务完成，再允许退出。false不停止daemon；true重新核owned PID/token/port并实际stop/wait，reused拒绝且不退出。成功kind=exit-ready,stopOwned，Tauri主壳随后exit；不是accepted，不登记假操作 |

前端确认三选一为“仅退出界面/停止本实例服务并退出/取消”，reused停服务不可用并说明owner；取消只关确认，不需native退出命令。确认UI尚由前端接线，原生事件实现不等于真实询问界面已验。普通close继续隐藏。退出等待期间阻止新写操作，仍允许取消/日志/只读；95秒drain加事务/连接/停止预算，前端该请求应给足150秒或明确显示仍等待，不因短RPC超时宣称已退出。失败或native Future被撤销会释放退出屏障，可重试，不杀任务冒充退出。取消设置IPC也不能提前释放其文件写入锁或绕过退出等待。

以上为源码实现，尚未构建新桌面候选或验收真实按钮/托盘。现用户c04 app/daemon运行中，本阶段仅编译检查，不覆盖或停止它们。旧7AF3不包含新实现。

## 本批已实现：自启动与凭据

| operation | 严格请求字段 | 即时回执 |
| --- | --- | --- |
| autostart.get | 无 | {kind:"autostart-status",enabled:boolean,available:true} |
| autostart.set | enabled:boolean | 同上；只在实际写入并重新读取核对后成功，失败尝试恢复原项，无法确认回滚则明确storage_error |
| credential.status | repository:不含凭据的https://github.com/owner/repo | {kind:"credential-status",present:boolean} |
| credential.save | repository同上，token:string | 同上；写系统安全存储后精确核对，绝不回显secret/长度/前后缀 |
| credential.remove | repository同上 | 同上；删除后核对不存在 |

均非accepted，不需要UUID，也不加入操作台账。未知字段拒绝。Windows/macOS才列这些能力；不支持平台不广告。OS失败沿用BridgeError的storage_error/permission/unavailable；本地事务等候最多5秒后conflict。自启OS阶段10秒、凭据OS阶段30秒后返回timeout，结果待明确查询，不能当作取消或自动重试；底层实际系统操作结束前仍持有退出写屏障。前端建议分别20秒/40秒IPC预算，并在失败后允许显式状态查询。

自启仅显式操作查询/改动系统项；snapshot不触注册表/LaunchAgents。Windows使用当前用户Run，macOS使用用户LaunchAgents，按当前程序路径+HUB_HOME区分自己的项；每次核完整命令/内容，异主或被修改的同名项permission，不覆盖/删除。用户关闭只影响后续登录启动，不停止当前应用/daemon。注册命令携带--hub-home绝对目录，支持空格/中文，Windows遵循参数引号规则且超过Run的260 UTF-16字符限额拒绝；macOS使用plist参数数组和XML转义，不经shell。仅自启真实状态改变成功后一次snapshot.changed失效；事件并不证明已完成OS登录启动。

桌面启动支持hub-app --hub-home <绝对目录>，未给参数仍按原HUB_HOME/default解析；不修改用户/进程环境。该目录也用于相邻CLI的子进程和WebViewprofile，开机后不会丢失对应安装工具/偏好。不接受额外命令/相对目录。

凭据scope保持07现有服务com.hub.github、account=https://api.github.com/repos/owner/repo（去.git），不另造普通配置token。仅显式请求访问Credential Manager/Keychain；snapshot不读、写入不触台账/事件/普通配置/来源元数据。token为1..16384 ASCII可见字节，禁止空白/控制字符，Debug已脱敏；provider原始错误不穿透。自动测试只注入内存provider，尚未访问本机用户系统凭据或开机项；替身不是OS实测。

GitHub InstallSource增加可选authMode:"auto"|"anonymous"，缺省auto保持07显式>环境>系统顺序。anonymous在来源构造阶段跳过环境读取、从不查询系统存储/附加认证头，也忽略显式token；桌面CLI子进程额外移除HUB_GITHUB_TOKEN。来源只持久化非secret的authMode，升级继承它；旧来源无此字段按auto。CLI的子进程配置HUB_GITHUB_AUTH_MODE仅auto/anonymous，不支持值在来源创建前失败；未设置时兼容auto。

以上为源码与替身/loopback开发回归范围，不代表新桌面候选、真实开机登录、OS安全存储或公网GitHub已经验收。

## 本批已实现：DataProvider 个人目录

严格请求：`{type:"directory.get"}`；`{type:"directory.set-preferences",toolId,pinned?,order?,visible?}`。set 至少给一个字段；bool 只收布尔值，order 只收 0..1000000 整数，null/未知键/路径/secret 拒绝，toolId 沿用 strict ID。只允许更改当前已安装成员，卸载成员不能新写偏好。两个方法均即时回执，无 operationId/accepted，不启动 daemon、不访问 OS store。

get 返回 `{kind:"directory",items:DirectoryEntry[]}`；set 成功返回 `{kind:"directory-updated",toolId,items:DirectoryEntry[]}`。每项为 `{toolId,version,artifactHash:string|null,preference:{pinned:boolean,order:number,visible:boolean}}`。DataProvider 按 pinned=true 优先、order 升序、toolId 稳定排序；默认 false/0/true。隐藏项仍包含，以便管理页恢复；可见性只影响显示，不改变安装或调用权限。UI 应按提供的顺序及 visible 呈现，不重做排序策略。snapshot.tools 同样采用 provider 顺序，新增每项 preference 字段，旧字段不删除。

增量更新在 SQLite IMMEDIATE 事务内合并，缺省保留，失败不写半份；卸载/重装同一 ID 保留既有选择。独立表不接受普通 data.set 或 config/ 写入；已有 KV、安装历史、签名和 schema 3 不变，老版本忽略附加表。最多保留10000条偏好、目录返回预算10000项，超限明确失败，不返回截断的“完整目录”。DataProvider 普通只读 query 的 kind="desktop-directory" 可取同视图；原 kind="directory" 安装历史格式保持兼容。

set 的真实阻塞写任务持有退出/事务屏障直到结束；IPC Future 被撤销不表示写入取消，不应自动重复。提交成功且写屏障释放后一次 snapshot.changed，仅表示失效；get 不发事件。错误 code：invalid_input、not_found、conflict（写事务忙/已开始退出）、storage_error（含容量/数据库失败，原始 SQLite 错误不回显）。能力仅新增 directory.get、directory.set-preferences；不宣称 installable catalog、版本发现或贡献设置已经完成。旧 localStorage 偏好不会原生主动读取/删除；前端接线可显式迁移用户选择，不能静默以默认值覆盖已有 native 选择。

本批尚未形成新 desktop 候选；headless 原生与 DataProvider 验证和真实 GUI 按钮/跨 PID 证据分列。

## 本批已实现：可信面板贡献描述（仍禁止挂载）

本节为阶段9的旧panel形状；当前完整贡献列表及挂载增量以末尾阶段16为准，旧panel兼容读取保留。

snapshot 新增顶层 `uiContributions`，每项精确为：

~~~json
{"owner":{"kind":"tool","id":"com.example.tool"},"ownerVersion":"1.0.0","contributionId":"main","kind":"panel","title":"工具面板","mountable":false,"disabledReason":"isolation-pending"}
~~~

plugin 使用同形 owner.kind="plugin"。title 是声明的文本，不得作为 HTML 插入。没有 entryUrl/包根/资源路径/context/nonce/channelNonce/host/port/callerId/token。它只回答“可信当前装配身份声明了哪个panel”，不证明入口文件存在、合法子资源能加载或真实WebView隔离可用。menu/tool_action 不在本批面板列表，后续原范围继续跟踪。旧 daemon 没有此字段时兼容为空；offline为空，事务中的 reconciling 快照仍保留其旧revision，不能把缓存当新增授权。

来源是既有可信管理通道的 hub.admin.status；只读 ui_panel_descriptors 及 ui_panel_descriptors_error 是 Rust/Schema 唯一协议。工具必须当前DB版本与本daemon装配版本一致，并安全读取/校验该已装清单；插件必须实际启用/运行、DB登记路径/版本与运行根/版本一致，磁盘完整descriptor与真实宿主运行descriptor一致。复用既有UiSessions发行的owner身份前提，读前后再次核清单/版本/运行session；同版本requires改动也移除插件声明，不从新磁盘内容冒充旧运行身份。此读取不发行lease、不拉起工具/插件、不修改期望配置。它不是iframe可调用的管理方法。

读取预算：最多256个owner、每owner最多64条贡献、版本128字节、标题512字节、合计256条面板。非严格/重复贡献ID、无效或过期owner不广告。整体目录/预算错误时不影响其它status字段，native `settings.customUi.contributionsError` 返回静态 "unavailable"（正常或旧daemon为null）。当前安全包读取仅Windows实接，其它平台主动返回unavailable；旧daemon为空也不证明已确认没有面板，不从本地任意路径补猜。

没有新增公开capability或mount启用条件。ui.mount/ui.request仍固定unavailable，snapshot.settings.customUi.enabled=false，主CSP frame-src none，无env旁路。父页可据此接禁用入口/后续可信owner+contribution选择；不得因列表非空而创建iframe/调用mount或绕过真实WebView门。未来实际mount仍重新发行、核owner与frame代际，描述不是长期凭证。没有新增后台poll或“读快照即刷新/启动”的自驱事件。

来源发现的Rust库模块source_discovery已接mod，复用Source::list并按匹配toolId的真实清单版本报告候选、无候选latestVersion=null；不把release tag当工具版本，构建元数据不表示新发布优先级。此处仅是Rust底座，不是tool.check-update桌面能力；发现不能替代安装时的签名/依赖校验，异步等候30秒也不声称可中断卡死OS文件读取。当前开发负例/正例范围另见完成矩阵。

## 待后续实现的最小扩展（尚未广告能力）

| operation | 请求字段 | 结果/事件/边界 |
| --- | --- | --- |
| tool.check-update | operationId,toolId | 显式来源检查、有界节流；latest未知null，真发现才卡片/托盘提示 |
| plugin.settings.get/set | pluginId；set另values object | 贡献声明Schema/命名空间；合法持久化/未知键拒绝，和daemon设置/凭据分离 |

以上后续名字/字段已由Lead协调为目标合同，但不把表格当运行实现。

## 自定义UI底座已实现，桌面运行链仍未启用

ToolManifest.ui和PluginManifest.requires现已实施，缺省为空；新增空字段省略序列化，保持旧Tool/Plugin完整JSON golden字节。原PluginManifest.ui的旧序列化行为不变。Rust生成Schema及Python/TypeScript生成类型已同步；CAS旧签名包实际安装后描述符的signing_bytes与Ed25519签名再次校验回归已过。显式非空UI仍需原包内路径校验，requires保留原SemVer校验，不以星号授全权。

core公开Rust宿主构造器PeerDefinition::restricted_ui_caller不允许普通RPC自行选择身份。它创建独立ui:owner:UUID审计身份、不注册provider能力、不订阅全局事件；复用既有serve_peer的Schema/权限/并发/取消/审计与R5有界反馈转发。该分支只接受hub.catalog.list/describe、hub.invoke、hub.cancel，目录/描述按scope过滤，其它管理、data、事件、register和provider反馈均拒绝；每请求小写UUID v4且本会话不可重用，最多8在途、60请求/秒、1024累计请求，消息/响应512KiB、input256KiB、timeout_ms参数1..30000（默认30000）。达到会话请求预算关闭并取消自己的调用；断开不影响其它frame/provider。调用接受时先登记取消令牌，紧随invoke的cancel无需等待子任务先调度。阶段4指定10项已独立通过，但不是真实WebView证据；timeout参数仍沿用core各阶段预算，不宣称已实现30秒端到端总期限。

hubd可信发行/撤销端点现已实现，精确私有合同见下。现有tool token绝不复用/覆盖，desktop尚无ui.mount/request/unmount能力，CSP仍禁止iframe。下面的桌面字段仍为后续接线目标，不能作为可调用接口。

- 快照新增uiContributions列表，每项owner={kind:tool或plugin,id}、contributionId、kind、title；不含原始包根/token。主UI使用ui.mount {owner,contributionId,frameId}获取native随机contextId/nonce、当前session/安装version、entryUrl/allowedMethods；renderer不能给包根/version/requires/权限。owner类型显式区分工具与插件，不能以同名ID混用安装根。
- 独占hub-ui资源协议，每挂载不可预测authority/context，不与主页面同源。仅GET/HEAD、包内普通资源、MIME白名单、CSP/nosniff；拒编码穿越/双编码/反斜杠/链接/外部URL。主CSP仅允许受控资源origin，禁止frame-src *。
- sandbox仅allow-scripts，不给allow-same-origin/顶层导航/弹窗/下载，无Tauri注入。前端核实际frame source后转MessageChannel，每挂载新nonce；消息channel=hub.plugin.ui,version=1,nonce,id,method,params，只向绑定port回包。opaque origin不能是唯一身份。
- 主UI中转ui.request {contextId,nonce,id,method,params}。native核session/安装current/version/停用状态。白名单catalog.list/describe、受requires约束tool.invoke、本context的call.cancel/logs；不透传任意RPC/管理/fs/secret。
- 调用保留UUID、Schema、core caller权限/审计/预算；提案input≤256KiB、消息≤512KiB、每frame pending≤8、每管理会话context≤32、timeout参数≤30000ms，实施回归后冻结；同类progress保持源顺序，progress/log都在terminal前闭合，两个独立通道不保证跨类型全局FIFO，只回绑定port，取消不能指他人调用。
- ui.unmount、卸载/升级、插件停用、session切换撤销native资源/pending及前端port；旧nonce/version重放拒绝，迟到回包不污染新frame。
- typed错误沿用BridgeError，无绝对路径/raw stderr/token。未知方法permission/unavailable、过期context permission、超预算invalid_input/conflict，失败可诊断，不吞异常。

这是待实现提案，不是已启用API。完整安全/fixture见 [独立标准](plans/reports/review-plan08-full.md)。实现后同步ui-plugins.md的真实状态和示例，不把规范当实现。

### 已实现的hubd私有UI发行合同（阶段5）

这两个方法仅由既有bootstrap鉴权的本地management连接调用；不是desktop三入口的新操作，也不能让iframe持有bootstrap或发行结果。实际唯一Rust类型在hub-protocol/src/ui.rs，Rust schemas与SDK生成类型同步。未知请求字段拒绝。管理session_id由已认证连接注入，不接受params自报。

| 方法 | 精确params | result / 错误 |
| --- | --- | --- |
| hub.admin.ui.mount | owner:{kind:"tool"或"plugin",id:string}, contribution_id:string, frame_id:小写UUID v4 | context_id,frame_id,caller_id,token,host,port,owner_version,entry,allowed_capabilities；全部snake_case。token与host/port仅native持有，token的Debug脱敏；entry是包内相对入口，无绝对包根。 |
| hub.admin.ui.unmount | context_id:string,frame_id:string | 空对象；只允许原management session及绑定frame请求撤销。ack表示stop信号已设置，不是任务/pending/permit已排空的receipt；实际闭合须观察EOF/closed，最终退出再等待有界shutdown。 |

- mount从DataProvider当前版本/插件实际running+effective enabled状态读取可信清单，只装配kind=panel的已有contribution。工具可调用自己的provides；插件没有隐式provider能力，只能声明明确requires。requires通配不展开，hub.*及com.hub.*不授予；目标实际安装版本需满足SemVer，且与daemon已装配版本及真实catalog一致。最终调用仍须core策略/Schema/并发校验。清单缺省空不获额外权限。
- 插件发行另绑定成功完成真实宿主握手/start/扩展注册的完整PluginManifest descriptor、实际规范包根/版本和运行session。该身份只从ExternalPluginProcess产生，不由后续磁盘重读刷新；当前DB登记根/版本及磁盘descriptor必须全部一致。同version改requires/UI/implements也拒绝新mount；旧lease另核原字节与运行generation，停用重载后也不能复活。正式dev link更新登记再停用/重新启用，才按实际新进程descriptor发行；仅更新DB/磁盘不能借旧running标记获权。进程退出/停用/daemon停止先撤掉运行身份，再等待生命周期清退。
- 每次发行独立ui:owner:UUID身份、随机单次凭据和127.0.0.1临时端口；只接受一次连接，30秒未连接失效，hello另有5秒预算。凭据不使用ToolTokenRegistry，不覆盖真实provider。拥有bootstrap只用于发行/撤销，目标调用通过独立受限连接，不以com.hub.cli代发。Windows才广告这两个management capability；其它平台安全资源读取尚未接通时明确不可用。
- 每管理会话最多32 context、全daemon最多128；同session/frame不能重复挂载。每帧读写前后校验授权（每次2秒预算）及100ms维护tick检查父session、current版本、owner清单字节、插件状态/路径与依赖版本；变化永久撤销旧lease，不自动复活。unmount/父断开/owner卸载升级停用触发stop，由serve_peer清退pending和permit；shutdown共15秒清退预算，未完成返回失败且保留任务句柄。frame导航撤销与nonce仍须后续native/renderer接线，不能靠本接口自称完成。
- 参数/重复frame错误-32602，未授权/跨session或frame/安装状态不符-32003，预算/资源不可用-32008。错误不携带token或原始本机路径；不产生桌面hub-ui-event。
- 超大result/describe超过512KiB时，实际UiConnection→BoundedConnection路径可能关闭整条该frame会话，不保证typed output错误；其它frame仍可用。native接线必须将该context所有pending有界终结、撤销资源与port并显示断连错误，不能自动重复写或留running。当前真实hubd测试已覆盖普通调用/Schema/反馈/撤销和permit，native呈现尚未实施。

### 已实现的包内安全读取，尚未注册scheme

hub-plugins::ui_resource只读取可信包根的普通资源；一次解码，拒双编码、编码分隔符、穿越、ADS、外部URL、Windows设备名与尾点空格；路径≤2048字节/16分量、单资源≤2MiB，MIME白名单。Windows逐级拒reparse并持有父目录及文件防写/删除句柄直到读取结束；真实junction及打开后父目录替换/文件写入负例已在target夹具执行。RESOURCE_CSP是后续scheme的严格策略常量，不能作为真实WebView隔离证据。

macOS/其它平台目前安全读取fail-closed；需以句柄相对openat逐级O_NOFOLLOW方式补实现和平台回归，不能用canonicalize后普通读取冒称抗竞态。Tauri hub-ui scheme、主CSP最小调整、ACL/无Tauri注入、native context/nonce/session/version与前端MessagePort仍未实施，desktop能力保持不广告。

### 阶段6：已接生产模块的native桌面UI合同（启用门关闭）

本节取代上文提案中的扁平ui.request字段。唯一Rust实现为hub-app的ui_api/ui_manager/ui_transport/ui_assets/ui_scheme；lib接入实际Operation，main注册异步hub-ui资源handler，app.exit先等待管理器shutdown。它们不是未入mod草稿。普通桌面的ui.mount/ui.request仍固定返回unavailable，没有环境变量旁路，snapshot不广告这三项能力；主CSP保持frame-src 'none'。因此前端可以依本合同实现适配，但不能把自定义UI显示为已可用。headless宿主测试可以直接调用UiManager，它不构成用户启用开关。

公开桌面请求一律camelCase，仍通过hub_ui_execute；所有对象deny_unknown_fields。不采用hubd私有snake_case发行类型，不向renderer/iframe传token、callerId、host/port或安装绝对根。

| type | 精确字段 | 回执 |
| --- | --- | --- |
| ui.mount | owner:{kind:"tool"或"plugin",id}, contributionId, frameId（小写UUID v4） | {kind:"ui-mounted",binding,owner,contributionId,entryUrl,allowedMethods,allowedCapabilities} |
| ui.request | binding, call:{id（小写UUID v4）,method,params} | {kind:"ui-result",contextId,id,result}；即时await最终RPC结果，不发accepted/operation台账 |
| ui.unmount | binding | {kind:"ui-unmounted",contextId,closed:true}；先撤权，再等本地pending终结/真实socket关闭及任务完成，最长15秒；未结束任务保留句柄，已结束失败保留context/失败结果 |

binding精确为{contextId,frameId,nonce,sessionId,ownerVersion}。nonce是每次mount独立的64字符十六进制随机串（两个UUID v4拼接，保留各自版本/variant固定位），sessionId绑定桌面Session，version来自可信当前manifest；任何字段错配均permission，旧binding不复活。阶段7起entryUrl在Windows为http://hub-ui.<contextId>.localhost/<包内入口>，其它平台为hub-ui://<contextId>.localhost/<包内入口>且读取仍fail-closed。旧共享origin路径拒绝，不作为兼容别名。URL不带nonce、令牌或本机路径。allowedMethods固定为catalog.list/catalog.describe/tool.invoke/call.cancel，allowedCapabilities来自可信发行scope，不由前端自报。

| call.method | 精确params | 期限与结果 |
| --- | --- | --- |
| catalog.list | {category?:string}（最长128字节） | native总期限5秒；原catalog结果 |
| catalog.describe | {capability:string} | 须在scope，总期限5秒；原describe结果 |
| tool.invoke | {capability:string,input:JSON,timeoutMs?:整数1..30000} | scope/Core Schema/权限/审计仍生效；默认native端到端30秒，包含发送和等待；result保留原{output:JSON}包装 |
| call.cancel | {invocationId:小写UUID v4} | 只允许本context尚未完成invoke的原ID；总期限5秒 |

内核仍按阶段使用timeout_ms；这里的总期限由native timeout_at包围发送和等待实现。超时关闭该frame连接、失败其全部pending，不自动重发写操作。每frame最多8普通在途，cancel保留至10总在途；60请求/秒、1024累计去重ID，输入256KiB、整个公开请求512KiB；每调用最多200反馈/256KiB，超限断连。native每管理器最多32 frame，资源核验/读取最多8并发且无等待队列；单资源仍2MiB。1024预算目前仅分支证据，不声称连续负载实测。

事件仍用hub-ui-event的{sessionId,seq,type,data}，由Session单调分配seq：

- ui.feedback：data={contextId,frameId,id,method:"tool.progress"或"tool.log",data:原RPC通知params}。progress自身保持顺序，反馈在terminal响应前交付；不保证progress/log跨类型全局FIFO。
- ui.revoked：data={contextId,frameId,reason:"context-closed",code:"offline"}。一经发生即永久失效，应关闭对应port并失败全部pending，不能自动重mount或重复invoke。reason目前不区分显式unmount、owner变化或断线。
- ui.closed：data={contextId,frameId,closed:boolean}。表示本地关闭任务已结束；false表示关闭失败并保留失败/句柄状态，不能把它解释为daemon permit归还证明。

hubd unmount的ack仍仅stop.cancel。native等待连接实际closed后才能返回ui-unmounted；EOF与本地因超大/格式错误主动关闭可区分，任何一种都不等于单独的daemon permit receipt。生产回归另以同concurrency=1 provider新调用成功证明清退。最终app.exit调用shutdown总预算15秒，未完成mount/context/OS读取保留JoinHandle且返回失败，不能继续app.exit(0)。

公开错误沿用BridgeError：invalid_input（字段/大小/UUID）、permission（绑定/权限）、conflict（frame或ID重复）、unavailable（容量/未启用）、timeout、offline、invalid_response、rpc_error（保留rpcCode，不透传原始错误/secret）。超大result/describe不是必有typed output错误，连接断开会令所有pending返回offline；前端须关闭port并明确失败，不留running。

#### MessagePort适配与真实隔离启用条件（尚未实施/验收）

父页为每次导航创建新frameId；mount回执仅存可信父页。iframe只给sandbox="allow-scripts"，不allow-same-origin/导航/弹窗。父页确认load仍属于该frame代际后，以event.source===frame.contentWindow和父页独立生成的channelNonce执行一次MessageChannel握手（消息字段仍叫nonce，值绝不能使用binding.nonce）；opaque origin允许初次postMessage用"*"，之后只用独占port。消息为{channel:"hub.plugin.ui",version:1,nonce,id,method,params}；父页从自己的回执补binding，绝不接受子页提供的context/session/version/owner/URL。每代只交付一个port；旧代消息、未知字段、超长消息拒绝。frame load导航/卸载必须先停转发/关闭旧port并执行ui.unmount；session变更、ui.revoked/closed同样永久关闭。native binding（含nonce/sessionId/ownerVersion）只留可信父页；iframe只获独立channelNonce和最小channel方法，不获完整binding。前端适配正在禁用门下接入，当前native绑定校验不能替代真实MessagePort/导航负例。

阶段6对未patch上游的静态事实（阶段7修注入但未完成真实GUI验收）：锁定Tauri2.8.5虽把初始化脚本标记for_main_frame_only，锁定Wry0.53.5在Windows明确忽略该标记并把脚本注入所有子frame（wry/src/lib.rs:982及webview2/mod.rs:489）。自定义scheme也会进入Local权限语义，当前authorize(window)只验证主WebView URL/label，不能证明调用来自主frame。不能仅凭capability Local、CSP或sandbox开放iframe。需补可审的主frame-only注入/IPC隔离实现（例如最小受控Wry Windows主frame脚本guard，另审Tauri初始化/ACL全部路径），再在合规执行条件下做真实WebView负例；本批未改依赖缓存、未厂商化或修改Wry、未绕policy启动Chrome。上述静态证据见plan08-complete-backend-ui-native-webview-isolation-static.log。

资源handler当前只能看到WebView label与请求URI，不能识别发起请求的子frame。它保证URI映射到该有效context的可信包根，不能证明持有另一有效context URL的子frame一定不能读取该context资源；不可把猜错UUID/跨目录路径拒绝测试称为真实跨frame资源隔离。公开能力关闭使此缺口不向普通用户开放。后续需结合可信frame生命周期/独立origin与浏览器访问控制设计实际归属，真实负例必须用两个有效context并测试导航、跨frame资源和IPC，而非仅伪造不存在的context。

### 阶段7：Wry本地patch与独立资源origin（仍禁用）

已按精确Wry0.53.5的完整缓存副本制作仓库patch，完整来源/最小diff/特权通路/真实未验列表见 [Windows补丁说明](wry-windows-patch.md)。init循环和循环外raw IPC bootstrap同时要求可信主origin且top===window；native WebMessageReceived核浏览器Source/当前顶层地址，ipc fetch收集body前核Origin，Tauri仍核invoke-key，不能因custom scheme是Local而借core:event权限。主壳只允许可信应用顶层导航，新窗明确Deny。raw IPC/自定义协议body另限8MiB，公开UI消息仍512KiB。

entryUrl已按上文改为每context独立host；Wry实际URI映射保留host，handler可接受其hub-ui形式而拒共享旧origin。响应无CORS放行，CORP same-origin、CSP self/connect none/frame none及仅可信主站frame-ancestors；不以随机host难猜当授权。无allow-same-origin sandbox与CORP的正常子资源兼容性、两个有效context间fetch/script/嵌套导航、主窗重定向/空页/原生事件、frame自导航后的port撤权均须真实WebView验证。尤其全资源都被拦不能算隔离通过，A外层自导航到B也不能仅凭SOP声称完全拒绝。handler仍无native frameId，可靠生命周期仍待接线/实测；能力继续固定关闭。

### 阶段10：选定来源更新检查（已实接，独立验收另计）

公开请求为 {type:"tool.check-update",operationId:小写UUID v4,toolId:strict ID}，拒绝source、force、任意URL及其它额外字段。仅检查当前已装工具；settings.capabilities广告tool.check-update。经Operation→submit→updates→随桌面同级受控hub CLI的check-update→source_discovery→真实Source::list执行，不调用install/upgrade、不重启daemon、不切current、不恢复安装journal。查询可以写CAS下载/解包临时缓存及获取安装锁，不是磁盘零写入操作。

- 即时回执仍为 {kind:"accepted",operationId,invocationId:null,status:"accepted",cancellable:false,cancelReason:"transaction-not-cancellable"}。cancelReason保留原台账兼容字符串，不能据此认为查询会安装；不同ID并发请求受同一真实事务写屏障串行化，重复ID直接conflict。进度为operation.phase，终态operation.completed/failed后snapshot.changed；查询失败（包括timeout）是failed，不是安装结果unknown，没有自动重试。
- 来源只取com.hub.desktop已保存的kind/location/revision/authMode，重验受控local绝对目录或无凭据GitHub仓库/ref。固定ref仍检查该ref清单，不假称跨仓库全部历史最新；release tag不是工具版本。缺省auto保持07认证顺序，anonymous子进程显式跳过环境token和系统store。没有来源是unavailable；无同ID候选是unknown，两者不能解释为已是最新。
- 成功terminal.output为 {kind:"update-checked",toolId,installedVersion,latestVersion:string|null,updateAvailable:boolean|null,updateCheck,cached:boolean,availableCount:number}。仅明确候选更高时true，明确候选不高于已装时false，无候选时null；SemVer比较忽略build metadata发布优先级。发现不替代安装时签名/依赖校验。
- snapshot.tools每项新增updateAvailable及updateCheck，并实接已有latestVersion。updateCheck精确为 {status:"not-checked"|"available"|"current"|"unknown"|"error"|"stale",checkedAt:UTC epoch毫秒整数|null,expiresAt:同形,error:{code,message}|null}。not-checked/unknown/error/stale的updateAvailable为null，latestVersion也为null；current可显示来源最高候选（可能低于已装），不是“所有来源都最新”的证明。不得以布尔强转把null显示为没有更新。
- 会话内最多4096项；成功（含unknown）缓存60秒、失败缓存15秒，不接受force绕过。相同tool/version/artifactHash/完整保存来源（含ref/authMode）才命中；命中成功回cached=true，命中失败仍发failed而非伪成功。过期只在读取时呈stale，不后台自动查询；前端应按expiresAt把过期显示降为待检查，不能依赖定时失效事件。缓存不落普通配置/不改用户目录偏好，重开会话重新检查。
- 同本实例的安装/升级/回滚/卸载与检查共用写屏障，变更尝试后清空缓存；查询返回前再次核DB current/hash/source，外部进程已改变则丢弃旧结果、返回conflict。snapshot也以当前目录行及来源匹配缓存，旧结果不能挂到新版本上。外部进程在最后一次观察后再改写的竞态不是跨进程原子快照保证；下一次读取仍会重新核身份。
- Source内部异步等待30秒不是强制中断OS IO；桌面拥有的查询CLI另有35秒总运行预算，超时/越界只结束该Child并等待2秒。尚未确认退出时保留Child句柄，阻止继续spawn检查，最终退出drain继续等待（95秒仍未结束则拒绝退出）；不谎称取消OS IO。普通IPC等待被撤销不撤销已经accepted的任务，退出仍等真实任务及未清退Child。没有给用户query cancel能力。
- 稳定错误包括invalid_input、not_found、unavailable、permission、storage_error、operation_failed、rate_limited、timeout、invalid_response、conflict。错误只带固定阶段/类别/数字诊断，不穿透CLI原始stderr、URL凭据/路径。检查失败缓存、snapshot及事件都保留error状态，不冒充无更新；不自动重复有副作用调用。

事件沿用真实UiEvent信封 {type,sessionId,sequence,...data}：tool.update-checked的data与上述output同形（失败时也先发此状态事件，再operation.failed，且终态error为BridgeError）；tool.updates-invalidated的data为空对象，说明安装状态变化或检测到身份冲突，应重新查询snapshot。availableCount只表示本会话尚未过期缓存中观察到的可更新项，不是全来源/全目录扫描；外部进程可能在观察后改变状态，最终以新snapshot为准。没有后台GitHub轮询。

原生托盘新增可点击更新项，点击仅恢复主界面，不暗中联网/升级；事件保留“最近检查发现”的提示，snapshot重读给出可用项/未确认项计数。真实托盘点击、卡片接线、新desktop组合及公网GitHub仍须单独验收，headless事件和main编译不替代这些证据。UI自定义panel安全门仍固定关闭，本批未更改Wry/iframe能力。

### 阶段11：插件普通 Schema 设置（已接生产链，独立验收另计）

这是可信主界面的普通配置，不是凭据存储或 iframe 方法。仅 Windows 的安全包读取已实现，hubd 在 management_capabilities 广告实际 get/set 支持后，snapshot.settings.capabilities 才追加 plugin.settings.get / plugin.settings.set；旧 daemon 或离线时不猜支持。管理权限仍由已认证本地通道校验，普通 RPC caller（包括仅自称 com.hub.cli）不能调用。

PluginManifest 兼容增加缺省空 settings 数组，空数组省略序列化，保留旧 canonical JSON/签名字节。每项精确为 {id,title,schema}，schema 是包内安全相对路径，不接任意 URL；未知声明字段拒绝。最多32贡献，id 遵循 strict ID（最长200字节）、唯一，title 1..512字节。Rust 类型/导出 Schema 是唯一源，两种 SDK 只更新生成类型，不改运行时。

| 公开 type | 精确字段（camelCase，拒未知字段） | 回执 |
| --- | --- | --- |
| plugin.settings.get | pluginId, contributionId | 即时 await {kind:"plugin-settings",pluginId,contributionId,ownerVersion,revision,savedVersion,schema,value,valid,schemaMatches,restartRequired,applyState}；仅此显式请求返回 Schema 和普通值，不登记操作台账 |
| plugin.settings.set | operationId（小写 UUID v4）,pluginId,contributionId,settings:{ownerVersion,expectedRevision,expectedSchema,value} | accepted，invocationId:null，cancellable:false，cancelReason:"transaction-not-cancellable"；异步终态 output={kind:"plugin-settings-updated",pluginId,contributionId,ownerVersion,revision,restartRequired,applyState}，不含 Schema/值 |

- revision 是原子保存修订号，未保存为0；savedVersion 未保存为 null。expectedRevision 必须与当前记录一致，expectedSchema 必须完整 JSON 等于本次安全读取的当前定义，ownerVersion 必须等于当前登记/清单版本。旧修订/旧表单/版本变化拒绝，不能静默覆盖另一次编辑。value 是整体替换，不合并、不自动填 default、不丢弃升级后不再合法的旧值；get 保留旧值并以 valid/schemaMatches 明示。
- Schema 最大64KiB、深度16、节点2048，必须显式单一 type；根为 object，每个 object 都 additionalProperties:false，array 必须有 items。支持基础标量、嵌套对象/数组、required/enum/const、长度/范围/pattern 等已列白名单约束；只接受内置 draft-07，不支持 $ref、开放对象、类型并集及组合关键字。writeOnly:true、format:password、x-hub-sensitive:true 及 readOnly:true 声明明确拒绝。任何不标记的自由字符串仍可能被用户误放凭据，界面必须说明此处只保存普通设置，令牌使用独立系统凭据入口。
- 单次 value 与整个插件启动配置均最多16KiB（序列化 UTF-8 字节）。值存独立 HUB_HOME/data/plugin-settings.sqlite3，不经通用工具 KV；SQLite IMMEDIATE 事务整体保存版本/Schema/值/revision，busy timeout 3秒。错误为固定安全类别，不回原值、SQL、原始 Schema 错误或包路径。get/set 只按可信登记 pluginId 和已声明 contributionId 定位，未登记/未声明/DB根或版本不符拒绝；正在运行时还必须与实际进程的包根和完整运行 descriptor 一致，同版本改 requires 也不能借旧 running 身份。
- applyState 精确为 stopped / running-current / restart-required。restartRequired 仅正在运行且实际启动的版本/Schema/值身份不同为 true；stopped 时 false 表示下次正式启动直接采用保存值，不表示旧进程已热更新。保存不会自动重启或热改插件。通过既有 plugin.set-enabled 显式停用、启用后，宿主安全重读 Schema/保存值，校验全部贡献，再只给该 Child 注入 HUB_PLUGIN_SETTINGS={contributionId:value} JSON；旧无 settings 插件显式移除此环境变量，不能意外继承。未保存且 required 不满足、Schema 不安全或合计过预算时拒启，错误留在真实插件状态。
- set 先真实提交再回元数据；提交后不以另一次可能失败的磁盘读取把已保存伪报为未保存。回执应用状态对比本次提交与实际运行身份，外部包在最后观察后再变化由下次 get 呈现，不承诺跨进程文件系统原子快照。保存成功仍需 get 复核当前 Schema 与值。snapshot.plugins 每项只新增 settingsContributions:[{id,title}] 和 settingsError:string|null；没有 Schema、值、配置路径或 secret。未运行插件也可显式配置，列表本身不是 UI panel 授权。
- set 复用本实例 tasks / transactions 写屏障，终态 operation.completed / operation.failed 后一次 snapshot.changed；IPC await 被撤销不撤销已 accepted 任务，退出仍等待它。hubd 主循环 await 实际 blocking 提交，不因管理接收端断开丢掉任务。管理等待20秒、native等待25秒不是对底层 OS IO 的强制取消；timeout、断线、无效回执、存储任务异常均将保存操作留为 unknown，提示重新 get 确认，不自动重发。明确权限/Schema/修订拒绝为 failed。仅退出界面不停止 reused daemon；停止本实例服务的退出仍走真实 owned 校验与 daemon 退出等待。
- 常见公开错误为 invalid_input（字段、Schema、修订）、permission（可信身份/贡献/管理权限）、unavailable（安全读取/旧宿主）、storage_error、offline、timeout、invalid_response；远端 RPC 错误只带固定安全消息和 rpcCode。set 错误/终态、普通 snapshot/event/log 都不能包含设置值。get 的 value 只留显式表单内存，不写 localStorage/普通日志。

真实 headless 回归已覆盖原生 Operation→管理 RPC→可信 Schema→真实 SQLite→实际插件 Child：保存保持旧进程行为、正式停用启用才应用、修订/Schema/未知字段拒绝、值不入普通 snapshot/event/KV。下一次实际启动（包括原有崩溃恢复）也会读取保存值，保存动作本身不会触发重启。另用 target 内自持 Python Child 持真实 SQLite 写锁，accepted 后撤销等待方，app.exit 仍等待释放与真实提交，重新读取确认唯一终态及新修订。此证据不是 OS 卡死或真实 GUI 按钮、macOS、系统凭据、安全 iframe 的动态验收；这些边界保持待验。

### 阶段12：受管资源观察与 macOS 安全读取

本节取代前文历史阶段中 macOS 尚无安全读取适配的当前状态；那些阶段的旧动态证据仍仅覆盖当时平台，不因新代码扩张。

原生已接 ProcessRuntime→hubd 的受保护 status→snapshot.tools[].resources；没有任意 PID 参数或 shell/全系统进程扫描接口，也没有另发启动/采样事件的后台轮询器。读取 snapshot 不启动工具。每个 Child 独立 runtimeId，ownerVersion 固定为实际 spawn 所用清单版本，processId 来自所持 Child，Windows 采样前后核活性并核原 Child 句柄/PID，绝不按稍后 DB 版本或可重用 PID 重开进程。spawnObservedAtMs 是 spawn 成功后的宿主时钟观察，保持该代际不变；不伪称操作系统创建时间。osStartedAtMs 当前为 null，OS 创建时间适配仍未提供；PID 复用防护依赖保留句柄/代际与活性，不依赖这个未知时间戳。

每项 resources 的精确 camelCase 字段为：

| 字段 | 含义/未知语义 |
| --- | --- |
| state / reason | available / warming-up / unknown；reason 为静态类别或 null |
| ownerVersion / runtimeId / processId | 当前安装版本匹配的实际运行版本/UUID/PID；不能匹配时全部 null |
| spawnObservedAtMs / osStartedAtMs / sampledAtMs | UTC epoch 毫秒整数或 null；后两者不能互相代填，CPU差值只用单调时钟 |
| cpuTimeMs | Windows 原 Child 所属 Job 累计 user+kernel CPU 毫秒，包含子孙及已退出后代；非单PID瞬时CPU |
| cpuPercent | 两次累计CPU差 / 单调墙钟差 ×100；单核100%，进程树可大于100%，不除逻辑核数/不截断；首个样本、计数回退或不可读为 null |
| cpuScope | 有可信记录时 owned-process-tree；无记录 null |
| memoryBytes / memoryReason | 当前内存值 null，安全RSS接口未接，原因 safe-memory-query-unavailable；无采样记录为 not-sampled，不填0 |

settings.resourceMonitoring 在连接到新 daemon 时为 {supported,minimumIntervalMs:1000,maxSamples:128,cpuSource:"windows-job"或"unavailable",memorySupported:false,osStartTimeSupported:false,truncated,cpuNormalization:"single-core"}。supported 只表示支持这份有界观察合同，不表示每种指标/平台都可测；离线或旧 daemon 可缺省。Windows 每个 Child 最快1秒做一次 Job 查询，间隔内复用原样本及其 sampledAtMs，但仍先核 Child 活性。每次 status 最多观察128个受管记录，超量 truncated=true，未入本次集合不冒充未运行。没有任意 PID、进程路径、命令行、令牌或句柄值暴露给 renderer/iframe。

没有本地受管 Child（包括外部 attached/插件接管 runtime）为 unknown/not-managed；旧 daemon 无 resource_status 为 unknown/daemon-unsupported；已装版本与仍运行的旧版本不一致为 unknown/runtime-version-mismatch；超过集合预算且没有记录为 unknown/sampling-limit。这些情况下数值和运行身份为 null。真实进程退出/活性或句柄身份不符后该记录指标也立即 unknown，不复用旧 CPU 值。新代际重新预热，读本地状态不做自动重启。普通 snapshot 仍可能在事务期间返回带 reconciling 的旧缓存，界面应保留采样时间并呈现陈旧状态；需要持续监控时以不快于1Hz的 snapshot 读取刷新，不能把一次观察称为后台实时流。

Windows 只调用既有 win32job 安全接口和本运行时的实际 Child/Job，不新增系统权限或依赖。真实内存与 OS 创建时间均明确未实现，Mac CPU 当前 unknown/safe-cpu-query-unavailable。这是原要求允许的可用指标+明确未知，不是完整跨平台进程探针或 arbitrary PID 服务。

#### macOS 包内资源适配（源码已接，平台运行待验）

read_package_file 在 macOS 已走 ui_resource_macos：从 / 目录 FD 逐级 openat，根最多64分量/8192字节、相对资源最多16分量，目录 O_DIRECTORY|O_NOFOLLOW，文件 O_NOFOLLOW|O_NONBLOCK|O_CLOEXEC 且仅普通文件；所有后续打开相对已持目录FD，拒根/中间/文件 symlink，不以 canonicalize 后普通 open 代替。保留原目录/文件句柄，复核设备号/inode 路径链，读取两次比字节并核 size/mtime/ctime（含纳秒），最后重新严格打开当前路径比较身份；变化返回静态拒绝。公共读取 limit 不能超过2MiB，所有编码/路径/MIME规则继续复用生产函数。

POSIX FD 不阻止同用户原地写入；上述是身份/变化检测，不等于 Windows 防写删除句柄或绝对冻结。最终观察之后的变化不是跨进程原子性保证，UI 仍需既有 owner/version/descriptor 读前后核验。macOS 私有描述/发行与普通设置按该安全读取适配接线，公开 ui.mount/ui.request 的安全门仍固定关闭，主 CSP frame-src none；不因 Mac 资源函数存在而开放 iframe。

依赖仅加 hub-plugins 的 macOS 直接边 rustix =1.1.6/features fs，使用现锁/缓存，checksum e5e76742e5294153d4dde1207dbec5bdd81eef6fabdc0d2118babadabfd858aa；锁变化只有 hub-plugins dependencies 增加 rustix，无新包/升级/下载。Mac 专属真实 symlink/FD/替换/字节回归已接代码和现有 macos-latest 测试入口，但本轮只在 Windows 执行；本机已安装 Rust target 记录只有 x86_64-pc-windows-msvc，不据此宣称不存在 Mac 设备或 runner。Mac 编译、运行、GUI/安全 iframe 仍需实际 receipt。


### 阶段13：桌面持久语言与原生托盘双语（已实接，真实OS显示待验）

新增 capability 为 settings.set-language。只接受可信主页面公开请求：

~~~json
{"type":"settings.set-language","language":"en"}
~~~

language 仅精确 zh / en，必填，null、额外键、其它locale均为 invalid_input；不接受路径、配置键或operationId。即时等待真实持久任务，成功回执为 {kind:"language-updated",language:"en",restartRequired:false}，不返回 accepted、不登记异步操作台账。保存的只有当前HUB_HOME/desktop-language专用三字节值 zh\n / en\n，不改daemon config.toml、不写浏览器localStorage、不改凭据或系统语言。旧文件缺省中文；损坏/非普通文件/链接/超限返回storage_error而不覆盖为默认值。并发专用锁/持久错误也是storage_error，5秒事务锁等待失败或退出已开始为conflict；异常原生任务必须重读，不自动重发。

保存使用同目录create_new暂存、sync_all与原子替换，只有本任务创建的临时/锁文件会由RAII释放，不回收别人的锁。真实写任务独立持有既有transactions退出屏障，IPC等待撤销不意味着持久化取消；最终退出仍等待实际任务。保存成功发有序 settings.language-changed {language:"en"}，随后恰一次snapshot.changed；失败不发成功事件、不改原选择。事件沿现session/sequence封装，不能把通知本身当OS菜单已经绘制的证据。

snapshot.settings新增language:"zh"|"en"|null与languageError:null|{code:"storage_error",message:静态文本}。文件缺省与明确zh均为zh；损坏不可读为null/error，托盘暂用中文，不伪称保存了中文。普通snapshot读取不创建语言文件、不触发语言事件。事务期reconciling旧缓存语义不变；语言保存成功事件/直接回执优先，前端不要用旧缓存反向覆盖刚选的新语言。前端应显式调用本操作并使用native保存结果；旧localStorage偏好尚未自动迁移，不能让默认预览值覆盖已有native值。

native主壳初始化读取持久语言；language-changed后同一托盘状态锁重新渲染状态、打开、退出、更新未检查/可用/未确认/失败/来源未知/失效全部菜单文本。不重新联网或启动工具，更新失败不译成“无更新”。只有三类相关通知更新菜单，log/progress/其它事件不触发重复OS菜单写入。startup/snapshot只改变连接/更新观察状态，不覆盖持久语言事件；重启重读同一home值。普通close-hide、主窗恢复、三选一退出询问、owned/reused与最后退出归属校验保持。

开发证据包括真实原生Operation→语言文件→重新创建bridge读取→快照字段/capability、坏输入/锁冲突/退出拒写、全部托盘状态文本重翻译及desktop main类型/Clippy；没有启动WebView/托盘OS窗口。原生托盘set_text失败不撤销已持久语言，故保存回执只证明持久选择；真实Windows/macOS菜单显示、语言按钮与原生联动、退出恢复另验。无前端dist组合、无新desktop候选或GUI通过结论。Rust公共RPC/schema/SDK形状本阶段未改。


### 阶段14：固定存储范围只读占用与工具配置适用性（原生已实接，GUI/Mac待验）

Windows/macOS新增真实capability storage.usage，请求严格为 {type:"storage.usage"}，不接路径、operationId或其它字段；未知键invalid_input。不支持安全目录适配的平台不广告，显式请求unavailable。即时等待实际统计，不返回accepted，不登记写操作/调用台账，没有后台扫描/自动GC或扫描事件。并发只允许本会话一次，重入conflict；持久事务读屏障等待5秒失败/退出开始为conflict，任务异常storage_error。IPC等待撤销不取消已运行blocking任务，真实任务持有扫描门和transactions读屏障；退出仍等待真实任务，不把2秒预算说成可强杀OS I/O。

成功返回（即观察成功，不保证完整）字段：kind="storage-usage"；state="complete"|"partial"；usedBytes:number|null；observedBytes:number；startedAtMs/finishedAtMs为UTC epoch毫秒，elapsedMs为单调耗时；stale=false；byteSemantics="logical-per-path"；atomicSnapshot=false；scope=["store","tools","data","plugins","logs","desktop"]；maximumEntries=100000；maximumDepth=32；cooperativeBudgetMs=2000；visitedEntries实际目录项消耗；items为六个固定范围：

~~~typescript
{ key: "store" | "tools" | "data" | "plugins" | "logs" | "desktop",
  state: "complete" | "missing" | "partial" | "unavailable",
  reason: string | null, logicalBytes: number | null, observedBytes: number,
  files: number, directories: number, rejected: number }
~~~

只观察当前home六个管理目录，不枚举home其它目录/根文件/run，不进入用户其它盘/来源目录/构建根，不读取文件内容；没有任意路径接口。root必须为受控绝对普通目录，拒非规范/链接祖先和网络根等不满足安全适配的路径。缺失的固定子目录missing/0，不创建；home本身不可读/不安全/不存在是unavailable，不能算空home。拒绝条目/权限/元数据错误/深度/条目/协作时间预算使相应项partial/null；其它完整项仍有准确观察值。reason仅静态类别：budget-exhausted、depth-exhausted、directory-unreadable、entry-denied-or-unreadable、directory-denied-or-unreadable、byte-count-overflow、home-or-platform-unavailable。首个原因保留，不返回文件名/原始系统错误。

usedBytes只在六范围都complete/missing且总和无溢出时有数值，否则null，不能把observedBytes当完整总量。文件Length按每个路径累加，硬链接会重复计，稀疏/压缩/共享CAS物理块未折算；不是磁盘实际分配量、可释放物理空间或整个HUB_HOME总大小。并发写入/目录增删下是逐项时间观察，不是原子FS快照，observedBytes也不是某个瞬时状态的严格下界。UI应显示“管理目录逻辑占用”及范围/时间/partial，不把GC removed对象数换算成已释放磁盘字节。

Windows保留home所有祖先及当前递归目录的真实读句柄，不共享DELETE；OPEN_REPARSE_POINT/元数据拒绝所有reparse/非普通文件，read_dir路径在其目录与祖先句柄持有期间不能替换。允许其它进程写文件，因此不宣称数据冻结。开发中零访问元数据句柄未阻止目录rename，已通过真实回归发现并改成读句柄；该失败日志保留。macOS从/起逐级目录FD openat/NOFOLLOW，使用rustix Dir::read_from枚举FD并相对openat子项，拒符号链接/非普通文件，NONBLOCK避免FIFO打开阻塞；不通过普通路径read_dir冒充FD隔离。使用阶段12已有rustix/fs直接边，无新依赖；Mac源码/测试已接，但本轮Windows不验证其类型或实际行为。

普通snapshot不扫描磁盘：snapshot.settings.storageUsage只返回本会话最近显式观察（无观察时state="not-measured"、usedBytes=null、stale=true、固定scope）；storageUsedBytes只有完整且未陈旧时为number。观察超过5秒，或本壳接受操作结束/目录偏好保存后使缓存失效，storageUsage.stale=true且storageUsedBytes=null，保留原观察时间和历史数值用于解释。跨进程修改没有实时watch，5秒内也只是最近观察而非实时承诺。用户显式再次storage.usage才重新读取；GC完成不自动扫描，需显式刷新。统计本身不发snapshot.changed或修改sequence。保存/安装/GC相关事务仍走既有屏障和真实CLI/CAS，不重造GC策略。

工具详情新增snapshot.tools[].configuration={schemaAvailable:false,editable:false,reason:"tool-settings-schema-not-declared"}，来自当前ToolManifest合同未声明工具设置Schema的适用性事实。它表示HUB没有可安全呈现/编辑的声明式配置，不等于工具完全没有配置、不等于尚未保存值；由工具自身管理的配置不被随意枚举。没有读取/回显tool KV或给出普通编辑器，不能用插件Schema配置冒充工具配置，前端应明确呈现此限制。未来有真实工具设置声明才能扩展可编辑合同，本批不虚构Schema或secret支持。

开发证据：真实安全元数据/小预算耗尽/junction不越界/目录句柄防替换；原生Operation缓存与公开snapshot/白名单；确定性阻塞统计任务→abort IPC→重入拒绝→exit等待→释放后完成；真实CLI安装两包→卸载一包→statistics→storage.gc→statistics，未引用CAS逻辑字节减少、仍安装工具全部对象/文件保持、无daemon暗启动；既有真实daemon/核心bridge新增配置适用性字段验证。不是OS菜单、浏览器、Mac运行或完整GUI GC验收。
## 阶段15：显式可安装目录与受控来源（原生生产实现，GUI/公网待验）

此目录来自真实Source清单观察和DataProvider持久表，不是已安装SQLite目录，也不是在线市场。来源只允许用户明确添加的本地绝对目录或GitHub仓库；添加、读snapshot、读目录均不访问网络、不安装、不启动daemon。目录浏览仅catalog.refresh发起来源刷新；显式安装仍按07下载并重验。更换配置采用删除旧来源再添加新来源，不隐式迁移身份；删除不卸载工具，不取消其它进程此前已开始的安装。

请求严格拒绝未知字段；下列写请求使用既有accepted台账/operation.running→operation.completed|failed、终态后一次snapshot.changed，不随IPC等待者中断而丢弃任务。operationId/sourceId/revision/observationId均须规范小写UUID v4。

    {type:"catalog.get"}
    {type:"catalog.source.add",operationId,source:
      {kind:"local",location:string} |
      {kind:"github",location:string,ref?:string|null,authMode?:"auto"|"anonymous"}}
    {type:"catalog.source.remove",operationId,sourceId,revision}
    {type:"catalog.refresh",operationId,sourceId}
    {type:"catalog.set-preferences",operationId,toolId,preference:{pinned?:boolean,order?:number,visible?:boolean}}
    {type:"tool.install",operationId,source:{kind:"catalog",sourceId,observationId,toolId,version}}

catalog.get即时等待，5秒内拿不到读屏障返回conflict；实际blocking读持有屏障直至结束，不联网、不发事件。local.location是现有绝对目录（最多4096字节），添加时归一真实目录；不支持文件/归档、相对路径、系统全盘索引或隐式兄弟扫描。目录本身有hub.tool.toml时仅列该包；否则最多枚举4096个直接子项、发现1000个直接工具子包，不递归搜索。拒绝候选子目录reparse/链接与非普通/超过1MiB的候选清单，继续严格loader的Schema/路径/版本校验。来源是可变的用户文件系统，不把该观察称为资源scheme的句柄级抗替换证明。

github.location仅不含凭据/查询/fragment的https://github.com/owner/repo（可带.git），ref最多200字节且拒绝穿越、非法分隔和空段。无任意API endpoint/token字段；authMode缺省auto保留07环境/系统存储顺序，anonymous明确跳过环境token/系统凭据。版本来自所选ref实际工具清单，不把release tag当版本；无ref沿既有07最新release/归档策略，不遍历全部历史ref。仅开发测试由可信进程环境配置loopback API，不由renderer配置endpoint。

catalog.get返回kind:"catalog"及以下字段：

    {
      readAtMs:number, // UTC epoch ms，查询时间，不是来源刷新时间
      sources:[{
        sourceId,revision,config, // config为上述无secret source白名单
        status:"not-refreshed"|"ready"|"error",observationId:string|null,
        attemptedAtMs:number|null,observedAtMs:number|null,stale:boolean,
        error:null|"source_unavailable"|"timeout"|"invalid_response"|"rate_limited"|"permission",
        itemCount:number
      }],
      items:[{
        sourceId,observationId,toolId,version,name,description,category:string|null,platforms:string[],
        installed:boolean,currentVersion:string|null,installable:boolean,
        platformStatus:"supported"|"unsupported",stale:boolean,
        preference:{pinned:boolean,order:number,visible:boolean}
      }]
    }

候选唯一键是sourceId+toolId+version，不同来源同ID不合并成某个“可信最新版”。摘要没有entry/包根/Schema/requires/token，字符串只能普通文本呈现。category来自清单，未声明为空。installed只表示精确版本已安装；currentVersion为同ID当前版本。installable仅在成功且未陈旧、平台相符、精确版本未安装时为true，不表示已经验签或运行许可。平台声明为空表示未限定；支持声明不是平台验收。隐藏项仍保留，DataProvider按pinned优先、order、category、toolId、sourceId、version排序。偏好以toolId与已安装目录共享；未知字段/null/空增量及order超0..1000000拒绝。原directory.get完整已装items及directory.set-preferences只允许current成员的合同不变。

每来源最多1000候选/256KiB摘要，name256字节、description2048、category128、platforms最多16项；同来源重复ID+版本拒绝整次观察，不截断或任意选取。全库最多32来源、10000缓存候选、1MiB持久记录总字节（含配置/状态），超限事务回滚并保留旧修订。来源/偏好在当前home的SQLite独立表中，普通DataProvider KV不能伪造。重复归一配置conflict、32来源上限resource_limit；未知源not_found，删除/刷新修订冲突conflict，持久损坏/原子提交失败storage_error，字段错误invalid_input，平台不符unavailable。外部原始错误/URL/token/路径/栈不透传。

成功即使零候选也有observationId和ready；not-refreshed不能标成“没有可安装工具”。失败保留上次成功候选/observationId/observedAtMs，并status:error/stale:true，不能标成“空目录/已最新”。5分钟或时钟回拨视为陈旧，安装必须重刷。每来源15秒显式刷新节流，成功和失败同样适用；命中缓存不联网，cached:true。无后台轮询/自动重试；snapshot不扫描来源、不递增sequence。结果按sourceId+持久revision比较交换，后续刷新提交或删除使旧结果conflict，不复活已删来源；删除再添加得到新sourceId。

operation.completed.output精确回执：

    {kind:"catalog-source-added",sourceId,revision,status:"not-refreshed"}
    {kind:"catalog-source-removed",sourceId,uninstalled:false}
    {kind:"catalog-preferences-updated",toolId}
    {kind:"catalog-refreshed",sourceId,revision,status,observationId,
      attemptedAtMs,observedAtMs,stale,cached:boolean,error,itemCount}

来源不存在、修订冲突、清退池占满或持久失败等走operation.failed；来源检查失败但错误观察已保存时operation.completed.output.status是error，必须显示该错误，不能仅以completed称“刷新成功”。刷新在终态前发catalog.refreshed，data为该完整回执（外层既有sessionId/sequence不变）；其它来源写不发该事件。查询在独立受管CLI运行，来源异步等待30秒、外层Child总等待35秒；失败请求kill后最多等2秒，未确认退出仍保留Child，由drain/退出等待，不表示OS I/O已取消。共享来源检查清退池已有4个未退出Child时拒绝继续创建。本壳非invoke操作沿既有事务写屏障串行，accepted不等于已开始网络。

目录安装须完整来源/成功观察/候选身份，旧的仅toolId占位catalog请求不合法。native核当前来源、成功且未陈旧观察、候选及平台，再用固定catalog-install CLI按同来源范围重新list并精确选择ID+版本，继续原安装锁/CAS lease/签名/依赖/journal/原子提交，不借缓存绕过。来源变化/版本消失/精确版本已装会失败；成功登记实际local/GitHub来源供原tool.check-update/upgrade使用。安装/卸载/升级不暗刷来源；下次catalog.get按实际installed/current重算分类。

snapshot.settings.catalog为持久来源/最近观察摘要：state:"not-loaded"|"loaded"|"error"、sourceCount/itemCount（未加载/出错null）；加载后另有notRefreshedCount/errorCount/staleSourceCount、explicitRefreshOnly:true、maximumSources:32/maximumSourceItems:1000/maximumCachedItems:10000/maximumCachedBytes:1048576/refreshThrottleMs:15000/freshnessMs:300000。错误态含固定storage_error，不当空目录。实际snapshot只读数据库更新摘要，包含offline状态；reconciling复用最后一致快照。完整sources/items由catalog.get读取，不在snapshot复制全部清单。settings.capabilities新增5个catalog操作，settings.installSources增加catalog；snapshot.tools仍仅已安装目录。ui.mount/request禁用及frame-src none保持，目录能力不授予iframe管理/FS/凭据能力。

## 阶段16：三类贡献统一受限宿主入口（原生实施，启用门关闭）

清单原有panel/menu/tool_action都声明包内HTML entry，没有OS命令字段。本批不改清单序列化/签名字节，只把三类接入同一可信描述、UiManager、资源读取、独立caller和撤权路径。menu指可信主界面的扩展菜单位置，不是任意原生OS菜单命令；tool_action指工具详情/上下文入口。点击后的内容仍是同一受限sandbox页面，不直接调用shell/FS或宿主管理方法。前端入口渲染另接，不能以本批headless代码称GUI完整。

snapshot.uiContributions当前每项为：

    {owner:{kind:"tool"|"plugin",id},ownerVersion,contributionId,
      kind:"panel"|"menu"|"tool_action",title,
      placement:"panel"|"main-menu"|"tool-context",eligibleToolIds:string[],
      mountable:false,disabledReason:"isolation-pending"}

kind与placement一一对应；title仅文本。列表仍没有entryUrl/包根/资源路径/context/nonce/channelNonce/host/port/callerId/token。新daemon状态的ui_contribution_descriptors为Some完整列表（包括明确空数组），ui_contribution_descriptors_error为静态unavailable或省略；旧ui_panel_descriptors继续只返回panel四字段。native优先新列表，仅新字段缺失且无错误时兼容旧panel，settings.customUi.contributionSource为all-kinds/legacy-panels/unavailable，contributionsError正常null或固定unavailable。新完整列表失败不回退成旧panel成功。旧daemon只能确认旧panel视图，不能猜menu/action。offline为空；reconciling仍复用上次一致快照而非新增授权。

owner继续沿实际安装/装配身份：tool的DB current与daemon装配版本一致；plugin须启用且DB规范根/版本、实际运行完整descriptor/session及磁盘完整清单一致。每owner最多64项、ID唯一，256 owner/256总条目/512KiB描述预算；native也校验相同总条目/字节、严格ID、版本、标题512字节/目标64项与重复入口。读取不发行caller、不启动/安装/改配置。

eligibleToolIds只供tool_action选择已安装工具上下文。tool owner只允许自身；plugin只允许其可信manifest明确requires中版本匹配、已由此daemon装配且core目录实际存在的能力目标，星号或缺省空requires不产生目标。非action固定空数组。它不是授权表或全局工具列表；实际调用仍受core策略/Schema/并发/取消/审计，入口位置不扩权。

公开Operation解码/manager已接以下增量（严格拒绝未知字段）：

    {type:"ui.mount",owner,contributionId,frameId,
      contributionKind?:"panel"|"menu"|"tool_action",
      ownerVersion?:string|null,toolContext?:{toolId,version}|null}

省略contributionKind只表示旧panel；旧panel可省略ownerVersion/toolContext。menu/action必须显式提交描述的ownerVersion，精确匹配当前owner；action必须再给用户选中工具的当前toolContext，匹配DB current和daemon实际装配版本及eligibleToolIds。toolContext不接受caller/权限/路径等额外字段；非action给非null上下文拒绝。选择精确contributionId+kind，不能用旧panel请求误挂menu。

UiMountReceipt在阶段6字段上新增contributionKind、placement、toolContext（无上下文为null）。kind仍是ui-mounted；binding保持原contextId/frameId/nonce/sessionId/ownerVersion，allowedMethods保持catalog.list/catalog.describe/tool.invoke/call.cancel。ui.request/unmount、ui.feedback/revoked/closed及错误形状不改；scope来自真实owner而非toolContext自报。错kind/ownerVersion/上下文或漂移权限拒绝，畸形请求invalid_input，旧绑定/nonce重放拒绝，容量/断线/超时沿阶段6既有有界终结。

可信父页保留完整binding和toolContext.version；不能把native绑定、管理票据、host/port/callerId/包根转给iframe。三类继续复用既有MessagePort channelNonce协议，没有新增iframe方法或任意宿主动作。若父页需让插件知道选中工具，可另协调仅信息性toolId的握手扩展；当前本批未实现该frame消息扩展，不得把iframe自报值当挂载授权。

私有hub.admin.ui.mount对应新增contribution_kind（默认panel且panel序列化省略）、owner_version（可省略）、tool_context（可省略、嵌套toolId/version）；返回新增contribution_kind/tool_context同样兼容省略。旧panel请求与旧status字段缺省序列化形状保持；新menu/action若旧daemon不能返回精确kind/context，native拒绝而不降级。唯一Rust Schema导出及Python/TypeScript生成类型同步；SDK运行时不改。

kind/上下文进入实际lease身份，owner raw清单、运行session、停用/卸载或目标工具current/装配版本变化会撤权；manager读资源也重核原request/package，上下文不能跨frame/代际搬用。私有unmount ack仍仅stop.cancel，EOF与permit清退分别确认；native公开unmount显式等待本地closed/有界排空，既有最终退出失败保留句柄语义不改。超大输出可能断线，所有pending有界失败且不自动重发；log/progress不保证跨类型全局FIFO。

能力边界不变：ui.mount/ui.request固定unavailable，snapshot不广告ui能力，customUi.enabled=false，CSP frame-src none，无env旁路。代码可供禁用态入口接线，真实WebView的合法资源功能、双有效frame跨读/IPC/key/core:event、导航和端口代际仍待合规执行条件，不能因类型/页面入口已接而启用。Chrome既有policy拒绝不换入口重试；Mac/真实GUI未验。

## 阶段17：原Child当前/峰值工作集（资源字段增量，无新增操作能力）

本节覆盖阶段12“所有内存恒unknown”的源码状态。Windows新daemon通过已锁定win32job2.1.0的安全get_process_memory_info，使用真实Child原句柄读取工作集。不重开PID、不扫其它进程、不新增unsafe/依赖/权限。ProcessMeter与Child同生，记录实际spawn版本、独立runtime UUID、PID及原句柄；每次采样前后核原句柄/UUID/版本/活性，缓存命中也先核身份/活性。升级后旧runtime的样本仍由native按current版本过滤，不能串给新版本。

snapshot.tools[].resources新增/更新：

    memoryBytes:number|null             // 原Child当前WorkingSetSize，字节
    peakWorkingSetBytes:number|null     // 同一原Child生命周期PeakWorkingSetSize，字节
    memoryScope:"owned-process"|null
    memoryState:"available"|"unknown"
    memoryReason:null|静态类别

memoryBytes只表示当前工作集，包含该进程驻留的共享/私有页，不是私有分配、Job进程树总量、系统可用内存或物理独占量；不能用peak填当前值。peakWorkingSetBytes独立呈现峰值，不随一次释放就改写成当前工作集。单位均byte，不做KB/MB隐式换算；两个值来自同次安全API返回。memoryScope与CPU原有owned-process-tree不同。

memoryState独立于现有state/reason（CPU观察）：首次CPU warming-up或CPU适配不可用时，内存仍可能available；内存失败也不能隐藏真实CPU。sampledAtMs仍是本次真实观察的UTC epoch毫秒，CPU间隔继续用单调时钟。最短采样间隔1秒，命中缓存保持同一sampledAtMs/数值，128条上限和truncated语义不改。此为有界数量/频率，不保证OS同步API具有可强制取消的毫秒墙钟期限。snapshot仍只读，不启动工具/发事件/创建轮询。

身份/退出/活性不能确认时current和peak都置null，不保留旧代际内存；memoryReason为runtime-identity-mismatch/process-exited/process-liveness-unavailable。安全API失败为safe-memory-query-unavailable，计数转换失败为memory-counter-out-of-range；缺样本/旧daemon为not-sampled。外部原始OS错误/地址/路径不透传，未知与真实0不同。OS创建时间继续null，spawnObservedAtMs不冒充OS时间；非Windows适配/attached/旧daemon缺样本仍诚实unknown。

settings.resourceMonitoring.memorySupported来自可信daemon的适配声明（旧daemon缺省false），不是按宿主OS猜测、更不保证每个样本成功。该对象另有memoryKind:"working-set"、memoryPeakField:"peakWorkingSetBytes"、memoryScope:"owned-process"；osStartTimeSupported仍false，CPU来源/单核归一规则不变。没有新增Operation/receipt/capability/event，也不向iframe开放hub.admin.status。

唯一私有Rust协议在ToolResourceSample增加可省略peak_working_set_bytes/memory_scope，ManagedResourceStatus增加可省略memory_supported；缺省None且序列化省略，旧样本/status往返不添加空字段。原memory_bytes字段现在真实读取；memory_reason为null表示成功。Rust实际导出Schema55个（数量不变、既有类型增量），唯一Python生成更新两种SDK类型，SDK运行时不改。旧daemon binary本批未联测，兼容结论仅serde/Schema/源码证据。

独立内存适配准备阶段的c04唯一测试harness不等于生产接线验收；当前实际链已接hub-plugins process_memory→ProcessMeter→ProcessRuntime.resource_status→hubd status→native resources/snapshot。精确动态/产物身份见完成矩阵，本节不宣称前端显示、真实OS托盘、WebView/Mac或整08验收。UI固定禁用、CSP frame-src none和Chrome policy边界保持。


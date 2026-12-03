# HUB 插件 API

内核只定义生命周期、扩展接口、优先级注册表、会话路由和事件总线。具体网络、进程、来源和存储行为由插件提供。外部插件使用 hub.plugin.toml 声明扩展点，并通过统一协议接入。

## 生命周期

每个插件提供 id、版本和依赖 id，并实现 initialize、start、stop。PluginHost 在依赖拓扑顺序调用 initialize/start，stop 按相反顺序执行。缺失依赖或循环依赖、单个插件初始化失败、启动失败均记录为 Failed 状态，其他独立插件继续启动。依赖失败的插件不会启动。

生命周期在异步 Tokio 调度器内运行；插件需将阻塞 I/O 放进专用线程或 spawn_blocking。方法应可重复安全关闭，不应在 Drop 中等待异步操作。

## 扩展点职责

| Trait          | 职责                                                   | 调用时机                                     |
| -------------- | ------------------------------------------------------ | -------------------------------------------- |
| Transport      | accept 已建立的 RPC 连接；提供 receive/send/close 适配 | 插件启动后循环接受连接，关闭时停止接入       |
| Runtime        | 按工具 ID 按需启动进程，并等待它注册                   | 目标能力未连接时调用；必须保证重复请求幂等   |
| Source         | 列出工具目录并按 ID/版本安装工具                       | 用户安装或同步时调用                         |
| DataProvider   | 提供工具隔离的 get/set/query 存储                      | 处理 hub.data.* 请求时调用                   |
| Middleware     | 在转发能力调用前检查 InvocationContext                 | 权限、审计、限流等按顺序执行；错误会终止调用 |
| UiContribution | 声明面板/菜单/动作贡献点                               | 界面读取插件清单构建隔离 iframe              |
| Gateway        | 暴露受控的 HUB 能力给外部协议                          | 网关启动时 serve，取消令牌触发停机           |

## 注册表与优先级

ExtensionRegistry 按 ID 存放 Arc 实例；同 ID 再次注册会替换并返回旧实例。ordered 返回优先级从高到低的稳定列表，同优先级按 ID 排序。每个扩展点使用独立注册表，装配由上层 hubd 完成，hub-core 不依赖 hub-plugins。

## 会话与调用

传输层先校验会话令牌和 hub.hello，再将已认证连接及清单中的 provides/requires/events 注册到 HubCore。路由按调用方 requires 精确检查能力声明，运行 middleware，按需调用 Runtime，校验 input/output JSON Schema，再调用 ToolEndpoint。调用接收 CancellationToken；超时、取消或目标掉线分别映射为 TIMEOUT、CANCELLED、TOOL_CRASHED。进度通知和结构化调用记录通过 CoreEvent 广播。

max_concurrency 由接入层按清单模式设置：oneshot 一般为 1，daemon 使用配置上限。目标 session 自带 Tokio Semaphore；相同 daemon 会话支持并发调用。容量耗尽的调用排队并受调用超时限制。

## 事件

发布者只能发布清单中列出的主题；主题订阅由清单 requires/events 声明并经过 subscribe_events 授权。精确主题和以 .* 结尾的前缀通配符可用。订阅接收器只返回匹配主题的事件。UI 与工具都不能通过事件主题取得未授权的能力调用权限。

## 外部插件宿主

`hubd` 自动发现 HUB_HOME/plugins 下已启用插件的链接记录，读取包内 `hub.plugin.toml`，先按 `plugin.dependencies` 拓扑顺序启动。缺失依赖、依赖启动失败或循环依赖会隔离对应插件；无依赖关系的插件继续启动。停止时按逆序请求 `plugin.lifecycle.stop`。子进程退出后，hubd 清理其动态会话并按有界指数退避重启。

外部插件通过清单的 `runtime` 选择 Python、Node、exe 或 auto 兼容启动方式，`entry` 必须解析为包内文件。hubd 为每个进程生成独立随机令牌，通过 stdio 执行 `plugin.hello`、`plugin.describe` 和 `plugin.lifecycle.start`。握手核对 token、插件 ID/版本、协议主版本以及扩展点、实现 ID 和优先级；不匹配时拒绝注册。扩展调用只允许访问握手时已声明的实现。`hub dev plugin-test` 是单独的作者工具，不取代生产 hubd 宿主集成验收。

七类扩展 Trait 均可由外部会话适配。Transport 扩展将 `accept` 返回的 `connection_id` 映射为活动 RPC 连接；后续 `receive`、`send`、`close` 将 JSON-RPC 消息按 connection ID 转发给插件。生产注册表中的 transport accept 循环会把这些连接交给 hubd 的认证与路由流程。此转发和生产 middleware 子进程调用有自动化覆盖。

`PluginHost` 和 `HubCore` 保持 transport/runtime 中立，不依赖 `hub-plugins`。核心测试覆盖依赖顺序、逆序关闭、初始化失败隔离、requires 权限、超时、取消、断开、并发上限与进度/事件。Windows runtime 使用 Job Object 绑定子进程；hubd 异常退出后的孙进程检查、macOS 本机验证及其他收尾项按 `docs/plans/03-07-closeout.md` 跟踪。项目不实现 Maya、Blender 或其他宿主专用 DCC adapter。

## 在线管理与配置

hubd 使用 SQLite 的 enabled 作为持久期望，config.toml 显式插件条目是本次进程覆盖，详见 [配置优先级](configuration.md)。在线 enable/disable 经已授权管理通道串行执行；工具 token 没有管理权限。依赖仍有效启用时拒绝禁用被依赖插件，启动失败记录 error 并退避重试，禁用不会被 supervisor 拉起。

停止前取消 transport/gateway 任务，注销插件全部实现，刷新 core 的 middleware/runtime/data 装配（必要时恢复内置实现）；崩溃后清理旧会话任务，再为新进程重新注册。管理状态区分 desired/effective/runtime/error，离线不把旧快照报告成正在运行。core 通过抽象 ManagementCommand 通道请求上层，继续不依赖具体插件。

## plugin-test 基本操作一致性

测试使用随机命名空间、独立子进程与有界等待。除握手/描述/start/stop/退出外，未知操作必须返回 MethodNotFound，各扩展还执行：

| 扩展          | 基本检查                                                    |
| ------------- | ----------------------------------------------------------- |
| source        | list 能解码为工具清单；不存在的工具 install 返回业务拒绝    |
| data_provider | set/get 相同、命名空间隔离、query 找到已写数据              |
| middleware    | before_invoke 返回布尔 allow                                |
| runtime       | 不存在工具 ensure_running 返回业务拒绝；after_invoke 可执行 |
| transport     | 无效 connection 的 send/receive 返回业务拒绝                |
| gateway       | serve.start/serve.stop 可执行                               |
| ui            | 校验贡献 ID/入口；不声称已渲染 UI                           |

超时、连接断开或内部错误不算成功的业务拒绝。错误包含 `[extension.<id>.<operation>]`，例如故意破坏 data get 会报告 set-get 失败。此套件验证基本契约，不替代插件业务、真实网络或 runtime 正向启动的专用测试；生产宿主启停另由真实 hubd E2E 验证。

`hub init plugin` 产出独立 Python 模板，可通过这些基本检查；内存 data 示例不承诺跨进程持久化，作者必须替换业务逻辑。所有生成文件采用创建新文件策略，已有文件拒绝覆盖。

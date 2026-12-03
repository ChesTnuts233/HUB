# HUB 调度协议

HUB 工具、插件和命令行共享 JSON-RPC 2.0 协议。Rust 类型的唯一来源是 [hub-protocol](../crates/hub-protocol/src/lib.rs)；完整 JSON Schema 位于 [schemas](../crates/hub-protocol/schemas/)。

## 帧与大小限制

TCP 和 stdio 均使用 UTF-8 JSON Lines：每条消息一行，以 LF（\n）结束。CRLF 输入按 JSON 空白接受。帧正文不含换行符；JSON-RPC 批处理数组不作为本协议帧。大文件应传路径或 CAS blob 引用，不应塞进消息。调用方可配置单帧最大字节数；读取超限时返回明确的 FrameError::TooLarge 并丢弃该行至下一个换行，以保持后续帧同步。没有换行就 EOF 会返回 Unterminated。

请求示例：

    {"jsonrpc":"2.0","method":"hub.catalog.list","params":{},"id":1}
    {"jsonrpc":"2.0","result":{"items":[]},"id":1}

请求必须含 jsonrpc: "2.0"、非空 method 和可选 params。有 id 是请求，省略 id 是通知；通知不返回响应。响应恰含 result 或 error 之一，并回显请求 ID。ID 为整数或字符串。

## 握手和版本

连接后工具首先发送 hub.hello。启动的子进程从环境变量读取 HUB_ENDPOINT、HUB_TOKEN、HUB_TOOL_ID、HUB_INVOCATION_ID；附着工具从 <HUB_HOME>/run/endpoint.json 发现端点。令牌由传输层校验，HUB 再校验工具身份和安装状态。

    {"jsonrpc":"2.0","method":"hub.hello","params":{"token":"<session-token>","tool_id":"com.example.exporter","version":{"major":1,"minor":3}},"id":"hello-1"}
    {"jsonrpc":"2.0","result":{"version":{"major":1,"minor":2},"session_id":"s-123"},"id":"hello-1"}

同主版本兼容，协商值为两端支持版本中较低的次版本。主版本不同必须拒绝握手，返回 PROTOCOL_VERSION_MISMATCH（-32009）；对端高次版本选择本端次版本，对端低次版本选择对端值。

## 方法

所有 hub.* 是工具到 HUB 的请求；tool.* 是 HUB 到工具的请求。带通知标记的方法可使用省略 ID 的 JSON-RPC 通知。

| 方法 | 参数 | 返回值/行为 |
|---|---|---|
| hub.hello | HelloParams: token, tool_id, version | HelloResult: version, session_id |
| hub.register | RegisterParams: provides[]（能力 name, description, streaming） | EmptyResult |
| hub.invoke | InvokeParams: capability, input, 可选 timeout_ms | InvokeResult: output；流式进度通过 $/progress |
| hub.cancel | CancelParams: invocation_id | EmptyResult |
| hub.event.publish | EventPublishParams: topic, data | EmptyResult |
| hub.event.subscribe | EventSubscribeParams: topic，支持精确主题或 prefix.* | EmptyResult |
| hub.data.get | DataGetParams: key | JSON 值；键不存在时由 provider 约定为 null |
| hub.data.set | DataSetParams: key, value | EmptyResult |
| hub.data.query | DataQueryParams: provider 定义的 query | DataQueryResult: items[] |
| hub.catalog.list | CatalogListParams: 可选 category | CatalogListResult: items[] (id, name, 可选 description) |
| hub.catalog.describe | CatalogDescribeParams: capability | CatalogDescribeResult: capability, description, input_schema, output_schema |
| tool.invoke | ToolInvokeParams: invocation_id, capability, input | InvokeResult: output |
| tool.cancel | ToolCancelParams: invocation_id | EmptyResult |
| tool.shutdown | ShutdownParams: 可选 reason | EmptyResult |
| $/progress | ProgressParams: invocation_id, progress（0–1），可选 message | 通知；不响应 |
| $/log | LogParams: invocation_id, level, message | 通知；不响应 |
| $/event | EventParams: topic, publisher, data | 通知；不响应 |
| plugin.hello | PluginHelloParams: token, plugin_id, version, protocol | PluginHelloResult: protocol, session_id |
| plugin.describe | PluginDescribeParams: implementations[]（extension, id, priority） | EmptyResult |
| plugin.lifecycle | PluginLifecycleParams: action（start 或 stop） | EmptyResult |
| plugin.extension.invoke | ExtensionInvokeParams: extension, implementation_id, operation, input | ExtensionInvokeResult: output |

外部插件使用独立的插件令牌和 `plugin.hello` 建立会话；握手后必须以 `plugin.describe` 提交与 `hub.plugin.toml` 相符的扩展实现声明。扩展请求使用扩展点 ID、操作名和 JSON 输入/输出。`hubd` 根据 manifest runtime 和 entry 启动插件进程，令牌不与工具会话共享。握手检查 token、插件身份/版本、协议主版本和完整实现声明；仅声明实现可被调用。运行时会按 plugin.dependencies 启动，并在崩溃后清理连接、退避重启。

外部 Transport 的 `accept` 操作返回 `connection_id`。HUB 用该 ID 将 `receive`、`send` 和 `close` 操作映射为活动 JSON-RPC 连接，并将连接送入与内置 TCP/stdio 相同的认证和调用路由。`hub-plugins` 对所有七类扩展提供适配，`hub-core` 不依赖具体插件 crate。

业务流程：A 发送 hub.invoke，HUB 校验会话、清单 requires、权限中间件和 input schema；按需启动目标工具并发送 tool.invoke；目标返回值按 output schema 校验后回传。进度、日志与事件通过通知转发。调用超时或取消时 HUB 向目标发送 tool.cancel。

调用与进度示例：

    {"jsonrpc":"2.0","method":"hub.invoke","params":{"capability":"com.example.exporter.export","input":{"path":"scene.fbx"},"timeout_ms":60000},"id":12}
    {"jsonrpc":"2.0","method":"tool.invoke","params":{"invocation_id":"inv-9","capability":"com.example.exporter.export","input":{"path":"scene.fbx"}},"id":"target-9"}
    {"jsonrpc":"2.0","method":"$/progress","params":{"invocation_id":"inv-9","progress":0.5,"message":"处理中"}}
    {"jsonrpc":"2.0","result":{"output":{"written":true}},"id":"target-9"}
    {"jsonrpc":"2.0","result":{"output":{"written":true}},"id":12}

## 错误

错误响应使用 JSON-RPC 标准字段；data 可携带可读字段路径和细节。通知不得返回错误响应。

| 代码 | 名称 | 含义 |
|---:|---|---|
| -32700 | PARSE_ERROR | JSON 无法解析 |
| -32600 | INVALID_REQUEST | JSON-RPC 请求结构无效 |
| -32601 | METHOD_NOT_FOUND | 方法不存在 |
| -32602 | INVALID_PARAMS | 参数无效 |
| -32603 | INTERNAL_ERROR | 未分类的内部错误 |
| -32001 | TOOL_NOT_FOUND | 工具不存在 |
| -32002 | CAPABILITY_NOT_FOUND | 能力不存在 |
| -32003 | PERMISSION_DENIED | 调用或管理权限不足 |
| -32004 | TIMEOUT | 调用超时 |
| -32005 | CANCELLED | 调用已取消 |
| -32006 | TOOL_START_FAILED | 工具启动失败 |
| -32007 | TOOL_CRASHED | 工具异常退出 |
| -32008 | TOOL_UNAVAILABLE | 工具当前不可用 |
| -32009 | PROTOCOL_VERSION_MISMATCH | 主版本不兼容 |
| -32010 | OFFLINE_UNAVAILABLE | 离线时操作不可用 |
| -32011 | SCHEMA_VALIDATION_FAILED | 能力输入或输出不符合 JSON Schema |

    {"jsonrpc":"2.0","error":{"code":-32011,"message":"实例不符合 JSON Schema：/path: ...","data":{"path":"/path","detail":"..."}},"id":12}

## Schema 与兼容性

类型定义通过 schemars 导出至 crates/hub-protocol/schemas。运行 cargo run -p hub-protocol --example schemas 生成，CI 执行同一命令加 --check 检查快照。能力 input/output 文件是 JSON Schema；validate_capability_input 和 validate_capability_output 在错误码中保留实例路径。协议类型更新必须同步重新生成快照；SDK 类型生成器以这些文件为唯一来源。

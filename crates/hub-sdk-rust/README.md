# HUB Rust SDK

SDK 复用 `hub-protocol`，使用 Tokio。`HubClient::connect_from_env()` 支持 `HUB_ENDPOINT`（地址或 endpoint.json）、`HUB_TOKEN`、`HUB_TOOL_ID`；仅有 `HUB_HOME` 时读取 `run/endpoint.json`。端点文件重连会读取新端口/令牌，恢复能力和事件订阅，不重放失败的业务请求。

```rust,ignore
use hub_sdk_rust::{HubClient, hub_protocol::CapabilityDescriptor};

let hub = HubClient::connect_from_env().await?;
hub.capability(
    CapabilityDescriptor { name: "echo".into(), description: "回显".into(), streaming: true },
    |input, ctx| async move {
        ctx.check_cancelled()?;
        Ok(input)
    },
);
hub.register_capabilities().await?;
```

`call` 返回共享 `InvokeResult` 的 JSON 表示（含 output）；`call_with_options` 额外接收 `Cancellation`、进度/日志回调。超时、主动取消和 drop 调用 future 均清理等待项并发送取消。回调应快速返回；业务处理器独立执行，可嵌套调用。处理器返回 `RpcError`，代码和 data 原样保留；panic 映射为内部错误。

用 `connect_stdio(token, tool_id)` 连接 stdin/stdout，或 `from_io` 接入自定义异步读写流。stdout 只写协议。stdio EOF 结束连接；TCP 自动发现接口才会持续重连。固定地址的 `connect` 不自动重连。使用 `session_id()` 获取重连后的会话，`is_connected()` 与 `wait_connected(timeout)` 查询恢复状态，`close()` 停止重连。

`cargo test -p hub-sdk-rust` 覆盖内存流和真实回环 TCP 端点重启。完整示例在 `examples/rust-daemon`。

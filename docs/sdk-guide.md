# SDK 接入指南

三套 SDK 使用共享 JSON-RPC 2.0 行帧协议。工具须先在清单声明能力、依赖与事件权限，SDK 注册描述符不替代清单和 Schema 校验。详见 [协议](protocol.md)、[清单](manifest.md)。本阶段不做宿主专用 DCC adapter。

## 发现与生命周期

- 工具身份由 HUB_TOOL_ID 提供。HUB_ENDPOINT 为 host:port 时同时设置 HUB_TOKEN。
- HUB_ENDPOINT 也可为 endpoint.json 路径；未设置时读取 HUB_HOME/run/endpoint.json。文件模式每次重连重读地址和令牌，文件令牌优先于环境旧令牌；Python 显式构造参数 token 仍优先。未配置 endpoint/home 时返回配置错误，不猜测用户目录。
- Python 用 HubClient(reconnect=True) 开启重连；Rust 的 connect_from_env / connect_from_endpoint_file、TypeScript 两个自动发现入口默认重连。固定地址 Rust connect 和手动 TypeScript handshake 不自动重连。
- 断线立即使挂起调用失败，旧处理器取消信号置位；恢复握手、注册、订阅后才开放新调用。不重放业务请求，避免写操作重复执行。调用方应等待恢复后决定是否重新发起业务请求。
- stdio：Python 显式构造 HubClient(endpoint="stdio", token=..., tool_id=...)；Rust 用 connect_stdio；TypeScript 将 StdioLineTransport 传入 handshake。环境发现入口也支持 HUB_ENDPOINT=stdio。运行时仍可能注入 TCP endpoint，因此清单与工具代码须同时选择 stdio。stdout 仅承载协议，业务输出写 stderr。管道 EOF 为终态，不重连原管道。

## Python

运行时与 wheel 构建后端仅使用标准库，最低 Python 3.7。开发工具是可选 extras，不是运行时依赖。将 sdks/python/src 放入 PYTHONPATH，或者复制 sdks/python/single_file/hub_sdk.py 到工具目录即可导入。

```python
from hub_sdk import HubClient

hub = HubClient(reconnect=True)

@hub.capability("echo", description="回显", streaming=True)
def echo(payload, context):
    context.raise_if_cancelled()
    context.progress(1.0, "完成")
    context.log("info", "已完成回显")
    return payload

hub.connect()
hub.serve_forever()
```

call(capability, payload, timeout=30, progress=..., cancellation=threading.Event(), log=...) 返回业务 output；request 返回原始协议结果。call_async 支持 asyncio，取消 Task 会转发 hub.cancel。HubError.code / .data 保留协议错误。超时/取消分别使用 -32004 / -32005，断线使用 -32008。处理器须协作检查取消，SDK 不强制终止任意 Python 函数。

事件用 publish_event / subscribe_event；数据用 data_get / data_set / data_query。oneshot 应先 connect(once=True)，再 serve_forever(once=True)，避免首次调用与 once 设置竞态。

在主线程创建 MainThreadScheduler，传给 HubClient(scheduler=scheduler)，主线程定期 scheduler.drain()。网络线程只投递处理器；错误线程调用 drain 会被拒绝。已取消的排队任务在执行前再次检查取消。

```sh
python sdks/python/tools/build_single_file.py
python sdks/python/tools/build_single_file.py --check
```

包与单文件运行同一套标准库 unittest 行为测试；测试版本和证据见 [Plan 06 报告](plans/reports/06.md)。

在仓库根目录用目标解释器运行 `python -I -B sdks/python/tools/run_tests.py package`，其余分发选择 `single-file`、`wheel --wheel <target 内的 wheel>` 或 `installed --site-dir <target 内的安装目录>`。执行器为每轮测试创建独立 HUB_HOME/TMP/TEMP；Python3.7.9、3.12.13、3.14.4 均已运行上述四种形态，每组17tests。各解释器的 wheel 均已用 `uv pip install --offline --no-deps --target ...` 实际安装到 target 后执行同一套测试，未将3.14.4称为已确认最新发布。

## Rust

依赖 hub-sdk-rust 和 Tokio，协议类型直接复用 hub_sdk_rust::hub_protocol。

```rust,ignore
use hub_sdk_rust::{HubClient, hub_protocol::CapabilityDescriptor};

let hub = HubClient::connect_from_env().await?;
hub.capability(
    CapabilityDescriptor { name: "echo".into(), description: "回显".into(), streaming: true },
    |input, context| async move {
        context.check_cancelled()?;
        Ok(input)
    },
);
hub.register_capabilities().await?;
```

call 返回原始协议结果（含 output）；call_with_options 增加 Cancellation 和进度/日志回调。drop 调用 future 也会发送取消。处理器返回 Result<Value, RpcError>，context 可上报进度、日志和等待取消。业务 panic 映射为内部错误；协议读循环独立于处理器，支持嵌套调用。

事件用 publish_event / on_event / subscribe_event，数据用 data_*。session_id() 获取最新会话，is_connected() / wait_connected(timeout) 查询恢复状态，close() 停止连接和重连。旧公开 session 字段改为访问器，避免重连后读到旧值。可编译示例见 examples/rust-daemon，现依赖真实 SDK。

## TypeScript

入口为 sdks/typescript/src/index.ts，面向 Node。保持仓库约定 Node22.14.0；该版本直接导入 .ts 须加 --experimental-strip-types，或由应用构建器编译。仓库根目录 pnpm --filter @hub/sdk test 和 pnpm test 均通过 SDK package 脚本自动携带此 flag，已在22.14.0实际运行。浏览器不在范围。

配置 HUB_ENDPOINT/HUB_TOKEN/HUB_TOOL_ID 后，从仓库根目录执行 node --experimental-strip-types examples/node-tool/main.mjs。已在22.14.0实际启动示例并验证握手、注册、进度与能力输出；可用 python -I -B examples/node-tool/smoke.py --node <node可执行文件> 重现。该脚本仅使用 target 内临时目录和受控 TCP 对端，不等同真实 hubd 联调。类型剥离的 ExperimentalWarning 是该 Node 版本的正常提示。

```ts
import { connectFromEnvironment } from "./sdks/typescript/src/index.ts";

const hub = await connectFromEnvironment();
hub.capability("echo", async (payload, context) => {
  context.throwIfCancelled();
  await context.progress(1.0, "完成");
  return payload;
});
await hub.registerCapabilities();
```

invoke(capability, input, timeoutMs, onProgress, signal) 返回原始协议结果（含 output）；request 接收 RequestOptions，提供超时、AbortSignal、进度与日志回调。HubRpcError.code / .data 保留业务错误。处理器通过 context.signal 响应取消，也可抛出 HubRpcError，不会阻塞协议读循环。

事件用 publish / subscribe，数据用 dataGet / dataSet / dataQuery。isConnected / waitConnected / sessionId 反映当前连接。手动传输可调用 setReconnect(factory)，factory 须返回新的 transport/token/toolId。close() 停止恢复并关闭当前和恢复中的传输。

## 共享类型与验证边界

Python 与 TypeScript 类型由同一个标准库脚本读取 crates/hub-protocol/schemas/*.schema.json 生成。生成器记录语义 Schema SHA256，拒绝同名冲突，支持 --check。Rust 直接依赖共享 crate，不复制合同。

```sh
python sdks/python/tools/generate_protocol.py
python sdks/python/tools/generate_protocol.py --check
```

生成文件不手工格式化：Python 生成文件由 Ruff 排除，TypeScript 生成声明保留确定性格式。源码、生成器和测试仍遵循仓库格式约定。生成类型用于开发与序列化，不替代 HUB 的运行时 Schema 校验。

发送背压有有限等待：Rust 使用独立写任务保持帧完整，写失败通知读循环并进入断开处理；Python/TypeScript 写超时将原连接标为关闭，不在半帧后复用。外部传入的 stdio/streams 由调用方管理底层资源，SDK 不强制关闭进程 stdin/stdout；自定义阻塞流仍须由其所有者解除阻塞。

C10/C11 测试包含真实回环 TCP 端点更换与令牌更新、内存流/stdio adapter、握手错误、能力处理、调用、取消、超时、事件和断开清理。对端是受控协议 mock，不等同于 C12 三套 SDK 经真实 hubd 的三角互调。macOS 与真实 HUB 三角验收单独记录，不用 Windows mock 结果替代。

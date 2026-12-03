# HUB Python SDK

Python 3.7+，运行时和 PEP 517 wheel 构建均只使用标准库。

Windows 已实测 Python 3.7.9、3.12.13、3.14.4：包、单文件、wheel 与离线安装目录各通过同一套 17 项标准库测试。记录精确版本，不将某个版本称为已确认的最新发布；macOS 仍待实际验证。

```python
from hub_sdk import HubClient

hub = HubClient(reconnect=True)

@hub.capability("echo", description="回显", streaming=True)
def echo(payload, context):
    context.raise_if_cancelled()
    context.progress(1.0, "完成")
    return payload

hub.connect()
hub.serve_forever()
```

设置 `HUB_TOOL_ID`，以及 `HUB_ENDPOINT=host:port` + `HUB_TOKEN`，或设置 `HUB_ENDPOINT` 为 endpoint.json 路径。也可仅设置 `HUB_HOME`，从 `run/endpoint.json` 读取端点。重连时重新读取地址和文件令牌，恢复能力与事件订阅；不重放已失败的调用。显式构造参数优先于环境，endpoint 文件中的 token 默认优先于环境 token。

`HUB_ENDPOINT=stdio` 使用 stdin/stdout；也可向构造器传入二进制 `streams=(reader, writer)`。stdio EOF 视为结束，不重连同一条管道；stdout 只写协议，业务输出用 stderr。调用 `connect(once=True)` 后可用 `serve_forever(once=True)` 实现 oneshot。

`call(..., timeout=30, progress=..., cancellation=threading.Event(), log=...)` 同步调用返回业务 output；`request` 返回原始协议结果。超时和取消发送 `hub.cancel`；断开连接立即唤醒等待者。`call_async` 被 asyncio 取消时也会转发取消。处理器通过上下文协作式检查取消，不能强行终止任意 Python 函数。

在主线程创建 `MainThreadScheduler()` 并传给 `HubClient(scheduler=...)`，主线程定期 `scheduler.drain()`；网络线程只投递任务。错误线程执行 drain 会失败。此接口不依赖任何宿主 SDK。

单文件：将 `single_file/hub_sdk.py` 放入工具目录即可 `import hub_sdk`，无需安装。修改源码后运行 `python tools/build_single_file.py`；用 `--check` 检查一致性。协议类型在 `protocol_generated.py` 中，运行 `python tools/generate_protocol.py --check` 对照共享 Schema。

在仓库根目录用目标解释器运行 `python -I -B sdks/python/tools/run_tests.py package`；将最后参数换成 `single-file` 或 `wheel --wheel target/06-backend-python-dist/hub_sdk-0.1.0-py3-none-any.whl` 验证对应分发。测试自动隔离 HUB_HOME/TMP/TEMP 到项目 target，无需 pytest。离线安装后的验证可用 `installed --site-dir target/06-sdk-installed37`，安装目录必须位于 target。完整接入见 `docs/sdk-guide.md`。

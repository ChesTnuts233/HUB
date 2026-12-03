# Plan 06：SDK

## 目标

提供 Python、Rust、TypeScript 三套 SDK 和一组示例工具，让工具用几行代码就能提供能力和调用别人。

## 前置

Plan 02。联调和验收需要 plan 04。当前实施范围不包含宿主专用 DCC 集成。

## 共同要求

三套 SDK 提供一致的概念：

- 连接：自动从环境变量或 `endpoint.json` 发现 HUB，完成握手。
- 提供能力：注册处理函数；处理函数可上报进度、写日志、响应取消。
- 调用能力：同步和异步两种方式，支持超时、取消、进度回调。
- 事件：发布与订阅。
- 数据：`hub.data.*` 的封装。
- 错误：协议错误码映射为各语言的异常或错误类型。
- 断线重连：`daemon` 和 `attached` 工具在 HUB 重启后自动重连并重新注册。

## 范围

### Python SDK（`sdks/python`）

- 只依赖标准库，最低支持 Python 3.7。
- 网络层用线程加阻塞套接字实现，不要求宿主有事件循环；另提供 asyncio 接口供普通脚本使用。
- 用装饰器声明能力，例如 `@hub.capability("export")`。
- 主线程调度器：提供可替换的通用调度器，将处理函数投递给调用方指定的主线程队列；不绑定任何 DCC SDK。
- 单文件分发：除了常规包，另产出一个合并后的单文件版本，供嵌入式 Python 环境使用。
- 类型：从 `hub-protocol` 导出的 Schema 生成类型定义。

### Rust SDK（`crates/hub-sdk-rust`）

- 直接复用 `hub-protocol` 的类型。
- 基于 tokio 的异步接口。

### TypeScript SDK（`sdks/typescript`）

- 面向 Node 运行时。
- 类型从 Schema 生成。

### 示例（`examples/`）

- `py-oneshot`：Python 脚本工具，提供一个能力。
- `py-caller`：Python 工具，调用上一个工具并显示进度。
- `rust-daemon`：Rust 常驻工具，提供一个流式进度的能力。
- `node-tool`：TypeScript 工具。
- `attached-tool`：不依赖具体宿主的 attached 模式工具，演示 endpoint 发现、握手和能力注册。

## 不在范围

代码生成（plan 05）；浏览器端 SDK。

## 交付物

- 三套 SDK 及各自的 README 和接口文档。
- 示例工具。
- `docs/sdk-guide.md`：从零接入的步骤，三种语言各一节。

## 验收标准

- 每套 SDK 的单元测试：握手、提供能力、调用、取消、超时、事件、重连。
- 跨语言集成测试：Python 调 Rust、Rust 调 TypeScript、TypeScript 调 Python，两个平台都通过。
- Python SDK 在 3.7 和当前最新版本上都通过测试，且安装时不拉取任何第三方包。
- 通用主线程队列由 SDK 单元测试验证投递和执行线程；本阶段不进行 DCC 宿主手动验收。

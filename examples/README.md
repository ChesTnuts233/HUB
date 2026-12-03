# SDK 示例

示例均使用通用 HUB 协议，不依赖 Maya、Blender 或其他 DCC 宿主。Python 示例可通过 `PYTHONPATH=sdks/python/src` 加载标准库 SDK；Node 示例使用 `sdks/typescript/src` 的 TCP adapter。

- `py-oneshot`：连接并注册 `echo`，处理一个调用后退出。
- `py-caller`：调用 `py-oneshot`，并展示进度回调。
- `attached-tool`：通用外部进程主动连接示例。
- `node-tool`：通过 endpoint 文件连接并调用其他能力。
- Node22.14.0 启动命令：`node --experimental-strip-types examples/node-tool/main.mjs`。设置 HUB_ENDPOINT/HUB_TOKEN/HUB_TOOL_ID 后启动；受控 TCP 验收用 `python -I -B examples/node-tool/smoke.py --node <node可执行文件>`，已实测握手、注册、进度和能力输出。
- `rust-daemon`：使用 `hub-sdk-rust` 提供进度回显，断线后恢复注册。
- `integration`：真实 hubd 三语言三角互调、提供方取消与重启恢复，运行方法见 [说明](integration/README.md)。

三套 SDK 均提供 TCP、stdio、能力处理、取消与端点重连接口。示例都依赖 SDK；Schema 仍由工具清单声明，SDK 的注册描述符不能绕过清单授权。stdio 工具应显式选择 SDK 的 stdio 接口，将业务日志写到 stderr。三语言真实 HUB 三角互调与双平台运行是 C12 的独立验收项，不能用 SDK mock 测试替代。

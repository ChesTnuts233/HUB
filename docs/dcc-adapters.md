# DCC 运行时适配器

每个 DCC 宿主需要独立 adapter：发现用户已安装的宿主及版本、验证清单 runtime.host/runtime.host_versions、按宿主约定部署启动脚本、在宿主启动后使用 HUB_ENDPOINT/HUB_TOKEN/HUB_TOOL_ID 完成握手，并将仅允许主线程执行的调用投递到宿主调度器。

新增 adapter 的实现步骤：

1. 在 runtime 扩展点中实现宿主发现、版本解析和启动脚本部署。
2. 通过清单校验限定宿主 ID 与版本范围；禁止执行清单包目录外的脚本。
3. 用宿主官方主线程 API 实现队列调度器；网络线程只解码和转发，不触碰场景对象。
4. 建立模拟宿主进程集成测试，覆盖启动、TCP 握手、注册、调用、取消和宿主退出。
5. 在真实宿主环境验证场景查询，并记录宿主版本、操作步骤和结果。

## 当前支持状态

当前 Plan 02–08 范围明确不包含宿主专用 DCC adapter；本仓库不声明支持 Maya、Blender 或其他具体宿主，也不部署宿主启动脚本。文档仅描述未来 adapter 的接口约束。通用 attached 握手、host metadata 和可替换主线程队列仍可供未来实现复用；普通 exe/node/Python 进程运行不依赖宿主 adapter。

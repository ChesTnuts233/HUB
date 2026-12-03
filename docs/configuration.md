# hubd 配置

hubd 启动时读取 `<HUB_HOME>/config.toml`。文件不存在使用下列默认值；修改后重启生效。生产 `HUB_HOME` 可设为任意有权限的目录，测试路径限制只约束测试执行器。

```toml
idle_timeout_ms = 900000
log_level = "info"
source_archive_max_bytes = 8657043456

# 可选：已登记外部插件在本次 daemon 中的显式约束
[plugins]
# "com.example.guard" = false
```

| 字段              | 默认值   | 校验与效果                                                                                                                         |
| ----------------- | -------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `idle_timeout_ms` | `900000` | 整数，1–86400000 毫秒；ProcessRuntime 在最后一次调用后回收空闲 daemon 工具，不是让 hubd 本身空闲退出                               |
| `log_level`       | `info`   | `trace/debug/info/warn/error/off`；过滤 SDK 结构化日志和运行时输出，stdout 按 info、stderr 按 error；关键 hubd 启动/运行错误仍报告 |
| `plugins.<id>`    | 无覆盖   | 布尔；键为已登记外部插件 ID，ASCII 字母、数字、点、连字符；内置 TCP/stdio/process/SQLite 基础装配不由此表管理                      |

未知字段、错误类型、非法级别和范围被拒绝，错误带配置路径或字段。未登记的插件 ID 使 daemon 启动失败，先 `hub dev link <目录>`。后台错误见 `<HUB_HOME>/logs/hubd.log`。`hub status --json` 的 `configuration` 显示当前 daemon 的实际参数。

## 状态与优先级

归档下载字段 `source_archive_max_bytes` 默认8657043456字节，允许1–8657043456，只能收紧既有归档上限。CLI每次安装/升级读取；GitHub在HTTP接收阶段逐块计数并写独占临时文件，本地归档及后续解包共用该压缩尺寸边界。解压后单文件/总大小、文件数等CAS限额继续有效。超长Content-Length先拒绝，缺失长度或chunked响应以实际收到的字节计数；协议截断、网络错误和取消不发布归档。

SQLite `plugin_state.enabled` 是唯一持久化期望状态（`desired_enabled`）。文件中的显式条目优先确定本次进程的 `effective_enabled`，不会改写数据库期望；没有文件覆盖时使用数据库。旧插件 JSON 仅在数据库没有该记录时单向导入，不双写。新开发链接默认启用，重复链接保留已存的期望。

`hub plugin enable/disable <id>` 在在线时经引导令牌管理会话交给 hubd 串行执行，离线时使用相同配置与依赖约束写 SQLite。与文件显式约束冲突时返回 InvalidParams，先修改配置再重启。禁用仍被有效启用插件依赖的对象会拒绝；启用要求依赖已有效启用，实际失败或依赖环在状态中可见。

在线状态包含 `desired_enabled`、`effective_enabled`、`config_override`、`runtime_state`、`error`。运行状态为 `starting/running/disabled/failed`；离线查询显示 `stopped`，不会把数据库中的旧 running 快照当成活进程。启动失败保留期望并退避重试，CLI 返回 ToolStartFailed（115）；禁用后不重启，崩溃恢复重新注册实现及 transport/gateway 任务。管理等待有20秒上限，超时后应查询实际状态，已经持久化的期望不会因调用方断开自动撤回。

工具通过 DataProvider 消费的命名空间配置仍在 SQLite，属于业务数据；不与本文件的 daemon 装配字段互为回写来源。安装的目录/current/版本登记继续遵守 [存储事务](storage.md)。

## 管理权限

`hub.admin.status`、`hub.admin.plugin.set`、`hub.admin.stop` 仅授予传输层已经核对引导令牌的管理会话。普通工具令牌即使成功认证也返回 PermissionDenied；仅使用 `com.hub.cli` 身份字符串不能获得权限。管理 notification 不执行副作用，参数严格校验。合同来自共享协议 Schema；core 只分发抽象管理任务，上层 hubd 执行插件操作。

Windows 实际配置、日志过滤、空闲 PID 回收、在线启停及权限负例已验证。macOS 和远端 CI 尚未实际运行，CI 接线不等于平台验收。

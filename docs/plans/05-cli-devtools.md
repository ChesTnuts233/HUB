# Plan 05：命令行与开发工具

## 目标

实现 `hubd` 守护进程和 `hub` 命令行，让 HUB 在没有图形界面时完整可用，并为 Skill 提供确定性的生成和校验命令。

## 前置

Plan 04。安装相关的子命令依赖 plan 07，可先留接口，07 完成后接上。

## 范围

### `hubd`

- 装配内核与全部内置插件并运行。
- 单实例：同一个 `HUB_HOME` 只允许一个实例，用锁文件保证。
- 配置文件 `<HUB_HOME>/config.toml`：启用哪些插件、空闲回收时间、日志级别等。
- 提供一组管理用的 JSON-RPC 方法（`hub.admin.*`），供 `hub` 命令行和 Tauri 外壳使用；只有持引导令牌的连接可调用。

### `hub` 命令

| 命令 | 作用 |
|---|---|
| `hub status` | 守护进程、已连接工具、插件状态 |
| `hub start` / `hub stop` | 启动或停止守护进程 |
| `hub list` | 已安装的工具与能力 |
| `hub describe <能力名>` | 能力的说明与输入输出 Schema |
| `hub call <能力名> --input <json 或 @文件>` | 发起调用，进度输出到标准错误，结果输出到标准输出 |
| `hub events <主题>` | 订阅并打印事件 |
| `hub logs [工具]` | 查看日志 |
| `hub install` / `upgrade` / `rollback` / `uninstall` | 工具管理，实现见 plan 07 |
| `hub plugin list` / `enable` / `disable` | 插件管理 |

- 所有命令支持 `--json` 输出，便于脚本和 AI 解析。
- 退出码约定：0 成功，1 一般错误，2 参数错误，其余与协议错误码一一对应并写入文档。
- `hub call` 在守护进程未运行时自动拉起它。

### 开发工具

| 命令 | 作用 |
|---|---|
| `hub init tool --runtime <kind> --mode <mode>` | 生成工具骨架：清单、入口、示例能力、Schema |
| `hub init plugin --extension <扩展点>` | 生成外部插件骨架 |
| `hub codegen client <能力名或工具 id> --lang <python\|ts\|rust>` | 生成带类型的调用桩 |
| `hub codegen provider --lang <python\|ts\|rust>` | 按当前目录清单生成能力提供方骨架，重复运行不覆盖已有业务代码 |
| `hub dev validate [路径]` | 校验清单和 Schema，输出带位置的错误和修复建议 |
| `hub dev link [路径]` | 把本地工具目录登记为已安装（开发模式），不复制文件 |
| `hub dev call <能力名>` | 调用并打印完整的请求、响应、耗时、双方日志 |
| `hub dev plugin-test [路径]` | 对外部插件跑该扩展点的一致性测试套件 |

- 代码生成的模板放在 `hub-cli` 内，以文件形式组织，方便后续增加语言。
- 生成的代码必须能通过对应语言的 lint。

## 不在范围

图形界面；打包发布命令 `hub publish`（plan 09 之后在 plan 14 中补）。

## 交付物

- `hub-cli` crate，产出 `hub` 和 `hubd` 两个可执行文件。
- `docs/cli.md`：全部命令、参数、退出码。

## 验收标准

- 端到端测试：`hub init tool` 生成的 Python 工具，不改任何代码即可 `hub dev validate` 通过、`hub dev link` 后被 `hub call` 调用成功。
- `hub codegen client` 生成的三种语言的桩代码都能编译或通过类型检查。
- `hub dev validate` 对每类清单错误都给出指向具体字段的提示。
- `hub dev plugin-test` 能判定一个故意写错的示例插件不通过，并指出失败的用例。
- 同一个 `HUB_HOME` 下启动第二个 `hubd` 会失败并给出明确提示。

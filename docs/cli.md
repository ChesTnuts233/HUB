# HUB CLI

CLI 由 hub 和 hubd 两个可执行程序组成。HUB_HOME 默认为用户目录下的 .hub，可用同名环境变量覆盖。

## 命令

所有已实现命令均可使用全局 --json，放在命令前后均可。

| 命令                                                            | 参数                                         | 当前行为                                                          |
| --------------------------------------------------------------- | -------------------------------------------- | ----------------------------------------------------------------- |
| hub status                                                      | 无                                           | 实时RPC查看hubd、在线能力、连接工具和插件状态                     |
| hub start / stop                                                | 无                                           | 启动hubd；stop经引导令牌管理RPC正常关闭                           |
| hub list                                                        | 无                                           | 合并SQLite current安装目录与开发链接，含能力；同ID开发链接优先    |
| hub describe <能力>                                             | 能力全名                                     | 查询说明和输入/输出Schema，已安装但未运行的能力也可查             |
| hub call <能力> --input <JSON或@文件>                           | 输入值可省略                                 | 自动启动hubd，跨进程调用，结果stdout、进度stderr                  |
| hub events <主题> [--once]                                      | 精确或通配主题                               | 订阅事件；JSON每事件一行，--once收到一条退出                      |
| hub logs [工具]                                                 | 可选工具ID                                   | 读取hubd收集的工具stdout/stderr及SDK日志                          |
| hub init tool --runtime <运行时> --mode <模式> [路径]           | python、exe、node；oneshot、daemon、attached | 生成清单/Schema/入口；dcc因无宿主适配器而拒绝                     |
| hub init plugin --extension <扩展点> [路径]                     | 扩展点                                       | 生成清单与可运行Python示例                                        |
| hub codegen client <能力或工具ID> --lang <语言> [--output 目录] | python、ts、rust                             | 当前清单或运行目录生成带类型调用桩                                |
| hub codegen provider --lang <语言> [--output 目录]              | python、ts、rust                             | 按当前清单生成独立提供方文件，不覆盖业务入口                      |
| hub dev validate [路径]                                         | 清单目录/文件                                | 校验清单及Schema，错误指向字段/文件并给建议                       |
| hub dev link [路径]                                             | 工具或插件目录                               | 登记开发链接，不复制文件                                          |
| hub dev call <能力> --input <JSON>                              | 能力、输入                                   | 输出请求/响应/耗时/调用方与目标日志JSON                           |
| hub dev plugin-test [路径]                                      | 插件目录                                     | 真实stdio身份/描述/生命周期及扩展基本操作检查，错误含具体失败用例 |
| hub plugin list                                                 | 无                                           | 在线显示desired/effective/runtime/error；离线不把旧快照当活进程   |
| hub plugin enable / disable <ID>                                | 插件ID                                       | SQLite持久desired；在线实际启停/注册注销，配置及依赖冲突拒绝      |
| hub install <来源>                                              | 本地目录/归档或GitHub URL，可含#ref          | CAS/签名/SQLite事务安装；清单需唯一，同版本不可覆盖               |
| hub upgrade <ID>                                                | 工具ID；来源由HUB_SOURCE指定                 | 从本地来源或GitHub URL选择新版本；版本不高于当前时无操作          |
| hub rollback <ID>                                               | 工具ID                                       | 切换到已登记最近历史版本                                          |
| hub uninstall <ID>                                              | 工具ID                                       | 暂存目录、提交删除记录、清理全部已安装版本                        |
| hub store gc                                                    | 无                                           | 恢复journal后从已安装artifact根清理未引用CAS对象                  |
| hub store verify                                                | 无                                           | 重算哈希、报告损坏对象                                            |
| hub login / logout / whoami                                     | login需要Server地址                          | Plan11接入前返回未实现错误                                        |
| hub pack [路径] / publish --dry-run / --server / --github       | 选项                                         | Plan14接入前返回未实现错误                                        |
| hub mcp                                                         | 无                                           | Plan13接入前返回未实现错误                                        |

## 输出与退出码

JSON模式一次动作在stdout输出一个JSON值；events为NDJSON。进度、一致性检查步骤及业务日志使用stderr。自动启动提示不混入JSON，后台daemon也不持有CLI输出管道。失败时stdout为空，stderr最后一行是 `{"ok":false,"exit_code":数字,"error":"说明"}`。帮助/版本仍使用标准clap文本，后续未实现命令不会伪造成功。

成功0，一般I/O/配置/清单错误1，clap参数或非法 --input JSON 为2。RPC映射如下；坏JSON帧/非法响应结构/未知方法分别为100/101/102。

|   JSON-RPC错误码 |                         退出码 |
| ---------------: | -----------------------------: |
|           -32700 |                            100 |
|           -32600 |                            101 |
|           -32601 |                            102 |
|           -32602 |                            103 |
|           -32603 |                            104 |
| -32001 至 -32011 | 110 至 120，按数值顺序一一对应 |

## 本地开发与生成代码

1. 在空目录运行 hub init tool --runtime python --mode oneshot。
2. 按需编辑hub.tool.toml、业务入口、schemas；不改生成骨架也能运行示例ping。
3. hub dev validate；错误包含具体字段、相对Schema文件和修复建议。
4. hub dev link 将工具登记到HUB_HOME/dev-links，开发中直接读源目录。
5. hub call <工具ID>.ping --input '{}' --json 发起实际调用。

exe骨架是Rust工程，在生成目录 cargo build --release 后解析target/release/tool或tool.exe。Node骨架是ESM项目。插件入口Python用HUB_PYTHON，Node用HUB_NODE选择解释器。DCC无宿主适配器。

模板在crates/hub-cli/templates中独立组织。init先预检全部目标，已有入口/清单/Schema/项目描述文件就拒绝覆盖。codegen client/provider分别输出hub_client.py/hub_provider.py、hub-client.ts/hub-provider.ts、hub_client.rs/hub_provider.rs；已有同名文件也拒绝覆盖，不改业务入口。

provider处理器明确抛出待实现错误，作者应按Schema实现再绑定SDK。Python用标准库typing兼容3.7，Rust用hub-sdk-rust/serde_json，TS结构类型可接现有HubClient。映射基础值/数组，TS递归对象；Python对象为Dict、Rust为serde_json::Map。复杂组合/引用保守退为通用JSON或unknown，不是完整Schema编译器，服务端仍执行完整Schema。

Node22.14.0直接启动TypeScript需 `node --experimental-strip-types <入口.ts>`，或先编译JavaScript；SDK pnpm test携带该flag。三语言生成产物编译/类型检查及lint有实际C09证据。plugin-test的基本操作范围见[插件规范](plugin-api.md)，不代替插件全部业务测试。

## 配置、在线管理与后台启动

SQLite plugin_state是唯一持久期望来源，旧JSON仅在尚无记录时单向导入，不双写；在线开关实际作用于生产宿主。config.toml覆盖优先级、默认值、依赖与失败状态见[配置说明](configuration.md)。工具token即使已认证也不能调用hub.admin.*。

Windows自动后台启动使用系统PowerShell隐藏Start-Process，避免继承CLI JSON管道；保持当前账户和环境，仅传路径，不传token。后台错误写 `<HUB_HOME>/logs/hubd.log`。

## GitHub安装与信任

`hub install https://github.com/owner/repo#feature/work` 支持tag/branch；无release附件时使用源码归档，版本取实际清单。upgrade从HUB_SOURCE指定URL（可含#ref）选择新版本，rollback/uninstall共用SQLite journal恢复路径。

来源API显式with_token优先级最高；CLI按非空HUB_GITHUB_TOKEN→系统安全存储读取，不自动保存token。Windows Credential Manager、macOS Keychain：service=com.hub.github、account=https://api.github.com/repos/owner/repo；Enterprise API用对应规范base。没有新增凭据管理命令，不写明文token文件；缺失/错误token、限流分别提示，不将secret放入URL、命令参数或日志。

`<HUB_HOME>/trusted-keys.json` 配置公钥和require_signature。release支持 `<archive-name>.sig.json` 或hub.artifact.sig.json sidecar，源码包可内嵌签名。可信签名接受；错误/篡改/不可信或策略要求而缺失时拒绝，旧目录/SQLite/current保持有效。Authorization仅发送给配置API同源，跨源重定向后移除，即使跳回也不恢复。详见[存储与信任](storage.md)。

Windows真实CLI/本地HTTP/数据库结果已实测；macOS和真实系统凭据roundtrip仅接线隔离CI，尚未实测。本机测试不读写当前用户凭据。

## CAS与安装事务

CAS v1 .tar.zst经既有install/HUB_SOURCE升级路径使用，格式、签名与可配置限额见[storage](storage.md)。store gc持有install.lock恢复journal，再等待在途CAS保护并扫描安装根，避免删除尚未提交安装的对象。沿用Plan07事务，不新增归档管理命令，Plan14 pack/publish仍未展开。

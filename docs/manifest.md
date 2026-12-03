# HUB 清单规范

工具安装包根目录必须含 hub.tool.toml；外部插件根目录必须含 hub.plugin.toml。结构由 hub-protocol 独占定义。机器可读契约在 crates/hub-protocol/schemas/tool-manifest.schema.json 和 plugin-manifest.schema.json。

## 工具清单

完整示例：

    [tool]
    id = "com.example.exporter"
    name = "Exporter"
    version = "1.2.0"
    description = "导出资产"
    platforms = ["windows", "macos"]
    category = "content"

    [runtime]
    kind = "python"
    entry = "exporter/main.py"
    mode = "oneshot"
    transport = "tcp" # tcp（默认）或 HUB 拉起子进程的 stdio
    python = ">=3.9"
    # DCC 运行时必填：host = "maya"，host_versions = ">=2022"
    # 可选：max_concurrency = 4

    [[provides]]
    name = "export"
    description = "把场景导出为文件"
    input = "schemas/export.input.json"
    output = "schemas/export.output.json"
    streaming = false
    timeout_ms = 600000
    suggest_ai = false

    [[requires]]
    capability = "com.example.converter.convert"
    version = "^2"
    optional = false

    [dependencies]
    python = ["numpy>=1.26"]
    tools = ["com.example.converter"]

    [events]
    publishes = ["com.example.exporter.finished"]
    subscribes = []

### 字段

| 字段 | 类型 | 必需 | 约束 |
|---|---|---|---|
| tool.id | string | 是 | 至少两段反向域名形式，各段以字母/数字开头，只含字母、数字和连字符；例 com.example.tool |
| tool.name | string | 是 | 非空显示名 |
| tool.version | string | 是 | 完整 SemVer，如 1.2.3 |
| tool.description | string | 否 | 默认空 |
| tool.platforms | string[] | 否 | windows、macos；缺省为空表示未限定 |
| tool.category | string | 否 | 呈现分类 |
| runtime.kind | enum | 是 | python、exe、node、dcc |
| runtime.entry | string | 是 | 包内入口相对路径；必须使用正斜线，不得使用绝对路径、盘符、反斜线或 `..` |
| runtime.mode | enum | 是 | oneshot、daemon、attached；attached 使用通用连接协议，不绑定特定宿主 |
| runtime.transport | enum | 否 | tcp（默认）或 stdio；stdio 用于 HUB 拉起的子进程 |
| runtime.python | string | Python 时是 | Python 版本范围 |
| runtime.host | string | DCC 时是 | 宿主标识；实际受支持列表由 HUB 构建决定 |
| runtime.host_versions | string | DCC 时是 | 宿主版本范围 |
| runtime.max_concurrency | integer | 否 | 大于 0；未填使用运行时默认值 |
| provides[].name | string | 是 | 工具内唯一；完整能力名为 tool.id + 点 + name |
| provides[].description | string | 否 | 能力说明 |
| provides[].input/output | path | 是 | 包内相对 JSON Schema 文件；必须使用正斜线，不得包含盘符、反斜线、绝对路径或 `..`；文件必须存在于包内（符号链接不得逃出包目录）、是有效 JSON 且 Schema 可编译 |
| provides[].streaming | boolean | 否 | 默认 false |
| provides[].timeout_ms | integer | 否 | 能力默认超时毫秒 |
| provides[].suggest_ai | boolean | 否 | 仅建议值；网关默认仍不暴露能力 |
| requires[].capability | string | 是 | 被调用的完整能力名 |
| requires[].version | string | 是 | 合法 SemVer VersionReq，如 ^2、>=1.2, <2 |
| requires[].optional | boolean | 否 | 默认 false |
| dependencies.python | string[] | 否 | Python 包规格 |
| dependencies.tools | string[] | 否 | 依赖工具 ID |
| events.publishes/subscribes | string[] | 否 | 事件主题声明；订阅可用末尾 .* 表示前缀 |

工具和插件的 runtime/plugin/UI 入口以及能力 Schema 路径都必须留在包目录范围内。路径以 `/` 分隔，拒绝 `..`、反斜线、盘符和绝对前缀；Schema 还会经规范化检查，拒绝逃逸包根目录的符号链接。校验同时检查重复能力名、运行时必需字段、Schema 引用和版本范围。`hub dev validate` 应直接使用同一校验器；缺失或无效字段返回字段路径、原因及建议。

## 插件清单

    runtime = "python" # python、node、exe、auto
    entry = "src/main.py"

    [plugin]
    id = "com.example.local-source"
    name = "Local Source"
    version = "1.0.0"
    description = "从本地目录安装工具"
    dependencies = []

    [[implements]]
    extension = "source"
    id = "local"
    priority = 0

    [[ui]]
    kind = "panel"
    id = "sources.local"
    title = "本地来源"
    entry = "web/index.html"

### 插件字段

| 字段 | 类型 | 必需 | 约束 |
|---|---|---|---|
| plugin.id | string | 是 | 反向域名 ID |
| plugin.name | string | 是 | 非空显示名 |
| plugin.version | string | 是 | 完整 SemVer |
| plugin.description | string | 否 | 描述 |
| plugin.dependencies | string[] | 否 | 启动依赖插件 ID；依赖缺失、失败或成环时当前插件不启动 |
| runtime | enum | 否 | python、node、exe、auto；省略时按入口扩展名兼容推断 |
| entry | string | 是 | 外部插件进程入口 |
| implements | table[] | 是 | 至少一项扩展实现 |
| implements[].extension | enum | 是 | transport、runtime、source、data_provider、middleware、ui、gateway |
| implements[].id | string | 是 | 同一扩展点下唯一的实现 ID |
| implements[].priority | integer | 否 | 注册顺序权重，默认 0 |
| ui | table[] | 否 | UI 贡献点 |
| ui[].kind | enum | 是 | panel、menu、tool_action |
| ui[].id/title/entry | string | 是 | 贡献点标识、显示标题及 iframe 入口 |

UI 插件只经隔离 iframe 和受限 postMessage 接口访问 HUB；清单声明本身不授予额外权限。未知扩展点、错误字段和不可解析的 TOML 均应由校验工具定位后报告。

# Plan 02：协议与清单

## 目标

实现 `hub-protocol` crate，成为全系统唯一的协议与清单定义，并产出协议规范文档。

## 前置

Plan 01。

## 范围

### 消息

- JSON-RPC 2.0 的请求、响应、通知、错误类型。
- `architecture.md` 第 7.2 节全部方法的参数和返回值类型。
- 按行分帧的编解码器：基于 tokio 的异步读写，单条消息大小上限可配置，超限返回明确错误。
- 协议版本：`主.次` 两段，握手时协商；主版本不同则拒绝并返回 `PROTOCOL_VERSION_MISMATCH`。
- 错误码枚举，与第 7.4 节一致。

### 清单

- `hub.tool.toml` 的解析与校验，字段见第 6.1 节。
- `hub.plugin.toml` 的解析与校验：插件 id、版本、实现的扩展点、入口、界面贡献点。
- 校验规则：
  - id 符合反向域名格式。
  - 版本符合语义化版本。
  - 能力名在工具内唯一。
  - `input`、`output` 指向的 Schema 文件存在且是合法的 JSON Schema。
  - `runtime.kind` 与其必需字段匹配。
  - `requires` 的版本范围语法合法。
- 校验错误要带文件位置和可读的修复建议，后续 `hub dev validate` 直接使用。

### Schema 导出

- 用 `schemars` 为所有消息和清单类型导出 JSON Schema，写入 `crates/hub-protocol/schemas/`。
- 提供一个命令重新生成；CI 检查生成结果与仓库内一致。
- 这些 Schema 是 TypeScript 和 Python SDK 生成类型的来源。

### 能力校验

- 按 JSON Schema 校验调用的输入和输出，失败返回 `SCHEMA_VALIDATION_FAILED` 并带出错路径。

## 不在范围

网络监听、进程管理、任何插件。

## 交付物

- `hub-protocol` crate。
- `docs/protocol.md`：帧格式、握手、每个方法的示例报文、错误码、版本策略。
- `docs/manifest.md`：两种清单的全部字段说明和完整示例。

## 验收标准

- 单元测试覆盖：每个方法的序列化往返、分帧的半包和粘包、超大消息、版本协商的三种结果。
- 清单测试覆盖：一份合法样例，以及每条校验规则各一份非法样例，断言错误信息指向正确字段。
- 导出的 Schema 与仓库内文件一致的检查在 CI 中生效。

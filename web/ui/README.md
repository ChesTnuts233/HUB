# @hub/ui 共享组件

该包是 HUB 的 React 共享 UI 层，适用于 `web/hub` 和后续的管理页面。它使用仓库已有的语义 CSS token、`data-theme="light|dark"` 与 `styles.css`，没有引入 Tailwind 或 shadcn/ui。此选型与 Plan08 原文有差异，遵循现有已验系统，未迁移样式。

## 入口

- `Button`、`Card`、`Badge`、`Notice`、`EmptyState`、`SectionHeading`、`Icon`：页面结构与基本反馈。
- `Field`：输入标签、提示、必填语义与错误关联。
- `DataTable`：可键盘聚焦的横向滚动表格、语义列标题及空结果状态。
- `LogViewer`：有界日志列表；截断或丢弃数必须由调用方显式传入并显示。
- `SchemaForm`：JSON Schema 表单与本地校验；调用方提供本地化错误文案，只有校验成功才触发 `onSubmit`。

`SchemaForm` 首批支持 object、string、number、integer、boolean、enum、必填、长度/格式、数值边界，以及 JSON textarea 中的嵌套 object/array 校验。遇到不支持或无效 schema 会阻止提交；这不是完整 JSON Schema 2020-12 实现。

在 Vite 项目中先引入 `@hub/ui/styles.css`，随后从 `@hub/ui` 导入组件。组件渲染测试位于 `test/`，使用已安装的 React server renderer 与 Node test runner，不依赖额外 DOM 测试包。

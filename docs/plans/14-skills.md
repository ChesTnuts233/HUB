# Plan 14：三个 Skill

## 目标

编写三个 AI Skill，使 AI 代理只凭 Skill 就能完成工具接入、插件开发、工具发布，并能自行验证结果。

## 前置

Plan 05、06。`hub-tool-publish` 还需要 plan 09。

## 共同结构

每个 Skill 是 `skills/<名称>/` 下的一个目录：

```
skills/<名称>/
├─ SKILL.md          名称、适用场景的描述、操作步骤
├─ references/       按需阅读的详细资料
├─ templates/        仅放脚手架命令覆盖不到的片段
└─ examples/         完整的参考示例
```

编写要求：

- `SKILL.md` 的描述要写清"什么时候该用这个 Skill"，正文保持精简，细节放进 `references/` 并在正文中指明何时去读。
- 流程固定为：了解现状、运行脚手架或代码生成命令、填写业务逻辑、运行校验命令、根据错误修正直到通过。
- 凡是命令能做的事都让 AI 运行命令，不要让它手写清单或样板代码。
- 每一步写明成功的判断标准（命令的退出码或输出特征）。
- 列出常见错误及处理办法，内容来自实测中 AI 真实犯过的错。
- 协议和清单的说明引用 `docs/` 中的规范，Skill 内只放摘要，避免两处不一致。

## 范围

### `hub-tool-integration`

适用场景：让一个已有工具能被 HUB 调度，或让它调度别的工具。

- 第一步：判断工具形态，据此选择运行时和启动模式。给出判断表：脚本和 CLI 用 `oneshot`，GUI 程序用 `daemon`，DCC 插件用 `attached`。
- 提供能力：用 `hub init tool` 或 `hub codegen provider` 生成清单和骨架；指导如何把已有函数包装成能力、如何设计输入输出 Schema、如何上报进度和响应取消。
- 调用能力：用 `hub describe` 查看目标能力，在清单中声明 `requires`，用 `hub codegen client` 生成调用桩。
- 校验：`hub dev validate`、`hub dev link`、`hub dev call`。
- 参考资料：Python、Rust、TypeScript 三种语言各一份；DCC 接入单独一份，重点讲主线程调度；GUI 程序接入单独一份，重点讲如何在事件循环中处理调用。
- 示例：直接引用 `examples/` 下的示例工具。

### `hub-plugin-creator`

适用场景：为 HUB 增加一种传输、运行时、来源、数据提供者、中间件、界面或网关。

- 第一步：根据需求选择扩展点，给出判断表和每个扩展点的典型例子。
- 第二步：选择形态。默认做外部插件；只有需要进入内核仓库时才做内置插件。
- 用 `hub init plugin` 生成骨架，按扩展点的接口说明填写实现。
- 校验：`hub dev plugin-test`。
- 参考资料：每个扩展点一份，说明接口、调用时机、必须满足的约束；界面贡献点一份。
- 示例：一个外部来源插件、一个中间件插件、一个界面插件。

### `hub-tool-publish`

适用场景：把一个已接入 HUB 的工具打包并发布到 Server 或 GitHub。

- 本 plan 需要先在 `hub-cli` 中补上命令：
  - `hub pack`：校验并打包为制品归档。
  - `hub publish --server`：上传版本，可选地发布到某个通道。
  - `hub publish --dry-run`：只做全部检查，不上传。
  - `hub publish --github`：生成符合约定的 release 附件，并给出创建 release 的步骤；可附带一份可直接使用的 GitHub Actions 工作流模板。
- Skill 流程：检查版本号是否已递增、运行校验、打包、试运行、发布、确认发布结果。
- 说明通道和灰度的含义，默认只发布到测试通道；推到稳定通道属于需要人确认的操作，Skill 要求 AI 先征得用户同意。

## 实测

每个 Skill 都要用一个没有上下文的新 AI 代理实测，至少各三个场景，其中包含一个仓库示例之外的陌生工具。记录代理卡住或出错的地方，据此修改 Skill 或改进命令行的错误提示，直到代理能独立完成。实测记录放入交付说明。

## 不在范围

把 Skill 上架到任何市场。

## 交付物

- `skills/` 下三个 Skill。
- `hub-cli` 中的 `hub pack` 和 `hub publish`。
- 实测记录。

## 验收标准

- 新的 AI 代理仅凭 `hub-tool-integration`，为一个陌生的 Python 脚本和一个陌生的 GUI 程序完成接入，`hub dev validate` 通过，且能被另一个工具调用。
- 新的 AI 代理仅凭 `hub-plugin-creator` 写出一个外部来源插件并通过 `hub dev plugin-test`。
- 新的 AI 代理仅凭 `hub-tool-publish` 把一个工具发布到测试环境 Server 的测试通道，并在管理页面中可见。
- Skill 中出现的每条命令都真实存在，参数与 `docs/cli.md` 一致；用一个脚本自动检查。

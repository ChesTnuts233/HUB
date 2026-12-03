# HUB 文档索引

HUB 是一个工具调度与管理系统：工具之间通过 HUB 互相调用，HUB 的能力全部由插件提供，可选的 Server 后台负责团队内的工具发布、升级、权限与审计。

## 文档

| 文档 | 内容 |
|---|---|
| [architecture.md](architecture.md) | 总体架构、技术选型、协议、数据模型、已确认的设计决定 |
| [building.md](building.md) | Cargo 输出目录、调试信息、空间预检与定向验证 |
| [plans/README.md](plans/README.md) | 实施计划总览、依赖关系、里程碑、所有 plan 共同遵守的约定 |
| [plans/](plans/) | 15 份可单独交给 agent 实施的 plan |

## 给实施 agent 的阅读顺序

1. 通读 `architecture.md`。
2. 读 `plans/README.md` 的"共同约定"。
3. 读自己负责的那份 plan，并确认它列出的前置 plan 已完成。

## 状态

- 方案已由需求方确认，尚未开始实现，仓库目前只有文档。
- 待定事项见 `architecture.md` 第 12 节。

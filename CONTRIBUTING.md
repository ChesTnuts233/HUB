# 贡献指南

## 工作流程

- 从 `main` 创建短期功能分支，使用 `feat/`、`fix/`、`docs/` 等前缀。
- 提交信息采用 Conventional Commits，例如 `feat(protocol): add handshake types`。
- 提交前运行 `just fmt`、`just lint`、`just test` 和 `just build`。
- Rust 使用 rustfmt 与 Clippy；TypeScript 使用 ESLint 与 Prettier；Python 使用 Ruff。
- 协议或清单变更需同步更新 `docs/` 和对应 Schema。

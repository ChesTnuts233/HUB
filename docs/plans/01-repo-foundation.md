# Plan 01：仓库与规范

## 目标

搭好单仓骨架和持续集成，让后续 plan 可以直接往里填代码。

## 前置

无。

## 范围

- Cargo workspace：按 `architecture.md` 第 5 节建立所有 crate 的空壳，统一在根 `Cargo.toml` 里管理依赖版本和 lint 配置。
- pnpm workspace：建立 `web/ui`、`web/hub`、`web/admin`、`sdks/typescript` 的空壳，共享 TypeScript、ESLint、Prettier 配置。
- Python SDK 目录 `sdks/python`，用 `pyproject.toml` 管理，配置 ruff 和 pytest。
- 工具链固定：`rust-toolchain.toml`、`.nvmrc` 或 `package.json` 的 `engines`、`.python-version`。
- 持续集成（GitHub Actions）：Windows 和 macOS 两个平台上跑格式检查、lint、构建、测试；Rust、前端、Python 分成独立任务并启用缓存。
- 根目录文件：`README.md`、`.gitignore`、`.editorconfig`、`LICENSE`（许可证类型向需求方确认，未确认前先不放）、`CONTRIBUTING.md`。
- 一个统一的任务入口（`justfile` 或 `cargo xtask`），提供 `fmt`、`lint`、`test`、`build` 四个命令，本地与 CI 调用同一套。
- 初始化 Git 仓库并做首次提交。

## 不在范围

任何业务逻辑。各 crate 只需要能编译通过的占位代码。

## 交付物

- 可构建的空工程。
- CI 配置。
- `CONTRIBUTING.md`，写明分支、提交信息、代码规范。

## 验收标准

- 在 Windows 和 macOS 上，`fmt`、`lint`、`test`、`build` 四个命令全部成功。
- CI 在两个平台上全绿。
- 新增一个 crate 或前端包只需要改 workspace 配置一处。

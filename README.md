# HUB

HUB 是面向 Windows 和 macOS 的工具调度系统。当前仓库处于基础骨架阶段。

## 开始开发

Windows 桌面调试请双击 [Start-HUB-Debug.cmd](Start-HUB-Debug.cmd)；默认先构建再启动真实 Debug 界面。参数、持久调试数据和日志位置见[本地 Debug 启动](docs/building.md#windows-本地-debug-启动)。

先安装 Rust 1.89.0、Node.js 22.14.0、pnpm 9.15.5、Python 3.12.8 和 just。

```sh
just fmt
just lint
just test
just build
```

架构与实施计划见 [`docs/README.md`](docs/README.md)。

构建前请阅读[构建空间与定向验证约定](docs/building.md)，使用 `just space` 或 `python -I -B scripts/cargo.py --check-space`。Rust 构建统一输出到 `target/c04-target`，避免每批新建 target。

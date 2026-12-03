---
name: hub-tool-publish
description: 将 <HUB_HOME>/repos/<tool_id> 中的开发态工具按应用自定义构建流程组装为纯净发布包，并原子入库到 <HUB_HOME>/releases/<tool_id>/<version>（同步更新 current 目录联接与 bin/<tool_id>.exe 固定启动壳）。当用户要求为 HUB 工具发版、打正式包或升级本地发布版本时使用。
---

# HUB 工具自定义发版规范 (`hub-tool-publish`)

## 核心原则

HUB **不硬编码或代管**应用的构建流程——不同工具可能是 Rust 编译产出的 `.exe`、前端打包后的 Node 服务、或带资源的 Python 工具。  
**发版构建与产物裁剪逻辑由应用在 `<HUB_HOME>/repos/<tool_id>/` 内自行定义**；构建出纯净产物目录后，统一通过 `hub install <产物目录>` 交由 HUB 完成 CAS 去重存储、多版本原子入库、`releases/<tool_id>/current` 目录联接切换及 `<HUB_HOME>/bin/<tool_id>.exe` 固定启动壳维护。

---

## 标准发版流程

### 第 1 步：确认并递增版本号 (`SemVer`)

1. 检查 `<HUB_HOME>/releases/<tool_id>/` 下已存在的历史版本号。
2. 更新 `<HUB_HOME>/repos/<tool_id>/hub.tool.toml` 中的 `tool.version` 为新的合法 `SemVer`（例如 `0.1.0` → `0.2.0`；同一版本号不可重复覆盖已发布的不可变版本目录）。

### 第 2 步：在仓库中维护并执行应用专属构建脚本

在 `<HUB_HOME>/repos/<tool_id>/` 中编写或运行应用自己的构建脚本（如 `scripts/build_release.py` 或 `build.ps1`），将**仅运行期必需的文件**输出到一个干净的临时暂存目录（推荐放在 `<HUB_HOME>/cache/tools/<tool_id>/dev/release-stage/`）：

**组装发布暂存目录必须遵守的规范**：
1. **必须包含**：
   - `hub.tool.toml`（注意：若开发态 `entry` 指向 `target/release/app.exe`，发布包中可将二进制收敛为 `bin/app.exe` 并同步在暂存目录的 `hub.tool.toml` 中将 `entry` 写为 `"bin/app.exe"`）；
   - 工具图标文件（如 `icon.svg`，确保与 `[tool].icon` 声明一致）；
   - `hub.tool.toml` 中引用的全部 `schemas/*.json`；
   - 编译好的可执行文件、运行时脚本与静态资源。
2. **严禁打入发布包的内容**：
   - `.git/`、开发日志、测试夹具；
   - Rust `target/` 中间编译缓存、Node 开发态冗杂缓存、Python `.venv/` / `__pycache__/`；
   - 任何符号链接或目录重解析点（HUB CAS 安全校验会拒绝包内符号链接）；
   - 任何个人测试用户数据（正式版运行期会自动挂载独立的 `<HUB_HOME>/userdata/<tool_id>/release/`）。

### 第 3 步：校验纯净发布包

对组装好的发布暂存目录运行清单与 Schema 校验（退出码必须为 `0`）：

```sh
hub dev validate "<HUB_HOME>/cache/tools/<tool_id>/dev/release-stage"
```

### 第 4 步：原子发布入库至 `releases/<tool_id>/<version>`

执行 `hub install` 将校验通过的发布暂存目录正式入库：

```sh
hub install "<HUB_HOME>/cache/tools/<tool_id>/dev/release-stage"
```

该命令会自动完成以下事务：
1. 将文件写入 `<HUB_HOME>/store/` CAS 内容寻址仓库，并通过硬链接物化到 `<HUB_HOME>/releases/<tool_id>/<version>/`（即使旧版本进程仍在运行锁死旧 `.exe`/`.dll`，也绝不会发生文件占用冲突）；
2. 在 SQLite 中原子提交版本记录并将当前版本切换至 `<version>`；
3. 原子更新 `<HUB_HOME>/releases/<tool_id>/current` 目录联接（NTFS Junction）指向新版本 `<version>`；
4. 确保 `<HUB_HOME>/bin/<tool_id>.exe` 固定启动壳就绪（已注册的系统右键菜单/快捷方式无需重新注册即可立即生效）。

### 第 5 步：清理暂存并在 `release` 态验证

1. 删除临时构建暂存目录 `<HUB_HOME>/cache/tools/<tool_id>/dev/release-stage`。
2. 确认工具运行源处于 `release`（发布版）模式（若此前切到了 `dev` 开发态，可在 HUB 桌面端「应用 → 工具详情」切回 **发布版**，或运行 `hub tool use-release <tool_id>`）。
3. 发起一次端到端实调验证：
   ```sh
   hub call <tool_id>.<capability> --input "{...}"
   ```
   确认退出码为 `0`，且正式版读写的是 `<HUB_HOME>/userdata/<tool_id>/release/`，与 `dev/` 数据完全隔离。

---

## 常见错误与排查

- **`所选工具版本已安装`**：未递增 `hub.tool.toml` 中的 `tool.version`，请升级 SemVer 后重新生成暂存目录再执行 `hub install`。
- **`拒绝包含符号链接` / `路径不安全`**：暂存目录中混入了 `.venv` 软链或绝对路径/`..`，请只复制普通运行文件与相对路径。
- **发布后调用仍跑到了仓库旧代码**：说明该工具此前被手动切到了 `dev`（开发态），在 HUB 详情页将运行源切回 **发布版**（或执行 `hub tool use-release <tool_id>`）即可。

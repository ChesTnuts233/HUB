# 构建空间与验证约定

## Windows 本地 Debug 启动

后续本地桌面调试统一双击仓库根的 [Start-HUB-Debug.cmd](../Start-HUB-Debug.cmd)，或从任意工作目录运行它。入口定位自身所在仓库，不依赖固定盘符，支持空格、中文路径；不会启动 Vite 示例页面。

默认先检查已有 Node **22.14.0**、Corepack 离线缓存中的 pnpm **9.15.5**、node_modules、Python、Rust 和可用空间，再依次执行：

```powershell
corepack pnpm --filter @hub/desktop-ui build
python -I -B scripts/cargo.py build --locked --offline -j1 -p hub-cli --bin hub --bin hubd
python -I -B scripts/cargo.py build --locked --offline -j1 -p hub-app --features desktop --bin hub-app
```

入口实际使用现有 Node 配套的 Corepack JS 路径，优先识别仓库已有便携 Node；不执行 install，不联网补包。缺失工具/离线缓存时根据原始错误手动准备后重试。构建与启动均固定在本仓库 **target/c04-target/debug**，忽略外层 CARGO_TARGET_DIR；Cargo 缓存固定 target/cargo-home。任一步失败立即返回原退出码，不启动陈旧 exe。默认构建会更新 web/hub/dist，多人同时冻结/验收资产时请先协调。

```powershell
# 仅检查，不构建、不启动、不创建调试home
.\Start-HUB-Debug.cmd -CheckOnly
# 明确使用已有三exe；不是“最新源码构建”
.\Start-HUB-Debug.cmd -NoBuild
# 其它隔离home：相对路径按仓库根解析，必须位于本仓库target内且无链接
.\Start-HUB-Debug.cmd -NoBuild -HubHome 'target/test-tmp/个人调试 home'
```

默认 **target/local-debug/home** 保存调试用的工具安装、数据库、设置与 WebView 数据（home/desktop/webview）。这些是持久调试数据，不是可随意删除的编译缓存；重复启动保留原状态。TEMP/TMP 与缓存也保持在 target。产品自身的 HUB_HOME 能力不受该 Debug 启动器的隔离约束影响。

每次启动日志在 **target/local-debug/logs/时间-随机ID/**：各步骤 stdout/stderr、app.stdout.log、app.stderr.log 和含 PID/启动时间/home/二进制及关键源码哈希的 launch.json。只对子进程设置环境、RUST_BACKTRACE=1，不改用户环境/全局 PATH/执行策略，不启 CDP 或 DevTools。入口控制台会持续收集日志，请保留；关闭主窗口仅隐藏到托盘。托盘“打开 HUB”恢复窗口；“停止本实例 HUB 并退出”只允许停止本壳启动的后台；“退出界面（hubd继续运行）”保留后台，复用后台由原所有者停止。不要用关闭控制台或杀进程代替正常退出。

入口通过项目互斥锁及持久记录的 binary/PID/进程启动时间/home 防止连续双击重复启动；同一home存活时提示从托盘打开，另一个home占用同exe时阻止重新构建。不会仅凭进程名或陈旧 PID 停进程，也不会打开未记录的其它实例。启动记录保存在 target/local-debug/launches；陈旧记录不自动清理。未由入口记录的手动实例可能使构建被 Windows 文件锁拒绝，此时按错误正常退出该实例后重试。

脚本自身检查失败返回 2，空间不足返回 3，构建与应用的非零退出码原样传递；cmd 失败时暂停，避免双击后错误一闪而过。PowerShell 执行策略禁止脚本时，交由环境管理员按本地策略处理，入口不会绕过策略。

2026-11-14 的 Windows 开发自测已实际通过该入口的默认完整链路（未使用-NoBuild），包括前端重建资产一致性、三exe定向构建、可见主窗口、隔离home/WebView及无CDP：[完整启动日志](plans/reports/logs/personal-backend-final-debug-default-launcher.log)。同一产物的[真实DOM按钮自测](plans/reports/logs/personal-backend-final-debug-real-dom-a.log)覆盖本地安装、来源升级、上一版本回滚、调用/取消/错误和卸载；这是开发证据，个人版独立GUI验收、托盘正常退出、偏好重启、公网GitHub及跨平台仍需另行验证。

## 日常入口

在仓库根运行（需已安装的 Python 3.7+、Rust 和可选 just，不会自动安装工具）：

```powershell
python -I -B scripts/cargo.py --check-space
python -I -B scripts/cargo.py test -p hub-protocol --lib --locked --offline -j1
python -I -B scripts/cargo.py build -p hub-cli --locked --offline -j1
```

`just space` 等价于空间检查；已有 `just build/test/lint` 的 Rust 步骤经过同一入口，参数和 Cargo 退出码原样传递。它们仍包含原来的全 workspace 与非 Rust 步骤，日常应优先使用上面的定向命令。`just fmt` 不编译，保留原入口。检查默认只查询输出盘 free，不下载、不删除、不递归扫描。

- 可用空间低于 **4 GiB**：退出码 **3**，不启动 Cargo。
- **4–8 GiB**：输出警告，只应串行执行定向 gate。
- **8 GiB 及以上**：允许启动；这不保证大型构建一定有足够空间。

通过 `HUB_BUILD_MIN_FREE_GIB` / `HUB_BUILD_WARN_FREE_GIB` 显式修改阈值。只读检查也支持参数，可安全模拟不足，不必填满磁盘：

```powershell
python -I -B scripts/cargo.py --check-space --min-free-gib 999999 --warn-free-gib 999999
# 仅需要盘点时显式递归两个长期输出根，跳过链接/reparse：
python -I -B scripts/cargo.py --check-space --inventory
```

入口不是磁盘配额，不估算整个依赖图，也不防止检查后其他进程占用空间。裸 `cargo`、IDE、直接 `cargo tauri` 或第三方脚本可绕过检查；应先手动检查或经过此入口。`--config` 自定义输出配置也不属于预检保证范围，需使用下面的标准输出覆盖方式。

## 两个长期输出目录

| 目录 | 用途 |
|---|---|
| `target/c04-target` | 默认后端、SDK、真实三语言集成，串行复用 |
| `target/reviewer-target` | 独立验收，避免覆盖实施者制品 |

根 `.cargo/config.toml` 的 `build.target-dir` 相对 **仓库根** 解析，不是相对 `.cargo`；从仓库子目录运行也会发现此配置。包装器使用绝对默认路径，独立 Rust 示例也复用此目录。独立示例需从仓库内运行，或通过包装器/显式环境覆盖：

```powershell
python -I -B scripts/cargo.py build --manifest-path examples/rust-daemon/Cargo.toml --locked --offline -j1
# 独立验收（环境变量在当前 shell 持续有效，用后恢复）：
$env:CARGO_TARGET_DIR = 'D:/HUB/target/reviewer-target'
python -I -B scripts/cargo.py test -p hub-protocol --lib --locked --offline -j1
Remove-Item Env:CARGO_TARGET_DIR
```

`CARGO_TARGET_DIR` 和标准 `--target-dir` 可显式覆盖，包装器检查对应输出盘；相对值按调用者当前目录解析。运行集成脚本时也应设置相同 `CARGO_TARGET_DIR`（不能只给构建命令传 `--target-dir`），否则默认寻找 `target/c04-target/debug`。独立示例有独立 workspace/lock，自己的 profile 与根一致。

`CARGO_HOME` 是依赖下载缓存，**不是**编译输出。包装器未显式指定时使用 `target/cargo-home`，临时目录固定 `target/test-tmp`，默认测试 `HUB_HOME=target/build-home`；显式 `CARGO_HOME/HUB_HOME` 继续有效。项目 gate 必须将这些路径保持在 `target`，不使用用户数据目录。CI Rust job 已统一 `c04-target` 与缓存配置；本机临时 `target/*gate.py` 的共享入口也沿用相同空间检查，后续应以受版本管理的 `scripts/cargo.py` 为准。

历史 `target/debug`、`sdk-target`、`c12-target`、`alt-target` 等根与其 deps/PDB/fixture **仍在磁盘上**。此次只停止默认新增写入，未删除或移动它们；旧日志和报告中的路径仍表示当时实测位置。显式旧环境覆盖仍可能写旧根，应检查每次入口输出的 `target=`。

## 调试信息与增量

| Profile | debug | incremental | 取舍 |
|---|---|---|---|
| dev | 1（limited） | false | 保留文件/行号定位，减少完整变量、类型等调试信息，变量检查能力弱于 full |
| test | 0（none） | false | 避免测试二进制的大量调试信息，源码级单步/变量检查受限 |

release 的优化、符号、签名与业务依赖不变。这些是 Rust 1.89 支持的标准 Cargo profile 选项，不要求更新工具链；本批只做 Windows/MSVC 定向验证，未重编 Tauri 桌面端。减少 debug 和关闭 incremental 会触发部分旧缓存失效；首次构建可能重编依赖，**不能为验证配置而全量重编 workspace**。关闭增量使后续小改动编译可能更慢；减少调试信息有利于降低链接和存储开销，但不保证具体节省 GiB。

需排查特定源码时，可在单次子 shell 恢复完整调试，避免污染后续环境：

```powershell
pwsh -NoProfile -Command { $env:CARGO_PROFILE_DEV_DEBUG='2'; $env:CARGO_PROFILE_TEST_DEBUG='2'; python -I -B scripts/cargo.py test -p hub-protocol --lib --locked --offline -j1 }
```

full debug 会重新产生较大 PDB/依赖变体；仍保持 incremental=false。需要增量时必须显式设置 `CARGO_INCREMENTAL=1`，会重新累积缓存，不建议长期启用。CI 固定 dev=1/test=0/incremental=0；本地旧 gate 的 dev=0 覆盖已去掉，避免反复生成两种符号变体。外部环境 `CARGO_PROFILE_*` 优先于 manifest，排错前应核对。

## 协作验证

- 同一输出根串行执行；独立 reviewer 使用其专用根，磁盘紧张时所有构建都串行。
- 记录源码、Cargo.lock、features、profile、target 与命令快照，旧成功日志不能替代新源码验证。
- 改配置不会自动刷新旧 exe；恢复 E2E 前应定向重建对应 crate/features，不能直接拿合并目录里的旧二进制作新证据。
- 按改动运行定向 gate；全 workspace/all-targets 留给需要完整覆盖的 CI 或阶段验收。
- 依赖缓存、便携运行时、测试 home/数据库/fixture、日志与前端预览数据不是可随意删除的纯构建缓存。后续清理仍需单独确认精确范围。

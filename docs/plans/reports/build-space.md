# 构建空间优化交付（2026-11-13，Windows）

本批只修改构建配置、入口和说明，不删除/移动文件，不下载依赖，不更改业务功能。用户手动清理后恢复；此前被策略拒绝的清理没有重试，也不能将用户释放的空间归为本批配置效果。R1/R2/R3/R4、C12 和桌面 native/IPC 的独立验收状态均未关闭。

## 实际空间与范围

- 恢复首次读取 D 盘 free 为 **20,057,223,168 bytes（18.68 GiB）**；后续开始定向测试时为 **33,300,754,432 bytes（31.01 GiB）**。两次读取期间外部可用空间发生变化，未推断其具体原因。
- 定向测试结束 free **32,828,645,376 bytes**；最终源码/profile 审计时 **32,828,567,552 bytes（30.57 GiB）**。测试前后差额约 0.44 GiB 是磁盘读数差，不是全部构建制品的精确尺寸，更不是配置已节省空间的测量。
- 显式只读盘点：`c04-target` 逻辑 Length **8,576,534,098 bytes（7.99 GiB）**；`reviewer-target` **6,620,942,334 bytes（6.17 GiB）**。目录总计不能与其 PDB/子目录重复相加，也不代表可释放物理空间。
- `debug`、`sdk-target`、`c12-target`、`alt-target` 仍存在且有旧 deps/PDB；本批未删除。仅直接 deps 的 PDB 读取分别为 4,666,601,472、162,455,552、389,701,632、1,530,994,688 bytes，非递归总计，绝非新增清理授权。依赖缓存、运行时、fixture/home/数据库、日志和前端预览均保留。

## 已落地

| 文件/入口 | 本批变更 |
|---|---|
| `Cargo.toml` | dev debug=1/test debug=0，均 incremental=false；保留原 workspace/依赖改动，release 不动 |
| `.cargo/config.toml` | 默认 `target/c04-target`；根目录与独立示例子目录的实际 metadata 解析一致 |
| `examples/rust-daemon/Cargo.toml` | 独立 workspace 同步 profile，不改依赖/lock |
| `scripts/cargo.py` | 零依赖、默认只读 free 检查；小于4GiB退出3，4–8GiB警告，支持显式阈值与可选两根盘点 |
| `justfile` | 新增 space；build/test/lint 的 Rust 步骤经过同一入口，保留原非Rust步骤 |
| `.github/workflows/ci.yml` | 仅 Rust job 切 c04-target、低调试环境和同一包装器，缓存路径跟随；不改前端/Python job |
| `examples/integration/run.py` / README | 只改默认构建查找路径和构建说明为 c04-target，保留环境覆盖与R4待验证状态 |
| README / docs索引 / `docs/building.md` | 两长期根、定向命令、full debug单次覆盖、调试取舍与空间检查限制 |
| 本机 `target/*gate.py` | 共享基入口切 c04-target并调用受版本管理的包装器；去掉 sdk/c12路径替换和C12 dev=0覆盖，不修改历史日志 |

长期后端/SDK/C12 串行复用 `target/c04-target`，独立验收用 `target/reviewer-target`。`CARGO_TARGET_DIR` 与标准 `--target-dir` 仍可显式覆盖；`CARGO_HOME` 保持独立依赖缓存。裸Cargo/IDE及`--config`自定义输出不受包装器完整约束，空间检查不是磁盘配额。旧根仍可因显式旧环境覆盖被写入，入口会打印实际target。

debug=1保留有限文件/行号信息，缺少full的完整变量/类型信息；test debug=0不适合源码单步/变量调试。关闭incremental会使小改动编译更慢。profile变化可能重编旧依赖，故只做定向验证，没有全workspace/Tauri重编或理论节省量承诺。完整调试临时恢复命令见构建文档。

## 验证

所有日志位于 `docs/plans/reports/logs/`，运行事实见 `build-space-final-audit.log`，包含最终说明文档的源码SHA256与时间见 `build-space-final-check.log`。最终 Cargo.lock SHA256 仍为 `3c764515130aab631478cae386da1e340bbef471f6d94c4ee83caf65b0583139`。

| 命令/检查 | 结果 | 日志 |
|---|---|---|
| `python -I -B target/build-space-verify.py` | 通过：TOML/AST；根/独立示例metadata；默认/显式输出；阈值阻止3/警告/非法阈值2；带空格参数及真实Cargo错误101透传 | `build-space-entrypoints4.log` |
| `python -I -B scripts/cargo.py test -p hub-protocol --lib --locked --offline -j1 -v` | 通过，17 tests；约2分钟，test无调试信息 | `build-space-protocol-test.log` |
| `python -I -B scripts/cargo.py build -p hub-server --lib --locked --offline -j1 -v` | 通过；仅用现有零依赖占位crate探测dev，rustc实际`-C debuginfo=1`；不代表Plan09实现/验收 | `build-space-dev-profile.log` |
| `python -I -B scripts/cargo.py --check-space --inventory` | 通过；只读两个长期根，未每条Cargo扫描 | `build-space-inventory.log` |
| 已有Python3.7便携解释器运行`--check-space` | 通过；未安装新解释器 | `build-space-python37.log` |
| 已有ruff format/check与定向`git diff --check` | 通过；无新依赖 | `build-space-format2.log` |
| 最终源码/profile/旧缓存核对 | 通过；test/dev rustc均无incremental参数；Cargo虽创建incremental目录，直接子项为0 | `build-space-final-audit.log` |

早期验证脚本的Windows编码错误分别保留在 `build-space-entrypoints.log`（`UnicodeEncodeError`）和 `build-space-entrypoints2.log`（`UnicodeDecodeError`），修正验证器显式UTF-8后通过；`build-space-entrypoints3.log`为格式化前成功记录，4对应当前入口。初次ruff调用使用了该现有版本不支持的format `--no-cache`，原错误及当时长行问题保留在 `build-space-format.log`；改用已有ruff支持的参数与项目内缓存并格式化后通过。

## 未运行与恢复边界

- 本机没有 `just`，只静态检查recipe并执行等价Python入口，未实跑just解析器；未下载/安装。
- CI配置只静态核对，远端Windows/macOS矩阵未运行；完整workspace/all-targets、Tauri新profile和native/GUI/IPC未重验。
- R4新断言没有重跑真实hubd三语言E2E；独立review结论不由本批代替。
- 本轮所有验证Child/exec均结束，未停止旧进程/4173预览；进程只读检查见 `build-space-process-audit.log`。不自行恢复其他Worker并发构建，由Lead安排。

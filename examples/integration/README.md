# 真实 HUB 三语言互调

此测试使用仓库中的真实 `hub`、`hubd` 和三套 SDK，创建隔离工具后执行 Python→Rust、Rust→TypeScript、TypeScript→Python。每条边验证成功、进度与日志、错误详情、超时、提供方实际收到取消；随后停止并重新启动真实 hubd，验证工具 PID 不变、session 更新、能力注册及事件订阅恢复。两代共24条调用路径。

先构建 CLI 和 Rust peer：

```powershell
$env:CARGO_HOME = 'D:/HUB/target/cargo-home'
$env:CARGO_TARGET_DIR = 'D:/HUB/target/c04-target'
$env:TMP = 'D:/HUB/target/test-tmp'
$env:TEMP = $env:TMP
python -I -B scripts/cargo.py build --locked -j1 -p hub-cli -p hub-sdk-rust --bins --example c12_peer
python -I -B examples/integration/run.py
```

运行器需要 Python3.12+、Node22.14.0及以上声明兼容版本；SDK本身仍支持Python3.7。Node22.14直接执行源码时使用 `--experimental-strip-types`，运行器已附带该参数。若存在 `target/06-runtime-node2214/node-v22.14.0-win-x64/node.exe` 则使用该便携版本，否则使用 PATH 中的 Node，可用 `HUB_C12_NODE` 指定。

所有新fixture、HUB_HOME与临时文件都位于 `target/test-tmp/06-c12-<uuid>`，不会删除历史fixture。每次启动验证隔离路径；CLI/RPC/进程等待均有限时，仅回收本次持有的子进程。Windows直接启动Python基础解释器，避免venv launcher与实际provider PID不同。关闭主窗口的桌面行为不属于此测试。

Windows旧版本24路径与恢复测试通过；R4新增准确进度/日志次数和旧token真实拒绝断言已静态保存，因磁盘不足尚未重跑，不能把旧成功日志当作新断言通过。CI已接入Windows/macOS矩阵，但远端CI与macOS未运行。

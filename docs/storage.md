# 本地存储格式

## R1：GitHub归档接收限额（2026-11-13）

GitHub来源不再把归档整包读入内存并复制。HTTP响应逐块累计压缩字节，写入store/tmp下create_new创建的独占github-UUID文件，完成flush/sync后才交来源归档解析与验签；Content-Length超限先拒绝，无长度或chunked按实际字节计数，超限立即停止读取。网络错误、截断、解包失败和取消均通过归属guard回收本次文件，不清理旧目录。CLI的config.toml字段source_archive_max_bytes只允许收紧既有默认限额，GithubSource::with_archive_limits与LocalDirectorySource共用TransferLimits；解压大小/数量限制保持。

Windows真实CLI模拟HTTP证明64字节小上限在完整接收前拒绝，旧安装目录/SQLite/current不变；声明过短或截断响应拒绝，恰好达到上限的chunked归档成功升级。鉴权、跨源移除令牌、重定向降级拒绝、签名、生命周期六组旧E2E继续通过。证据前缀07-backend-review-r1-；这是后端修复证据，独立reviewer尚未复核关闭R1。

2026-11-13 当前实现与 Windows 证据见 [Plan07 当前矩阵](plans/reports/07.md)。本页说明 C04–C08 的当前实现。C07/C08 Windows 已实测，macOS/远端 CI/真实跨卷尚待验证；C06 的真实系统凭据 roundtrip 仍待隔离 runner 实测。

## CAS 与物化

`hub-cas` 以 BLAKE3 十六进制哈希保存对象：`<HUB_HOME>/store/objects/<前两位>/<完整哈希>`。文件先流式写入 `store/tmp/<uuid>.part` 并 `sync_all`，再改名发布；相同内容复用对象。写入和 GC 的单次仓库操作使用 `store/.cas.lock` OS 文件锁。进程异常退出可能遗留未引用 blob 或 `.part` 缓存，本批不扫描或删除这些历史对象；C07/C08 已补共享使用保护和独立进程并发/崩溃测试；不扫描旧 .part 缓存。

`ArtifactManifest` 包含相对路径、哈希、大小和可执行位。物化优先硬链接，失败回退复制；拒绝绝对路径、`..` 和源包符号链接。Unix 映射文件执行权限；执行位与 blob 当前 mode 不同时使用复制，避免 chmod 硬链接改变其他工具或 blob。Windows 保留 descriptor 的执行位元数据，不以该位模拟 Unix 权限。`hub store verify` 重新哈希校验全部对象；`hub store gc` 从 tools 下的 `hub.artifact.json` 收集引用。

## 安装事务与恢复

install、upgrade、rollback、uninstall 和 hubd 启动恢复共用 `<HUB_HOME>/install.lock`。OS 持有锁句柄，进程退出后释放，锁文件保留；第二个 CLI 获取锁后先恢复 journal，再执行自己的操作。CAS 对象仍是不可变缓存，跨资源事务的提交点为 SQLite 事务提交，恢复目标是目录、已安装记录和 current 一致。

install/upgrade 的 journal 先记录全部依赖计划、原版本目录是否存在和独占暂存根 `tools/.install-<operation_id>`。来源安装至该根后，逐个把本次新增版本改名到 `tools/<tool_id>/<version>`，既有共享依赖不替换。随后同一个 SQLite 事务登记全部版本、切换根与依赖 current、记录升级通知并把 journal 标为 committed。成功或重启都走相同清理路径。

| 操作/阶段                                    | SQLite 状态                              | 恢复行为                                                           |
| -------------------------------------------- | ---------------------------------------- | ------------------------------------------------------------------ |
| install/upgrade：写 CAS、物化或发布部分目录  | prepared；旧记录/current 有效            | 删除计划中本次新增版本和该操作暂存根；保留既有版本/共享依赖        |
| install/upgrade：提交后、清理前              | 全部版本/current/通知与 committed 同事务 | 保留完整新版本，只删除该操作暂存根与 journal                       |
| rollback：提交前/后                          | current 与 journal 同事务                | 提交前保留旧 current；提交后保留目标根与依赖 current；清理 journal |
| uninstall：目录改名至 `.uninstall-<uuid>` 后 | prepared，原记录/current 仍在            | 将暂存树改回原位置，再移除 journal                                 |
| uninstall：数据库删除提交后                  | 版本/current 已移除，committed           | 继续删除该暂存树；重复恢复不重新登记                               |

只清理 journal 对应的路径，不扫描旧 fixture。开始修复前校验整条 journal 的操作、版本路径与暂存归属；冲突或无法恢复时保留 journal 并显式报错。源失败和 SQLite 错误也使用恢复路径，目录恢复失败不会假称成功或丢弃 journal。

Windows 测试由父进程持有真实 CLI Child，在阶段标记握手后强制结束，再启动新 CLI 重复恢复并验证锁释放、完整性与共享依赖。这是**进程崩溃恢复**证据，不代表断电或设备写缓存持久性已验证。`test-hooks` 是非默认编译 feature；默认构建忽略 `HUB_TEST_STAGE`，阶段钩子不自行杀进程。

## 依赖与运行中升级

解析器按 `dependencies.tools` 与 `requires` 的能力/版本约束选择全图一致的版本，按依赖优先顺序安装；跨分支共享约束参与回溯，循环/冲突明确失败。安装/升级会检查变更后的 current 集合仍满足其他已安装工具的要求。rollback 解析已安装版本的目标依赖图并在同事务切换；仍被其他工具依赖的版本不能直接卸载。

运行中 daemon 保持启动时选中的包，升级并排安装新版本，不替换旧实例文件；重启后读取 SQLite current。升级通知写入 `upgrade_notifications`，hubd 向已声明并订阅 `hub.tool.upgraded` 的实际消费者发送既有 `$/event`，publisher 为 `com.hub.system`。没有匹配订阅者时保留 pending。`delivered` 表示已派发，不是消费者 ACK 或恰好一次保证；本批 E2E 实际观察了 SDK callback。日志也记录升级，但日志不是消费证据。

## SQLite 与业务接口

数据库为 `<HUB_HOME>/data/hub.sqlite3`，启用 WAL 和外键。schema 0→1 创建业务表，1→2 创建 `current_tools`，2→3 创建 journal/通知；每步事务提交并登记 `schema_migrations`/`user_version`。未知高版本拒绝。Windows 已验证 0/1/2→3、v3 提交前中断/重开、重复打开及 v4 拒绝。

| 数据                          | 业务入口和约束                                                                                                                                                  |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| tool_data                     | 已认证会话的 `hub.data.get/set/query`，`(tool_id,key)` 命名空间隔离；prefix/limit 查询                                                                          |
| tool_config                   | 同一数据接口的 `config/<key>` 路由；query `{"kind":"config","prefix":"...","limit":100}`                                                                        |
| installed_tools/current_tools | CLI 事务登记和版本历史；query `{"kind":"directory"}` 返回全部已安装版本及 current；RPC 结果为 `{"items":[...]}`                                                 |
| plugin_state                  | dev link、plugin list/status/enable/disable 与 hubd 启动读取数据库；JSON 只在未登记时单向导入，不再双写；runtime_state 记录实际 running/failed/disabled/stopped |
| call_records                  | core 通过抽象有界审计通道发送记录，CLI SQLite 订阅逐条落库并 ACK；core 不依赖插件                                                                               |

调用方收到能力结果前等待审计确认；队列容量 32，生产者等待形成背压。已认证的有效目标调用在权限/路由/执行错误时也记录结果码。会话断开或回复失败先取消活动调用、限时排空任务，再断开会话；hubd 关闭连接后移除发送端并等待审计排空。落库错误通过 RPC 与 stderr 可见，退出 flush 返回错误使 daemon 非零退出。强杀 hubd 时尚未确认的调用不保证落库。Windows 已验证 1100 次并发请求、232 条关闭队列排空、失败 ACK、业务数据重启与工具命名空间隔离。

插件 enabled 为持久化期望状态，runtime_state 是实际状态快照；运行中动态启停与 config.toml 生产配置接线仍归 C09，不以本批持久化验收代替。

## Ed25519 制品签名

可选 `hub.artifact.sig.json` 格式为 `{"key_id":"release-key","signature":"<128 hex chars>"}`。签名字节由 `ArtifactManifest::signing_bytes()` 生成：相对路径统一为 /，按路径排序、拒绝重复/不安全路径，再序列化为紧凑 JSON。新签名跨 Windows/Unix 使用同一格式；验签同时兼容此前按本机分隔符生成的签名。`hub.artifact.sig.json` 和根 `hub.artifact.json` 不参与自我哈希；包内已有 artifact 描述时，必须与实际 payload 的文件集合、哈希、大小和可执行位完整一致。Windows 从该描述保留 Unix 可执行位的签名元数据，不凭 Windows 文件权限推断该位。

local/GitHub source 共用验签策略。CLI 读取 `<HUB_HOME>/trusted-keys.json`，例如 `{"trusted_keys":{"release-key":"<64 hex chars>"},"require_signature":true}`。缺配置默认允许无签名包；已附签名若不受信任或不匹配则拒绝。GitHub 优先下载 `<archive-name>.sig.json`，其次为 `hub.artifact.sig.json` release asset；sidecar 按实际接收长度限制为 64 KiB。源码归档也可内嵌签名；外部 sidecar 只绑定唯一工具包，与内嵌签名冲突时拒绝。拒绝不发布安装目录、不切换 SQLite current，可能保留不可变 CAS 缓存对象。无平台代码签名证书不豁免 Ed25519 制品验签。

## GitHub 来源与私有凭据

`hub install https://github.com/owner/repo#ref` 按 ref 查询 release tag；无 ref 时查 latest。优先选择名称含 hub-tool 的 .tar.gz/.tgz/.tar.zst release asset；没有附件时用 release 源码 tarball。release 不存在时使用指定 tag/branch 的 tarball；未指定 ref 时先查询 default_branch。ref 按单个 URL path segment 编码，例如 feature/work → feature%2Fwork。版本取实际 hub.tool.toml，不从 ref 文本猜测。升级通过已有 HUB_SOURCE 选择来源，安装/升级继续走单锁与 SQLite journal 事务。

API base 默认 https://api.github.com，可通过 HUB_GITHUB_API_BASE 配置 Enterprise API；HTTP 仅允许 loopback 模拟服务，禁止 URL userinfo/fragment。私有资产优先使用 API asset url 并请求 octet-stream，兼容只有 browser_download_url 的响应。最多跟随 5 次重定向，拒绝 HTTPS 降级。Authorization 仅发送给配置 API 的同源（scheme/host/port）；一旦跨源，之后即使跳回 API 也不恢复 token。错误不回显响应体、token 或带查询串的下载 URL。401/普通 403 提示鉴权；429、remaining=0 或 Retry-After 对应的 403 提示限流与数值 reset/retry-after，不自动重试。

取值顺序为 `GithubSource::with_token` 显式值 → 非空 `HUB_GITHUB_TOKEN` → 系统安全存储。没有新增公开 token 管理命令；调用方可使用 `credential_scope()` 与 `CredentialStore::save/remove` 明确管理。token 不允许空白/控制字符，任何来源都不自动明文持久化。系统后端为 Windows Credential Manager/macOS Keychain（keyring 3.6.3），service=com.hub.github，`account=<规范 API base>/repos/<owner>/<repo>`。系统读取在 blocking 线程按需进行，错误显式返回，不静默降级为明文文件。loopback HTTP 默认不访问系统存储。

本机测试只使用注入内存后端。`HUB_TEST_CREDENTIAL_TOKEN` 入口仅存在于非默认 test-hooks 构建，正常构建已实际验证忽略该变量；没有生产文件 token 替身。真实系统 roundtrip 测试默认 ignored，必须同时满足 GitHub-hosted runner、明确 opt-in 和 target 内 HUB_HOME，使用 UUID 独占凭据项并只删除自己创建的项。CI Windows/macOS 接线已保存，尚未取得远端运行证据；本机没有读写当前用户凭据。

## 复现本批 E2E

先将 `CARGO_HOME`、`CARGO_TARGET_DIR`、`TMP`、`TEMP` 和测试 `HUB_HOME` 显式指向项目 `target` 内；本机目标目录为 `target/c04-target`。所有 fixture 新建 UUID 子目录，不清理旧 fixture/旧进程。

```text
cargo build -p hub-cli --locked --offline
python -I -B crates/hub-cli/tests/c04c05_e2e.py --production
cargo build -p hub-cli --features test-hooks --locked --offline
python -I -B crates/hub-cli/tests/c04c05_e2e.py
```

测试从 `CARGO_TARGET_DIR/debug` 找 CLI/fixture，未设置时使用项目 `target/c04-target/debug`，启动前验证隔离路径。主套件 9 项含逐阶段子用例；阶段等待、CLI 执行和 daemon 关闭均有期限，只终止父测试本次持有的 Child。CI Windows/macOS matrix 已接线，macOS/CI 实际运行结果本批未取得。

C06 复现顺序（沿用以上隔离环境；不要在开发机执行系统凭据 ignored 测试）：

```text
cargo build -p hub-cli --bins --locked --offline
python -I -B crates/hub-cli/tests/c06_e2e.py --production
cargo build -p hub-cli --features test-hooks --example signature_fixture --bins --locked --offline
python -I -B crates/hub-cli/tests/c06_e2e.py
```

C06 六项测试覆盖完整 CLI 生命周期、可信 sidecar/内嵌签名、八种签名或描述拒绝、token 优先级/鉴权/限流、同源与跨源重定向、循环/不安全 URL 和错误脱敏，并核对安装目录、SQLite 完整性/current/journal。fixture signer 使用公开固定测试密钥，仅接受项目 target 内包路径。CLI 执行限时 35 秒，signer 15 秒，模拟服务读写和关闭有限时；只回收本次持有的 Child，旧 fixture 保留。

## CAS 传输格式 v1（C07）

来源源码归档与 CAS 传输封装是不同格式。CAS 封装使用 tar.zst：首项必须为普通文件 `hub-cas.json`，后续为每个不同哈希的普通文件 `blobs/<64位小写BLAKE3>`，每个 blob 恰好一次。描述为：

```json
{
  "format": "hub-cas",
  "version": 1,
  "artifact": {
    "files": [
      {
        "path": "bin/tool",
        "hash": "<64 hex chars>",
        "size": 123,
        "executable": true
      }
    ]
  },
  "signature": null
}
```

artifact 与既有 `ArtifactManifest`/Ed25519 签名字节一致；路径必须为 UTF-8、使用 /，保留相对路径、hash、size、executable。signature 可携带既有签名，不能把自我描述或签名 sidecar 加入 payload。未知格式/版本/字段、重复或大小写冲突路径、文件与父目录冲突、不同大小的同 hash、Windows device/ADS/路径穿越、绝对路径均拒绝。原始 tar 条目读取不接受 PAX/GNU 元数据替换、软/硬链接、目录或特殊类型；blob 缺失/重复/未声明、hash/size 不符、截断及非零尾部均失败。只有全部校验和签名通过后 import 才返回描述；失败可能保留已验证的不可变缓存对象，不产生已安装根。

`TransferLimits` 可配置 max_files、max_blob_bytes、max_total_bytes、max_manifest_bytes、max_archive_bytes，默认分别为 100000、1 GiB、8 GiB、16 MiB、8 GiB+64 MiB。total 按全部路径的文件尺寸求和，重复内容也计入，防止别名放大物化大小。归档导入还限制解压流总长；zstd 解码窗口上限 128 MiB。大小在读取中限制，临时对象只在长度与 BLAKE3 均正确后发布；现有损坏 blob 通过原子替换修复。导出同样限制压缩输出；输出中途失败时调用方负责自己的未完成输出文件。

接口：`TransferManifest::new` 从已有 manifest 生成 portable 封装；`CasStore::export_archive/import_archive` 读写流；`ArtifactFetcher` 提供 manifest/object 读取流，网络层负责鉴权、重定向和有界超时；`CasStore::fetch_artifact` 先读取和验证远端 manifest/签名，再实际校验本地 blob，只请求缺失或损坏对象，已有完整对象不重复获取。可观测 fetcher 已证明首次请求两份独立 blob、再次零请求、损坏一份只请求一份、错误 hash 不发布、缺签名策略在请求 blob 前拒绝。没有新增 Server 或二进制 diff 算法。

source-local 对首项为 hub-cas.json 的 .tar.zst 自动走 CAS 导入，物化经过验证的 payload 并保留 descriptor/签名，再复用现有安装事务；GitHub 资产也复用此入口。原 .tar.gz/.tgz/普通 .tar.zst 来源归档继续兼容，签名策略不变。`LocalDirectorySource::with_archive_limits` 可收紧来源归档的文件数、条目数、压缩与解压 payload 大小，重复/链接路径拒绝；默认沿用上述限额。未增加公开 CLI pack/import 命令，Plan14 发布命令不在本批。

## GC、在途安装与锁顺序（C08）

`CasStore::protect()` 返回进程级共享使用保护 `CasLease`；调用方从获取/导入对象开始，持有到持久根发布结束，随后释放。put/ingest/materialize/import/export/fetch 内部保护各自执行窗口；需要跨多个调用发布根时由调用方持有外层保护。同进程同仓库的嵌套保护复用 OS 句柄，等待 OS 锁时不持有本进程注册表互斥锁。不能持有共享保护调用 GC。

固定顺序为 `install.lock → store/.gc.lock → store/.cas.lock`。安装/升级持有 install.lock 与 .gc.lock 共享保护，覆盖对象写入、目录物化、artifact 根写入、发布目录、SQLite current/journal 提交及清理。回滚/卸载/恢复也保护目录和根变更。GC CLI 先获取 install.lock 并恢复未完成 journal，再获取 .gc.lock 独占保护，最后在 .cas.lock 内清理；库 GC 不反向获取 install.lock。GC 必须在取得独占保护后扫描根，不能提前形成过时根快照。显式 roots 的 collect_garbage 接口要求调用方提供完整权威根；通常使用 collect_garbage_from_installations。

OS 句柄在正常退出或进程崩溃后释放，锁文件保留，不靠删锁文件恢复。保护活跃时 GC 等待；进程崩溃后，已发布根仍保护对象，未发布且无其他引用的对象允许回收。GC 不删除已安装工具引用的共享 blob；卸载一个工具后，另一工具仍有引用则保留。只清理能证明无引用的对象；未扫描或删除旧 fixture/旧进程/历史 .part。

Windows 已通过独立进程测试：四个 put 同时写相同内容只有一份 blob；GC 在实际锁握手处等待；对象写入/发布、根发布前/后、真实 CLI 的 artifact/目录/SQLite 提交、卸载暂存、GC 持锁/删除后各阶段父进程持有 Child 并强制终止，验证锁释放、恢复和引用保留。两个不同工具实际 CLI 安装后共享一份 payload，卸载其一后 GC 保留另一工具。进程崩溃证据不代表断电持久性。

受控 EXDEV 单测证明 hard_link 失败时复制并保留内容；Unix 权限/硬链接 mode 隔离测试已实现但本机 Windows 不运行 cfg(unix) 分支。没有使用/挂载第二卷，真实跨卷、macOS、远端 CI 均待验证，C07/C08 整体保持未关闭。

## C07/C08 复现

沿用 target 内隔离环境；本批 CARGO_HOME=target/cargo-home、CARGO_TARGET_DIR=target/c04-target。完整日志前缀 `07-backend-c07c08-`。

```text
cargo test -p hub-cas -p hub-plugins -p hub-cli --lib --bins --examples --features hub-cli/test-hooks --locked --offline
cargo build -p hub-cli --features test-hooks --bins --example signature_fixture -p hub-cas --example cas_process_fixture --locked --offline
python -I -B crates/hub-cli/tests/c07c08_e2e.py
```

cas_process_fixture 仅为 target 内验收示例，不是公开命令。E2E 使用新 UUID 根，spawn 前校验绝对路径；阶段与实际锁阻塞均有 PID 握手，CLI/fixture 等待和回收有期限，只回收本轮持有的 Child。默认生产构建没有测试屏障/信号入口。

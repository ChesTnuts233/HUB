# 已完成部分独立验收：Windows

验收日期：2026-11-13；本批结束约 18:02（Asia/Shanghai）。角色：reviewer。仅修改本报告、reviewer-* 日志及 target 内标准测试产物，没有修改业务源码、依赖、lock、开发者报告，没有提交、发布或部署。

最新状态索引：独立动态复验已关闭 **R1、R2、R3**。R4 正常功能及原断言缺口已通过复验，但生产日志转发仍有新增 **R5 / P1 慢调用方背压缺陷**，本轮保留 R4 开放，待该阻断项修复。以下早期失败和平台欠项保留为历史，最新逐项结论见报告末尾。

## 结论

**按已交付功能分项接收，不认定 Plan01–08 或整个产品全部完成。** Windows 上的协议/Schema、外部插件与生命周期、进程树、安装恢复/SQLite/依赖/审计、签名与凭据隔离、CAS/GC、CLI 与三语言 SDK，均有本轮独立运行证据。GitHub 归档下载的内存限额缺口列为 P1，来源模块只能有条件接收。前端首批预览的六视图与基础交互获得浏览器证据，但当前共享工作区包含持续开发的新 adapter/SchemaForm：出现过详情白屏回归，最终 typecheck 已通过，最新 bundle 的交互尚需复验；lint/format 尚失败，不能把旧预览成功等同当前前端完整通过。

本轮最终 cargo test --workspace 成功。之后 hub-app/Cargo.toml 被并行开发加入 Tauri 依赖，紧接着的 locked/offline workspace build 因本地没有 tauri 索引包而失败。这是新增范围的依赖/快照限制，不能归为旧 Windows 功能测试失败，也没有据旧构建日志宣称当前 workspace 构建成功。

## 范围与证据约束

对照原始 Plan01–08、03-07-closeout、reports/01.md–08.md、handoffs/backend-current.md，以及实际 git status/diff、源码与现有测试；报告中的自述仅用作索引。本批不关闭 C12/C13、Tauri 桌面集成、Plan09–15，也不承认未实际运行的 macOS/远端 CI、真实第二卷、隔离账号系统凭据 roundtrip 或完整前后端真实联调。

Cargo 使用 D:/HUB/target/cargo-home 与独立 D:/HUB/target/reviewer-target；TMP/TEMP 为 target/reviewer-tmp。现有测试自己的 UUID fixture、HUB_HOME、下载与缓存均在 target。系统凭据 roundtrip 保持 ignored，未访问当前用户凭据。保留旧 fixture/进程/缓存，未 cargo clean；只停止本轮持有的测试 exec session。旧 4173 预览访问时连接被拒绝，没有按旧 PID 操作；自行启动 4174 preview，验收后通过其 exec session Ctrl-C 停止。

### 快照

- 初始保留证据 reviewer-snapshot-1.log（09:30:52Z）：fmt、Schema42、workspace build 成功，只代表该旧快照。
- reviewer-snapshot-2.log 记录本轮开始时间、HEAD 7ab2e7cdb49565cf0f9f7a3e955347da71704914、git 状态及源码 SHA256。枚举含已删除的 web/hub/src/index.ts，Get-FileHash 对这一项报不存在；其他条目已写入，不能视为缺失文件的有效哈希。
- Cargo.lock 本轮记录一直为 01C89B764AC165121D68E406D5C308BF70CBFDC2B73102D5A24E96CBB1CB595C；pnpm-lock 从 0A05F372... 变为 4E189698...，来自前端并行开发，未由 reviewer 写入。
- core 首次测试快照 lib.rs 为 00021E6D...，发现断连/进度转发等待问题；后续实现改为先释放 call future，lib.rs 最终后端复验为 017C5E0A...。完整 SHA256 见 reviewer-core-current-snapshot.log、reviewer-snapshot-3.log、reviewer-backend-snapshot-4.log。
- hooks E2E 所用真实 hub/hubd/CAS/signature fixture 二进制哈希见 reviewer-e2e-binary-snapshot.log；对应源码见 reviewer-e2e-snapshot-3.log。E2E 后未用其他目录旧二进制替代。
- 前端 r2/r3/r4/r5 各有 reviewer-frontend-snapshot-*，r4 前后 App.tsx 哈希不同，明确是开发中版本。r4 typecheck/白屏证据不能代表 r5；r5 typecheck 通过，lint/format 失败。最新汇总见 reviewer-final-gate-snapshot.log。
- 使用原生只读哈希分批记录时间和 lock，不声称每条命令有原子固定快照；凡前后发生变化，均在下面标出需新快照复验。r5之后前端源码仍继续变化，本文“当前”质量门结果严格指r5执行快照，不能推定之后代码仍有同样缺陷或已经通过。

## 按模块验收矩阵

| 模块/条款 | 本批状态 | 独立源码与验证证据 | 不能据此关闭的范围 |
|---|---|---|---|
| Plan01：workspace/工具链/统一入口/CI | Windows 骨架可接收；当前完整构建待复验 | Cargo.toml、package.json、justfile、.github/workflows/ci.yml；workspace-test-r4；初始构建及后端 hooks 构建 | 远端 CI/macOS 未运行；新增 Tauri 依赖导致后续 build 无离线证据；统一 fmt 脚本未覆盖新增 tsx/css |
| Plan02：方法、帧、清单、Schema | Windows 已交付项通过 | hub-protocol/src/{lib,methods,wire,manifest,schema}.rs；17 tests；半包/粘包/超长、版本三结果、合法与非法字段、包内路径；Schema42 与两 SDK/单文件生成一致 | macOS 未独立运行；系统范围不随本条扩张 |
| C00：隔离、超时、持有 Child 回收 | 已交付入口通过 | production_plugin_host 无效 home 启动前拒绝；Rust/Python helper canonical/commonpath 检查、有限等待；本轮现有 E2E 正常结束 | 首次 core 测试仍出现无超时等待，见已修复快照回归；并不声称所有未来测试都有限时 |
| C01：七扩展与生产外部宿主 | 已交付 Windows 路径通过 | core/external_plugin.rs、plugins/external_host.rs、external_extensions.rs；生产宿主4 tests；plugin-test 七模板；错误 token/声明拒绝，真实 middleware 执行与崩溃重启 | 七类生产业务不是全部逐类端到端验证；不能把七模板基本一致性解释为完整网络/UI 插件业务验收 |
| C02：生命周期、RPC、权限/进度/事件/并发 | 后续修复快照通过 | hub-core/src/lib.rs、rpc.rs；最终27 tests，覆盖依赖顺序/失败隔离/取消/超时/断连/排队/事件；RPC 审计 focused 复验通过 | 首次挂起日志保留，不能回填成初始即通过 |
| C03：真实 TCP、token、Windows 进程树 | Windows 通过 | plugins/runtime.rs、transport_tcp.rs、transport_stdio.rs；runtime_c03 两项：Python oneshot 与 exe daemon 双向调用、正常关闭/强制结束工具及孙进程；plugins 单测含 Python 环境复用/令牌 | macOS/Unix 监护与权限实际运行未验证；不接触真实 DCC |
| C04：journal/锁/安装升级回滚卸载/恢复 | Windows 通过 | cli/lib.rs 安装/发布/恢复；install_lifecycle9 + c04c05_e2e9，首次/升级各阶段、回滚/卸载阶段崩溃及幂等恢复，保留旧版本、锁退出释放 | 是进程崩溃证据，不是断电；完整 Plan07 的可配置旧版本保留策略等未自动验收 |
| C05：SQLite/依赖/审计/升级通知 | Windows 已交付路径通过 | data_local.rs、dependency.rs、cli/audit.rs、hubd.rs；schema0/1/2迁移及未知版本拒绝、依赖冲突/循环/共享与失败恢复、真实重启持久化；232队列与1100请求审计、DB失败可见、升级旧实例/新实例与消费者通知 | 通知 delivered 是派发，不是客户端 ACK；macOS 未验证 |
| C06：GitHub/验签/凭据与HTTP边界 | 功能用例通过；有 P1，条件接收 | source_github.rs、source_local.rs、credentials.rs；c06_e2e6、可信/错误/缺失/冲突签名负例、token优先级与跨源移除、降级/循环重定向/脱敏；默认构建忽略凭据测试入口 | 归档网络接收无限额，见 R1；真实系统凭据 roundtrip ignored；无公网真实私有仓库验证 |
| C07：CAS传输/物化 | Windows 已交付路径通过 | cas/lib.rs、transfer.rs；CAS14 tests，归档往返、只取缺失/损坏对象、路径/链接/重复/损坏/尺寸拒绝；CLI签名归档生命周期 | EXDEV 为受控分支注入，未使用真实第二卷；Unix权限测试未在Windows执行 |
| C08：CAS并发/GC | Windows 通过 | lease.rs 的共享保护和独占 GC；固定 install→gc→cas 顺序；c07c08_e2e8：独立进程put/锁屏障/崩溃释放/共享blob卸载后保留 | macOS、断电和真实跨卷未验证 |
| C09：配置/在线插件/管理鉴权/JSON/codegen | Windows 已交付路径通过 | config.rs、daemon_plugins.rs、core/rpc.rs、cli/templates/codegen/plugin_conformance；c09_e2e7，16协议码退出映射、管道EOF、Python模板不改代码调用、三语言编译/typecheck/lint、不覆盖、错误插件指出set-get | 不计入新桌面IPC/GUI；正常构建测试入口两项负例通过 |
| C10：Rust/TS/Python SDK | Windows 通过 | Rust writer.rs 有界队列16、取消不截帧/写超时断开；Rust9、Node22.14 SDK15、Python每形态17；端点/token更新、注册/订阅恢复、超时/取消/关闭竞态 | 不以这些替代 C12 真实 hubd 三角/真实重启；Rust async 设计按原计划 |
| C11：Python最低/当前运行时/单文件/离线安装 | Windows 通过 | 3.7.9、3.12.13包测试；3.7.9/3.14.4包、单文件、新wheel、新离线安装目录各17；uv offline构建sdist再wheel，--no-deps仅安装hub-sdk；生成一致性、Ruff通过 | 3.14.4是实际测得版本，不宣称已确认最新发布；未在其他平台运行 |
| Plan08首批：React/Vite、共享CSS token、六视图/示例/双语/主题 | 早期预览交互可接收；当前新快照部分待复验 | web/hub、web/ui；六导航/搜索空状态/清除/非法地址/未接线操作/语言主题实际操作；示例明确不伪造成功；深色设置截图目视检查；1251×1278无横向溢出 | r4详情白屏后r5仅typecheck复验；lint/format仍失败；1280/375、定量WCAG、最新bundle全流程未验证；组件/前端E2E测试未交付；当前无shadcn，不把预览当完整组件库验收 |

## 发现与处理建议

### R1 · P1 · GitHub归档在接收阶段绕过内存/压缩尺寸上限（未修复）

- 责任人：后端开发。位置：crates/hub-plugins/src/source_github.rs:294（download_bytes），source_local.rs:117（extract_archive），cas/transfer.rs:23（max_archive_bytes）。
- 触发：release附件或源码tarball响应返回大体积/持续chunked数据；执行安装或升级。即使归档最终会因压缩尺寸拒绝，也必须先经过 response.bytes() 完整驻留内存，再 to_vec() 复制，再 fs::write()，然后才在本地解包阶段查 metadata.len()。
- 期望：网络接收即按明确上限拒绝；Content-Length可先校验，无长度/分块响应按累计字节限制，流式写独占临时文件，失败只回收本次临时产物；不要先整包分配。
- 实际：下载函数无压缩字节计数/Content-Length上限，后置归档限额不能保护接收阶段，还会多一份整包内存拷贝。影响为来源可使CLI/HUB安装进程内存耗尽，签名检查无法事先保护这段资源使用。
- 证据等级：独立静态确认，未在共享机器做大流量/OOM注入；现有c06/c07负例验证的是签名、解包及CAS限额，不覆盖HTTP接收上限。建议增加小上限的本地Content-Length/chunked用例，由后端修复后单独复验。

### R2 · P2 · 当前前端lint/format仍失败（并行开发快照）

- 责任人：前端开发。复现：Node22执行根ESLint针对web/hub/src、web/ui/src、sdks/typescript/src；Prettier --check web/hub/src web/ui/src。
- 期望：新增adapter/SchemaForm与预览纳入同一质量门，lint/format退出0。
- 实际：r5中 App.tsx:8 的 useMemo、demo-provider.ts:223 的 _operation 未使用；format报告7文件。日志 reviewer-frontend-lint-r5.log、reviewer-frontend-format-r5.log。这不推翻旧预览已实现的所有交互，但当前树未达到质量门。
- 建议：前端完成本批后修正unused与格式，并将根fmt/fmt:check的web扩展名覆盖tsx/css（目前web/**/*.{json,ts}会漏掉新增页面/样式）。这是下批收口条件，reviewer未代修。

### R3 · P2 · 英文详情中的示例发布者未本地化（静态确认）

- 责任人：前端开发。位置：web/hub/src/data/demo-provider.ts:26，以及详情显示tool.publisher。
- 触发/期望：切换English并打开Atlas详情，应使用相应语言的示例界面内容。
- 实际：publisher是固定字符串“HUB 示例团队”，而name/description已为双语结构。外部作者原名可保持原名，但该内置示例内容是项目自带文案，当前不满足Plan08“中英文切换后没有未翻译文案”的完整标准。
- 建议：给内置示例publisher提供本地化资源或使用不含语言的固定品牌名；新bundle复验时一并检查。

### 已观察到、后续源码已修复的快照回归

- 内核 P1：00021E6D... 版本在目标断开/不响应取消时，仍持有progress sender的call future未释放，随后等待relay结束，产生循环等待。workspace-test-r2中RPC审计退出失败，disconnecting_target测试超过60秒未结束；只对该本轮exec session发送Ctrl-C，保留中断日志。后续源码限定call作用域并给cancel期限，017C5E0A...版本 core27、审计focused、workspace-test-r4均通过。该项按新快照关闭，旧失败不删除。
- 前端 P1：r4中invokeTarget state放在LibraryPage，DetailPage却直接引用。r4 typecheck出现TS2304，r4产物点击工具详情后body文本为空、rootChildren=0；Vite转译成功不能代替typecheck。后续将state移到DetailPage，r5 typecheck通过。**浏览器未重建/重验r5，视觉与交互关闭仍需新快照证据**，不能把旧白屏直接描述为最终源码仍必然失败。
- workspace Clippy首次all-targets失败在新增、范围外examples/c12_peer.rs（too_many_lines）；原已交付crate的lib/bin/tests定向Clippy随后通过。C12运行逻辑不在本次验收结论内。

## 视觉审查说明

识别到React19 + TypeScript + Vite SPA、普通CSS、自有web/ui组件与CSS变量token、data-theme明暗两套；未使用Tailwind或组件库，未引入依赖或迁移样式。已按层级→布局→排版→颜色→深度→图形→细节顺序检查，加载audit/antipatterns参考，未执行上游Skill脚本。

深色设置截图在实际1251×1278窗口成功，能辨认标题、表单分组和主保存操作；浅色主题和六视图有交互/DOM证据，浅色截图因Page.captureScreenshot 20000ms超时失败。工具不支持Emulation.setDeviceMetricsOverride，故1280和375的精确布局未验证。普通视口scrollWidth=innerWidth，仅证明该视口无横向溢出。没有独立运行18组WCAG对比度计算，不复用开发者历史18组日志作为本轮通过。控制台唯一采集到的error是favicon.ico 404；r4白屏以DOM和TypeScript错误为证据，不伪造未采集到的JS异常文本。完整工具回执见logs/reviewer-browser.log。

## Gate命令与结果

以下日志均为docs/plans/reports/logs/下的独立reviewer文件。PY312=sdks/python/.venv/Scripts/python.exe；PY37=target/06-python37-portable/python.exe；PY314=C:/Users/32867/AppData/Local/Microsoft/WindowsApps/python.exe；NODE22=target/06-runtime-node2214/node-v22.14.0-win-x64/node.exe。Python测试均带-I -B；Node22目录前置PATH。结果仅对应上述批次快照。

| 命令 | 结果 | 完整日志 |
|---|---|---|
| cargo fmt --all -- --check（首次） | 通过，旧快照 | logs/reviewer-fmt-check.log（无输出，exit0见先前记录） |
| cargo run -p hub-protocol --locked --example schemas -- --check（首次） | 通过，旧快照42 | logs/reviewer-schema-check.log |
| cargo build --workspace --locked（首次） | 通过，旧快照 | logs/reviewer-workspace-build.log |
| cargo test --workspace --locked --offline -j 1（r2） | 失败并中断 | logs/reviewer-workspace-test-r2.log；中断时间见reviewer-workspace-test-interrupt.log |
| cargo fmt --all -- --check（r2） | 通过 | logs/reviewer-fmt-r2.log |
| cargo clippy --workspace --all-targets --locked --offline -j 1 -- -D warnings | 失败，新增C12 example | logs/reviewer-clippy-r2.log |
| cargo test -p hub-core --locked --offline -j 1 rpc::tests::failed_reply_cancels_active_call_and_waits_for_audit_before_disconnect -- --exact --nocapture | 通过，修复后1项 | logs/reviewer-core-audit-focused.log |
| cargo test -p hub-protocol -p hub-plugins -p hub-sdk-rust --locked --offline -j 1 --lib | 通过，17/37；凭据1 ignored；Rust SDK此入口0项 | logs/reviewer-protocol-plugins-sdk.log |
| cargo test -p hub-core -p hub-sdk-rust --locked --offline -j 1 | 通过，core27、SDK集成9 | logs/reviewer-core-sdk-r3.log |
| cargo clippy -p hub-cas -p hub-cli -p hub-core -p hub-plugins -p hub-protocol -p hub-sdk-rust --lib --bins --tests --features hub-cli/test-hooks --locked --offline -j 1 -- -D warnings | 通过 | logs/reviewer-clippy-baseline-r3.log |
| cargo run -p hub-protocol --example schemas --locked --offline -j 1 -- --check | 通过，42 | logs/reviewer-schema-r3.log |
| cargo build -p hub-cli -p hub-cas --features hub-cli/test-hooks --bins --examples --locked --offline -j 1 | 通过 | logs/reviewer-build-hooks.log |
| PY312 -I -B crates/hub-cli/tests/c04c05_e2e.py | 通过，9 | logs/reviewer-c04c05-e2e.log |
| PY312 -I -B crates/hub-cli/tests/c06_e2e.py | 通过，6及签名负例 | logs/reviewer-c06-e2e.log |
| PY312 -I -B crates/hub-cli/tests/c07c08_e2e.py | 通过，8 | logs/reviewer-c07c08-e2e.log |
| PY312 -I -B crates/hub-cli/tests/c09_e2e.py | 通过，7含三语言生成 | logs/reviewer-c09-e2e.log |
| cargo fmt --all -- --check（r4） | 通过 | logs/reviewer-fmt-r4.log |
| cargo test --workspace --locked --offline -j 1（r4） | 通过，含CAS14/CLI16/hubd1/lifecycle9/host4/runtime2/core27/plugins37/protocol17/SDK9；凭据1 ignored | logs/reviewer-workspace-test-r4.log |
| cargo build --workspace --locked --offline -j 1（r4） | 失败，后续新增Tauri依赖未离线分发 | logs/reviewer-workspace-build-r4.log |
| PY312 -I -B crates/hub-cli/tests/c04c05_e2e.py --production | 通过，默认构建忽略故障钩子 | logs/reviewer-production-crash-hooks.log |
| PY312 -I -B crates/hub-cli/tests/c06_e2e.py --production | 通过，默认构建忽略凭据替身 | logs/reviewer-production-credential-hooks.log |
| NODE22 --experimental-strip-types --test sdks/typescript/test/*.test.mjs | 通过，15 | logs/reviewer-typescript22-test.log |
| NODE22 node_modules/typescript/bin/tsc -p sdks/typescript/tsconfig.json --noEmit | 通过 | logs/reviewer-typescript-typecheck.log |
| PY312 -I -B sdks/python/tools/run_tests.py package | 通过，17 | logs/reviewer-python312-package.log |
| PY37 -I -B sdks/python/tools/run_tests.py package | 通过，17 | logs/reviewer-python37-package.log |
| PY37 -I -B sdks/python/tools/run_tests.py single-file | 通过，17 | logs/reviewer-python37-single.log |
| PY312 -I -B sdks/python/tools/generate_protocol.py --check | 通过，Python/TS共享生成 | logs/reviewer-sdk-generated-check.log |
| PY312 -I -B sdks/python/tools/build_single_file.py --check | 通过 | logs/reviewer-sdk-single-check.log |
| uv build --python sdks/python/.venv/Scripts/python.exe --out-dir target/reviewer-python-dist --offline sdks/python | 通过，sdist→wheel | logs/reviewer-python-dist.log |
| uv pip install --python target/06-python37-portable/python.exe --target target/reviewer-python-installed37 --no-deps --offline target/reviewer-python-dist/hub_sdk-0.1.0-py3-none-any.whl | 通过，仅hub-sdk | logs/reviewer-python-install37.log |
| PY37 -I -B sdks/python/tools/run_tests.py installed --site-dir target/reviewer-python-installed37 | 通过，17 | logs/reviewer-python37-installed.log |
| PY314 -I -B sdks/python/tools/run_tests.py package | 通过，17 | logs/reviewer-python314-package.log |
| PY314 -I -B sdks/python/tools/run_tests.py single-file | 通过，17 | logs/reviewer-python314-single.log |
| uv pip install --python PY314 --target target/reviewer-python-installed314 --no-deps --offline target/reviewer-python-dist/hub_sdk-0.1.0-py3-none-any.whl | 通过，仅hub-sdk | logs/reviewer-python-install314.log |
| PY314 -I -B sdks/python/tools/run_tests.py installed --site-dir target/reviewer-python-installed314 | 通过，17 | logs/reviewer-python314-installed.log |
| PY314 -I -B sdks/python/tools/run_tests.py wheel --wheel target/reviewer-python-dist/hub_sdk-0.1.0-py3-none-any.whl | 通过，17 | logs/reviewer-python314-wheel.log |
| PY37 -I -B sdks/python/tools/run_tests.py wheel --wheel target/reviewer-python-dist/hub_sdk-0.1.0-py3-none-any.whl | 通过，17 | logs/reviewer-python37-wheel.log |
| sdks/python/.venv/Scripts/ruff.exe check sdks/python | 通过 | logs/reviewer-python-lint.log |
| sdks/python/.venv/Scripts/ruff.exe format --check sdks/python | 通过 | logs/reviewer-python-format.log |
| NODE22 node_modules/typescript/bin/tsc -p web/ui/tsconfig.json --noEmit | 通过 | logs/reviewer-ui-typecheck.log |
| NODE22 node_modules/typescript/bin/tsc -p web/hub/tsconfig.json --noEmit（r2） | 失败 | logs/reviewer-hub-typecheck.log |
| 同上（r3） | 通过 | logs/reviewer-hub-typecheck-r3.log |
| 同上（r4） | 失败，TS2304 | logs/reviewer-hub-typecheck-r4.log |
| 同上（r5） | 通过 | logs/reviewer-hub-typecheck-r5.log |
| NODE22 node_modules/eslint/bin/eslint.js web/hub/src web/ui/src sdks/typescript/src（r2） | 失败 | logs/reviewer-frontend-lint.log |
| 同上（r3） | 失败 | logs/reviewer-frontend-lint-r3.log |
| 同上（r4） | 失败 | logs/reviewer-frontend-lint-r4.log |
| 同上（r5） | 失败，2错误 | logs/reviewer-frontend-lint-r5.log |
| NODE22 node_modules/prettier/bin/prettier.cjs --check web/hub/src web/ui/src（r3） | 失败 | logs/reviewer-frontend-format-r3.log |
| 同上（r4） | 失败 | logs/reviewer-frontend-format-r4.log |
| 同上（r5） | 失败，7文件 | logs/reviewer-frontend-format-r5.log |
| NODE22 node_modules/vite/bin/vite.js build web/hub --configLoader runner --outDir D:/HUB/target/reviewer-web-dist（错误入口） | 失败，验收命令路径错误，非产品失败 | logs/reviewer-frontend-build.log |
| NODE22 web/hub/node_modules/vite/bin/vite.js build web/hub --configLoader runner --outDir D:/HUB/target/reviewer-web-dist（r2） | 通过，仅Vite转译打包 | logs/reviewer-frontend-build-r2.log |
| 同上（r4） | 通过，仅Vite转译打包 | logs/reviewer-frontend-build-r4.log |
| NODE22 web/hub/node_modules/vite/bin/vite.js preview web/hub --configLoader runner --outDir D:/HUB/target/reviewer-web-dist --host 127.0.0.1 --port 4174 --strictPort | 启动成功，验收后仅本轮session停止 | logs/reviewer-preview-server.log |
| browser 六视图/搜索空状态/表单/未接线/语言主题/截图/详情回归 | 分项通过；r4详情失败；精确1280/375未验证 | logs/reviewer-browser.log |
| git diff --check | 通过，CRLF warning不计失败 | logs/reviewer-git-diff-check.log |

### 失败对应的关键原文

- workspace-test-r2：test rpc::tests::failed_reply_cancels_active_call_and_waits_for_audit_before_disconnect ... FAILED；test tests::disconnecting_target_fails_pending_call_as_crashed has been running for over 60 seconds。未等待整套无限结束，退出1为本轮session中断，不伪造完整失败汇总。
- clippy-r2：error: this function has too many lines (121/100)；error: could not compile hub-sdk-rust (example c12_peer) due to 1 previous error。
- workspace-build-r4：error: no matching package named tauri found；required by package hub-app v0.1.0 (D:/HUB/crates/hub-app)。离线新增依赖缺失，不擅自下载/改lock。
- hub-typecheck初次：web/hub/src/App.tsx(184,21): error TS2345: Argument of type 'HubDataProvider' is not assignable to parameter of type 'SetStateAction<DemoDataProvider>'；其余资源key错误见完整日志。
- hub-typecheck-r4：web/hub/src/App.tsx(919,34): error TS2304: Cannot find name 'invokeTarget'。
- frontend-lint-r5：8:3 error 'useMemo' is defined but never used；223:17 error '_operation' is defined but never used。
- frontend-format-r5：[warn] Code style issues found in 7 files. Run Prettier with --write to fix.
- frontend-build错误入口：Error: Cannot find module 'D:/HUB/node_modules/vite/bin/vite.js'；已改为实际包入口并通过，没有安装新包。
- 浅色截图：Error: CDP command Page.captureScreenshot timed out after 20000ms。

## 未验证/后续复验

1. 修复R1网络资源边界，按小上限HTTP模拟服务补接收阶段负例，再接收完整C06。
2. 前端完成并行开发后，固定新源码/lock快照，重建并复验详情、六视图、SchemaForm、双语、lint/format；1280/375与定量对比度仍需实际证据。Tauri/真实adapter不计本批通过。
3. 新Tauri依赖就绪后，由后端协调lock窗口，补当前workspace build/Clippy/fmt；本轮没有改锁争抢或展开新桌面业务验收。
4. macOS/远端CI、真实第二卷、隔离账号系统凭据、C12真实三角与重启、C13最终文档整合均保留待验。不要以Windows局部测试或代码接线替代。

此前供应商503不是代码失败。新增target/reviewer_gate.py曾被Auto-review拒绝，该方案已放弃，文件不存在；后续均直接使用仓库现有入口，指定日志写入与测试获准执行，未换方式重造执行器。报告自身空白检查首次发现末尾多余空行（reviewer-report-check.log），已移除；这不是业务代码失败。

## 增量复验：R1 与 C12（2026-11-13，18:16–18:21）

本节保留以上首次验收历史，不追溯覆盖旧结论。**R1 修复的静态检查和单测通过，但完整关闭仍待 C06 E2E；C12 完成独立静态审查，真实运行尚未复验。** 本批因磁盘空间不足进入阻塞终态，未据开发者成功日志认定通过。前端 R2/R3 未复验、未关闭；Tauri 不在本批范围。

### 快照与阻塞证据

- 开始、结束的源码/lock SHA256 与时间分别记录在 `logs/reviewer-r1-snapshot-start.log`、`logs/reviewer-r1-snapshot-end.log`。所记录的 15 个文件起止 Hash/Path 比较无差异；这只覆盖已记录路径，不宣称整个共享工作区冻结。
- Cargo.lock：`3C764515130AAB631478CAE386DA1E340BBEF471F6D94C4EE83CAF65B0583139`；source_github.rs：`099A083E4A1D8DCA5BD1A4F6A3FA0AB846FFAF8A285805CD54ABAD617D27D096`。完整 CLI/config/E2E/SDK/peer 哈希见快照。根锁已含新增桌面依赖，本轮没有修改锁或下载依赖。
- 开始 D 盘空闲 3,100,274,688 字节。仅使用既有 `target/cargo-home` 和独立 `target/reviewer-target`，`--locked --offline -j 1` 定向测试/构建；未执行全 workspace 构建。新 TMP/TEMP 为 `target/reviewer-tmp`，HUB_HOME 为 `target/reviewer-home`，测试 fixture 为现有测试自身创建的 target 子目录。
- 定向测试成功后空闲约 1.06 GiB，继续链接相关二进制时一度仅余 29,716,480 字节。`hubd` 链接失败，退出 101，原文：`LINK : fatal error LNK1318: 非意外的 PDB 错误: LIMIT (12)“D:\HUB\target\reviewer-target\debug\deps\hubd.pdb”`。该错误发生在极低磁盘余量下，归为构建环境/资源阻塞，不认定 R1 代码错误，也不是 Tauri 缺包错误。
- 发现极低余量后向本轮持有的构建 exec session 发送 Ctrl-C，回执显示进程已以 101 结束。18:20:28 结束快照空闲 76,636,160 字节。未清理旧缓存、fixture、进程或本轮产物，没有 cargo clean；未启动 C06/C12 的新进程。暂停后续构建、Clippy 和 E2E，等待 Lead 协调空间。

### R1 修复审查与接收状态

| 检查项 | 独立结论与源码/证据 |
| --- | --- |
| HTTP 接收内存/尺寸边界 | 静态通过：`source_github.rs:312` 的 download_bytes 使用 response.chunk，先按 Content-Length 拒绝，再按实际累计与剩余限额比较后 write_all；没有整包 bytes()/to_vec()。未知长度、chunked 不能绕过累计限额；恰好达到上限可接受。 |
| 临时文件归属/取消/错误 | 静态与已有单测通过：UUID 路径、create_new 成功后才创建 `DownloadedArchive` guard；guard Drop 只 remove_file 本次路径，没有目录扫描清理。显式错误分支先 drop 文件再传播错误；future 取消由局部析构回收。取消测试确认 partial 消失、同目录 unrelated.bin 内容不变。多下载碰撞/并发归属按 create_new 和各自 guard 静态确认，本轮没有新增并发压测。 |
| 小限额与异常响应 | `archive_receive_limits_count_chunks_and_clean_partial_files` 独立通过：32 字节上限，Content-Length=33、chunked/无长度 33 字节在服务端完成 body 前拒绝；长度/chunked 恰好 32 接受；声明32实际16拒绝；每次下载临时文件回收。 |
| 配置及 HTTP/解包一致 | `config.rs:80` 校验正数且不超过默认 8657043456；CLI `lib.rs:990` 构造同一 TransferLimits 并分别传给 GitHub/本地来源；GitHub `local_source` 继续传同一配置，`source_local.rs:117` 在解包前检查压缩大小。配置越界/合法收紧单测独立通过。 |
| 鉴权/重定向/签名 | 既有 response 的跨源后永久移除认证头、HTTPS 降级拒绝逻辑保留；sidecar 有独立64KiB限制，后续签名/安装事务入口保留。本轮插件39项和CLI17项通过；真实CLI七组的鉴权/验签/事务回归尚未运行，不引用开发日志替代。 |
| 原安装与 SQLite/current 保留 | 已独立读 `c06_e2e.py:315`：七组中新增限额用例会断言旧 payload/current/installed_tools、无 install_operations、无新版本目录/下载文件；截断/过短声明拒绝、恰好边界升级。**这些断言本轮尚未执行**，因为所需新 hooks 二进制未完成构建。 |

**R1 状态：修复已获静态及单测支持，问题保持开放待完整复验；没有发现原整包驻留问题仍存在的证据。** 关闭所需剩余动作是完成同快照 hooks 构建、运行现有 C06 七组及必要 Clippy；若源码变化需记录新快照。

### C12 独立审查及新发现

- 对照 `03-07-closeout.md:45` 与 Plan06 原始验收标准，入口为 `examples/integration/run.py`，不是 mock；它运行真实 hub/hubd 和 Rust SDK c12_peer、Python peer、TypeScript peer。三条边每代成功/错误/超时/取消各4条，两代共24条；检查错误详情、progress≥1，超时/取消还等待提供方实际发布的取消事件。
- `run.py:274` 起检查真实停止 hubd、重启并读取新 endpoint，bootstrap token 改变，三个 provider PID 不变、session 改变，随后重跑三角和三语言事件派发。peer 的注册/订阅只在首次连接时设置，因此第二代成功需要 SDK 恢复。Rust SDK supervise 重读 discovery；生产鉴权 `transport_tcp.rs:360` 对照当前 expected_token 和当前进程 token registry，未发现绕过旧 token 拒绝的改动。
- 隔离/清理：运行器启动前解析 target 内 HUB_HOME，CLI 等待20秒、RPC8秒、状态等待15秒，close 仅针对 children 列表，terminate 后5秒/kill 后5秒等待；Windows Python 使用基础解释器以匹配 provider PID。无遍历结束历史进程行为。
- core 取消清退逻辑已查看：取消后最多1秒等待调用 future，让远端 tool.cancel 有机会发出，再释放持有 progress sender 的 future 后等 relay。本次未新增 core 动态回归；上批同 SHA 的通过证据保留，不作为新的 C12 运行证据。
- **本轮 C12 真实运行、peer 构建及相关 lint 未执行成功，Windows C12 暂不新增独立通过声明；macOS/远端CI仍未验证，Plan06与跨平台C12保持未关闭。**

#### R4 · P2 · C12 运行器未验证其报告声称的日志到达，重启旧 token 拒绝缺少负例

- 责任人：后端开发。位置：`examples/integration/run.py:229`–`258`、`:294`；三语言 peer 的 exercise 均返回 logs 数量，但运行器不读取该字段。
- 可复现检查：查看 phase 中断言及 EDGE 输出，只有 code/caller/progress/output/data，没有 logs 断言或输出；假设日志传递回归为0，现有条件仍不会因此失败。成功路径也仅要求 progress≥1，而 report06 顶部描述“两次进度与日志”已通过。此处为静态确认的测试证据缺口，没有修改 peer 或注入该回归。
- 期望：成功路径断言预期日志和两次进度，必要时校验内容；重启后用第一代 token 对第二代 endpoint 发起真实 hello 并确认 PermissionDenied，再确认新连接成功。实际仅检查两代 token 字符串不同，没有发送旧 token。
- 影响：现有24路径成功不能独立证明“日志到达”和“重启后旧 token 被拒绝”两项，报告证据范围过宽；不据此认定生产日志或鉴权本身有缺陷。建议补齐现有运行器断言并复跑，reviewer 不代改业务或测试源码。

### 本次 gate 完整日志

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| `cargo test --locked --offline -j 1 -p hub-plugins -p hub-cli --lib --bins --features hub-cli/test-hooks` | 通过：plugins39、CLI17、hubd1；系统凭据1 ignored | `logs/reviewer-r1-tests.log` |
| `cargo fmt -p hub-plugins -p hub-cli -p hub-core -p hub-sdk-rust -- --check` | 通过 | `logs/reviewer-r1-fmt.log` |
| `cargo build --locked --offline -j 1 -p hub-cli -p hub-sdk-rust --features hub-cli/test-hooks --bins --example signature_fixture --example c12_peer` | 失败：exit101，极低磁盘余量下 LNK1318；环境阻塞 | `logs/reviewer-r1-build.log` |

尚未运行的命令不伪造通过/失败日志：`Python -I -B crates/hub-cli/tests/c06_e2e.py`、默认配置 C12 二进制构建与 `Python -I -B examples/integration/run.py`、定向 Clippy。恢复后先核对空间与源码/锁快照，再续跑这些入口；没有理由重新执行仍对应相同快照的全部历史测试。

## R1–R4 恢复验收准备（2026-11-13，仅静态）

本轮按 Lead 指派，仅核对实际 git status/diff、修复源码、现有测试和构建约定，未运行构建、测试、lint、浏览器或 E2E。准备快照：`logs/reviewer-r1-r4-preparation-snapshot.log`，含时间、git 状态、磁盘余量，以及 Rust/SDK/前端源码、相关 manifests、锁和入口 SHA256。开发者仍在本批定向开发，**本快照不是最终验收快照，R1–R4 均保持开放**；后续等两方终态及 Lead 明确启动后，再固定同批源码执行独立 gate。

### 当前静态核对

| 编号 | 开放定义及目前所见 | 独立关闭仍需的证据 |
| --- | --- | --- |
| R1 / P1 | HTTP 流式累计限额、Content-Length 早拒绝、create_new 后取得 guard 归属、错误/取消仅删除本次文件均保留；CLI 与本地解包使用同一 TransferLimits。source_github SHA256 仍为 `099A083E…`，Cargo.lock 仍为 `3C764515…`，与上轮小限额/配置单测快照一致。 | 新 hooks CLI/签名 fixture 构建完成后，独立运行现有 C06 七组，确认64字节三类提前拒绝、截断/过短声明拒绝、边界接受、旧目录/SQLite/current 保留及鉴权验签回归。没有源码/依赖变化时不重复全部已通过单测。 |
| R2 / P2 | 原 unused useMemo 已移除；根 fmt/fmt:check 扩展名已包含 tsx/css/html。React19/Vite SPA、普通 CSS、自有 web/ui 与 CSS变量 token、data-theme 明暗方案继续沿用。CSS有620px窄屏及360px补充规则，但静态存在断点不代表布局已通过。 | 在最后一次 CSS 修改之后，同快照通过 ESLint、Prettier、hub/ui typecheck、Vite build；用该新 bundle 实测375/1280、明暗与六视图/详情，检查溢出、可达操作和控制台。 |
| R3 / P2 | `model.ts:15` publisher 为 string 或 Localized；demo 的中文团队改为 `{zh,en}`；`App.tsx:1144` 对字符串原样显示、对本地化对象按语言取值；`desktop-contract.ts:90` 原始 publisher 原样传递。Studio Orbit 仍为字符串。 | 新 bundle 中切换中英文：内置团队显示 HUB 示例团队/HUB Sample Team，Studio Orbit 保持原名。真实外部作者原名保留同时由映射及显示分支静态确认；不冒充完整前后端真实联调。 |
| R4 / P2 | `run.py:232` 现断言成功2次进度、其他路径1次；非取消路径日志恰好1次，取消路径0或1次，符合首次进度立即取消的竞态。`:303` 起通过3秒 socket 把第一代 token 发到第二代 loopback endpoint，限长读取 hello 响应，断言 id/jsonrpc 和 PermissionDenied=-32003；随后仍检查三个 PID 不变、新 session、24路径及事件恢复。 | 独立使用默认 features 新 hub/hubd/c12_peer 运行现有 C12；必须出现各 EDGE 的 progress/logs、OLD_TOKEN_REJECTED_NEW_ENDPOINT、三个 RECONNECTED_SAME_PID_NEW_SESSION、两代 EVENT_ALL_THREE、OWNED_CHILDREN_REAPED。补现有 Python runner Ruff 检查，不能凭新增断言文本关闭。 |

本轮未新增已确认的生产代码缺陷；以上均为静态准备，不宣布 R2 格式或窄屏已通过，也不提前关闭 R3/R4。前端正在修改，格式是否满足以终态后的 gate 为准。

### 后续最小动态清单与制品来源

共同条件：先确认 Lead 启动；记录相关源码/锁、Cargo.toml、.cargo/config.toml、scripts/cargo.py、features/profile/环境及每个被执行二进制 SHA256。Rust 使用唯一既有 `D:/HUB/target/reviewer-target`，依赖缓存 `target/cargo-home`，显式 HUB_HOME 留在 target。`scripts/cargo.py` 的 TMP/TEMP 固定到 `target/test-tmp`，会覆盖外层临时路径设定。使用既有 venv Python、Node22.14便携，不安装依赖或增加构建根。

1. 每个编译 gate 使用 `PY -I -B scripts/cargo.py …`，先 `--check-space`。保持最小4GiB、警告8GiB阈值；小于4GiB停止，4–8GiB仅串行定向检查。根 profile 已是 dev debug=1/test debug=0、incremental=false，核对外层 CARGO_PROFILE_* / CARGO_INCREMENTAL 不覆盖它们。配置变化可能使旧缓存失效，不能直接用旧exe或为了预热全量构建。
2. R1：`PY -I -B scripts/cargo.py build --locked --offline -j 1 -p hub-cli --features test-hooks --bin hub --example signature_fixture` → 记录 `debug/hub.exe` 和 `debug/examples/signature_fixture.exe` 的 hooks 来源/哈希 → `PY -I -B crates/hub-cli/tests/c06_e2e.py`。两条串行，中间不切换默认构建。定向 Rust fmt；必要 Clippy 限 hub-cli/hub-plugins 的 lib/bin/tests 和 hooks，不扩成 Tauri/workspace。
3. R4/C12：R1运行结束后，`PY -I -B scripts/cargo.py build --locked --offline -j 1 -p hub-cli -p hub-sdk-rust --bin hub --bin hubd --example c12_peer`（不带 test-hooks）→ 记录这三个新二进制哈希 → `PY -I -B examples/integration/run.py`，运行器 CARGO_TARGET_DIR 与构建一致。复用现有 Python/Node 与 SDK 源码；Ruff只检查 `examples/integration` 和相关已变测试，不额外造执行器。只有出现相关 Rust/SDK 修改时才追加对应定向测试/Clippy。
4. R2质量门：Node22直接运行现有 `node_modules/eslint/bin/eslint.js web/hub/src web/ui/src sdks/typescript/src`；`node_modules/prettier/bin/prettier.cjs --check package.json web/hub/src web/ui/src`；`node_modules/typescript/bin/tsc --noEmit -p web/hub/tsconfig.json` 与 ui 的同类入口；在 web/hub 下调用现有 Vite 入口 build，输出复用 `target/reviewer-web-dist`，不清理旧目录。正式执行时记录完整实际命令和最终CSS哈希，不能用更早bundle证明新CSS通过。
5. R2/R3浏览器：加载本轮产物；若需新预览仅启动并回收自己持有的Child，不停止4173。实测375/1280与明暗、六视图/详情及语言切换；获取实际 viewport、横向溢出/DOM、控制台与尽量截图。原工具曾不支持 device metrics，若后续可用工具仍无法实测精确尺寸，则该项明确未验证，不能采用开发者截图或静态断点代替独立证据。

当前准备时 D盘空闲约30.6GiB，空间暂停前提已变化；这不是后续 gate 的空间保证，必须执行预检且不降低阈值。没有本轮仍持有的 Child/exec。尚待开发终态与 Lead 启动；旧构建根清理不在本批范围，不重试被拒绝的删除。macOS、Server、Tauri全量仍排除。

## R2/R3 独立动态复验终态（2026-11-13）

**R2 关闭，R3 关闭。** 本轮仅处理已冻结前端，未运行 Rust 构建，未改变 R1/R4 的开放状态。质量门和浏览器证据均由 reviewer 本轮独立取得；没有引用开发者测试或截图作为通过依据。缺陷关闭不代表完整 Plan08、原生桌面 IPC/E2E 或像素级视觉验收完成。

### 本轮快照与制品

- 起止源码/配置快照：`logs/reviewer-r2r3-closeout-snapshot-start.log`、`logs/reviewer-r2r3-closeout-snapshot-end.log`；完整源码哈希补充清单 `logs/reviewer-r2r3-closeout-all-source-hashes.log`。除并行修改的 `.github/workflows/ci.yml` 外，所查前端源码、package/lock、ESLint/Prettier/TypeScript/Vite 配置起止一致。
- App.tsx=`6E53244A…`；最后CSS app.css=`99BBDE26…`；demo-provider.ts=`55D0BEC3…`；package.json=`E7C21B89…`，与前端21:47:30冻结标识一致。所有本轮质量门与bundle生成均在该最后CSS之后。
- 独立构建的实际加载产物为 `target/reviewer-web-dist/assets/index-CUJHauO3.js` 和 `index-Dig0GxQX.css`；浏览器读取 document.scripts/stylesheet URL 确认来自4174。哈希为 JS `B4F3D4A35C00B4C2B0AFB0FDE4DE434E4A249B2AF24E477CBC19F7745EAD121B`、CSS `0B1E846919A109A018950F23C24B6433FD38D972FAA7E8207C7AA66FBFED56BB`，详见 `logs/reviewer-r2r3-closeout-bundle-hashes.log`。未清理旧bundle，未把旧孤立文件当作本轮加载产物。
- Node实际为22.14.0，pnpm为既有离线缓存的9.15.5；COREPACK_HOME、TMP/TEMP、新输出均在target。本轮没有安装依赖、修改源码/锁/开发者报告。开始时D盘空闲约29.5GiB。

### 质量门与R2关闭依据

下表 `NODE22` 为 `target/06-runtime-node2214/node-v22.14.0-win-x64/node.exe`；`PNPM9155` 为 `target/06-runtime-corepack/v1/pnpm/9.15.5/bin/pnpm.cjs`。除注明外工作目录为仓库根，每条完整输出保留在独立日志。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| `NODE22 node_modules/eslint/bin/eslint.js web/hub/src web/ui/src sdks/typescript/src` | 通过 | `logs/reviewer-r2r3-closeout-lint.log` |
| `NODE22 node_modules/prettier/bin/prettier.cjs --check package.json web/hub/src web/ui/src` | 通过，包含最后CSS与tsx | `logs/reviewer-r2r3-closeout-format.log` |
| `NODE22 node_modules/typescript/bin/tsc --noEmit -p web/hub/tsconfig.json` | 通过 | `logs/reviewer-r2r3-closeout-hub-typecheck.log` |
| `NODE22 node_modules/typescript/bin/tsc --noEmit -p web/ui/tsconfig.json` | 通过 | `logs/reviewer-r2r3-closeout-ui-typecheck.log` |
| `NODE22 node_modules/vite/bin/vite.js build --outDir ../../target/reviewer-web-dist`（cwd=web/hub） | 通过，生成本轮实际加载bundle；输出目录位于项目外，不自动清空 | `logs/reviewer-r2r3-closeout-build.log` |
| `NODE22 PNPM9155 fmt:check`，首次 | 失败，仅CI格式；保留原失败记录 | `logs/reviewer-r2r3-closeout-root-format.log` |
| `NODE22 PNPM9155 fmt:check`，CI变化后最小重验 | 通过 | `logs/reviewer-r2r3-closeout-root-format-r2.log` |

首次根格式失败原文：`[warn] .github/workflows/ci.yml`，随后 `Code style issues found in the above file. Run Prettier with --write to fix.`，exit=1。结束快照检测到该文件由 `537C50E3…` 变为 `E6BC4BF7…`，于是仅重新运行根格式检查，exit=0；没有由 reviewer 格式化CI或重复构建前端。根 fmt/fmt:check 的 web 范围明确包含 `json,ts,tsx,css,html`。原 unused 与格式缺陷已由本轮检查关闭。

### 独立浏览器交互与R3关闭依据

完整工具回执保留于 `logs/reviewer-r2r3-closeout-browser.log`。自持 Vite preview 使用127.0.0.1:4174，页面标签 `reviewer-r2r3-closeout`；没有停止或复用4173用户服务。

- 六项导航均实际点击，页面主标题与内容正常；Atlas 和 Orbit 详情均渲染，rootChildren=1，没有早期详情白屏回归。
- 搜索 `reviewer-no-match-4821` 显示“没有匹配的工具”，点击清除筛选后四项示例恢复。
- 添加工具输入 `https://example.com/not-github` 并点击安装，出现 `Enter a valid GitHub repository URL.`，输入标记invalid，没有伪造安装成功。
- 插件页点击 Disable plugin，出现 `Operation not sent` 及浏览器示例模式不运行桌面操作的解释；原插件仍显示Enabled，不伪造切换成功。
- 语言和主题通过页面控件切换，实际 DOM locale 为 en/zh-CN，data-theme 为 light/dark；body背景分别 `rgb(249, 250, 251)`、`rgb(13, 17, 22)`。
- Atlas示例发布者独立观察到英语 `HUB Sample Team` 和中文 `HUB 示例团队`；Orbit详情在中文和英语下都为 `Studio Orbit`。静态核对 `desktop-contract.ts:90` 对真实publisher仅做空值回退，`App.tsx:1144` 对string原样显示，不按locale翻译真实身份；没有以此声称真实桌面后端已经联调。**R3 原固定中文示例文案缺陷已关闭。**
- 本轮 console 查询返回 `messages: []`。

### 尺寸验证与视觉限制

本轮当前浏览器的 `act.request.kind=resize` 可用，因此补齐了此前未独立实测的精确 viewport。六视图 × 三个宽度 × 两个主题共36组均已实际切换页面并测量（英语界面；另有中文Atlas详情测量）：

| 实际 innerWidth × innerHeight | clientWidth / scrollWidth | 两主题、六视图的水平越界元素 |
| --- | --- | --- |
| 320 × 900 | 305 / 305 | 均为空 |
| 375 × 900 | 360 / 360 | 均为空 |
| 1280 × 900 | 1265 / 1265 | 均为空 |

15px差值来自竖向滚动条；没有把clientWidth误写为viewport宽度。越界检查以元素bounding rect与documentElement.clientWidth比较，容差1px；只证明所测状态的横向布局，不等于所有长内容、键盘/读屏或像素层级均通过。

深色截图尝试失败，原文 `Error: CDP command Page.captureScreenshot timed out after 20000ms`；未生成或声称存在本轮PNG，未重复超时请求。**本轮有实际浏览器交互、尺寸和计算样式证据，像素截图目视审查及完整定量对比度仍未验证。** 截图能力失败不重新打开已由质量门与功能证据关闭的R2/R3，也不代表完整Plan08视觉验收通过。一次批量请求超过工具12步上限被参数校验拒绝，没有执行动作；已按12步分批完成测量，原工具错误保留在日志，不记产品失败。

### 收尾与后续范围

已关闭本轮创建的浏览器标签，并向自己持有的preview exec session96651发送Ctrl-C，回执exit=1为主动停止服务，不是构建或功能检查失败；没有存活的本轮服务需要回收。预览启动日志 `logs/reviewer-r2r3-closeout-preview.log`。所有既有用户预览、旧进程、缓存、fixture及历史失败日志均保留。

R1与R4仍开放，待Lead另行启动后端复验；原生桌面、Server、macOS、完整Plan08及像素视觉欠项不由本轮关闭。

## R1/R4 冻结后独立动态复验终态（2026-11-13，22:00–22:12）

本轮所有指定现有功能 gate 均最终通过，**R1 关闭；R2/R3沿用上节独立关闭结果；R4原断言与日志缺失修复获得动态证据，但完整接收保持开放，关联下述新增R5/P1。** 没有修改业务、测试源码、依赖、锁或开发报告，没有新增执行器、清理缓存或运行全workspace/Tauri构建。

### 冻结快照、环境与二进制来源

- 起止快照 `logs/reviewer-r1-final-snapshot-start.log` 与 `logs/reviewer-r4-final-snapshot-end.log` 的所记源码、manifests、入口、profile与lock哈希比较无变化，与Lead冻结标识一致：source_github=`099A083E…`，core/lib=`68260A4A…`，core/rpc=`3EDBFC21…`，run.py=`187143D1…`，Cargo.lock=`3C764515…`，CI=`E6BC4BF7…`。
- 所有Cargo均由现有 `sdks/python/.venv/Scripts/python.exe -I -B scripts/cargo.py` 透传，`--locked --offline -j 1`；`CARGO_HOME=target/cargo-home`，`CARGO_TARGET_DIR=target/reviewer-target`，`HUB_HOME=target/reviewer-home`，`TMP/TEMP=target/test-tmp`；dev debug=1、test debug=0、incremental=false。最小空间4GiB、警告8GiB未下调。开始空闲37,866,803,200字节，结束36,541,308,928字节。
- R1先构建hooks的hub和signature_fixture，随后立即执行七组C06；中间没有切默认构建。产物及features记录 `logs/reviewer-r1-final-hooks-binary-hashes.log`。
- R1结束后才构建默认无hooks的hub/hubd/c12_peer，实际C12及两项生产负例使用这些产物。哈希记录 `logs/reviewer-r4-final-default-binary-hashes.log`、`logs/reviewer-r4-final-default-binary-hashes-after-tests.log`。最终hub=`85EDA094AB50E58CDC2F2D4E913FB3A2F362A96943878FEBABF78D92A3CBEBA8`，hubd=`32DA545646F2AF8293D37E459581549D4CD3C1AA8A2C8B8A7DEA10EC2761D368`，peer=`F739053FF5600EDEAFA2389C2A597FE8F5561615C5EFA5D26800525EC6FBBD57`。没有以开发者或旧c12-target产物替代。

### R1关闭依据

再次核对download_bytes：Content-Length早拒绝、response.chunk真实累计/写前判断、独占create_new及Drop只删除本次路径、HTTP与本地解包共用TransferLimits均保留。source_github及配置相关代码未改变的32字节上限/取消保留unrelated文件单测，引用 reviewer 自己的 `reviewer-r1-tests.log` 通过证据，不重复全量小限额测试。

本轮**在新core快照重新构建的hooks CLI上独立运行七组C06，全部通过**：64字节Content-Length/chunked/未知长度均在服务端允许body完成前拒绝；截断和过短声明拒绝；恰好边界接受；错误后的旧目录、payload、SQLite/current及journal保持，临时下载文件消失；既有签名、token优先级、同源/跨源认证头、降级/循环重定向及源码fallback生命周期回归通过。默认二进制忽略凭据替身和故障阶段环境入口的负例也独立通过，未访问真实系统凭据。

因此关闭原R1网络接收阶段整包驻留/后置限额缺陷；C06的其他平台、真实凭据及原计划欠项并不随之关闭。

### R4生产修复的通过部分

源码核对并非只看新断言：ToolEndpoint以默认invoke_with_logs兼容旧端点；RemoteEndpoint.pending为每个提供方连接的调用表，数值ID定位到该调用的日志sender，未知ID丢弃；转发前重映射为caller原请求ID，不从全局日志广播转发。provider响应移除pending，错误和协作取消清理sender；已排队日志与进度在最终响应前发送。

独立core28包括端点同ID隔离、未知ID拒绝、日志/进度先于结果、错误/取消pending清退，以及断开、失败回复等待审计、忽略取消端点的有界清退；CLI17/hubd1也通过。没有观察到正常路径的跨caller日志泄漏。

独立真实C12结果：两代Python→Rust、Rust→TypeScript、TypeScript→Python，共24条；success均progress=2/logs=1，error/timeout均1/1，cancel均progress=1且logs=0或1，符合首次进度即取消的竞态；取消和超时同时确认提供方实际发布取消事件。第一代token真实发往第二代endpoint，收到 `OLD_TOKEN_REJECTED_NEW_ENDPOINT code=-32003 generation=2`；三语言均有 `RECONNECTED_SAME_PID_NEW_SESSION`，两代均有 `EVENT_ALL_THREE`。运行器回报 `OWNED_CHILDREN_REAPED 5`。

上述为Windows正常流量下的独立证据。**不能覆盖下面慢调用方造成的发送阻塞路径，因此R4本轮不作完整关闭；跨平台C12/Plan06也不关闭。**

### R5 · P1 · 慢调用方可阻止日志转发任务处理超时/取消，并积累无界日志

- 责任人：后端开发。源码：`crates/hub-core/src/rpc.rs:162`、`:467`、`:484`、`:501`；`crates/hub-plugins/src/transport_tcp.rs:276`；`crates/hub-protocol/src/wire.rs:83`。静态证据与哈希：`logs/reviewer-r4-final-static.log`。
- 触发条件：调用方保持TCP连接但停止读取，提供方在同一个尚未完成的调用中持续发合法 `$/log`。socket发送缓冲耗尽后，日志分支停在 `connection.send(message).await`。
- 实际源码路径：每调用日志为unbounded_channel，RemoteEndpoint::log通过同步send不断入队，无消息数或累计字节上限。调用方任务在选中的日志分支内部await发送，等待期间不能继续poll包含调用deadline/cancellation的invoke future。TcpConnection等待writer锁并直接write_frame，write_all/flush没有写入期限或取消分支。连接不关闭时，该等待没有代码定义的上限；提供方读取循环仍可将日志加入无界队列。最终结果前drain也逐条等待同一发送路径。
- 期望：慢读/不读仍有明确的写入期限、队列/字节预算与超限策略，调用取消/超时不依赖阻塞发送完成；失败有界清退pending及其sender，不能无限占用内存或调用并发槽。
- 影响：合法但慢的调用方即可拖住其调用；高频提供方日志可持续增长进程内存，影响hubd整体可用性。单帧8MiB上限不能限制累计队列。既有progress路径也有类似设计，此次新增日志转发将同一问题扩展到日志；本发现没有声称日志会跨caller泄漏。
- 小规模复现方案（供后端补回归，reviewer本轮未注入）：使用现有MemoryConnection的outgoing容量4，保留from_caller接收端但不消费；为一个timeout_ms=20的调用发送5条以上日志，让第五次caller发送阻塞，再发送取消并等待固定期限。期望提供方收到取消、pending清退和队列有界；当前任务会等待未释放的发送而无法驱动invoke取消。可用有限条目/小消息验证，不需要OOM或真实用户数据。
- 证据等级：**独立静态确认，未运行新的慢读故障注入或OOM测试**。现有failed_reply测试主动drop接收端，使send立即Err，不能替代保持连接而send持续Pending的测试；新日志隔离用例也没有填满caller写队列。正常28项与24路径通过不推翻此路径。
- 建议：有界逐连接写actor/逐调用日志预算，写入期限与关闭机制，令invoke及取消有独立推进/清退保证。中断半帧写入后应关闭连接，不能简单丢弃write future后继续复用残帧连接。由后端修复和补有界慢读用例，再做最小独立复验；reviewer未修改实现。R5作为本轮R4生产修复的接收阻断项。

### 本轮gate完整命令与证据

`PY`=`sdks/python/.venv/Scripts/python.exe`；`RUFF`=`sdks/python/.venv/Scripts/ruff.exe`。Cargo前缀均为 `PY -I -B scripts/cargo.py`，工作目录D:/HUB。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| `PY -I -B scripts/cargo.py build --locked --offline -j 1 -p hub-cli --features test-hooks --bin hub --example signature_fixture` | 通过，hooks | `logs/reviewer-r1-final-build-hooks.log` |
| `PY -I -B crates/hub-cli/tests/c06_e2e.py` | 通过7组 | `logs/reviewer-r1-final-c06-e2e.log` |
| `PY -I -B scripts/cargo.py clippy --locked --offline -j 1 -p hub-plugins -p hub-cli --lib --bins --features hub-cli/test-hooks -- -D warnings` | 通过 | `logs/reviewer-r1-final-clippy.log` |
| `PY -I -B scripts/cargo.py fmt -p hub-core -p hub-cli -p hub-plugins -p hub-sdk-rust -- --check` | 通过 | `logs/reviewer-r1-final-fmt.log` |
| `PY -I -B scripts/cargo.py build --locked --offline -j 1 -p hub-cli -p hub-sdk-rust --bin hub --bin hubd --example c12_peer` | 通过，默认无hooks | `logs/reviewer-r4-final-build-default.log` |
| `PY -I -B examples/integration/run.py` | 通过24路径及旧token/真实重启恢复 | `logs/reviewer-r4-final-c12-e2e.log` |
| `PY -I -B scripts/cargo.py test --locked --offline -j 1 -p hub-core -p hub-cli --lib --bins` | 通过core28、CLI17、hubd1 | `logs/reviewer-r4-final-core-cli-tests.log` |
| `PY -I -B scripts/cargo.py clippy --locked --offline -j 1 -p hub-core -p hub-cli -p hub-sdk-rust --lib --bins --tests --example c12_peer -- -D warnings` | 通过 | `logs/reviewer-r4-final-clippy.log` |
| `RUFF check --no-cache examples/integration crates/hub-cli/tests/c06_e2e.py` | 通过 | `logs/reviewer-r4-final-python-lint.log` |
| `RUFF format --check --no-cache examples/integration` | 失败：当前Ruff format不支持该参数，工具调用问题 | `logs/reviewer-r4-final-python-format.log` |
| `RUFF format --check examples/integration`，RUFF_CACHE_DIR=target/reviewer-tmp/ruff | 通过；保留旧版本experimental warning | `logs/reviewer-r4-final-python-format-r2.log` |
| `PY -I -B crates/hub-cli/tests/c06_e2e.py --production` | 通过：默认无凭据替身 | `logs/reviewer-r1-final-production-credentials.log` |
| `PY -I -B crates/hub-cli/tests/c04c05_e2e.py --production` | 通过：默认忽略故障环境入口 | `logs/reviewer-r1-final-production-crash-hooks.log` |

唯一命令首次失败原文：`error: unexpected argument '--no-cache' found`，exit=2；已去除不支持的参数，缓存显式隔离target，复验exit=0。没有将其算为代码失败。根 `fmt:check` 沿用上节reviewer独立通过的 `reviewer-r2r3-closeout-root-format-r2.log`；CI哈希仍为E6BC4BF7…，未重复无变化前端gate或继续计旧CI格式失败。

### 最终逐项结论及待办

| 问题 | 本轮状态 | 独立证据/剩余条件 |
| --- | --- | --- |
| R1 | 关闭 | 小限额/取消已有独立测试；新core下新hooks CLI七组、生产负例、fmt/Clippy通过 |
| R2 | 关闭 | 上节冻结前端质量门、实际bundle及36组尺寸/主题测量；截图限制单列 |
| R3 | 关闭 | 独立locale切换与品牌原名观察，真实publisher映射静态保留 |
| R4 | 保持开放，正常功能复验通过 | 原缺失断言和生产日志功能已通过；R5慢调用方背压/清退阻断项需修复后独立复验 |
| R5（新增） | 开放 / P1 | 静态确认的无界队列与无期限发送；需有界慢读回归和最小修复 |

所有本轮exec均已终态，C12自持5个Child已回收，CLI测试自身有限等待结束；没有停止用户4173或处理旧进程。没有要求用户清理磁盘、没有运行真实系统凭据测试。Windows正常C12路径可按本轮证据接收，但跨平台C12、Tauri/真实桌面E2E、Plan01–08整体及截图/像素视觉欠项仍未全部验收。

## 2026-11-13 R5冻结修复独立复验：R4/R5关闭

本节为上节之后的增量结论，保留先前R5静态发现与开放历史。本轮独立检查实际git status/diff、当前新增源码及现有回归，未回滚实现、未创建测试执行器、未修改业务/lock/开发报告。R1/R2/R3继续关闭；R4/R5在以下Windows快照与证据范围内关闭。本次不代表个人GUI、macOS或完整Plan08/C12跨平台接收。

### 快照与产物

起点2026-11-13T22:56:35+08:00；起止记录分别为 `logs/reviewer-r5-closeout-snapshot-start.log`、`logs/reviewer-r5-closeout-snapshot-end.log`，源码/lock/profile共10项哈希比对一致，与Lead冻结核心值吻合。git tracked差异索引另见 `logs/reviewer-r5-closeout-diff.log`；未跟踪文件已直接读取，不以git diff为空代表无实现。

| 文件 | SHA256 |
| --- | --- |
| core/lib.rs | 284C9377FF16538354CB61E598D42AC9575A7EEF92828ED9611BEB0B110E26AB |
| core/rpc.rs | 2590BC8CE042930200682744E34314DA7D0895AE8BE71FF1427CA806A12EC70A |
| core/feedback.rs | 228F95E2577B95F6E10416EB801AB6E6245C11C5204E26A55192DF648E33480A |
| core/bounded_connection.rs | A7B71C310E32ABE5570CB1DE2AC6A99966ABA1DC014FC4CECAAD2316F5EC6919 |
| plugins/transport_tcp.rs | 3652C7389F0B023476DFCD53E15434EA12C3161A4001BBF056BEFAC22C5D897D |
| Cargo.lock | 3C764515130AAB631478CAE386DA1E340BBEF471F6D94C4EE83CAF65B0583139 |

source_github与integration/run.py保持原已验哈希099A083E…、187143D1…，未全量重复R1七组或前端gate。所有Rust命令经现有scripts/cargo.py预检，CARGO_HOME=target/cargo-home，CARGO_TARGET_DIR=target/reviewer-target；dev.debug=1/test.debug=0/incremental=false，locked/offline/-j1；HUB_HOME/TMP/TEMP隔离target。首个gate free=38,404,878,336 bytes，结束38,352,007,168 bytes，未触及4GiB停止阈值。

本轮重新定向构建默认无test-hooks产物；来源/features/profile/完整哈希见 `logs/reviewer-r5-closeout-artifacts.log`：hub.exe=13F7696688D08E1B082487F50F9A70E2AAF590F648759C4F9558D6C05A51C719；hubd.exe=D45BC8CAC898EBE9011C40E92722B1095155357597D3F3BF93ED88CC52B8CA1E；c12_peer.exe=F739053FF5600EDEAFA2389C2A597FE8F5561615C5EFA5D26800525EC6FBBD57。结束再次记录产物哈希一致；实际E2E未混用旧hooks二进制。

### 独立源码与回归判断

- `feedback.rs`：progress/log共享每调用32条、256KiB累计序列化参数预算，单条64KiB；计数使用限长writer，不先分配等量JSON。permit随FeedbackItem跨relay到发送完成，出队不提前释放；provider try_send不等待共享读循环。超限记录ToolUnavailable并触发所属调用取消。单条/累计/条数/在途释放单测及两调用隔离测试通过。
- `rpc.rs:503`及`lib.rs:844`：invoke与通知forward由join独立poll，forward等待写入不再阻塞invoke的deadline/cancellation。超限、超时、取消允许有限时间转发tool.cancel，PendingGuard清退pending，释放目标并发槽。容量4、接收端持续活着不读、8条混合通知的slow_reader_timeout_and_cancel_drive_provider_cleanup实测通过：timeout与显式cancel均在600ms观察窗内推进，pending清空、槽释放；同连接第二调用可在内核完成，独立健康caller收到自己的日志/结果。未靠drop接收端使send立即Err取巧。
- `bounded_connection.rs`及`rpc.rs:333`：每会话包装连接，16个在途消息、8MiB+1总字节（含换行），单帧JSON8MiB；写锁等待包含在2秒写期限内。写失败/被drop取消会毒化连接，receive/send观察关闭后拒绝复用并close；close包250ms期限。可控writer测试独立证明被中断的模拟半帧不再写后续帧；条数/字节/帧预算、等待期限与permit恢复测试通过。250ms底层close本身永久Pending的变体本轮未额外注入，其上界由源码timeout确认，未伪称专用动态覆盖。
- `transport_tcp.rs:443`真实TCP小缓冲有限探针通过：`REAL_TCP_LIVE_UNREAD completed_frames=1 frame_payload=524288 RPC connection write timed out; connection closed`。保留活连接不读，达到背压后超时关闭并拒绝后续send/receive；最多32帧有限探针。本结果证明实际写入背压和关闭，不声称读到的字节属于中断帧；半帧语义证据来自上条可控writer。
- `rpc.rs:338`：调用与事件使用JoinSet，连接最多32个受管调用；关闭先取消/清退endpoint，再有界等待调用/事件，避免旧detach任务留存。日志仍按provider pending ID路由、重映射caller ID，未知/取消/错误ID不转发；正常通知在最终结果前drain。现有日志隔离、调用断开、失败回包取消及审计等待用例通过。
- 审计相关独立测试继续通过：bounded_queue_drains_after_last_sender_closes、database_failure_is_acknowledged_and_flush_reports_error、failed_reply_cancels_active_call_and_waits_for_audit_before_disconnect。未因本次队列变化忽略落库失败或提前声明flush成功。

本轮审查未发现新的阻断缺陷。未执行OOM、无界压力或真实用户凭据测试；插件系统凭据roundtrip保持ignored。

### 本轮gate（全部独立运行）

`PY`= `sdks/python/.venv/Scripts/python.exe`，工作目录D:/HUB，所有完整输出写入以下日志。每条退出码均为0，无本轮首次失败需重试。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| `PY -I -B scripts/cargo.py test -p hub-core -p hub-plugins -p hub-cli --lib --bins --locked --offline -j1 -- --nocapture` | 通过：core34、plugins40、CLI17、hubd1；凭据1 ignored | `logs/reviewer-r5-closeout-tests.log` |
| `PY -I -B scripts/cargo.py build --locked --offline -j1 -p hub-cli -p hub-sdk-rust --bin hub --bin hubd --example c12_peer` | 通过：默认无hooks | `logs/reviewer-r5-closeout-build-default.log` |
| `PY -I -B examples/integration/run.py` | 通过：两代24路径、真实重启、旧token拒绝、同PID新session/订阅恢复 | `logs/reviewer-r5-closeout-c12.log` |
| `PY -I -B scripts/cargo.py clippy --locked --offline -j1 -p hub-core -p hub-plugins -p hub-cli -p hub-sdk-rust --lib --bins --tests --example c12_peer -- -D warnings` | 通过 | `logs/reviewer-r5-closeout-clippy.log` |
| `PY -I -B scripts/cargo.py fmt -p hub-core -p hub-plugins -p hub-cli -p hub-sdk-rust -- --check` | 通过 | `logs/reviewer-r5-closeout-fmt.log` |
| `PY -I -B crates/hub-cli/tests/c06_e2e.py --production` | 通过：生产禁凭据替身 | `logs/reviewer-r5-closeout-production-credentials.log` |
| `PY -I -B crates/hub-cli/tests/c04c05_e2e.py --production` | 通过：生产忽略故障hooks | `logs/reviewer-r5-closeout-production-crash-hooks.log` |

C12本轮success为progress2/log1，error与timeout为1/1；cancel日志因正常竞态为0或1。第一代旧token向第二代真实endpoint握手得-32003；三语言均记录RECONNECTED_SAME_PID_NEW_SESSION，两代EVENT_ALL_THREE通过。`OWNED_CHILDREN_REAPED 5`确认本轮两个hubd与三个peer回收；其余CLI测试有限等待退出。所有exec终态，无本轮未回收Child；未停用户4173、未清理旧fixture或进程。

### 当前结论

| 编号 | 最新状态 | 范围 |
| --- | --- | --- |
| R1/R2/R3 | 保持关闭 | 原独立证据与本轮相关无变化确认，不用旧前端证据证明新增GUI |
| R4 | 关闭 | 日志转发/隔离/顺序及真实24路径重验通过，关联R5阻断已解除 |
| R5 | 关闭 | 有界反馈/连接、活连接慢读超时取消与pending/并发槽清退独立验证通过 |

下一阶段个人版GUI按review-personal-windows.md矩阵另行冻结与独立验收；本轮不推断桌面安装、设置持久化、GUI取消或跨平台已经通过。

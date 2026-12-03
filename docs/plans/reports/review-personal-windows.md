# Windows 个人版独立验收准备

本稿为 2026-11-13 静态准备，不是个人版接收结论。本轮未构建、启动桌面、运行测试或关闭缺陷。实际工作区存在大量未提交实现，全部保留；R5仍在开发，快照不表示冻结。时间、git状态、源码及lock SHA256见 `logs/reviewer-personal-windows-preparation.log`。只读空间检查为38,448,852,992 bytes，后续构建前仍须重新预检。

原独立历史保留在 `review-completed-windows.md`：R1/R2/R3已关闭；R4/R5开放。正常日志与24路径通过不能替代慢读活连接回归，个人版不降低P1接收标准。

## 接收边界

### 静态准备后的产品边界澄清

以下判定按Lead最新确认执行，覆盖下文静态记录中可能被理解为强制实现方式的表述；原源码观察保留作为准备时历史：

- 语言、主题等显示偏好允许保存在真实desktop WebView的localStorage，不强制经过native settings.update。必须在真实桌面保存并退出重启后独立验证；浏览器demo的localStorage结果不能替代。底层设置仍要求native白名单支持及真实持久化，不能把显示偏好的例外推广到任意系统配置。
- 个人来源仅要求本地目录与GitHub URL，不要求新的在线catalog市场。无远端latest信息时应如实显示未知，不以缺少新市场或未知latest阻断个人版。下文catalog刷新指已安装工具的本地目录/能力可见性，不指在线市场。
- 后续重点核真实取消与有界日志、native嵌入bundle可复现、目录或URL真实安装、版本管理与监控，以及关闭窗口和停止本轮所属daemon的区分；不能误停共享实例。
- 本次仅修订判定文字，未重新检查源码或运行gate。R1/R2/R3关闭、R4/R5开放保持；冻结与明确启动通知前不开始动态验收。

先验Windows个人独立模式：不配置Server即可本地安装、管理、调用、监控、插件管理、设置与真实桌面IPC。团队Server/RBAC/后台/MCP、签名发布、安装包与自更新不作为本批前置；现有下载、验签和凭据边界不能因此放宽。macOS、其他新平台、完整Plan01–15另验。

依据Plan03内核进度/取消/权限，Plan04真实传输/拉起/进程树，Plan05配置与守护进程，Plan06三语言重连，Plan07来源/事务/回滚，Plan08独立GUI全链路。Plan08原文的双平台、界面插件沙箱、组件级测试、开机自启等完整交付仍单列，不将个人版阶段接收写成Plan08全部完成。

真实路径应为 `WebView → tauri-provider → hub_ui_snapshot/hub_ui_execute → DesktopBridge → 本地hubd或固定hub CLI`。CLI只用于fixture准备和事后核对数据库、文件、进程，不替代用户在GUI完成操作。浏览器demo、直接Rust桥测试也不证明原生GUI端到端通过。

## 最小验收矩阵

下表全部为待执行。源码存在表示可定位，未表示动态通过。每项记录同快照源码/lock、实际bundle与exe哈希、features/profile、GUI操作、实际状态与独立日志。

| 项目 / 原条款 | GUI动作及期望证据 | 当前静态状态 / 责任方 |
| --- | --- | --- |
| 桌面入口 / Plan08外壳 | 全新target隔离home启动当前源码桌面，无Server显示真实空库；自动拉起或复用所属hubd，六导航与详情不白屏 | `hub-app`需desktop feature；相邻hub.exe；原生入口未独立运行。前后端 |
| 本地安装 / Plan07来源、08添加工具 | 原生选择受控目录并安装，列表/详情/Schema出现；拒绝越界及非法清单，无伪成功 | contract.rs:104和lib.rs:134只接受GitHub，Local明确unavailable；本地选择器与授权未接。后端/前端 |
| GitHub安装 / Plan07验收1–6、08全链路 | GUI输入合法GitHub标识，受控HTTP fixture提供制品；显示进度；长度越限、截断、错误签名、非法URL失败且旧current/SQLite不变 | 已有固定CLI桥；fixture映射及对应features须由开发提供现有受支持入口，不能为测试放宽URL白名单或使用真实凭据。后端 |
| 安装后即时调用 / Plan04按需拉起、08详情 | 不手工重启hubd，安装后Schema输入并调用，真实结果/进度/日志出现；缺失能力与非法输入明确报错 | lib.rs invoke已接，安装后的运行时/catalog刷新未验证。后端/前端 |
| 活跃监控与取消 / Plan03取消超时、08监控 | 长调用仍可导航监控并点击取消，显示同一operationId、日志、终态；超时/断开不挂起，不串调用日志 | App.tsx:487待操作时主内容inert；事件未将operationId合成运行中列表，snapshot.rs只有历史记录，取消按钮仅running项。目前GUI可达性有缺口。前端/后端 |
| 历史与日志 / Plan08全链路 | 完成/失败/取消后可查看对应调用记录和日志，重启后仍可区分；不混其他调用 | snapshot有SQLite历史；call.logs在桥中未接，事件日志仅当前前端内存。后端/前端 |
| 升级→回滚→卸载 / Plan07事务、08全链路 | GUI装v1、升级v2、调用核对版本、回滚v1、卸载；每步列表与磁盘/DB一致，失败保留原版本 | 三个操作已分派固定CLI；原生GUI及live catalog同步待验证。后端/前端 |
| 插件管理 / Plan03插件、08插件页 | 真实外部插件启停，状态与能力可用性一致；重启后设置保持；非法管理操作拒绝 | plugin.set-enabled已接admin，直接bridge_real用例不是GUI证据。后端/前端 |
| 设置持久化 / Plan05配置、08设置 | 修改语言主题及受支持日志级别，退出重开仍一致；无Server正常使用；GC显示真实结果 | settings.update未接，capabilities不含它；App.tsx:389桌面保存走该操作，只有demo走localStorage。后端/前端 |
| 重启恢复 / Plan06重连、08外壳 | 保持桌面，重启本轮hubd；端点更新、注册订阅恢复、UI重新真实取数，失败时明确离线 | 每次桥connect读取endpoint；真实WebView恢复未验。后端/前端 |
| 关闭与退出 / Plan04进程树、08外壳 | 关闭窗口仅隐藏且跨工具调用继续；明确完整退出/停止选项，停止本轮hubd后其子树无残留；复用已有daemon不能误杀 | 当前托盘仅退出界面且hubd继续，无同时停止询问；应明确个人版退出语义。后端/前端 |
| 桥故障与鉴权 / Plan08受限IPC | 停止本轮桥/无相邻CLI/端点无效时明确失败，不能fallback成demo或展示成功；非主窗口/未授权IPC拒绝；UI不含token | main.rs限制main及本地origin；provider区分Tauri与demo。负例待实测。后端/前端 |
| 明暗、双语、窄屏 / Plan08界面 | 六视图375/1280、浏览器补320；空搜索恢复、错误/加载/取消可操作；真实发布者不翻译，demo明确标记 | React/Vite、普通CSS、自有web/ui与CSS tokens/data-theme；既有R2/R3证据只适用旧冻结web快照，新增桌面须复验。前端 |

## 静态发现与开始GUI验收前的阻碍

1. **本地安装入口未完成**：`crates/hub-app/src/contract.rs:104`及`lib.rs:134`。选择Local时返回unavailable，而个人版要求本地来源；现有bridge_real还断言该拒绝。需要真实受控选择器及安装桥，不能用CLI预装冒充GUI安装。
2. **调用过程中取消不可达风险明确**：`web/hub/src/App.tsx:487`将待操作主内容设为inert；`:233`事件只更新通知/内存输出，没有建立活跃operationId项；`:1559`取消依赖running记录ID；`snapshot.rs:50`映射的是已完成历史。需要前后端打通活跃状态及可点击取消，并用长调用实际确认。此为个人版静态接线缺口，不替代R5内核背压问题。
3. **设置保存与历史日志未接**：桥execute兜底unavailable；snapshot capabilities不包含settings.update/call.logs。桌面语言主题保存走settings.update，不能用demo localStorage证明持久化。
4. **原生构建制品来源未闭合**：`tauri.conf.json:6`嵌入`web/hub/dist`，不能直接把target/reviewer-web-dist当作同一bundle。开发终态须说明可复现的现有构建入口、嵌入bundle哈希及相邻CLI来源；reviewer不改配置，也不新造执行器。
5. **当前源码桌面运行与新安装后目录刷新无独立证据**：旧desktop build与直接桥测试不是现版本原生运行证据。旧集成报告的失败及修后未跑历史保留，按最终源码定向重验。
6. **退出语义需落地**：main.rs当前退出仅界面、daemon继续。关闭窗口保留daemon符合Plan08；完整退出选择/停止与进程树回收是另一个动作，不能把预期常驻一律判孤儿，也不能声称已满足停止清理。

上述为开发中缺口/验收前置，不分配新R编号或宣称动态失败。R4/R5保持原状态，后端修复冻结后独立复验。

## 后续最小gate顺序（本轮未执行）

1. Lead通知R5冻结后先核对hash，经过现有 `PY -I -B scripts/cargo.py --check-space`；保持target/reviewer-target、target/cargo-home及target内HUB_HOME/TEMP/cache，低于4GiB停止。dev=1/test=0/incremental=false、locked/offline/-j1，不扩大workspace。
2. R5先跑现有有限慢读活连接回归，再core/CLI定向tests与必要Clippy；定向构建默认hub/hubd/c12_peer后运行现有examples/integration/run.py真实24路径。检查有界预算、超时/取消推进、半帧关闭、pending清退、日志隔离、旧token向新endpoint拒绝；正常日志通过不足以关闭R4/R5。
3. 个人前后端均冻结后重新核对前端与hub-app源码/lock。前端现有Node22.14/pnpm9.15.5 lint、format、hub/ui typecheck与Vite构建按变更最小重验；每份实际原生嵌入bundle都须有同源证据。
4. 使用现有Cargo入口定向构建默认hub/hubd及bridge_real所需hub_cli_external_tool_fixture；`test -p hub-app --test bridge_real --locked --offline -j1`仅证明桥集成。依冻结后的manifest确定fixture特性，不混test-hooks和生产二进制。再定向 `build -p hub-app --features desktop --bin hub-app --locked --offline -j1`。这一步依赖上条bundle位置问题解决，不能拿旧exe测试。
5. 运行真实原生WebView，逐项执行上表GUI动作，截图可用则保存target；无法操纵或截图的项明确未验证，浏览器demo不能代验。启动Child有限超时，仅回收本轮所有者；用户4173预览不动。
6. 逐项写独立结果与原始日志，格式为“命令｜通过/失败｜日志路径”，失败附一行原始错误。功能缺陷/P1、环境限制、未实现项分别列，不以Windows接收推断macOS/完整Plan08。

## 本轮记录

`git status --short / git rev-parse HEAD / Get-FileHash -Algorithm SHA256 -Path (...) / Get-Volume -DriveLetter D`｜只读准备完成（哈希首次参数绑定错误，显式数组重试成功）｜`logs/reviewer-personal-windows-preparation.log`。首次错误为“参数Cargo.toml不属于Algorithm的ValidateSet”，属于记录命令问题，不是产品失败。

本轮无动态gate、无新Child/常驻exec；未修改原review报告、业务源码、lock或开发报告，未清理任何资源。静态准备完成后结束，等待Lead另行派发冻结后的验收任务，不轮询开发进度。

## 2026-11-14 个人版CLI日志通知修复独立复验

本节为后续增量验收，不覆盖上文历史。**日志通知修复可接收；新发现PC1 / P2总期限缺口仍开放，不能声称本次全部要求满足。** R1–R5维持已独立关闭，PC1不重新打开原缺陷。未运行新GUI/浏览器或Tauri。

### 冻结与产物来源

本轮先核对实际git status和相关diff；起止快照见 `logs/reviewer-personal-cli-snapshot-start.log` 与 `logs/reviewer-personal-cli-snapshot-end.log`。CLI lib SHA256=`9C6E204DC9DF15579B502148C04719BE3A40AAFE91E83C1EA50CA61131D04204`，c09_e2e.py=`C6CA4143541281F5B42E41416BE7A6117ABF7B1F2E9FC898DFD198CAAC9FE8EB`，吻合Lead冻结。包括lock/profile、core/lib/rpc、transport及desktop_provider共9项起止一致。

使用现有scripts/cargo.py预检、target/reviewer-target和target/cargo-home，dev.debug=1/test.debug=0/incremental=false，locked/offline/-j1。HUB_HOME/TMP/TEMP及测试生成的fixture均target隔离；未下载、清理或访问系统凭据。结束可用37,794,848,768 bytes，各Cargo预检完整输出随gate日志保留。

现有真实用例依赖hub-app的desktop_provider示例，故定向构建该fixture（默认features，不启用desktop/Tauri），未使用后端产物。`logs/reviewer-personal-cli-artifacts.log`及结束快照记录：

| 独立产物 | SHA256 |
| --- | --- |
| target/reviewer-target/debug/hub.exe | 5878CFB97B0D38C7D7407AF6A1ADE7EF79CD3F5250D4E847236B6044572927EB |
| target/reviewer-target/debug/hubd.exe | 1336F0F399EE875322AF7D0468693D254BBEB56FC58795C77389A30F3CC23F06 |
| target/reviewer-target/debug/examples/desktop_provider.exe | 9F4D5976036D50A2953DDC73969671C681DCA8EF9FAB4E3F471D74DE9678758B |

### 已验证合同

- `rpc_round_trip`先验证jsonrpc版本；`forward_rpc_feedback`只接受hub.invoke当前数字请求ID对应invocation_id的$/progress或$/log，且无id/result/error。参数按ProgressParams/LogParams反序列化，未知方法、伪造响应、畸形参数、其他调用ID失败，拒绝帧不输出成正常日志。响应ID严格匹配，result/error互斥，远端错误映射保持。
- CLI lib20测试通过，包括正确/错误响应后还原原socket read_timeout（None及Some(2s)）。events建立订阅后仍可无期限等事件，不泄漏此次临时读取期限。
- 真实provider通过GUI无关的CLI链路：`call --json` stdout可解析为唯一结果JSON，stderr是完整通知NDJSON（2进度、1日志，全部invocation_id=2）；普通模式返回结果JSON并有`[info] native-live-log`；`dev call --json`返回response/output且stderr三条通知。真实远端错误为1进度1日志、末行错误JSON/exit103，stdout为空。
- events真实NDJSON与23组TCP坏帧/版本/ID/结果错误互斥/伪通知/业务码映射通过。23组中的伪通知使用describe请求，验证非invoke不得接受；invoke内部畸形/其他调用ID等由lib单测独立覆盖，未夸大为每个变体均有真实进程用例。
- 持续完整小通知不会每条重置deadline：同一个Instant位于循环外，每一帧前检查剩余时间。不过以下PC1说明该检查尚不能覆盖一帧内部的慢速滴送。

### PC1 / P2：单帧滴送可绕过CLI请求总期限（开放）

- 责任人：后端开发。位置：`crates/hub-cli/src/lib.rs:421–430`及`:444–475`。证据等级：独立静态确认；本轮未新造执行器/测试，也未实际运行慢速滴送探针。
- 触发步骤：使用隔离真实TCP对端，正常返回hello；接到请求后，在总deadline前开始发送一个不带换行的合法JSON前缀，随后每隔小于本次read_timeout的间隔发送少量合法JSON字符；保持总字节低于8MiB。即使请求总期限已经过去，也继续维持每次底层read有数据。
- 期望：无论完整通知还是碎片流，请求在固定deadline附近退出并映射Timeout113，同时恢复原socket read_timeout。
- 实际源码：只在进入`Read::take(...).read_line(...)`前计算remaining并设置socket超时。read_line内部可能执行任意多次read，每次read使用同一个相对超时；外层无法在帧未完成时再次检查Instant。8MiB限制只约束长度，不约束传完该长度所需时间。晚到的完整result后也没有重新检查deadline，可能直接成功返回。因此“最多300000ms总期限”不是对所有帧交付方式的严格保证。
- 影响：异常/失控的本地RPC对端可使单个CLI超过请求总期限长时间等待；不是本轮hubd/core的无界日志积压问题。持续完整通知的循环检查仍有效。本轮未宣称已观察实际挂起或生产故障。
- 建议：以绝对deadline驱动有界逐块读取，每次底层阻塞read前重新计算剩余时间，保留已读数据及帧上限，并在处理最终帧前检查期限；所有返回路径恢复原read_timeout。添加有限短deadline的碎片滴送与连续完整通知现有Rust回归，不需等待五分钟或发送大包。

### 本轮独立gate

PY=`sdks/python/.venv/Scripts/python.exe`；全部exit0。未重复无变更R1七组/core/SDK或生成器全量测试：此次变更局限同步CLI RPC读取/通知转发；events真实生成Node工具已覆盖直接受影响路径，Rust provider使用现有SDK。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| `PY -I -B scripts/cargo.py test -p hub-cli --lib --locked --offline -j1` | 通过20项 | `logs/reviewer-personal-cli-tests.log` |
| `PY -I -B scripts/cargo.py build --locked --offline -j1 -p hub-cli -p hub-app --bin hub --bin hubd --example desktop_provider` | 通过；默认无hooks/desktop | `logs/reviewer-personal-cli-build.log` |
| `PY -I -B -m unittest discover -s crates/hub-cli/tests -p c09_e2e.py -k test_call_progress_log_result_and_error_keep_json_contract` | 通过 | `logs/reviewer-personal-cli-feedback-e2e.log` |
| `PY -I -B -m unittest discover -s crates/hub-cli/tests -p c09_e2e.py -k test_cli_event_json_stream_and_protocol_error_exit_codes` | 通过；events及23组负例 | `logs/reviewer-personal-cli-protocol-e2e.log` |
| `PY -I -B scripts/cargo.py clippy -p hub-cli --lib --bins --locked --offline -j1 -- -D warnings` | 通过 | `logs/reviewer-personal-cli-clippy.log` |
| `PY -I -B scripts/cargo.py fmt -p hub-cli -- --check` | 通过 | `logs/reviewer-personal-cli-fmt.log` |

全部exec终态，现有测试使用自身Child/daemon停止与finally清理路径正常退出；未触碰旧fixture/旧进程或用户预览。无新常驻服务。

### 文档与未验证项

**DOCUMENT_UPDATE_PENDING**：Lead说明四份开发文档更新被policy拒绝。本轮仅更新本独立报告，不代写或绕过该拒绝。旧文档“CLI日志通知仍待修”措辞不能代表此冻结源码；代码日志修复已实测通过，但PC1仍需处理。

个人版真实桌面需等待前端restart提示与native重新嵌入bundle后另验；本轮CLI通过不证明当前/新增桌面通过。GitHub公网IPC因缺受控repo与隔离凭据仍未验证，未访问当前用户系统凭据。

## 2026-11-14 PC1冻结修复独立复验：关闭

**PC1 / P2关闭。** 保留上节原始发现作为历史；R1–R5继续关闭。本轮只验CLI，不推断个人桌面通过。未修改业务/测试源码、lock或开发报告，未回滚修复或新增探针/执行器。

### 同快照与来源

已先核对实际git状态/diff，记录于 `logs/reviewer-personal-pc1-status.log`、`logs/reviewer-personal-pc1-diff.log`。起点2026-11-14T00:59:51+08:00；起止源码/lock/profile/fixture六项哈希一致，见 `logs/reviewer-personal-pc1-snapshot-start.log`、`logs/reviewer-personal-pc1-snapshot-end.log`。CLI lib=`0B9293D1314280B3AB5178ED8B826F5AB665F4E57CF8388C880A09262692734F`，lock=`3C764515130AAB631478CAE386DA1E340BBEF471F6D94C4EE83CAF65B0583139`，符合冻结；c09测试仍为C6CA4143…，未用开发者日志替代本轮执行。

Cargo均经scripts/cargo.py，target/reviewer-target、target/cargo-home，dev.debug=1/test.debug=0/incremental=false、locked/offline/-j1。所有新HUB_HOME/TMP/TEMP/fixture在target；预检开始free=37,709,885,440 bytes，结束37,708,898,304 bytes，高于4GiB。未扩全workspace/SDK/前端/Tauri，无下载清理。

重新定向构建默认无hooks/desktop的hub/hubd及现有desktop_provider示例，未嵌入UI资源。完整产物哈希记录在 `logs/reviewer-personal-pc1-artifacts.log` 并在结束快照再次记录：

| 产物（target/reviewer-target/debug） | SHA256 |
| --- | --- |
| hub.exe | EC6B77F818A068CB37DC906C5C048F70EC71AFF77E239824D2338D53726A5681 |
| hubd.exe | 5D6DDC2817B0D26EEA9BDC2F1280E7AD95F67AF18362BF1D314921D5332BF43A |
| examples/desktop_provider.exe | 4ADA2940E59C3AA4E5422986D1D215C9B27D53C71E8041199D46AA4B581D4693 |

### 独立审查与关闭依据

- `lib.rs:420–465`同一个绝对Instant贯穿完整通知、碎片帧和最终响应。`read_rpc_frame`在每次fill_buf前重算剩余时间并取min(remaining,30s)，不再依赖read_line内部重复read的相对超时；读后、JSON解析后及result前再次检查，迟到完整result不能成功。请求上限仍clamp至1..300000ms，默认30秒。
- `lib.rs:482–522`在局部闭包外统一恢复原read_timeout；成功、超时、EOF、超限及读取错误都经过恢复，events握手/订阅后原None不被短期限污染。fill_buf只消费当前帧到换行部分，其余缓存留给下帧；复制前检查8MiB边界；UTF-8跨块拼齐后验证，非法UTF-8仍InvalidData；完整JSON无换行后EOF仍按原行为接受，空EOF失败。严格JSON-RPC版本/ID/通知参数/结果错误互斥逻辑保留。
- 独立CLI lib25项全部通过。三个短期限场景使用120ms deadline、每30ms小块、最多10次，分别覆盖无换行慢滴送、滴送后迟到result、连续完整日志通知。均断言退出码113、调用耗时小于270ms（先于300ms滴送计划完成）、原2秒read_timeout恢复，并join本轮线程；本轮未伪造具体毫秒测量值。
- 另两类新增回归通过：7字节缓冲跨帧/跨UTF-8、过期已缓存数据不消费、非法编码和EOF语义；8MiB恰好接受、8MiB+1拒绝且复制前限额、read_timeout还原。原成功/错误响应后的None/Some socket期限恢复测试继续通过。
- 真实c09日志provider验证JSON/普通/dev call输出合同；正常2进度1日志、远端错误1进度1日志且exit103；events NDJSON和23组坏帧/伪通知/响应ID/错误映射全部通过。没有仅用连续通知通过替代碎片回归。

本轮未发现新阻断；不将短deadline用例等同执行了完整五分钟等待，300000ms上限由同一生产路径及静态clamp确认。

### 独立gate完整输出

PY=`sdks/python/.venv/Scripts/python.exe`，各命令exit0，无首次失败需重试。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| `PY -I -B scripts/cargo.py test -p hub-cli --lib --locked --offline -j1 -- --nocapture` | 通过25项，含PC1五类新增回归 | `logs/reviewer-personal-pc1-tests.log` |
| `PY -I -B scripts/cargo.py build --locked --offline -j1 -p hub-cli -p hub-app --bin hub --bin hubd --example desktop_provider` | 通过，默认无hooks/desktop | `logs/reviewer-personal-pc1-build.log` |
| `PY -I -B -m unittest discover -s crates/hub-cli/tests -p c09_e2e.py -k test_call_progress_log_result_and_error_keep_json_contract` | 通过 | `logs/reviewer-personal-pc1-feedback-e2e.log` |
| `PY -I -B -m unittest discover -s crates/hub-cli/tests -p c09_e2e.py -k test_cli_event_json_stream_and_protocol_error_exit_codes` | 通过，events与23组负例 | `logs/reviewer-personal-pc1-protocol-e2e.log` |
| `PY -I -B scripts/cargo.py clippy -p hub-cli --lib --bins --locked --offline -j1 -- -D warnings` | 通过 | `logs/reviewer-personal-pc1-clippy.log` |
| `PY -I -B scripts/cargo.py fmt -p hub-cli -- --check` | 通过 | `logs/reviewer-personal-pc1-fmt.log` |

全部exec终态，现有测试自身Child/daemon与线程有限回收，无本轮常驻服务。未动4173/4174/4175预览、旧fixture/进程或用户凭据。

DOCUMENT_UPDATE_PENDING仍保留：四份开发文档policy欠同步不由reviewer代写。个人GUI的按钮/偏好重启/退出语义/刷新异常与公网GitHub等仍待独立验收；PC1关闭不代表这些项目通过。本阶段结束，不轮询前端。

## 2026-11-14 前端bootstrap冻结快照独立复核

**部分接收：初始化成功后的queued replay修复及现有14tests通过；失败恢复存在PB1/PB2两项P2，尚不能判整个刷新controller闭环通过。** R1–R5、PC1及既有R2/R3状态保持。旧WebView失败缺完整时间线，本次不能证明其唯一根因，也不将新发现称为该次失败的实测原因。

本轮仅Node与静态：React19/Vite、自有web/ui、普通CSS tokens及data-theme方案保持；无视觉改动、浏览器/原生运行、Cargo/Tauri或assets重建。

### 快照与独立gate

实际git状态见 logs/reviewer-personal-bootstrap-status.log。起点2026-11-14T01:13:59+08:00；起止10项源码/lock/资产哈希一致，记录于 logs/reviewer-personal-bootstrap-snapshot-start.log、snapshot-end.log（后者同reviewer-personal-bootstrap-前缀）。App=4B71C809…、operation-state=E69293CE…、desktop-contract=3D22F7FD…、test=A67B434F…，吻合01:08:52冻结。pnpm-lock=4E189698…；JS index-CaSGdjVM.js=CB80C2272B7DE93787983ACEBA886657598FE5A92A4A4E763FCF25783014523C，CSS index-C-HxfFw4.css=CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。仅核对现有资产哈希，不声称独立重建或验证了新的原生嵌入二进制。

实际Node v22.14.0 / pnpm9.15.5见 logs/reviewer-personal-bootstrap-versions.log；PATH指向既有便携Node，COREPACK_HOME=target/corepack-home且网络禁用，TEMP/TMP/npm cache隔离target。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| corepack pnpm --filter @hub/desktop-ui test | 通过14项 | logs/reviewer-personal-bootstrap-tests.log |
| corepack pnpm --filter @hub/desktop-ui typecheck | 通过 | logs/reviewer-personal-bootstrap-typecheck.log |
| corepack pnpm exec eslint web/hub/src web/hub/test web/hub/test-support web/ui/src | 通过 | logs/reviewer-personal-bootstrap-lint.log |
| corepack pnpm exec prettier --check package.json web/hub/package.json web/hub/src web/hub/test web/hub/test-support web/ui/src | 通过 | logs/reviewer-personal-bootstrap-format.log |
| corepack pnpm --filter @hub/ui typecheck | 未执行：虽exit0但无该script，不计通过 | logs/reviewer-personal-bootstrap-ui-typecheck.log |
| corepack pnpm --filter @hub/ui build | 通过：该现有入口实际仅tsc --noEmit | logs/reviewer-personal-bootstrap-ui-typecheck-r2.log |

无script原始提示：None of the selected packages has a "typecheck" script。首次日志保留，已执行正确现有入口，不归为产品失败。

### 接收部分与测试覆盖限度

App.tsx:411–435先订阅再取initial snapshot，期间排队；初始成功后reconcile/replay，terminal/snapshot.changed/gap/new session触发补刷新。eventRequiresSnapshotRefresh先过滤duplicate，避免已被initial包含的事件重复刷新。事件刷新使用inFlight/pending合并为单飞并保留期间新增一次刷新需求。

shouldCommitSnapshot拒绝早于已提交requestId的成功响应，同session拒绝更低sequence；同序号新请求允许提交（目录状态可变化），同序号旧请求在较新请求提交后拒绝。跨session序号可重置，由requestId挡住先发后到的旧成功。其边界为“已提交ID”而非“最新已发出ID”，未据此要求新合同。

新增3项实际测试controller使用的纯函数：首项用显式deferred Promise，在initial resolve前push completion/change后检查replay应刷新，不依赖sleep；另两项直接验证事件去重和commit判断。**未挂载App或驱动真实subscribe/getSnapshot/刷新调度器**；首项手工提供latest snapshot并调用predicate，不能独立证明App失败/retry或真实刷新次数。结合正常源码可接收成功启动修复，但以下错误路径未覆盖。

### PB1 / P2：首次快照失败后重试成功，事件监听仍永久排队

- 责任人：前端开发。位置 web/hub/src/App.tsx:369、412–429、438–465、503–516。独立静态确认，本轮未新增探针或声称原生动态复现。
- 触发：subscribe成功，首次getSnapshot reject；稍后用户刷新成功；随后真实操作发出progress/terminal/snapshot.changed。
- 期望：恢复后事件正常更新并触发补刷新，queued事件清退。
- 实际：ready是初始化effect局部变量，唯一置true在initial成功路径。初次reject后ready永久false；手动refresh只commitSnapshot，不更新ready或重放queuedEvents。订阅回调继续push后返回。因此页面显示恢复，但实时日志/终态无法处理，事件队列持续增长直到卸载。
- 建议：retry成功也完成bootstrap重放，或失败撤销订阅并在retry重建；增加控制Promise的初始拒绝→重试成功→终态到达回归。

### PB2 / P2：迟到失败未经过请求隔离，可覆盖较新成功状态

- 责任人：前端开发。位置 web/hub/src/App.tsx:313–320、381–402、503–532，及initial catch的replaceSnapshot。独立静态确认，未声称动态复现。
- 触发：事件刷新A pending；手动刷新B（不参与事件单飞）先成功commit；A随后reject。连续两次手动刷新B先成功、A后失败也可进入此路径。
- 期望：A过期失败不得使B确认的连接离线或降级当前操作结果。
- 实际：requestId仅在成功commit检查；异常直接抛给外层catch，无请求序号判定。迟到A调用markSnapshotOffline，将当前B的快照设offline；事件刷新catch还把已完成但非submitting的操作改为unknown。成功响应隔离不能防止失败路径过期写入。
- 建议：失败与成功共用请求代际判定，明确catch是否仍有状态写入权，保留已确认terminal结果。用A/B可控Promise覆盖同sequence及跨session新成功后的旧失败。

### 阶段结论

PB1/PB2开放，交前端处理；成功初始化的补刷修复可接收，不能把14tests通过扩成整个controller或GUI验收通过。无新Child/常驻exec，未触碰4173/4174/4175。DOCUMENT_UPDATE_PENDING及公网GitHub、真实按钮、偏好重启、退出等欠项保持。本阶段结束，不轮询后端。

## 2026-11-14 native NB1/NB2独立复验

**NB2关闭；NB1受控占用诊断、恢复与释放后真实调用卸载可接收，原无注入历史失败根因仍未知，不能宣称其根因已修。** R1–R5/PC1保持关闭；PB1/PB2与正式GUI不由本轮native测试代验。

### 快照和产物

先核对实际git状态并直接读取4个未提交实现/测试文件；状态、起止哈希见 logs/reviewer-personal-native-nb1nb2-status.log、reviewer-personal-native-nb1nb2-snapshot-start.log、reviewer-personal-native-nb1nb2-snapshot-end.log。起点2026-11-14T01:42:31+08:00，8项源码/lock/profile/CLI哈希起止一致。冻结4文件吻合：

| 文件 | SHA256 |
| --- | --- |
| app/src/lib.rs | 735C9D0CE264A2FE1F5EFAE1BDF89CF502A30531F537834F4DD919FC86D8FD2D |
| app/src/snapshot.rs | F765E0C5E123D765921B6BEDC8E98D2AC173187F12EF9E2F4546735A84246B35 |
| app/src/cli_process.rs | 5AB5A4CF5C0B487760E6CA03FDAA20D5E0F90BD85D11A9A786D4E308B3E4F9D5 |
| app/tests/bridge_real.rs | 276D1360810E399458D50A95790763475F4A51EB2BF05287B6881A351C513102 |

默认无hooks/desktop产物经现有入口定向构建；完整features/profile/哈希见 logs/reviewer-personal-native-nb1nb2-artifacts.log及结束快照：hub EC6B77F8…、hubd 5D6DDC28…、hub_cli_external_plugin_fixture 771AE7EF…、desktop_provider DB29A1CA…；未用开发者binary作为独立证据。

Cargo经scripts/cargo.py预检，target/reviewer-target、target/cargo-home，dev1/test0/incremental=false，locked/offline/-j1；HUB_HOME/TEMP/TMP和所有新fixture隔离target。结束free=37,434,003,456 bytes，各命令空间预检随日志保存。未构建Tauri或前端、未改业务/测试/lock/开发文档、未清理旧资源。

### NB2一致性判断

- snapshot.rs读取持有RwLock read guard贯穿真实RPC/目录/元数据读取和cache发布；并行snapshot不再互相制造事务busy。管理操作在lib.rs取得write guard，涵盖CLI、runtime刷新/恢复；发布terminal前释放write guard，避免终态事件立刻触发读取却只能得到旧目录。
- 写事务忙时只克隆旧cache并设置settings.reconciling=true，原sessionId/sequence/activeCalls/operations不拼接当前台账；无cache时sequence=0且台账为空。不会用新completed序号包装旧目录。标准RwLock管理等待，不持有cache互斥锁跨await；cache仅短临界区克隆/发布。各真实RPC仍有现有期限，未发现此次引入反向锁序或死锁。总快照时长仍取决于工具/Schema数量，不虚称新增全局快照超时。
- 缓存unit直接占生产write锁、发布新终态，再调用生产snapshot，覆盖install/upgrade/rollback/uninstall四种旧缓存不得借新sequence场景。本轮实际通过。
- TerminalObserver只等真实事件terminal，不先调用wait_terminal刷新cache；随后tokio::join!驱动两个生产snapshot，第一读取在真实TCP握手await时让出，使另一读取实际进入同一读锁路径。不是睡眠猜测，也不是简化目录mock。安装1.0.0、升级1.1.0、回滚1.0.0、卸载无版本四阶段均断言两快照的真实版本、sequence不落后terminal且非reconciling，通过。

### NB1诊断与恢复判断

本轮新fixture为 target/test-tmp/personal-owned-5b24db11-0b2e-4214-a0b1-5d77c40aa3b5。测试持有share_mode(3)且不含FILE_SHARE_DELETE的Windows目录句柄，真实卸载出现：stage=uninstall; category=storage_error; os_code=32; sqlite_code=none; exit_code=1。结果status/phase为unknown、output=null，不吞非零、不伪completed。

本壳重启后测试确认SQLite current仍1.0.0、provider.exe存在、pending journal清空、ownership=owned；仅释放本轮句柄。随后新UUID真实调用provider成功，再新UUID无占用卸载成功，目录/数据库归空。此无注入近调用卸载路径本轮有限执行一次，没有失败后无限重跑。reused bridge停止daemon得permission，原owner仍可工作；旧代与最后自持daemon回收。

cli_process.rs仅从内部固定stage/category及数值OS/sqlite/exit码生成诊断；不回传raw stderr、路径、URL或token。独立运行failure_diagnostic_contains_codes_but_no_untrusted_stderr单测，TOP_SECRET、凭据URL、私有路径三个输入均不泄露，诊断长度有界。**TOP_SECRET负例为生产格式化函数单测；真实CLI占用E2E实际检查os32安全诊断，未伪称向真实子进程注入了秘密。** stdout/stderr各1MiB上限、90秒子进程期限与超限回收仍保留。

原历史fixture不触碰。本轮只读开发日志 personal-backend-nb1nb2-readonly-diagnose.log作为历史索引：personal-owned-cf80… DB哈希76a73ec0…、personal-webview-991… DB哈希f6ac8218…，开发只读检查current1.0.0、journal空、integrity_check=ok且原DB未修改；这不是reviewer新复跑旧现场，更不能证明原无注入失败由同一种句柄占用导致。正常可恢复文件占用不等于生产数据损坏；原GUI无注入失败及新最终binary GUI仍另验。

### 本轮gate

PY=sdks/python/.venv/Scripts/python.exe；所有gate首次exit0。仅执行现有测试，没有新增执行器或探针。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| PY -I -B scripts/cargo.py build --locked --offline -j1 -p hub-cli -p hub-app --bin hub --bin hubd --bin hub_cli_external_plugin_fixture --example desktop_provider | 通过，默认无desktop | logs/reviewer-personal-native-nb1nb2-build.log |
| PY -I -B scripts/cargo.py test -p hub-app --lib --test bridge_real --locked --offline -j1 -- --nocapture --test-threads=1 | 通过：lib5、bridge_real3 | logs/reviewer-personal-native-nb1nb2-tests.log |
| PY -I -B scripts/cargo.py clippy -p hub-app --lib --test bridge_real --locked --offline -j1 -- -D warnings | 通过 | logs/reviewer-personal-native-nb1nb2-clippy.log |
| PY -I -B scripts/cargo.py fmt -p hub-app -- --check | 通过 | logs/reviewer-personal-native-nb1nb2-fmt.log |

全部exec终态；日志含OWNED_DESKTOP_REAPED及真实daemon generations reaped，未持有新常驻Child。未碰417x预览、旧资源或用户凭据。DOCUMENT_UPDATE_PENDING保留；原历史NB1根因/最终GUI/公网GitHub欠验不因本轮关闭NB2而消失。阶段结束，不轮询PB或后端。

## 2026-11-14 PB1/PB2生产生命周期独立复验

**PB1/PB2按原触发路径关闭；新增PB3 / P2订阅失败恢复问题开放。** 因PB3尚未处理，本轮不发出“全部前端闭环已通过、可直接作为最终GUI基线”的确认。R1–R5/PC1/R2/R3/NB2已关闭事实保持；NB1受控诊断/恢复可接收、原历史原因未知保持。旧一次WebView失败仍不能归因于已证唯一根因。

### 快照与独立gate

已核对git状态/diff并直接读未跟踪新文件。logs/reviewer-personal-pb1pb2-status.log、diff.log（同前缀）仅作索引，真实文件均有哈希/格式检查。起点2026-11-14T16:01:53+08:00；11项源码/lock/assets起止一致，见 logs/reviewer-personal-pb1pb2-snapshot-start.log 与 reviewer-personal-pb1pb2-snapshot-end.log。

App=15E00828B0BB0C2A29B2798CD8EA601F4221B9724BF89E22C41B0ECC82ADEC4B；snapshot-lifecycle=0A79F3687075F07C36EAFAB54458BA82CD17522A179B9227956007B6F08E4C23；operation-state=3048EEC6D089BAD5649469D7D52BE247951AD5BDEBB769C8461C024D751996FF；tests=82AB0CB491DD76B241D9318C2C5ABFE2A8F708D4C7E701A591DB317185CCAADC，吻合开发15:59:09冻结。JS index-BGuT0j9W.js=254A1149ECD81C9777C62ADDD91022E1F5C8EC78548508F76EE2630704AB421F；CSS index-C-HxfFw4.css=CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。仅只读核验现有dist，未重建/覆盖待嵌资产。

Node22.14.0/pnpm9.15.5实际版本见 versions.log（同reviewer-personal-pb1pb2-前缀）。既有便携Node、target/corepack-home、网络禁用；新TEMP/TMP/npm cache均target隔离。没有依赖安装、Cargo/Tauri或浏览器执行。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| corepack pnpm --filter @hub/desktop-ui test | 通过20项 | logs/reviewer-personal-pb1pb2-tests.log |
| corepack pnpm fmt:check | 通过，根完整范围 | logs/reviewer-personal-pb1pb2-rootfmt.log |
| corepack pnpm lint | 通过，eslint . | logs/reviewer-personal-pb1pb2-lint.log |
| corepack pnpm --filter @hub/desktop-ui typecheck | 通过 | logs/reviewer-personal-pb1pb2-typecheck.log |
| corepack pnpm --filter @hub/ui build | 通过，现有tsc --noEmit入口 | logs/reviewer-personal-pb1pb2-ui-build.log |
| corepack pnpm exec prettier --check web/hub/src/data/snapshot-lifecycle.ts web/hub/test/desktop-state.test.mjs web/hub/test-support | 通过，含真实新文件/mjs | logs/reviewer-personal-pb1pb2-testformat.log |

### 原问题关闭依据与边界

- App直接import并创建SnapshotLifecycle，正常已初始化provider的手动刷新、操作后刷新与订阅事件刷新均进入该实例。原initial成功才设ready的闭包已移除；生命周期任何当前请求成功均activate并重放queuedEvents。PB1初始读取失败→用户retry成功→queued terminal/change补刷→后续live事件更新的真实编排路径实测通过，无重复订阅。
- refreshFor对成功和失败都用active/generation/requestId校验；过期失败不调用onSnapshotError、不reject给App，而返回当前快照。PB2事件A晚于手动B失败、手动A晚于B失败/成功、跨session重置等独立通过。当前有效错误的App回调使用markStoreOffline，只改非terminal；stop递增generation、清队列、unlisten，旧promise和旧listener不能提交状态。
- App仍有非当前provider/无生命周期时的兼容getSnapshot分支及手动刷新外层catch；它们不是本轮测试挂载的React路径。正常当前provider使用生命周期，原PB2晚失败路径被内部吞为当前结果，已不落入外层catch。未据此声称整个App卸载后每种异步操作续体都有挂载级验证。
- 事件单飞保留dirty后继刷新，失败本身不忙轮询；默认bootstrap上限512条，溢出丢最早项、计数、可见警告并一次resync。stop清队列。shouldCommitSnapshot增加已观察操作session/sequence隔离，旧reconciling缓存不能把terminal压回旧台账；App只补reconciling提示而保留已知目录/操作。dirty后继真实getSnapshot拿到新目录后清提示。
- 新增6项直接实例化与App同一生产SnapshotLifecycle，以deferred Promise控制provider.getSnapshot、真实订阅回调与完成顺序，不使用sleep。覆盖PB1、PB2、旧成功/跨session/stop、队列溢出、reconciling后dirty刷新。队列测试用容量2验证相同算法，默认512由源码确认。另14项主要是状态/映射纯函数；仍不等于挂载React/WebView E2E。
- 未使用unsafe-mutation开发日志作为独立历史复现，也未自行修改源码做mutation。订阅失败路径缺少测试，见下项。

### PB3 / P2：订阅失败被后续快照成功掩盖，手动刷新不能恢复订阅

- 责任人：前端开发。源码 web/hub/src/data/snapshot-lifecycle.ts 的start订阅catch、refreshFor成功路径和refresh入口（约45–104）；App onSnapshotError(null)会清除错误。TauriHubProvider.subscribe对listen失败会实际抛出，并非一个不可能的接口状态。
- 独立静态确认；本轮未新增探针或伪称动态复现。20项现有tests的provider.subscribe始终成功，未覆盖此路径。
- 触发：首次provider.subscribe reject（例如事件监听初始化失败），而随后getSnapshot成功。此后手动刷新仍能读取成功。
- 期望：订阅失败与快照读取失败分别保留准确状态；未恢复事件通道时不得清除其故障并暗示实时连接完整。用户显式retry应能重建一次订阅，且不得重复监听或自动无限重试。
- 实际：start捕获订阅错误后仍调用refreshFor；成功后无条件onSnapshotError(null)、activate，界面清除故障。unlisten仍空，没有任何listener。refresh只调用getSnapshot，不再subscribe；再次start因为active=true直接返回。因此可以长期显示connected，但进度/日志/terminal/snapshot.changed不会到达，操作目录和状态可能停留在accepted后的快照。
- 建议：独立保存订阅健康状态，将订阅恢复纳入明确retry流程；快照成功仅清读取错误，不能清订阅错误。补受控subscribe拒绝→snapshot成功→用户retry重新订阅→terminal更新的生产生命周期测试，同时检查只有一个有效监听、stop正确回收。

本阶段无新增常驻Child，所有exec终态，未动4173/4174/4175、用户凭据、旧资源、业务/锁/开发文档。DOCUMENT_UPDATE_PENDING保持；最终真实按钮、偏好重启、退出和公网GitHub仍未由此通过。PB3交前端处理后再给组合native资产确认，本轮结束不轮询backend。

## 2026-11-14 PB3冻结修复独立复验：关闭

**PB3关闭，无本轮新增阻断。可以将CWX UI与已独立验证的native NB修复组合，随后启动正式GUI验收。** 此确认仅覆盖本轮Node/静态及此前独立native证据，不代表个人GUI、像素视觉、偏好重启、owned/reused退出或公网GitHub通过。R1–R5/PC1/R2/R3/NB2/PB1/PB2已关闭事实保持；NB1原历史无注入失败根因仍未知。

### 恢复后快照核对

实际git状态/diff记录在 logs/reviewer-personal-pb3-status.log 与 reviewer-personal-pb3-diff.log；未跟踪源码直接读取并纳入哈希和格式检查。起点2026-11-14T16:34:14+08:00；10项源码/lock/assets起止一致，见 logs/reviewer-personal-pb3-snapshot-start.log 和 reviewer-personal-pb3-snapshot-end.log，与16:20:03冻结吻合。

- App.tsx：414A183E321C62267BA8FD16B7DFC398DA585BD3B410D2AC229BFB1209C993F5。
- snapshot-lifecycle.ts：146998609F871686D158A2D311271212016CE1A79F9069F3B2E0EE9A7DF62E47。
- desktop-state.test.mjs：ECA28479468EE2035187C7E56B174B740D7B458D865A83509278DDA84152F682。
- 当前JS index-CWXcfghR.js：34935B7443BC259905B4D3BF548A1013E413C3D7085146B88A5119EADFC009EC。
- CSS index-C-HxfFw4.css：CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。

未使用旧254A bundle或旧desktop app验收，未重构资产。Node v22.14.0/pnpm9.15.5实际版本保存在 logs/reviewer-personal-pb3-versions.log；使用既有便携Node与target/corepack-home，网络禁用，新TEMP/TMP/npm cache在target。没有Cargo/Tauri、浏览器、依赖安装或常驻服务。

### 生产路径和关闭依据

1. App直接使用本轮被测试的SnapshotLifecycle，onSubscriptionError与onSnapshotError保存不同状态。读取快照成功只清读取错误，不清订阅错误；真实Tauri listen拒绝继续向上传播。desktop缺可选subscribe会明确报订阅错误，demo无subscribe保持示例只读语义，不将它误报为真实监听成功。
2. start及显式refresh调用ensureSubscription；同generation并发重试共享subscriptionAttempt promise，健康监听不重复建立。读取失败保留已建立监听；读取与订阅先后分别失败后仍可显式恢复。没有失败自动循环重试。
3. 订阅失败时，App状态徽标、说明和独立Notice显示liveEventsUnavailable；snapshot仍可展示和手动刷新。canAttempt与真正执行入口双层检查hasSubscription，阻止install/upgrade/rollback/uninstall/invoke/plugin.set-enabled/GC/cancel，避免accepted后无终态监听；读取日志/刷新不被这个写操作门槛拦截。重试按钮实际调用attemptBackendAction({type:snapshot.refresh})，不是未定义onAttempt。
4. stop使generation失效、清bootstrap队列并解绑当前监听；迟到订阅成功立即调用其unlisten，迟到失败不覆盖新代状态，旧listener回调亦受generation保护。事件ready需成功snapshot及订阅同时具备；恢复后激活排队事件，不回到PB1永久readyfalse。
5. PB1/PB2原回归随现有测试通过：当前失败只影响未终态操作，过期请求不覆盖新状态；512条bootstrap上限/溢出警告与一次resync、单飞dirty后继刷新、旧reconciling序号不回退已观察terminal的逻辑保持。

独立25项中新增5项均通过生产SnapshotLifecycle与可控deferred subscribe/getSnapshot执行，无sleep：订阅拒绝→读取成功仍降级→显式恢复→terminal/change刷新；订阅与读取都失败、监听恢复但读取再失败后下一次恢复；并发retry仅一个有效listener；stop后旧订阅成功解绑且不能替换新代；旧订阅拒绝不能覆盖健康新代。实际断言activeListeners=1和恢复目录/终态，不是给纯函数手工latestSnapshot。其余20项沿现有回归执行，没有重做后台或外部操作。

上述测试验证生产编排，App适配/按钮/提示/启用条件另由静态核对和类型检查确认；没有声称已点击真实WebView按钮或测试像素效果，也没有使用开发mutation日志证明原旧WebView唯一根因。

### 独立gate

各命令本轮首次exit0，完整输出如下，无失败或重试。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| corepack pnpm --filter @hub/desktop-ui test | 通过25项 | logs/reviewer-personal-pb3-tests.log |
| corepack pnpm fmt:check | 通过 | logs/reviewer-personal-pb3-rootfmt.log |
| corepack pnpm lint | 通过 | logs/reviewer-personal-pb3-lint.log |
| corepack pnpm --filter @hub/desktop-ui typecheck | 通过 | logs/reviewer-personal-pb3-typecheck.log |
| corepack pnpm --filter @hub/ui build | 通过，tsc --noEmit | logs/reviewer-personal-pb3-ui-build.log |
| corepack pnpm exec prettier --check web/hub/src/data/snapshot-lifecycle.ts web/hub/src/App.tsx web/hub/test/desktop-state.test.mjs web/hub/test-support | 通过 | logs/reviewer-personal-pb3-testformat.log |

全部exec终态，无本轮未回收Child或后台服务；未碰417x历史PID、旧fixture/构建根、用户数据凭据、业务/锁/开发报告。DOCUMENT_UPDATE_PENDING继续保留，不代写四份policy拒绝文档。本阶段结束，组合构建和正式GUI范围由Lead另行启动，不轮询等待。

## 2026-11-14 Windows个人版candidate真实GUI独立验收：不可接收

本地安装真实按钮被GUI1/P1阻断，尚不能完成个人版最小使用闭环。此结论不是因缺少公网GitHub、macOS或签名发布而拒收。原R1–R5/PC1/R2/R3/NB2/PB1/PB2/PB3关闭保持；NB1原历史无注入失败原因未知，未作新的根因声明。

### 快照、隔离与真实操作方式

- 起点16:50:21+08，11项candidate/native/CLI/lock/assets起止SHA256完全一致：logs/reviewer-personal-gui-snapshot-start.log、reviewer-personal-gui-snapshot-end.log；git状态在reviewer-personal-gui-status.log。未编译或修改实现。
- hub-app.exe：8CFF27DF5E8F5785A982E4E6D1DD7FC07A1CAEC3385373E0D9D5100873855DD3；hub.exe：6E22EB944EADAE94430C3543C39CBED9037B0A96DC8FF99F323BFA9FBCBD7948；hubd.exe：1707F238CFBFDEA41436233E699530DE59825B0DD576261C85AA994D6272A113。
- 从本轮真实tauri.localhost资源读取字节并计算：index-CWXcfghR.js=34935B7443BC259905B4D3BF548A1013E413C3D7085146B88A5119EADFC009EC；index-C-HxfFw4.css=CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。不是仅检查dist或旧app。
- 独立fixture：D:/HUB/target/test-tmp/reviewer-personal-gui-18ba80fb-6fc3-4414-8a53-033c882bf547，source由指定模板复制，owned-home/reused-home/owned-profile/tmp均独立；未写模板。app PID40916、owned hubd PID46240/port7010、WebView PID45628，进程命令行确认owned-profile/EBWebView，见reviewer-personal-gui-ownership.log。调试1379仅此Child环境设置。
- 使用Node22现有REPL连接该Child的CDP，通过DOM按钮click、输入value setter及input/change事件触发实际React处理。未调用内部execute或provider替代按钮。安装失败后只读hub_ui_snapshot作为附加断言，确认正确home、tools=[]及operations=[]。

### GUI1 / P1：管理按钮请求没有operationId，本地安装立即拒绝

责任人：前端开发。位置：web/hub/src/App.tsx:190–196的withOperationId、1730附近AddTool提交，以及crates/hub-app/src/contract.rs:98附近原生必填字段。

复现：以空owned-home启动本轮candidate；点击“添加工具”，选择本地目录，输入本轮source绝对路径，点击“开始安装”。同一合法输入实际操作两次均出现“输入无效”，工具库始终0；一次等待工具出现20秒超时。原生只读快照没有任何操作台账或安装工具。失败画面与完整动作保留，未通过重复执行刷出成功。

期望：按钮请求产生UUID，原生接受操作并推送终态，工具库和详情自动显示已安装工具。实际：AddTool构造的tool.install对象完全没有operationId属性；withOperationId仅在`"operationId" in operation`为真时补UUID，因此原样送出缺字段请求，原生封闭合同拒绝。已有程序化IPC测试手工提供UUID不能覆盖该按钮缺陷。

影响：个人版最基本本地安装不可用，调用/取消/升级回滚卸载链路无法开始。静态检查同类管理按钮请求构造也可能受该公共入口影响，但本轮未伪称逐个实测。建议按操作类型补齐必需ID，覆盖实际按钮产生的无字段请求，再组合候选进行同样真实GUI复验。没有绕过GUI使用CLI预装，没有修改DB/current/安装目录。

证据：logs/reviewer-personal-gui-actions.log，fixture下install-error.png。

### 独立验收矩阵

| 项目 | 本轮结果与范围 |
| --- | --- |
| 无Server启动、真实desktop资源与正确home | 通过，实际candidate资产与冻结相符 |
| 工具库/详情/添加/监控/插件/设置导航 | 六视图均可达，无白屏；详情为空库状态，不等于已安装工具详情通过 |
| 控制台 | 已捕获CDP日志未记录产品console error/exception；自身输入选择器及REPL语法错误不计产品异常，不宣称启动前全部控制台零错误 |
| 目录安装→实际终态→工具出现 | 失败，GUI1/P1，输入无效且台账空 |
| success/probe、进度日志、取消observer、error、205日志截断及Schema非法输入 | 安装阻断，未验证；没有以CLI/内部IPC替代 |
| 升级1.1、回滚1.0、再调用、卸载/DB目录一致 | 安装阻断，未验证；本轮没有normal卸载失败，也没有数据损坏证据 |
| 插件启停及持久化 | 列表为空，未验证 |
| 明暗/双语切换和保存显示偏好按钮 | 实际点击可用并显示保存；未真实正常退出重启，持久化仍未验证 |
| 320/375/1280布局 | 六视图×三宽度×明暗共36组WebView内容视口测量，无scrollWidth超过clientWidth；是CDP内容视口模拟，不是320原生窗口尺寸验收 |
| 视觉截图 | 独立查看375与1280深色英文设置截图，导航/设置内容清晰，窄屏纵向滚动；未做完整对比度数值审计 |
| 普通关闭/托盘重开、owned停止退出、reused保留daemon | 未验证；无可靠PID定向托盘控制且存在并行实例，不冒险控制全局托盘。未启动reused实例 |
| GitHub公网 | 未验证，缺受控repo/ref与隔离凭据账户，未访问当前用户凭据 |

现有React/Vite、@hub/ui与CSS tokens及明暗方案保持，未引入样式依赖。截图位于上述fixture的settings-dark-en-375.png、settings-dark-en-1280.png和install-error.png。真实desktop仍出现Sample workspace/Local preview等示例文案，设置storage同屏有Connected与Not connected；作为真实/示例边界文案待核对，不把这些文案当作已连接后台失败的证据。

### gate与清理

本轮是实际应用交互，不重复未变化的Cargo/Node单测。完整交互与CDP读数为JSONL日志。

| 命令或实际gate | 结果 | 日志 |
| --- | --- | --- |
| Get-FileHash candidate/native/CLI/lock/assets起止核对 | 通过，11项不变 | logs/reviewer-personal-gui-snapshot-start.log、reviewer-personal-gui-snapshot-end.log |
| candidate真实DOM本地安装按钮 | 失败：输入无效 | logs/reviewer-personal-gui-actions.log |
| 六导航、主题语言与36组Emulation.setDeviceMetricsOverride/DOM宽度测量 | 通过上述限定范围 | logs/reviewer-personal-gui-actions.log |
| 本轮同home hub.exe stop --json | 通过：{"message":"hubd 已停止","ok":true,"running":false} | logs/reviewer-personal-gui-actions.log |
| 本轮PID40916/46240/45628及监听1379/7010清理核对 | 通过，均已不存在 | logs/reviewer-personal-gui-cleanup.log |

收尾使用自己持有的app Child终止，再用同隔离home的hub stop停止自己daemon；这只是测试资源回收，绝不作为正常GUI退出通过证据。Node REPL exec69843已exit0，无observer/reused实例。保留全部fixture/日志，没有清理旧资源或停止417x与他人进程。

最小后续：先修GUI1并独立复验真实安装按钮，然后继续调用/取消/版本管理/卸载、插件、正常偏好重启及owned/reused退出。公网GitHub另列未验证，不掩盖本地闭环阻断。DOCUMENT_UPDATE_PENDING保持；本轮结束，不等待其他实现者的验收结果。

## 2026-11-14 GUI1修复代码层独立复验：代码层可接收，GUI1仍开放

当前公共ID修复静态审查及独立29项Node测试通过，无本轮新增阻断。GUI1/P1保留开放，必须在重嵌nuJ资产的新candidate上以空home点击本地安装成功后才能关闭；旧8cff/CWX真实失败证据不覆盖、不撤销。本轮没有Cargo、资产重构或旧GUI测试，不代表个人版已经可接收。

### 冻结与生产路径

独立git状态：logs/reviewer-personal-gui1-source-status.log。源码、未跟踪测试、UI源码、pnpm/Cargo锁、Rust原生合同和dist共22项SHA256起止一致：reviewer-personal-gui1-source-start.log、reviewer-personal-gui1-source-end.log。关键App.tsx=93579B18926E0A56364A1B14B51DD0EED6B7A1D04E745EE4598DB3111BF62E93，desktop-contract.ts=6D709D79A1161A140643A74D5A19C89649CE70E3EAA022EB4582A19BC4378781；JS index-nuJkcHB7.js=0E7A28DB50696B59BE528A3B2EAA8DAB66FA1065018F868D070C65B8CA5767BA，CSS仍CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。

1. App各安装/升级/回滚/卸载/插件/GC按钮经onAttempt进入attemptBackendAction，在beginOperation之前调用生产prepareHubOperation。旧withOperationId属性存在性补齐逻辑已移除；剩余`operationId in operation`是读取已准备请求的ID，不承担补齐。
2. desktop-contract.ts:312按type判别六种管理请求，缺失operationId时生成UUIDv4；invoke生成invocationId；已提供合法ID原样保留，非法ID抛invalid_input。cancel/logs校验并保留原invocationId，snapshot.refresh不增ID。与Rust contract.rs的serde operationId/invocationId/source/toolId/pluginId/enabled等字段逐项对照一致；未把原生尚不支持的tool.start/settings.update等纳入新合同。
3. TauriHubProvider.execute通过operationArgs复用同一factory，已有ID不二次更换；真实invoke发送{request}，receipt匹配prepared request而非原始缺ID对象。App的pending/receipt/失败台账也使用同一submitted对象，避免两个入口各自产生UUID。
4. 新增4项测试直接调用生产factory和真实TauriHubProvider；六类无字段对象、pending ID、安装表单同形请求、合法ID不再生成、非法ID拒绝、invoke/cancel/logs/refresh行为均有断言。Fake transport仅捕获command/args并回显receipt，不自己实现补ID算法。该层仍未挂载React点击，也不执行Rust serde，Rust合同由独立源码对照补足；最终GUI证据待补。
5. desktop publisher原始字符串透传，未知null显示notReported，不回落到示例团队；App desktop/demo的workspace、工具统计、来源、监控、插件、设置等文案分支已区分。browser demo仍提前提示未发送，不执行真实写操作。本轮只是静态检查文案分支，未声称新native显示效果已验。

### 独立gate

Node v22.14.0、pnpm9.15.5见reviewer-personal-gui1-source-versions.log；corepack网络禁用，cache/TEMP/TMP位于target，未安装依赖。各命令首次执行exit0，29项全部通过，无skip。

| 命令 | 结果 | 完整日志 |
| --- | --- | --- |
| corepack pnpm --filter @hub/desktop-ui test | 通过29项 | logs/reviewer-personal-gui1-source-tests.log |
| corepack pnpm fmt:check | 通过 | logs/reviewer-personal-gui1-source-rootfmt.log |
| corepack pnpm lint | 通过 | logs/reviewer-personal-gui1-source-lint.log |
| corepack pnpm --filter @hub/desktop-ui typecheck | 通过 | logs/reviewer-personal-gui1-source-typecheck.log |
| corepack pnpm --filter @hub/ui build | 通过，实际tsc --noEmit | logs/reviewer-personal-gui1-source-ui-build.log |
| corepack pnpm exec prettier --check web/hub/src/App.tsx web/hub/src/data/desktop-contract.ts web/hub/src/data/tauri-provider.ts web/hub/test/desktop-state.test.mjs | 通过，含未跟踪文件 | logs/reviewer-personal-gui1-source-format.log |

没有重建或覆盖web/hub/dist，未启动常驻Child，exec94193已exit0。未修改业务/测试/锁/开发者报告，未访问用户凭据、旧资源或417x实例。DOCUMENT_UPDATE_PENDING及NB1历史未知备注保持，所有原关闭项不变。本轮结束；下一步由Lead指定新binary/hash后进行真实空home按钮安装及剩余GUI矩阵。

## 2026-11-14 nuJ新candidate真实GUI：GUI1关闭，个人版仍不可接收

GUI1已由全新空home的真实安装按钮独立关闭。新发现GUI2/P1：有合法本地来源且native报告canUpgrade=true，界面仍没有升级入口，版本闭环受阻。安装、成功调用、取消、错误状态、大日志截断及正常无注入卸载均取得独立GUI证据；不能据此忽略升级阻断或宣称完整个人版完成。

### 同候选与独立现场

- hub-app.exe=6F697E0348D338ABB48ABE72A7B91AC802FD2E58F96E85A520AC59E71EEC0942；hub.exe=6E22EB944EADAE94430C3543C39CBED9037B0A96DC8FF99F323BFA9FBCBD7948；hubd.exe=1707F238CFBFDEA41436233E699530DE59825B0DD576261C85AA994D6272A113。13项bin/source/lock/assets起止不变，见logs/reviewer-personal-gui1-final-start.log、reviewer-personal-gui1-final-end.log，git状态见reviewer-personal-gui1-final-status.log。
- 从真实tauri.localhost资源取得JS字节：index-nuJkcHB7.js=0E7A28DB50696B59BE528A3B2EAA8DAB66FA1065018F868D070C65B8CA5767BA；CSS=CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。未重编或换资产。
- 新fixture：D:/HUB/target/test-tmp/reviewer-gui1-519cf324-af77-45c4-81ab-757465fb481c。独立source从指定52d模板复制，provider SHA256=4e2f1fc04c618adb61c0cb834de1d142faad9caf740c964639c8ec543f00f5b5；owned-home初始为空，reused-home未启动。TEMP/TMP/owned-profile在同一target子目录。
- 实际app PID42968，WebView9848；偏好检查重新启动app25528/WebView37828。命令行证实使用本轮owned-profile/EBWebView，CDP仅本轮Child的127.0.0.1:11552。native data_directory配置亦在home/desktop/webview，不访问用户默认profile。归属证据reviewer-personal-gui1-final-ownership.log。
- 所有写操作均来自实际React DOM表单/按钮；卸载由页面按钮触发原生confirm后通过Page.handleJavaScriptDialog接受。按钮evaluate因等待确认框超时一次，未重复点击；确认后单次UUID正常完成。只读hub_ui_snapshot及hub-ui-event旁观用于断言，没有内部execute或CLI预装替代按钮。

### 实际按钮矩阵与UUID

| 项目 | 独立结果 |
| --- | --- |
| 空home本地安装 | 通过。输入本轮source→开始安装；52e89260-b2e0-406e-a409-03aa65f8f671仅一次accepted，同ID completed，工具库自动1个工具、详情版本1.0.0及真实local路径；GUI1关闭 |
| success调用 | 通过结果/计数：6a87c204-6aef-4351-a54e-0009576f3c21，2 progress、1 log、completed，监控显示echo mode=success/probe=reviewer-success-519cf；顺序问题另见GUI4 |
| slow页面取消 | 通过：f93d6d9c-2cd4-4891-9169-d192cbcc07ff，页面“取消调用”后operation.cancelled。先启动同home hub events desktop.cancelled --json --once，收到publisher=com.example.personal-ui、probe=reviewer-cancel-519cf，observer自然exit0 |
| error调用 | 通过真实失败状态：675e2c8b-ce73-4f12-86f4-92852cede4e8，1 progress/1 log，operation.failed、invalid_input/rpcCode=-32602，监控显示失败而非成功；顶部notice过时另见GUI3，详情折叠展开未单独验 |
| logs205 | 通过：21f5bb56-c42d-4b8b-b9af-495ac002b9ba，含初始日志共206个log事件、2 progress、completed；DOM保留16条并明确“日志已截断；省略190条或更多”，未无限展示 |
| Schema非法输入阻止 | 未完成专门负例。本fixture表单mode只提供enum选项、probe为可选字符串，不通过修改DOM选项伪造用户输入来冒充验证；不能将输入控件正常渲染算负例通过 |
| 来源改1.1后升级 | 失败，GUI2/P1。仅修改本轮source/hub.tool.toml version，不动安装目录/DB/current。点击刷新后native canUpgrade=true、state=installed、latestVersion=null，工具库/详情都无升级按钮 |
| 升级→回滚→再调用 | 被GUI2阻断，未通过CLI或重新安装绕过；没有把仅一个版本的回滚按钮存在算回滚成功 |
| 正常无注入卸载 | 通过：46b92002-4b02-4ca0-bebc-0a3a44c8213f，真实卸载确认后completed，页面工具消失；只读SQLite installed_tools/current_tools/install_operations均空，tools目录无条目。没有os32/unknown，不推翻NB1历史原因未知备注 |
| 插件启停持久化 | 未验证：本轮默认真实插件列表为空，没有UI安装插件流程或已获派插件fixture；不把空列表当启停成功 |
| 英语/深色保存并重启 | 限定通过：实际Save display preferences，终止自己app后用同home/profile启动新PID，DOM语言en/theme=dark仍保持。是真实WebView跨进程持久化，不是demo/隐藏重开；强制终止不等于正常退出流程通过 |
| 窗口关闭/托盘重开/owned停止退出/reused保留daemon | 未验证。没有可可靠按PID控制托盘的现有工具，存在并行实例，未乱点全局图标；未启动reused场景，不能用强杀或CLI stop冒充GUI退出证据 |
| 当前布局/主题 | 当前真实工具详情375浅色、设置1280深色英文内容视口均无横向溢出，截图实际保存并查看详情；原36组CSS相同的限定布局证据继续有效，不宣称原生320窗口或完整对比度审计 |
| 公网GitHub/macOS/签名发布 | 未验证，缺受控repo/ref与隔离凭据账户，不读取当前用户Credential Manager |

### GUI2 / P1：canUpgrade=true时缺少真实升级入口

责任人：前端开发。App.tsx约1336（工具卡）与1416（详情）仅在tool.state === update时显示升级按钮，没有使用已经映射的canUpgrade。native snapshot.rs约103依据local/github来源明确can_upgrade=true；未知latest保持null是正确合同，不应要求有远端最新版本才允许用户主动升级。

复现：真实安装1.0→仅将本轮源manifest改1.1→监控“刷新示例”（实际刷新）→工具详情。只读快照确认version1.0/state installed/canUpgrade true/latestVersion null，DOM按钮只有回滚/卸载/试调，没有升级。期望允许依据已知来源触发真实升级，并正确显示后续已安装版本/重启提示；实际无法从UI开始，升级回滚闭环阻断。不得用伪造state/update或CLI替代。截图detail375-upgrade-missing.png与actions日志保留。

### GUI3 / P2：终态后顶部仍提示操作处理中或取消尚未确定

责任人：前端开发。App.tsx attemptBackendAction的execute→refreshSnapshot→then无条件写operationRunning/operationSubmitted，取消分支也保留取消等待notice，未随同ID终态更新。success.monitor/error.monitor/uninstall.dom在已completed/failed、当前调用0时仍出现“操作处理中，请求已交给桌面服务，正在刷新状态”；cancel.monitor卡片已取消但顶部仍说调用结束前结果未确定。期望通知与同ID终态一致或清除，不让用户重复提交。底层结果和卡片没有被伪造成功，本项为准确状态反馈问题。

### GUI4 / P2：一次真实success的progress到达顺序倒置

责任人：后端开发先定位，前端保留原事件顺序证据。调用6a87c204-6aef-4351-a54e-0009576f3c21的原生事件sequence8是progress=1/message=finished，sequence9却为0.25/started，sequence10才completed；监控最终100%但副文案started。fixture desktop_provider.rs按await先发0.25，再log，再1.0；本轮不是人为重排DOM。native lib.rs:346附近回调转发至session.feedback，具体倒置发生在哪层尚未归因，不据此擅自重开既有R编号。期望同一调用反馈保持发送顺序、终态显示不回到started；logs模式本轮没有倒置，说明不是所有调用必现。完整事件在operation.summary及success.events，未重复跑到成功掩盖首次证据。

其他界面文案仍需前端核对：真实工具数量标“示例”、详情依赖/版本说明仍称示例、卸载后“示例目录中没有该工具”、监控“刷新示例”、存储同屏Connected/Not connected。真实publisher未知已准确显示未提供；本fixture没有publisher字符串，未将旧静态映射测试算当前GUI真实身份验收。

### gate、现场与清理

全部完整DOM动作、event、只读快照、布局、loaded resources、进程/observer记录在logs/reviewer-personal-gui1-final-actions.log。截图位于本轮fixture的detail375-upgrade-missing.png、settings1280-dark-en.png。

| 命令/操作 | 结果 | 日志 |
| --- | --- | --- |
| Get-FileHash 起止13项 | 通过，全相同 | reviewer-personal-gui1-final-start.log / reviewer-personal-gui1-final-end.log |
| 真实DOM安装/成功调用/取消/error/logs/卸载 | 通过各表格限定断言 | reviewer-personal-gui1-final-actions.log |
| 真实来源1.1刷新→升级入口 | 失败，按钮缺失，native canUpgrade=true | reviewer-personal-gui1-final-actions.log |
| python -I -B sqlite3 mode=ro查询卸载记录 | 通过，三表为空 | reviewer-personal-gui1-final-uninstall-db.log |
| 保存显示偏好→新app PID读取 | 通过跨进程持久化，正常退出仍未验 | reviewer-personal-gui1-final-actions.log |
| 同隔离home hub.exe stop --json | 通过，ok=true/running=false | reviewer-personal-gui1-final-actions.log |
| 本轮PID及11552/2474监听收束核对 | 通过，无剩余 | reviewer-personal-gui1-final-cleanup.log |

上表日志均位于docs/plans/reports/logs。自持app42968/25528均仅以Child句柄回收，不作正常退出证据；owned daemon在安装/卸载生命周期中更换，最终endpoint process_id47924/port2474由同home hub stop收尾。旧本轮daemon47500、两WebView9848/37828亦确认已消失。observer自然exit0，REPL99370 exit0，CDP已关闭；未动417x/其他role/旧fixture，无删除清理或用户数据访问。

结论：GUI1关闭，GUI2/P1须修复后再继续真实升级回滚；GUI3/GUI4交责任方定位修复。插件、Schema负例、正常退出与复用daemon、正常退出后的偏好验证仍待补；公网与其他平台独立列未验证。当前本地个人版仍不可接收，不以公网欠项掩盖升级缺陷。原关闭项、NB1未知历史及DOCUMENT_UPDATE_PENDING均保留。

## 2026-11-14 GUI4/P2 SDK与原生顺序独立复验：关闭

GUI4的生产顺序修复通过独立SDK/真实native/真实三语言验证，可以关闭。最终组合桌面仍需使用包含本修复的新binary检查真实UI顺序，本轮没有用旧6f697 app冒充新版验证。GUI2、GUI3仍由前端另阶段处理，个人版整体尚不接收；原R/PB/PC1/NB2关闭与NB1历史原因未知保持。

历史6a87c204调用仅有原生seq8 finished→seq9 started观察，没有完整wire抓包。本轮证实被修复的SDK逐通知spawn确实存在可重排机制，且当前真实SDK读循环修复有效；不能据此宣称逐层追溯了该历史个案的唯一原因。开发修前失败日志只作定位，没有作为独立当前通过证据，也没有回滚源码重做破坏性复现。

### 冻结、资源与制品

起点18:00:26+08。15项源码/测试/锁/profile/集成脚本起止一致，见logs/reviewer-personal-gui4-start.log与reviewer-personal-gui4-end.log；git状态/diff分别保存reviewer-personal-gui4-status.log、reviewer-personal-gui4-diff.log。四项冻结实测匹配：

- SDK lib.rs：E2520E43F3F4F29F79E8A08B8206E2ADB0ECC4D43E136C3DEF12B61161AE6905。
- SDK feedback.rs：00389F15ACC9AC2D4A252CC46947123B676A2CBCF386F3A73CF8875C255D1B49。
- SDK tests/client.rs：123B4A6D4FEB8E4ECF05B0763BCF2B4B066BB46D2B8F6B1450B326011A293653。
- native tests/bridge_real.rs：03FCEFB2A80A11E439549BB2A619B746EC8427B8EBA670C18786DF4DCC830CD5。

初始空闲约50GiB，全部Cargo经scripts/cargo.py，每次预检均高于4GiB。独立target/reviewer-target、target/cargo-home，HUB_HOME=target/reviewer-home、TEMP/TMP=target/reviewer-tmp，实际测试自己创建target/test-tmp的UUID目录。默认features，无test-hooks/desktop；dev.debug=1、test.debug=0、incremental=false；locked/offline/-j1，无下载/清理/新构建根。

独立构建产物在reviewer-target/debug，来源/features/profile完整记录reviewer-personal-gui4-artifacts.log：hub.exe=EC6B77F818A068CB37DC906C5C048F70EC71AFF77E239824D2338D53726A5681；hubd.exe=5D6DDC2817B0D26EEA9BDC2F1280E7AD95F67AF18362BF1D314921D5332BF43A；c12_peer.exe=1B2E51935591D556A1CEAFB6B386138297C1F51E889FE7D5CF582280EE2C5F01；desktop_provider.exe=2D1C59E20A6EE575481EA7BB617ECDE96F458FF9250D3F972CDCB5AE7FECA2B0。使用新默认产物及独立plugin fixture，未混入旧hooks或开发者c04二进制。

### 静态复核与动态证据边界

1. feedback.rs每个pending使用一个FIFO worker，progress/log/正常远端result进入同队列。readloop同步按接收顺序调用非阻塞try_send，不再逐通知spawn回调。32条/256KiB共享permit由Item持有，包括正在执行的callback；单条64KiB以序列化计数writer检查，不为计数复制整份JSON。第33槽只留给terminal，通知预算满时终态仍能排在前置通知之后。
2. 超限明确Protocol失败，pending移除并stop；exchange的PendingGuard在Protocol/取消/timeout/drop发送有界真实hub.cancel。guard持有独立stop token，wire result到达、pending从map移除后仍能停止未交付worker。断线fail_pending清退当前pending；callback panic由catch_unwind映射Protocol且停止该worker，健康调用没有全局callback锁。
3. 现有SDK 3单测验证消息/字节/单帧上限及permit释放、32反馈满预算保留terminal槽/按序drain、wire result后stop。11客户端测试走真实SDK读循环和duplex：首callback在有界Condvar阻住，wire按started→log→finished→result发送，同连接ping完成作为reader已越过result的屏障；首调用不能提前完成，释放后精确顺序started/log/finished。该测试不是另一套模拟排序器，也不是只检count。
4. 同生产路径慢callback timeout/cancel/overflow三分支实测得到对应错误并收到匹配invocation_id的hub.cancel，同连接healthy ping仍成功。drop future、断线、写背压/取消、重连token和注册订阅恢复回归通过。Condvar最多3秒，RAII CallbackRelease在失败/提前退出时释放；不运行永久阻塞callback。
5. **动态覆盖限制**：现有14项没有专门让用户callback主动panic的负例，因此panic捕获与Protocol/cancel链路本轮为静态确认，不能声称已动态注入验证。同步callback仍须快速返回，不能强制抢占恶意永久阻塞；本轮多线程有界闸门不证明任意单线程runtime阻塞回调也能维持deadline。没有因此放宽当前FIFO/终态必须有序的验收。
6. native独立lib5/bridge3通过。真实provider→hubd→SDK→native事件精确断言：success d299ae4f-e53f-4736-9ec5-143ce96c5691和logs ac46588c-0310-440e-980e-aab40bb5c22a都是[(.25,started),(1,finished)]；error/timeout分别仅[(.25,started)]；终态后无progress/log。并发healthy/cancel、日志限额、实际安装/升级/回滚/卸载、插件、SQLite、owned/reused native回归保持。此为native接口测试，不是GUI按钮。
7. 真实examples/integration/run.py两代24路径全部通过。第一/二代三语言事件均到达，旧token向新endpoint真实hello被-32003拒绝，三个peer同PID但新session，注册与订阅恢复。success2progress1log、error/timeout1/1；cancel日志0或1为原有允许竞态，不伪称固定1条。
8. 受影响核心回归34项通过，含slow_reader_timeout_and_cancel_drive_provider_cleanup、feedback overflow、共享预算在途permit、并发写预算、写deadline与中断半帧毒化、审计完成和取消清退。实际TCP小缓冲探针completed_frames=1，512KiB payload后RPC connection write timed out; connection closed。这个有限探针不证明Windows TCP实际观察了半帧字节；半帧不可复用由受控writer测试证明。

### 独立gate

下列Cargo命令均由sdks/python/.venv/Scripts/python.exe -I -B scripts/cargo.py执行；日志均在docs/plans/reports/logs。所有gate本轮首次exit0，完整输出独立保存，没有复用开发成功日志。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| scripts/cargo.py --check-space | 通过 | reviewer-personal-gui4-space.log |
| scripts/cargo.py test -p hub-sdk-rust --lib --test client --locked --offline -j1 -- --nocapture --test-threads=1 | 通过3+11 | reviewer-personal-gui4-sdk-tests.log |
| scripts/cargo.py build -p hub-cli -p hub-sdk-rust -p hub-app --bin hub --bin hubd --bin hub_cli_external_plugin_fixture --example c12_peer --example desktop_provider --locked --offline -j1 | 通过 | reviewer-personal-gui4-build.log |
| scripts/cargo.py test -p hub-app --lib --test bridge_real --locked --offline -j1 -- --nocapture --test-threads=1 | 通过5+3 | reviewer-personal-gui4-native-tests.log |
| sdks/python/.venv/Scripts/python.exe -I -B examples/integration/run.py | 通过两代24路径 | reviewer-personal-gui4-triangle.log |
| scripts/cargo.py test -p hub-core --lib --locked --offline -j1 -- --nocapture | 通过34 | reviewer-personal-gui4-core.log |
| scripts/cargo.py test -p hub-plugins --lib live_tcp_slow_reader_times_out_and_cannot_reuse_connection --locked --offline -j1 -- --nocapture | 通过1 | reviewer-personal-gui4-tcp.log |
| scripts/cargo.py clippy -p hub-sdk-rust -p hub-app --lib --tests --examples --locked --offline -j1 -- -D warnings | 通过 | reviewer-personal-gui4-clippy.log |
| scripts/cargo.py fmt -p hub-sdk-rust -p hub-app -- --check | 通过 | reviewer-personal-gui4-fmt.log |

本轮无新增确切P1/P2。所有exec已终态，真实三角明确OWNED_CHILDREN_REAPED 5；native的OwnedDaemon/OwnedDesktop守卫收尾，日志已输出的本轮daemon/peer PID42444/48096/48828/49020/34996/48768/47484/35392均已不存在，见reviewer-personal-gui4-cleanup.log。未停止旧服务/417x、删除fixture或访问用户凭据，未改业务/测试/锁/开发报告。DOCUMENT_UPDATE_PENDING保持。阶段结束，不轮询前端；GUI2/GUI3和最终组合真实GUI另行验收。

## 2026-11-14 GUI2/GUI3源码与Node独立复验

GUI2的来源升级入口、GUI3的按ID终态提示修复在代码层可接收，独立35项测试及质量门禁通过；两项均仍开放，待新binary真实升级→回滚与终态提示验证。本轮另发现GUI5/P2提交中禁用判断遗漏，需前端处理。未构建native或覆盖dist，未用旧app验证新UI。

### 快照与生产链核对

起止源码/未跟踪helper与tests/UI源码/两lock/assets完全一致，日志reviewer-personal-gui2gui3-source-start.log、reviewer-personal-gui2gui3-source-end.log，git状态另存source-status.log。App.tsx=8143AAF56C5B9E8385AE3BB3E9734D9DDA9FFD4303EF82DF4FEBA8D1CE51EC9F；operation-feedback.ts=09549FD7E309F88670FBCE99AE89289636AFC31C9370D2D44B351EAF43FD6A0C；tool-actions.ts=793CCC122A683DBD6EF9518974CB76FB53AC96529E653F5472D8771F4397E8D9。JS index-DbKIWJkh.js=BE4F75948014BBD49DFF1ECA4EE7319200C5C887F6DFF4CFFB64A9516BE41327，CSS仍CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。

- GUI2：native真实shape canUpgrade=true/state=installed/latestVersion=null通过现有mapper保留。App工具卡与详情实际调用canUpgradeFromSource，不再要求state=update；显示“从来源升级”，source需local/github、location非空、installSources含该类型、canAttempt允许该操作。未伪造latest版本。无来源或能力不可用时禁用并解释。hasRollbackVersion需同时有current与非current历史才显示回滚，能力由canAttempt控制。两按钮仍进入原公共prepareHubOperation→pending→Tauri request链，原生strict合同未改。
- GUI3：普通操作及取消实际使用runOperationRequest，execute失败与refresh失败分开；不再在refresh成功后无条件写running notice。notice带operationId，页面实际渲染resolveOperationFeedbackNotice的结果，根据同ID台账给completed/failed/cancelled/unknown。applyReceipt保持已见terminal，hasSettledOperationState阻止迟到execute失败覆盖终态；refresh失败标连接状态，原生命周期markStoreOffline保留terminal。取消接受和真实cancelled分别呈现；mayUpdateOperationNotice限制旧操作callback修改其他ID的notice。
- 新增6测试中，来源shape测试直接使用生产mapper/helper；2项deferred测试直接执行runOperationRequest，控制terminal先到、accepted后到、refresh失败和execute迟到失败，另外3项调用生产notice/store/ID谓词验证终态、跨ID、cancel状态。没有重实现一套排序/notice算法，但**不等于挂载App**：测试中的onExecuteFailure/onRefreshFailure只是捕获值，不完整执行App回调；App适配已另作静态核对。真正desktop按钮与刷新竞态仍需下一阶段。

### GUI5 / P2：提交中unknown状态没有禁止同类重复提交（静态确认）

责任人：前端开发。位置：operation-state.ts beginOperation约132–157，App.tsx canAttempt约809–818及attemptBackendAction。

触发条件：用户点击来源升级后，IPC accepted尚未到达，页面已登记该tool的type=tool.upgrade、status=unknown、submitting=true；此时再次点击同按钮。beginOperation用unknown表达待接受，然而hasMatchingPending无条件排除所有unknown，没有优先识别submitting=true。因此即使React已完成一次重新渲染，canAttempt仍为true，第二次可生成不同UUID并提交；实际执行入口也未做相同pending防重检查。

期望：submitting视为处理中，直到accepted/terminal或明确失败；不能把“尚在提交”与“连接丢失、结果未知但不再提交”混为一类。实际影响：用户可在accepted前重复提交升级/回滚等管理请求，引发多请求或原生busy错误；本轮**未动态触发重复事务，也不声称产生数据损坏**。现有helper测试通过传入()=>false覆盖能力拒绝，但没有执行App这个pending判定，所以35项通过不覆盖此窗口。建议使用submitting或明确pending谓词，并补延迟accepted的实际生产判定/按钮回归。

### 独立gate

Node v22.14.0/pnpm9.15.5实测版本见reviewer-personal-gui2gui3-source-versions.log；target/corepack-home与reviewer-npm-cache，TEMP/TMP target/reviewer-tmp，网络禁用，无依赖安装。以下各命令首次exit0，日志均在docs/plans/reports/logs。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| corepack pnpm --filter @hub/desktop-ui test | 通过35项，无skip | reviewer-personal-gui2gui3-source-tests.log |
| corepack pnpm fmt:check | 通过 | reviewer-personal-gui2gui3-source-rootfmt.log |
| corepack pnpm lint | 通过 | reviewer-personal-gui2gui3-source-lint.log |
| corepack pnpm --filter @hub/desktop-ui typecheck | 通过 | reviewer-personal-gui2gui3-source-typecheck.log |
| corepack pnpm --filter @hub/ui build | 通过，实际tsc --noEmit | reviewer-personal-gui2gui3-source-ui-build.log |
| corepack pnpm exec prettier --check web/hub/src/App.tsx web/hub/src/data/tool-actions.ts web/hub/src/data/operation-feedback.ts web/hub/test/desktop-state.test.mjs | 通过，覆盖未跟踪文件 | reviewer-personal-gui2gui3-source-format.log |

全部exec终态，无本轮Child/服务，未碰417x/他人窗口、业务源码、锁、开发报告或四份policy拒绝文档。GUI4已独立关闭仍保持，最终组合UI顺序待验；GUI1及此前原关闭项不变，NB1历史未知和DOCUMENT_UPDATE_PENDING保持。本阶段结束，不轮询或启动新candidate。

## 2026-11-14 GUI5/P2独立复验：代码与生产函数测试层关闭

GUI5的accepted前同步防重修复通过，可将Bxb资产与已验SDK组合最终候选。没有本轮新增阻断。关闭范围为生产实现静态链及独立39项现有测试；最终candidate仍须真实按钮连续点击确认。GUI2/GUI3不能因此关闭，GUI4及原关闭项保持，个人版整体结论未改变。

### 起止快照与实现依据

logs/reviewer-personal-gui5-status.log保存git状态；reviewer-personal-gui5-start.log与reviewer-personal-gui5-end.log覆盖真实源码、未跟踪helper/tests、UI源码、两lock、assets，起止一致。App.tsx=4015A17A92A7E72CE4AAABDE765F4E520E750D0E00214C7BB9A047A56FEBB818，operation-state.ts=DCE56DF8EB613A0627EB72281A1A83FF4E620A7553B9CA4B129C639D15A257FE，tests=BBC51DCD153EEC1341096E0316400BC2D7F90B1A62C9BDBC4799715FEBEC12CE。JS index-BxbOK2-f.js=49845434F4F3F5E911EBA9BB4E8AE1B2C496C9F5BC14996A922A5C7FAE46D841；CSS保持CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。

1. App按钮canAttempt直接使用findPendingOperationForTarget；提交入口使用registerOperationSubmission(operationStoreRef.current, submitted)，拒绝时在provider.execute前return。登记通过后updateOperationStore先同步写operationStoreRef.current，再setState，期间没有await。因此同tick第二次事件不依赖React重绘，看见的是第一次登记后的权威store，不只是disabled样式修复。
2. targetKey不含fresh UUID：本地安装按规格化来源路径，GitHub按URL/ref；升级/回滚/卸载按type+toolId；插件按pluginId；GC独立固定目标；invoke按提供工具ID。不同目标可并发；不同操作类型仍遵守原分开判断策略，不变成全应用锁。cancel/logs/snapshot无新目标占用，取消走App已有单独入口，不被invoke的pending挡住。
3. isPendingActivity包含submitting=true、accepted/running/cancel-requested，修复unknown+submitting遗漏；unknown且非submitting不占用，可显式retry。terminal、receipt和失败通过对应operationId更新；failOperationSubmission对旧终态/非submitting unknown不覆盖，不使用共享finally释放目标，旧失败不能清除新UUID占用。
4. 公共prepareHubOperation先准备稳定UUID，注册再发送，receipt/factory合同保持；GUI2升级入口继续调用canAttempt，GUI3协调器与notice关联未改。查询不生成新写操作ID，取消保留原invocationId。

### 新增4项测试的实际覆盖

- 使用生产registerOperationSubmission、真实TauriHubProvider、runOperationRequest与deferred receipt。accepted前第二次新UUID注册被拒，sent仅一次；accepted后再次登记仍拒，terminal后新UUID允许；另一来源可登记。测试没有挂载React，“重绘后”是复用store状态的函数层断言，App同步ref接线由独立静态核对确认。
- pending invoke同工具另一能力被挡，不同工具可登记；原调用cancellable保持，call.cancel匹配器不产生占用。
- unknown非submitting可retry；execute失败通过生产failOperationSubmission释放自身目标，重试后旧失败返回同一个新store，不释放新请求。
- 敏感性测试显式演示旧status谓词漏unknown+submitting、无guard直接begin产生两个ID；仅证明测试识别缺口，不算原历史GUI动态复现。没有改仓库做mutation或新增执行器。

### 独立gate

Node22.14.0/pnpm9.15.5见reviewer-personal-gui5-versions.log，target cache/TEMP/TMP、corepack网络禁用。所有命令首次exit0，39项无失败/skip；没有Cargo/Tauri、覆盖dist、启动器完整build或依赖安装。日志均在docs/plans/reports/logs。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| corepack pnpm --filter @hub/desktop-ui test | 通过39项 | reviewer-personal-gui5-tests.log |
| corepack pnpm fmt:check | 通过 | reviewer-personal-gui5-rootfmt.log |
| corepack pnpm lint | 通过 | reviewer-personal-gui5-lint.log |
| corepack pnpm --filter @hub/desktop-ui typecheck | 通过 | reviewer-personal-gui5-typecheck.log |
| corepack pnpm --filter @hub/ui build | 通过，tsc --noEmit | reviewer-personal-gui5-ui-build.log |
| corepack pnpm exec prettier --check web/hub/src/App.tsx web/hub/src/data/operation-state.ts web/hub/test/desktop-state.test.mjs | 通过 | reviewer-personal-gui5-format.log |

全部exec终态，无常驻Child，不涉及他人app/417x、旧资源、用户凭据或开发报告。DOCUMENT_UPDATE_PENDING及NB1历史原因未知保留，公网/托盘等未验条目不变。本轮允许组合资产，但真实候选升级→回滚、终态notice、同步重复点击、最终顺序仍须另行GUI确认。阶段结束，不轮询backend。

## 2026-11-14 最终候选独立真实GUI：不可接收，新增GUI6/P1冷启动阻断

GUI2、GUI3通过当前真实按钮复验并关闭；GUI4进度顺序及GUI5连点防重获得当前GUI证据。Windows本地个人Debug版仍不可接收：新空home冷启动界面持续离线，而只读native snapshot已connected，必须一次手动刷新才恢复。恢复后的本地安装、升级、回滚、调用、取消、错误、日志和卸载闭环通过，不能替代冷启动通过。此前已关闭R/PB/PC/NB2/GUI1保持；NB1原历史无注入失败唯一原因仍未知。

### 同一候选、隔离与证据

全部日志位于docs/plans/reports/logs，前缀reviewer-personal-final-。status.log保留未提交工作区状态；start.log/end.log覆盖15项源码、锁、profile、二进制和assets，起止一致。本轮未构建或改实现。

- hub-app.exe：0F851CF322D409FBAE8069AC4CDFF1CC3B9F79F39DB50D5D3142359B1F35E554。
- hub.exe：E5FE5CD1990C44C74B932BE957B87CAC260DA839F0B12EBC0DA6851104D9FF92；hubd.exe：36BC7DD05CDDBAD89FCC46DB31785646ED6B78C76D4CF4207E9F09B767FF7AF6。
- 实际WebView加载index-BxbOK2-f.js：49845434F4F3F5E911EBA9BB4E8AE1B2C496C9F5BC14996A922A5C7FAE46D841；index-C-HxfFw4.css：CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。
- 本轮现场target/test-tmp/reviewer-final-a0bece7d-d979-42d0-896b-31033ce0daca，独立source、owned/reused-home、WebView profile和tmp；ownership.log确认profile归属。指定模板仅只读克隆，provider SHA256=63aebca99d6ec84dada976ea3c62b8c1d0db735e7063244048e6b2f93c118d52。
- 管理和调用经真实React DOM按钮/输入；native snapshot/events仅作只读断言。插件按既有bridge_real方法预置无害external fixture，CLI dev link仅前置，不计作GUI插件安装通过。

### GUI6/P1：冷启动renderer离线与native已连接不一致

责任：前后端联合定位启动同步。2026-11-14 18:56:53+08启动新owned-home；18:57:05 DOM显示“HUB 本地服务离线”；18:57:18只读native snapshot为connected、正确本轮home且插件running/enabled，紧随DOM仍offline。cold-offline.png保存现场。未自动刷新掩盖；随后实际点击运行监控中的“刷新示例”，18:57:43 DOM恢复connected。

期望：正常首次启动后台ready后界面自动进入可用状态，不要求用户寻找示例刷新按钮。实际影响：冷启动显示错误连接状态、真实目录未载入，阻断个人开箱使用。actions.log的cold.dom/cold.native-readonly/manual-retry.dom是独立症状证据。定位线索为app main.rs异步ensure_daemon、snapshot.rs首次offline正常返回与App/SnapshotLifecycle启动刷新协作；未抓完整初始wire时间线，不能据此认定唯一根因，更不能声称追溯证明原88ff历史失败。需修复后新空home独立复验。

### 真实按钮矩阵（冷启动一次手动恢复后）

| 操作 | 独立结果与边界 | 完整日志 |
| --- | --- | --- |
| 新空home本地安装，路径键盘输入、同tick连点 | 通过；仅观察到1 accepted和同ID completed，工具1.0.0自动出现；不等于捕获全部底层IPC次数 | actions.log |
| source仅改manifest至1.1，刷新后从来源升级，连点 | 通过；state=installed/latestVersion=null/canUpgrade=true时按钮可用，1实际operation完成；UI/native1.1、历史1.0 | actions.log |
| 回滚现有唯一旧版按钮 | 通过；完成后1.0当前、1.1历史；没有任意版本选择器，GUI2关闭 | actions.log |
| 回滚后success调用 | 通过；echo正确、2progress/1log/completed；monitor最终finished/100% | actions.log |
| slow页面取消 | 通过；先订阅同home desktop.cancelled，observer收到唯一probe reviewer-final-cancel-a0be且exit0，页面真实cancelled | actions.log |
| error调用 | 通过；1progress/1log/failed，详情页显示“操作失败 / hubd操作失败，请检查工具状态和参数” | actions.log |
| logs模式205条额外日志 | 通过；共206log、2progress、completed；保留16条且显示省略190条或更多 | actions.log |
| 正常无注入卸载 | 通过；真实按钮及confirm，同IDcompleted，页面工具消失；installed_tools/current_tools/install_operations为空、工具目录为空 | actions.log、db.log |
| 提交页终态notice | 通过；安装/升级/回滚/success/error/cancel/uninstall均在导航前检查，无running/unknown残留，GUI3关闭 | actions.log |
| 插件停用、跨新PID保持、再启用 | 通过；无害guard停用后DB enabled=0，新app仍Disabled，再点Enable成功 | actions.log、db.log |
| EN/深色保存、同home/profile新PID | 通过；新PID42592仍theme=dark/lang=en；该重启使用Child清理后重新启动，不算正常退出验收 | actions.log |
| 375监控/1280英文深色设置 | 通过限定基本可达与无横向溢出；已查看本轮monitor375.png/settings1280-dark-en.png，不代表全像素/所有状态验收 | actions.log、本轮target截图 |
| 普通窗口关闭隐藏 | 通过；按本轮PID48312 CloseMainWindow=true，IsWindowVisible=false，app与hubd仍活 | window-close.log |
| reused独立home启动与普通关闭 | 通过限定范围；owner先起daemon48260，app49580复用samePid/port/token；窗口关闭后daemon仍活 | actions.log、reused-close.log |

关键operationId：安装4ed75eeb-514d-46f1-92e6-82615b8f4d4b；升级8228780e-2048-44ba-941a-a9c557bdf6c9；回滚f0e0ad25-68c1-4f54-b97b-9007e67fa8dd；success b47832e6-df82-4b1c-a7fb-8295e21ae7a9；取消575ae22c-3f56-4152-9266-fcf842dc524f；error fb7c6277-3c0b-4bbc-86ad-cc96fdb5b4b9；logs 265fc682-2ff2-4882-94c3-dd4606be592e；插件停用6a95e3c6-8e75-4ef4-af7a-aaa02893a3b5；卸载495e94f5-5b72-4db4-b7c5-c26de6e5a813。

GUI4当前实际success事件为seq15 log→seq16 started .25→seq17 finished 1→seq18 completed，证明进度不倒序且终态后不退回started；不是任务文字中的started→log→finished精确全序，未捕获provider wire，不把log先到单独认定为SDK重排。SDK受控FIFO证据沿用此前独立关闭记录。GUI5安装/升级各连点仅观察1实际operation、取消可用；强制晚回执竞态未在本轮注入，仍以同源码39项生产测试的限定覆盖为准。owned事务restartRequired=false且界面说明后台已重启；运行版本未提供，没有伪造runtime比较。

### 未验证和收尾

- 托盘没有可可靠定位本轮PID的HUB项，未猜点未命名图标：托盘重开、正常stop-owned退出、reused显式退出保留外部daemon仍未验证。Child.kill只用于本轮清理，CLI stop只为创建owner收尾，均不冒充正常用户退出。
- fixture所有输入属性可选，mode受select enum限制、probe为字符串，当前表单没有自然可表达的非法/缺required输入；本轮未完成有效Schema负例，也没有用error模式替代。
- fixture publisher未提供，未声称当前真实发布者字符串跨语言已实测。desktop仍残留“示例/刷新示例/sample catalog”文案，需准确性收口，不影响本轮GUI3终态事实。
- 公网GitHub缺受控repo/ref与隔离凭据账户，macOS/签名发布、完整Plan08/15均未验；未访问用户Credential Manager。DOCUMENT_UPDATE_PENDING保持，不代写四份被拒文档。
- 本轮所有app/observer/daemon有界结束；owned与reused均由本轮owner同home hub stop收尾。cleanup.log确认本轮PID及端口无匹配，cleanup-webview.log补查WebView29248/47144无存活；Node exec已exit0。补查首次Get-Process找不到PID令shell exit1，是无匹配查询而非测试失败，随后显式记录remaining=0。未删除任何现场或停止他人进程。

最小后续：修复并独立复验GUI6冷启动；补可可靠控制的正常托盘/两类退出与有效Schema负例。当前明确不可接收，不用公网或跨平台欠项掩盖本地P1，也不因恢复后闭环通过将P1降级。

## 2026-11-14 GUI6前端独立复核：代码层可接收，真实冷启动仍待验

当前前端修复通过生产链静态检查及指定Node22.14.0/pnpm9.15.5的44项独立测试和质量门。允许将index-odqxqzw-资产在native冻结后组合；GUI6/P1仍开放，不能用Node通过代替新native/UI、新空home、无手动刷新自动connected。Windows个人Debug版此前不可接收结论暂不改变。未新增确定的P1/P2，原GUI2/3与GUI4/5、R/PB/PC/NB2关闭保持，NB1历史未知及其余欠项不变。

### 快照与实际生产路径

reviewer-personal-gui6-source-status.log记录实际git status/diff stat。start.log与node22-end.log覆盖App、i18n、SnapshotLifecycle、operation-state、未跟踪测试文件、两lock和assets，起止一致。App SHA256=D5A7C000E81790A0F6816925DA9C7416334BCEC13DF817134C59AD0DAB1BF01A，lifecycle=03B8B19A982D4339E2D6DFFDC81707FE97C1F3CB9BC5750AA9676439F88BB979，tests=C058FF47B87E118825BF1347489EFC4AC6A890D1E310A0D935799A3212EB45D6。JS=A6AD8C08C85616295440E025BAD225059366C3FB0AE9535C26E0F7E1FF263893，CSS=CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。没有覆盖dist、构建native或使用旧0f851/Bxb测试新实现。

1. App useEffect实际实例化同一SnapshotLifecycle，onSnapshot经commitSnapshot/requestId fence，onEvent用生产applyHubEvent；错误/订阅错误分别维护。按钮和执行入口仍检查hasSubscription，snapshot成功不清订阅错误。desktop缺subscribe明确报错，demo不伪造监听。刷新按钮实际调用snapshot.refresh，desktop文案“刷新状态/Refresh status”，demo仍“刷新示例”。
2. offline状态的snapshot.changed即使同session/seq已被store判duplicate，lifecycle仍可按session:sequence key触发一次read；同key重复通知在该offline恢复期间不重复请求。connected只来自provider.getSnapshot结果经过提交，不从事件直接推定。普通connected重复事件仍遵守原事件去重。
3. 首次read的offline/timeout错误设置可恢复标记，订阅已建立且有排队事件才触发恢复；事件在初读pending期间或失败之后到达都可启动read。恢复失败不会自行设置下一轮，须再有事件；permission/无typed transient code的初读失败不进入此恢复路径。没有timer、自动重启或无限重试catch。
4. 代际/requestId隔离旧响应与旧catch；stop清空queue、恢复标记并解绑listener。事件刷新保留单飞dirty后继循环，bootstrap上限512/overflow提示与resync保留。旧reconciling快照仍受原seq/台账fence约束；事件不把已观察terminal退回旧状态。

### 测试证据与边界

新增5项直接实例化生产SnapshotLifecycle，使用生产shouldCommitSnapshot/reconcileSnapshot/applyHubEvent，显式deferred Promise和真实listener回调控制先后：offline同seq两次change只启动一次pending恢复read；初读transient拒绝后事件恢复；首读拒绝前queued event恢复；恢复再失败不自循环且下一事件可重试；permission初读失败不自动恢复。没有sleep或在仓库改mutation。44项同时复跑原PB订阅失败/并发重试/迟到解绑/stop/跨代、dirty/reconciling等测试。

这些是生产类编排测试，不是挂载App或真实Tauri。harness的未配置read有默认成功fallback，因此不把测试全绿泛称所有任意额外RPC已被穷尽证明；新恢复测试在关键阶段显式注入deferred并断言snapshotCalls，恢复失败测试实际再次reject并检查未循环。App的UI错误处理/写操作门禁另由静态接线确认。真正启动时的事件是否及时送达仍需组合候选动态验收。

Native只读边界：本轮读到daemon.rs startup在ensure_daemon结果返回后无条件self.session.changed()，失败也发；相邻“仅在真实启动/认证完成后”注释不能当作仅成功条件。当前前端将其当失效通知重新读取，不会仅凭event伪connected，失败只带来有界读取机会。snapshot.rs当前读取分支没有session.changed/emit/ensure_daemon调用，未见snapshot→事件→失败→snapshot的自反馈路径。后端这些文件仍在开发冻结流程，本轮不赋予Rust动态通过结论；应由后端确认失败通知的invalidation语义及更新相应注释，再以冻结组合实测。

### 独立gate

第一次执行误用重启后PATH中的Node24.18.0，虽然全部exit0，但不计指定环境通过；原source-versions/tests/rootfmt/lint/typecheck/ui-build/format.log完整保留。发现版本偏差后使用已有target/06-runtime-node2214/node-v22.14.0-win-x64置前PATH，确认Node22.14.0/pnpm9.15.5，独立重跑以下全部门禁。没有下载、依赖安装或新增执行器；corepack网络禁用，cache/TEMP/TMP全部target。

日志根docs/plans/reports/logs，以下前缀reviewer-personal-gui6-source-node22-：

| 命令 | 结果 | 完整日志 |
| --- | --- | --- |
| corepack pnpm --filter @hub/desktop-ui test | 通过44，无skip/fail | tests.log |
| corepack pnpm fmt:check | 通过 | rootfmt.log |
| corepack pnpm lint | 通过 | lint.log |
| corepack pnpm --filter @hub/desktop-ui typecheck | 通过 | typecheck.log |
| corepack pnpm --filter @hub/ui build | 通过，实际tsc --noEmit，不冒充不存在的typecheck script | ui-build.log |
| corepack pnpm exec prettier --check web/hub/src/App.tsx web/hub/src/i18n.ts web/hub/src/data/snapshot-lifecycle.ts web/hub/src/data/operation-state.ts web/hub/test/desktop-state.test.mjs | 通过，包含未跟踪源码/测试 | format.log |

本轮仅状态机/代码和Node门禁，未运行GUI或渲染视觉验证，不重复375/1280旧证据冒充新UI。所有exec已终态，无本轮常驻Child、无417x或他人窗口操作。仅更新独立报告/日志，未改实现、测试、锁、开发报告或四份被policy拒绝文档；DOCUMENT_UPDATE_PENDING保持。阶段结束，等待Lead另行派发组合冷启动验收，不轮询。

## 2026-11-14 GUI6原生独立复验：原生代码及真实hubd回归通过，GUI6仍开放

原生startup失效通知与旧offline revision修复可接收，前端44项独立通过结论保持。没有新增确定阻断；必须继续验证同一新组合candidate的实际WebView冷启动，不能拿headless测试证明main桌面入口已经运行，也不把开发修前两个确定性失败当作原review历史个案唯一根因的完整追溯。

### 实际快照与产物

日志前缀docs/plans/reports/logs/reviewer-personal-gui6-native-。status.log记录工作区；start.log/end.log覆盖11项native/SDK/lock/profile且起止一致。注意daemon.rs实际SHA256为318CF619B048F723C202E26EA805A389E6091CAD4B4F5758D6A45EA39483793A，**不同于派单参考82e6f441…**；本轮构建和测试均针对318CF版本。当前注释已明确成功/失败均发一次invalidation，修正了前端阶段读到的含混注释；不将两份hash合并为同快照。lib.rs=52A8705376FC61DC31329ABC76EE615A5FC4CA537B5055697300D4182968AD09，main.rs=4ABCCA643C095F5F731E2D91B991DE4AACE053185C13A845A321D43A624AD12C，snapshot.rs=4264123394314639730D09C96DDDA6B0FC62CFE226EF2296682F9B4EB3D5DCB3，均匹配其余冻结参考。最终组合应核对该实际daemon版本。

space.log实际free=53,125,750,784 bytes（49.477GiB），每条Cargo经过scripts/cargo.py预检。使用CARGO_HOME=target/cargo-home、CARGO_TARGET_DIR=target/reviewer-target，dev.debug=1/test.debug=0/incremental=false，locked/offline/-j1，default features、无desktop/test-hooks；HUB_HOME/TEMP/TMP均target。未新增构建根、下载或清理。

独立定向构建后的产物见artifacts.log：hub.exe=EC6B77F818A068CB37DC906C5C048F70EC71AFF77E239824D2338D53726A5681；hubd.exe=5D6DDC2817B0D26EEA9BDC2F1280E7AD95F67AF18362BF1D314921D5332BF43A；external_plugin_fixture=771AE7EF5D5F0851891A311A32862ED19A3667F0003D66A54A1F6250CA80C53A；desktop_provider=14373FFA01D730BB814EAE20210C2C8127364D29EBAEED2233C290221F1A3B1E。它们来自reviewer-target，不与c04旧candidate混用；本轮没有生成hub-app桌面exe或修改前端assets。

### 生产实现和真实回归依据

- main.setup实际改为异步bridge.startup；startup等待原ensure_daemon真实loopback hello及新Child endpoint PID归属检查，然后无论成功失败只调用一次session.changed并返回原typed Result。同session递增seq的snapshot.changed是缓存失效，不带connected承诺；安全日志仅stage/outcome/session/sequence/PID，不打印token或raw stderr。
- snapshot在连接I/O之前固定session/seq/activeCalls/operations；offline/timeout使用这一观察版本返回，不能把后发ready revision借给旧失败。健康路径仍真实查目录并写cache。NB2事务write期间返回旧cache原session/seq/台账，空cache seq0，不混合新terminal和旧目录。
- snapshot不启动/重启daemon、不emit；SnapshotRefresh仅session.changed，不start。生产ready预算仍15秒；cfg(test)才有Notifygate与短预算，无公开环境开关。失败清退只针对新Child，原归属检查拒停复用实例。
- 4新增测试确实控制生产startup/ensure_daemon/snapshot分支，非简化mock。cold_start用Notify阻在真实spawn前，先读offline seq0，释放后真实hello-ready、change seq1、connected seq1；主动stop后再次read仍offline且不重启。
- offline_read_in_flight在实际connect失败后挡住返回，再让真实hubd ready并先发seq1，然后释放旧read，日志明确旧offline仍seq0，补读connected seq1；事件总数仍1，未形成读→事件循环。
- 缺hubd测试返回unavailable并只发1次通知，连续3次read仍offline/seq1且无endpoint；复制本轮hubd后显式startup成功seq2，另一bridge复用同PID并拒stop(permission)。这不承诺现有UI Refresh可以启动缺失/停止的daemon。
- spawn后probe gate用测试30ms预算确定timeout，真实新Child回收、offline seq1且仅1通知。没有靠sleep竞速制造条件。测试gate等待本身有期限，正常结束走本轮owner回收；本轮实际记录的10个startup Child PID已全部不存在。

### 独立gate（全部exit0）

| 命令 | 结果 | 完整日志（上述前缀） |
| --- | --- | --- |
| python -I -B scripts/cargo.py --check-space | 通过49.477GiB | space.log |
| python -I -B scripts/cargo.py build --locked --offline -j1 -p hub-cli -p hub-app --bin hub --bin hubd --bin hub_cli_external_plugin_fixture --example desktop_provider | 通过，默认无hooks/desktop | build.log |
| python -I -B scripts/cargo.py test -p hub-app --lib --test bridge_real --locked --offline -j1 -- --nocapture --test-threads=1 | 通过lib9+真实bridge3，无skip | tests.log |
| python -I -B scripts/cargo.py clippy -p hub-app --lib --test bridge_real --locked --offline -j1 -- -D warnings | 通过 | clippy.log |
| python -I -B scripts/cargo.py fmt -p hub-app -- --check | 通过 | fmt.log |

bridge3同时重验原真实管理/调用、缓存并发和受控占用恢复，原NB/GUI4等结论按受影响范围保持。cleanup.log最终正确提取并检查45136/46504/23432/39604/3892/42580/46692/48172/43648/48540，remaining=0；首条空PID提取不作清理证据，后续纠正记录保留。所有exec已结束，测试自有Child已回收，无旧资源/用户凭据/417x操作。只写独立报告/日志和标准target产物，未改业务/测试/锁/开发报告。GUI6真实冷启动仍开放，NB1历史未知、托盘/Schema/公网欠项及DOCUMENT_UPDATE_PENDING不变。阶段终态，不轮询候选构建。

## 2026-11-14 GUI6真实cold与按钮复验：行为通过，candidate漂移阻止正式收口

**GUI6暂不关闭；当前不能正式接收指定Windows个人Debug候选。** 本轮实际WebView在新空home中614ms自动健康，恢复后的全部指定核心按钮也通过，且无需手动刷新恢复。但起止exe hash不同，不能把实际行为归给派单唯一9639…候选。待Lead核对替换来源并冻结最终candidate，再决定最小身份补验；不因功能通过隐去制品身份缺口，也不把它当作冷启动代码再次失败。

### 候选身份异常（非代码功能失败）

日志根docs/plans/reports/logs，前缀reviewer-personal-gui6-final-。start.log在19:47:07+08记录hub-app.exe=9639FAAE60E47257F00EF94E3D1F39B9D5735F1CD4FFB5299140C168AF5C1798；end.log变为7AF3E305993805ABF6C08A40E88D81F1560A9FB27FEB2A3CFD06A96DA883F0CF。其他14项源码/bin/lock/profile/assets起止一致。candidate-drift.log留证：当前exe LastWriteTimeUtc=11:48:27，早于本轮launch=11:48:59.729Z，晚于开始hash。时间戳仅定位线索，不能证明运行中实际映像hash；未在spawn紧邻时再捕获exe hash，故不声称运行的一定是9639或7AF3。reviewer本轮没有构建、替换或写exe。

实际运行WebView资源已独立读取字节：index-odqxqzw-.js=A6AD8C08C85616295440E025BAD225059366C3FB0AE9535C26E0F7E1FF263893；CSS=CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。hub=E5FE5CD1990C44C74B932BE957B87CAC260DA839F0B12EBC0DA6851104D9FF92、hubd=36BC7DD05CDDBAD89FCC46DB31785646ED6B78C76D4CF4207E9F09B767FF7AF6均未变。native daemon318CF619/lib52A87053/main4ABCCA64/snapshot42641233与已独立通过版本一致；不据源码相同忽略exe漂移。

### 实际cold证据

本轮现场target/test-tmp/reviewer-gui6-final-d66e62ce-3bb8-4078-9d16-fa14c7d33fc9，独立source/owned-home/tmp/profile。只读克隆指定prepare-only模板，provider hash63aebca9…匹配。新home初始目录为空，无CLI预启daemon。Child仅本轮设置loopback CDP8659和WEBVIEW2_USER_DATA_FOLDER；ownership.log确认WebView实际user-data-dir为本轮home/desktop/webview/EBWebView，未写用户默认profile。

- 19:48:59.729+08启动PID37264；首个DOM观察19:49:00.334，健康断言19:49:00.335，约614ms。实际topbar健康badge为“桌面服务”、本地目录页面已渲染、添加工具入口enabled，不是仅找不到offline文字。此之前只读DOM、启动安全日志，没有hub_ui_snapshot/status补读、刷新、语言切换、导航或CLI预启。
- 初次健康后才导航添加工具并选local，19:49:14.804在任何native补读前确认路径输入与安装submit均enabled，仍在launch+25s预算内；未点击刷新。随后才只读snapshot，connected、正确本轮home、工具空目录和能力真实可用。没有捕获renderer subscribe和首次snapshot准确发生时刻，不能编造前端事件时间线；native启动stderr全量在现场app.stderr.log及actions.log。
- 这是本轮自动恢复通过，不证明原历史无注入失败的唯一原因已经完整追溯。

### 按钮smoke结果（实际运行产物，身份待确认）

所有管理/调用动作经真实DOM按钮/键盘和React处理器；native只读snapshot/events用于断言，没有内部execute或CLI安装/升级替代。除必要本轮source manifest1.0→1.1之外未改工具/业务源码，未改DB/current/安装目录。所有notice在提交页导航前检查。

| 操作 | 结果 | 完整日志 |
| --- | --- | --- |
| 新空home自动cold、安装表单可用 | 行为通过614ms，无手刷/预读；候选身份待确认 | actions.log、现场app.stderr.log |
| 本地路径真实输入、安装按钮快速连点 | 通过；d60c48f0-8ebf-4b62-a251-73aa63fe382e仅1accepted/1completed，目录/详情1.0 | actions.log |
| 来源升级1.1、同按钮连点 | 通过；7a5d823c-ab26-4eba-add1-5242681b5d22，installed/latestnull/canUpgradetrue，真实版本/历史出现 | actions.log |
| 唯一旧版回滚1.0 | 通过；d1aa9dee-3b7f-4b3c-99bb-52b9b1d12736，提交页完成且目录当前1.0 | actions.log |
| success调用 | 通过；cbbf4aef-5827-44f2-ac86-e287dc1009f3，echo probe匹配，2progress1log，seq17 started .25→18 finished1→19completed，monitor finished100% | actions.log |
| slow页面取消与独立observer | 通过；9561be25-8790-4b3d-aef7-9fe2634591d4，observer先订阅同home desktop.cancelled，收到reviewer-gui6-cancel-d66e且自然exit0；页面真正cancelled | actions.log |
| error调用与notice | 通过；9a0cb9b2-d2aa-411e-919f-68b7d4096d8e，1progress1log/failed，可读失败提示 | actions.log |
| 普通无注入卸载、confirm、目录一致 | 通过；0d74d64d-f635-4061-90fe-b4ac4f1a0c2f，完成notice、UI工具消失；SQLite installed_tools/current_tools/install_operations均空，tools目录空 | actions.log、db.log、tools-after-uninstall.log |
| 起止候选固定 | 未通过；exe9639→7AF3，其他14项不变 | start.log、end.log、candidate-drift.log |
| 本轮Child/observer/WebView/daemon/CDP收束 | 通过 | cleanup.log、actions.log |

安装/升级连点仅证明观察到一个真实accepted/operation，不声称捕获全部底层IPC次数。所有7个操作均一个accepted和一个对应terminal，提交页未残留running/unknown。未重跑无变化的日志205截断、插件持久化和跨PID偏好，沿用此前独立限定证据；本轮不声称额外视觉/像素或完整状态矩阵。

### 保留边界与阶段收尾

当前fixture input.json无required且mode为受控select、probe字符串，无自然可表达非法/缺required负例，Schema负例继续未验。未猜测全局托盘图标，正常托盘重开/owned stop退出/reused显式退出仍未验；之前普通关闭隐藏/reused保持/跨PID偏好插件持久化按其限定证据保留。公网GitHub缺受控repo/ref和隔离凭据账户，macOS/签名及完整15plan未验。NB1历史唯一原因未知与DOCUMENT_UPDATE_PENDING保留。

收尾由本轮owner对同home hub stop，随后仅自持Child.kill；这只是测试清理，不算正常退出。app37264、WebView47396、最终hubd47228、observer47468均不存在，CDP8659/hubd10936无监听，REPL exec45329正常退出。没有删除现场、处理旧资源或417x/其他角色窗口。

本轮证据支持冷启动与本地核心流程的行为修复；但按派单“唯一候选且起止hash固定”要求不能正式关闭GUI6或接收9639候选。需Lead先说明7AF3替换来源并确定最终hash，再安排最小补验；不无限重跑刷过。若候选身份核对完成且补验通过，个人本地Debug版可以按明确未验条件给出有条件接收，不能省略正常退出/Schema/公网边界。

## 2026-11-14 固定验收快照补验完成：GUI6关闭，Windows本地个人Debug核心有条件接收

**GUI6/P1关闭，候选身份闭环。** 只读固定快照在新空home中无需预热/手刷自动健康，实际安装、调用、取消、来源升级、回滚、卸载闭环通过。本结论仅接收下面明确hash的Windows本地个人Debug核心，不代表正常托盘退出、完整个人版/Plan08/15、公网GitHub、macOS或签名发布已验收。原未验事项必须继续列为交付条件，不能省略。

### 固定产物与身份链

验收目录D:/HUB/target/acceptance/gui6-7af3e305-7d594f3a6a7547f0824a37b43e115b88/bin，直接启动其hub-app.exe，没有走可变c04或Debug默认构建入口。三份exe只读属性已核；manifest SHA256=7ACC73A275434390603B31BEAC66D958F8782EF2A8E58FF8C943D6E1B3635EA6。manifest中7份复制receipt逐个hash均匹配，launch.json=B4D8D33092459F49B368D5E42AA8BA41B0C4DC8793DD4851246F488323B213C8；记录2026-11-14 19:48:27.567+08 mode=rebuilt及相同binary/source/assets。操作者未知，不归因用户/Worker；重复编译位差未追溯。上一轮实际loaded image仍未知，不追溯补归给7AF3。

- hub-app.exe：7AF3E305993805ABF6C08A40E88D81F1560A9FB27FEB2A3CFD06A96DA883F0CF。
- hub.exe：E5FE5CD1990C44C74B932BE957B87CAC260DA839F0B12EBC0DA6851104D9FF92。
- hubd.exe：36BC7DD05CDDBAD89FCC46DB31785646ED6B78C76D4CF4207E9F09B767FF7AF6。
- 实际WebView资源字节：odqx JS=A6AD8C08C85616295440E025BAD225059366C3FB0AE9535C26E0F7E1FF263893，CSS=CFB36FD7E1AE9BC497601975BF1E842A5D9A0F96070D74B15A89ACBDC50BAAD6。

日志根docs/plans/reports/logs，前缀reviewer-personal-gui6-snapshot-。identity.log记录manifest/receipts/只读属性；actions.log在spawn紧邻、运行初期、smoke完成仍运行时、退出后四次核三exe hash完全一致，任一不匹配会中止；end.log再确认manifest与三exe相同。running-image.log由OS核实app42660和初始hubd45716的ExecutablePath确实在该快照bin，CreationDate及ParentProcessId吻合；WebView11176实际profile在本轮home/desktop/webview/EBWebView。source-match.log逐项当前源码/locks/profile/assets与manifest匹配，使用已有独立44 tests、native9+bridge3等同源码证据，不宣称未来开发代码自动通过。

### 无预热cold与最小真实按钮证据

新现场target/test-tmp/reviewer-gui6-snapshot-29804c2c-1a5b-40bd-9d48-8ba63c185804；只读克隆指定prepare-only模板source，模板JSON hash=CEDF16CB1CECEB92E53EFEF0CDA3F0C94962DF1EDE7473F2D38A0FA68A5B4A7C。新home初始为空，HOME/HUB_HOME/TEMP/TMP/profile均本轮target，CDP11610仅本次Child临时loopback，无CLI预启动daemon。

20:08:54+08启动，首个DOM和自动健康均在20:08:55；actions.log健康断言精确elapsedMs=720（控制台786ms包含后续hash耗时，不作为健康耗时）。此前只DOM和启动日志，没有native/status补读、刷新、重开、导航或语言切换。健康依据是实际topbar“桌面服务”、目录页面和enabled添加入口；不是只判断没有offline字样。健康之后才导航local表单，在首次native读取前确认路径输入/submit均可用，再确认native connected、正确home与空目录。renderer subscribe和首次snapshot准确时间未捕获，不造时间线；wire为snapshot.changed。

| 操作 | 独立结果 | 完整日志（上述前缀） |
| --- | --- | --- |
| manifest/receipt/只读属性与四阶段三exe核对、实际image路径 | 通过，无漂移 | identity.log、actions.log、running-image.log、end.log |
| 新空home无手动刷新cold与本地表单 | 通过，720ms自动健康，随后真实表单可用 | actions.log、现场app.stderr.log |
| 本地路径键盘输入、真实安装按钮连点 | 通过；99d13cbd-32ab-4878-a3bd-dac8a96399ce，实际目录1.0、完成notice | actions.log |
| success调用/echo/日志进度 | 通过；7d89ef4a-4fa3-4dc1-8ec0-1180d3efba96，probe匹配，2progress1log，seq9 started .25→10 finished1→11completed，monitor最终finished100% | actions.log |
| 页面取消与先订阅observer | 通过；0dc7444e-db88-44a3-ab5b-8c2e63aae0de，真实cancelled；snapshot/bin/hub.exe observer收到reviewer-snapshot-cancel-2980，exit0 | actions.log |
| 仅改本轮source manifest1.0→1.1，再真实来源升级连点 | 通过；42df18f5-a723-4f19-bafd-45671e1e12a1，installed/latestnull/canUpgradetrue，实际版本/历史和终态notice正确 | actions.log |
| 现有按钮回滚唯一旧版1.0 | 通过；4e70f6a5-26b0-45e7-91ed-e5a618135872，当前版本/历史与完成notice正确 | actions.log |
| 真实卸载及confirm、DOM/SQLite/目录一致 | 通过；420cce49-ce28-4b4f-827f-f98c0590a4d5，无注入正常completed，工具消失，三安装表和tools目录为空 | actions.log、db.log、tools-after-uninstall.log |
| 本轮进程/端口有界回收 | 通过 | cleanup.log、actions.log |

上述6项操作各1accepted和同ID terminal；安装/升级连点只证明观察到一个真实operation，不声称完整捕获底层IPC次数。管理/调用全经React按钮与输入，不内部execute/CLI预装。notice均在提交页导航前核对，无running/unknown残留。只读native/events用于断言，未手改DB/current。取消observer与owner收尾CLI使用同快照bin。

### 有条件接收的范围与剩余项

GUI2/3真实按钮、GUI4顺序、GUI5防重及原R/PB/PC/NB2关闭保持；本轮是GUI6身份与最小功能补验，没有全量重做代码门禁或把旧身份不明行为当同hash完整矩阵。错误分支、logs205截断、插件持久化、偏好跨PID和旧布局等保留此前各自明确快照/范围的独立结果，本轮没有重复冒称新测。

条件：仅作为Windows本地个人Debug核心使用；托盘可靠重开/stop-owned正常退出/reused显式退出、Schema专门非法负例仍未验；公网GitHub缺受控repo/ref及隔离凭据账户，macOS/签名发布未验。不要把CLI stop或Child.kill当作正常用户退出。fixture schema全可选/enum受控，未伪造非法输入覆盖。NB1原历史唯一原因未知继续保留；本轮正常卸载成功不抹历史。DOCUMENT_UPDATE_PENDING及四份policy拒绝文档不代写。

收尾仅本轮owner同home hub stop，再自持Child.kill，observer自然退出；app42660/WebView11176/observer38732及本轮daemon45716/21016/42884/43532/49704全部无存活，CDP11610/最终hubd2281无监听，exec95418 exit0。未碰c04未知owner/417x、用户数据凭据或旧资源，未改快照文件属性、业务/测试/锁/assets或开发报告。固定快照不覆盖，全部证据保留；本阶段结束。

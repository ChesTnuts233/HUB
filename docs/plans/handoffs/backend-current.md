# 后端接收人当前状态

## 2026-11-14 00:12：个人 app 阶段 B 稳定冻结，真实 WebView IPC 开发通过

已实现UI UUID/accepted/实际取消/有界日志/session-sequence/activeCalls/operations，真实本地安装→调用→升级→回滚→卸载、版本/来源持久化、插件启停/验签负例、自持daemon PID回收与拒停复用实例。native 3+3、真实当前bundle WebView2 IPC与DOM目录更新、desktop build、定向Clippy/fmt、CLI17、SDK15、Node22模板链路、根lint/fmt均通过。新app/测试/lint文件冻结，详细合同/能力/预算/启动命令见 ../personal-use.md；全部日志 personal-backend-* 与最新 reports/08-backend-integration.md，最终hash清单 personal-backend-final-audit.log。core/transport/SDK实现/协议/lock/profile/web未变，R1–R5保持独立关闭，不重跑无关核心gate。

最新 hub-app.exe SHA256 0440b30ba839a18e474f75f8599da8da59a6cbf3c6df7eb298ccd673aef39869，路径target/c04-target/debug，相邻当前hub/hubd。实际嵌入JS index-BePChHGp.js与CSS index-Bl9Z7Sxv.css均和前端冻结一致；WebView真实加载tauri.localhost并通过事件ACL/两进度一日志/取消终态等，不是浏览器demo。测试自身进程已回收；预览及旧资源未碰。

仍需Lead安排独立个人GUI、真正按钮/输入/托盘/窗口关闭/偏好重启、GitHub网络IPC验收。restartRequired新增字段前端mapper待提示；复用daemon运行中卸载明确conflict。额外发现现有hub call的rpc_round_trip只忽略$/progress不忽略$/log，带日志provider缺id失败（app-native4），native使用SDK不受影响，待Lead确定CLI最小修复范围。app重启不持久化旧operationId/日志，unknown需重查；macOS/远端CI/真实凭据/跨卷/签名发布继续未验证。未称个人版或Plan08完成，不启动后续功能。

以下为历史阶段快照；相对“待实现/未重验/冻结待R5复验”描述以上方最新状态为准。


## 2026-11-13 23:00：R4/R5 已独立关闭，个人 app 继续开发

独立 reviewer 已对 22:53 冻结核心快照完成复验并关闭 R4/R5，R1/R2/R3 保持关闭。依据为 review-completed-windows.md 最新“R5冻结修复独立复验”及 logs/reviewer-r5-closeout-*：core34/plugins40/CLI17/hubd1、真实两代24路径/旧token/同PID注册订阅恢复、TCP慢写/可控半帧/预算清退、定向Clippy/fmt与默认禁hooks负例均独立通过。本次只覆盖已验 Windows 后端缺陷，不等于个人 GUI、macOS 或完整 Plan08 验收；保留原平台欠项。app 后续证据单独记 personal-backend-* 与 personal-use.md，不覆盖本节核心快照。

## 当前：R5 开发终态与个人桌面合同（2026-11-13 22:50）

R1/R2/R3 已独立关闭；R4 正常24路径/原断言已独立通过，新增 R5 尚待本批复验。本批以容量4且保持接收端不读的MemoryConnection真实复现timeout/cancel都不能驱动provider取消，pending未清/槽未释放，失败日志repro-before2保留。修复core通知为共享32消息/256KiB参数JSON/64KiB单条预算的有界通道，超限ToolUnavailable并取消所属调用；core调用和转发join独立推进，发送Pending不阻断deadline/cancel。所有会话写由BoundedConnection保护（16帧/8MiB+1字节、2秒含等锁期限、半帧中断毒化关闭、250ms close期限），pending RAII及event任务收束。未改SDK/Schema/依赖/lock/profile/web/CI。

开发gate：core34、plugins40与凭据1ignored、CLI17/hubd1；真实TCP活连接不读形成写超时（有限探针completed_frames=1后下一帧阻塞），可控半帧/数量字节/大单条/同连接多调用/不同caller隔离；默认hub/hubd/peer构建、Clippy、fmt、严格新版24路径和旧token负例、最终生产禁替身/hooks负例均通过。全部完整日志review-closeout-r5-*，新二进制与源码hash/时间见review-closeout-r5-final-audit.log；首次TCP探针未形成背压及Clippy/编译修复历史保留。最终C12 5个Child已回收，本worker无持有的存活Child/exec。只证明所测Windows路径，不做OOM/断电/跨平台推断。

本轮core/transport相关源码冻结，交Lead统一安排reviewer，不自行关闭R4/R5。后续按用户“个人可用版优先”继续app阶段；core复验期间不改冻结核心。新增唯一docs/plans/personal-use.md记录明确目标合同、分段能力与验收矩阵，已核对native现execute返回()/自造UUID、本地安装拒绝、缺activeCalls等源码事实。目标保留三个IPC入口、UI UUID关联即时accepted/真实cancel与终态、operationId事务、有界日志/来源版本历史/capability/错误，不更改HUB线协议。合同尚未在app实现，不以静态文档/前端mock当native通过。最新native两失败、GUI/IPC/bundle/归属退出尚待后续验证；macOS/CI/真实第二卷/系统凭据欠项保留。没有重试删除或清理旧资源，没有提交/发布/部署。

## 历史：R1/R4 定向验证终态，等待独立复验（2026-11-13）

本节取代下方历史暂停/未执行描述。R1 七组真实 CLI/HTTP E2E、source7/config2 单测及 hooks Clippy 通过；最终无 hooks 二进制的凭据替身和故障入口生产负例均通过。R1 归档流式源码未再改动，来源 SHA256 为 `099a083e4a1d8dca5bd1a4f6a3fa0ab846ffaf8a285805cd54abad617d27d096`，具体 features/二进制快照和命令见 report07 顶部。

新版 R4 首次真实运行发现 logs=0（失败日志保留），修复 hub-core 逐调用日志转发：提供方连接内 pending 表隔离，调用 ID 重映射，最终响应前 drain；兼容旧 ToolEndpoint，协议/SDK 不变，未用全局广播。core28、CLI17/hubd1、默认 build、定向 Clippy/fmt 通过。新版三语言两代24路径实际通过：严格日志/进度次数、超时/取消提供方事件、旧 token 发到第二代 endpoint 被 -32003 拒绝、同 PID 新 session 与重新注册/订阅恢复。成功轮5个 Child 已回收，失败轮4个 Child 已回收；当前没有本worker持有的存活 exec/Child，不处理旧进程/fixture。

本批新增业务修改仅 core 的 lib.rs/rpc.rs（含测试）；run.py 仅 Ruff 格式化，保留此前严格断言。按 Lead 补充指令，仅格式化 .github/workflows/ci.yml，Node22.14/corepack pnpm9.15.5 的根 fmt:check 通过，未改 web/pnpm/依赖/lock/profile。CI SHA256 `e6bc4bf73efed839c6d7ef722703895d8a35ef9020556a5f5923053dc845e2be`。R1/R4 本批全部完整日志分别为 review-closeout-r1-*、review-closeout-r4-*，CI 为 review-closeout-ci-format-*；最终时间/源码/实际二进制来源清单见 review-closeout-r4-final-audit.log。

Cargo 串行经过 scripts/cargo.py 预检，target/c04-target，CARGO_HOME=target/cargo-home，dev debug1/test debug0/incremental=false。没有新 target 根、下载/全workspace/Tauri重编/清理/提交/发布/部署。R1/R4 相关文件现冻结，等待 Lead 统一安排独立 reviewer；不自行关闭 R 编号/阶段勾选，不启动桌面桥或后续功能。R2/R3 属前端/独立验收；桌面 native 两处修复与真实 IPC、macOS/CI/真实第二卷/系统凭据待验证仍保留。三旧构建根此前自动删除被 policy 拒绝，本轮未重试，未据此声明手动清理完成。

## 历史暂停令与R4（2026-11-13 18:25）

遵循Lead磁盘暂停令：没有新build/install/download/制品生成/E2E，当前无本worker持有的存活exec/Child，未杀他人/旧进程或4173预览。只读盘点日志08-backend-integration-disk-inventory.log记录FREE_BYTES=1536000；优先候选是c04-target/debug/incremental（5271294380字节）、reviewer-target/debug/incremental（3489007996字节）、sdk-target/debug/incremental（295589534字节），均未删除；deps/build/现有二进制、依赖缓存、fixture/日志/预览数据保留。其他worker/系统句柄占用未经确认，不能据此直接删除。

R4已读独立报告并静态修改run.py：成功两次进度和一条日志，错误/超时一次进度和一条日志，立即取消日志允许0或1；输出logs计数；旧token向第二代实际endpoint发送hello并要求-32003。report06/closeout/示例README已收回旧证据中日志次数和旧token拒绝的过度表述。新断言未运行，不自行关闭R4；待空间协调后按report06列出的精确命令重跑。

## 最新：R1修复完成；桌面桥因磁盘暂停验证

2026-11-13 18:22：R1已修复HTTP归档流式接收/累计限额/本轮临时文件清理，真实CLI七组、plugins39+1ignored/CLI17/hubd1、默认及test-hooks构建/Clippy均通过；详见report07顶部与07-backend-review-r1-*日志，snapshot-final记录源码hash/UTC。未修改独立审查报告，不自行关闭reviewer R1。

C12 Windows两代24条真实互调已通过（report06顶部），macOS/远端CI待验。Plan08后端已保存Tauri壳、受控typed IPC/事件和原生桥，Windows桌面二进制旧快照构建通过；原生测试2项失败的修复已保存，尚未重验。D盘只读余30781440字节，停止大构建/GUI启动，未清理其他缓存。详见reports/08-backend-integration.md和08-backend-integration-state-blocked.log；新B窗口没有实际启动，native失败轮所持hubd已由RAII回收，当前无本轮存活exec/Child。旧C12 venv launcher后代不确定项仍保留，不扫描/清理历史进程。

下一步由Lead协调空间后，优先重跑hub-app的请求拒绝/真实hubd插件管理调用测试及最新desktop build/clippy，随后启动实际窗口验收typed IPC和关窗daemon继续运行；不以cargo build代替GUI功能。前端目录未改，沿用其现有命名，实时worker消息曾NOT_FOUND尚需Lead协调目标。

## 当前：C12 Windows终态与Plan08后端启动

2026-11-13：C12真实hubd三语言两代24路径通过，进度/日志/错误/超时/提供方实际取消、daemon重启后同PID新session及注册/订阅恢复均实测；详见report06顶部及06-backend-c12-*日志。core取消提前drop缺口已修复并补忽略取消端点有界回归。无Schema变更，C10/C11证据保留。macOS和远端CI未执行，C12不勾选。最终轮5个持有Child已回收，早期venv launcher后代未核实，未扫描/清理历史进程。

Lead已正式启用Plan08后端任务：仅crates/hub-app受控typed IPC/Tauri壳；前端独占web。当前磁盘约7.5GB可用，没有清理缓存。前端指定session发送曾返回NOT_FOUND，随后工具workers为空，尚未建立实时合同确认；后端先落盘最小白名单合同，最终交Lead协调。下方历史“等待C12指派/未展开Plan08”不再代表当前安排。

更新日期：2026-11-13。**已读快照并接收；正式共享文件已启用。** Lead已确认原developer归档，后端接收core/protocol/runtime/CAS/source/SQLite/CLI及后端root依赖/lock/CI；SDK/examples/report06原职责保留。C09已完成Windows实现、自审及真实CLI验收，macOS/远端CI未运行，整体未勾选；C03–C08原平台/真实跨卷/系统凭据待项及C10/C11已有证据保持。等待Lead下一批C12等指派；前端已独立推进Plan08浏览器UI，后端本批未改其归属文件。

## C09 当前终态（2026-11-13）

- config.toml真实装配严格字段/默认900000ms/info/日志过滤/idle PID回收，插件表为本次effective覆盖；SQLite唯一持久desired，legacy单向导入，配置/依赖冲突拒绝。新增docs/configuration.md说明优先级与实际范围。
- PluginSupervisor在线启停、注册/注销、依赖/失败状态、退避重启、禁用不复活；崩溃先撤旧transport/gateway任务，新gateway进程实际重新serve。管理权限经bootstrap令牌验证后显式通道，工具token拒绝，通知不执行副作用；core仅抽象任务通道，保持不依赖plugins。
- typed管理合同四Schema重生（总42），Python/TS生成合同和Python单文件同步。Rust9/TS15，Python3.7.9和3.14.4的包/单文件/新wheel/新离线安装目录各17tests通过，分发在target/05-c09-python-dist；旧06制品保留。
- 全局JSON、事件NDJSON、错误stderr末行JSON、参数/协议稳定退出码；真实TCP逐项检验16种协议码映射及坏帧。Windows隐藏PowerShell后台启动修复CLI管道EOF，主身份/环境保持；后台失败写home/logs/hubd.log。
- 模板独立文件、init预检及create_new、codegen独立client/provider拒绝覆盖，三语言编译/typecheck/lint通过；未改Python生成工具即init→validate→link→call。七类plugin-test执行基本操作，data故意错误指出set-get，不冒充完整插件业务验收。
- 日志前缀05-backend-c09-：e2e-final7、exitcodes-final、tests-final2（CLI16/hubd1/core26/plugins37与凭据1ignored/protocol17）、host-final2的4tests、integration-final中lifecycle9通过；daemon-regression-hooks2证明升级通知/旧v1→重启v2/业务与审计；默认/测试构建及Clippy、Schema/fmt/lint通过。完整命令及失败修复见[report05](../reports/05.md)顶部。
- CI仅Rust job加Node22.14.0及生产配置E2E，Windows/macOS远端未执行。C09平台项保留；C12/其他后端计划未启动，无reviewer。保存全部既有改动，未提交/发布/部署，未触碰用户数据/凭据/旧fixture/旧进程。
- 磁盘满时仅按授权清理target/debug/incremental和target/alt-target/debug/incremental，FREE_BEFORE=46821376、FREE_AFTER=6662619136 bytes；清理日志保留，本次恢复没有重复清理。后续磁盘读数、源码及新分发SHA256见05-backend-c09-integrity-final3.log。CARGO_HOME=target/cargo-home、CARGO_TARGET_DIR=target/c04-target，其他缓存/temp/home均target内；本轮所有持有Child/exec已结束。

以下C07/C08及更早段落是历史批次终态；涉及等待任务或尚未展开的相对描述，以上方最新C09状态为准。

## C07/C08 当前终态（2026-11-13）

- 版本化CAS v1 tar.zst：首项hub-cas.json，后续去重blobs/hash；往返完整保留path/hash/size/executable和既有Ed25519签名，source-local识别并接入已有CLI事务，旧来源归档兼容。真实CLI签名归档安装/升级/回滚/卸载、截断升级拒绝且current不变通过。
- ArtifactFetcher先读manifest并验签，只请求本地缺失或实际校验损坏对象；可观测替身证明2/0/1请求序列，错误hash/size在发布前拒绝。路径/重复/冲突/链接/未知版本/字段/损坏/截断/可配置数量和尺寸限制，128MiB解码窗口；不新增Server或公开管理命令。
- CasLease共享.gc.lock覆盖获取对象→目录/根发布→SQLite提交，GC独占后才扫描根；固定install.lock→.gc.lock→.cas.lock。安装/升级/回滚/卸载/恢复均保护变更，同进程嵌套复用句柄，GCCLI先恢复journal。不删锁文件释放锁，不扫描历史.part。
- 独立进程E2E8项：四put并发去重，GC实际锁阻塞握手，put写入/发布、根前后、安装artifact/目录/SQLitecommit、卸载暂存、GC持锁/删除后崩溃和锁释放；两个CLI工具共享同blob，卸载其一GC保留另一工具。只证明进程崩溃，不代表断电。
- 控制EXDEV复制分支通过；Unix硬链接mode隔离与链接祖先拒绝测试已实现但cfg(unix)未在本机运行。未使用或挂载第二卷，真实跨卷/macOS/远端CI待验，C07/C08整体未关闭。
- 本批自审修复在途GC窗口、GC根扫描过早、Unix chmod共享blob、流式发布前hash校验、非ASCII签名hex panic、zstd窗口上限；lifecycle测试Windows accepted socket显式blocking后保留3秒读写超时，修复WouldBlock。无未修复的本批自审问题，未启动reviewer。
- 当前命令/完整日志见[report07](../reports/07.md)顶部，前缀07-backend-c07c08-。CAS14/CLI15/hubd1/plugins37（系统凭据1ignored）、lifecycle9、C06 E2E6、C04/C05 E2E9；默认/测试构建与Clippy、fmt/Python静态检查通过。根lock只增加hub-cas对已有tar/zstd的依赖边，无协议Schema修改，不重跑无关SDK。
- CARGO_HOME=target/cargo-home、CARGO_TARGET_DIR=target/c04-target；所有缓存/temp/home在target。保留所有既有未提交改动/旧fixture/旧进程，不访问用户数据/凭据，未提交/发布/部署。本轮无存活Child/exec；此前C06与C04/C05段为历史批次记录，最新状态以上方为准。

## C06 当前终态（2026-11-13）

- 源码 fallback 真实 CLI install/upgrade/rollback/uninstall、tag/branch/default_branch 与目录/SQLite/current/journal 核对通过；继续使用C04/C05安装事务，没有回接旧接口。
- GitHub sidecar 优先 API asset URL，64KiB 接收限额；可信 sidecar/内嵌签名接受，八类拒绝保持旧版本不变。根artifact描述完整校验与可移植签名字节、旧签名兼容通过；flat解包树不扫描外部候选项。
- 显式token > 非空HUB_GITHUB_TOKEN > 系统存储；Windows/macOS keyring适配，本机只内存替身。正常构建忽略测试凭据环境入口已实际验证，不自动写token、不使用生产文件替身、不读写当前用户凭据。隔离GitHub-hosted ignored roundtrip已接线但未运行，不能当作验收通过。
- 鉴权仅配置API同源；跨源移除且不恢复，HTTPS降级拒绝；URL/错误脱敏、401/普通403/限流区分通过。自审修复reset header单独误判限流、sidecar先下载后限额和flat归档候选越界；无未修复的本批自审发现，未启动独立reviewer。
- 最新日志07-backend-c06-：tests-final（CAS8/CLI15/hubd1/plugins37，系统凭据1 ignored）、e2e-final（6及8类拒绝）、c04-regression-final（9）、build-hooks-final/build-default-final、production-credential-final、clippy-hooks-final/clippy-default-final、fmt-check-final、py-lint-final/py-format-check-final、runtime-node-ci-format-final；lifecycle9已通过且保留。详细命令/失败历史见[report07](../reports/07.md)。
- 根Cargo.lock新锁定18包，keyring3.6.3；CLI测试新增ed25519-dalek=2。未改变协议Schema，不重复无关SDK gate。CARGO_HOME=target/cargo-home，CARGO_TARGET_DIR=target/c04-target，其他临时/缓存/home均在target。所有已保存未提交改动和旧fixture/旧进程保留，未提交/发布/部署；本轮无存活Child/exec。

下方保留此前批次和交接记录，遇到相对时间/尚未展开描述以上方当前终态为准。

## C04/C05 当前终态（2026-11-13）

已正式接续并完成本批 Windows 实现、自审及实际进程验证，完整矩阵/命令/日志见 [report07](../reports/07.md)，恢复表与接口见 [storage](../../storage.md)。C04/C05 跨平台条目因 macOS 尚未实际运行而保持未勾选；C06–C09/C12 与08–15未展开，没有启动独立reviewer。

- 事务：独占暂存根归属journal、prepared/committed恢复、单install.lock、路径整体预检、卸载恢复失败保留journal；真实首次安装/升级各6阶段、回滚2/卸载3阶段和锁持有者崩溃后第二CLI恢复通过。只证明进程崩溃，不表示断电验证。
- 依赖：全图版本约束回溯、菱形冲突与循环、DB提交失败共享依赖保留、回滚根和依赖current同事务；阻止破坏其他已安装调用方的升级/卸载。
- 业务：schema0/1/2迁移3中断与重开、v4拒绝；config/沿hub.data.*真实消费、目录历史/KV/配置重启与命名空间隔离；插件DB权威、旧JSON单向导入与实际runtime_state。动态开关/config.toml仍归C09。
- 审计/通知：core抽象有界32队列、逐条ACK、关闭排空；回复失败/断开先取消并等待审计。232队列排空/1100并发请求后1103条记录、DB失败RPC和非零退出通过。实际SDK消费者收到升级事件，运行中v1、重启v2；delivered是派发无ACK。
- 最终日志前缀07-backend-c04c05-：e2e-final（9项）、tests6（7/15/1/23/35）、install-lifecycle（9）、runtime-audit（1）、build-hooks-final/build-default、production-no-hooks、clippy-default/clippy-final、fmt-final、py-lint4。CI矩阵已接线但远端未执行，最终文档检查另记独立日志。
- 原runtime_c03矛盾已核对：07-c05-hubd-call-record-e2e.log与代码含SQLite断言并通过，本轮受影响过滤用例再次通过；没有重跑无关进程树项。SDK已关闭合同未改变，根Cargo.lock未因本批修改。所有既有未提交改动保留。

本批无遗留自己持有的Child；Windows证据完成，等待Lead下一批安排。macOS/远端CI/断电与C12尚无本批证据，不能据文档接线标为通过。

## SDK 最新终态

- Rust provider/并发/传输/发现/错误与恢复完成。writer actor容量16，取消不截断帧，写失败通知读循环，远端shutdown关闭传输；最新9tests、Clippy、build/fmt通过，Rust SDK示例locked build通过。
- Python标准库运行时/构建后端、生成类型、单文件、主线程队列、asyncio/取消/错误/事件/重连/关闭竞态完成。Python3.7.9、3.12.13与3.14.4的包/单文件/wheel各17tests；分别真实离线--no-deps安装wheel到target后再各17tests。Ruff、单文件/生成一致性通过。
- TypeScript完成provider/TCP/stdio/发现/生成合同/并发调用与恢复、写期限及关闭清理；最新15tests、build/lint/format通过。Node22.14.0已实际通过根pnpm test、SDK15tests和示例；SDK test显式使用--experimental-strip-types。
- 完整矩阵、命令、日志与中途失败见[report06](../reports/06.md)顶部；旧快照不再用于关闭条目。最新Rust test6/clippy8/build4、TS tests4/build5/lint4、Python37/312 package4/single4/wheel4/installed2为终态证据。独立reviewer验收待团队安排；人工自审未发现未修复问题。
- 未运行macOS/真实hubd三角调用/真实HUB重启；不以回环mock替代C12。SDK本批没有启动hubd，没有存活exec session或持有的Child。未修改原developer后端代码、根Cargo.lock、ownership或developer-state；只更新Rust示例自己的lock。

## 声明运行时补验

2026-11-13 已补Node22.14.0官方便携归档/官方SHA256、根与过滤pnpm入口、示例实际启动、Python3.14.4四种分发各17tests和离线无依赖安装。未改SDK运行时/Schema/生成器，原3.7/3.12与Rust证据继续有效；新增Node smoke也在Python3.7实际运行。日志前缀06-backend-runtime-，完整命令见report06顶部。C10/C11实现与声明运行时覆盖完成；C12/macOS仍未运行，不启动reviewer。无本轮存活Child/exec；下一批等待Lead派发C04/C05。

## 正式交接阅读确认

已完整阅读developer-state.md与ownership.md，接收原developer的变更文件、事务提交/恢复、schema v3/current、依赖安装、最近成功/失败gate、旧测试边界和用户决定。交接不等于C04/C05验收，快照未完成项仍保留。

已接收并保留以下具体状态：

- 增量文件为 hub-cas/src/lib.rs、hub-plugins/src/data_local.rs、hub-cli/src/lib.rs、hub-cli/src/bin/hubd.rs、hub-cli/tests/install_lifecycle.rs、hub-cli/tests/runtime_c03.rs；report07/storage/closeout 尚未整合 C04/C05 实际状态。所有未提交改动保留，不能将报告勾选等同于实现完成。
- install.lock 为整个 HUB_HOME 共用的一把 OS advisory lock；不靠删除锁文件解锁，进程崩溃由句柄释放。CAS/CLI 与 hubd 恢复须遵守该锁，避免多依赖锁顺序死锁。
- SQLite schema v3：旧版本 0/1/2 迁移建立 current、install_operations 和 upgrade_notifications；未知 v4 拒绝。逐旧版本和迁移中断矩阵尚缺。
- install/upgrade 先 prepared、再按依赖计划物化；SQLite 单事务登记全部版本、更新 current、写升级通知、将 journal 改为 committed，作为提交点。失败/恢复只清理本次新建的目录，保留原来存在的版本。prepared uninstall 恢复暂存目录，committed uninstall 继续删除暂存树；恢复完成删除 journal，须重复执行幂等。rollback 的 current 与 journal 状态须在同事务。
- record_install 仅用于已有记录/legacy reconciliation，不可接回主安装提交路径。hubd 恢复后按 SQLite current 加载，旧目录缺指针才按 SemVer 回填；运行中 daemon 的文件不替换，新版本下次启动生效。通知落日志后消费的真实生命周期 E2E 尚缺。
- 依赖 resolver 结果已接入登记；已有共享依赖/冲突/循环与失败恢复的局部测试。配置命名空间、插件状态、调用记录、目录/current、journal 和通知 API 已扩展。插件 JSON 与 SQLite 非跨资源原子；list 仍读 JSON。调用记录订阅是 best-effort，无 shutdown flush/高负载可靠性证据；配置运行时消费者尚须确认与接线。
- 最近两条独立成功记录：install_lifecycle 9 tests（07-c04-recovery-dependency-test.log）和真实 TCP Python/exe 调用记录 E2E（07-c05-hubd-call-record-e2e.log）。旧 clippy5/build1/fmt-final 早于末尾改动；test1/test6 等已修复失败保留日志，不据旧成功关闭最终状态。
- 原 developer 报告本轮没有活跃 exec session，最后两条命令 exit 0；更早默认 target 的旧 exe/HTTP 等待状态未知，禁止检查或终止旧进程。后续原范围 gate 使用 c04-target；SDK 使用 sdk-target。
- 用户决定全部保留：先收尾 03–07，不提前展开 08–15；不做 DCC-host adapters；根项目 MIT；无 Windows/macOS 平台签名证书，但不豁免 Ed25519 制品验签。保留旧 fixture（含 sample executable）和旧进程；不访问、检查、恢复或清理用户目录及历史缓存/工具副作用路径；不提交/发布/部署。

## SDK 完成后的第一步检查清单（交接时记录，本批已按此执行）

1. 等待Lead派发C04/C05具体收尾批次，先核对六个后端文件增量和最新日志对应源码，不以快照/旧成功记录代替最终重验。
2. 绘制prepared→物化→SQLite commit/current→committed→清理的提交/恢复表，核对单锁、路径边界、原目录保留、重复恢复和legacy路径。
3. 核对schema0/1/2→v3迁移、未知版本拒绝、依赖统一登记、rollback/uninstall current、DB/JSON优先级与调用记录退出刷新边界。
4. 按派发补真实CLI逐阶段Child崩溃注入、daemon升级旧/新版本与通知E2E，再跑相关最终gates；mock journal测试不替代真实故障注入。
5. 最后更新report07/storage/closeout对应证据；不开始08–15。没有阻塞接收的缺失信息，不向已归档developer追加执行要求。

## 操作边界与隔离环境

保留全部未提交代码、旧fixture和旧进程，不访问用户目录，不提交/发布/部署。SDK CARGO_TARGET_DIR=D:/HUB/target/sdk-target；后续存储批次使用c04-target；CARGO_HOME固定target/cargo-home。TMP/TEMP/HUB_HOME、uv/Ruff缓存均在target内。spawn前验证home路径，有限超时，只回收本轮Child。当前没有活跃gate/Child，无需检查旧进程。

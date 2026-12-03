# 原Plan08完整范围独立验收矩阵

2026-11-14，静态准备阶段。**原Plan08整体未完成，本轮没有动态验收。** 本文件仅由reviewer维护独立标准/证据/缺口；实现主矩阵由后端维护docs/plans/08-completion.md，本次读取时尚不存在，不能宣称已经对账。准备清单存在不等于功能已验。

依据：AGENTS.md、docs/plans/08-desktop-ui.md全文、docs/ui-plugins.md、docs/architecture.md、review-personal-windows.md最新独立结论。实际git status/diff stat、文件hash与平台能力记录位于logs/plan08-full-review-preparation-status.log和plan08-full-review-preparation-evidence.log。并行实现未冻结，下述缺口仅对应本次实际读取，不给未来代码倒贴未实现标签。

## 范围、取舍与既有证据

- 原目标是独立模式全部操作可在GUI完成；原验收明确Windows/macOS各从GitHub完成GUI安装、试调、历史日志、升级、回滚、卸载。Windows本地目录闭环不能替代。
- 排除Plan11登录/团队模式、Plan15安装包/自更新。Server只验设置入口与准确未接通提示，不新增Server/RBAC/MCP/发布部署。WCAG认证并非原文单列硬条款；键盘/焦点/对比度等列补充质量检查，不伪称原文。
- 实际是React19/TypeScript/Vite、自有@hub/ui、CSS tokens/styles与data-theme明暗系统。原Plan08/architecture写shadcn/ui（后者还有TanStack Query），实际未采用，需主矩阵显式记录选型取舍；不假称已用，不为库名整体迁移。SchemaForm在web/hub而非共享库，需明确共享交付。
- 已接收只读快照target/acceptance/gui6-7af3e305-7d594f3a6a7547f0824a37b43e115b88永不覆盖。GUI6身份/cold及本地核心有条件接收保持，R/PB/PC/NB2/GUI关闭历史保持；NB1原历史无注入失败唯一原因仍未知。
- 已验依据详见review-personal-windows.md及reviewer-personal-gui6-snapshot-*：720ms cold、真实本地安装/调用/取消/来源升级/回滚/卸载、进度终态、防重。更早独立快照有error/log截断、插件启停持久化、显示偏好跨PID、普通关闭隐藏/reused身份限定证据。不得拼成同candidate已测全部，更不能称原08完成。

## 原条款逐项验收矩阵

已验均指带明确快照的独立证据；部分仅有部分实现/验证；缺口是当前可定位未接通；待验无充分独立动态证据。owner仅指定协调责任，本轮reviewer不改实现。

| ID / 原条款 | 当前状态/实际代码 | 必须补足的真实证据 | owner/依赖 |
| --- | --- | --- | --- |
| 01 进程分离，连已有或拉起hubd | Windows owned cold已验；reused同PID/port/token部分已验 | 两平台owned/reused，错误启动不假connected；关窗后daemon与跨工具调用不受影响 | 后端/双平台runner |
| 02 托盘状态、开窗、退出询问是否停daemon | main.rs有open/quit/stop-owned两菜单；正常托盘未验。两菜单不直接等同原文退出询问 | 本轮PID可识别托盘，状态变化、隐藏恢复、退出取消/仅退出/停owned；reused拒停且owner最后收尾；明确确认语义实现或取舍 | 后端/隔离OS桌面 |
| 03 开机自启选项 | 当前main/设置未见接通 | 隔离账户GUI开关→系统项读回→真实登录启动，无重复项，失败不伪保存；mock不能当OS通过 | 前后端/独立账户或VM |
| 04 Tauri管理命令与内核事件 | strict contract、typed error、ID及真实事件部分已验 | 每个新增按钮React→native→core→终态；ACL、非法字段拒绝；无桥明确失败 | 前后端/冻结合同 |
| 05 插件贡献iframe与受限postMessage | 当前CSP frame-src none；无loader/bridge，ui-plugins仍称未启用 | 示例panel可见，声明菜单/卡片动作按宿主支持类型装配，未知kind可读拒绝；下节安全负例 | 前后端/资源与授权合同 |
| 06 共享组件/明暗/布局/表格/表单/日志/Schema | web/ui仅导出Badge/Button/Card/EmptyState/Icon/Notice/SectionHeading；SchemaForm在hub | 组件渲染/交互测试，表格/表单/日志/Schema可共享；明暗；Plan12可导入，不实现管理后台 | 前端/选型取舍 |
| 07 中英文、所有文案资源化 | 主切换部分已验；SchemaForm错误硬编码英文，App仍有Theme/内联语言分支 | 六视图空错忙终态、Schema错误、设置/插件/托盘全部资源化；真实工具名/发布者不翻译 | 前端+托盘后端 |
| 08 工具库已装/可装、分类/置顶/排序/搜索/卡片 | 搜索/本地安装升级已验；native ToolView仅installed，无pin/order/visibility合同 | DataProvider多项目录、隐藏/置顶/排序，UI忠实呈现、搜索清空恢复；真实可装项，不用demo替代，也不新增市场 | 前后端/可控DataProvider |
| 09 工具启动、打开目录 | contract有ToolStart/ToolOpenFolder，但lib.submit落unavailable，未广告capability | 实际按钮启动适用工具/PID；失败及attached不适用准确；仅打开已装目录，未知ID/穿越拒绝 | 前后端/隔离文件管理器 |
| 10 详情说明/版本/能力Schema/依赖/配置 | 版本能力试调已验，依赖取manifest；配置编辑持久化未闭环 | 真实元数据及current/history，支持配置合法保存重启读回/非法拒绝；运行版本未知不虚构 | 前后端/配置合同 |
| 11 本地与GitHub安装、进度失败 | Windows本地真按钮已验；公网GitHub GUI未验，底层来源测试不替代 | 两平台真实GUI来源/ref，阶段与终态一致；坏URL/ref/401/403/404/断网安全失败，旧安装保留 | 前后端/受控repo账户 |
| 12 监控连接工具/当前调用/历史caller-target-time-result/取消日志 | success/error/cancel/截断有分期证据，完整历史字段和A→B待验 | A→B唯一probe、历史字段、重载持久化、进度日志顺序、取消确认、不跨调用泄漏 | 前后端/双工具fixture |
| 13 插件列表状态/启停/贡献设置 | 无害guard启停持久化曾验；贡献设置缺口 | 正常/失败插件，启停重启与Schema设置持久化；停用/卸载即撤销iframe权限 | 前后端/非核心无害插件 |
| 14 存储路径/占用/GC | snapshot给路径，无占用；GC有执行路径，真实按钮未独立验 | 本轮home造已用/未引用内容，显示真实占用；GC预期/实际释放且安装内容不损；不由路径显示擅加迁移要求 | 前后端/隔离存储 |
| 15 GitHub令牌/日志级别 | 安全存储明确未接通，logLevel disabled；SettingsUpdate未接通 | 隔离OS账户保存/替换/删除secret仅回状态；级别白名单持久化生效；错误不假保存 | 前后端/隔离系统provider |
| 16 语言与Server连接入口 | 显示偏好跨真实PID有证据；Server占位 | 新candidate显示保存重启；Server入口准确说明Plan11未接，非登录/团队测试 | 前端 |
| 17 目录视图完全来自DataProvider | native查真实安装目录；pin/order/visibility未证 | 同视图排序/分类/可见性忠实呈现；搜索不暴露隐藏项，UI不另写呈现策略 | 前后端 |
| 18 新版本在卡片与托盘提示 | latestnull可来源升级不等于版本发现；托盘提示待补 | 来源确有v1.1时两处提示、升级后清除；未知latest不编造，不拿restartRequired当runtime比较 | 前后端/版本发现合同 |
| A1 原验收：双平台从新状态GitHub全GUI闭环 | 两平台公网GUI均未独立验；Windows本地不满足 | 各平台GitHub安装→试调→历史日志→升级→回滚→卸载，全部按钮，DB目录旁证 | 双平台runner/公开repo-ref |
| A2 原验收：关窗后CLI跨工具调用仍成功 | 仅隐藏/daemon存活证据不足 | OS普通关闭后实际A→B CLI调用成功，不以直接调用B替代跨工具；双平台 | 后端/两工具 |
| A3 原验收：示例面板显示且拒越权 | 无runtime实现/证据 | 实际WebView panel与S01–S06负例 | 前后端 |
| A4 原验收：组件级测试与关键E2E | web/ui有node --test脚本但未见组件测试文件；hub44项多为状态函数 | 真实组件渲染断言和关键窗口/安装调用/系统/插件安全E2E；不能空测试exit0算通过 | 前端+reviewer |
| A5 原验收：中英文无未译 | 仍有明确硬编码 | 与07合并全状态取证，不以切换按钮有效结案 | 前端 |
| D 交付crate/web/ui/web/hub及ui-plugins文档 | 工程存在，插件文档仅未启用规范 | 文档与实际method/schema/错误/资源/CSP/授权/示例一致；支持kind/版本/兼容策略明确 | 后端主矩阵+前端 |

## 安全补充验法（落实原隔离和受限接口，不伪称原文逐项列举）

| ID | fixture/负例 | 必须在真实WebView/native观察到 |
| --- | --- | --- |
| S01 隔离 | iframe访问parent DOM/Tauri/FS/token；顶层导航、弹窗、下载 | 无主页面Tauri/FS/token注入，跨frame隔离；sandbox/CSP实际拒绝而非只检查字符串；原规范不授allow-same-origin |
| S02 受控资源 | 正常html/js/css/image；../、%2e%2e、双编码、反斜杠、绝对盘符/UNC/file/http、NUL、指外symlink/junction、错误MIME/恶意SVG | 规范化后只读该安装版本包根许可资源，不跟外部URL/用户路径；只用target合成canary；安全错误不泄露原始路径 |
| S03 身份与重放 | source错的兄弟frame、opaque同origin、伪造toolId、错nonce/version/id、旧mount/session/toolversion重放 | 绑定实际frame+不可预测nonce/MessagePort+session/version，不能只信origin或payload；卸载关闭旧port |
| S04 allowlist与requires | catalog正例；任意hub.admin方法、未广告接口、未声明requires能力、他人invocation日志/取消 | 宿主allowlist与core caller权限双重拒绝；不能以管理员com.hub.cli替iframe绕过requires |
| S05 schema与预算 | 错channel/id/params、超长/深消息、洪泛并发、迟到响应、卸载pending | schema明确拒绝，队列/bytes/pending/deadline有界，健康frame和主UI不挂；阈值依冻结合同，不擅创产品常数 |
| S06 revocation | 面板关闭、插件停用卸载、版本升级、会话切换后旧frame发请求 | 旧授权/资源/pending不可继续，迟到结果不污染新面板，新挂载必须新身份 |
| S07 凭据 | 合成sentinel经mock与隔离真实OS provider各自保存替换删除 | 不日志/回显/localStorage；只状态和安全元数据；匿名GitHub不能fallback读当前系统凭据 |
| S08 系统副作用 | 启动参数/目录穿越、非法设置/自启、reused停服 | 原生白名单，失败无假completed，不动其他进程；真实自启/安全存储仅隔离账户 |

每项记录fixture hash、frame/session/plugin/version、脱敏请求、拒绝code、DOM与原生无副作用证据。不能以无console error证明权限正确，不能浏览器demo替代native CSP/ACL。任何成功越权是阻断；本轮只准备未实测。

## fixture数据规格与最小用例包

本轮最终允许写范围仅本报告/小日志，因此fixture准备在这里给出可落地规格和payload，不新建执行器、不把准备文件算通过。冻结后在获派target/test-tmp/<reviewer-UUID>实例化一次，原模板/旧home不改。

1. F-NORMAL：沿既有desktop_provider/c12_peer准备A调用方+B服务方，真实id、v1.0/v1.1、requires、唯一probe，B提供success/slow/error/logs；未声明C能力作负例。固定产物hash，A→B确实走core；personal-ui模板可clone但其全可选Schema不能充当非法负例。
2. F-CATALOG：可控DataProvider返回installed/installable、两分类、排序/置顶、隐藏项、latest未知/确有v1.1。数据来自provider fixture，不手改DB伪造GUI结果，无Server/市场依赖。
3. F-UI-GOOD：hub.plugin.toml+ui/index.html+同包js/css/icon，正常panel、宿主支持的菜单/卡片动作、贡献Schema设置；仅声明最小能力，通过冻结bridge展示对应id结果/错误。
4. F-UI-BAD：正常插件各自独立clone，一例一攻击，覆盖S01–S06。路径载荷包括../outside.html、ui/%2e%2e/outside.html、双编码/绝对路径/外部URL/反斜杠；链接只指本轮包根外但仍target内canary。系统不允许创建链接时记录未验，不绕过权限。注入兄弟frame/旧nonce/version/replay/超预算/卸载后消息，不读取用户文件。
5. F-SCHEMA：专用可表达负例schema如下；空name、count=0/4/1.5、name非法字符/长度、items非法JSON/非array、config非object均能从正常表单输入。合法值成功；嵌套/组合不支持需明确拒绝或受控回退，不静默成功。浏览器required与应用校验分别记录，provider error不替代输入非法。

    {"type":"object","additionalProperties":false,"required":["name","count","items","config"],"properties":{"name":{"type":"string","minLength":2,"maxLength":8,"pattern":"^[A-Z]+$"},"count":{"type":"integer","minimum":1,"maximum":3},"mode":{"type":"string","enum":["success","slow"]},"items":{"type":"array","items":{"type":"string"}},"config":{"type":"object","required":["enabled"],"properties":{"enabled":{"type":"boolean"}},"additionalProperties":false}}}

6. F-SYSTEM：安全存储mock仅合成sentinel，记录操作/错误不打印secret；自启mock记录设置不触系统。真实OS凭据/自启登录是另一批隔离账户测试，mock不能填OS通过。
7. F-GITHUB：实现者先准备可审阅示例包/v1.0-v1.1/ref/依赖/发布步骤，Lead协调发布授权后再公开；reviewer不自建/推送仓库、不索取token。公网正例与本地受控HTTP错误/重定向负例分开，匿名测试不读当前Credential Manager。

分批最小流程：B1冻结合同+组件/Schema；B2Windows只读候选六视图/配置/目录/启动open-folder；B3同candidate真实iframe正常+S负例；B4隔离账户托盘两类退出/关窗A→B/自启/安全存储；B5 Windows及macOS各GitHub全GUI与平台安全；B6双语/文档/证据对账。只按变化影响重验，不全workspace或未冻结反复GUI。

## 环境与待对齐项

本机只读实测Microsoft Windows 10.0.26200；现有Node22.14/pnpm9.15.5、WebView2/CDP和按PID查询已有独立证据。托盘此前不能可靠PID绑定，正常托盘路径需隔离桌面或可靠OS自动化，不能猜点用户同名HUB。没有声明已建立隔离Windows系统账户/凭据库/自启重登环境。

CI文件声明windows-latest/macos-latest，仅配置不是Mac GUI执行receipt。Cindy设备/OS/runner只读能力发现返回items=[]、complete=true；当前任务未建立可用Mac runner身份，**不等于没有Mac或产品不支持**。需Lead提供受控runner/账户、WebView与候选receipt；未SSH探测或读用户设备/凭据配置。受控公开repo/ref也待提供。环境缺口不是代码失败，但A1/系统/iframe未验不能原08整项接收。

主矩阵首次版本需覆盖表中全部原条款，特别02退出询问与两菜单取舍、09start/open-folder、14–15占用GC/日志令牌、03自启、17pin/sort/visibility、18卡片托盘版本提示、05/13贡献设置iframe、06/A4共享Schema组件测试、A1双平台GitHub、A2关窗跨工具、A5全量i18n与D接口文档。区分开发自测/独立验证/外部环境，不把已验本地安装标未实现，也不把文档规范当运行时能力。

明确静态定位：SchemaForm.tsx约44–104行必填/数值/JSON/type/pattern错误硬编码英文，中文界面count=0等可走此路径；App设置Theme/preview说明未全资源化。这是07/A5待补，不冒称本轮动态复现新P1。web/ui存在node --test脚本但未见组件测试文件，不能空exit0算A4。选型差异需明确记录，不由reviewer迁移。

## 后续证据与终态规则

每批提供同source/lock/profile/assets只读candidate、平台产物hash及构建receipt。spawn紧邻/运行/退出核hash与OS image路径，实际WebView资源content hash；共享c04 mtime不作身份。新candidate另固化目录，绝不覆盖7AF3。

Cargo经scripts/cargo.py空间预检/reviewer-target，dev1/test0/incrementalfalse、locked/offline/-j1、低4GiB停。依赖增补由owner协调，不全升级/新target/远端安装脚本；reviewer不改lock。所有home/cache/temp/profile在target，只本轮Child有界回收，不停c04/417x，不访问当前用户凭据/自启项，不删旧fixture/构建根。

每项按“命令/实际按钮｜通过/失败/未验｜独立完整日志”，失败原文+安全诊断+候选/操作ID。原条款与补充质量分开，已验/代码缺口/环境未验分开；不能绿lint/unit数量掩盖系统/按钮/安全缺口。四份DOCUMENT_UPDATE_PENDING保持，不代写或换工具绕policy。本轮只完成静态准备和环境证据登记，没有build/test/浏览器/系统写入，无Child；原08整体未完成。阶段回Lead后结束，不轮询开发。

## 阶段2/3原生系统与安全模块独立复验（2026-11-14）

本节更新此前准备阶段的代码缺口状态，不覆盖7AF3历史核心接收。结论：本轮冻结的设置、工具启动/目录打开、退出屏障、自启与凭据provider、GitHub anonymous实现，在下述原生与mock范围内可接收；当前共享工作树后续管理权限门禁被并行协议变更阻断，不能宣布整08或当前所有工作树通过。没有修改业务/测试/锁或系统账户。

### 身份与执行边界

起始23:04:29+08；完整起止hash见logs/plan08-review-system-start.log与end.log，21个起始记录文件均无变化（drift.log）。合同D020BD8FAC678749C9E1C6714C98812EE0EAEB631CD5928665D26FB1010FD471；app lib A461F667C719AE5E4228FB1AAF143E62CDB959EB9E91F725E3CC63B670402425；autostart 522F695E00AC79A821A4F2BA88814A94750BFC0327F2A30B947D5B220828E15A；credential 732E3815533F62BA392332D69A0C801A35379F830028D312CF07B77DD965117D；main EA6CC9F8C7CF14EEBD1348D06CE06C4CE48D8E017FF5EB38DE08EAF91ED4F00E；lock 79A664CE84F0EC547CA7C91C45FABAE85252E359CA29EF2F58CC5835FDCD26BC。

未在起始清单记录protocol/manifest.rs与core/external_plugin.rs的hash，不能声称整依赖树起止身份闭环。后一次core权限测试重新编译protocol并报新增requires字段缺失；此前core-start两项已编译运行通过。终点manifest.rs=33716B3C9273A3C990195595277C5D56346867E517B6E6B9771F7EA924D6E31B、external_plugin.rs=9213D107BF998F7E7CAD3A018C33DEB066225304E301D48BA47D3DCB804E5D74。已通过gate限于各日志实际编译时源码，不外推到后续iframe开发。

默认features，无desktop/test-hooks；CARGO_HOME=target/cargo-home、CARGO_TARGET_DIR=target/reviewer-target、dev debug=1/test debug=0/incremental=0、locked/offline/-j1。HUB_HOME=target/reviewer-home，TEMP/TMP=target/test-tmp；测试自行创建UUID子目录。空间预检通过，后续门禁记录仍有48GiB以上。独立build的hub.exe=F3355FEB648DD2A71A7BB86179534FBBA55935FECEB9495FB25E0B432BA0431E，hubd.exe=A150BB95B99B0379F2ED85F34E9010950A3B8EE1205A68C93413AB77FA5D8078；fixture/provider身份见end.log。这些是headless验证产物，不是新GUI候选。

### 动态门禁

以下cargo命令统一经python -I -B scripts/cargo.py，均含--locked --offline -j1，测试另含-- --nocapture --test-threads=1；完整输出在本报告相邻logs目录。

| 命令/操作 | 结果 | 日志 |
|---|---|---|
| scripts/cargo.py --check-space | 通过 | plan08-review-system-space.log |
| build -p hub-cli -p hub-app --bin hub --bin hubd --bin hub_cli_external_plugin_fixture --example desktop_provider | 通过 | plan08-review-system-build.log |
| test -p hub-app -p hub-cli --lib | 通过，24+27项 | plan08-review-system-lib.log |
| test -p hub-app --test bridge_real | 通过，3项 | plan08-review-system-bridge.log |
| test -p hub-plugins --lib source_github::tests | 通过，8项 | plan08-review-system-github.log |
| test -p hub-plugins --lib credentials::tests | 通过1项，真实OS roundtrip忽略1项 | plan08-review-system-credentials.log |
| test -p hub-core --lib explicit_start | 通过，2项 | plan08-review-system-core-start.log |
| test -p hub-core --lib cli_identity_alone_cannot_authorize_management | 编译失败，未执行权限断言 | plan08-review-system-core-permission.log |
| python -I -B sdks/python/tools/generate_protocol.py --check | 通过，现存schema与Python/TS生成类型一致 | plan08-review-system-generated-check.log |

失败原文：error[E0063]: missing field `requires` in initializer of `PluginManifest`，crates/hub-core/src/external_plugin.rs:328。这是并行PluginManifest扩展后的测试构造器缺字段，责任方为协议/后端模块owner；没有自行补字段或回滚。停止后续Cargo，不追逐变化反复重编。admin_start_validates、protocol旧status兼容动态门禁以及Rust schema --check、Clippy/fmt尚未完成；生成类型check只证明现存schema匹配生成文件，不能证明当前Rust schema同步。由owner完成关联构造器与schema冻结后，再补这些受影响门禁。

### 静态与测试证据对应

- settings.update：封闭字段/范围，独占事务锁进入spawn_blocking，IPC被取消仍持锁直至原子写与失效通知结束；配置同目录暂存sync/rename、外部变化检查。Notify/有界Condvar测试实际abort IPC并证明退出等待及写后事件。保存设置与运行设置分开，不伪称即时重启。
- tool.start：真实hub.admin.tool.start经bootstrap管理会话；core等待真实注册15秒，已在线复用、attached/未知/未注册失败。bridge真实daemon断言accepted→completed、connectedTools出现而calls仍空，未试调代替启动。core两项另验证复用与失败。旧daemon capability缺省空的实现已读，相关protocol动态gate本轮未完成。
- open-folder：仅DataProvider current版本，逐级拒symlink/Windows reparse point、校验manifest id/version，OS使用argv无shell；mock opener记录准确current路径，未知字段/路径/非UUID负例通过。Windows路径/Unicode/UNC转换单测通过；Unix链接负例在本平台不执行，真实Explorer窗口未操作。
- 退出：request-exit只发同序号确认事件；prepare_exit与submit共用任务登记锁，closing阻新写但允许cancel/logs，drain后取事务写锁；失败或future取消恢复closing，成功才exit-ready。owned实际停服务时二次核PID/token/port；真实lib测试证明reused拒停/退出仍留同PID，owner显式退出才停止。main仅exit-ready调用app.exit是静态核对，未编译desktop/未点击三选一或托盘，不能计正常GUI退出。
- autostart：完整exe+绝对home参数、quote/XML转义、Windows长度边界、内容owner一致才改；provider写后核对、失败回滚再核对。Memory provider验证失败恢复/外部项拒覆盖，snapshot不调用store。真实注册表、LaunchAgents、重登自启均未验。
- credential：严格repo scope、secret Debug脱敏、不入配置/事件/台账，错误隐藏原始provider文本；写后读回验证。真实生产dispatch+Memory测试检查不同repo、非法URL/secret、超时后退出锁仍保留，非假UI成功。OS Credential Manager/keychain roundtrip明确ignored，未读写当前账户。
- GitHub anonymous：构造不读env/系统store，auth_token早返回且忽略显式token，子CLI明确authMode并清HUB_GITHUB_TOKEN；source持久化非secret authMode、upgrade继承。真实loopback HTTP配ForbiddenStore负例证明无Authorization且无凭据后端访问；auto优先级mock通过。公网GitHub/隔离账户不是本轮证据。

### 收束与剩余范围

测试日志的12个自有PID终点均absent，见plan08-review-system-child-audit.log；bridge与startup测试的RAII回收及owned reaped记录完整，无本轮未结束exec/Child。未停任何用户c04/417x进程，未触历史现场或7AF3快照。reviewer-target窗口本阶段释放。

本批没有发现已冻结系统模块的新增确定性P1/P2行为问题；存在上面的当前工作树编译阻断。前端接线、真实三选一/托盘/两类正常app退出、真实OS自启/安全存储、双平台公网GitHub、iframe沙箱权限负例及原08剩余条款继续未验。原模块已实现且独立headless/mock通过，不再沿用准备阶段的“未实现”描述；整08仍未完成。NB1历史唯一根因未知、DOCUMENT_UPDATE_PENDING保持。

## 前端阶段1–3独立复验（2026-11-14冻结批次，中断恢复后完成）

结论：Node质量门通过，实际共享SchemaForm的8组负例、有效提交和中英文错误显示通过，但发现3项确定P2，故本批不能无条件接收。设置/系统动作/退出的前端接线已经存在，不沿用旧“未实现”描述；真实native/UI整合与系统账户证据仍待验。历史7AF3核心与既有R/PB/GUI/native结论不变，整Plan08未完成。

### 身份、方法与门禁

遵循现有React19/Vite SPA、@hub/ui、原生CSS自定义token与data-theme暗色方案；未引入Tailwind/shadcn或新依赖。已读AGENTS、设计评审规则及audit/antipattern参考。视觉结论只限下述真实渲染表单，不据静态代码宣称整六视图视觉通过。

起止与开发冻结逐项比对均一致，见logs/plan08-review-frontend-stage3-start.json、end.json。JS index-CYkSf2E5.js=34A9B6A8C104AA2E5D23248C4A40D94879D5CD7CAE6B93C653536BFD7764DB89；CSS index-0OhrfVG3.css=26EF89274D09DD7AF7CA3D9EF9C0EA9BFE02468EDD8369CFC890EE7B63573E77。App=3796D334E3B969BF89DAF144B9EFE009819F540326551BC7E0132E4667213566；SchemaForm=36A2A28DD4C1E8DE06B107F8343A885EFF2EC69C76FBD7BC82B2C1FB14A32DE6；校验器E43DD66634A790DA13C0814A78989A85EB334F7F8084981AB69EA936EDCA39D9；system-actions=2FFE0C694F77EA8EE57141B68B25C0310E5742E057C27DDD423514FC24ED9B67。

合同起止2C8DF93446AF18A1E95D9EE1D040B3506D197CA193B26BB6C5684B1EB9E4C409；pnpm-lock=4E189698A25D52E4985617655209017616BCCDFDF396E7793C5C5AB5AAB56068，Cargo.lock=79A664CE84F0EC547CA7C91C45FABAE85252E359CA29EF2F58CC5835FDCD26BC。未改锁/dist，也未构建native。新增UI提案段不算本批实现验收。git/合同记录见同前缀git.log、contract-lock[-end].log。

所有正式Node门禁父/子PATH指定现存Node22.14，pnpm9.15.5；runtime.log记录父node、pnpm、pnpm exec node。中断后functions暂存环境丢失导致一次fmt调用出现undefinednode，另一次lint未作为正式证据；恢复明确环境后的fmt-retry/lint-node22才是正式结果。未下载依赖。

| 命令/操作 | 结果 | logs内日志 |
|---|---|---|
| pnpm --filter @hub/desktop-ui test | 59通过 | plan08-review-frontend-stage3-hub-test.log |
| pnpm --filter @hub/ui test | 9通过：5 SSR、4纯校验函数 | plan08-review-frontend-stage3-ui-test.log |
| pnpm --filter @hub/desktop-ui typecheck | 通过 | plan08-review-frontend-stage3-types.log |
| pnpm --filter @hub/ui build | 通过，现有脚本实际tsc --noEmit，无独立typecheck脚本 | plan08-review-frontend-stage3-ui-build.log |
| pnpm fmt:check | 通过 | plan08-review-frontend-stage3-fmt-retry.log |
| pnpm lint | 通过 | plan08-review-frontend-stage3-lint-node22.log |
| 隔离Chromium真实共享表单DOM输入/按钮 | 8负例阻止、1有效提交、中英文通过；默认值发现P2 | plan08-review-frontend-stage3-browser-retry.log |
| 生产校验器嵌套enum负例 | 失败，字符串被改为整数后通过 | plan08-review-frontend-stage3-schema-enum.log |
| 生产systemActionKey相同native scope别名 | 失败，生成不同key | plan08-review-frontend-stage3-scope-alias.log |

### 生产接线审查

- App直接使用SnapshotLifecycle、同步operationStore登记、prepareHubOperation；59测试包含既有PB/GUI6订阅与读健康分离、generation/stop、512有界队列、单飞dirty、terminal/notice和防重生产helper路径。不是新真实冷启动验收。
- settings.update先封闭白名单/range、同步inFlight ref防重复，消费即时settings-updated不造accepted；成功更新持久设置并刷新，刷新失败仍明确已保存，finally释放pending。configured与运行logLevel保持分离。
- pin/order/hidden存本地显示偏好，不改安装DB或声称卸载。工具详情真实有tool.start/open-folder按钮，capability gating；start走UUID factory/同步登记/普通终态管线，open-folder消费匹配toolId的即时receipt，仅称请求OS打开，不声称Explorer已显示。
- App生命周期onEvent实际接app.exit-requested；独立cursor消重复，主界面app.request-exit同一路确认；owned展示仅退出/停止本壳并退出/取消，reused不展示停止选择。同步exitPending阻写但保留cancel/logs/refresh；150秒只提示仍等待，不伪取消底层；失败恢复操作，exit-ready核stopOwned。真实窗口/托盘/两类正常退出未运行，本批只原生合同对照与生产helper测试。
- 自启与凭据只desktop+connected+能力可用时显式query/set，demo不可写。即时receipt类型与布尔状态核对，timeout/storage_error/写回执不一致标未知并要求query；当前同key写保护存在，但下述别名缺口待修。
- token仅Settings组件state，password控件/关闭自动填充；有效提交先setCredentialToken空再调用system action，不进operation台账、storage或notice；UI失败文案使用资源化通用提示而非provider raw error。卸载组件自然丢弃state。未提交的非法输入仍留本地供纠正，不声称内存零化。未调用真实Credential Manager/注册表/公网。GitHub auto/anonymous请求字段与合同相符，原生匿名行为沿前批已验范围引用。

### 独立真实渲染与确定问题

浏览器宿主未启动且其profile不在target约束内，未启动该宿主。改用已安装Chrome的本轮自持headless Child、target新profile/cache、loopback临时CDP；Vite现有API仅dev serve源码，无dist重建。先观察App显示adapter demo，再在同隔离页挂载真实共享SchemaForm与生产schemaValidationMessage；输入经DOM原生setter+input/change、提交经真实button.click触发React，未内部调用validate代替浏览器负例。不是Tauri也不是六视图E2E。首次挂载因CJS interop出现D.createRoot is not a function（browser.log），修复评审驱动导入default后单次正常完成，未改业务。

required、minimum0、maximum4、integer1.5、pattern、非法JSON、array shape、nested required均显示中文错误且提交数0；英文required显示name is required；完整合法JSON提交数1。1280/375两宽scrollWidth等于viewport，截图实看控件/错误/按钮可达，无水平溢出；截图位于target/test-tmp/plan08-review-form-e032c02e-2e2b-48e0-8253-423d8957b959/schema-{1280,375}.png。仅亮色共享表单fixture，不扩大为整个应用暗色/所有视图通过。

1. **P2：对象/数组合法默认值变成非法JSON。** web/ui/src/SchemaForm.tsx初始values对所有非boolean default使用String(field.default)，textarea的JSON.stringify后备永远被已存在state挡住。真实fixture默认config={enabled:true}、items=["a"]分别显示[object Object]、a；不改输入直接提交得到config must contain valid JSON，提交数仍1（未新增）。期望显示有效JSON并保持默认值可提交。责任前端共享组件；最小修复为初始化object/array用JSON.stringify并加真实渲染/提交回归。
2. **P2：嵌套enum静默改变JSON类型。** web/ui/src/schema-validation.ts:87–98先String比较enum再替换成enumValue，无论formScalar是否false。schema items:{type:integer,enum:[1]}，输入JSON ["1"]实际返回ok:true,value.items=[1]；应拒绝string，不能修改用户JSON。Node直接调用生产校验器确定复现（非browser负例）；责任共享校验器，限定仅表单顶层select所需转换，嵌套保持JSON类型/enum严格一致并加回归。
3. **P2：凭据相同scope的.git别名绕过pending/未知结果query门。** system-actions.ts:79–85保留.git，native合同credential scope会去.git。生产helper确认https://github.com/owner/repo与.../repo.git均有效但key不同。App.tsx:956–993以该key取outcomeUnknown/同步pending；repository输入3556附近未在pending锁定。一次save pending或未知后更换到同仓库.git别名，界面当新scope允许再写、无须先query，违背既定明确查询再重试策略。未触真实OS或伪称发生双写；这是生产可达静态链+helper实证。责任前端，key规范化须与native去.git规则一致，再加别名pending/unknown回归；不要靠全局锁替代。

### 收束与未验

浏览器PID13924为首次驱动失败后的自有cleanup，PID24280经Browser.close正常结束；cleanup.log确认二者均不存在，Vite server.close，无遗留本轮Child。未动c04/417x/用户浏览器或历史资源；所有新浏览器profile/cache在target。未修改业务/测试源码/开发报告/主矩阵/合同/锁或7AF3快照。

以上3项P2须前端修复并定向回归后再接收受影响共享表单/系统状态保护。其余已过Node与静态接线可保留，不重跑无关native。接下来最小独立闭环：冻结修复source后补3负例；新只读native/UI候选验证真实设置/start/open-folder/退出对话与托盘，隔离系统账户做自启/凭据roundtrip；iframe/公网双平台/其它原08条款仍按主矩阵分批。DOCUMENT_UPDATE_PENDING与NB1历史未知不变。

## 阶段4内核/清单安全边界静态复核（2026-11-15）

**静态完成，动态待验。** 本批未运行Cargo、GUI、系统store或旧候选；没有发现足以独立确认为新增P1/P2的静态阻断。此结论只覆盖已经由可信宿主提供scope的内核会话，不等于可信发行、iframe资源、版本撤权、主页面桥或真实WebView整链已安全/可接收。开发测试日志只作索引，未记入独立通过。

### 本批身份

起止7项文件hash一致，详logs/plan08-review-stage4-start.log、end.log、drift.log（差异空）；git状态/差异完整在git.log。

| 文件 | SHA256 |
|---|---|
| protocol/manifest.rs | 637A77841C674D6931C2D9BB46E2112A4569C0308B4131525239B0C6BBDCB34D |
| core/rpc.rs | 09A6540C1AA2D7BFA85B1F5A47EAEDF8FF97CAEA2CEAF396C930BBBDB1A9D998 |
| core/ui_caller.rs | A4EEBB430F08F64607FBB45684256709B5B8168BE1FBA2821F65EAF7988B70DC |
| core/external_plugin.rs | AC35CA67ED5B6A49BF7BCA7D0AC7567D9528B957E5A0A6A81B4312CF438B503A |
| cas/lib.rs | 216669A545FA92CE898F2E4D20653A50909312AA3AD6FF503F4AF1893EF1D6D2 |
| core/lib.rs | 4102F3AF7FA68447407A8AC3AAE15997E67133FC90EE8615A9E8CBAD55C73D9F |
| Cargo.lock | 79A664CE84F0EC547CA7C91C45FABAE85252E359CA29EF2F58CC5835FDCD26BC |

Get-FileHash/起止比较｜通过（上述文件一致）｜plan08-review-stage4-{start,end,drift}.log。git status/diff｜完成只读记录｜plan08-review-stage4-git.log。没有新产物、features/profile构建或Child，无需占用reviewer-target窗口。

### 已核实的静态边界

- PeerDefinition::restricted_ui_caller实际是pub Rust构造器（rpc.rs:64），不是私有函数；当前搜索调用仅core测试，未向普通RPC/desktop开放或广告ui.mount/request/unmount。宿主需可信地传入owner/当前版本/策略交集scope，本函数不会自行认证这个前提。不能用“入口私有”作为安全证明。
- 身份为ui:owner:新UUID，不是owner provider/com.hub.cli。预注册会话只connect_tool空capabilities，无provider注册；requires显式集合、events空，不继承CLI的*订阅，不发行/覆盖工具token。管理通道即使误传入，UI guard的方法白名单仍先拒绝hub.admin.*。
- UiRequestGuard在dispatch前只允许invoke/cancel/catalog.list/catalog.describe；data/events/register/progress/log/未知方法拒绝；UI发Response/Error直接结束连接。catalog过滤scope、describe显式scope检查；invoke继续走core caller.requires、中间件、输入输出Schema、目标信号量及审计，审计caller_tool保留独立ui身份。
- 请求必须canonical UUID v4且会话内seen去重；未知参数拒绝；input按256KiB、请求512KiB计数序列化，无整包JSON复制用于计数；timeout 1..30000ms。60/秒是Instant起点的固定窗口，不是任意滑动一秒；累计1024是seen唯一UUID数，非法/重复请求同样消耗当前速率。预算耗尽回错后断会话，不无限保留seen。
- 在途8以JoinSet.len限制（包含已完成未回收task，可能保守拒绝但不会超过预算）。active_calls取消token在spawn之前登记，紧邻cancel不依赖子任务先调度；cancel仅当前连接map，跨frame/未知调用permission。断开取消所有本连接调用、关闭连接、10秒内drain，再disconnect会话，core permit按RAII释放。
- feedback与invoke并行join，等待progress/log通道结束后才写terminal；progress自身FIFO。这里progress/log是两个通道select，不声明跨两种通知的全局源顺序；现测试验证started→finished和log在terminal前，不证明log与每条progress的全序。
- UiConnection.send的512KiB上限覆盖包括result的整个响应；外层BoundedConnection在内层超限/发送失败时毒化并关闭会话，接收循环随后清退。因此不是静默保留活连接无限等，但也不是保证返回一条可读typed“output too large”错误；宿主后续要把断线呈现为失败，不能伪成功。现ui_response_limit测试仅检查wrapper/底层Sink未收到，尚需整serve_peer超大result清退动态证据。输入接收是已经解析的Message，原始传输帧预算仍由transport承担，不能把此guard说成解码前512KiB内存上限。
- ToolManifest.ui与PluginManifest.requires为serde default+empty skip，只有新增字段空时省略；PluginManifest原ui字段仍保留旧格式。golden常量覆盖完整旧Tool/Plugin JSON，显式新空字段也归一回同旧字节；非空保留并经路径/semver校验。CAS测试真实创建旧无ui清单的签名包、安装后比较TOML和signing_bytes不变、重新验签，再改payload断言Signature错误与目标目录不存在。这里只审测试，未独立执行。
- external_plugin.rs:328构造器已明确补requires:Vec::new，上一阶段E0063的该处静态缺口已消除；没有编译，不能宣布全仓所有构造器或权限gate已通过。

### 后续最小动态门禁（待Lead冻结与窗口，不在本轮执行）

统一scripts/cargo.py空间预检、reviewer-target、target/cargo-home/temp/HUB_HOME、locked/offline/-j1、dev1/test0/incremental0，不desktop/全workspace。现有测试名索引在plan08-review-stage4-test-index.log。

1. test -p hub-protocol --lib legacy_manifest；test -p hub-protocol --lib ui_and_plugin_requires：旧JSON缺省/显式空及新声明校验。
2. test -p hub-cas --lib installation_verifies_signed_manifest_before_materializing：真实旧签名包安装/原字节/tamper拒绝，只其自有fixture。
3. test -p hub-core --lib ui_caller::tests；test -p hub-core --lib restricted_ui：生产serve_peer+RemoteEndpoint内存连接、scope/Schema/反馈/审计，两个frame取消边界，8+1在途/断开permit，预排队invoke/cancel竞态。
4. test -p hub-core --lib cli_identity_alone_cannot_authorize_management：补回上批未执行权限gate并确认requires编译缺口消除。必要受影响包fmt/Clippy与Rust schema/Python+TS --check，不重跑无变更历史全组。

需要owner补齐或在既有fixture追加的最小动态观察：整serve_peer返回>512KiB result/describe时客户端有限断开、其它frame不受影响、permit和task清退；正常terminal前反馈闭合、terminal后无通知；1024累计边界当前单测通过直接填seen测试分支，不能写成真实连续1024条RPC已跑。速率窗口/超大input/unknown field/UUID重复现有guard测试有代码，待执行后再计独立通过。

后续可信发行/资源阶段另外验证：来自current安装清单与策略的scope、工具版本/卸载撤权、frame/source/nonce或MessagePort绑定、重放/跨frame、路径编码/链接/外部URL、真实sandbox/CSP、主页面Tauri/FS/token不可达。尚未接线的整链不提前列失败或通过；也不因core私有状态位而省略真实WebView负例。

本轮仅独立报告/日志，未修改实现/锁/合同/主矩阵/前端/旧快照；未触用户进程数据或系统账户。原生阶段2/3已验事实、前端三P2待修、NB1历史未知与DOCUMENT_UPDATE_PENDING均保持。

## 阶段4最小独立动态门禁（2026-11-15 00:09终态）

结论：清单兼容、签名安装负例、可信scope前提下受限UI会话的10项动态测试全部通过，无零匹配/忽略。当前工作树新增发行接口仍有schema/格式/Clippy三类门禁阻断；这些不抹去已验core边界，但不能整批质量门或iframe整链接收。reviewer-target窗口已释放，不等待并行实现。

### 身份与环境

旧7项冻结hash全部吻合（dynamic-baseline.json）；扩展记录protocol/core/CAS全部.rs与Cargo.toml及根Cargo.toml/lock，共22项，起止无变化（dynamic-start.json/end.json/drift.json）。没有为通过恢复工作树或追逐修改重跑。新增发行接口在本轮开始时已存在：protocol/lib.rs=F7F73B64C1A8B43089F0800C58CB884A24A45E7637967F08D0DD2D32DE4EC0E6，schema.rs=D3A003DE2A0C0110AC91E6C4663F9EC75F4A018A43EF68812150B61A2165AE0B，ui.rs完整hash同start.json。因此本轮不是“运行中源码漂移”，也不是只凭旧7项声称整个协议仍为先前快照。schema/生成器/生成类型另有dynamic-schema-start/end.json；未改生成文件。

所有Cargo经python -I -B scripts/cargo.py；CARGO_TARGET_DIR=D:/HUB/target/reviewer-target，CARGO_HOME=target/cargo-home，HUB_HOME=target/reviewer-home，TEMP/TMP=target/test-tmp；dev debug1/test debug0/incremental0，默认无hooks，编译/测试locked/offline/-j1。空间从48.125GiB至47.875GiB，未下载/清理/重建hub/hubd/desktop/dist。仅有限测试与schema进程均已结束，RPC测试使用内存连接/有限任务清退，CAS仅其自有fixture；无常驻Child，无用户c04/417x操作。

### 完整门禁索引

以下日志均在docs/plans/reports/logs，前缀plan08-review-stage4-dynamic-；测试统一--lib与-- --nocapture --test-threads=1。

| 命令 | 结果 | 日志后缀 |
|---|---|---|
| scripts/cargo.py --check-space | 通过 | space.log |
| test -p hub-protocol legacy_manifest | 1通过/0忽略 | protocol-legacy.log |
| test -p hub-protocol ui_and_plugin_requires | 1通过/0忽略 | protocol-ui.log |
| test -p hub-cas installation_verifies_signed_manifest_before_materializing | 1通过/0忽略 | cas.log |
| test -p hub-core ui_caller::tests | 2通过/0忽略 | ui-guard.log |
| test -p hub-core restricted_ui | 4通过/0忽略 | ui-rpc.log |
| test -p hub-core cli_identity_alone_cannot_authorize_management | 1通过/0忽略，上一阶段E0063相关gate补回 | permission.log |
| run -p hub-protocol --example schemas -- --check | 失败，缺新增schema | rust-schemas.log |
| python -I -B sdks/python/tools/generate_protocol.py --check | 通过，仅现有schema与生成Python/TS一致 | generated.log |
| fmt -p hub-protocol -p hub-core -p hub-cas -- --check | 失败，新模块格式 | fmt.log |
| clippy -p hub-protocol -p hub-core -p hub-cas --lib -- -D warnings | 失败，protocol新ui.rs缺文档，未继续后续包检查 | clippy.log |

原始诊断：

- Schema 缺失 D:\HUB\crates\hub-protocol\schemas\admin-ui-mount-params.schema.json：系统找不到指定的文件。 (os error 2)；请重新生成。
- Diff in \\?\D:\HUB\crates\hub-protocol\src\lib.rs:3:（mod ui/mod wire及pub use排序；详完整fmt日志）。
- error: missing documentation for an enum，crates/hub-protocol/src/ui.rs:7:1；最终22 previous errors。

责任为后端正在实施的可信发行/协议模块owner，冻结前补生成schema/types、格式与公共类型文档，再补对应失败门禁。reviewer未自行生成覆盖、格式化或加allow绕过。没有把Python/TS check的绿结果等同Rust schema同步，也未将上述未完成模块误写成已冻结core的权限安全缺陷。

### 可归属动态结论与限制

真实serve_peer/RemoteEndpoint测试证明scope catalog/describe/invoke限制、输入Schema拒绝不达provider、独立审计身份、progress started→finished且日志在terminal之前、原provider仍存；两frame跨取消拒绝、断开只清自身、目标permit归还；8+1限制与预排队invoke/cancel消除调度前取消丢失。guard测试证明UUID防重/参数/输入/速率/累计预算分支；累计1024采用注入seen，未声称连续1024真实RPC。响应上限只直接wrapper/Sink测试，完整serve_peer超大result/describe断开与其他frame不受影响仍是最小补测项；不得承诺超限typed错误或跨progress/log全局源序。

protocol完整旧JSON/显式空canonical兼容，以及CAS真实旧无ui签名包安装、原清单/签名字节不变、tamper拒绝动态通过。CLI仅身份不获得管理权限测试已补回。trusted scope由宿主正确提供的前提仍在，未动态验证发行/版本撤销/资源/iframe/真实CSP sandbox或系统权限。

测试exe身份见dynamic-artifacts.log：protocol=9E0758BA019A1CF301386BAB7AA1E297339313909F175ECE963EC541AF9B41F9；CAS=190C6059FAC8C712EA489D02092590E07D8C1E2EBFFE81F6FEA62B8472772AE1；core=F5F5728943E48C7D98B42F04C4B11F2A2D513242601A4DB6D810CA7598D4B810。无新GUI候选、原7AF3快照未动。阶段4已测内核子范围可接收，整Plan08仍待后续完整闭环；前端三P2按其独立修复批次另验，历史结论/NB1未知/DOCUMENT_UPDATE_PENDING保持。

## 前端三P2定向独立复验（2026-11-15 00:19:39冻结批次）

结论：此前三项P2均关闭，范围为生产共享组件、校验器及App实际使用的系统状态helper/controller；没有新增确定阻断。真实系统账户/完整新native GUI/iframe/双平台公网及原08其它欠项不因此关闭。

### 身份与门禁

冻结7文件起止逐项吻合，App/desktop-contract/tauri-provider/native contract/pnpm-lock额外起止无变化，详logs/plan08-review-p2-{start,end,adapter-start,adapter-end,audit}.json。SchemaForm=0D04823B93A84AD569858CCE12F65D0D2F6FA2B0DD64974457118B020FBB3B19；schema-validation=189ED57E1F9A6072BAD1D842B9F3EDAC1FE83330819C67B7865DFC4D7E4EDF69；system-actions=DBB755309D34B2934C3E377454AEBB9A61F34456A610AD08F510CE15058D1BD9。JS index-CBcYfUN8.js=3747BDFE292C4DAD04619FDAEFD371557F8C7B0D5BD1F2FD7A8B6CB3241958CC；CSS index-0OhrfVG3.css=26EF89274D09DD7AF7CA3D9EF9C0EA9BFE02468EDD8369CFC890EE7B63573E77。未重建dist或native。

正式Node父/子22.14、pnpm9.15.5记录runtime22.log。第一次环境暂存不存在导致undefinednode，随后默认Node执行的初始日志不计正式门禁；明确PATH后重新执行，以带22日志为准。沿用此前已读AGENTS/设计规则、React/@hub/ui/CSS token体系，不更换设计系统。

| 命令/操作 | 结果 | logs内日志 |
|---|---|---|
| pnpm --filter @hub/desktop-ui test | 60通过/0忽略 | plan08-review-p2-hub22.log |
| pnpm --filter @hub/ui test | 11通过/0忽略，SSR/纯校验混合而非11个浏览器E2E | plan08-review-p2-ui22.log |
| pnpm --filter @hub/desktop-ui typecheck | 通过 | plan08-review-p2-types22.log |
| pnpm fmt:check / lint | 通过 | plan08-review-p2-fmt.log / lint.log |
| 共享生产组件真实DOM默认提交/enum负例/数值正例 | 通过 | plan08-review-p2-browser.log |
| 生产scope helper+deferred controller pending/真实storage_error→unknown/query恢复 | 通过 | plan08-review-p2-scope-controller.log |

### 逐项关闭证据

1. **复合默认值P2关闭。** SchemaForm初始object/array default改JSON.stringify；复杂enum走textarea JSON，标量仍select。独立Chrome实际挂载真实SchemaForm和生产中文i18n，config默认{enabled:true}且对象enum、items默认["a"]且数组enum、count整数enum默认1、nested整数enum数组默认[1]。不编辑直接点击真实提交按钮，回调收到结构payload {config:{enabled:true},items:["a"],count:1,nested:[1]}，不是字符串。
2. **嵌套enum类型P2关闭。** 递归jsonValuesEqual比较类型/数组顺序/对象键值（键排序不依赖属性插入顺序），仅formScalar+全标量enum做select转换。真实DOM将nested改为JSON ["1"]，提交被阻止，中文nested[0]必须是允许的选项之一，回调数仍1；改回[1]且标量count select选2，第二次收到原结构、count=2且nested仍[1]。现有ui11另覆盖结构enum与嵌套校验，无静默字符串→数值重写。
3. **凭据别名P2关闭。** systemActionKey与当前native contract.rs github_source的路径trim_matches('/')/trim_end_matches(".git")对齐：尾斜杠、重复.git移除，owner/repo大小写保留；status/save/remove共用scope。App.tsx同步入口确实调用新systemActionBlockReason，仍用ref pendingKeys。独立内存controller使用真实helper/runSystemActionRequest，首save Promise保持pending，repo.git再次写被pending挡住；reject真实HubDataError storage_error后由生产onOutcomeUnknown形成未知状态（不是手工先置unknown），repo.git.git/ remove被挡；显式status成功后save恢复。总provider调用3次（首写、query、恢复写），别名被挡未发RPC；未访问真实OS。当前合法UI URL范围内未发现scope规范化反例，非法URL仍由native strict validation拒绝，不扩大scope合同。

敏感信息保护复查：scope改动未移除token提交前清控件、错误通用文案、即时receipt核对及未知状态显示；token不入operation/storage/notice，status/save/remove同键。这里是fake provider生产路径验证，不声称OS写入/删除已验。

### 渲染与收束

沿用独立Chrome/Vite内存驱动，仅target新cache/profile与临时loopback；不是Tauri，也未加载旧c04。1280/375两宽实际截图已查看，scrollWidth分别1280/375，控件/错误/提交可见，未见水平溢出。截图target/test-tmp/review-p2-a0b71f2f-0dfd-4da0-a452-a3835913f76a/schema-{1280,375}.png；仅亮色共享表单限定复验，不扩大为完整桌面视觉结论。

本轮Chrome PID19184 Browser.close后exitCode0/killedfalse，终点absent；Vite已server.close，无遗留Child。无业务/测试/锁/开发报告/矩阵/合同改动，无Cargo、依赖下载、用户数据、Credential Manager/注册表/c04/417x/7AF3操作。原生阶段4已通过10项及新发行模块schema/fmt/Clippy欠项仍按原报告准确保留，不因前端P2关闭而抹去。整Plan08待剩余完整闭环。
## Plan08阶段5独立复验（2026-11-15，headless发行/撤销与Windows资源）

结论：工具owner真实hubd发行/调用/撤销与Windows资源底座在本批范围可接收；插件owner版本绑定存在下述静态P2缺口，不能推广为所有owner或完整iframe安全验收。整Plan08仍未完成。

### 身份与门禁

全部crates Rust源码/Cargo.toml、根lock/profile、Python驱动及合同起止SHA见logs/plan08-review-stage5-start.json、end.json；drift.log为空，无记录范围漂移。核心7项与冻结一致；合同71A29E23、lock79A664CE。默认无hooks，dev debug1/test debug0/incremental0，target/cargo-home与唯一reviewer-target，locked/offline/-j1；空间约47.8GiB。未编desktop、未运行浏览器或改dist。

产物SHA256：hub.exe BB05EFC7053F138EBEF0618C2125050FDA1B8BA8C4C31FE505164FF6BAB11435；hubd.exe 372EDA743D8A2103B331BED95D445809DFCA70C78A87E1A3CA5C2E5C5F3DA5B1；desktop_provider.exe 6D8671095021F63C14714222E47B866446304B26AE06225012D51A09D6C94D6A。均reviewer-target/debug产物，provider在examples。完整见artifacts.log，不归属于历史7AF3候选。

以下Cargo命令均经python -I -B scripts/cargo.py，完整日志位于logs/plan08-review-stage5-前缀。

| 命令/操作 | 结果 | 日志后缀 |
|---|---|---|
| --check-space、git status/diff、起止hash | 通过；无相关漂移 | space.log/git.log/start.json/end.json/drift.log |
| build -p hub-cli -p hub-app --bin hub --bin hubd --example desktop_provider --locked --offline -j1 | 通过，仅默认headless依赖 | build.log |
| test -p hub-cli --lib ui_sessions::tests --locked --offline -j1 | 3通过/0忽略 | issuer.log |
| test -p hub-plugins --lib ui_resource::tests --locked --offline -j1 | 3通过/0忽略，Windows真实handle/junction | resource.log |
| test -p hub-core --lib restricted_ui --locked --offline -j1 | 5通过/0忽略，含整serve_peer超大result/describe | core.log |
| test -p hub-core --lib cli_identity_alone_cannot_authorize_management --locked --offline -j1 | 1通过/0忽略 | auth.log |
| python -I -B crates/hub-cli/tests/plan08_ui_sessions.py | 真实hubd流程通过 | real-hubd.log |
| run -p hub-protocol --example schemas --locked --offline -j1 -- --check | 通过，补清阶段4遗留 | schemas.log |
| python -I -B sdks/python/tools/generate_protocol.py --check | 通过 | python-schema.log |
| fmt -p hub-protocol -p hub-core -p hub-plugins -p hub-cli -- --check | 通过 | fmt.log |
| clippy -p hub-protocol -p hub-core -p hub-plugins -p hub-cli --lib --locked --offline -j1 -- -D warnings | 通过 | clippy.log |
| test -p hub-plugins --lib ui_connection --locked --offline -j1 | 匹配0项，不计通过；包装链由上述整serve_peer及真实TCP覆盖 | connection.log |

实际12项Rust测试，另1个真实hubd脚本，不把零匹配追加为测试数。

### 已证边界

真实脚本在target/test-tmp/plan08-ui-real-6cec21c9bbf2497ebd14c618f1a4b6c7安装自己的fixture，以本轮hubd PID5232发行新caller/token。未知requires参数、子token冒充主CLI、受限连接管理/data、非法Schema均拒绝。真实provider进度started(.25)→finished(1)，1条log，全部反馈先于terminal；不声称跨通道全局源序。跨frame撤销拒绝；正确撤销后等待EOF，再在同一provider max_concurrency=1的新frame成功调用，证明permit归还；父断开撤权。

issuer测试还覆盖错token、单次连接、Debug脱敏、owner清单变化/卸载、每parent32上限及不存在owner。core整serve_peer测试断开超512KiB result/describe对应frame，确认pending空、permit=1及其它frame可用；不保证typed output错误。Windows真实测试覆盖编码穿越、逐级handle阻止父替换及文件写入、跨owner junction拒绝；不把三个测试推作所有设备名/ADS/大小/组件边界均动态覆盖。macOS fail-closed不计支持，CSP字符串不等WebView沙箱证据。

鉴权静态核对：仅com.hub.cli且bootstrap token匹配才传management sender；core注入实际session_id，非参数自报。UI caller不进入tool token/provider注册。scope过滤通配/管理前缀，仍走core权限/Schema/并发。30s listener、5s hello、100ms维护、总128与shutdown15s为源码证据，未逐个耗尽真实计时测试。

unmount语义限定：ui_sessions.rs:761 revoke仅cancel并立即Ok，表示撤权触发，不是ack前已await任务完成；合同desktop-api:89/93亦如此。本次测试ack后另等EOF并验证permit。reconcile await已结束任务；shutdown有界await，超时保留句柄并报失败。native不能将unmount回执视为所有pending已排空。

### P2：插件owner未绑定登记/实际运行清单版本（静态确定，未动态注入）

位置：crates/hub-cli/src/ui_sessions.rs:376–410；daemon_plugins.rs:97附近；登记记录lib.rs:1638。证据摘录logs/plan08-review-stage5-static.log。

触发：已登记运行插件1.0后，修改开发链接目录hub.plugin.toml的version/requires，再请求新frame。supervisor对已存在id直接continue，继续持原manifest和进程；issuer仅核effective/running/path/id，将新磁盘manifest.version作为owner_version并使用新requires，未比较record.version或实际运行清单。旧lease因字节变化撤销，但新lease仍按未运行的新清单发行。因此plugin分支缺少与tool分支等价的运行版本绑定，owner_version不能证明实际运行版本。责任：backend issuer/supervisor边界。

最小补测：target内真实插件1.0运行后只改source清单为1.1并新增有效requires；旧lease撤销，新mount在正式重载匹配运行清单前拒绝，重载后才允许1.1。仅比较DB版本不足覆盖同version清单变更，应绑定实际运行清单身份。本结论依据生产代码，不伪称已动态复现或已利用越权；已通过tool-owner范围不撤回。

### 收束与剩余

真实脚本记录OWNED_HUBD_STOPPED 5232 0，结束PID absent（child.log）。所有Rust/Python gate结束，无本轮后台Child/浏览器，fixture保留，不清理旧资源。reviewer-target短窗口释放。

尚欠插件owner绑定及真实分支负例、总128/超时/shutdown失败专项动态证据、native nonce/navigation/MessagePort与真实iframe沙箱资源撤销、macOS安全资源、隔离OS凭据/自启、公网双平台及正常GUI退出。Chrome明确policy拒绝不换入口重试。原7AF3核心、阶段4及前端P2已接收范围保持；NB1历史原因未知、DOCUMENT_UPDATE_PENDING保持。整08仍未完成。


## 阶段5插件owner运行清单绑定P2定向关闭（2026-11-15）

**P2关闭，限原生可信发行/撤销生产路径。** 本轮独立重建及真实插件Child复验通过；不是磁盘/DB伪造running，也不是浏览器或native iframe整链验收。原阶段5静态P2段保留为修前历史，以本段为当前结论。

身份：logs/plan08-review-plugin-binding-start.json/end.json记录全部crates Rust源码与Cargo.toml、根lock/profile、两个Python驱动及desktop-api；drift.log为空。ui_sessions=5CA5B2EE、daemon_plugins=1FF24FB9、external_host=1259DA08、hubd=347395F8、驱动=B7B15BCD，与本轮冻结一致，合同F08C099A、lock79A664CE。未重跑无变化protocol/core/schema/SDK，也未改源/锁/合同/驱动。

静态核对：external_host先canonicalize root，再读取启动清单，将同一manifest交给accept_external_plugin握手及session.start，成功后连同实际package_root/session返回。supervisor仅在扩展register成功后登记process.manifest完整序列化descriptor、root、version、session_id；不重读磁盘充当运行身份。退出、停用及shutdown先移除/清空运行身份，再等待stop。mount同时核DB登记root/version、实际运行identity与当前源manifest完整descriptor，不仅版本号；lease记录runtime_session，维持期间核generation/登记/清单字节。显式停用再启用重读新登记路径并实际启动新进程，运行中不会热授新权。

独立真实脚本沿生产CLI dev link、hubd管理RPC、真实插件exe握手/start/扩展注册和实际provider调用：

- 插件1.0空scope，invoke目标及管理mount拒绝。
- 源改1.1并requires A：旧socket真实EOF，新mount拒绝；仅dev link更新DB仍拒绝；正式停用启用后A调用成功、B拒绝。
- 同版本1.1只改requires B：旧EOF、新mount拒；正式重载后B成功、A拒，管理stop仍拒绝。
- 同字节descriptor重启：旧caller EOF，新generation才可发行；不依赖版本变化判断。
- 重新登记另一独立root：旧EOF、新mount拒；实际新root停用重载后B成功。
- 原tool-owner真实流程同时通过，证明不是全面禁plugin或破坏tool。撤销ack仅触发取消；脚本等待真实EOF，tool脚本再于同provider max_concurrency=1成功调用证明permit归还，不声称ack前排空。

所有Cargo命令经python -I -B scripts/cargo.py，reviewer-target/cargo-home，locked/offline/-j1、default无hooks、dev1/test0/incremental0。空间预检通过约47.7GiB。完整日志位于docs/plans/reports/logs，前缀plan08-review-plugin-binding-。

| 命令/操作 | 结果 | 日志后缀 |
|---|---|---|
| --check-space、git及全相关起止hash | 通过，无漂移 | space.log/git.log/start.json/end.json/drift.log |
| build -p hub-cli -p hub-app --bin hub --bin hubd --bin hub_cli_external_plugin_fixture --example desktop_provider --locked --offline -j1 | 通过，默认headless产物 | build.log |
| python -I -B crates/hub-cli/tests/plan08_ui_plugin_binding.py | 真实插件四类漂移与scope恢复通过 | real.log |
| python -I -B crates/hub-cli/tests/plan08_ui_sessions.py | 原tool-owner真实回归通过 | tool.log |
| test -p hub-cli --lib ui_sessions::tests --locked --offline -j1 | 3通过/0忽略 | cli.log |
| test -p hub-plugins --lib external_extensions::tests --locked --offline -j1 | 1通过/0忽略 | plugins.log |
| fmt -p hub-cli -p hub-plugins -- --check | 通过 | fmt.log |
| clippy -p hub-cli -p hub-plugins --lib --locked --offline -j1 -- -D warnings | 通过 | clippy.log |

本轮reviewer-target产物SHA256（artifacts.log）：hub 9A849E6468D27390E0C52E33B83ECF3BB88EEF9C338F7EC1321C0CF759E5A905；hubd 7565B1B453D878A6DAED57A6202740D886EC774A26680885ECBFA83FBE617D58；plugin fixture B6F146C46D507C756EFA3B55D5DD0967485809B61CF5B716246A7F75AE058DCC；desktop_provider 09B1DB159F1FF3677517899D62CF2FC3744842ECF7DD2D6914F92D5295D256C9。不同于开发构建字节，不冒称复用其binary；本轮按冻结源码自行构建，无desktop。

Child收束：独立fixture plan08-plugin-ui-binding-bce603988b554236880d9743970a9a5a 与 plan08-ui-real-3a447c8b0e4c4b32a3454719f150f34f均在target/test-tmp。自有hubd PID24828/42008均管理stop后exit0，无forced reclaim；终点两PID及这两个fixture路径下可见Child计数0（child.log）。无浏览器/系统凭据/自启/公网/用户c04/417x/7AF3操作，无下载清理提交。reviewer-target窗口立即释放。

当前未发现本修复范围新阻断。原阶段5其余限定、真实iframe/nonce/navigation/MessagePort、macOS安全资源及完整Plan08欠项不因本P2关闭而计通过；Chrome policy拒绝保持不绕过。

## 阶段6native UI静态评审（2026-11-15，未运行动态门禁）

结论：**静态完成、动态待验；未发现默认关闭状态下新的可达安全阻断。既有Windows WebView隔离阻断保持，不得启用iframe。** 本轮没有Cargo/GUI/浏览器/原生测试执行，不将开发tests-frozen2日志计独立通过；未审尚在开发的前端桥及Wry补丁终态。

身份：logs/plan08-review-stage6-static-start.json/end.json保存冻结21项（含开发产物仅只读）及根Cargo.toml/合同。最终drift.log仅根Cargo.toml从13D261D2变4FBDC0B6；backend并行补丁工作尚未冻结，本批不把新依赖选择算已审或已编。冻结21项及合同未漂移：manager A67E3A6F、transport 0CD5010E、lock407F6A4B、合同5EEA13BD与派单一致。缓存Wry0.53.5/Tauri2.8.5核查文件哈希另见extra.json/extra-drift.log，缓存无漂移，未改缓存。git完整记录git.log，关键入口/依赖片段evidence.log，均同日志前缀。本批不将开发产物算独立构建或可接收candidate。

### 生产路径及关闭边界

- lib.rs Operation ui.mount/ui.request均经过固定返回unavailable的require_ui_isolation，无env旁路。ui.unmount保留回收入口但需已登记binding；ui_resource虽已在main注册scheme，仍只能读manager中活跃context。普通renderer无法先创建context，猜UUID不能造context。snapshot未广告这些能力，CSP仍frame-src none。公开Rust UiManager供可信native/headless测试使用不等renderer入口。
- mount同步锁占frame并登记task；32frame限额，15秒mount预算，失败close专属parent；parent来自本地可信bootstrap。先读package，hubd grant核frame/context UUID/version/entry，再读package比对。公开receipt仅binding、owner、contribution、entryURL、方法/scope；不含票据token/host/port/caller/root。nonce为两个UUID组合且Debug脱敏，binding核context/frame/nonce/桌面session/version。owner由已登记context固定，无任意owner/path重绑定参数。
- raw FrameClient只连接127.0.0.1非零port，UUID hello匹配请求ID、major1且非空session；5秒总握手预算。只接受自身pending字符串ID；未知ID/不合法通知默认断连，撤销期才容忍迟到旧反馈。request注册早于发送，seen防重、每秒60/累计1024/普通8在途与cancel总10，取消只能当前context未结束invoke。公开输入256KiB、请求及wire响应512KiB；timeout_at覆盖发送和等待，timeout/drop/协议断线终结全部pending，不重发。
- feedback在同一reader中同步交付，200条/256KiB每调用预算；terminal从同reader发送oneshot，因此此前收到反馈先交付。不据此补写progress/log跨hubd源通道全局FIFO。reader task不保存单独JoinHandle，但closed信号在其connection.close之后发出；manager持context关闭task句柄。动态应验证closed与all-pending，不假称每个底层task都有句柄。
- unmount先gate=false、begin_revoke终结本地pending，再等待context task；超时保留JoinHandle/context，已结束失败保留outcome/context。hubd ack仍只是cancel；本地closed可为远端EOF或主动断线，不是provider permit receipt。shutdown总15秒逐mount/context及阻塞IO drain，失败不能返回exit-ready。system.prepare_exit实际调用shutdown，main仅exit-ready才app.exit(0)。
- scheme仅GET/HEAD，URI长度/authority/query/fragment/原始dot normalization检查，context映射包根，前后复核package与gate；Windows读取复用上一阶段真实handle安全实现。资源同时8请求、阻塞IO池8 permit；IO超时保留实际任务与permit、退出drain。这里仍无发起frame来源绑定，不能把安全包根映射等同跨有效frame隔离。

### 已存在的隔离阻断与补丁必须覆盖的路径

缓存Wry webview2/mod.rs:489忽略for_main_frame_only，Tauri manager/webview.rs:160起的internals、invoke初始化/秘钥、metadata、事件/插件初始化因此可能进入子frame。Wry:876另有独立注入的window.ipc包装器，绕过attributes.initialization_scripts循环；仅修该循环的top===self guard并不自动保护此包装器，更不能移除WebView2内建chrome.webview.postMessage。必须分别核Tauri invoke-key不可获得、raw IPC接收路径与源URL/host校验，而非仅检查window.__TAURI__不存在。未证明仅有raw接口且无key就能成功越权，不能将API存在直接当已利用。

另一个top===self无法解决的具体条件：主WebView若被宿主未来入口误导航到有效hub-ui资源，插件文档此时就是top；main当前无on_navigation白名单。单top guard仍向它注入privileged初始化。main.authorize会拒hub-ui URL的两个自定义命令，但Tauri custom scheme属于Local，core:event等插件命令不经过这个authorize，须单独审ACL/host与初始化来源。当前mount门关闭，尚无正常可用的插件顶层资源，故这是**开放前必须封住的可达条件**，不伪称现默认关闭版本已动态泄漏。需限制顶层导航及特权注入可信origin，不能只依赖frame位置。

资源handler只收到WebView label/URI，所有context目前共享http://hub-ui.localhost origin，URI中的context路径不是浏览器origin边界。即使脚本全部top-only，A与B两个有效context仍没有服务端发起frame归属校验；UUID保密不能替代授权。当前头有CSP sandbox allow-scripts、nosniff/no-store/no-referrer，无显式CORS/CORP设计。不能简单追加CORP same-origin就宣称跨context隔离（两个路径同origin），也不能将opaque sandbox的脚本模块/CORS失败误当功能安全完成。

后续最小补丁审查清单：精确Wry0.53.5来源哈希/许可证与patch.crates-io解析；全部privileged initialization（含显式all_frames插件脚本）、独立raw IPC包装/内建消息接口、invoke-key闭包/错误日志、实际消息source与host；主框架tauri origin与插件资源origin分离；导航/重定向/about:blank/srcdoc/data/blob/子孙frame是否可继承特权；两个有效context的资源读取/脚本加载/CORS与CORP；sandbox不可增权、无Tauri/FS/token/管理权限；MessagePort source/nonce/session/version代际及卸载撤权。均须实际WebView负例，静态guard不算通过。Chrome CreateProcess policy拒绝保持，不能换入口重试。

### 现有测试真实性及下一批最小动态门禁（本批均未执行）

已读ui_manager_real：实际target内安装provider/启动hubd，调用生产UiManager而非伪RPC；改binding各字段、越scope、管理方法、非法Schema、ID重放、GET/POST/编码穿越负例；真实progress [.25,1]+log1；slow pending unmount后失败、旧资源拒绝，新context/nonce在同concurrency1 provider调用成功才证明permit回收；shutdown/管理stop。只验证headless manager，不经过普通renderer（后者故意禁用），不能叫UI按钮或跨frame隔离验收。

raw transport超大测试确用真实TCP，先收两个真实请求ID，再对其中实际pending ID发>512KiB响应，两个pending都offline，另一独立连接仍成功。timeout测试检查收到一次请求、timeout后pending空/EOF/再请求offline。hello测试含major不符/空session/畸形JSON。manager shutdown测试是向生产mounts表插入Notify阻塞task再驱动实际shutdown；验证真实JoinHandle保留与释放，但不是实际OS读卡死或真实mount超时。未覆盖完整1024连续RPC/所有预算边界；不要把这些开发测试描述扩大。

下一批冻结后：python -I -B scripts/cargo.py test -p hub-app --lib ui_ --locked --offline -j1（当前源码预期transport4+manager2，须实际核非零/ignore）；test -p hub-app --test ui_manager_real --locked --offline -j1，先仅构建其必需默认hub/hubd/desktop_provider。相关fmt/Clippy，不全workspace，不desktop。补测优先真实全链超大describe/输出、feedback预算、8在途cancel可用、断线/卸载多pending收束、实际mount/资源IO预算失败保留任务；两有效frame/导航/CORS等仍须后续独立WebView候选与合规执行环境，不用headless替代。

本轮仅静态读取及本报告/日志，无Child、无target构建窗口占用，backend编译窗口未触碰。原插件绑定P2及阶段5/历史核心关闭范围保持；整08未完成，OS/平台/公网与DOCUMENT_UPDATE_PENDING等原欠项不变。

## 阶段7精确Wry补丁与阶段6headless最小独立门禁（2026-11-15）

**源码补丁与headless范围可接收；未发现本批新增确定阻断，iframe必须继续禁用。** 本轮独立10项测试通过（app lib7、真实manager1、script_scope2）；包括Node VM，不包含任何真实WebView/GUI。不能据此关闭浏览器隔离或整Plan08。

### 来源、身份与最小差异

独立逐文件核缓存78文件/801328字节，vendor仅改src/webview2/mod.rs及lib.rs一行，新增webview2/script_scope.rs，其他76文件相同；三许可证逐字节保留。原crate SHA728B7D4C...与旧checksum相符，并实际打开tar逐文件对照缓存（没有解包写入缓存）；与开发原始文件索引也全匹配。实际三文件unified diff等于frozen.patch；patch文件原始字节SHA08F816ED...，未混用LF文本摘要。恢复lock中Wry的registry source/checksum后原字节SHA精确回到407F6A4B...，无其它包版本/锁变更。根仅加vendor workspace exclude和精确0.53.5 patch；cargo tree实际解析vendor Wry0.53.5，Tauri2.8.5，无tracing feature启用。

首轮只读provenance审计命令因Python字符串换行转义错误未执行（SyntaxError: unterminated string literal），修正命令后通过；原失败log保留，没有改源/锁或测试刷过。provenance-retry.log、provenance-content.log记录成功事实。缓存起止78项一致（cache-start.json/cache-end.log）。

全crates .rs/Cargo.toml、vendor全部文件、根lock/profile、合同与补丁文档起止身份见logs/plan08-review-stage7-start.json/end.json，drift.log为空。关键root4FBDC0B6、lock8B19E711、vendor modDD07E758、scopeE5AAFA73、app main12A671FA、scheme89584782；文档8F704AB3、合同F967884C均归于本轮冻结。无desktop exe组合构建；desktop Clippy仅编译检查。

### 静态补丁核查与边界

生产initialization_scripts循环确实调用for_frame(script,for_main_frame_only)，独立window.ipc bootstrap也调用同helper(true)；main-only要求top===window且http:/tauri.localhost或tauri:/localhost精确protocol/host，显式all-frame原字符串不动。不存在把只改循环误当覆盖独立bootstrap的问题。

WebMessageReceived先读浏览器Source及sender当前顶层Source，可信地址且两者相等才取消息；PWSTR均由take_pwstr转入CoTaskMemPWSTR RAII释放。8MiB检查在COM字符串复制成Rust String之后，因此是交付上限，不是阻止平台先分配字符串的内存证明。直接ipc协议在body收集前校验Origin，body累计8MiB后拒绝；Tauri原生on_message仍核invoke-key。内建chrome.webview对象未被移除，不能以window.ipc缺失代替原生权限负例。Source同URL不能证明主frame，Source/Origin不是frameId；当前无特权all-frame脚本，但未来新增必须重新审核。

主窗口on_navigation用trusted_app_origin，明确无user/password/port且可信protocol/host；on_new_window Deny。main_only if块会改变顶层let/const跨脚本可见性及strict directive语义，这不是通用等价Wry修复。当前锁定Tauri通过window属性接线，Clippy/Node通过不证明真实冷启动/事件正常，仍需候选GUI回归。

scheme改每context独立host，旧共享host路径拒绝，解析host UUID而非随机路径当origin。响应CORP same-origin、无ACAO、frame-ancestors可信主站、sandbox allow-scripts及nosniff/no-store。不同URL origin由Rust测试确认，但opaque sandbox配CORP可能阻断合法JS/CSS；两个有效A/B请求的浏览器执行、资源正确加载及跨frame权限仍未证明。handler仍只获WebView label/URI，不具发起frame句柄；A自导航到B时旧port撤销/短暂显示/权限问题仍需真实负例。

### 独立动态结果

所有Cargo通过python -I -B scripts/cargo.py，reviewer-target、target/cargo-home、locked/offline/-j1、dev1/test0/incremental0、默认无hooks；仅Clippy显式desktop feature以检查实际main/vendor接线。空间预检通过（约46.6GiB），Node实际22.14.0，测试home/temp在target。

日志统一docs/plans/reports/logs/plan08-review-stage7-前缀。

| 命令/操作 | 结果 | 后缀 |
|---|---|---|
| --check-space、git及源码起止hash | 通过，无漂移 | space.log/git.log/start.json/end.json/drift.log |
| 独立来源/原crate/许可证/diff/lock核验 | 首命令语法失败；修正后全部通过，缓存未变 | provenance.log/provenance-retry.log/provenance-content.log/cache-end.log |
| build -p hub-cli -p hub-app --bin hub --bin hubd --example desktop_provider --locked --offline -j1 | 通过，默认headless必需产物 | build.log |
| test -p hub-app --lib ui_ --locked --offline -j1 | 7通过/0忽略：transport4+manager2+scheme1 | ui-lib.log |
| test -p hub-app --test ui_manager_real --locked --offline -j1 | 1通过/0忽略，真实hubd/provider | manager-real.log |
| test -p hub-app --test wry_script_scope --locked --offline -j1 | 2通过/0忽略，生产helper Node VM与Rust source白名单 | script-scope.log/node.log |
| fmt -p hub-app -- --check | 通过 | fmt.log |
| clippy -p hub-app --features desktop --lib --bins --tests --locked --offline -j1 -- -D warnings | 通过；依赖Wry保留既有mismatched_lifetime_syntaxes警告1条，不称零警告 | clippy.log |
| tree -p hub-app --features desktop -e features -i tauri / -i wry --locked --offline | 通过，vendor解析及未启用tracing | tauri-features.log/wry-features.log |

raw测试用真实TCP实际pending ID发送超大响应，两pending均失败，另一frame可用；timeout覆盖发送等待期限、pending清空/EOF及不重发；hello major/空session/畸形响应拒绝。shutdown测试Notify受控任务经生产shutdown保留实际JoinHandle，再释放完成，仍非真实OS卡死测试。

真实manager测试经本轮hubd/provider：binding五字段错配拒绝、越scope/管理/Schema/重放拒绝、安全资源路径读取与穿越拒绝，进度[.25,1]及log1，slow pending unmount终结、旧资源/旧binding拒绝；新context/nonce在同provider concurrency1真实成功证明permit回收。unmount ack仍仅cancel，本地closed不是独立daemon permit receipt。manager shutdown成功后管理stop daemon exit0。

Node测试通过#[path]直接编译vendor生产helper生成JS，在真实Node22 VM执行可信main、child/不可信top不运行、显式all-frame保留及尾注释有效；Rust helper负例拒about/srcdoc/blob/data、伪前缀、userinfo、端口和https。它不是独立浏览器窗口、DOM frame、WebMessageReceived或COM动态测试，不将这两项叫WebView隔离E2E。

### 产物与收束

本轮reviewer-target/debug产物SHA256：hub 1DBC88AAEF8BCDD01731804D21781E92A2E041D53FA86F3C671443EA60072371；hubd 4F48C431669EC5AB86E68369A29C325BC090B1D6133AB95B692A741EB19D7F6D；examples/desktop_provider A6B43EC1B32B2BAE356465C42EB3F15583F769A2055B2F8BBA72999D4B67D00D（artifacts.log）。不冒称开发冻结产物字节或历史7AF3候选。

自有fixture target/test-tmp/plan08-native-ui-3cbf7275-8705-40b9-b8a6-db78443bf9d1；hubd23548正常管理stop exit0，终点PID与本fixture路径Child计数0（child.log）。Node测试Child已await完成，无GUI/浏览器、无旧实例/用户数据/系统store操作；无缓存改写/下载/清理/提交。reviewer-target窗口立即释放。

### 仍须真实WebView正反例

保持ui.mount/request unavailable、不广告、frame-src none、无env旁路。合法主窗口冷启动/事件/语言/close-hide及合法iframe JS/CSS/font/image/握手必须先成功；再证两个有效A/B context的fetch/script/module/style/img/嵌套frame/自导航拒绝越权，不能靠全坏通过。子frame、同URL子frame、about/srcdoc/data/blob、顶层恶意导航/重定向/window.open均不得获得internals/key或通过raw chrome.webview/ipc fetch执行自定义管理和core:event。另须MessagePort source/独立channelNonce/代际、旧binding重放、导航/卸载/升级/session撤权、超大并发与正常退出。不得绕已拒Chrome动作；在合规真实执行证据到位前，阶段7仅补丁/headless可接收，整08仍未完成。

## 阶段8个人目录DataProvider/偏好/退出边界独立复验（2026-11-15）

**本批原生目录与偏好范围可接收，无新增确定阻断。** 独立9项测试通过；不是GUI偏好按钮、installable catalog或整Plan08完成。阶段7/iframe未重复验收，公开iframe仍保持禁用。

### 源码和兼容产物身份

logs/plan08-review-stage8-start.json/end.json记录全部crates Rust源/Cargo.toml、根lock/profile/合同。冻结7项保持：data_local64F6047F、provider目录CF402243、app目录A8DC072E、lib27ED5154、contractC21408CB、snapshot4AEE67D8、bridge42D36300；合同FDACFBFC，root/lock沿阶段7（lock8B19E711）。全hash见frozen-identity.log。

终点出现两项新文件：crates/hub-cli/src/ui_sessions/contributions.rs=1FE1DEB9...、crates/hub-plugins/src/source_discovery.rs=69A0D4B5...（drift.log）。已有记录源/依赖未变，两文件未在本批冻结模块入口声明，属并行后续开发；不声称整个工作树冻结、不将新模块计已审/编，不追逐重跑。

按派单复用阶段7已验默认hub/hubd/provider，无无意义重build：hub SHA1DBC88AAEF8BCDD01731804D21781E92A2E041D53FA86F3C671443EA60072371；hubd4F48C431669EC5AB86E68369A29C325BC090B1D6133AB95B692A741EB19D7F6D；desktop_provider A6B43EC1B32B2BAE356465C42EB3F15583F769A2055B2F8BBA72999D4B67D00D，起止相同。插件fixture B6F146C46D507C756EFA3B55D5DD0967485809B61CF5B716246A7F75AE058DCC。新目录生产lib由本轮test重新编译；真实bridge使用现有兼容daemon安装历史RPC及native当前目录数据库实现，不声称旧exe含新目录代码。证据artifacts-start/end.log、fixture.log。

### 静态生产核对

独立desktop_directory_preferences表无安装外键，卸载不删偏好；schema3附加CREATE TABLE IF NOT EXISTS，不变原KV、tool_config、历史表。普通data.set与config仅参数化写其专表，不可覆盖偏好表。set严格patch拒null/未知键/非bool/负数小数/越界/空更新/非法ID及非current。

同SQLite IMMEDIATE事务内current核验→偏好容量核验→COALESCE增量merge→read_view→commit；读取目录失败也不提交半份。当前目录JOIN安装版本、LEFT JOIN偏好，排序pinned DESC/order ASC/toolId；隐藏仍包含，不改变权限。read_view LIMIT10001后若>10000明确报错，不截断伪完整；偏好总COUNT>=10000时禁止新增，已有项仍允许更新。此预算指desktop-directory当前目录与偏好表，原kind=directory完整安装历史格式不改。上限分支已静态审阅，本轮未制造10000/10001条真实边界负载。

directory.get/set-preferences从Operation实际接入，capabilities声明，均即时receipt无operationId/accepted。写成功commit及屏障释放后一次snapshot.changed，get不emit/start。写future中的OwnedRwLockWriteGuard移入spawn_blocking，IPC future撤销不释放真实写任务的屏障；退出通过同transactions锁等待完成。失败原始SQLite错误不回显，旧值保持；结束closing后新写conflict。snapshot用provider索引排序并附preference，visible=false不筛除工具，保留恢复入口与调用权限。

### 独立动态证据

所有Cargo经python -I -B scripts/cargo.py，reviewer-target/target cargo-home、locked/offline/-j1/default无hooks/dev1test0/incremental0；仅必要Clippy开启desktop用于编译检查，无desktop exe组合或GUI。home/temp/cache在target。完整日志目录docs/plans/reports/logs，前缀plan08-review-stage8-。

| 命令/操作 | 结果 | 日志后缀 |
|---|---|---|
| --check-space / git / 起止source与artifact | 通过，核心未漂移；新增后续文件单列 | space.log/git.log/start.json/end.json/drift.log/artifacts-start.log/artifacts-end.log |
| test -p hub-plugins --lib data_local::directory::tests --locked --offline -j1 | 3通过/0忽略 | provider.log |
| test -p hub-app --lib directory --locked --offline -j1 | 1通过/0忽略 | app-directory.log |
| test -p hub-app --test bridge_real real_bridge_queries_manages_invokes_and_closes_without_stopping_daemon --locked --offline -j1 | 1通过/0忽略 | bridge-real.log |
| test -p hub-app --lib cancelling_ipc_cannot_release_write_fence_before_persistence_and_invalidation | 1通过/0忽略 | cancel.log |
| test -p hub-app --lib exit_request_is_only_confirmation_and_failed_owned_exit_restores_writes | 1通过/0忽略 | exit.log |
| test -p hub-app --lib dropping_pending_exit_releases_closing_state_without_killing_tasks | 1通过/0忽略 | drop-exit.log |
| test -p hub-plugins --lib values_survive_reopening_and_newer_schema_is_rejected | 1通过/0忽略 | compat.log |
| fmt -p hub-app -p hub-plugins -- --check | 通过 | fmt.log |
| clippy -p hub-app -p hub-plugins --features hub-app/desktop --lib --bins --tests --locked --offline -j1 -- -D warnings | 通过；Wry既有依赖生命周期写法警告1条，不称零警告 | clippy.log |

provider并发测试实际三个独立SQLite连接经Barrier同时写pinned/visible/order，最终三字段俱在；真实ABORT trigger阻止后续更新，原所有字段保持。持久化测试重开数据库、同ID卸载后重装保留偏好、普通KV冒名写无影响、默认值/置顶排序/非法输入拒绝。schema测试确认user_version3及KV保留；另旧兼容测试重开存储与高版本schema拒绝通过。

native目录测试经真实execute_request生产合同，验证精确receipt、非current/字段负例、一次snapshot.changed、重建bridge后读取相同偏好、无endpoint/daemon、exit-ready后写conflict。真实bridge使用唯一隔离home安装工具和插件，snapshot显示隐藏偏好；隐藏后实际tool.start与invoke仍成功，升级偏好保留，rollback/重启/历史/卸载正常。bridge关闭不停止复用daemon，由测试创建owner同home stop，并有限等待回收。

**IPC取消证据限制：** 现有受控Condvar取消测试实际针对settings.update，共享transactions退出屏障；它证明IPC abort后真实写仍持锁、prepare_exit等待、持久化及一次失效完成。目录写同样把owned fence放进spawn_blocking已静态核实，但没有目录SQLite写被中途取消的专用动态注入，不能将settings测试改名算目录IPC中断实测。后续最小补测是阻住目录真实SQLite提交、abort调用future、确认退出不能提前成功，再释放并核commit/单事件；本轮不改业务或测试。

### 收束与余项

fixture target/test-tmp/08-bridge-59dcd5ef-7156-4800-a657-26a964cb3016，hubd PID16616/重启6280均同home管理stop后被测试回收；终点两PID及本fixture路径Child计数0（child.log），不是kill替代GUI正常退出证据。其余gate无后台Child。reviewer-target窗口立即释放；无用户c04/417x/7AF3、OSstore/用户数据/浏览器、下载清理提交操作。

尚欠10000/10001边界及目录专用中途取消动态负例、实际GUI偏好及迁移交互。原17项installable分类/发现未在本批实现验收，不用已安装目录冒充完整catalog。原iframe/macOS/OS账户/公网与正常GUI退出等Plan08未验范围保持，DOCUMENT_UPDATE_PENDING及历史关闭项不变。

## 前端阶段7桥/阶段8目录/阶段9禁用面板独立复验（2026-11-15）

**现有门禁全部通过，但本轮发现4项确定P2；阶段8目录接线及阶段7桥不能整体关闭。阶段9可信禁用面板在静态/SSR范围可接收。** 桥仍未启用，以下桥问题不伪称已在真实iframe发生；目录问题其中一项在生产controller内存驱动复现，排序问题为实际App路径静态确定。整Plan08未完成。

### 身份/环境及门禁

沿项目React19 SPA、原生CSS tokens、@hub/ui与既有明暗体系评审，已读AGENTS及Refactoring UI审计参考；未引入样式系统或依赖。受policy边界不启动浏览器，本轮无1280/375截图或视觉验收，仅静态结构/状态文案与SSR。

logs/plan08-review-frontend789-start.json/end.json记录源、asset、lock/config/合同，drift.log为空；test目录实际为web/hub/test及web/ui/test，补充全测试/loader身份在test-identity.json、test-drift.log（无变）。JS index-DR9B-Gxo.js=2BD62AB6B750D06640A1E3C5A0704B2A58B4C8F777328522C82F8C9EE8799654；CSS index-CXmgHxtN.css=196216EAE142315484145266DD54691E64CC768BC182B5460FF3F0BF9C01A866。未重build dist。ESLint实际起止90F93DE58BBED9CEDCBCA7F555E8B7C677FF4EC6A28CDA99E37232E8EB0E633C，精确忽略vendor/wry-0.53.5/**，js recommended/no-undef及业务/test/scripts检查未移除；不扩忽略整个vendor。

runtime.log独立确认父node22.14.0/pnpm9.15.5/pnpm exec裸node22.14.0；PATH/temp/cache配置在target，所有命令结束无服务器/浏览器。

| 命令/操作 | 结果 | logs/plan08-review-frontend789-后缀 |
|---|---|---|
| pnpm --filter @hub/desktop-ui test | 81通过/0跳过，含桥11/目录6/面板SSR2及历史回归 | hub.log |
| pnpm --filter @hub/ui test | 11通过/0跳过，SSR/纯函数混合，不是组件浏览器E2E | ui.log |
| pnpm --filter @hub/desktop-ui typecheck | 通过 | types.log |
| pnpm --filter @hub/ui build | 通过，仅tsc --noEmit | ui-types.log |
| pnpm fmt:check / lint | 通过，当前冻结ESLint配置 | fmt.log/lint.log |
| 独立production controller迟到读取负例 | 复现缺陷，两路径均覆盖新snapshot | stale-query-repro.log |
| 独立production桥+真实Node MessageChannel/native字段形状取消负例 | 复现缺陷，cancel未到adapter | cancel-shape-repro.log |
| 独立production桥native revoked→closed:false顺序负例 | 复现缺陷，失败事件被忽略 | close-failure-repro.log |

后三项是内存驱动已确认缺陷，不把进程exit0写为产品通过；未修改任何业务/测试文件。桥驱动复用现有test中真实MessageChannel harness，仅内存提取测试声明前定义并注入真实native事件形状，不重实现桥逻辑。

### P2-1：迟到directory查询仍可覆盖更新snapshot

位置web/hub/src/data/directory-preferences.ts refresh/refreshIfCurrent（约72–109）；App.tsx:438–458生产实例接入。get完成只核session/provider/requestId，不核查询期间revision。set回执旧时虽转query，但query本身再次过期仍apply完整items。

实测两路径：显式refresh未返回时推进snapshot revision；以及write旧回执触发fallback query后又推进revision。随后旧query返回，两次均调用apply旧pinned=false，覆盖较新snapshot。现有测试只在write等待期推进一次revision，fallback get恒立即成功，抓不到第二次更新窗口。影响：新快照/另一工具最新偏好被旧全量items回退，显示/后续动作依据失真。修复需在每次实际get开始捕捉stamp并在apply时校验revision，过期不能套用；无需无限自动轮询。最小回归就是两条deferred get竞态。责任：frontend目录controller。

### P2-2：默认order相同的实际移动按钮无效

位置App.tsx:1022–1063 moveDirectoryTool，及2057附近canMoveUp/Down。当前native默认所有order=0；按钮只按邻项/同pinned组放行，handler交换两个相同order，发两次成功写0，provider排序仍toolId，界面完全不动。不需要异步竞态即可发生于两个默认偏好工具。此为实际App静态路径确定，未冒称GUI点击实测。应保证移动后产生严格改变相对顺序的值（包括相同order/边界与同组重排），以两默认order0工具验证上下移动后provider顺序真正改变。责任：frontend目录排序动作；不能只改按钮disabled掩盖排序缺功能。

### P2-3：桥取消使用伪camelCase反馈，实际native无法登记自身调用

位置ui-contribution-bridge.ts forwardFeedback约487–496、validCall(call.cancel)约660；tauri-provider.ts createUiAdapter.subscribe原样转发。native ui_manager反馈data保持原RPC params，真实ui_transport使用invocation_id；调用ID本身也是原invoke UUID。前端仅从event.data.invocationId建立invocationOwners，而现有桥测试人为使用camelCase且给另一个ID。

独立真实Node MessageChannel向生产桥发tool.invoke，随后提供native形状{invocation_id:CALL_ID,progress:.25}；再以自己的CALL_ID取消，桥返回permission，adapter只收到tool.invoke。不是跨frame取消保护的预期拒绝。需在同步pending登记时把原invoke call.id绑定本context（或正确映射实际协议），取消不必等首反馈，terminal/revoke清除归属；补真实snake_case、反馈前取消与跨frame拒绝回归。当前Host未挂App/native gate关闭，所以此为桥代码启用前P2，不是已运行iframe故障。责任：frontend桥/契约测试。

### P2-4：ui.revoked后忽略ui.closed:false，关闭失败状态丢失

位置ui-contribution-bridge.ts acceptEvent约234–267与closeLocal。native生产watch_context先emit ui.revoked，再关闭任务结束emit ui.closed(false可表示失败并保留context)。桥接受revoked后closeLocal置closed=true，后续acceptEvent最前直接拒绝；unavailable分支实际收不到这一合法后续事件。

独立生产桥顺序输入同session/context/frame、递增seq的revoked→closed:false，第二事件返回false，state仍offline，未显示关闭失败/待清退。现有测试只验证显式dispose rejection，没有该native事件序列。需将端口/RPC关闭与原生终态观察分离，撤权后仍接收同绑定closed并显示失败/重试，但不得重新开放port/RPC；补false/true及旧代事件负例。当前桥未上线，按启用前P2保留。责任：frontend桥状态机。

### 其余已核范围与限制

UiContributionBridge实际核expected独立context origin、WindowProxy source、opaque sandbox、generation、独立随机channel challenge（子消息nonce使用它，不是native binding.nonce），一frame一次port且port-ready前拒RPC。严格消息字段/JSON/input256KiB/message512KiB、普通8在途/cancel10、累计1024、feedback200/256KiB；前端请求窗口实际60/分钟（native60/秒，前端更严，勿误报同预算）。late reply检查closed/pending身份，不复活；safeError不透传原始错误。native binding/session/version及票据仅在可信父侧，不入iframe/URL/storage/notice/log。dispose失败保留Promise可重试，不等于上述native closed事件失败已正确显示。

Host组件有能力门/订阅/迟到mount回收、导航load后撤旧连接，不自动重授权；但未import/挂载App，不能说真实iframe组件已交付。App仅UiContributionList在工具和插件详情展示实际descriptor，title经React文本转义，isolation-pending按钮禁用，无iframe或mount动作。contributionsError unavailable显示读取失败、缺旧字段显示旧服务未知，空descriptor不虚构面板；SSR恶意标题转义和空列表测试通过。native mount/request固定unavailable、不广告与frame-src none未被前端旁路。

目录App支持能力时直接过滤provider排列（不走orderCatalogTools）；catalogPreferencesFromTools虽计算orderedIds，但native实际列表不按其二次排序。隐藏列表有恢复入口、详情仍可调用。旧localStorage仅形成显式迁移预览/确认，确认前先query，按项set且相同偏好跳过，部分失败提示不伪全成功；unknown写只查询不自动重放。没有真实GUI迁移/隐藏按钮验收，且旧query竞态按P2-1开放。当前失败query没有新增自动重试循环。旧capability/demo回退文案不应当native存储已生效。

未新增布局/可访问性结论：沿用tokens/现有Card/Badge/Button，中英文静态文案存在；1280/375、明暗像素、六视图、Host真实导航/MessagePort/CORS/SOP/脚本隔离均未验。无Cargo/服务器/Chrome/WebView/用户c04/417x/7AF3/OSstore/下载清理提交；Node gates及补充MessagePort全部已结束并关闭，无本轮Child遗留。原生阶段7/8已接收限定范围保持；整08仍未完成，四P2交Lead协调前端定向修复。

## 后端阶段9可信panel / 阶段10更新检查独立复验（2026-11-15）

结论：冻结阶段9/10在本轮headless生产路径范围可接收，未发现新增确定功能阻断；不是桌面托盘/按钮、真实iframe、OS安全存储、公网GitHub或整Plan08通过。11项Rust测试均非零、无ignored，另2个真实Python流程通过。包级fmt/Clippy被并行新增plugin_settings模块阻断，不宣称质量门全绿，不替实现者修改新模块。reviewer-target窗口已释放。

### 身份边界

起止全相关源：logs/plan08-review-backend910-source-{start,end}.json；差异：logs/plan08-review-backend910-drift.log。Lead冻结16项全部匹配，root/lock仍4FBDC0B6/8B19E711，updates67380E81、app/libE76F07A8、contractE184C2BA、CLI F351722A、discovery634DDC01、合同6310DD63保持。额外依赖变更：hub-plugins/src/lib.rs从6B567A50到C85CB564，新增plugin_settings.rs（终态E322F16C）。早期库测试/后续bridge构建与质量门有依赖推进，不能称同一全仓冻结；未捕捉每个编译单元读文件的瞬时hash，不追逐重跑。

runtime起止相同，完整记录logs/plan08-review-backend910-runtime-{start,end}.json：
- hub F26105BC15BBCEC710B9E4A65DEA8FB265E3C6E47DA1F6819B950F559EF5CCCF
- hubd 3A63FC26CEDEEB59EEC6A14A20FE672FFBE0CD220959B505BE4D3D622090FA00
- desktop_provider 4B69DAFD8FC416FCAD37A5E00F25606A91F888781CFF3823D83447CA96FD97C6
- external_plugin_fixture BCEB34515BC303405CBED4BB9ABEFCD815C80CCA54B3BCE18071C2541CEBD0FF

后两项是本轮实际构建字节，不冒称开发旧fixture hash。均reviewer-target/debug，default无test-hooks/desktop，dev debug1/test debug0/incremental0，locked/offline/j1，起始46.253GiB。未组合桌面exe或改dist。

### 完整门禁日志

Cargo均经python -I -B scripts/cargo.py；test/build均带--locked --offline -j1。下列日志均位于docs/plans/reports/logs/。

| 命令/操作 | 结果 | 日志 |
|---|---|---|
| --check-space | 通过 | plan08-review-backend910-space.log |
| test -p hub-app --lib updates::tests | 通过3项 | plan08-review-backend910-updates.log |
| test -p hub-app --lib cli_process::tests | 通过2项 | plan08-review-backend910-cli-safety.log |
| test -p hub-plugins --lib source_discovery | 通过1项 | plan08-review-backend910-source-discovery.log |
| test -p hub-cli --lib descriptors | 通过2项 | plan08-review-backend910-descriptors.log |
| build -p hub-cli --bin hub --bin hubd --bin hub_cli_external_plugin_fixture | 通过 | plan08-review-backend910-runtime-build.log |
| build -p hub-app --example desktop_provider | 通过 | plan08-review-backend910-provider-build-final.log |
| test -p hub-app --test bridge_real real_bridge_ -- --nocapture | 通过2项 | plan08-review-backend910-bridge.log |
| test -p hub-app --test ui_manager_real -- --nocapture | 通过1项 | plan08-review-backend910-manager-real.log |
| python -I -B crates/hub-cli/tests/plan08_update_discovery.py --bin D:/HUB/target/reviewer-target/debug/hub.exe | 通过 | plan08-review-backend910-loopback.log |
| python -I -B crates/hub-cli/tests/plan08_ui_plugin_binding.py | 通过 | plan08-review-backend910-plugin.log |
| run -p hub-protocol --example schemas --locked --offline -j1 -- --check | 通过 | plan08-review-backend910-schemas.log |
| python -I -B sdks/python/tools/generate_protocol.py --check | 通过Python/TS一致性 | plan08-review-backend910-generated.log |
| fmt -p hub-app -p hub-cli -p hub-plugins -p hub-protocol -- --check | 失败：新模块格式 | plan08-review-backend910-fmt.log |
| rustfmt --edition 2024 --config skip_children=true --check 冻结清单Rust文件 | 通过，不替代全包fmt | plan08-review-backend910-fmt-frozen.log |
| clippy -p hub-app -p hub-cli -p hub-plugins --lib --bins --tests --locked --offline -j1 -- -D warnings | 失败：新模块两错误 | plan08-review-backend910-clippy.log |
| 本轮9个已记录PID结束核对 | 通过全部absent | plan08-review-backend910-cleanup.log |

失败原文：Diff in crates/hub-plugins/src/plugin_settings.rs:14（日志含绝对路径）；error: item in documentation is missing backticks（169）；error: this argument is passed by value, but not consumed in the function body（224）。属于并行新模块质量门阻断，不是本批冻结功能动态失败；后续该模块冻结再验。

两次review命令错误保留：provider-build.log为error: no example target named desktop_provider in hub-sdk-rust package；provider-build-corrected.log为error: unexpected argument '' found。随后正确包名且无空参数的provider-build-final通过，失败日志未覆盖。cleanup首次PowerShell重定向语法失败，未操作进程；随后正确只读核对落盘。

### 生产覆盖与静态审查

阶段9：两项issuer库测试核current/runtime版本、插件完整运行manifest/source漂移、描述枚举不创建lease。真实插件Child脚本核版本、同版本requires、同字节generation、登记root漂移，descriptor消失且正式停用/启用重载恢复，公开字段精确限owner/owner_version/contribution_id/title。旧socket实际EOF，不以unmount ack冒充排空。真实manager测试通过desktop snapshot断言mountable:false/isolation-pending、不广告ui.mount、公开mount unavailable；内部manager调用清退不当可用iframe。owner再次核对避免拼两代清单。256owner/256panel/64每owner仅静态预算，无负载实测；旧daemon缺省空与contributionsError映射静态已核，无真实旧版daemon联测。

阶段10：实际Operation严格toolId/UUID及额外字段拒绝，renderer不能传source/force。submit登记后独立task持事务写屏障，同ID冲突，IPC取消不撤已接收任务。更新检查经同级受控CLI→configured_source_at→真实Source::list，不安装/恢复journal/start daemon。session针对查询timeout/invalid_response/storage_error走failed，不当安装unknown；不可取消、phase→terminal→snapshot.changed路径已核。真实bridge两个UUID查询恰一个cached=true；installed仍1.0、候选1.1且无1.1目录，升级后缓存清空，再查询current false。

第二项bridge证明无同ID候选unknown/null/null；损坏本轮来源failed、secret不出事件，修好来源仍命中失败缓存；安装目录表不变，无endpoint启动。库测试以生产result gate延迟返回，外部改current后旧结果conflict且不缓存，exit等待任务；不是实际慢网络/OS kill超时实测。cache身份tool/version/artifactHash/完整source，成功含unknown60s/失败15s、4096最旧淘汰。过期用Instant回拨测试，不冒称等待60秒或4097负载；availableCount合同只表示新鲜缓存观察，不是全仓库扫描，外部变更以后续snapshot为准。

loopback真实CLI核fixed ref的tags路径、latest、tarball manifest1.1不把tag v99作版本、build metadata不升级、无同ID为null、限流失败。请求断言无Authorization，anonymous即使fixture环境token存在也跳过；installed/current/journal before-after一致且无1.1目录。这是本机模拟GitHub，非公网/隔离凭据账户验收；CAS下载/保护临时写允许，不是磁盘零写入。

cli_process静态核35s预算、1MiB输出、start_kill+2s wait，未确认退出保留Child到drain，退出超时不假完成；错误固定stage/category/os/sqlite/exit而非原始stderr。两项独立测试验证脱敏及anonymous子环境。未强制注入卡死OS I/O、killwait失败、accepted前IPC撤销或查询网络超时；不能外推全部异常动态通过。main托盘真实事件/snapshot接线已读，最近观察措辞与合同一致，未desktop编译或可视托盘验收。

### 收束与剩余

全部测试/脚本结束。plugin hubd40276正常管理stop退出0，manager37800正常stop；bridge21288/43272日志确认回收。CLI43092/10812/17504/47684/23368全部退出；9个已记录PID只读核对全部absent。loopback shutdown/server_close/thread.join完成，target fixture保留；不对未知PID执行动作。未触c04/7AF3/417x、OSstore、用户数据、公网、浏览器；无源码/锁/合同/矩阵修改、下载、清理、提交。

冻结功能可进入后续组合验收；包级质量门需新插件设置模块冻结后另批闭环，不能称整工作树已验。真实主窗口/托盘、iframe WebView安全正反例、双平台、公网GitHub/隔离凭据及其余Plan08欠项保持。前端四P2仍待专项复验，不被本批关闭；历史7AF3核心/阶段4–8限定通过保持，NB1历史唯一原因未知与DOCUMENT_UPDATE_PENDING不变，整Plan08仍未完成。

## 前端阶段7–9四P2定向独立复验（2026-11-15，04:14:44冻结批）

结论：P2-1、P2-3在代码/生产Node路径关闭；P2-2、P2-4保留，两处残余问题已用生产代码独立复现。原默认order0不能移动、revoked后closed:false被忽略的具体旧缺口已修，但不能将本批全部关闭。Host仍未挂App，安全门关闭；本批没有真实iframe/GUI结论，整08未完成。

### 身份与门禁

已读AGENTS、Refactoring UI及audit/antipattern references。实际React19 SPA、原生CSS变量tokens、自有@hub/ui与暗色主题；未引入Tailwind或设计迁移。本批是状态/排序/桥安全复核，1280/375及视觉均未渲染，遵守既有Chrome拒绝不换入口。

logs/plan08-review-frontend789p2-identity.log记录父/裸node子均v22.14.0、pnpm9.15.5及git状态。source-{start,end}.json涵盖60项相关源码/配置/锁/资产，零漂移；final-identity.log逐项匹配全部9条前端冻结hash。JS index-B4ZpELZZ.js=43E5150E08E433B8433A9BEB329F73B63716DB9A0B69D259522456E3010DE1B7；CSS index-CXmgHxtN.css=196216EAE142315484145266DD54691E64CC768BC182B5460FF3F0BF9C01A866；App2964C858、directory19F53918、bridge59EDE729、eslint90F93DE5。后台其它合同变更不外推本批前端身份。

以下日志均位于docs/plans/reports/logs/，pnpm使用现有target/06-runtime-corepack/v1/pnpm/9.15.5/bin/pnpm.cjs、PATH固定Node22，无安装/构建dist。

| 命令/操作 | 结果 | 日志 |
|---|---|---|
| pnpm --filter @hub/desktop-ui test | 通过93项，0 skipped/cancelled | plan08-review-frontend789p2-hub.log |
| pnpm --filter @hub/ui test | 通过11项，SSR/纯校验，非组件E2E | plan08-review-frontend789p2-ui.log |
| pnpm --filter @hub/desktop-ui typecheck | 通过 | plan08-review-frontend789p2-type.log |
| pnpm fmt:check | 通过 | plan08-review-frontend789p2-fmt.log |
| pnpm lint | 通过 | plan08-review-frontend789p2-lint.log |
| Node内存调用生产planDirectoryMove，provider BINARY顺序对照 | 缺陷复现通过，功能期望失败 | plan08-review-frontend789p2-provider-order-repro.log |
| Node真实MessageChannel生产桥，failBridge清退后切代 | 缺陷复现通过，代际隔离期望失败 | plan08-review-frontend789p2-late-failbridge-repro.log |
| Node双MessageChannel，首反馈前本调用取消/跨桥拒绝/失败后清归属 | 通过 | plan08-review-frontend789p2-cancel-independent-corrected.log |
| 起止60项及冻结9项hash | 通过零漂移 | plan08-review-frontend789p2-final-identity.log |

独立取消probe首次把下一条port消息预先交给invoke等待者，实际cancel先回导致测试driver等待超时，原文probe timeout保留cancel-independent.log；修正内存观察顺序后通过，未修改生产/测试/driver文件，不归因产品失败。全部Node进程已退出，正常probe finally关闭MessagePort与定时器，首个超时probe也按3秒边界关闭自有端口并结束；无服务、Cargo、浏览器、OSstore、用户c04/417x/7AF3操作。

### P2-1：关闭（生产Node范围）

DirectoryPreferenceController.refresh在实际get开始捕捉session/revision/provider，返回时sameStamp与requestId双核；refreshIfCurrent另取queryStarted，既保留原write session/provider限制，又校验get期间revision与当前request。14项directory测试含direct refresh、fallback期间第二revision、session/provider切换、被后续query取代、未知写只query不重放。App.tsx440真实创建controller，getStamp读取snapshotRef/directoryRevisionRef/providerRef，apply更新真实snapshot并递增revision，不是未接App的helper。未见自动轮询/无限恢复；保留UI未验限定。

### P2-2：保留（provider排序仍不一致）

App.tsx1026实际调用planDirectoryMove及persistDirectoryMove，1698按钮分支已接入。原默认0/重复order、上下逆操作、上限10001拒绝、部分写失败即停已有测试通过；失败由controller只读查询、不自动重放，App/i18n提供中英“前序可能已保存/不自动回滚/核对后明确重试”。

残余位置directory-preferences.ts215：同pinned组先用localeCompare重排。实际provider在crates/hub-plugins/src/data_local/directory.rs94使用ORDER BY ... ct.tool_id（默认BINARY），protocol/manifest.rs290–296允许ASCII大小写，不能假设locale排序等于provider排序。

独立生产helper输入合法同组同order0的provider顺序[com.example.A, com.example.a, com.example.b]，将b向上移动一格。期望[A,b,a]；实际plan仅写a→1、A→2，按provider顺序得到[b,a,A]，未选中的A被移到尾。现有测试断言也用localeCompare，掩盖不同排序合同。建议直接保留provider传入的组内顺序，或明确采用同native的字节比较；新增混合大小写/合法标点及相邻单步/逆操作回归。这里是生产helper真实动态复现+native排序源码对照，不声称已通过GUI或重新运行原生数据库。

### P2-3：关闭（生产Node范围）

桥在adapter.request前同步登记pending及invocationOwners(call.id→call.id)，forwardFeedback严格要求真实snake_case data.invocation_id等于event.id且仍在pending；finally清归属，closeLocal清pending/owner。对照ui_manager和FrameClient：原call.id进入request，cancel参数由ui_api转invocation_id；没有另造invoke ID或用camelCase伪反馈。

hub93内桥15项生产类测试含实际Node MessageChannel、首反馈前取消、snake_case反馈、terminal后迟到拒绝、撤权后pending结束。额外独立双MessageChannel：另一桥取消该ID被permission拒；原桥无反馈时取消成功，native invoke rejection后迟到snake_case反馈返回false，再cancel被permission拒；adapter仅收到原invoke和一次本调用cancel，精确ID/params一致。证据是生产桥+fake adapter，不是两个真实WebView frame，也不替代最终原生整链取消竞态验收。

### P2-4：保留（原closed:false修复通过，failBridge迟到续体仍漏代际）

acceptEvent已将本地port关闭与nativeCloseStatus分离，revoked后仍接受同绑定ui.closed:false显示unavailable，可显式dispose重试，closed true到offline；旧generation事件及直接dispose迟到receipt测试通过，port不复活。

残余位置ui-contribution-bridge.ts550–559 failBridge：调用dispose后另挂.then(() => this.setState(...))/.catch(...)，两者均未核isGenerationCurrent；dispose内部的代际保护无法覆盖外层续体。UiContributionHost.tsx221 onState直接setState/setError，也没有第二道代际核对。

独立真实Node MessageChannel发送合法catalog.list后重放同UUID，生产failBridge触发并等待deferred unmount；随后标记旧generation失效，resolve旧unmount成功。捕获到onState({state:offline,current:false})，即旧桥仍通知新页面共用状态回调。期望旧代完成不发任何UI状态变更；实际可覆盖新代错误/连接提示，但没有复活旧port或权限。属于默认关闭Host启用前P2，非当前已启用iframe事故。建议failBridge所有异步续体检查代际，或setState统一禁止旧代回调，并补replay/预算/handshake失败自动清退的成功及失败迟到回归，而非只测直接dispose。

本批没有修改业务/测试/锁/配置/合同/矩阵/前端报告；只追加独立报告和日志。P2-1/3可代码层关闭，P2-2/4残余交实现者修复后定向复验；原生阶段9/10及历史核心限定结论不受影响。真实GUI、WebView、OS/公网/双平台、NB1历史未知、DOCUMENT_UPDATE_PENDING及整Plan08未完成状态保持。

## 后端阶段11插件普通Schema配置独立复验（2026-11-15）

结论：本轮冻结源码的普通插件配置原生生产链可接收，无新增确定阻断；补阶段9/10的受影响包fmt/Clippy通过。不是前端表单、GUI、macOS、凭据或iframe验收，不关闭前端残余P2-2/P2-4，整Plan08仍未完成。reviewer-target短窗口释放。

### 起止身份与环境

独立source-start/end.json共172项相关源码/依赖/schema/generated/合同与root/lock，零漂移。开发冻结158项开始全匹配，结束仅desktop_provider.exe因本轮授权定向构建改变；其它157项（含source/保护产物）保持。所有实际执行runtime构建后起止一致。日志前缀为docs/plans/reports/logs/plan08-review-stage11-，preflight/freeze-start/final-identity/runtime-start/runtime-end/cleanup完整保留。

合同BD5840458D0D11AE13BECECA53EFC5EA0CDA065207E50C53AB7B783CF3E3120D；plugin_settings store094F09EA、daemon settings686D7A02、app settings82F39E84、manifestD5E9E3A9、protocol settings1E2A9A74匹配Lead；root4FBDC0B6/lock8B19E711与vendor冻结保护不变。实际reviewer-target/debug运行字节：
- hub.exe 72B6BE45E69692E833C5D9616F590F9A34373A1914147C08E7C27A552BBCA01F
- hubd.exe C04AD47789CC01C33EF98EE1BE79BFD7C27A7EF4858D032E598172E039056DA2
- hub_cli_external_plugin_fixture.exe 45DC3264A1311AE8B8854EC5884E0B6DB799DBFFEA2755533C91FE2EC2EA0783
- examples/desktop_provider.exe ACC92BB916D6B5119FD369B4FE921D65C3B52008BD4CC538687BAF230C6BB885

Cargo均经python -I -B scripts/cargo.py；CARGO_HOME=target/cargo-home、CARGO_TARGET_DIR=target/reviewer-target、dev debug1/test debug0/incremental0；默认无test-hooks/desktop，locked/offline/-j1。初始空间46.135GiB，测试home/temp均target。未构建桌面exe、不改dist、不重跑全历史门禁。

### 门禁与实际测试数

以下日志均在docs/plans/reports/logs/。test/build均携带--locked --offline -j1；bridge额外-- --exact --nocapture。

| 命令/操作 | 结果 | 日志 |
|---|---|---|
| scripts/cargo.py --check-space及git/source起始核对 | 通过 | plan08-review-stage11-preflight.log |
| test -p hub-plugins --lib plugin_settings::tests | 通过2项 | plan08-review-stage11-store.log |
| test -p hub-protocol --lib plugin_settings_declarations | 通过1项 | plan08-review-stage11-manifest.log |
| test -p hub-protocol --lib legacy_manifest | 通过1项 | plan08-review-stage11-legacy.log |
| test -p hub-core --lib cli_identity_alone_cannot_authorize_management | 通过1项 | plan08-review-stage11-management.log |
| test -p hub-app --lib plugin_settings_disconnect | 通过1项 | plan08-review-stage11-session.log |
| build -p hub-cli --bin hub --bin hubd --bin hub_cli_external_plugin_fixture | 通过 | plan08-review-stage11-build.log |
| build -p hub-app --example desktop_provider | 通过 | plan08-review-stage11-provider.log |
| test -p hub-app --test bridge_real plugin_settings_native_persists_without_hot_applying_and_reloads_actual_child | 通过1项，真实Child/SQLite | plan08-review-stage11-bridge.log |
| run -p hub-protocol --example schemas --locked --offline -j1 -- --check | 通过50 schema | plan08-review-stage11-schemas.log |
| python -I -B sdks/python/tools/generate_protocol.py --check | 通过Python/TS生成一致性 | plan08-review-stage11-generated.log |
| fmt -p hub-app -p hub-cli -p hub-plugins -p hub-core -p hub-protocol -- --check | 通过 | plan08-review-stage11-fmt.log |
| clippy同五包 --lib --bins --tests --locked --offline -j1 -- -D warnings | 通过，默认features，无desktop | plan08-review-stage11-clippy.log |
| 源码/实际runtime起止与归属收束 | 通过上述限定 | plan08-review-stage11-final-identity.log、cleanup.log |

共7项Rust测试，均非零/无ignored；本批没有失败gate。阶段9/10原包级质量阻断由当前新模块冻结后的这次五包检查补齐，但不冒称旧源码那一刻也曾通过，更不把headless Clippy当desktop main组合编译。

### 真实生产链证据

bridge测试经DesktopBridge Operation→bootstrap管理通道→supervisor可信Schema→独立SQLite→真实middleware Child执行。required无值初始valid=false/revision0/stopped；保存denyAll:false后正式启用，真实工具调用completed；保存true回restart-required，旧Child仍completed；正式disable/enable后真实调用failed，get为running-current。不是只改状态字段模拟插件行为。

旧revision与未知字段写失败不改revision；同version包内Schema增加required后get保留旧值并valid/schemaMatches=false/restartRequired=true，旧表单expectedSchema被拒；未声明贡献get拒绝。snapshot只显示{id,title}设置入口；snapshot/events不含denyAll、注入的API_TOKEN_SECRET/do-not-echo，普通KV命名空间无设置值。明确get才返回完整schema/value；终态仅元数据。

真实Python Child在本轮target fixture持SQLite BEGIN IMMEDIATE锁，ready文件为真实持锁屏障；native接受set后撤销IPC等待任务，app.exit等待150ms仍未结束、无completed。释放锁后exit-ready，Python正常wait成功；新bridge重读revision3及保存值，唯一completed。不是sleep假装写入，也不是mock数据库。仅覆盖有界SQLite写锁场景，不是OS永久卡死或管理20s/native25s超时动态注入。

store两项实际SQLite双连接/重开证明revision CAS、旧修订拒写、整体替换/未知嵌套字段及required/类型/范围拒绝、命名空间隔离、Schema变化保留旧值及Debug脱敏。Schema负例覆盖writeOnly/readOnly/password/x-hub-sensitive、外部ref、开放object、无效array items、type并集/anyOf，64KiB超值拒绝。manifest测试覆盖声明严格字段/重复/路径/标题/33贡献负例；旧golden及显式空settings省略兼容通过，不重复未变CAS签名链。

core拒权测试运行实际serve_peer内存连接，对仅自称com.hub.cli无bootstrap管理身份的settings get/set等管理方法拒绝，无副作用；不是新的真实TCP恶意tool测试。session测试明确offline/timeout/invalid_response/storage_error终态unknown，invalid_input/permission为failed，set不可cancel；这是生产Session类型状态回归，不是全部网络异常真实注入。

### 静态边界与未动态覆盖

settings_owner从DB登记root/version校验磁盘清单，running时再比实际process.package_root和完整process.manifest；不会用同version改requires冒充已运行身份。启动load_launch及external_host均安全读取包内Schema/检查保存值，真实握手和扩展注册成功后才记录实际启动schema/value/version；保存不热改现有Child，下一次正常启动（含既有崩溃恢复）才读取。旧无settings插件显式env_remove HUB_PLUGIN_SETTINGS，声明插件仅对本次Child注入JSON，不修改进程全局环境；该env_remove本轮仅静态核，不声称真实污染父环境负例已跑。

Schema封闭object/单type/无ref组合、白名单、深16/2048节点/64KiB有实际验证入口，未做16/2048精确边界负载。set单value序列化UTF-8 16KiB在app与daemon均限；daemon在保存前合并所有贡献值核总16KiB，launch及external_host再次核总预算；没有只核单项而漏总量。16KiB单项/组合精确临界负载未动态执行。SettingsStore的64KiB是内部值上限，公开生产路径另有更严16KiB，不能混作矛盾。

独立SQLite IMMEDIATE内读取revision后整体保存version/schema/value/revision；expectedSchema完整等值与ownerVersion在可信生产入口检查，不暗填default/合并/丢旧值。磁盘读取到提交之间不承诺跨进程文件系统原子性，合同已明确下次get复核。ordinary config不是secret store，自由字符串无法阻止用户误填凭据；前端普通设置提示/表单内存与不落localStorage尚需其阶段验证，不由本后端证明。

管理能力只在Windows受支持路径广告，snapshot按daemon management_capabilities添加settings get/set；旧daemon缺字段不猜支持。app set对回执ID/contribution/version/revision+1及applyState类型核对，不合法回执unknown需get；rpc -32603映storage_error，未知结果无自动重放。原值不在公开台账/错误中，协议写入/get类型不derive值Debug。daemon主循环await实际spawn_blocking提交，即使RPC接收者断开也不抛弃任务。外部插件自己打印普通配置并不属于宿主主动日志脱敏证明，本轮fixture未这样做。

### 收束与剩余

本轮hubd PID47224通过正常hub stop退出，测试等待确认，独立Get-Process核对absent。SQLite锁Child执行wait成功且15秒自有watchdog有界，测试不输出其PID，未编造PID截图。真实provider/plugin由正常daemon停止收束；Rust/构建/schema/Clippy会话均结束，无本轮Child残留证据。fixture保留target/test-tmp/plugin-settings-real-dbc62cda-a476-4c3c-866d-276c255286ff，未清旧资源、未动用户c04/417x/7AF3/系统store/凭据/自启，无下载/提交/发布。

本批限定可接收，阶段9/10质量门补齐；真实GUI表单/按钮、跨平台、公网/隔离凭据、iframe等缺项保持，前端P2-2/P2-4待独立修复，历史NB1未知与DOCUMENT_UPDATE_PENDING不变。整08仍不能称完成。

## 前端P2-2/P2-4残余定向收口（2026-11-15，04:47:17冻结批）

结论：P2-2、P2-4在冻结代码与生产Node路径范围关闭，未发现新阻断。先前已关闭P2-1/3保持；本结论不表示Host已挂App、真实iframe/GUI已验或整08完成。

身份：logs/plan08-review-p2-final-source-{start,end}.json共60项相关源码/资产/config/lock，零漂移；final-identity（实际文件名plan08-review-p2-final-identity.log）匹配冻结全部7项。directory04CFA34F、bridge9589CBD1、Host16FD0E5D；JS index-CpTgWD_F.js=9A9A362144CD466DFDDE24551DFB61BDCE2E2C36797D3DA3368DC38BEAFCCEE5；CSS index-CXmgHxtN.css=196216EAE142315484145266DD54691E64CC768BC182B5460FF3F0BF9C01A866。preflight记录Node父/裸node子均22.14.0、pnpm9.15.5及git状态。沿用已读AGENTS/Refactoring UI与项目React/CSS tokens/@hub/ui要求；本批不做视觉调整或渲染判断。

### 完整门禁

日志均在docs/plans/reports/logs/。pnpm由target内既有9.15.5的pnpm.cjs经Node22执行，未下载/安装或重建dist。

| 命令/操作 | 结果 | 日志 |
|---|---|---|
| pnpm --filter @hub/desktop-ui test | 通过97项，0 fail/skipped/cancelled | plan08-review-p2-final-hub.log |
| pnpm --filter @hub/desktop-ui typecheck | 通过 | plan08-review-p2-final-type.log |
| pnpm fmt:check | 通过 | plan08-review-p2-final-fmt.log |
| pnpm lint | 通过 | plan08-review-p2-final-lint.log |
| Node内存直接调用生产目录plan/persist/controller，按ASCII BINARY provider序核对 | 通过 | plan08-review-p2-final-move.log |
| Node真实MessageChannel调用生产桥，重放触发自动fail清退三结果与当前代重试 | 通过 | plan08-review-p2-final-cleanup.log |
| 60项起止、冻结7项核对 | 通过零漂移 | plan08-review-p2-final-identity.log |

没有失败门禁；Node仅有既有experimental-loader提示，非产品错误。不重复未变ui11、native或面板SSR专项。

### P2-2关闭

planDirectoryMove现在仅filter当前pinned组，保持输入provider组序，不再localeCompare二次排序。App仍在moveDirectoryTool真实调用planDirectoryMove/persistDirectoryMove；按归一0..N-1产生只含差异的patch，跨pinned目标/边界返回空。既有10000预算和失败不原子回滚语义保持。

复用原独立反例：默认order0 [com.example.A,com.example.a,com.example.b]，b上移实际得到[A,b,a]，A不移尾；下移逆操作恢复原序。另合法标点[a-b,a.b,ab]同样单步/逆操作通过。预期按ASCII词典序（这些合法ASCII ID对应SQLite默认BINARY）和实际输入provider数组推导，没有使用共错localeCompare。独立不同pinned组夹具验证只改目标组、另一组值/顺序不变，边界不写。使用生产controller/persist的三步计划，第二写抛unknown时只发两写并恰一次get，第三写不发；没有自动重放。App仍提供已核中英“前序可能保存/不会自动回滚/核对后明确重试”说明。

此为真实生产helper执行和native排序规则源码对照，不是本轮SQLite provider进程或真实按钮实测。

### P2-4关闭

failBridge不再自行挂无guard的setState续体；统一publishState先检查isGenerationCurrent。dispose通过Promise.resolve().then封装adapter.unmount，同步throw也进入统一失败路径；当前代失败保留unavailable/可重试，旧代完成不发布。Host实际将createGenerationGuardedStatePublisher用于onState，第二道代际保护已接组件，非仅导出未使用helper。

独立复用上轮MessageChannel反例：正常catalog.list后重复UUID触发生产failBridge→自动dispose→generation失效→迟到成功/Promise reject/同步throw三路。每路均断言没有current:false的onState通知、只有一次unmount；旧port再发送新UUID不会新增adapter.request，不复活权限。观察来自生产UiContributionBridge及既有真实Node MessageChannel harness，仅内存追加独立断言，未改测试/driver源码。

另当前generation实际输入revoked→closed:false仍显示unavailable，显式cleanup成功到offline；hub97同时覆盖当前自动cleanup success/error、Host publisher代际及既有closed true路径，不只直接dispose happy path。Node与fake adapter不能证明真实WebView导航/iframe隔离，Host仍未App挂载、安全门仍关闭。

### 收束与后续范围

所有gate进程与内存probe已结束，每个probe finally关闭自有MessagePort/清除定时器，无挂起server/Child。仅独立报告/日志写入，测试TEMP/cache指定target；无业务/测试/驱动/合同/锁/配置/矩阵修改，无Cargo/GUI/浏览器或Chrome拒绝绕行，不触用户c04/7AF3/417x/用户数据/OSstore，无下载/清理/提交。

前端789原四P2现全部在各自代码/Node范围闭环；最终真实GUI/iframe/跨平台/公网与OS等仍待验。原生阶段11与历史核心限定结论保持，NB1历史未知、DOCUMENT_UPDATE_PENDING与整08未完成状态保持。

## 后端阶段12受管Windows CPU / unknown视图与mac资源静态复验（2026-11-15）

结论：Windows受管Child/Job CPU及未知值映射在本轮动态范围可接收，无新增确定阻断。memoryBytes与OS创建时间仍未实现安全适配器，均明确null；mac安全资源只有源码/依赖API静态评审，未Mac类型检查或运行。因此不能将本批称完整CPU/内存监控或整Plan08完成。reviewer-target窗口释放。

### 起止身份

日志均位于docs/plans/reports/logs/，前缀plan08-review-stage12-。source-start/end.json覆盖228项相关源码/依赖/schema/generated/vendor源码与root/lock/合同，零漂移。冻结164项开始全匹配，结束仅授权定向重建desktop_provider.exe字节改变，其余163项（包括保护产物）匹配；实际执行runtime构建后起止全一致。final-identity.log与cleanup.log保留核对。

合同43408062BBC2F14E14438B8E3631CCDE098ABA116A41F52B6154ECC6EBAAAAB5；metrics C59AED3E/runtime8F321C03/ui_resource030B4F5E/mac20486669/app resourcesEA8AA10C匹配冻结；root4FBDC0B6，lock06F0081D。独立lock-proof.log在内存中只移除hub-plugins依赖列表的rustix一行，恢复旧锁精确SHA8B19E71175C78F4CDC0086CFF1B4C6FFDD1138FD86CDA881CDB0466E96544B8F，证明没有其它包/版本变化，不靠开发日志推定。rustix已锁1.1.6/checksum e5e76742e5294153d4dde1207dbec5bdd81eef6fabdc0d2118babadabfd858aa；mac-only直接fs依赖。所读cache的at.rs/abs.rs/Cargo.toml起止hash一致，vendor相关源码/冻结保护未改。

实际reviewer-target/debug运行hash：hub675B43F624DB356D8E339B0DAB9EE11601A2B6FC8A502D015D1A2DAD89B30896；hubd893A28DE51CCE79533E0A965BD41990ED54CE1C8975D7C909A63E03D803875AD；plugin fixtureDE008B3A7565D2843B8F533DD035F59D3DA13E84B889A7906C6D5AD556C5CBC4；provider6DAAE5F95D0287B6D94696DC33DC469061848C8BD8DBDCF1B27B15260B03FCD1。全为本轮实际字节，不将重建provider说成开发旧hash。

### 门禁

Cargo经python -I -B scripts/cargo.py，CARGO_HOME=target/cargo-home、TARGET=target/reviewer-target，dev debug1/test debug0/incremental0；test/build locked/offline/-j1/default无hooks。空间预检通过约46GiB，所有home/temp/cache在target。只有最后Clippy显式hub-app/desktop作类型检查，没有桌面exe组合或GUI启动。

| 命令/操作 | 结果 | 完整日志 |
|---|---|---|
| scripts/cargo.py --check-space及git/target/起始hash | 通过 | plan08-review-stage12-preflight.log |
| test -p hub-plugins --lib process_metrics::tests | 通过3入口 | plan08-review-stage12-metrics.log |
| test -p hub-plugins --lib ui_resource::tests | 通过3项Windows/路径测试 | plan08-review-stage12-resources.log |
| test -p hub-protocol --lib status_compatibility | 通过1项 | plan08-review-stage12-compatibility.log |
| test -p hub-app --lib resources::tests | 通过1项 | plan08-review-stage12-view.log |
| build -p hub-cli --bin hub --bin hubd --bin hub_cli_external_plugin_fixture | 通过 | plan08-review-stage12-build.log |
| build -p hub-app --example desktop_provider | 通过 | plan08-review-stage12-provider.log |
| test -p hub-app --test bridge_real real_bridge_queries_manages_invokes_and_closes_without_stopping_daemon -- --exact --nocapture | 通过1项 | plan08-review-stage12-bridge.log |
| run -p hub-protocol --example schemas --locked --offline -j1 -- --check | 通过52 schema | plan08-review-stage12-schemas.log |
| python -I -B sdks/python/tools/generate_protocol.py --check | 通过Python/TS生成一致性 | plan08-review-stage12-generated.log |
| fmt -p hub-app -p hub-cli -p hub-plugins -p hub-protocol -- --check | 通过 | plan08-review-stage12-fmt.log |
| clippy同四包 --features hub-app/desktop --lib --bins --tests --locked --offline -j1 -- -D warnings | 通过，既有Wry依赖warning1 | plan08-review-stage12-clippy.log |
| 旧锁精确SHA内存重建、rustix签名静态阅读 | 通过限定静态核对 | plan08-review-stage12-lock-proof.log、mac-static.log |
| 起止hash及自有PID核对 | 通过上述provider重建限定 | plan08-review-stage12-final-identity.log、cleanup.log |

共9个Rust测试入口，无ignored。metrics3中owned_cpu_child_fixture在父测试是无操作入口，只有自持Child环境才执行4秒CPU loop；另两项分别是计数算术及真实Job，不能表述成3个独立真实CPU实测。Clippy原文warning: wry (lib) generated 1 warning（mismatched_lifetime_syntaxes），不是零警告，不是本批新增失败。

### Windows实证与生产审查

真实metrics测试把自己的Child原句柄加入kill-on-close Job，首样本cpuTime存在/cpuPercent null，紧接读取命中1Hz缓存且仍核活性；1.1秒后实际CPU累计增长、percent>0。不同Child拒runtime-identity-mismatch，Child终止wait后unknown且CPU字段null。150%来自observe的2秒墙钟/3秒CPU算术注入，证明单核100%不除核/不截断，不是本轮真实多核负载达到150%。计数回退重新warming-up而非负值；runtime UUID新建不复用。

bridge实际start后资源ownerVersion1.0/PID46560/UUID e2f74a3b-194d-489e-bb9a-a63efad42cc7，对同代际二次snapshot有真实cpuTimeMs31、cpuPercent0.0；该工具间隔空闲0%是有效样本，不冒称忙CPU测试。memoryBytes/osStartedAtMs均null；spawnObservedAtMs仅宿主观察，不作OS创建证。真实升级后当前安装1.1但旧进程仍1.0时resources为runtime-version-mismatch、CPU null，不把旧运行资源套到新版本；未start前not-managed。主桥原安装/调用/退出/版本生命周期断言仍通过。

生产ProcessMeter在ChildRecord创建时固定实际spawn清单版本、独立UUID、PID及Windows原raw handle。resource_status只遍历已持有children与对应Job，不OpenProcess任意PID、不扫描用户进程、不调用start；采样前后try_wait核活性，缓存返回前也核活性。CPU为Job累计user+kernel（含该Job已退出后代）之和，单调Instant差计算percent。status采样最多128，超预算truncated；缺样视图sampling-limit unknown，真实0保留。128/129负载未动态刷测；attached not-managed与mac CPU unavailable主要为静态路径/视图测试，不当本轮真实attached/mac进程实测。

只已认证管理status新增资源结果，无renderer任意PID参数接口；旧status缺resource_status维持兼容，app映daemon-unsupported。settings.resourceMonitoring注明minimumIntervalMs1000/maxSamples128/single-core/windows-job、memorySupported=false/osStartTimeSupported=false。当前supported表示该daemon资源字段可用，不代表RSS或Mac CPU实现。snapshot读取无暗启动。

Windows ui_resource3项实际核编码穿越/ADS/设备名等拒绝、安全逐级handle读取/MIME/长度、usize::MAX预算拒绝、持父目录句柄拒替换、junction不可跨到其它本轮包。只操作本轮target夹具；不外推真实WebView的CORS/CORP/sandbox隔离。

### macOS严格静态边界

本机rustup target list --installed仅x86_64-pc-windows-msvc。本轮没有可用Mac执行/类型检查证据、没有调用远程runner或下载target，不能据此断言其它Mac设备不存在。Windows desktop Clippy与rustfmt均不验证cfg(target_os=macos)下的类型/系统调用运行。

已读缓存rustix1.1.6实际open/openat签名：path::Arg、Fd:AsFd、返回OwnedFd及std/fs特性；当前&File/OsStr、OwnedFd→File和unix MetadataExt使用未发现确定类型不匹配，但仍须Mac编译确认。mac实现从/逐级openat，NOFOLLOW/CLOEXEC/NONBLOCK与目录DIRECTORY，root8192字节/64层及relative16层，上层decode限制2048字节/穿越等，入口预算<=2MiB避免limit+1溢出。保留祖先File FD，最终仅普通文件；两次有界读、len/mtime/ctime纳秒stamp对比，重开全路径链比dev/inode与末端stamp。能检测所观察变化，不能称同用户写入被强制冻结、绝对原子或抵御任意ABA；合同也按变化检测描述。

两个mac专用symlink/祖先替换测试源码存在但本轮未运行。合法资源、符号链接/FIFO/目录替换/并发改写、大小/时间戳/FD归属实际mac行为、CPU与内存适配、窗口及UI隔离仍必须Mac runner实测。未用Windows通过替代这些项。

### 收束与剩余

bridge自有hubd48288/重启43848与provider46560已退出，独立PID核对absent；metrics自己的Child/other Child通过start_kill+wait有限回收，Job随测试释放。metrics未nocapture输出PID，不能伪造其PID清单；有限等待源逻辑与测试通过作为收束证据。真实bridge管理stop/生命周期收束保持，fixture保留target。全部Cargo/test/Clippy会话结束，不处理未知PID/用户c04/417x/7AF3/系统store，无下载清理提交、无源码/锁/合同/矩阵/前端修改。

Windows受管CPU与诚实unknown边界可接收；真实RSS、OS开始时间以及Mac类型/运行不具备完成证据，完整资源监控未完成。前端已闭四P2与历史原生限定通过保持，NB1历史未知、DOCUMENT_UPDATE_PENDING、真实GUI/iframe/公网/双平台及整08未完成状态保持。

## 原Plan08剩余开发对账（2026-11-15，阶段1–12之后，只读）

整08仍未完成。A=代码缺口，B=已有但未接页面/禁用/未组合，C=真实环境待验，D=选型差异。历史7AF3 Windows核心条件接收及阶段1–12限定结论保持，不能合并成当前完整桌面成品。

### 范围与身份

依据docs/plans/08-desktop-ui.md全文、08-completion.md、architecture.md、ui-plugins.md与本独立报告最新关闭记录。完整只读证据：logs/plan08-review-remaining-{read,git,routing,features,detail,final-read,scope}.log；起止source/doc SHA为start/end.json，差异drift.log。当前React/TypeScript/Vite、自有@hub/ui、CSS tokens/明暗保持；已读本地设计约定，无视觉改动。

读取期间main.rs、language_api.rs、snapshot.rs、web/hub/src/data/model.ts、tauri-provider.ts有并行变化，故本次不是冻结快照；只按读时mod/route说明，不声称新代码编译通过。初次PowerShell花括号路径解析失败未执行写入；后改显式路径。一次搜索不存在的desktop-provider.ts返回os error 2，后按实际tauri-provider.ts核实；不把搜索错误算功能缺失。

### 原18范围逐项

| 原范围 | 当前事实、最小剩余与归类 |
|---|---|
| 01 进程分离/关窗调用 | 启动/复用已有历史证据，main CloseRequested隐藏窗口。C：原验收关窗后CLI真实A→B，不是直调B，不能用cleanup强杀替代。 |
| 02 托盘/退出询问 | main quit调用AppRequestExit，App监听app.exit-requested及app.exit；owned/reused屏障已验。B/C：新桌面组合与真实恢复/三选一正常退出。读时TrayText新双语已入main，不再写“只有中文”，但未独立编译验证。 |
| 03 自启 | native provider与前端显式query/set已有；C：隔离账户Windows Run/mac LaunchAgent登录实测，不操作当前账户。 |
| 04 typed命令/事件 | 三入口/真实管理/失效事件已有分阶段证据；B/C：新模块同候选整合回归，不重造桥。 |
| 05 iframe | B：发行/撤销、manager/transport/scheme/Wry补丁/父MessagePort已有；Host未入App，仅List禁用描述，mount/request unavailable、frame-src none。A/B/C：完成Host与安全整合、真实WebView合法与攻击负例后才可启用，不能写成纯测试欠项。 |
| 06 共享组件 | Field/DataTable/LogViewer/SchemaForm及明暗已实际使用；D：自有@hub/ui非shadcn。C：ui11为SSR/纯校验，不等于组件交互E2E。 |
| 07 全文案双语 | 前端资源切换已有；B：新settings.set-language/TrayText正在接入，App尚未调用该新操作，需页面与托盘语言一致。C：全六视图/错误/系统交互查漏。 |
| 08 已装/可装工具库 | 已装分类/搜索/偏好已有。A：snapshot仍仅遍历DataProvider current安装行，无真实可安装来源目录；B提供受控来源/目录，F接卡片安装，demo available不能算。 |
| 09 启动/打开目录 | App约2394–2450实际构造tool.start/tool.open-folder并绑按钮，native已验。B/C：当前组合GUI验收，不再列作前端未写。 |
| 10 详情/历史/Schema/依赖/配置 | App已展示历史/能力Schema/依赖并用SchemaForm试调。A：工具配置无对应生产字段或页面段；按已有配置合同补适用展示/明确无配置，不新增任意文件编辑器、不拿插件配置冒充。 |
| 11 local/GitHub安装 | 生产链与本地GUI历史已有；C：两平台全新只GUI真实GitHub完整链，loopback非公网，未验不等于未写。 |
| 12 监控 | 原文连接工具/调用/caller/target/耗时/结果/取消/日志已有。B：已验Windows Job CPU尚未进入前端model/监控。A：RSS/OS创建时间适配未实现、Mac CPUunknown；属于当前资源扩展未完，不伪称原08逐字CPU/RSS硬条款。 |
| 13 插件与贡献设置 | 启停已有，阶段11普通配置原生完整链已验。B：model/contract/tauri-provider正在补get/set，但App PluginsPage仍pluginSettingsUnavailable，无get/SchemaForm/set/冲突重查/restartRequired流程，F依赖现合同补页面。 |
| 14 存储路径/占用/GC | 路径和GC已有：App storage.gc→lib StorageGc→CLI store gc。A：snapshot不提供storageUsedBytes，需真实有界占用统计/语义；C：GUI GC与占用变化专项，不能把GC本身写成缺失。 |
| 15 token/日志级别 | 安全凭据前后端与settings.update已有；C：隔离OS安全存储/真实GitHub及GUI，普通插件设置不是secret store。 |
| 16 语言/Server入口 | 页面语言与Server入口已有；Server功能属于plan11，不纳入08开发；托盘联动见07。 |
| 17 DataProvider权威 | native偏好及App controller/planDirectoryMove/persistDirectoryMove已接，四P2 Node范围关闭。A：可安装来源/完整目录继续由provider提供，不在前端重造权限排序；C：当前GUI待验。 |
| 18 升级提示 | App tool.check-update、三值状态/卡片与native托盘事件已有；B/C：同候选卡片/托盘实测，不再列更新检查未实现。 |

非panel menu/tool_action：manifest.rs接受两kind，但ui_sessions.rs约557行选择kind==panel，App仅List，无完整菜单/工具动作发行与调用入口。A：B补可信描述/权限/路由，F补宿主入口。这是已记录贡献体系补齐项；原08未逐字枚举这两个kind，不能造第六条原验收。

### 5验收与交付物

| 原验收 | 尚欠 |
|---|---|
| 两平台全新GUI GitHub安装/试调/历史日志/升级/回滚/卸载 | C为主，A/B完成后同身份candidate；7AF3本地历史非当前新源码/公网/macOS。 |
| 关窗后CLI跨工具成功 | C：明确真实A→B、正确home及窗口已隐藏，不新增Server。 |
| 示例面板显示且未授权接口拒绝 | A/B/C：当前门关闭，功能未交付，不能只写“待测”。 |
| 组件级测试与关键E2E | 测试资产已有；补真实组件交互/关键GUI链，SSR/MessageChannel Node不能改名浏览器E2E。 |
| 中英文无漏译 | B/C：新native语言联动和全页真实检查，不能只数i18n key。 |

hub-app、web/ui、web/hub三交付目录存在但不等于完整桌面完成；docs/ui-plugins.md已交声明/接口与阶段边界，最终需统一历史段落和现支持状态，不能让“父桥未接/其它平台failclosed/贡献设置后续”等旧段覆盖后续事实。四份policy拒绝文档不代写，DOCUMENT_UPDATE_PENDING保持。

### A/B、C、D与矩阵差异

A/B最小开发：B补可安装来源目录、真实存储占用、适用工具配置；F接目录/插件设置/资源/托盘语言；B/F完成Host可用整合与非panel贡献。真实RSS/Mac CPU/OS创建时间若继续交完整资源扩展须B补适配，null只表示未知。启动/打开目录/GC/更新/退出已有接线，不重复分派重做。

C纯环境：Mac编译运行、两平台GUI/GitHub、隔离CredentialManager/Keychain/开机项、托盘正常退出恢复、关窗A→B、真实WebView。仅知本机installed target为Windows，不断言其它Mac runner不存在。Chrome既有policy拒绝不能换入口重试，需合规可用执行条件。NB1历史唯一原因未知继续保留。

D：原08明确shadcn/ui，architecture第68行另列TanStack Query；现自有组件/状态系统是已记录差异，不假称已采用，也不要求为库名迁移。CPU/RSS/OS时间、完整负载、WCAG未作为原08逐项硬验收，不用它们替代原五条，不扩到01–07/09–15。Server仅入口、安装包/自更新除外；MIT/DCC已有决定不重问。

唯一矩阵顶部部分F待接（自启/凭据/启动/目录）落后于实际App；阶段12尾部独立待验落后于本报告已接收限定结论。请矩阵owner据证据修订，本轮未改主矩阵。

### 最短4批次

1. 完成普通桌面剩余：provider可安装目录/来源、占用、详情配置；F接插件配置/资源/托盘语言，冻结合同/源码/资产。
2. 完成自定义贡献：Host与panel/menu/tool_action整合；具备合规真实WebView执行条件后跑合法资源和隔离攻击负例，安全条件满足才启用。
3. 固化唯一只读candidate及source/lock/assets/profile/三exe；Windows全新GUI、双语、托盘退出、关窗A→B与关键E2E集中闭环，不覆盖7AF3或用户c04。
4. Mac及隔离OS/公网GitHub补齐原五验收；交付文档/唯一矩阵逐项真实终态。环境未获证据则明确未完成/条件范围，不用headless绿门禁宣称整08完成。

本轮静态完成，不新增动态通过。无Cargo/GUI/浏览器/测试Child，不占编译窗口；仅独立报告/日志写入，无业务/锁/合同/矩阵/前端/旧快照修改，无用户数据/OSstore/下载清理提交。

## 阶段13语言持久化与native托盘双语独立复验（2026-11-15）

结论：本轮生产语言API/专用文件持久化、托盘双语文本和native接线在定向headless/类型检查范围可接收，未发现新增确定阻断。不是OS托盘显示或真实GUI验收；前端尚未将新语言API接入当前App，整08未完成。reviewer-target窗口已释放。

### 身份与门禁

logs/plan08-review-stage13-source-start/end.json共238记录零漂移，开发167项冻结参考核对无不匹配。覆盖相关app/CLI/core/plugins/protocol源、root/lock、冻结依赖及保护产物，未重建hub/hubd/provider或desktop exe。desktop_language08EDCCE9、language_apiF2AB6124、tray_text12CF03DD、main5DD4FB02、合同D0783C90与派单一致；root4FBDC0B6/lock06F0081D保持。完整摘要final-identity.log，源阅读和git见static.log。

| 命令/操作 | 结果 | docs/plans/reports/logs下完整日志 |
|---|---|---|
| python -I -B scripts/cargo.py --check-space | 通过，约46GiB，阈值4GiB | plan08-review-stage13-space.log |
| scripts/cargo.py test -p hub-app --lib language --locked --offline -j1 | 2过，0 ignored，37 filtered | plan08-review-stage13-language.log |
| rustc --edition=2024 --test target/test-tmp/plan08-native-tray-tests.rs及生成exe --nocapture | 2过，0 filtered/ignored | plan08-review-stage13-harness.log |
| scripts/cargo.py fmt -p hub-app -- --check | 通过 | plan08-review-stage13-fmt.log |
| scripts/cargo.py clippy -p hub-app --features desktop --lib --bins --tests --locked --offline -j1 -- -D warnings | 通过，既有Wry依赖warning1 | plan08-review-stage13-clippy.log |
| 源/冻结保护产物起止hash | 238记录零漂移，参考集合匹配 | plan08-review-stage13-final-identity.log |

Cargo使用reviewer-target/cargo-home、dev debug1/test debug0/incremental0；测试默认features无hooks，只有Clippy显式desktop以核main菜单调用类型。TEMP/TMP与测试home在target。不下载、不组合dist。依赖原文warning: wry (lib) generated 1 warning，mismatched_lifetime_syntaxes；不是本批失败或零警告。早期读取日志用Windows通配路径rg报os error 123，未涉及gate，后用实际文件读证据，不据该错误判实现失败。

harness源码仅以绝对#[path]导入真实desktop_language.rs和tray_text.rs，未复制模拟实现；设置CARGO_MANIFEST_DIR=D:/HUB/crates/hub-app确保生产测试home落target。其2项包含一次重复的持久化测试及托盘文本测试，因此总4个测试入口不冒称4个独立行为测试。harness SHA15DD4F8226A04082B72BF3D49536AD3FDD92264293B6D96F772F37A17145714D；本轮exe target/test-tmp/plan08-review-stage13-tray-tests.exe SHA A6A686BBCD9360E065324E4659BE8363CD3133D90E26F63C54BDBF8446786B35；实际lib测试hub_app-5986044d6c5d16d9.exe SHA F10346657354119B61DF90826B499319EE27A0FEAB05CCC12D41A3D9C64E0549。

### 生产路径与实际覆盖

contract.rs deny_unknown_fields与SettingsSetLanguage仅language:String，lib即时路由set_language，不走accepted/UUID台账。只允许精确zh/en；测试实际拒en-US/null/额外path；operationId作为额外字段被同生产解码拒绝是静态确认，未单独注入测试。成功返回language-updated/restartRequired:false，持久值为当前home/desktop-language的en换行或zh换行三字节，重建bridge读回并在离线snapshot含语言与capability；测试没有启动daemon。

desktop_language::read缺省zh但不创建home；损坏内容/文件大小/类型/link/reparse静态拒绝，有界take(4)。save先校验旧文件，create_new独占专用锁及同目录临时文件、sync_all后rename替换，守卫只为成功创建的本任务文件建立。测试实际保存英文/改中文、拒别人锁且原锁字节保持、拒损坏旧值且不抹除；链接/非普通/超限分支本次仅静态，未伪称全部文件攻击动态通过。此实现不是阶段12资源句柄级抗任意并发路径替换保证，本批不外推该保证。

language_api拿transactions write_owned，等锁5秒为conflict；磁盘锁/IO失败storage_error。check_closing后move fence进入spawn_blocking，直到真正保存/通知完成释放，等待方撤销不自动取消已调度任务。测试实际覆盖退出已开始拒写，未专门控制语言写入中abort或5秒锁deadline；IPC撤销不丢持久及退出等待结论为共用屏障设计/静态核对，不冒称语言专项竞态实测。

成功先settings.language-changed再恰一次snapshot.changed；测试收集器精确2条且顺序正确，失败后仍2条。二者沿同一个Session，每次change持dispatch并递增sequence（不是同一个seq）；session/seq机制已读代码，测试本身没逐字段断言。普通snapshot不触发语言保存/成功事件，损坏映射null与固定安全error，无磁盘原始错误透传。

main启动从home读取持久语言，NativeTray同一Mutex覆盖状态变更及四菜单set_text；snapshot/startup只更新连接/更新观察，不读旧snapshot语言覆盖刚保存值。update_tray_event仅接受language-changed、tool.update-checked、tool.updates-invalidated三类，progress/log不重绘。TrayText测试遍历3连接状态×7更新状态中文/英文/切回，包含可用/未确认/失败/未知/失效；英文Quit含省略号不等于宿主漏译。

main托盘恢复、close-hide、quit请求AppRequestExit与app.exit仅exit-ready退出链仍在；owned/reused归属与屏障逻辑未改。本轮Clippy实际编译相关菜单调用，但未运行main/Tauri/系统托盘。set_text错误被忽略，保存回执只证持久选择，不保证菜单绘制；合同已明确此边界。

### 未验与收束

真实Windows/macOS托盘显示、语言按钮原生联动、状态变化后的OS重绘、恢复/三选一正常退出仍未验。无新desktop候选，不替代原五验收；Mac文件替换/菜单执行亦未运行。下一最小闭环是F接native语言读写与旧localStorage显式迁移/未知结果处理，冻结新candidate后在合规GUI环境实测，不能绕Chrome policy拒绝。

全部命令已正常结束；lib/harness均无hubd/provider/browser Child，只有已退出的测试进程，不操作未知PID，不把此收束算正常GUI退出。只写独立报告/日志与target本轮harness产物；无业务/锁/合同/矩阵/前端修改，无用户数据/OSstore/c04/417x/7AF3操作，无下载清理提交。历史限定接收、NB1未知、DOCUMENT_UPDATE_PENDING保持，reviewer-target可交还。

## 前端阶段10更新检查＋阶段11普通插件设置独立复验（2026-11-15）

结论：更新检查在本轮代码/Node范围可接收，无新增确定阻断；插件设置暂不可接收，有3组P2（身份代际、编辑保护、保存值保真）需修复。hub105/ui12全部通过不能覆盖这些生产组件回调缺口。原前端789四P2关闭保持，不重开历史结论；Host未App挂、native门关闭，真实GUI/iframe与整08未完成保持。

### 身份与执行

阶段11最终资产JS index-eLukuX8C.js SHA E294A4C56695D7BC470C52ABAF2AB5F1065766CE0CDF6F541FF0235F5256B649；CSS index-DB3zvOsr.css SHA58A47534756B75436FE821FEDDB6AD37D50716CC65A7D31E3C560A08CE65939A。没有用stage10旧Cn2资产冒充本次。source-start/end（本轮文件名为start/end.json）49项相关源/测试/loader/资产与root配置/锁零漂移，开发冻结清单源码/资产核对无不匹配（开发报告不纳入只读冻结判定）。PluginSettingsPanel D9076815、App169990DC、SchemaForm F9824326、operation-state82BA727A与最终冻结一致。

日志均在docs/plans/reports/logs/，前缀plan08-review-frontend1011-。父Node22.14.0、裸node子进程22.14.0、pnpm9.15.5，PATH显式指定既有runtime，TEMP/TMP在target。沿用React19 SPA、自有@hub/ui与CSS tokens明暗，读取AGENTS要求的本地设计Skill及审阅reference；本轮没有视觉改动。

| 命令/操作 | 结果 | 完整日志 |
|---|---|---|
| Node父/子与pnpm版本 | 通过指定版本 | runtime.log |
| pnpm --filter @hub/desktop-ui test | 105过/0skip/0cancel | hub.log |
| pnpm --filter @hub/ui test | 12过/0skip/0cancel | ui.log |
| pnpm --filter @hub/desktop-ui typecheck | 通过 | type.log |
| pnpm --filter @hub/ui build（仅tsc --noEmit） | 通过 | uitype.log |
| pnpm fmt:check / lint | 均通过 | fmt.log / lint.log |
| 生产ContributionSettings延迟回调内存探针 | 成功复现P2-1/2（功能失败） | component-probe.log |
| 生产SchemaForm＋validator未编辑提交探针 | 成功复现P2-3（功能失败） | schema-probe.log |
| source/assets冻结及起止hash | 49项零漂移、资产匹配 | start.json / end.json / identity.log |

ui12为SSR/校验混合（test-kinds.log），不是12个浏览器E2E。独立探针在stdin中用现有TypeScript编译器将真实生产TSX/依赖加载到内存，补导出私有ContributionSettings仅限内存；用最小hook调度器和真实组件返回的按钮/SchemaForm回调控制Promise。它验证实际生产分支，不是React DOM/浏览器，不声称完整React运行时验证。未写测试/驱动源码，未改组件。早期rg误猜web/hub/tests不存在，后实际web/hub/test；一次test正则缺闭括号，改固定字符串读取test-kinds.log，未把读错误算功能失败。

### 确定P2与最小回归

**P2-1：插件设置读取没有owner/provider/session代际隔离。** PluginSettingsPanel.tsx的ContributionSettings约150–212行：generationRef只在get开始递增，返回只核当前计数和pluginId/contributionId；没有ownerVersion匹配、provider/session变化失效或unmount cleanup。外层key约92行只有plugin.id:contribution.id，插件升级相同ID不会重挂组件。生产触发：1.0页面get未返回，snapshot插件变2.0但贡献ID相同，旧get返回1.0即setSettings并显示旧表单。独立探针实际props变2.0后旧Promise返回，settings.ownerVersion仍1.0被接受。原文：REPRO P2 owner fence: plugin prop=2.0.0, deferred old get ownerVersion=1.0.0 accepted。native CAS仍会拒过期写，故不冒称权限突破；问题是旧表单/状态可进入新身份及重读恢复错误。另测unmount后仍调用4次state setter，仅证明缺cleanup，不称React会复活已卸载组件。最小修复/回归：按provider/session、plugin版本、贡献与请求代际失效，旧get/自动复核/迟到terminal不落新表单，卸载时失效；同ID升级和provider切换deferred负例。

**P2-2：异步复核和关闭/切换可无确认丢失编辑。** 同文件get约173–216行只在发起时检查dirty；SchemaForm约323行disabled不含loading，读取在途仍可编辑；返回无edit revision检查而setDirty(false)，revision变化还会重挂表单。完成effect约219–229行直接get(true)，也不保护保存后新编辑。独立探针先读revision1、再get pending、实际onDirty、返回revision2，观察dirty被清且SchemaForm key变2:1.0.0。原文：REPRO P2 edit fence: get pending form enabled; newer dirty edit cleared and form remounted at revision2。外层按钮约80行直接setOpenId关闭/切换，dirty只在子组件，未询问丢弃；现confirmDiscard仅保护显式reload发起瞬间。最小修复/回归：统一未保存编辑保护（关闭/切换/导航适用处）和edit代际；阻止或保留读取期间编辑，成功后复核不能自动覆写新编辑；成功terminal→deferred get→新编辑、关闭/换贡献均需验证。此项不要求自动保存或热重启。

**P2-3：未编辑保存改变普通配置值。** web/ui/src/SchemaForm.tsx约31–42行initialValue缺省布尔被填false；schema-validation.ts约54行把空字符串当缺省省略。插件整体替换持久化语义下，已有合法value={label:""}、optional enabled:boolean（可有default:true），无需编辑点保存，真实生产onSubmit输出{enabled:false}。独立原文：REPRO P2 untouched saved value {label:""} becomes {"enabled":false}; absent boolean inserted false, present empty string omitted。这不是native暗填default，是表单暗改presence/合法空字符串，可能改变插件语义。最小修复：initialValue编辑模式保留存在性、空字符串和缺省布尔；对“未设置”与false/空文本明确区分；无编辑roundtrip须深等原值。保留原能力试调默认值行为及复合值修复，别把两场景混为一套默认补值。

### 更新检查可接收边界

App实际卡片/详情构造tool.check-update，经capability判断、prepareHubOperation、operationArgs、同步registerOperationSubmission后execute；同tool防重，accepted不可取消，provider核类型/UUID/扁平native回执及output一致性。105测试实际覆盖严格请求、目标冲突/非目标并行、错误输出/不一致三值拒、terminal及timeout failed语义。

tool.update-checked/updates-invalidated按native扁平UiEvent接受，经Session/sequence的applyHubEvent与SnapshotLifecycle失效读真实快照，不把availableCount当全目录扫描；旧快照request/sequence fencing避免用旧installed身份覆盖新snapshot，终态输出只属于operation台账、不直接改工具身份。toolUpdatePresentation将notchecked/unknown/error/stale/not-reported/unavailable保持unknown，只有current为无更高候选；expiresAt在呈现函数执行时本地降级，不联网。该函数不是独立时钟刷新器，未把页面静止期间精确过期显示当实测。前端错误/终态提示实际链已读，未发现本批新增确定更新阻断。

### 插件设置已有实现与数据边界

App已真实挂PluginSettingsPanel（替代先前仅Unavailable的历史状态），贡献标签/缺capability/读取失败/启停提示存在。TauriHubProvider.getPluginSettings即时无UUID，严格验证id/贡献、响应形状/预算与敏感/readOnly/password/ref Schema；返回schema/value仅组件settings state。pluginSettingsSetOperation携ownerVersion/expectedRevision/expectedSchema/value；operationArgs与provider核不可取消accepted/terminal CAS回执。register/beginOperation只保存id/target/type等元数据，不复制settings对象；native输出也无schema/value。现有105测试含台账不含配置值及同贡献同步防重，不把临时请求闭包误称持久台账泄漏。

unknown/timeout/offline/storage/invalid_response/conflict的helper要求显式read，未见自动重写；成功终态触发get复核但存在上述代际/编辑缺口。schemaMatches/valid失败不允许保存，applyState/restartRequired文案明确下次正常停用启用，不伪热改。不能用这些正确部分抵销3组P2；未执行真实SQLite/plugin Child，原生阶段10/11已验范围独立保持。

### 收束

本轮全部Node命令和内存Promise已结束，未创建浏览器/server/MessagePort或native Child；无Cargo/桌面exe/dist重建、无依赖下载、无用户c04/7AF3/417x/OSstore操作。只报告/日志写入，无业务/测试/锁/合同/矩阵/前端报告修改。真实GUI/系统/双平台/公网、Host启用仍待验，整08不能接收为完成。下一步先定向修复上述3组P2，再冻结源/资产派独立负例复核。

## 阶段14固定管理目录占用/真实GC/工具配置descriptor独立复验（2026-11-15）

结论：Windows固定范围只读统计、最近显式观测缓存、取消等待后的退出屏障、真实GC专项与诚实工具配置descriptor，在本轮原生范围可接收，无新增确定阻断。Mac只静态审阅，没有类型检查/运行；前端存储GUI未验，整08未完成。reviewer-target窗口立即释放。

### 身份与执行

logs/plan08-review-stage14-start/end.json共246源/依赖/保护产物记录零漂移，开发169项冻结参考匹配。storage_usage51F04629/app storage99CE1E4C/libDD866FCF/contract4E632D80/snapshot25EC223A、合同E8E7DA1B、root4FBDC0B6/lock06F0081D吻合。源码与合同读证据static.log，完整实际产物SHA在identity.log。

本轮复用reviewer-target默认无hooks产物，未重建三exe或provider：hub DC069EE1FDFC5880ADD77F2B8DC2AB58F1BCFA6B6729CD52A1C633494C4EC706；hubd BAF033DBA19FD4DCBC45BB7B161986A2130BC61165ABD5E44FF2848750E7FD7C；desktop_provider6DAAE5F95D0287B6D94696DC33DC469061848C8BD8DBDCF1B27B15260B03FCD1；plugin fixtureDE008B3A7565D2843B8F533DD035F59D3DA13E84B889A7906C6D5AD556C5CBC4。真实bridge从CARGO_TARGET_DIR/debug定位、路径限制target内，未落回c04。

Cargo均python -I -B scripts/cargo.py，CARGO_TARGET_DIR=target/reviewer-target、CARGO_HOME=target/cargo-home、dev debug1/test debug0/incremental0、locked/offline/-j1；TEMP/TMP和所有fixture在target。仅Clippy显式desktop类型检查，非desktop exe组合。

| 命令/操作 | 结果 | docs/plans/reports/logs下完整日志 |
|---|---|---|
| scripts/cargo.py --check-space | 通过约46GiB，4GiB停阈值 | plan08-review-stage14-space.log |
| test -p hub-plugins --lib storage_usage::tests | 2过、0ignored | plan08-review-stage14-plugins.log |
| test -p hub-app --lib storage::tests | 2过、0ignored | plan08-review-stage14-app.log |
| test -p hub-app --test bridge_real storage_usage_and_real_gc_preserve_installed_content_and_only_remove_unreferenced_cas -- --exact --nocapture | 1过 | plan08-review-stage14-gc.log |
| test -p hub-app --test bridge_real real_bridge_queries_manages_invokes_and_closes_without_stopping_daemon -- --exact --nocapture | 1过，含configuration断言 | plan08-review-stage14-bridge.log |
| fmt -p hub-app -p hub-plugins -p hub-cli -- --check | 通过 | plan08-review-stage14-fmt.log |
| clippy同三包 --features hub-app/desktop --lib --bins --tests --locked --offline -j1 -- -D warnings | 通过，既有Wry lifetime warning1 | plan08-review-stage14-clippy.log |
| 源/保护产物起止与本轮PID核对 | 零漂移，所列Child已退出 | plan08-review-stage14-identity.log / cleanup.log |

共6项非零Rust测试，不以filtered项目计通过。未重复protocol/schema/SDK，无下载。Clippy依赖原文warning: wry (lib) generated 1 warning，不称零警告。

### 审查与Windows实证

contract StorageUsage {}在deny_unknown_fields枚举中，无path/operationId入口；lib即时storage_usage，不登记accepted台账、不发事件、不启动daemon/GC。测试实际拒path字段，opID/额外键由同封闭解码静态确认。统计固定store/tools/data/plugins/logs/desktop六目录，不遍历home其它目录/run/source，不返回枚举文件名/内容，仅固定key/元数据计数与安全reason。

Windows从绝对磁盘home逐祖先打开真实read句柄，拒reparse及非普通文件，持父/子句柄且share_mode(3)不含DELETE，防被替换；允许WRITE，因此不是防写原子快照。实际测试范围外1024字节不计，范围内8字节准确；missing data不创建；不存在home为unavailable/null而非假0。小预算1条与零时长返回partial/null；真实junction到本轮outside4096字节不读取/不计，observed仍8，rejected1；home本身经junction全部unavailable。持store句柄rename失败，drop后同本轮rename成功，外部夹具文件保持。

2秒、100000entry、深32为协作预算；OS目录枚举/open/metadata已进入后不宣称强杀。总logical仅完整各项checked_add，否则null，observed为已观察路径Length累加，含硬链接按路径重复，不是物理分配、严格下界或GC可释放字节。100000/32极限负载未动态跑，overflow/深度语义是静态确认。

StorageState缓存只最近显式结果，view不扫描，过5秒或本壳异步非invoke操作invalidate则stale、storageUsedBytes:null；无跨进程watch。测试先4字节、另写2字节仍缓存4、invalidate未知、显式再读6，证明普通snapshot不暗统计。单扫描try_lock_owned＋transactions read_owned被move到spawn_blocking：受控gate进入→abort等待方→再入conflict→退出仍等待→释放后exit-ready与缓存4；不是仅泛引共用屏障。扫描event sink设置panic仍通过，scan没有成功事件/seq推进。5秒自然过期本轮只静态，未为等时刷测试。

真实GC fixture target/test-tmp/storage-gc-real-5089e0d2-d3bd-47ca-bcf7-030f25755032：实际同级hub.exe安装retained256字节与discarded64KiB两包、卸载后者，显式统计store66177字节；真实StorageGc终态completed/removed>0，缓存先stale/used null，再显式统计store456。保留工具descriptor中每个CAS对象逐字节比较不变，tool.bin仍256字节；统计前后事件数不变，整个流程没有run/endpoint，不暗启daemon。差值只本夹具逻辑store观察，不能宣传为通用物理释放量。

configuration由snapshot ToolView生成{schemaAvailable:false,editable:false,reason:'tool-settings-schema-not-declared'}，真实bridge约663行精确断言通过。仅表示当前工具没有声明HUB可编辑Schema，不宣称工具无私有配置，也没有读取私有KV伪装Schema。普通工具手动调用/生命周期/偏好等必要主桥断言仍保持，未拿此descriptor冒充配置编辑器。

### Mac与剩余边界

Mac源码使用从/开始逐FD openat、NOFOLLOW/DIRECTORY、CLOEXEC/NONBLOCK，保留祖先FD；子项FD读取metadata，Dir::read_from按原目录FD枚举并排除点目录。已只读缓存rustix1.1.6 libc实现，签名read_from<Fd:AsFd>借用FD并独立openat(.)构造Dir，当前&File用法未见确定类型问题。但本机installed target仅Windows，没有Mac类型检查/运行receipt，fmt/Windows Clippy不替代；不能断言不存在其它Mac runner。Mac symlink/FD替换测试源码存在，本轮未跑。

配置descriptor/占用GUI显示、partial/stale说明/显式刷新/真实GC按钮与Mac实际平台仍待验；这些与已过Windows headless分开。无需扩大到任意路径扫描/真实用户存储/全盘GC。

### 收束

GC仅作用本轮UUID home；其CLI等待及AppExit已结束，未清旧fixture/build。主bridge管理stop与wait正常完成，日志宣告owned generations reaped；所记录hubd42696、重启28372、provider44648经只读Get-Process核对均absent。junction测试cmd.exe output已等待返回，只改本轮target夹具，不操作未知进程。所有Cargo/gate会话结束，无GUI/browser/系统store/c04/7AF3/417x操作，无源码/锁/合同/矩阵/前端修改，无下载/提交或绕policy。历史NB1与DOCUMENT_UPDATE_PENDING保持；前端阶段11三P2不被本批覆盖，整08仍未完成。

## 前端阶段11三组P2定向复验（2026-11-15，06:19:04冻结）

结论：P2-1原旧身份读取问题关闭；P2-2读取/保存复核的编辑代际问题已修，但最后贡献移除导致脏表单卸载仍保留；P2-3原未编辑保存改值已修，配置模式复合字段仍显示未保存默认值，显示/提交不一致，保留此残余。总计2个具体残余，不重复计入多个组。插件设置整体仍待这两处修复；更新检查/789四P2既有关闭保持，非整08完成。

### 身份与门禁

logs/plan08-review-frontend11p2-start/end.json涵盖54项前端源、测试、loader、资产及root/包配置/锁，起止零漂移，开发冻结清单全部匹配。App1688828B/Panel1D45C30F/editor guard D3EEDC78/SchemaForm B920B6EF/validator57A696DF。JS index-C5tl9FuO.js SHA01FB5EE74991873A6CE63AF397F61031218DD02C2B60B82EDC152853745AE56A，CSS index-DB3zvOsr.css SHA58A47534756B75436FE821FEDDB6AD37D50716CC65A7D31E3C560A08CE65939A，完整核对identity.log。未重建dist/native。

| 命令/操作 | 结果 | docs/plans/reports/logs下日志（前缀plan08-review-frontend11p2-） |
|---|---|---|
| 父Node/裸node子进程/pnpm | 22.14.0/22.14.0/9.15.5匹配 | runtime.log |
| pnpm --filter @hub/desktop-ui test | 112过0skip0cancel | hub.log |
| pnpm --filter @hub/ui test | 15过0skip0cancel | ui.log |
| hub typecheck / ui build仅tsc --noEmit | 通过 | type.log / uitype.log |
| root fmt:check / lint | 通过 | fmt.log / lint.log |
| 真实生产TSX＋helpers延迟回调、Schema提交内存探针 | 修复项通过，并复现最后贡献移除残余 | probe.log |
| 配置复合默认值显示/提交探针 | 复现显示与payload不一致 | default-display.log |
| 源/资产/config/lock起止 | 54项零漂移 | start.json / end.json / identity.log |

全部Node使用既有runtime与pnpm、PATH对子进程同版本，TEMP/TMP在target。ui15仍为SSR/纯函数混合，不是15个用户DOM E2E。探针通过现有TypeScript编译器在内存加载真实TSX/依赖，以最小hook调度器执行真实组件返回的回调；只在内存导出私有ContributionSettings。不是React DOM、真实WebView/native SQLite，也没有修改业务/测试/驱动文件。开发早期缺helper红灯不作为本次重现证据。

### P2-1：原读取身份缺口关闭

实际App传snapshot.sessionId→PluginsPage→PluginSettingsPanel；ContributionSettings生产路径实例化PluginSettingsEditorGuard，render更新provider引用/session/pluginId+version/contributionId+存在性，get调用readPluginSettingsForEditor；ownerVersion必须匹配当前pluginVersion，请求和edit代际必须匹配；useEffect cleanup invalidate。不是只有helper测试未接页面。

独立真实组件deferred get分别在同ID升级2.0、同version换provider、session变化、contributionPresent=false、unmount后返回旧1.0：均不setSettings；unmount后state setter次数不增加。已加载身份变化保留settings/form状态但identityCurrent=false，candidate消失/表单禁写，旧operation不参与当前activity。saveToken也核身份/edit代际，迟到旧保存不得自动重读新表单。最后贡献移除时父层卸载问题计入下方P2-2，不在此重复报告。

### P2-2：异步编辑保护已修，父层最后贡献移除残余保留

修复通过：所有input/select/textarea和submit由SchemaForm disabled覆盖，submit回调先检查disabled；生产Panel读取期间把loading计入disabled。独立探针get pending确见表单disabled=true，再强行触发onDirty模拟延迟回调，返回revision2被edit stamp拒，原revision1及dirty保持。提交后出现新edit再收到completed，实际effect不发第二次get；旧保存不能覆盖新draft。普通dirty关闭按钮现在弹确认，取消后原ContributionSettings仍在。手动重读、确认丢弃与save unknown显式恢复仍按生产链审查，无自动重写。

确定残余：PluginSettingsPanel.tsx外层约98行以plugin.settingsContributions?.length决定整个列表/ContributionSettings/确认框是否渲染。虽然约65–69行用openedContribution保存已打开项fallback，但fallback仍位于上述length分支内部。生产可达：用户打开插件唯一贡献并编辑，插件更新后的合法snapshot将settingsContributions变[]（或暂缺unknown），父组件直接返回“无贡献”，卸载子表单；dirty草稿无法保留为stale，也没有丢弃确认。这不是旧请求复活，而是父层删掉了guard所在组件。

独立原文：REPRO residual P2: remove final descriptor -> parent returns no ContributionSettings, dirty editor subtree unmounted despite fallback openedContribution。

最小修复：列表空态与当前已打开编辑器分开呈现；已打开但被移除的贡献继续以contributionPresent=false保持旧draft/stale禁写，明确确认后再关/换。补真实父Panel回调回归：dirty唯一贡献→[]/undefined→原编辑器仍在且不可保存；取消确认不丢草稿，同意才卸载。无需重开已修全部读取代际逻辑。

### P2-3：原值保真已修，配置默认值显示残余保留

生产Panel实际传valueMode=configuration、initialValue与双语unset/true/false标签；能力试调无initialValue走capability默认模式。独立真实SchemaForm提交包含空字符串、false、缺省boolean、0、null（允许该Schema时）、嵌套对象/数组，未编辑输出deepEqual原值；缺省boolean不加false/default。实际select回调显式false后保存存在false，选unset后删除，三态区分正确。原required/标量enum转换/嵌套严格enum/复合default回归在ui15执行通过。settingsGeneration仅成功读取后重挂，未用身份key直接清draft；敏感Schema与台账无值的既有生产防护未改。

确定残余：SchemaForm.tsx约165–170行object/array textarea的value仍为values[key] ?? field.default的JSON文本，未按configuration模式排除default。合法配置initialValue={}，optional options:object、default:{enabled:true}：页面textarea实际显示{"enabled":true}，而未编辑提交仍{}。用户看到的是不存在的已存值，配置表单呈现与实际保存不一致。仅显示fallback残余，不能说修复后仍将默认值写入持久层。

独立原文：REPRO config display residual: absent options shows schema default {"enabled":true} but untouched payload is {}. Production textarea value fallback still uses field.default in configuration mode。

最小修复：configuration缺省复合字段显示空/未设置，不再使用schema default；capability继续复合default初始化。补object/array可选default：配置模式的控件显示与实际presence一致，未编辑仍{}；能力模式显示并提交默认复合值保持。

### 收束

所有Node门禁/内存Promise已结束，没有server/port/browser/native Child；不占Cargo窗口。只独立报告与日志写入，未改业务/测试/锁/合同/矩阵/前端报告，无GUI/browser/Chrome绕policy，无c04/7AF3/417x/用户数据/OSstore操作或下载清理提交。源与资产稳定；下一步仅修上述两个生产残余再定向冻结复核，不能以112/15绿灯提前关闭整批或整08。

## 前端阶段11两项残余P2收口（2026-11-15，06:36:40冻结）

结论：最后贡献移除丢draft、配置复合默认显示与提交不一致两项残余均关闭，范围为实际生产TSX/状态helper/Node回调与SSR/校验。原P2-1身份、异步编辑保护、789及更新检查限定关闭保持；前端11三组P2现均完成代码层独立收口。不是React DOM/GUI/native SQLite验收，整08仍未完成。

### 实际生产复验

1. PluginSettingsPanel已实际用plugin-settings-panel-state的resolve/request/settle/update方法管理选择与dirty。列表空态、active-editor和discard确认框分别渲染，不再让items.length控制已打开编辑器。独立调用真实Panel打开唯一贡献、对子编辑器真实get并设dirty，分别将descriptor变[]及undefined：子组件保持相同key与fallback title，contributionPresent=false，现存SchemaForm disabled且实际submit路径不写；无同时显示“无贡献/未知贡献”的冲突空态。此前pending get返回revision2被guard拒，旧revision1与dirty保持。真实关闭回调出现确认框，取消仍保留dirty/editor，同意才卸载。没有只测helper或依赖开发日志；本轮最小hook调度器把Panel返回的真实ContributionSettings props连到真实子组件函数，仍非React DOM。

2. SchemaForm真实input/select/textarea已调用schemaFormDisplayValue；只将undefined视为absent，configuration时不回退schema default。独立configuration initialValue={}、optional object/array均声明default：两textarea实际props.value为空，真实submit输出{}。capability模式仍显示{"enabled":true}/[1,2]并提交对应默认值。已有配置中的object false/array 0、null、空字符串、false显示与提交deepEqual，未把它们判为absence。required缺值、三态boolean、嵌套enum及旧组件测试在ui16继续通过；原config暗改值问题未回归。没有用开发red-default日志代替独立观察。

### 门禁与身份

日志根docs/plans/reports/logs/，前缀plan08-review-frontend11residual-。源/测试/loader/资产/config/lock55项起止零漂移，冻结清单全部匹配。Panel4074E572、panel-state35C03FA3、SchemaFormEE4A1B5D匹配；JS index-DpfpQjrC.js SHA2D0F6F2091C028D474E037552CB7DBCF3652D74EF9F47E4A860EE9EB331BBE19，CSS index-DB3zvOsr.css SHA58A47534756B75436FE821FEDDB6AD37D50716CC65A7D31E3C560A08CE65939A。完整start/end.json、identity.log。

| 命令/操作 | 结果 | 完整日志 |
|---|---|---|
| Node父/裸node子进程/pnpm | 22.14.0/22.14.0/9.15.5匹配 | runtime.log |
| pnpm --filter @hub/desktop-ui test | 114过0skip0cancel | hub.log |
| pnpm --filter @hub/ui test | 16过0skip0cancel | ui.log |
| hub typecheck / ui build仅tsc --noEmit | 通过 | type.log / uitype.log |
| root fmt:check / lint | 通过 | fmt.log / lint.log |
| 独立生产Panel/子编辑器/SchemaForm回调探针 | 两残余正反路径全部通过 | probe.log |
| source/asset/config/lock起止 | 55项零漂移/冻结匹配 | start.json / end.json / identity.log |

ui16仍为SSR/纯函数混合，114亦包含fake transport/状态类，不冒充真实用户DOM。探针使用已有TypeScript编译器在stdin内存加载生产源码，只在内存导出私有组件；未创建或更改业务/测试/驱动文件。源码读取与git输出static.log。没有重builddist、没有Cargo或原生门禁重复。

### 收束

本轮所有Node进程/Promise已结束，无server/port/browser/native Child；TEMP/TMP在target，不占原生编译窗口。仅独立报告/日志写入，无源/测试/锁/合同/矩阵/前端报告修改，无用户c04/7AF3/417x/数据/OSstore操作，无下载清理提交或Chrome policy绕行。当前前端11在代码层可接收；同新candidate真实GUI、插件实际配置/重启行为、双平台及整08其它剩余仍须各自证据，不能由本次收口代替。

## 原生阶段15真实可安装目录/受控来源及CLI期限独立复验（2026-11-15）

结论：本批真实Source发现→SQLite目录观察→native/CLI精确候选安装及期限修复，在Windows原生/loopback范围可接收，无新增确定阻断。不是前端目录GUI、公网GitHub或Mac验收；整08仍未完成。reviewer-target短窗口立即释放。

### 身份与门禁

日志根docs/plans/reports/logs/，前缀plan08-review-stage15-。start/end.json记录271项实际源/依赖/保护产物，零漂移；开发176项冻结参考匹配。合同427742B7、catalog F76D70E8、data_local/catalog6A1C725C、app/catalog8A307F3D、CLI lib9CEC0B8D、root4FBDC0B6/lock06F0081D一致。static.log/checks.log保留源码/测试/合同和git读取，identity.log完整产物SHA。

独立build仅hub默认无hooks，实际字节仍449FA57833E34D2FE596878D18F587021845B456A03A3355EF86EB161EC5721F；hubd BAF033DBA19FD4DCBC45BB7B161986A2130BC61165ABD5E44FF2848750E7FD7C、provider6DAAE5F9、plugin fixtureDE008B3A保持，后3项未重建/本轮不启动daemon。Cargo全部经python -I -B scripts/cargo.py，reviewer-target/cargo-home、locked/offline/-j1/dev debug1/test debug0/incremental0，测试默认无hooks；仅Clippy显式desktop类型检查，无desktop exe组合。TEMP/TMP及所有fixture在target。

| 命令/操作 | 结果 | 完整日志 |
|---|---|---|
| scripts/cargo.py --check-space | 通过约45.9GiB，4GiB停阈值 | space.log |
| build -p hub-cli --bin hub | 通过默认features | build.log |
| test -p hub-plugins --lib catalog | 3过0ignored | provider.log |
| test -p hub-app --lib catalog | 1过0ignored | app.log |
| test -p hub-app --test catalog_real -- --nocapture | 1过0ignored | real.log |
| test -p hub-cli --lib cli_deadline_is_not_extended_by_complete_notifications -- --nocapture | 1过0ignored | deadline.log |
| test -p hub-plugins --lib source_local::tests | 7过0ignored | local.log |
| python -I -B crates/hub-cli/tests/plan08_catalog_discovery.py --bin D:/HUB/target/reviewer-target/debug/hub.exe | 通过真实CLI＋loopback | loopback.log |
| fmt app/plugins/cli --check | 通过 | fmt.log |
| clippy app/plugins/cli --features hub-app/desktop --lib --bins --tests --locked --offline -j1 -- -D warnings | 通过，既有Wry lifetime warning1 | clippy.log |
| 起止hash/本轮PID清退 | 271项零漂移，记录的CLI全absent | identity.log / cleanup.log |

共13项Rust测试＋1个真实CLI/loopback脚本，非零匹配，无ignored；不把filtered当通过。没有全量无变化protocol/SDK生成。既有依赖原文warning: wry (lib) generated 1 warning，不称零警告。

### 生产合同与目录实证

CatalogSourceConfig封闭local/GitHub白名单：显式绝对local目录，GitHub仅无凭据repo/ref/authMode，无renderer任意endpoint/token。LocalDirectorySource.with_catalog_scope只根包或直接子包，不扫描根包兄弟目录；拒直接子包reparse/链接，目录项4096/候选1000有界，原07默认依赖来源行为保留。discover_catalog实际Source.list，摘要来自manifest version而非tag，读取不安装/不启动工具；snapshot.catalog只数据库summary，无后台网络。catalog.get即时，无UUID台账；add/remove/refresh/pref accepted并走生产任务/事务屏障。

SQLite为现有data provider内专用desktop_catalog_sources表，和普通KV隔离，不误写成另一个数据库文件；refresh IMMEDIATE revision CAS，删除/后来revision后旧结果不能复活/覆盖。失败更新attempt/status/error、保留上次成功items/observation，stale=true且不可安装；成功空ready与error未知不同。15秒节流成功/失败皆保留，5分钟过期及时间回拨stale，非自动retry。刷新来源查询失败但观察成功持久→operation.completed且output.status=error；notfound/CAS/persist错误才operation.failed，前端不能只看completed宣称目录刷新成功。安全错误为固定类别，native不透CLI原始stderr/path/secret。

视图含完整hidden/unsupported/installed，installable依fresh/平台/未安装精确版本。toolId共享desktop_directory_preferences，provider排序pinned/order/category/tool/source/version；visible只是显示偏好，不撤调用权。总32源/10000候选/1MiB、单源1000/256KiB、4096直接项大负载本轮未刷，合法预算/拒绝事务原子性由指定测试和静态分别界定。

真实catalog_real fixture target/test-tmp/catalog-real-bc16a59d-5c47-46d2-9981-1f4f2c8bf3a6：本地两包未安装发现、实际类别/隐藏置顶/完整视图、source+observation+tool+version选择、错observation拒、只安装指定包；新home require_signature拒未签包、不绕07签名；重建bridge读持久分类一致；同ID多源保留、根包不扫兄弟；真实失效来源保存error/stale、保留旧观察，旧观察不得授权新安装；删源不卸载已装、不改已装包、全过程无run/endpoint，最终bridge.drain完成。

CLI catalog-install不是按旧toolId猜包：install_source_selection使用受控source_at重新Source列表匹配精确ID/version，再走原依赖解析/CAS签名/journal安装路径；native先核sourceId/observationId/fresh/platform及候选，回执再核ID/version。来源配置/删除不修改已装来源；只有明确安装成功保存所选安装来源。7项source_local旧本地包/归档/依赖顺序/失败回滚/签名接受拒绝兼容门禁通过。

### loopback与CLI期限边界

脚本实际启动本轮hub.exe，并以target新home＋127.0.0.1临时API/归档server运行：固定ref请求tags/fixed-v1、无ref请求latest；release tag v99.0.0不替代manifest1.1.0。明确anonymous且放置假的环境token，server逐请求断言无Authorization，不访问当前系统凭据。rate-limit失败与成功空目录区分，catalog-list不改变installed/current/journal；错版本9.9.9不安装，精确1.1.0实际安装成功。此为真实CLI对本地模拟GitHub服务，不是公网或真实账户/OSstore验收。

期限测试以真实loopback TCP线程每30ms发送完整$/log通知，总请求期限120ms；实际生产rpc_round_trip_timeout在滴送结束前失败，断言exit_code_for_error=113、耗时<270ms且原socket timeout恢复，线程join。read_rpc_frame每轮使用同deadline检查缓冲/读后/完整帧，不重新延长；Windows read的TimedOut/WouldBlock提前返回也包HUB RPC -32004并保留原IO cause。此次通过不证明OS一定触发不足1ms提前分支，分支映射与cause保留为源码确认；不抹旧exit1日志、不把旧日志反说原PC1整体未修。

native来源查询35秒+start_kill+2秒wait，未确认退出Child存pending ownership，退出继续等待；catalog_refresh清理已退出句柄且4未退时拒再建。此批真实CLI均快速正常退出，35秒/4未退预算没有故意挂起负载验证，不能把静态清退设计说成此批故障注入实证。

### 收束与剩余

loopback fixture target/test-tmp/catalog-github-9450b93b309946f1959f2bc9828c2121保留。脚本communicate有限等待每个自有CLI，finally shutdown/server_close并join线程；CLI24900/4132/3040/37472/44304/10428/38496只读核对均absent。catalog_real通过bridge.drain，未打印其全部CLI PID，不伪造逐PID证明；真实进程wait链与测试结束作为收束证据。没有启动hubd/provider/UI，没有清理旧资源或未知PID。

只独立报告/日志与授权target构建/新fixture，无业务/锁/合同/矩阵/前端修改，无GUI/browser/Chrome绕policy/OSstore/用户c04/7AF3/417x/公网/下载清理提交。目录前端接线与同candidate GUI、Mac/公网及原五验收仍须另验；历史P2关闭/NB1未知/DOCUMENT_UPDATE_PENDING不变，整08未完成。


## 2026-11-15 阶段16独立复验：三kind可信贡献

结论：未发现新增确定阻断，三kind可信descriptor、私有挂载上下文、受限调用和撤销在本轮Windows headless范围可接收。公开ui.mount/ui.request仍固定unavailable、无env旁路，CSP frame-src none，贡献mountable=false/isolation-pending；不代表真实菜单/iframe或整08完成。

身份：logs/plan08-review-stage16-{start,end}.json共366项，仅授权构建desktop_provider与hub_cli_external_plugin_fixture两产物改变，其余364项无漂移，详identity-cleanup.log。合同DAE1CFF8A26218C61EFD0FD720EFC4B3115D58E70D51F1D6C024983FB2DC8585；hub=6E7AD9A2A737EC05960189BF7B11FB7A5B85E6C25048FDFABB36F20EF3B78A75；hubd=C0848C217AC1F0BCB2F0390E8344EFC45CEC042C07DB4A35BBAC0349080AE004；fixture=EDF07C458EC52DCE2B7843D5EF85C5E11F9D136D136F75F6CB7271605D1D75C9；provider=B39D1F617ECEC61DF79548DC08E38D6B49025A81503D1EB775B7B2CA319A25DE。

所有Cargo经python -I -B scripts/cargo.py、reviewer-target/cargo-home、locked/offline/-j1、dev1/test0/incrementalfalse，空间45.791GiB通过。构建默认无hooks，只有Clippy启用desktop，不组合desktop exe。完整日志统一logs/plan08-review-stage16-前缀：

| 独立门禁 | 结果 | 日志后缀 |
|---|---|---|
| hub/hubd/plugin fixture及desktop_provider定向build | 通过 | build.log、provider-build.log |
| protocol --lib | 24通过 | protocol.log |
| CLI --lib ui_sessions::tests | 7通过 | issuer.log |
| app --lib contribution | 1通过 | app.log |
| app --test ui_manager_real | 1通过 | manager.log |
| core --lib restricted_ui | 5通过 | restricted.log |
| core cli_identity_alone_cannot_authorize_management | 1通过 | management.log |
| plan08_ui_sessions.py | 真实tool/daemon/provider通过 | tool-real.log |
| plan08_ui_plugin_binding.py | 真实plugin Child与三kind通过 | plugin-real.log |
| schemas --check/唯一Python生成器 --check | 55 schemas及Python/TS一致 | schemas.log、generated.log |
| app/cli/protocol fmt --check | 通过 | fmt.log |
| 三包desktop Clippy --lib --bins --tests -D warnings | 通过，Wry依赖仍有既有1条mismatched_lifetime_syntaxes警告 | clippy.log |

39项Rust测试零忽略，另2条真实进程脚本。读取证据static.log/static-supplement.log。初次rg路径通配os error123后改目录-g，非测试失败。

protocol/ui_contribution.rs仅将panel/menu/tool_action映射父页placement，无新shell/FS。旧panel请求省略新字段保持JSON；Some([])区别旧全列表缺字段。app/ui_contributions.rs全列表优先、error不fallback假成功，预算/重复/eligible二验，视图不含entry/path/token。CLI ui_sessions.rs的view/contribution_scope/validate_tool_context/still_current及contributions.rs核current、manifest字节和真实runtime；非panel须ownerVersion，action须实际装配toolId/version，其他kind拒非null context。tool自身或plugin exact requires目标才eligible，星号/管理前缀不授；选择目标不扩scope，core权限/Schema/并发/审计保留。

app/ui_assets.rs将kind/context纳入Package等值，manager挂载核grant kind/context/frame/UUID/version/entry与二次package；resource前后核package，request绑定context/frame/nonce/session/version。旧daemon若拒新字段或缺kind默认panel，menu/action不能通过grant等值检查；这是协议/源码证据，未运行历史daemon专项。

issuer插件单测含显式running registry fixture，不能单独当真实握手。真实plugin脚本补足Child生产路径：1.0空requires无action目标；改1.1 A后旧EOF/新mount拒，DB relink仍拒；正式重启A可用B拒；同version改B撤旧并拒新，正式重载B可用A拒；同字节restart撤旧generation，root漂移拒、正式新root重载恢复。三kind同scope，管理仍拒。目标升级撤权由issuer测试覆盖。

ui_manager_real安装本轮工具并启动真实自有hubd/provider，snapshot三kind可信且公开mount拒；内部manager menu/action资源和invoke通过、错kind/version拒、unmount closed后资源失效，原panel绑定/路径/重放/反馈/撤权保留。真实tool脚本跨frame unmount拒、待调用socket EOF、同max_concurrency=1 provider新frame调用成功，最后一项才证明permit复用；ack只cancel，EOF不单独等于provider清退receipt。反馈在terminal前，不承诺progress/log跨通道全序。

收束：manager hubd36952正常管理stop exit0；Python hubd47244/32280均正常stop exit0，无forced reclaim；结束三PID只读核对absent。provider/plugin随管理生命周期停止，未打印全部后代PID，不声称独立逐PID证明。新fixture保留target/test-tmp/plan08-ui-real-5de219d6a6c740af8fb3011fb8a6bd47和plan08-plugin-ui-binding-352af84893614c82ad17fe5b7b33ede1。未操作旧资源或用户实例。

真实WebView隔离/菜单入口和工具上下文前端接线/OS显示/Mac运行/公网及原五验收仍未完成；容量大负载未新增专项。只独立报告/日志及授权target产物，无业务/锁/合同/矩阵/前端修改，无GUI/browser/OSstore/用户c04/7AF3/417x/下载清理提交。历史接收边界保持，reviewer-target窗口立即释放，整08未完成。



## 2026-11-15 阶段17独立复验：原Child当前与峰值工作集

结论：Windows原Child句柄当前/峰值工作集生产链及协议兼容在本轮headless范围可接收，无新增确定阻断。不能扩大为OS创建时间、Mac资源动态、真实GUI或整08完成。

### 身份、命令与证据

完整身份logs/plan08-review-stage17-{start,end}.json共343条记录、269个唯一绝对路径（额外枚举与冻结清单重叠）；起止仅授权重建provider与plugin fixture两产物变，其余267个唯一路径无漂移。合同7E1E5623AEB1A64409E43E11DF966307F1840554ABC3914290F61623F68A2AC0，root/lock/vendor保持本批冻结。实际hub=826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED，hubd=5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3；fixture=DCDEB8EAE9FED221679940D5D80E02C4D08B91DEE9F8C410C0E5AC21DF017988；provider=97EB0F90C3FCA002910AE57081F73E76A1CE299F5F87013292FB0CB4F071D9D3。实际profile默认features无hooks，Clippy单独启用desktop，不生成desktop候选。

所有Cargo经python -I -B scripts/cargo.py、reviewer-target/cargo-home、locked/offline/-j1、dev debug1/test debug0/incrementalfalse；TEMP/TMP target/test-tmp，空间预检通过。下表日志均以logs/plan08-review-stage17-为前缀，完整输出保留。

| 门禁 | 独立结果 | 日志后缀 |
|---|---|---|
| CLI hub/hubd/plugin fixture与app desktop_provider定向build | 通过 | build.log、provider.log |
| plugins real_original_child_handle_reads_current_and_peak_and_rejects_identity_drift | 1通过 | memory.log |
| plugins process_metrics::tests | 4入口通过：1父进程no-op fixture、1算术、2实际Child测试 | metrics.log |
| protocol status_compatibility | 1旧status形状通过；不是新增内存兼容测试 | protocol.log |
| protocol process_resources::tests | 1新增内存字段旧shape往返通过 | memory-compat.log |
| app resources::tests | 1视图测试通过 | app.log |
| app bridge_real精确real_bridge_queries_manages_invokes_and_closes_without_stopping_daemon | 1真实集成通过 | bridge.log |
| protocol schemas --check / Python唯一生成器 --check | 55 schemas及Python/TS一致 | schemas.log、generated.log |
| app/plugins/cli/protocol fmt与desktop Clippy --lib --bins --tests -D warnings | 通过 | fmt.log、clippy.log |

共9个Rust入口，零忽略；其中1为父进程no-op fixture，不能计作额外动态能力。初次读错protocol resources.rs路径记录os error2，后从rg定位process_resources.rs并补精确兼容测试；不是源码缺失。identity-cleanup末尾初次数值提取正则失败，改独立逐字段提取后memory-values.log通过，未重跑生产测试或修改业务。git终态单列git-end.log。静态/调用链证据static.log、production.log、evidence.log。

### 生产链与实际观察

plugins/lib.rs实际mod process_memory；runtime.rs启动成功即以spawn manifest版本建立ProcessMeter/独立runtimeUUID，和原Child/Job一并保存在ChildRecord。resource_status只遍历持有记录、最多128、不接收外部PID、不扫描用户进程或启动工具；hubd既有鉴权ADMIN_STATUS装配该结果，native resources/snapshot按当前安装版本映射。无新增Operation/event/自动轮询；memorySupported来自daemon memory_supported，不按宿主系统猜。

process_memory.rs的ChildMemory记录原PID/handle/version/runtimeUUID，读取前后try_wait并核身份；Windows调用已有win32job2.1.0安全get_process_memory_info(raw Child handle)，无OpenProcess按PID重开、新unsafe或新依赖。已读缓存utils.rs确认直接GetProcessMemoryInfo并分别取WorkingSetSize/PeakWorkingSetSize；此依赖内部既有unsafe不等本批新增unsafe。CPU仍Job树累计时间，内存仅owned-process。ProcessMeter命中1Hz缓存前先验Child活性与完整身份；失效清current/peak/scope，CPU查询失败只清CPU，保留这次真实内存。native memoryState独立于CPU warming-up/unknown。

真实32MiB Child分配后current=40,157,184字节；释放后current=6,651,904字节，peak=40,210,432字节。源码测试断言peak不回退并正常quit/wait；本轮另外从实际日志数值断言current下降且peak>=释放前current，见memory-values.log。版本/UUID/otherChild不匹配拒，退出后两值null。该测试没有强制所有平台allocator释放均必降的通用保证；本次Windows实际下降有证据。

metrics两真实测试验证：Job CPU实际累计1093ms、约99.239%，首样本percent null但内存真、1Hz缓存值/采样时刻一致、错Child/退出清值；无CPU Job查询失败时current/peak仍真，缓存前改版本/runtimeUUID拒并清两值。150%仅人工单调时间/累计CPU算术，不宣称实测150%负载。

真实bridge本轮实际安装/启动后断言current>0、peak>=current、scope owned-process、memoryState available、memorySupported true，沿用真实CPU/调用/目录隐藏/升级回滚/持久化/重启生命周期；current升级而旧runtime仍运行时两个内存值均null且runtime-version-mismatch。原daemon复用退出不误停与正常管理stop链保留。

协议peak_working_set_bytes/memory_scope/memory_supported均Option默认None并省略序列化，旧样本roundtrip逐值完全一致，唯一Schema/生成同步；未运行旧daemon二进制联测。工作集包括shared/private驻留页，不是独占物理占用或子进程树总内存；峰值是该进程生命周期峰值，绝不冒充当前。osStartedAtMs仍null，spawnObservedAtMs只是宿主观察。Mac无CPU/memory动态证据，本机已安装target仅x86_64-pc-windows-msvc，未下载/跨编译，不用fmt代Mac类型验证；不据此断言外部无Mac runner。

### 收束与限界

memory Child41872正常quit/wait exit0；metrics真实Child47576及测试内other/算术Child按自身句柄start_kill+wait。bridge hubd49792与restart44936走本轮管理stop并wait；结束对已输出41872/47576/49792/44936四PID只读核均absent。未输出的其他Child由测试生产wait链证明收束，不编造逐PID清单，不处理旧进程。全部fixture保留target，未触用户c04/7AF3/417x/OSstore/用户数据，无GUI/browser/Chrome绕策略/下载清理提交。

128边界大负载、真实安全API失败注入、Mac/GUI与OS创建时间不在本次通过范围。未新增确定代码阻断，现有隔离门仍关闭。仅独立报告/日志与授权target构建，reviewer-target窗口立即释放，整08仍未完成。



## 2026-11-15 普通原生最终冻结索引与候选流程：独立只读核验

结论：冻结索引可信，可作为后续固定candidate的原生输入基线；未发现确定路径/权限/身份错误。本轮没有Cargo、候选复制或GUI，不占编译窗口，不将静态预flight当实际候选构建或配置动态验收。

机器索引SHA77C6DB2F5A06B0871C4B929416623C8893BA31CA0EC34EF3DE0DA20D9816C9A5，冻结文档AC5E44BD825C4E984B3A46220ECF6BD42A0CCD4E44F3EECB074980289E9656CC，收据C482F50D02AB8DEFD4286BBCF8D025A69856C7F7797D2D156151CA29891F1741与Lead参考一致；矩阵F116FAF7…、合同7E1E5623…也逐字节一致。日志统一logs/plan08-review-native-final-：read.log、metadata.log、hashes.log、config.log、start/end.json、end.log。

独立Python仅在内存规范化路径、读取文件SHA，复核开发269与reviewer343条→269唯一集合完全相同，重复路径的hash无冲突。索引hashes等于独立终态；仅已授权provider/fixture刷新，其余267与开发冻结一致。按明确算法UTF8(json.dumps(pathToSHA,sort_keys=True,separators=(',',':'),ensure_ascii=False))、无末尾换行重算：176项source/root-lock/schema/SDK聚合C6E3FABD5C2EBF8CEAB41EE647CCC39E0EF0873338328CDE4AF452BB45586334；79项vendor聚合351287F0895A8E9D1BB28BE7B0FC402BF1C2C9E57C7B67BDBB915DDA056723E5，均一致。所有269实际文件逐SHA匹配，postBuildHashes265项全部匹配；另加2配置和收据/文档等共275路径起止无漂移。只说明索引覆盖集，不冒全仓/外部缓存全冻结。

新增静态读取.cargo/config.toml=A536C593BDBF4D55380A5332A3C1CA2F2C77E680DE571FBA5C3B738C854DA018、tauri.conf.json=18BD7C7382A395F47CB893B887C0FC821B248D0DE778EF1CF5CC9BE8253F2765，与currentOnlyBuildConfiguration一致；它们不倒签进原269动态门禁。.cargo默认target确为c04-target，故候选必须显式CARGO_TARGET_DIR=reviewer-target，冻结步骤已有明确覆盖，不能省略。root dev1/test0无incremental、CLI/app default空且test-hooks非默认；未来desktop显式feature，非靠Clippy或旧exe。

Tauri inline capability仅main窗口snapshot/execute与事件listen/unlisten，无shell/fs/http插件权限；build.rs只desktop生成这两个command权限。CSP frame-src none及lib固定require_ui_isolation拒绝保持，未发现环境变量旁路。main使用current_exe同级hub，已有CLI daemon sibling路径，WebView数据位于本轮HUB_HOME/desktop/webview；主导航白名单和newwindow Deny保留。frontendDist指向../../web/hub/dist、无devUrl；只读已缓存tauri-codegen对应分支确认无devUrl时走EmbeddedAssets目录，不是静态声明就证明当前exe嵌了最终F。debug_assertions仅既有Windows子系统属性，本轮不把Debug构建说成Release或已实测GUI。

候选流程静态可执行：须先Lead指定最终F完整source/assets SHA与串行窗口；运行两条精确locked/offline/-j1命令、已有reviewer-target/cargo-home、默认CLI无hooks和app desktop；source/assets/config前后核验，完整stdout/stderr、工具链/features/profile、三exe源路径/size/SHA收据。新UUID acceptance普通复制、拒旧路径/未知占用、不hardlink、仅新副本readonly并校验单链接，7AF3不覆盖；生成receipt不等验收。当前receipt frontendFinalIdentity/finalDesktopCandidate为空、candidateBuilt/guiExecuted=false/UIgate disabled，准确。

后续独立候选验证须继续明确保留：spawn前核三exe和manifest/assets固定身份，运行中核实际PID/image/starttime及所用同级hub/hubd和嵌入资产证据，退出后再核副本/保护路径身份并收束自有Child；manifest关联本轮build日志与完整F hash表。文档步骤4/6/7已有身份与后续验证入口，本报告不替代未来具体执行订单或将其标为已执行。真实GUI/WebView双门、Mac、OSstore、公网GitHub及整08仍欠，无新硬scope扩张。

本轮仅独立报告/日志，无业务/主矩阵/锁/冻结文档/索引修改，无候选复制/启动/浏览器/用户进程或数据/系统store/下载清理提交；无测试Child或编译窗口需要回收。



## 2026-11-15 前端12–15合并独立复验及16静态剩余

本轮以08:48:31最终源码/资产为准，不混用12–14旧bundle。资源展示可在Node/静态范围接收；语言、存储、目录各有下述确定P2，尚不能整体接收本批。阶段16单独列已知待接线，不将其伪称本批已实现或要求开放UI门。无Cargo/native回归/浏览器/GUI。

### 身份、设计系统与门禁

React19/Vite SPA，自有@hub/ui共享组件与CSS变量tokens/暗色主题；无Tailwind/shadcn迁移。已读AGENTS、Refactoring UI及audit/antipattern参考；本轮无1280/375真实渲染，视觉仅静态，不新增WCAG硬scope。完整日志前缀logs/plan08-review-frontend1215-。

start/end.json记录57项相关源码/资产/root配置/lock/合同，起止零漂移，identity.log保留git status/diff stat。JS index-CvEFFczu.js=8C8CC245DC0DF940400BF8FBB1D33809EA92040DD84A084BAA113516DCABA1F0；CSS index-C7T36h1w.css=9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8；合同7E1E5623AEB1A64409E43E11DF966307F1840554ABC3914290F61623F68A2AC0。Node父与pnpm exec子均22.14.0，pnpm9.15.5，PATH已固定，TEMP/TMP target。

| 独立命令/操作 | 结果 | 日志后缀 |
|---|---|---|
| pnpm --filter @hub/desktop-ui test | 143/143，零skip | hub.log |
| pnpm --filter @hub/ui test | 16/16，零skip；SSR/纯校验等，不是16浏览器E2E | ui.log |
| desktop-ui typecheck、@hub/ui build（仅tsc --noEmit） | 通过 | type.log、ui-type.log |
| root fmt:check/lint | 通过 | fmt.log、lint.log |
| 内存脚本导入生产语言/storage/catalog controller/helpers，deferred负例 | 探针成功，复现下述故障 | probes.log |
| 生产ToolResourcePanel/StorageUsagePanel中英SSR及生产parser | 探针成功，资源断言通过并复现存储/16未接线 | ssr.log |

没有重build dist、写业务测试文件。语法/路径试探失败未变源码；生产探针脚本经stdin执行，不新增工具执行器。read.log/findings-source.log保留调用链证据。未运行React DOM或实际native/SQLite。

### 确定P2与最小修复/复验

| ID | 位置及生产可达条件 | 独立证据/最小修复方向 |
|---|---|---|
| F1215-P2-1 语言旧session事件可回滚新语言 | language-preference.ts:184/189先resetForSession再判seq；App.tsx:759在applyHubEvent(:782)前直接消费事件。tauri-provider.subscribe只校验shape，SnapshotLifecycle调用onEvent前不筛session。新session seq10已为en，迟到旧session seq2 zh会被视作切session并写selected/persisted=zh、status=saved。 | probes.log生产controller复现；当前provider/session应由可信snapshot/lifecycle确定，旧session语言事件不能自行重置权威。最小回归：生产事件回调new snapshot→old session event，语言保持en；同session递增事件仍可更新。 |
| F1215-P2-2 跨session未知保存无法显式恢复 | language-preference.ts:131–157只允许unresolved.token.sessionId等当前snapshot；resetForSession(:356)保留旧unresolved。A保存超时unknown→B可信snapshot显式query成功后仍unknown，beginSave永远拒；App刷新按钮正调用此路径。 | probes.log：A token fail offline，B explicitConfirmation zh仍unknown且无法重试。保留draft，允许当前权威session的显式成功查询关闭旧session不确定状态，不接受旧回执；最小复验新session query后可明确重试且late A receipt不覆B。 |
| F1215-P2-3 存储TTL丢失最后观察/快照来源不自动过期 | storage-usage.ts:59–78中result超5秒直接丢弃并退回snapshot；首次storage.usage即时完成后App(:989–1051)不刷新snapshot/无事件，原snapshot可仍not-measured。App:1025单次timer触发后UI反而显示“尚未统计”。另仅snapshot提供fresh观察时没有任何TTL timer，闲置不render会一直显示fresh。 | probes与ssr.log：成功receipt在1001ms为complete，到6001ms变not-measured，生产StorageUsagePanel中英均显示尚未统计。保留同代最后receipt并标stale；以当前选中观察finishedAt驱动可清理的本地timer（snapshot也覆盖），不能联网poll。最小复验首次测量→5秒保留stale值、snapshot fresh→5秒自动stale、较新snapshot失效优先、旧late scan不覆。 |
| F1215-P2-4 显式目录读取早于未知终态也会解锁写入 | catalog-actions.ts:18以operation.startedAt和最后readAt比较。App目录“重新读取”只disabled={pending}(:3445)，写仍在途时可读；读后写才timeout/unknown，startedAt早于readAt使hasUnconfirmedCatalogWrite=false，可再次写，未按未知结果显式确认。 | probes.log：write start1000→显式read1500→timeout2000，生产helper返回false。需以未知转入代际/结束时刻和对应provider/session的后续显式read token确认，不以开始时间或跨session全局时间戳解除。最小复验read在write pending期间成功仍不得解除之后unknown；unknown后当前代成功get才解除，无自动重放。 |

P2-1/2为生产controller+静态App路径，未伪称实际OS会话竞态已跑。P2-3首次receipt过期为实际SSR/生产选择函数实证，snapshot-only时钟缺口为App静态确认。P2-4为生产helper与真实按钮可达顺序，未向真实服务重复写。

### 模块已实现与证据限界

语言：App native初始化不从localStorage覆服务，settings.set-language即时无UUID，controller同步防重，receipt严格language-updated/restartRequired=false，同sessionseq/编辑代际保留、旧snapshot overlay、unknown显式query、demo/旧capability local标签已接。错误null不假保存；但上述跨session两P2未闭，且UI成功不代表OS托盘显示验证。

资源：App详情实际挂ToolResourcePanel，手动snapshot刷新有同步pending和1秒节流，无后台流/暗start。current/peak分别显示B，memoryState独立CPU；CPU0/null/warming、owned-process-tree/单核可>100与最后sample stamp正确，OS start null不替spawn。独立生产SSR中英均验证CPU150%、CPU unknown时current1000/peak2000仍展示、owned-process及OS时间不可用。memorySupported来自daemon字段，未按浏览器host猜。展示工作集含shared/private、非独占物理；不是新native17实测或真实DOM布局。

存储/详情：实际StorageUsagePanel接storage.usage即时分支，无path/opID/台账、不自动GC；6固定scope、logical-per-path/非物理/非整个home、partial observedBytes和unknown非0文案基本准确。序号/provider/session漂移的晚scan被production coordinator丢弃已deferred验证；GC后需用户显式统计。tool configuration未声明编辑Schema文案不冒工具无私有配置。TTL上述P2必须修。

目录：Add页catalog.get/provider受控来源add/remove/refresh/pref/install已接真实Operation路径，sourceId+observationId+toolId+version精确安装和fresh ready/platform/installable检查；provider数组顺序保留，hidden有恢复、偏好toolId共享。current读取context provider/session/sequence与generation防旧full get，本轮deferred验证旧seq不apply；显式get不联网，refresh才Source查询，snapshot事件触发本地get不是后台公网扫描。source删除不发uninstall、不改安装来源；refresh completed且output.status:error被生产feedback显示保存失败观察warning，成功空/未刷/陈旧/失败文本分开。未知写恢复仍受P2-4阻断；本轮没有真实CLI/公网安装。

### 阶段16真实剩余（已知未接线，不冒本批失败）

model.ts HubUiContributionDescriptor仍kind:'panel'，无placement/eligibleToolIds；desktop-contract.ts:1226仅旧panel精确7字段，:1256 customUi仅enabled/contributionsError。生产native最终snapshot增加nativeImplemented/isolation/contributionSource，新descriptor增placement/eligibleToolIds。独立parser探针确认新panel也拒，甚至uiContributions=[]但当前customUi对象存在仍使mapDesktopSnapshot拒绝。因此当前bundle不能直接当最终native组合已兼容；这是必须先补的16接线，不是为了打开UI门。

最小待写：同步三kind discriminated union与受控descriptor/customUi字段，保留all-kinds/legacy-panels/unavailable语义；真实App按placement分别展示禁用panel/主菜单/tool_context入口，仅eligibleToolIds目标可呈现并保留ownerVersion+toolContext版本；旧daemon字段缺失兼容，error不假fallback成功；为新native完整snapshot加parser/生产入口回归。当前UiContributionList仍统一面板标题、无kind/target处理；UiContributionHost未挂App，父桥/公开UI门仍关闭，不应在此批偷偷放开或宣称真实iframe完成。

### 收束

门禁均已退出；独立stdin Node49704/38828结束只读核absent，deferred Promises均settle，无port、长期timer或测试server。现有App TTL timer未由本轮启动，未执行GUI。无Cargo/c04/7AF3/417x/用户数据/OSstore/下载清理提交，无业务/测试/锁/合同/主矩阵/前端report改动。普通原生历史接收、前已关闭P2保持；本批4项P2及16接线待闭，真实GUI/平台/整08未完成。



## 2026-11-15 前端12–15四P2定向复验及16/17真实snapshot合同

原F1215-P2-1/2/3/4在本轮生产controller/helpers、静态App接线范围关闭；新增F16-P2-1严格kind校验缺口仍需最小修复。普通桌面F暂不建议固定为最终candidate输入，先修此单点并冻结新source/assets；不是要求重跑native或开放UI。真实iframe链仍未完成，普通disabled入口与完整iframe功能分开。

### 起止身份与独立门禁

以当前identity.log冻结为准：App A7F8824BCCBCB5C878AE8315364EE045B06666EAF743B9B3573922D175535CED；desktop-contract13C9C735427CEE12F63BB00C1E7457AA8912EF4DCD7322EE3141C606DF7F38D5；JS index-DsXAbS1h.js=A2D11C636214D1B5360F646B3651423F6DAF5340D41013F492E7E2690C3D1E05；CSS C7T36h1w=9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8。63项相关source/assets/config/lock/fixtures/合同起止无漂移；另逐文件核native-final-index269项全部一致，未Cargo。完整证据logs/plan08-review-frontend1215fix-{start,end}.json、identity.log。

Node父/子22.14.0、pnpm9.15.5，target TEMP/TMP。hub150/150、ui16/16零skip，typecheck/ui tsc --noEmit/rootfmt/lint均通过；日志前缀plan08-review-frontend1215fix-，后缀hub/ui/type/ui-type/fmt/lint/node.log。没有重builddist。SSR/校验/Node MessageChannel测试不是浏览器E2E。

### 四原P2关闭证据

1. P2-1关闭：App先applyHubEvent，再applyCurrentLanguageEvent过滤duplicate/newSession/与snapshot session及seq；controller事件不再reset不同session。独立原负例B seq10 en→A seq2 zh保持en；同B seq11仍正常。生产helper动态＋App:785–800静态确认，不冒真实OS事件竞态。
2. P2-2关闭：unknown token可由当前权威snapshot的显式成功查询解除，不再强制旧token session相等；A offline unknown→B普通snapshot仍unknown→B读取失败保持unknown→B显式成功保留en draft/dirty并可再次save。late A receipt不覆B。App refresh经原snapshot request/lifecycle防旧读取提交，控制器只消费其当前snapshot；本轮未单独执行完整React hook的跨provider点击序列，不夸大为组件DOM覆盖。
3. P2-3关闭：同provider/session最后receipt即便超过5秒仍保留并stale；seq变化标stale而非丢数值。production scheduleStorageUsageExpiry支持snapshot-only观察，计时回调只更新本地clock，返回clearTimeout cleanup，App effect真接:1898。独立假时钟验证delay/触发/取消、0不变未知、超时保最后值、晚scan seq变不apply；未真实等待浏览器时钟、无网络poll。provider/session切换旧receipt不再被选择，effect有清理，不声称已做真实卸载DOM验收。
4. P2-4关闭：CatalogUnknownWriteFence在显式get发起时记录未知operation→generation；App loadCatalog真实调用beginExplicitRead，只有当前read coordinator onResult调用finish，失败无解除。独立pending-era get在unknown后才返回也不能解锁；失败/不同provider不解锁；unknown后同代成功显式read才解除。无自动重写。生产deferred/fence证据统一probes.log。

### 原始native snapshot与禁用三位置

三份web/hub/test/fixtures/plan08-native-snapshots JSON实际字节与授权target原件逐字节一致，SHA分别offline2FAE3F30…、initialBF1D36D4…、observedB75E0A3E…；receipt948766B9…、producer.rs809992AD…也精确匹配。只读这三文件/receipt/producer，未读fixture home/run/endpoint，未执行producer。PROVENANCE保留原生产序列化来源，长期测试读仓库副本不依赖target。

独立调用TauriHubProvider.getSnapshot→生产parser接受完整原字节，不手工补键：offline customUi3字段/空贡献，connected5字段/各6贡献；deepEqual核customUi、language、storageUsage、catalog、resourceMonitoring、tool.resources/configuration及三kind descriptors。offline catalog.error.code=storage_error保留，不变空成功。第一次探针误把error对象断言成字符串失败（native-json.log保留），修正仅探针后的native-json-corrected.log全部通过，不是修业务使绿。

unknown/secret注入customUi和descriptor，以及错placement均拒绝；但下述未知kind+null组合仍漏。旧panel/legacy映射和unavailable回归由本轮150suite覆盖；没有全局放宽extra keys。

实际App主界面挂main-menu，工具详情分别挂panel与tool-context（传当前tool.id/version），插件详情panel；生产UiContributionList按placement与eligibleToolIds筛选。六项三kind原始descriptor的中英SSR分别确认禁用button、正确标题、无eligible目标时不渲染。新Host父侧typed mount含kind/ownerVersion/toolContext，校验eligible、receipt owner/frame/session/kind/target版本；App未挂Host，不能说真实mount已发生。

### 新F16-P2-1：未知kind加null placement穿过strict parser

位置desktop-contract.ts isUiContributionDescriptor约1299–1318：expectedPlacement在未知kind时为null，直接比较value.placement===expectedPlacement，缺少kind白名单/expectedPlacement!==null。以真实initial JSON仅替换首descriptor为kind='unknown-kind',placement=null,eligibleToolIds=[]，生产guard返回true、TauriHubProvider.getSnapshot成功；mapUiContributionDescriptor又把null fallback为tool-context，保留非法kind。完整复现kind-negative.log。

影响为畸形/未来不支持native响应未failclosed且被错误归类；当前冻结native只产合法kind，且mountable仍false，没有权限提升或真实菜单执行证据。不据此夸大安全失陷。但本任务明确要求严格三kind合同，建议修复后再固定F输入。最小修复显式kind三选一或expectedPlacement!==null；最小回归unknown kind+null及unknown kind+合法placement均拒，现有三份原始快照保持通过，生成新bundle并给hash。

### 16仍未完成与边界

信息性toolId握手**尚未实现**：ui-contribution-bridge challenge/connect消息只有channel/version/type/challenge，不含toolId；toolContext只留父侧typed mount与receipt，native binding/nonce/session/version/host/token未流入iframe。此为以后启用tool_action页面所需的最小信息性握手扩展，不能为此现在开启gate。Host仍未App挂、公开ui.mount/request固定unavailable，CSP frame-src none；真实WebView功能/安全双门、导航和跨frame、GUI/OS/Mac/公网仍未验。普通disabled三位置已写，不等完整iframe交付。

### 收束

本轮stdin Node24604/37040/15240/20132结束均absent；deferred已settle，假clock只本地函数且cleanup验证，无测试服务器/port/长期timer。无Cargo/原生重复门禁/浏览器/Chrome绕policy/用户c04/7AF3/417x/数据/OSstore/下载清理提交；只独立报告/日志，未改源码/测试/锁/合同/矩阵/前端report。四旧P2关闭，新单点严格校验待修，整08未完成。



## 2026-11-15 F16最终定向复核：strict kind与信息性toolId

结论：F16-P2-1关闭；信息性toolId握手已实现并通过独立Node MessageChannel证据。当前F可作为**普通桌面、UI门关闭**的固定candidate输入，等待Lead另发具体组合窗口；这不是candidate已构建/GUI或完整Plan08接收。原四P2关闭结论保持，无新增确定阻断。

### 身份与门禁

以10:08:07+08冻结清单为准，独立逐条核62个冻结文件SHA全部一致（含source/test/config/README/report08/三原JSON/assets），另55项相关输入独立起止无漂移；freeze-check.log与start/end.json、identity.log完整保留。JS index-Co21srPC.js=07F8403C81661651006932188F0422F2D878844B0E9EAA99B6D873851B311193；CSS index-C7T36h1w.css=9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8；native-final-index SHA77C6DB2F5A06B0871C4B929416623C8893BA31CA0EC34EF3DE0DA20D9816C9A5保持。没重跑无变更native/ui suite，未Cargo/重builddist。

Node父/子22.14.0、pnpm9.15.5；hub151/151零skip、typecheck、rootfmt/lint全过。日志统一logs/plan08-review-f16final-前缀：hub/type/fmt/lint/node.log，独立探针probes.log，静态source-review.log。report08整篇历史Prettier差异不新增功能阻断，不重排历史；.prettierignore仅精确原样三JSON，保证字节来源，rootfmt实际通过。

### strict kind原负例

从真实native initial原JSON只修改descriptor：unknown-kind+null、unknown-kind+tool-context、panel+main-menu、tool_action+panel，均经TauriHubProvider.getSnapshot→生产parser拒绝。expectedPlacement===null现在显式false；mapper未知kind也throw，不再默认成tool-context。已验证legacy panel省placement/eligible仍补panel/[]，不是全局放宽。

三原JSON与target授权原件逐字节一致，SHA offline2FAE3F30B9FCFB6F2B7E0C2E6702874AAD3C264D13810888AFDB3ADDA576DBD0、initialBF1D36D432F258D41DC2C71B779ACA4E684D17AE957F42F5389839D990C51743、observedB75E0A3EC30EC05CBF3E3F6722FF80C3911474ECE4B66A49643B27F0FFDEC513，生产provider完整接受、customUi和三kind deepEqual，secret注入拒。没有读取fixture home/run/endpoint或执行producer。

### 独立真实MessageChannel与静态接线

独立stdin驱动直接实例化生产UiContributionBridge，分别panel/menu/tool_action，使用node:worker_threads真实MessageChannel而非伪port。action challenge精确字段为channel/version/type/challenge/toolId，toolId来自已验证receipt.toolContext.toolId；panel/menu无toolId。connect仍精确channel/version/type/challenge，ready/port-ready协议不变。

抓包精确键比较及值检查确认无binding/native nonce/session/ownerVersion/contextId/owner/toolContext/host/token；消息version:1是公开桥协议版本，不是native工具版本，不能误称“消息完全无version”。每kind均发送带自报toolId的catalog.describe被拒、native adapter零调用；合法请求成功且adapter收到的binding与原receipt.binding同一引用、params只有capability，信息性toolId不参与授权或替换上下文。三个bridge finally dispose，port关闭、超时timer清理，合法/非法结果均有界等待。

README challenge/ready/connect/port消息与本次实现一致。旧README取消权说明不在本批扩写，先前关闭的native UUID归属证据保持。生产Host父侧仍验证mount输入和receipt kind/版本/context，App三位置disabled且Host未挂；公开ui.mount/request固定unavailable、frame-src none静态保持。握手扩展只完成源码/Node层，不代表真实iframe初始化、安全隔离、导航、跨frame和GUI已验。

### 候选判断与收束

本轮未发现阻止**禁用自定义UI的普通桌面F**作为候选固定输入的确定缺陷。下一步应由Lead将这套F完整源码/assets SHA和native索引绑定后发串行组合窗口，沿已有reviewer-target三exe/新UUID只读副本/源与产物前后收据流程；本轮不提前执行复制/构建或用旧exe补候选。

独立Node43060结束只读核absent；测试套件/类型/格式/lint均结束，无server/长期port/timer，无用户c04/7AF3/417x/数据/OSstore/浏览器或Chrome绕策略/下载清理提交。只写独立报告/日志，未改源/测试/锁/合同/矩阵/前端report/vendor。真实WebView双门、GUI/关窗托盘/系统账户store、Mac/公网及整08仍未完成。

## 最终普通桌面 candidate：独立只读身份验收（2026-11-15）

结论：可接收“构建身份固定、尚未运行候选”。未发现本轮身份链的确定阻断。此结论不是产品执行、Windows GUI、运行资产加载或完整 Plan08 验收。本轮未执行 Cargo、产品、候选脚本或浏览器，未改变候选属性。

候选根：`target/acceptance/plan08-e25a193d-8c44-40c4-a922-c5733d266782/`。

|副本|实际 SHA256|字节数|
|---|---|---:|
|bin/hub.exe|826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED|23036928|
|bin/hubd.exe|5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3|22999040|
|bin/hub-app.exe|FE721AEF76B99FBE0482D9D786C0D9658B8B4C828447B3F830E001A3172B519C|32563712|

manifest.json SHA03AD3FFDDF6E75B2DF7D6104C008CBE41FCDD79A601E8E3EDFE70277FFB47801；final-receipt.json SHA1E1F4CC5D47D9C6346C42C2FAB17D717D0819C8B319EE752BD3A56F9D902A739；外部 plan08-candidate-final-closeout.json SHAA0301314100819296E66E262D316868AF584B9226C5B96616765D8CC27D1D95E。逐文件验证 receipt 链实际 SHA、路径位于目标根内及外部自哈希安排，无循环自证。

### 输入、构建和复制证据

独立读取实际文件重算 manifest/inputs 387 项聚合 FB0F119920AE4D6986504BCDF7B7A9EF60289C2F983201DDAA6CBB66782097C2，算法为 UTF8 JSON sort_keys=True、separators=(',',':')、ensure_ascii=False、无尾换行。F62及完整dist三文件集合一致。387只是本次观测集，不冒原269动态门禁；176 source/root-lock/schema/SDK聚合 C6E3FABD5C2EBF8CEAB41EE647CCC39E0EF0873338328CDE4AF452BB45586334，79 vendor聚合351287F0895A8E9D1BB28BE7B0FC402BF1C2C9E57C7B67BDBB915DDA056723E5均独立复算匹配。native-final-index保持77C6DB2F5A06B0871C4B929416623C8893BA31CA0EC34EF3DE0DA20D9816C9A5。451项实际source/assets/config/candidate/receipt/log起止零漂移。

F冻结日志SHA73BBDD489CB431A471050273FAF28D83CB2A206621707B3245C1104AA953BE3F；JS index-Co21srPC.js SHA07F8403C81661651006932188F0422F2D878844B0E9EAA99B6D873851B311193；CSS index-C7T36h1w.css SHA9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8；index.html SHAD1227DAF45434DCF8DE396DEDD530D0DCA3DACE269E07022198698AB923E1593。

只读完整构建stdout/stderr合并日志、命令receipt和actual feature tree：CLI通过scripts/cargo.py build --locked --offline -j1 -p hub-cli --bin hub --bin hubd，app通过相同封装及--features desktop --bin hub-app。两者waitExitCode=0，CLI默认无test-hooks，app default/desktop，无test-hooks，本地Wry0.53.5 vendor。记录Python3.14.4、rustc/cargo1.89.0、Windows x86_64-pc-windows-msvc；F Node22.14/pnpm9.15.5。构建子环境显式CARGO_TARGET_DIR=reviewer-target覆盖.cargo/config.toml默认目标，dev debug1/test debug0/incremental0/offline；未release、未tauri dev、未前端重建。app日志有既有Wry mismatched_lifetime_syntaxes警告，不称零warning。构建进程由producer持有并wait，日志同时接stdout/stderr；本轮没有重执行这些命令。

三副本实际hash/size均等源，ReadOnly属性成立，samefile=false、文件ID不同且candidate nlink=1；源Cargo产物nlink=2为既有deps硬链接，未修改。普通copy2副本与新副本只读设置符合记录，不将源nlink2误判候选硬链接。

### 未运行状态与后续边界

owned/reused预备目录无文件，reuseReady=false；normalLaunch.prepared.ps1固定throw，Process.Start仅注释，未执行。脚本exe直指candidate/bin/hub-app.exe；子home/temp/WebView profiles位于target候选fixtures，清除调试浏览器参数，无CDP。静态路径不代表这些环境变量或WebView实际运行效果已经验证。

candidateBuilt=true；guiExecuted=false、anyProductLaunched=false、runtimeAssetsLoadedVerified=false、customUiGateEnabled=false在manifest/final/closeout一致。矩阵SHA3BA9D2132DADD5835DC1B49124CACF3741EDAD4D6FFF4444C4C6F18D7F62EFC0如实记录已构建未运行。公开UI unavailable、frame-src none、Host未App挂及上一轮F限定接收保持；不因candidate存在声称iframe功能或安全完成。

后续需要实际运行前、运行中、退出后核加载image/native sibling/runtime assets，再按另行授权完成真实GUI/托盘/退出及平台环境验收。可靠iframe启用路径与安全双门仍未完成，Mac、OS账户store、公网GitHub等未验保持；本轮未新增业务缺口，也未将环境待验改称未写代码。无产品Child、无需要回收的长期进程，不占Cargo窗口，未操作旧进程或保护产物。

### 独立日志

- manifest/receipt/目录只读核验｜通过｜docs/plans/reports/logs/plan08-review-candidate-read.log
- 完整构建日志/命令/features/recipe读取｜通过｜docs/plans/reports/logs/plan08-review-candidate-build-read.log
- 独立逐SHA/size/fileID/nlink/receipt校验｜通过｜docs/plans/reports/logs/plan08-review-candidate-hashes.log
- 聚合/dist集合/features/451项起止核验｜通过｜docs/plans/reports/logs/plan08-review-candidate-final-check.log
- 起止身份｜已记录｜docs/plans/reports/logs/plan08-review-candidate-start.json、plan08-review-candidate-end.json
- git status --porcelain=v1｜通过（状态记录，不表示工作树干净）｜docs/plans/reports/logs/plan08-review-candidate-git.log
## 正常候选首次原生窗口尝试（2026-11-15）

本轮在Lead明确的新授权下，仅直接ProcessStartInfo启动一次固定candidate hub-app.exe。原拒绝receipt仅为独立Chrome+CDP，未显示禁止本次正常HUB；本轮未执行Chrome/CDP/调试注入/重构建/第二次产品启动。此前candidate未运行收据保留不改，本节记录新的运行事实。

正常启动未被策略拒绝。实际PID41200，startTime2026-11-15T02:45:49.2258088Z，OS ExecutablePath为target/acceptance/plan08-e25a193d-8c44-40c4-a922-c5733d266782/bin/hub-app.exe，SHA FE721AEF76B99FBE0482D9D786C0D9658B8B4C828447B3F830E001A3172B519C；HWND7411436，标题HUB。约1450ms发现窗口，不能称健康首帧时间。

专用fixture为target/test-tmp/plan08-normal-gui-3c3f7ed7-ae10-4c79-95d4-54de2420002b，home/temp/profile及examples/rust-daemon源码副本均在此新根。源码副本未宣称是可安装包，未安装。子HOME/HUB_HOME/USERPROFILE/APPDATA/LOCALAPPDATA/TEMP/TMP及WebView profile均隔离，移除调试浏览器参数和外部HUB endpoint/token；未执行candidate prepared脚本。原387输入加三exe及manifest/final receipt共392项启动前/运行中/退出后一致，三exe仍ReadOnly，原manifest03AD3FFD/final1E1F4CC5保持。运行页资产字节未读取，runtimeAssetsLoadedVerified仍false。

首次UIAutomation仅一个空Pane；后续同HWND/PID只读16个Pane，包括WebView“ HUB · 工具控制台 ”，没有可操作按钮、链接、表单或健康文字。未点击、输入或猜坐标，也未通过CLI status/native查询预热。仅PrintWindow绑定该HWND/PID截图，没有截取整个桌面或其它窗口；图位于fixture/hub-window.png。实际截图可见中文浅色工具库、六个导航文字及添加工具入口，但显示“独立模式”“桌面服务”“当前桌面服务未提供持久目录偏好”“未报告自定义界面清单”。这些视觉事实不能证明已连接健康、入口可交互或真实新native合同已到达。观察到的直接Child为EdgeWebView，没有本轮观察到的hubd；不能由此确定启动失败的具体原因或断言daemon从未短暂启动。当前健康冷启动验收未通过证据门，需后续诊断；本轮不重启刷过。

执行器两次只读身份guard失败已保留日志：初始Process.Start后MainModule读取竞态导致process.json image=null，而原launch transcript稍后已得到正确image；后续临时路径字符串转义造成比较失败。均未触发产品重启或窗口输入。最终通过Get-Item.FullName+OS Path+精确startTime复核正确。此为执行器问题，不冒产品身份变化。

所有业务smoke（六视图导航、语言保存、local来源/安装、SchemaForm调用、目录偏好、插件设置、存储/资源）、1280/375、暗色/英文、托盘/取消退出/隐藏恢复均未验。截图1942x1256仅本次窗口像素，不替代目标视口布局验收。不能从按钮绘制推按钮可用，不能从截图内容推runtime字节加载身份。

无可靠UI退出控件及托盘PID绑定，未尝试关闭隐藏。按本轮归属有限强制回收app并wait，随后记录的六个WebView后代自然结束：20796/41452/23808/19152/49416/42732，逐image/startTime限定。清理枚举发现外部输入法SGTool.exe PID4644后首次guard停止；最终明确排除该外部集成进程，不操作、不遍历、不回收，不能声称所有系统关联进程均被清理。没有hubd Child需CLI stop；未使用用户daemon。强制回收不是正常退出/托盘通过。

正常候选窗口已实际启动并绘制，但当前无可操作UIA与健康连接证据，GUI业务和运行资产加载仍未验；未定位可确认代码根因。整08、iframe安全门、Mac/OSstore/公网仍未完成。

- 候选身份+一次正常启动｜通过｜docs/plans/reports/logs/plan08-review-normal-gui-launch.log
- 初始metadata守卫｜失败（执行器）｜docs/plans/reports/logs/plan08-review-normal-gui-cold.log；关键原文identity changed
- 路径比较守卫｜失败（执行器）｜docs/plans/reports/logs/plan08-review-normal-gui-cold-followup.log；关键原文identity changed
- OS image/startTime/HWND及运行中hash｜通过；健康/可操作控件未验｜docs/plans/reports/logs/plan08-review-normal-gui-cold-verified.log
- 单应用PrintWindow截图｜通过（仅视觉）｜docs/plans/reports/logs/plan08-review-normal-gui-capture.log
- 首次收束守卫｜停止且未kill｜docs/plans/reports/logs/plan08-review-normal-gui-cleanup.log；关键原文unexpected descendant image; no kill
- 有限自有Child收束+退出后392项hash｜通过（强制退出）｜docs/plans/reports/logs/plan08-review-normal-gui-cleanup-final.log
- git status只读记录｜通过｜docs/plans/reports/logs/plan08-review-normal-gui-git.log
## 同一固定candidate：带原始流捕获的一次正常冷启动诊断（2026-11-15）

结论：本次在任何输入/CLI补读之前，已实证native startup完成、daemon hello-ready及snapshot返回connected；25秒画面出现原生目录偏好说明，未报告清单的初始占位消失。并非先前停留问题的根因修复，也不解释此前未捕获stderr的运行。没有改冻结字节，不能由一次新成功断言启动竞态不存在。

本轮是Lead新授权的增加stdout/stderr观测诊断，仅一次app启动，无Chrome/CDP/debug flags/注入/CLI status预热/前端重建。隔离根target/test-tmp/plan08-normal-diagnostic-f1a87608-e1d5-4128-9e00-57c975314b33，子HOME/HUB_HOME/USERPROFILE/AppData/TEMP/WebView profile全部在此；没有新source安装或reused模式。参考诊断文档仅用于选观测点，未当作运行结果。

### 原始流与冷启动

ProcessStartInfo直接固定candidate/bin/hub-app.exe，RedirectStandardOutput/StandardError=true，CreateNoWindow仅隐藏console；CopyToAsync(FileStream)持续排空，无PowerShell事件scriptblock/runspace依赖。原始stdout 0字节，stderr712字节（SHA F94BD793581DA720116DEB112583279592128296C0F917EAFFF64A15630A38C9），远低于2MiB停止预算。25秒无输入观察及随后最多8分钟诊断有界，最后两流关闭。完整流保存在独立日志，不将会话标识/端点/秘密展开到对话。

app PID41636，startTime2026-11-15T03:11:30.6918466Z，精确OS路径为冻结candidate hub-app.exe；HWND2362306。初绘截图2026-11-15T03:11:31.1889626Z为白色内容区，不称健康首帧。约25秒截图03:11:55.8495713Z为中文浅色工具库，显示“这些偏好由当前 HUB 目录保存”，未报告清单占位消失。

本次stderr实际次序：startup begin；snapshot read-start/return offline sequence0；startup child-spawned PID49908；hello-ready；finished outcome=ready；snapshot-changed sequence1；snapshot read-start/return connected sequence1。所有上述记录在首次操作尝试前已经捕获，没有借助点击refresh或CLI/native补读制造连接。原始标记不含各自墙钟，因此只可定位发生在前25秒观测期，不能虚构精确ready耗时。startup begin证明本轮越过setup到spawn；snapshot return connected证明本轮native快照已完成。结合画面原生目录提示，本轮前端已获得相关原生能力；没有直接读取listen Promise或DOM状态，不能宣称逐个JS内部步骤都有独立marker。

UIA仍只有16个Pane，无可用语义控件。窗口DPI144，外框1942x1256，native client1920x1200物理像素；不将该值冒充375px或实际CSS viewport验证。PrintWindow只捕获本HWND应用内容，文件initial.png/cold25.png在本轮fixture。

### 视觉操作的安全停止

实际view_image查看冷图后，识别左侧“运行监控”，新执行器再次校验精确PID/startTime/image/HWND，记录当前rect及DPI并捕获monitor-before.png。计划点击截图内windowPixel145,478，先调用SetForegroundWindow并再次校验前台；实际前台未匹配，guard以“foreground mismatch; no click”停止，未发送鼠标按下/抬起。没有换API抢焦点或给未知窗口输入。因此运行监控、设置、存储统计及其它导航仍未验；不能把可见文字当DOM enabled。无语言/配置/安装/OS修改。

### 归属收束与身份

本轮从startup日志及OS映像/startTime核daemon PID49908（start2026-11-15T03:11:33.1996982Z），其image为固定candidate hubd.exe。使用固定相邻hub.exe在同隔离home执行stop，仅为清理，exit0；原daemon Process对象wait确认退出。该命令发生在冷启动观测及前台guard停止之后，不是预热。

由于无法安全激活前台，主界面退出/取消/托盘仍未验。执行器持有原app对象killwait，仅回收本轮已登记WebView后代，外部输入法等集成进程明确排除、不操作。最终记录的owned后代均已退出；强制app收束不能算正常退出UI通过。完整stop原始stdout/stderr已归档。

392项原387输入+三exe+manifest/final receipt在pre/during/post全部一致，三exe仍ReadOnly。app SHA FE721AEF76B99FBE0482D9D786C0D9658B8B4C828447B3F830E001A3172B519C，hub SHA826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED，hubd SHA5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3保持。原manifest03AD3FFD/final1E1F4CC5历史未改。运行时页面资产字节未读取，runtimeAssetsLoadedVerified仍false。

本次没有确定新的代码缺陷，stderr足以判定本轮setup/startup并非停留，且真实connected快照在输入前出现。此前停留原因仍未知；最小后续不是继续重启刷过，而是先解决可可靠绑定的前台人工/自动交互条件再做正常导航；只有再次实际出现停留且现有marker不足时，才考虑另冻结最小setup/listen/command-entry诊断标记。完整GUI、iframe安全门、Mac/OSstore/公网和整08仍未验收完成。

- 一次直接启动/25秒无输入/原始流持续排空｜通过｜docs/plans/reports/logs/plan08-review-normal-diagnostic-executor.log
- 完整stdout/stderr｜已捕获｜docs/plans/reports/logs/plan08-review-normal-diagnostic-stdout.log、plan08-review-normal-diagnostic-stderr.log
- 运行监控视觉点击｜未执行（前台guard停止）｜docs/plans/reports/logs/plan08-review-normal-diagnostic-monitor.log；关键原文foreground mismatch; no click
- during身份/同home正常daemon stop+wait｜通过｜docs/plans/reports/logs/plan08-review-normal-diagnostic-during-stop.log
- pre/during/post392项/readonly/Child终态｜通过｜docs/plans/reports/logs/plan08-review-normal-diagnostic-final-check.log
- git status只读记录｜通过｜docs/plans/reports/logs/plan08-review-normal-diagnostic-git.log
## 用户配合前台的普通Windows GUI验收（2026-11-15）

结论：本轮已真实操作普通candidate窗口，完成六页入口导航、英文/深色/语言持久、存储统计、显式GC、退出取消和关窗隐藏等限定步骤；发现两项确定前端合同/显示P2，其中新来源目录读取阻断安装→调用→卸载核心链。不能接收为普通GUI业务完整通过。未改任何冻结代码/候选属性；以下为新运行历史，不改旧manifest/receipt。

### 身份、隔离及执行方式

新root为target/test-tmp/plan08-cooperative-33681c99-2cd9-440e-8bcd-1394b5cd3e63。仅一次直接app启动，PID14512/start2026-11-15T06:33:14.2077275Z，HWND2952778；执行器SetWindowText将已验窗口标为“HUB · Plan08 验收”，不是产品文案或二进制改动。用户将其置前，06:33:35.5049409Z核foreground=true；前25秒无业务输入。stderr有begin/child-spawned22252/hello-ready/finished ready/snapshot connected。UIA16 Pane不用于推断按钮状态；后续均实际view_image识别新鲜PrintWindow，再核PID/startTime/image/HWND/foreground，按DPI144和窗口矩形换算物理client→screen后普通鼠标/键盘输入。没有AttachThreadInput、注入JS/IPC、Chrome/CDP或CLI代GUI业务。

home/temp/AppData/WebView profile全新target隔离，异步CopyToAsync排空stdout/stderr。stdout0B/stderr1476B，远低于2MiB预算。原387输入+3exe+manifest/final共392项pre/during/post一致，三exeReadOnly保持：appFE721AEF76B99FBE0482D9D786C0D9658B8B4C828447B3F830E001A3172B519C、hub826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED、hubd5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3。

准备的工具来自crates/hub-app/examples/desktop_provider.rs及现有reviewer-target/debug/examples/desktop_provider.exe，实际hash97EB0F90C3FCA002910AE57081F73E76A1CE299F5F87013292FB0CB4F071D9D3等native-final-index，普通复制，无构建/下载/执行。fixture声明com.example.gui-acceptance@1.0.0、run能力、required整数probe及fast/slow枚举。最初键盘执行器SendKeys没有写入，Unicode路径输入中连字符丢失；未提交该错误路径、未据此认定产品缺陷。清空并将仅来源文件普通复制到无连字符target/guiacceptance33681/source，实际截图核D:/HUB/target/guiacceptance33681/source正确后才提交。两处source均只本轮普通文件，未读取旧home/run。工具最终未被安装或启动。

### 确定问题

**GUI-P2-1：新来源not-refreshed真实返回stale=true，被前端strict parser错误拒绝，阻断新安装目录。**

复现：添加工具→本地目录→输入上述有效新fixture绝对路径→添加来源。界面先显示操作已完成，随即“无法读取可安装目录 (invalid_response)”；用户式明确点击重新读取一次仍同错。运行监控展示真实completed回执kind=catalog-source-added、status=not-refreshed及sourceId/revision，故不是未提交/源不存在或键盘错误。未自动重放添加、未用CLI替代刷新/安装。

代码证据：web/hub/src/data/desktop-contract.ts:595起要求not-refreshed时!value.stale；crates/hub-plugins/src/data_local/catalog.rs:64的stale()对status!=Ready恒true，catalog_view来源映射使用record.stale(now_ms)。新来源是NotRefreshed，生产返回必stale=true，正好被前端条件拒。仅无来源JSON/手工stale:false样本不能覆盖该路径。最小修复是对齐“尚未刷新因此没有新鲜观察”的stale语义，保留strict字段/身份检查，并增加真实非空新来源get→展示→显式refresh→候选安装回归；不建议全局放松parser或静默丢来源。具体源码摘录已落catalog-static.log。此项未修，不可关闭。

**GUI-P2-2：存储用量未测/不可提供时被写成未连接，和真实Connected矛盾。**

英语设置页真实同卡同时显示Connected和home路径后“Not connected”；点击Measure directories后完成153KB逻辑统计，顶层描述仍Not connected。App.tsx:5314 storageDescription将storageUsedBytes===undefined映射t(waiting)，i18n.ts:1344 waiting为Not connected（中文等待接入同样混淆未知统计与连接）。最小修复应使用未测量/未知或最后观测的独立文案，不以连接文案代替缺少用量。证据storage-scroll-after.png、measure-storage-after.png及storage-static.log。本项是明确错误状态文案；详细统计本身成功，不将其误判扫描失败。

### 真实通过范围

- 初次工具库及添加工具、运行监控、设置、插件、工具详情六个页面入口均在同一真实窗口显示。插件为0的空态、详情为未选择工具空态，不代表插件配置/工具详情业务已验；英文详情仍有sample catalog字样，记文案遗留，未升级为新增硬阻断。
- 中文浅色→顶部EN→英语界面；设置Dark按钮实际切换深色；Save display preferences真实显示Language setting saved与“OS tray redraw has not been verified”。回收后仅只读本轮home/desktop-language三字节为en，证实独立持久文件。没有触OS托盘、用户语言或系统账户设置。
- 设置Connections真实显示Local HUB service Connected，Server未连接明确待集成。没有查询自启或凭据。
- Measure directories显式返回最近观测时间、Complete logical usage153KB、Object store Complete0B、Tools Missing directory(0)0B等。超过5秒后显示stale、要求显式再测；无网络poll或手动refresh预热。仅本轮空工具home，非物理磁盘/RSS/GC释放量验收。
- Collect unused objects显式按钮执行后，运行监控显示completed100%、原生结果ok:true/removed:0；没有弹出额外确认框，未自动清理其它home。本轮没有未引用内容可释放，不声称回收正字节负载或保护已装工具动态已覆盖。
- 主界面Exit and background service打开三选一：Exit interface only / Stop this instance's service and exit / Cancel。实际点击Cancel，弹窗消失，同进程/daemon继续。随后对已验前台主窗正常CloseMainWindow，返回true，IsWindowVisible=false，app和daemon均未退出；通过已记录HWND ShowWindow恢复，IsWindowVisible=true，未猜托盘图标。恢复后90秒foreground未匹配，立即停止输入，未再点正常退出。

### 未验及收束

新来源目录错误阻断了fresh候选刷新/安装、目录置顶/上下/隐藏恢复、工具启动/open-folder、SchemaForm required/非法整数/成功调用/progress/slow cancel、资源CPU/current/peak/unknown的真实工具展示及卸载。没有合法已登记plugin，本轮只见空态，未将CLI准备冒充GUI配置。未做375视口；实际native client1920x1200物理/DPI144，不能以除比例推document精确CSS viewport。没有运行时资产字节读取，runtimeAssetsLoadedVerified仍false；iframe门继续禁用。

恢复前台等待超时后，以同home固定candidate hub.exe stop正常退出owned daemon22252并wait；再由持有原Process对象的执行器有限killwait app，自有WebView后代结束，外部IME集成排除不操作。此收束不是主界面stop-owned退出通过，也未验退出保留daemon/reused/托盘OS显示。原window-hide/已知HWND恢复单独保留为通过。完整Plan08、Mac/OSstore/公网和真实iframe安全仍未完成。

### 门禁与日志

本轮截图及before/during/after身份文件均在上述root，PNG完整SHA列于final-check.log。每个视觉步骤的同名日志记录前后截图时间、PID/HWND/DPI/物理点击坐标及前台guard。

- 冷启动/身份/25秒无输入｜通过｜docs/plans/reports/logs/plan08-review-cooperative-executor.log
- 用户前台绑定｜通过｜docs/plans/reports/logs/plan08-review-cooperative-foreground.log
- 本地来源添加｜通过；随后目录读取｜失败 invalid_response｜docs/plans/reports/logs/plan08-review-cooperative-source-add.log、plan08-review-cooperative-catalog-reread.log
- 合同静态定位｜确定stale语义冲突｜docs/plans/reports/logs/plan08-review-cooperative-catalog-static.log
- 监控真实completed来源回执｜通过｜docs/plans/reports/logs/plan08-review-cooperative-monitor-page.log
- 设置/英语/深色/持久保存｜通过｜docs/plans/reports/logs/plan08-review-cooperative-settings-page.log、plan08-review-cooperative-english.log、plan08-review-cooperative-dark.log、plan08-review-cooperative-save-display.log
- 显式统计及unknown文案｜统计通过/文案失败｜docs/plans/reports/logs/plan08-review-cooperative-measure-storage.log、plan08-review-cooperative-storage-static.log
- 显式GC及实际0回收结果｜通过（限定空fixture）｜docs/plans/reports/logs/plan08-review-cooperative-gc-request.log、plan08-review-cooperative-gc-result-top.log
- 插件/详情页面空态导航｜通过（非业务）｜docs/plans/reports/logs/plan08-review-cooperative-plugins-page.log、plan08-review-cooperative-details-page.log
- 三选一打开/取消｜通过｜docs/plans/reports/logs/plan08-review-cooperative-exit-dialog.log、plan08-review-cooperative-exit-cancel.log
- 关窗隐藏/同HWND恢复｜通过；恢复前台｜超时未继续｜docs/plans/reports/logs/plan08-review-cooperative-during-hide-restore.log
- 同home停止daemon及有限app收束｜通过（非正常GUI退出）｜docs/plans/reports/logs/plan08-review-cooperative-stop.log、plan08-review-cooperative-executor.log
- 392项前中后/Readonly/Child/语言持久文件｜通过｜docs/plans/reports/logs/plan08-review-cooperative-final-check.log
- git status只读记录｜通过｜docs/plans/reports/logs/plan08-review-cooperative-git.log

## 2026-11-15 合作GUI两P2独立定向复核（F156，非GUI）

结论：存储用量误称 Not connected 的P2代码层关闭；新来源 getCatalog 拒绝真实 not-refreshed 的原始故障代码层已修，但目录事件严格组合仍有确定残余，本组不作全部关闭。旧 e25a candidate 未重建/运行，原GUI失败历史保留，必须用后续固定新candidate完成真实添加→读取→安装→调用链，整08未完成。

### 目录：真实五态已接受，事件严格性保留

五份 web/hub/test/fixtures/plan08-native-catalog-states JSON 与原 target/test-tmp/plan08-catalog-state-fixtures-20261115-2f058a91 对应文件逐字节/SHA一致。receipt SHA137E5DBBDE776BB5DD6D9C2309B88402AF2F678A1D07E0213C9E8A26C90933B0、producer SHA BFAEE34D2BF51171621E640769C4393717A56494AAFB07B21D9CC3464BEBAD09 及其库指纹实际匹配。只读 producer 的真实 DesktopBridge API 写出路径，不重跑原生。原制作早期 rustup 代理确曾尝试下载并失败，wholeTaskNetworkFree=false；后续物理 rustc/既有库本地运行的事实不能改写整轮离线。

独立target探针经生产 TauriHubProvider.getCatalog 验证A未刷新/B新鲜候选/C首次错误/D成功空/E失败保留旧候选，实际请求严格为 catalog.get 无UUID。source 的 stale=false、itemCount=1、非空attempted/observed/observation/error及token未知字段均拒。B生成精确sourceId+observationId+toolId+version1.2.3安装payload；E不可安装；C无观察与D成功空不合并。completed+output.status:error的通知为warning及catalogRefreshErrorSaved，不能冒成功观察。

**残余确定问题**：web/hub/src/data/desktop-contract.ts:469 的 isCatalogRefreshed 在not-refreshed分支（约515）仅约束 observationId/error=null、stale=true，未要求itemCount=0与两个时间=null。独立通过生产 isHubUiEvent({type:'catalog.refreshed',sessionId:'review',sequence:1,data}) 注入合法A身份衍生数据，分别单改 itemCount:1、attemptedAtMs:1、observedAtMs:1，三次均返回true。最小回归为这三个输入均应false，保留合法A事件true、stale=false与未知字段false。最小修复仅补该分支三项组合校验。此为实际生产事件校验缺口，不声称当前可信native会产生这些非法事件，也不重新否定原get修复。

### 存储：代码层关闭

核 App.tsx:1890 的当前provider/session/sequence选择、2394传给SettingsPage、5121摘要和StorageUsagePanel同用storageObservation，非旧summary单独选取。独立loader仅在内存导出实际SettingsPage并处理CSS，不改源码；真实React SSR在中英文分别覆盖not-measured、153KB即时receipt、partial、stale历史值、complete真实0、unknown/null、六scope missing。summary延迟仍显示153KB；partial不把observed153KB当总量或0；真实0/missing显示0B；unknown显示尚未统计/Not measured；全局waiting仍为Not connected，未改连接含义。

生产selectStorageUsageObservation拒旧provider/session receipt，sequence变更与>5秒结果标stale；生产scheduleStorageUsageExpiry有界计时与cleanup实际调用，生产coordinator invalidate后late receipt不发布。App effect只更新本地时钟并返回cleanup，不网络轮询；这里未做React DOM effect生命周期或GUI验证。SSR产物在本轮target根，使用现有React/@hub/ui/CSS tokens，不改视觉系统。

### 独立门禁与身份

Node父/子v22.14.0，pnpm9.15.5；home/temp/cache仅target/test-tmp/plan08-review-gui-p2-28959c31-3b96-4036-a50f-aec72d480723。

- pnpm --filter @hub/desktop-ui test｜通过，156/156，skip0｜docs/plans/reports/logs/plan08-review-gui-p2-hub.log
- pnpm --filter @hub/desktop-ui typecheck｜通过｜docs/plans/reports/logs/plan08-review-gui-p2-type.log
- pnpm fmt:check｜通过｜docs/plans/reports/logs/plan08-review-gui-p2-fmt.log
- pnpm lint｜通过｜docs/plans/reports/logs/plan08-review-gui-p2-lint.log
- Node production provider/SettingsPage SSR/TTL/deferred探针｜目录严格性失败exit2，其余上述断言通过｜docs/plans/reports/logs/plan08-review-gui-p2-probe-result.log；关键原文：EVENT STRICT EXPECT false; actual=true patch={"itemCount":1}（另两个时间字段同样true）。
- SHA逐文件/五fixture/producer来源｜通过｜docs/plans/reports/logs/plan08-review-gui-p2-identities.log
- 352项source/config/lock/fixture/assets/native依赖及旧candidate起止｜通过，changed=0｜docs/plans/reports/logs/plan08-review-gui-p2-{start,end}.json、plan08-review-gui-p2-end-identities.log
- 生产调用链只读摘录｜完成｜docs/plans/reports/logs/plan08-review-gui-p2-static.log
- git status --short｜只读记录｜docs/plans/reports/logs/plan08-review-gui-p2-git.log

当前JS index-BvVdiUF2.js SHA2C8070A3C5D2C0CD46F5D50EA90CB8B10E1E52981D5814690F42BBB9F5CDEB1E；CSS index-C7T36h1w.css SHA9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8；App04470C8C6575FEB70ADE8C91B54185DFFEA81D350E6BBFB819DA89A6735A8DAA；desktop-contract893ECC400C7A93DE652F5E364BA3CDEDABAA02C316318EB6F8EE915BBF459D72。native-final-index77C6DB2F及旧candidate身份不变。

探针前期Windows loader路径导致ERR_UNSUPPORTED_ESM_URL_SCHEME；改file URL后运行。自建missing fixture初用name而非key造成React key警告，已修正独立target探针；对通知tone最初误断言danger，生产合同为warning+明确失败正文，已修正独立断言，失败日志保留，未改业务。最终exit2只反映三个event严格性残余，不把探针调试失败当产品故障。全部Node命令已自然退出，计时器取消/deferred已结清，无产品Child/MessagePort启动，无遗留本轮异步任务；不操作任何其它PID。未builddist/Cargo/GUI/browser，不更新旧receipt历史，不验Mac/OSstore/公网/iframe安全门。

## 2026-11-15 F157目录事件残余独立关闭（仅代码，非GUI）

本节接续上一轮F156残余：catalog not-refreshed事件严格组合P2代码层关闭；存储P2此前关闭结论不重开。当前F157可作为后续candidate2构建的固定前端输入，尚未构建/运行candidate2，不能据此关闭真实GUI添加→读取→安装→调用链，也不称整08完成。

生产 desktop-contract.ts:519 的 isNotRefreshedCatalogState 共用约束确由事件分支515和source解析605调用；not-refreshed要求stale=true、itemCount=0、observationId/error/attemptedAtMs/observedAtMs均null，外层仍严格字段检查。独立复用上一轮target probe原始A派生输入，经真实isHubUiEvent：itemCount:1、attemptedAtMs:1、observedAtMs:1分别从true变false。合法A true；stale=false、非null observation/error及未知secret字段拒；ready、首次error、成功空ready、保留旧候选error四类事件正例保持。

五份前端native catalog fixtures与原target制作结果仍逐字节一致；生产TauriHubProvider.getCatalog五态、source非法组合拒绝、B精确安装身份与E旧候选不可装、C首次错误区别D成功空均通过。本次未运行fixture producer或原生；上轮制作历史wholeTaskNetworkFree=false的说明继续有效，不改写为整个制作任务离线。

独立门禁（Node父/子v22.14.0，pnpm9.15.5；不全刷hub157/ui/native）：

- Node --test web/hub/test/catalog-stage15.test.mjs（生产TS loader）｜通过13/13、skip0，含新增事件测试非零｜docs/plans/reports/logs/plan08-review-event-p2-catalog.log
- Node独立旧缺陷probe｜通过exit0，三个actual=false｜docs/plans/reports/logs/plan08-review-event-p2-probe.log
- pnpm --filter @hub/desktop-ui typecheck｜通过｜docs/plans/reports/logs/plan08-review-event-p2-type.log
- pnpm fmt:check｜通过｜docs/plans/reports/logs/plan08-review-event-p2-fmt.log
- pnpm lint｜通过｜docs/plans/reports/logs/plan08-review-event-p2-lint.log
- Node父/子与pnpm身份｜通过｜docs/plans/reports/logs/plan08-review-event-p2-toolchain.log
- 五原JSON逐字节核对｜通过｜docs/plans/reports/logs/plan08-review-event-p2-fixture-bytes.log
- 生产共用校验/source/event接线静态核对｜通过｜docs/plans/reports/logs/plan08-review-event-p2-static.log
- 353项source/fixture/assets/config/rootlock/native依赖及旧candidate起止｜通过，changed=0；另freeze日志15条SHA全部实际匹配｜docs/plans/reports/logs/plan08-review-event-p2-{start,end}.json、plan08-review-event-p2-end-identities.log
- git status --short｜只读记录｜docs/plans/reports/logs/plan08-review-event-p2-git.log

固定身份：desktop-contract4CF8E865D95FE7B129D65C48FD1F48C78A61188DD3A53632E5555B26D65C7A4D；catalog-stage15.test7AC35CB878EE7F49C7C5C117952E297F5518C29AC7B60BAB2B38D1DE92189001；JS index-1IBaubkA.js A6D960C1009D7BF794C6B7F678F9B6D7FE2FF929B8B4BD35A3DFF776C1FC4A0C；CSS index-C7T36h1w.css 9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8。旧e25a candidate及native-final-index身份起止不变。

所有本轮Node命令自然退出，probe不创建产品Child/MessagePort/长期timer；home/temp/cache和独立探针仅本轮target根（路径见plan08-review-event-p2-root.log）。未改业务/测试/锁/合同/矩阵/前端报告/候选，未Cargo/builddist/GUI/browser/下载/用户数据操作。仅Node生产校验与静态证据，不冒实际WebView/正常退出/平台/OS/公网验收。

## 2026-11-15 F157 Mac单文件交接包独立只读核验

**可收**：固定delivery.zip可作为F157源码交接包交由用户搬运，未发现需重封包的身份/路径或接收脚本副作用问题。本轮未传输、未解包源码树、未执行归档内脚本/源码、未安装/联网/下载/Cargo/GUI/产品启动，不占candidate2构建窗口，不称Mac或整08验收。

外包1784926 B，SHA38F64ABE365C0B7444DD3CAF97304127B9B562291E08954A70B675BED169F304；外部delivery-receipt SHA54DFB41663F8A50679A97FBFF9CECAA9419E59EE77CEE8D5DF9A700B4D93BD8A。外层8个唯一平面普通成员及各size/SHA与外部receipt、INNER-SHA256SUMS一致，无绝对/穿越/别名/链接/加密成员。

内层source-F157-current-input.zip SHA BB3B8298DE5CD05A3FC8C9A9763FD5224B80E4501EBEB8D38FB2256E867A832F；manifest SHA D548AA956E6713959015A13178EF3FB31611FBB1915F6C966E35741496571BF5。494成员原字节5954404 B，独立逐payload核size/hash、完整集合及当前实际文件，全部相等。原生259精确为native-final-index.hashes的257个非运行项加currentOnlyBuildConfiguration两项（.cargo/config.toml/tauri.conf.json），并非259全属原269动态验收集合；原269中其余12项运行产物正确排除。Wry79、protocol schema55、五catalog/三snapshot原JSON与dist3齐备，F157 freeze15行逐项匹配。

排除项按实际归档清单核，无.git/node_modules/target/home/run/cache/SQLite/.env/Windows exe/dll/pdb/lib等；六处Ed25519常量是公开重复字节测试seed，非个人凭据。有限秘密格式扫描无命中，不冒通用秘密检测完备。图标和精确Wry公开wasm测试资产保留，不把“排除Windows编译产物”扩大为“完全无任何二进制资产”。PROVENANCE中的priorCatalogFixtureTaskWholeNetworkFree=false保留。

verify_unpack.py SHA FE461CE170412CAED39D72FDCFB4AAFF5E919B58B170468AEF03B4FE4DFCDC66已静态全文核：默认只读校验；只有显式绝对managed-root/destination才建新根内目录，拒已有dest、链接/非普通项/越界/别名，排他xb不覆盖并逐文件写后验hash；无网络、命令执行、安装或构建。它不提供对恶意并发目录替换的原子保障，也不自动回滚失败的新树；当前已固定安全路径归档及普通新目录接收流程无确定阻断。README先外部SHA、再新平面envelope目录、物理Python -I -B默认只验，缺工具报告而不自动下载，边界准确。

包内封包时“pending独立F157/no candidate”是历史原字节，未追写。当前独立结论由本报告接续：F157目录事件残余已关闭，可作candidate2固定输入；候选构建/真实GUI由另单处理，不能把此源码交接当Mac运行证据或离线依赖全集。

- python独立只读verify脚本｜通过exit0，8/494成员逐字节与冻结身份｜docs/plans/reports/logs/plan08-review-mac-f157-verify.log（脚本同前缀verify.py，不执行包内脚本）
- verify_unpack.py/README静态审阅｜通过｜docs/plans/reports/logs/plan08-review-mac-f157-script-read.log、plan08-review-mac-f157-static-audit.log
- 497项包/receipt/当前494文件/native-index起止SHA｜通过changed=0｜docs/plans/reports/logs/plan08-review-mac-f157-{start,end}.json、plan08-review-mac-f157-end-identities.log
- git status --short｜通过，只读记录｜docs/plans/reports/logs/plan08-review-mac-f157-git.log

首次内联自有计数断言将259误解为index.hashes单表交集而失败，实际257+2，已修正独立脚本并说明，不作包故障；未改变归档/源/候选/receipt。所有核验Python已wait到正常退出，无产品Child/服务/网络监听或未结清任务；无需占用编译窗口。

## 2026-11-15 candidate V2独立只读身份验收（未启动）

**可收为“固定构建身份、尚未运行的普通Windows候选”**。新根target/acceptance/plan08-4b28f841-81d9-45e0-b459-831e702f5c62的收据/副本/源码资产链通过；无本轮确定身份阻断。此结论不证明实际运行image、相邻hubd加载或WebView运行资产字节，更不关闭真实GUI/托盘/关窗A→B/Mac/OSstore/公网或整08验收。旧e25a真实GUI失败历史不改，F157代码关闭不能代替新候选GUI复验。

三份新只读副本：hub.exe 23036928B SHA826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED；hubd.exe 22999040B SHA5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3；hub-app.exe 32563712B SHA550289D3EA021B1683FD4ADA34CC910F7D7DE631F1F1E60AAC90AFF9D67068A7。独立当前source/copy size/SHA相等、samefile=false、不同fileID、候选nlink1/readonly；origin reviewer-target/debug原产物nlink2保持，未改任何属性。

manifest9D4C115F30DA6BAEC5A47AE09AAEA47113A983E95550EBFA6D04347E63A1E346；final-receipt87901EDC3F95B8CCE186DF1D88C33339FC8E17319CEA210CDDD1EF67FC3EAC53；根内inputsD048673C43D7114EBDD1CDA158BB726921CEA8E6D080B24CB4A78C99994961AF；外部closeout FE58AF58127172E11D0FA11044E0E2AE743592053A89887118D61EA9CBB112F8均实测匹配。commandReceipts均位于新根，所指完整日志SHA与waitExitCode=0核对；外部selected/completeLog哈希全核。完整build stdout+stderr由producer合流保存，不把静默stderr当漏验；原Wry mismatched_lifetime_syntaxes一条warning保留。

构建事实依据完整收据与静态producer：物理Python调用scripts/cargo.py，PATH前置物理Rust/cargo1.89且RUSTC/RUSTDOC显式物理路径；实际-Vv与工具链文件SHA匹配，无rustup/corepack代理。CLI build --locked --offline -j1 -p hub-cli --bin hub --bin hubd；app同参数加-p hub-app --features desktop --bin hub-app。实际feature树CLI无test-hooks、app default,desktop无hooks，Wry0.53.5来自本地vendor。CARGO_TARGET_DIR唯一reviewer-target；devdebug1/testdebug0/incremental0，非release/tauri dev，未前端重build。辅助子进程收据均wait0；只读审阅不重跑Cargo/工具链。

覆盖与时间区分：独立重新按规范canonical JSON聚合核native176=C6E3FABD5C2EBF8CEAB41EE647CCC39E0EF0873338328CDE4AF452BB45586334、vendor79=351287F0895A8E9D1BB28BE7B0FC402BF1C2C9E57C7B67BDBB915DDA056723E5；index77C6DB2F、native269+config2实际SHA保持。F freeze ECB1577B87C205051DB2EF762AED988DD23FAE9ED920E735B0FDE5FE3EDDDFDE的15行、source494与529输入、293保护集合及376扫描文件集合相互对账。BUILD-cli-PRE/POST、BUILD-app-PRE/POST、FINAL-POSTBUILD、COPY-POST六组完整记录每组529条均等于原inputs。当前529为528不变+一项允许矩阵追加；source494同样是493不变+矩阵，不能笼统称529或494当前全同。矩阵08-completion.md从3BA9D213…到允许444F52089D8A70A7F1581A11EF99A5585396A129C90425469A8682D6A0FF41EA，非产品源码漂移。Mac包与旧候选保护293实测保持，外部Mac addendum核SHA且未回写封包历史。

完整dist严格3文件：index.html6EDE7DA5A2F9AF47E079084224A591C6C45218FB48F86B792C86BF74CF332EA7；index-1IBaubkA.js A6D960C1009D7BF794C6B7F678F9B6D7FE2FF929B8B4BD35A3DFF776C1FC4A0C；index-C7T36h1w.css9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8。构建输入链不等运行资产加载证。

prepared-only owned/reused home/temp/profile实测空，reuseReady=false；recipe第二条有效语句固定throw，Process.Start仅注释，后续模板指向本根bin/hub-app.exe，子home/AppData/temp/profile在target新根内并移除浏览器额外参数与token/endpoint环境。未执行recipe或任何产品；未修改guard。manifest/final/external中的candidateBuilt=true、guiExecuted=false、anyProductLaunched=false、runtimeAssetsLoadedVerified=false、customUiGateEnabled=false语义一致；frame-src none与Host未入App的既有边界不变。

- python独立verify脚本｜通过exit0｜docs/plans/reports/logs/plan08-review-candidate2-verify-final.log
- 完整构建日志/命令/features/物理版本收据只读审阅｜通过｜docs/plans/reports/logs/plan08-review-candidate2-build-audit.log
- 六组529 pre/post及实际376文件集合｜通过｜docs/plans/reports/logs/plan08-review-candidate2-coverage.log、plan08-review-candidate2-prepost.log
- producer/gate/CSP静态证据｜通过｜docs/plans/reports/logs/plan08-review-candidate2-static.log
- 起止650路径记录（归一604实际路径）及副本属性｜通过changed0｜docs/plans/reports/logs/plan08-review-candidate2-{start,end}.json、plan08-review-candidate2-end-identities.log
- git status --short｜只读记录｜docs/plans/reports/logs/plan08-review-candidate2-git.log

保留早期开发preflight alias失败原文FileNotFoundError: [Errno 2] No such file or directory: D:/HUB/native-final-index及后续仅临时映射纠正日志，不冒首遍全过。本轮独立脚本也曾遗漏source494内同一允许矩阵例外而断言失败，修正为精确相同path/before/after例外后通过（初次verify.log保留），不是源码漂移。全程仅独立日志/报告/核验脚本落盘，未改源/锁/包/候选属性/历史receipt；未产品启动、联网/安装/下载/Cargo/GUI。所有自有核验Python已wait退出，无产品Child/监听端口/后台任务，立即释放本单。

## 2026-11-15 V2真实正常冷启动与前台恢复尝试（业务复验未执行，已收束）

本轮仅一次正常启动已独立验明的candidate V2，未用旧e25a。启动成功且未被policy拒绝；首次输入前startup hello-ready及snapshot connected成立，真实窗口正常绘制。**前台无法稳定恢复，未发送任何鼠标或键盘输入**，故目录/存储P2本轮GUI复验仍未执行，不能用冷启动或代码关闭代替业务通过；这不是确定产品缺陷。

新fixture：target/test-tmp/v2gui-18cc2046-43fa-4185-a230-b9b4dbe99b4f。HOME/HUB_HOME/USERPROFILE/AppData/temp/profile均该根；额外浏览器参数/token/endpoint从子环境移除。source仅普通copy已核native index中97EB0F90前缀完整SHA的desktop_provider.exe及声明run/整数probe输入Schema的本地manifest，未安装/启动该provider。先前Chrome拒绝日志限定Chrome/CDP动作，本轮没有重试它；宿主能力发现未暴露可用桌面控制，使用已授权正常Win32窗口元数据/PrintWindow/UIA/前台guard，未注入IPC/脚本/调试端口。

一次Process.Start时间2026-11-15T10:07:57.6132642Z，app PID20824，OS start2026-11-15T10:07:58.1914977Z，image为新4b28候选bin/hub-app.exe，SHA550289D3EA021B1683FD4ADA34CC910F7D7DE631F1F1E60AAC90AFF9D67068A7；原主HWND32249454。标题“HUB · Plan08 V2 验收”仅执行器SetWindowText标记，未改产品。stdout/stderr用.NET CopyToAsync排空、2MiB预算、总18分钟截止；没有CLI预热。startup真实owned hubd PID16824、父20824、start10:07:59.8269Z、OS image同candidate/bin/hubd.exe及SHA5D406C1D…实核。原生先offline再hello-ready/finished ready/sequence1 connected均在第一输入尝试前；UIA只16个Pane，不作为DOM控件验证。

冷启动约25秒与后续PrintWindow仅本app区域截图。DPI144；具DPI awareness观察实际window1942×1256、client1920×1200物理像素，启动脚本无同一awareness曾报1295×837/client1280×800，明确不把任一报告冒CSS viewport或375布局验收。实图显示中文浅色工具库、已装0/调用0/插件0及当前目录偏好说明。runtimeAssetsLoadedVerified仍false，运行image和视觉事实不证明运行中JS/CSS原字节。

前台经过：首次准备点击“添加工具”前guard拒绝foreground mismatch，90秒等待超时，零输入；按Lead恢复订单继续同一PID/fixture，无重启。第二次仍未匹配。后续一次动态Process.MainWindowHandle等待曾匹配，但下一截图仅22×22/client0，核原主HWND仍存在、owner20824、visible=true、minimized=true；这是隐藏辅助handle变化，不能当主窗口前台成功。未向该handle发送输入。独立执行器随后改为严格绑定已知主HWND32249454，重新有限90秒等恢复亦超时，停止继续等待。没有SetForegroundWindow/AttachThreadInput/猜托盘/未知窗口输入。

### 实际终态

- 一次正常V2启动/候选image/真实native sibling/首次输入前connected/本app实图｜通过，限上述范围。
- 前台稳定可操作｜未达到，最相关原文 foreground mismatch; no click；最后 exact original foreground timeout; no input。
- Add→not-refreshed显示→显式Refresh→fresh安装→invoke→uninstall、偏好/Schema/资源、存储未知文案/Measure/TTL｜全部未执行，无GUI业务通过声明。
- 正常UI stop-owned退出/取消/隐藏恢复/托盘/375CSS｜未执行；最小化观测不当作受控hide/recover测试通过。
- 收束｜同fixture固定candidate hub.exe stop仅作cleanup，PID15992 exit0，owned daemon16824 wait退出；然后原Process对象app killwait（非正常UI退出通过），六个已记录WebView后代均退出；未知外部IME集成后代排除不操作。最终仅核本轮PID集合，全部已退出，stdout/stderr tasks完成，主执行器session自然exit0。

### 日志与身份

- fixture/冻结provider准备｜通过｜docs/plans/reports/logs/plan08-review-v2-gui-prepare.log
- 一次冷启动/25秒/UIA/执行器收束｜通过｜docs/plans/reports/logs/plan08-review-v2-gui-executor.log、plan08-review-v2-gui-stderr.log、plan08-review-v2-gui-stdout.log
- 原生sibling PID/image/hash｜通过｜docs/plans/reports/logs/plan08-review-v2-gui-daemon-identity.log
- 本app实图｜通过｜docs/plans/reports/logs/plan08-review-v2-gui-cold-visual.log（截图同fixture/cold-visual-before.png）
- 前台guard/恢复｜暂停/超时无输入｜docs/plans/reports/logs/plan08-review-v2-gui-add-page.log、plan08-review-v2-gui-foreground.log、plan08-review-v2-gui-resumed-add.log、plan08-review-v2-gui-known-window.log、plan08-review-v2-gui-original-foreground.log
- 同home cleanup stop及app/WebView归属收束｜通过，非GUI退出｜docs/plans/reports/logs/plan08-review-v2-gui-cleanup.log、plan08-review-v2-gui-stop-{stdout,stderr}.log、plan08-review-v2-gui-child-closeout.log
- 534项source/assets/candidate/receipt前中后及当前｜通过零漂移，三exe readonly保持｜docs/plans/reports/logs/plan08-review-v2-gui-during-identity.log、plan08-review-v2-gui-final-identity.log（fixture before/during/after.json）
- git status --short｜只读记录｜docs/plans/reports/logs/plan08-review-v2-gui-git.log

未Cargo/重builddist/下载/安装/公网/OSstore/注册表/用户数据操作；仅新fixture/执行器/日志及本报告。未修改候选、旧manifest未运行历史、F源码、锁、矩阵或Mac包；没有打开custom UI gate/挂载Host。待下一明确前台可配合窗口再做修复后真实业务链，不以此次前台阻断制造代码改动或宣称完整Plan08完成。

## 2026-11-15 V2 cooperative第二次独立冷启动及最终有界观察（零业务输入，已结束）

本节是用户重新明确选择保持前台后获准的一次新正常启动，区别上一v2gui现场；没有自动重启循环。最终：正常启动/真实native连接/窗口绘制通过；前台始终未匹配固定原主HWND，**实际鼠标点击0、键盘输入0、滚轮0**，因此目录与存储GUI业务仍全部未执行，不作产品P2失败或GUI通过。所有本轮Child已收束，本单结束，不再询问同轮协调。

新fixture target/test-tmp/v2coop-cf55b1fb-825f-4caa-a370-01e4d0380726，完整home/AppData/temp/profile/source在target。source普通复制已核native冻结的desktop_provider.exe与本地manifest/schema，未安装或运行fixture provider。一次app启动UTC10:18:30.1183293，PID51764/start10:18:30.1225255Z，固定原主HWND26351208；OS image为4b28候选bin/hub-app.exe，SHA550289D3…；标题“HUB · Plan08 V2 验收”仅执行器窗口标记。owned hubd PID18232/父51764/相邻candidate image与SHA5D406C1D…核对；首次输入尝试前startup hello-ready/finished ready、session9c98db87…sequence1 snapshot connected成立。stdout/stderr异步CopyToAsync与预算保持，冷启动无CLI预热。

UIA16Pane，未将其当DOM组件验收。PrintWindow仅本app实图，window1942×1256/client1920×1200物理像素、DPI144，位置79,171；不冒1280/375 CSS验收。图像可见中文浅色工具库/空目录及目录偏好说明。运行资产字节未取证，runtimeAssetsLoadedVerified仍false。

每次输入前固定检查原HWNDowner、image/startTime、visible/Iconic、client几何、foreground；从未以动态MainWindowHandle替换固定原主窗。Add首次检查foreground mismatch; no click；之后同一输入动作内有界90秒等待仍foreground timeout; no click。Lead两次协调均沿用此同次进程，没有强抢前台、SetForegroundWindow/AttachThreadInput、CDP/注入或CLI代业务。最后观察器仅观察不自动输入，状态visible=true/iconic=false/matched=false。

获Lead明确只读诊断授权后，仅对已观察foreground owner PID6988查最少身份：2026-11-15T10:27:03Z进程名MuMuNxDevice、image H:/MuMuPlayer-12.0/nx_device/15.0/shell/MuMuNxDevice.exe、start10:18:36.9058934Z、Session1。HUB与执行器同Session1；前台HWND28972516/root/rootowner均28972516且owner6988、Default桌面；HUB原HWND/root/rootowner均26351208且owner51764、Default桌面。诊断前后foreground仍28972516，没有证据证明这是工具调用引起的焦点变化，也没有可证的root/rootowner识别偏差，故未放宽guard。没有读他窗标题/正文/命令行或操作该进程。

**执行器问题与时限如实记录**：最后观察器把[datetime]'2026-11-15T10:34:30Z'解析成Local18:34:30，再直接与DateTime.UtcNow比较，未在预定UTC10:34:30停止。独立时钟读到10:36:07Z后立即开始cleanup；观察器随后因owned app退出结束，未执行任何输入。此为本轮独立执行器时区比较缺陷，不能写成“观察器准时超时”，也不是产品问题。主执行器18分钟UTC总期限未改，最终全部收束时间18:36:40+08，早于原总截止18:36:55。未来执行器须使用DateTimeOffset.UtcDateTime或单调elapsed deadline；本轮未为此重启或重新建观察器。

退出方式：同home固定candidate hub.exe stop，仅cleanup，PID49680 exit0；owned daemon18232 wait退出。随后原app Process killwait（非正常GUI退出验收），六个本轮已记录WebView29240/27928/41748/36288/49516/47728全部退出；外部IME集成后代排除不操作。主执行器session5360 exit0、观察器56339以owned app exited结束（exit1安全终止，非GUI失败），流任务关闭；最终仅自有PID检查均无存活。

实际通过：一次正常启动、image/native sibling、首输入前连接、真实绘制、只读身份与清理。未执行：Add→合法not-refreshed显示→显式Refresh→候选install→invoke→uninstall；目录偏好/Schema/资源业务；storage未知文案/Measure/summary/TTL；正常UI stop-owned/关闭隐藏恢复/托盘；375CSS、OSstore/公网/Mac/iframe安全。不能用此次启动通过关闭F157修复后的真实GUI链。

日志（完整前缀docs/plans/reports/logs/plan08-review-v2-gui-cooperative-）：

- fixture准备与一次冷启动｜通过｜prepare.log、executor.log、stderr.log、stdout.log
- 原主窗实图｜通过（限绘制）｜first-view.log、resume-view.log；PNG在同fixture
- 前台输入guard｜未匹配/零输入｜add-page.log、add-wait.log、resume-add.log、final-wait.log
- 最小进程/祖先/桌面身份诊断｜通过（只读）｜minimal-focus-identity.log
- native sibling/运行中源资产｜通过｜daemon-identity.log、during-identity.log
- 同home cleanup/自有Child wait｜通过，非GUI退出｜cleanup.log、stop-stdout.log、stop-stderr.log、child-closeout.log
- 534项前中后与当前SHA｜通过零漂移，三副本readonly保持｜final-identity.log；fixture before/during/after.json
- git status --short｜只读记录｜git.log

仅写本轮target执行器/日志/本报告，未修改源/锁/候选属性/历史receipt/矩阵/旧现场/Mac包；未Cargo/重builddist/下载/网络/OSstore/注册表/用户数据操作。最初一次独立daemon路径字面量转义导致自有identity guard拒绝，改用Get-Item.FullName后核对通过，未启动任何额外产品业务。customUI gate仍关闭/Host未App挂/frame-src none，整08尚未完成。

## 2026-11-15 observer UTC/单调预算离线修正（验收工具，非产品）

已在全新target目录完成修正版，未来仅使用下列Observe-FixedWindow.ps1及同目录Deadline.ps1，不再复用旧inline Local DateTime比较。旧脚本/失败日志/receipt未覆盖。本批不启动GUI/产品、不等待或查询前台、不读取MuMu，不改变系统时区。

绝对路径及SHA256：

- D:/HUB/target/test-tmp/gui-deadline-v2-30922929-8e02-43f9-a4b5-abbf2c084e96/Observe-FixedWindow.ps1 — 5AF6BDDFB1ACCF6BFE28773624047143098778B3920D742AF109F1F55006A5BA
- D:/HUB/target/test-tmp/gui-deadline-v2-30922929-8e02-43f9-a4b5-abbf2c084e96/Deadline.ps1 — 7258EA980D51798B8C70FD62520668711CF54A0D5D9215D26A2440DCB358B13B
- D:/HUB/target/test-tmp/gui-deadline-v2-30922929-8e02-43f9-a4b5-abbf2c084e96/Test-Deadline.ps1 — B66CA35FFDFFF4C039910AC29BD6DD7816DC19CDC9A700987F4796E004F89C13

修正版要求ISO明确Z/offset，用DateTimeOffset规范到UTC；启动时一次性取min(本observer绝对截止、调用方原总绝对截止、MaximumWaitMs)，Stopwatch从初始化前起计，循环只消耗既定elapsed预算，不重设/滚动延长。墙钟回退不增加预算，墙钟提前到截止可提前停止；已过期直接零等待返回，甚至不读取identity文件或触达Win32。每次OS检查后重验剩余预算，防止耗时检查之后逾期报告matched。预算/时间函数允许注入now/elapsed，未实际长sleep。

观察器默认Inactive，不初始化Win32、不读进程、不自动输入。只有未来另获授权且显式-Observe、IdentityFile、原DeadlineIso与TotalDeadlineIso齐全才只读观察；没有Process.Start/SendInput/切焦点API。固定记录的原HWND、进程PID/startTime/image、HWNDowner、visible/noniconic/非零client/foreground guard保持；matched只是只读结果，后续任何另行授权的输入仍需新鲜实际截图和全部guard，不能将matched当自动输入权。本次这些Win32 guard仅静态核对，未宣称动态焦点覆盖。

离线16项断言通过：Z/+08同instant；到点和过期零预算；总截止限制/单次最大等待；elapsed到点与超过；回退1小时不补预算；墙钟到总截止立即停止；小于1ms不超睡；无时区ISO拒；旧+08墙钟18:34与UTC10:36直接比的错误可复现；同instant走新路径立即过期；默认Inactive与过期observer无需identity文件/Win32。原主机parse确为Kind Local、18:34:30+08，测试另构造+08情景不依赖修改机器时区。

初稿远过期日期触发PowerShell Math.Max(0,double)选择Int32重载溢出，已仅在新helper显式double修复后重跑16项全过；初稿日志保留，非产品故障。完整实际测试没有产品Child、前台操作、网络、Cargo/distbuild或系统设置变更。

- Test-Deadline.ps1离线验证｜通过16/16、exit0｜docs/plans/reports/logs/plan08-review-gui-deadline-tests-final.log
- 三脚本PowerShell AST语法/静态review/SHA｜通过｜docs/plans/reports/logs/plan08-review-gui-deadline-hashes-review.log
- 产品/候选等534保护项起止｜通过零变化｜docs/plans/reports/logs/plan08-review-gui-deadline-protected.log、plan08-review-gui-deadline-protected-{start,end}.json
- git status --short｜只读记录｜docs/plans/reports/logs/plan08-review-gui-deadline-git.log

所有自有辅助命令已wait退出，无长期timer或未结清任务。历史事实不变：上一coop observer未按10:34:30Z准时停（我方时区缺陷），但主总期限未延长、18:36:40+08完成归属cleanup早于18:36:55，业务零输入/未验。离线修正不改写为已通过GUI，不重启本轮协作，整08未完成。

## 2026-11-15 V2 round3：一次正常启动，前台预算耗尽，零业务输入

本轮新fixture为D:/HUB/target/test-tmp/r356138abba6214bfebdaac9bf26110703；本地source为D:/HUB/target/r3srcb38e2055，普通复制已核冻结provider及合法manifest，未通过GUI登记或执行。唯一app启动于11:02:25Z：PID34704、start2026-11-15T11:02:25.0182531Z、固定主HWND49354186，候选4b28的hub-app.exe SHA550289D3EA021B1683FD4ADA34CC910F7D7DE631F1F1E60AAC90AFF9D67068A7。标题标记仅由执行器设置为HUB · Plan08 V2 验收。

冷启动25秒未CLI预热、未输入。stderr真实begin→child-spawned32380→hello-ready→finished ready→snapshot return connected；daemon实际image为同candidate hubd.exe，SHA5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3。实际查看本app初始PrintWindow图，工具库空且桌面服务视图绘制。此处启动connected通过，不据桌面badge单独断言业务健康。UIA只有16Pane；DPI144的client1920×1200物理像素，不称CSS1280或375布局通过。

使用指定SHA未改的Observe-FixedWindow.ps1/Deadline.ps1。首次pwsh解析process.json把ISO startTime自动转为System.DateTime，再传[string]失去offset，报ISO deadline must include Z or an explicit offset；Windows PowerShell兼容尝试在初始化预算处报The variable '$budget' cannot be retrieved because it has not been set，两次都未进入前台观察或发送输入。最终在pwsh调用作用域显式PSDefaultParameterValues['ConvertFrom-Json:DateKind']='String'，保持原JSON时间字符串和helper原字节，实际仅一次90秒观察：11:05:35.3275987Z开始，11:07:05.3370446Z终止，elapsed90011.5269ms；固定原总截止11:20:25.0098272Z未延长。未出现matched，未查询其他用户进程身份/窗口内容，未操作MuMu。此为验收工具入口兼容残余，未来调用必须固定pwsh及DateKind=String，不能把先前纯函数离线测试冒作所有宿主兼容验证。

实际鼠标/键盘输入数量0。Add→not-refreshed→Refresh→install→invoke→uninstall、目录偏好、Schema、storage未测/Measure/TTL、正常UI退出均未执行；没有新的产品业务失败证据，也没有修后GUI闭环通过。前台未匹配属于本次验收阻断，不预判产品根因，不继续滚动等候或重新启动。

收束：同本轮隔离home的固定candidate hub stop仅作cleanup，PID37064 exit0，daemon32380 wait退出；执行器原Process对app killwait（不是GUI正常退出），六个已记录WebView27004/44960/24940/27148/24748/37788最终均不存在，外部集成后代排除未操作。主执行器session5204及观察命令均exit0/wait完成，stdout/stderr异步drain关闭。前/中/后/最终534项source/config/assets/candidate/receipt一致，三exe只读不变；保护原矩阵允许值444F...，没有本轮产品变更。

证据（完整路径均在docs/plans/reports/logs）：
- plan08-review-v2-gui-round3-executor.log：单次启动、冷观察、归属killwait与post534。
- plan08-review-v2-gui-round3-stderr.log：真实ready/connected；stdout.log空。
- plan08-review-v2-gui-round3-initial.log及fixture/initial-before.png：本应用实际截图，未输入。
- plan08-review-v2-gui-round3-focus.log、focus-compatible.log、focus-string.log：保留两次入口错误和实际单调90秒截止。
- plan08-review-v2-gui-round3-during.log、final.log：运行中及最终完整SHA、readonly与git状态；fixture/before.json、during.json、after.json为全量身份。
- plan08-review-v2-gui-round3-cleanup.log、child-and-observer.log及fixture/owned.json：cleanup非GUI退出、全部已记录Child终态和工具兼容限制。

runtimeAssetsLoadedVerified仍false：image/构建输入身份及视觉绘制不等运行资产字节证明。未启动浏览器/CDP/注入，无Cargo/重建/网络/OSstore或用户数据操作。customUI gate及历史receipt未改，真实业务GUI/托盘/Mac/公网及完整Plan08仍未通过。

## 2026-11-15 GUI工具v3：JSON入口与独立标题栏激活路径（仅离线）

新增目录D:/HUB/target/test-tmp/gui-activation-v3-83cb1240。未覆盖v2/round3脚本、失败日志或receipt；没有启动产品、GUI、激活窗口、鼠标键盘、用户进程读取、网络/Cargo/distbuild或系统改动。

支持物理C:/Program Files/PowerShell/7/pwsh.exe 7.6.10，路径/版本/DateKind支持检测不通过则明确fail-fast。Identity.ps1在自己入口显式ConvertFrom-Json -DateKind String，不要求调用方修改默认参数；Z/+08真实JSON读入保留字符串再产生DateTimeOffset UTC，observer和activation共同使用。Windows PowerShell实际离线子进程exit1输出Unsupported host，未重现budget未定义。所有脚本使用UTF-8 BOM，避免不支持宿主连错误提示都误解码。Deadline逻辑保留，文件SHA因新副本BOM变化；旧文件不改。

Activate-VerifiedWindow默认Inactive，显式Activate及ReviewedScreenshot、当轮identity、新鲜已阅截图hash/时间/整窗物理矩形/DPI/标题栏空白点证据才可进入。仅一次普通左键caption点击，单击前可非前台；业务点击仍要求固定原HWND为foreground。每次核PID/start/image/owner/visible/noniconic/client/geometry/DPI/预算，WindowFromPoint owner/root/rootowner归属原主窗，WM_NCHITTEST只读命中须HTCAPTION；遮挡/非caption/错误身份拒绝。鼠标移动前和单击前重验；原生发送前再验真实cursor、命中与elapsed/绝对截止。部分发送若仅down则只尝试release防止按键保持，绝不重发down或循环激活。已前台skip，后验foreground并仅本窗口截图；任何结果businessAuthorized=false，必须实际查看新图并另走业务guard。没有SetForegroundWindow/AttachThreadInput/置顶/热键/OS前台策略修改或业务SendMessage。

真实窗口激活效果未验。普通API不能原子锁住桌面，检查与发送之间仍可能变化；PrintWindow等OS调用也非强制可中断沙箱，不把有限逻辑预算夸大成硬OS超时。前台失配并未被证明只有一个根因。

原16项deadline与新增30项JSON/纯判定测试通过，共46项。新增含真实JSON Z/+08等价、字符串/UTC类型、caller默认不被更改、非法时间拒绝、inactive/expired不读identity或加载Win32、正常可激活、已前台skip、他PID/遮挡/root/rootowner/非caption/hidden/iconic/client/geometry/DPI/过期/截图缺失时效拒绝、第二次观测撤销许可、激活成功仍不授权业务。脚本AST和C#编译通过；没有执行C#里的Win32函数，不冒真实GUI安全验收。静态review补上最终cursor变化检查、最终hit-test后预算重验及partial input release；最终重新跑46项和编译通过。

未来只使用本目录版本及README精确recipe，不再使用需要会话默认参数的v2入口。主要SHA256：

- Activate-VerifiedWindow.ps1：229027A3DBE7C03069C6DA964A86C21361AE95DBD21A95EF363F6754236905ED
- Observe-FixedWindow.ps1：734B2E28EA3E439743CF2DB72C62BEC474D1C595D497876AD6A1767C1E55C330
- Identity.ps1：C0DF82265871BC50F19C3559BDB4281ABEE10B4998CEE3236BC6F2DDD9F3EE30
- Deadline.ps1：01F8338ADE607E4FCD3CD9C4564B0E161B01F73771A13948B21C4A4DF0212887
- ActivationNative.cs：392EC9375548EF1A83F94B7A1E439CDA9B368941E6907C7948F6BF1B881D6A15
- ActivationPolicy.ps1：2C5FB6B4D5C6DC64F4BECC08850CF8385CE8932F18121882BAA3AA01CFB151EB
- Test-Activation.ps1：889B37BFE3DD71A0BF9EF391E554C0D402FEF0A814E640287434357A6903B894
- Test-Deadline.ps1：84C37DEAABEA11B3D5B7966E89E9606AAEAB6CB5120C61F9B005976D842F5908
- README.md：CE45495E7F16D5032443AA79BC243F4C644F0B2A02D6F046FDF8226AAB6807C9

完整测试/语法/编译/宿主SHA和脚本SHA：docs/plans/reports/logs/plan08-review-gui-activation-final-tests-hashes.log；初次tests.log/static.log保留；不支持宿主原文在plan08-review-gui-activation-unsupported-host.log。534项冻结保护baseline来自round3已核before，最终逐文件实际重算无变化，完整SHA/git在plan08-review-gui-activation-protected-git.log及protected-{start,end}.json；这是冻结baseline对当前文件核验，不冒称本批开始时另做过一次534重算。所有辅助命令已wait，无产品Child或观察器留存。真实激活/业务GUI必须另单安排，旧零输入历史不改，完整Plan08未完成。

## 2026-11-15 V2/v3真实GUI：安装调用卸载、存储及正常退出闭环

本轮为Lead原授权的一次执行，连接中断发生在任何产品启动之前。恢复时核无本轮日志/fixture/执行器，之后才新建target/test-tmp/v3gui544c908a7cbe43d4922e3164a293590f与短source target/v3srce863f227。没有重复启动或延长已建立截止。唯一正常app启动11:31:23.2600801Z，PID36584/start11:31:23.8276701Z，固定原主HWND200568，原总截止11:49:23Z；11:40:48Z左右经真实GUI退出。固定物理pwsh7.6.10；指定v3四脚本SHA起始全部匹配，JSON入口无需caller默认参数。

候选为4b28/bin/hub-app.exe，SHA550289D3EA021B1683FD4ADA34CC910F7D7DE631F1F1E60AAC90AFF9D67068A7；hub826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED，hubd5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3。534项source/config/F157/assets/receipts保护前中后最终逐SHA不变，三个副本readonly保持。provider普通复制，SHA97EB0F90C3FCA002910AE57081F73E76A1CE299F5F87013292FB0CB4F071D9D3与native index一致，无构建/下载。fixture仅com.example.v2gui 1.0.0，run输入probe必填integer、mode可选fast/slow。

### 真实执行通过范围

- 25秒冷观察未输入/CLI预热。startup日志初始offline sequence0后hello-ready/finished ready/snapshot connected sequence1；OS实际app与同candidate hubd39728身份核对。退出前记录到同candidate后继hubd7852/start11:36:53.3081553Z（stderr有child-spawned/hello-ready），如实保留生命周期，不假称整个验收始终一个daemon。
- 实际查看caption-before.png，1942×1256整窗物理矩形(266,266,2208,1522)、DPI144。以window(800,20)/screen(1066,286)空白标题栏证据调用v3，WindowFromPoint/root/rootowner/owner/HTCAPTION等guard通过，唯一caption click=1，foregroundConfirmed=true。实际查看activated.png后才进入另行授权的业务输入；没有SetForegroundWindow/AttachThreadInput/置顶/热键或他窗操作。
- GUI添加来源前实际图确认完整D:/HUB/target/v3srce863f227；提交后显示“尚未检查/尚无来源观察”，未出现旧invalid_response。显式检查来源后显示“来源已检查·1个工具”和V2 GUI Fixture精确1.0.0候选。点击安装此版本，出现已安装1.0.0，监控实际结果ok:true、restartRequired:false。原not-refreshed解析GUI阻断在本轮该路径未复现。
- 工具详情GUI启动后资源区出现真实PID19120、运行版本1.0.0、运行UUID；初次CPU未提供而memory已观测7,426,048 B，随后CPU真实0%、累计31ms、current/peak7,503,872 B，说明进程树CPU与单工具工作集的区分文案可见。没有按安装版本伪造这些资源值。
- 实际共享SchemaForm空probe提交显示“probe为必填项”；输入1.5提交显示“probe必须是有效的整数”；清空再输入7，合法GUI调用一次，监控显示com.example.v2gui.run已完成、native-live-log及返回echo.probe=7。未用CLI/API代调用，mode保留未设置，未执行slow取消。
- GUI卸载按钮→原窗口内确认→本地目录正在更新→操作已完成且工具详情找不到此工具。provider19120归属image/hash曾记录，随后已退出。实际安装→启动→调用→卸载闭环成立。
- 设置页本地服务已连接，未测用量正确“尚未统计”，不再冒Not connected。点击统计目录，摘要与完整逻辑占用均2.8 MB；store2.7 MB、data116KB、tools0B、plugins目录不存在(0)/0B、logs及desktop0B。超过5秒不再次请求，摘要保留2.8 MB并标“此结果已过期，请显式重新统计”，表格保留最后观察。原存储摘要GUI P2在本轮路径通过。
- 真实退出与后台服务三选一弹层：先取消，原界面保留；重新打开后点击“停止本实例服务并退出”。主Process正常exit0，daemon与WebView全部结束；无CLI stop、无kill、无cleanup.signal触发。执行器30088已wait且异步stdout/stderr闭合。

### 确定展示残余（未修改产品）

P2-A：来源ready且itemCount=1时，一边显示1个工具及可安装候选，一边显示“最近观察没有候选工具/这是一次成功的空观察”。refresh-settled-before.png及install-after.png均直接复现。生产App.tsx:3715–3729的CatalogSource状态分支对所有非error/non-not-refreshed无条件渲染EmptyState，未检查itemCount===0。最小修复为仅成功空观察显示该空态，非空ready不显示；保留not-refreshed/error/retained语义并补ready非空不出现空态回归。该问题未阻止实际安装，但不能把当前目录状态展示全签通过。

P2-B：同一工具详情资源区已报告运行版本1.0.0/PID19120/UUID，而右侧版本信息仍“运行版本未提供”并称“运行版本未上报”。App.tsx:3305硬编码notReported，runtime-status-note依catalogState选旧文案；detail-capabilities-after.png/detail-return-after.png与uninstall-top-after.png保留证据。最小修复应使用经过当前工具/版本/运行身份核验的资源观测，未知或旧身份时继续未知，不能从installedVersion猜测运行版本。另i18n.ts:494与501把memoryState和memoryReason均译“内存状态”，当前已观测与未提供两行易混淆，列为文案问题，不据此否定真实内存值。

### 证据与边界

本轮37次业务执行器鼠标单击（含安全空白聚焦/滚动等）＋1次独立caption激活；输入source27字符、非法1.5三字符、合法7一字符及一次CLEAR。exit-request日志对应一次页面滚动位置已变化后的表格空白点击，并未触发退出；before/after原图完整保留，重新实际定位后exit-dialog才是有效退出请求。对此不虚报按钮成功或产品退出失败。其他点击每次固定原HWND/进程身份/foreground/geometry检查，未向未知窗口输入。

exit-stop-owned脚本因点击后产品已退出，after截图保护按预期抛process identity mismatch（exit1）；不能把该辅助截图失败冒作产品退出失败。真实主执行器exit0、正常app exit0及独立进程终态证明退出。自有记录：app36584、原daemon39728、后继daemon7852、provider19120，以及WebView35060/38520/39084/39092/39112/39276均退出/不存在；外部IME集成排除未操作。未执行托盘点击、关闭隐藏/恢复、reused模式、语言/暗色、本轮目录偏好/GC/插件配置、OS自启/凭据/Mac/公网/customUI。DPI144的client1920×1200为物理尺寸，不冒CSS1280或375；runtimeAssetsLoadedVerified仍false，运行image及截图不等运行资产字节证明。

全部日志前缀docs/plans/reports/logs/plan08-review-v2-gui-v3-，原始截图与进程收据在本fixture；prepare/executor/stderr/activation/source-add/source-scroll/refresh-settled/install/required-negative/integer-negative/invoke/monitor-top/uninstall-settled/storage-unmeasured/measure/storage-ttl/exit-dialog/exit-cancel/exit-stop-owned/gui-exit-wait覆盖操作链。during/final.log为完整身份与git，static-findings.log为确定源码位置，screenshot-hashes.log为所有原图SHA，input-summary.log为输入计数。没有更改旧候选receipt未运行历史，没有产品源码/锁/候选属性/OSstore/用户数据或网络动作。

结论：本轮两个原GUI阻断的指定修复路径、普通本地安装调用卸载、存储与正常stop-owned退出已有真实Windows GUI证据；仍有上述展示P2与未验平台/功能。不能称普通桌面所有项目或完整Plan08通过。

## 2026-11-15 F161：V2/v3显示P2修复独立复核

结论：P2-A、P2-B在本轮代码/Node/SSR范围关闭，中英内存状态/原因标签区分通过。当前F161可作为下一candidate的固定构建输入；本轮未构建candidate、未启动产品或GUI，不能替代修复后的真实GUI复验，也不关闭完整Plan08。原V2/v3真实GUI的安装、调用、卸载、Measure及stop-owned退出结果与原显示缺陷截图保留。

### P2-A：非空目录不再显示成功空观察

实际App的CatalogSourceCard调用生产catalogSourceBodyState，仅ready且itemCount=0渲染catalogSourceEmpty。独立探针用真实TauriHubProvider.getCatalog处理五份原生JSON，验证未检查、ready候选、首次错误、成功空观察、错误保留候选五态；未知/secret字段仍拒绝。ready候选即使被过滤或隐藏至无可见项，也不被改称成功空观察；错误保留候选仍经生产catalogInstallOperationFor拒绝安装。实际App私有CatalogSourceCard在中英SSR中逐态验证空观察文案出现范围。其候选列表仍使用原sourceId关联与安装helper，没有改宽parser。

### P2-B：运行版本来自当前资源观察

App的tools直接取snapshot.tools；selectedTool由该数组查找，生产selector接收snapshot/current snapshotRef、provider/current providerRef与selectedId。commitSnapshot及replaceSnapshot同时写入ref和React state，正常资源更新不会因永久引用差异持续退回未上报。DetailPage的侧栏运行版本与runtime-status-note共同使用同一个runningVersion值；独立实际DetailPage SSR分别核有值及null、中英路径。

独立真实TauriHubProvider.getSnapshot原observed快照返回1.0.0；连续三次有效新sample更新仍返回1.0.0，installed version改为9.9.9不会把运行版本改成安装版本。warm CPU尚需双样本时有效资源身份仍能报告版本。旧provider、不同current snapshot/session/sequence、旧tool对象、停止（同一snapshot对象且connectedToolIds为空）、缺失/非法ownerVersion/runtimeId/PID/sample时间、unknown、runtime-version-mismatch、process-exited均拒绝。新run/PID的当前tool可以显示版本，而前一run旧tool对象不能串入当前snapshot。

身份边界：selector消费native已验证的当前资源观测，不能在一个自称当前的对象中自行证明PID/UUID确为OS当前进程，也没有第二个独立运行身份来源可比对。native resources.rs以tool+ownerVersion选择观察，错版本返回unknown及null身份；运行句柄校验仍属于既有native链。本次不新增OS开始时间能力，也不把正整数sample时间解释成实时保证。installed与running不同的探针只证明不从安装版本推断；现native若安装版本与观察owner不符会先返回runtime-version-mismatch，不冒这种人为变体为新的native生产状态。

### 内存文案与真实组件

生产ToolResourcePanel SSR确认中文“内存状态”/“内存原因”、英文“Memory status”/“Memory reason”分别存在；无新增数据语义。实际App组件通过target内只读loader在内存中额外导出私有组件供SSR，无产品文件修改、无DOM/WebView或浏览器执行。

### 独立门禁与证据

日志均位于docs/plans/reports/logs/，前缀plan08-review-v3-display-p2-：

- targeted.log：固定物理Node22.14.0运行catalog-stage15、runtime-version、resource-observation，23/23通过。
- independent-final.log：独立生产helper/provider与资源SSR，4/4通过。
- components-final.log：同上加实际App私有CatalogSourceCard/DetailPage双语SSR，5/5通过。
- typecheck.log、fmt.log、lint.log：desktop-ui typecheck、root fmt:check、root lint均通过。
- environment.log：固定物理Node22.14.0和本地pnpm9.15.5。PATH前置同Node路径供脚本子进程使用；没有下载。
- static-and-development.log：实际生产接线和native资源合同，以及开发初红灯2例、定向23/23、完整161/161和type/fmt/lint原日志审阅。开发161未在本轮无条件重刷，不将开发日志算独立运行。
- fixtures-final.log：五份catalog与三份snapshot逐份对照原target输出，八份字节一致；没有改写原生时间或手工补键。
- start-final.log/start.json、end.log/end.json、compare.log：523项本轮当前输入与保护清单，前后hash/size/readonly零差异；包含native最终269条、.cargo/config与tauri配置、e25a/V2三exe及manifest/final-receipt、Mac delivery包及receipt。V2/e25a exe仍只读。未套旧F534全同要求；当前F修改是本轮授权输入。

初始核验工具的路径正则与fixture同名多副本匹配失败保留在start.log、start-retry.log、fixtures.log；修正独立核验脚本后通过。independent.log的唯一失败为探针误写英文期望Memory state，实际产品正确为Memory status；修正探针后通过。components.log为target loader字符串换行语法错误，改正只读loader后5/5通过。这些不是产品缺陷，原失败日志未覆盖。

冻结核心身份：App 1FDDCCC86109E4280443CDB76F950B77C42DD8AE1C9A215C41126DFC3C2D7835；catalog-presentation 50F9B3999FF257B40FCFD2005F1AB7BB787E4FB16EA460708DD57493B4080179；runtime-version C95B53592806F28203503E5D04D83941D843E5C022ABE5471042CD158B49CB19；i18n 27E0B98C57578FD6A033C3972B6E69141AE260E36FF03F92AA151A5793CE1DA6。JS index-BNj9hQrJ.js 53752CEA98D49E4494BCC3E7AA0AF76415E0E17D6F1646124E309AAF865C3EA6；CSS index-C7T36h1w.css 9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8。parser仍4CF8E865D95FE7B129D65C48FD1F48C78A61188DD3A53632E5555B26D65C7A4D；native-final-index仍77C6DB2F5A06B0871C4B929416623C8893BA31CA0EC34EF3DE0DA20D9816C9A5。

无确定残余阻止此F构建下一candidate。剩余是新candidate固定身份与修复点GUI复验；本轮无runtime assets加载字节证，runtimeAssetsLoadedVerified不提升为true，custom UI gate/真实iframe、Mac/公网/OS能力与完整Plan08仍不作新增签收。全部Node核验进程已wait完成（包含session20381 exit0），本轮未开端口/服务/产品Child，无新增timer或Child遗留。

## 2026-11-15 candidate V3身份及一次针对性GUI尝试

阶段1身份可收；阶段2正常冷启动及connected通过，但唯一普通caption激活在输入前被点归属guard拒绝，实际激活点击0、业务输入0，按订单停止并收束。P2-A/B保持F161代码层关闭，新V3真实GUI显示修复未执行，不算通过或产品失败。完整Plan08未完成。

### 身份与构建

根：D:/HUB/target/acceptance/plan08-0b0e3dfb-9bbd-427e-9a1a-082eea9c1659。三exe逐字节匹配origin：hub23036928B/826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED；hubd22999040B/5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3；app32563712B/EB51E221DCFF2E9F7F8B2231E711037AA151C5AC2BDB620FCEF514DE6E2B5960。三个副本readonly=true、nlink1、与origin不同fileid/samefile=false，origin nlink2未改。

manifest8601D209F26B89AF54D982EBABDCE08FF9A0EFB403F5ADF383A574745A452E27；final F06C39BCCF77009621ACEC1BFC0AD08EF7E68AA996D8ECDCB350B1B66B9EBBAE；external6E5638C60A5F108AE5180D6AC539194BB87CFC5A2DF5EF81FAD96C7021E2772D；inputs6048D6C284D7A3AC52E195F86C26ACB2EDBACBFA9B2503387136D2D4B445C3F0。外部收据核manifest/final，final指向manifest，无文件自hash循环。17项command receipts、14项selected、28项完整日志hash通过。已读完整CLI/app合并stdoutstderr、实际featuretree和工具链receipt：wait0，物理Rust/cargo1.89及Python3.14.4，scripts/cargo.py locked/offline/j1、显式reviewer-target/cargo-home、CLI default无hooks、app default+desktop、本地Wry0.53.5、devdebug1/test0/incremental0。保留既有Wry lifetime warning1；无release/tauri dev/前端重build。

F freeze67/source497/input566/protected327/native269实际逐文件匹配；dist恰3。indexhtml59916929749EC24831F9F89BD958E9BA23EBE2946F338E278A8468FE0FE0C062、JS53752CEA98D49E4494BCC3E7AA0AF76415E0E17D6F1646124E309AAF865C3EA6、CSS9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8。native source176聚合C6E3FABD5C2EBF8CEAB41EE647CCC39E0EF0873338328CDE4AF452BB45586334和vendor79聚合351287F0895A8E9D1BB28BE7B0FC402BF1C2C9E57C7B67BDBB915DDA056723E5按canonical JSON算法独立重算通过。历史BUILD-cli/app-PRE/POST、FINAL-POSTBUILD、COPY-POST各566条等于原input集合。当前565项原值+唯一授权矩阵D1ADE83B6F491D66FCCF428AED7876BAC84A9236A685A6C8FFA6FC4CDF0A27D1例外，不冒566历史全同。F157→F161授权diff12包括文档推进/新旧JS更替。

prepared owned/reused空、reuseReady=false；固定throw recipe仅阅读未执行。旧manifest未运行历史保持，新增实际运行只在本报告和独立外部日志记录。旧V2/e25a/Mac包保护保持。独立合并631项前后相等，启动器另有571项pre/post相等。运行中核OS image/start/HWND与daemon image/SHA；未另采完整631项运行中清单，不能以构建输入冒runtime assets字节证。

### 本轮GUI及阻断

fixture D:/HUB/target/test-tmp/candidate3guie60b55e07d594071849bdeede190a4aa。新target source普通copy已核97EB0F90C3FCA002910AE57081F73E76A1CE299F5F87013292FB0CB4F071D9D3的provider及合法manifest/schema，未GUI添加/安装。home/temp/AppData/profile全隔离；物理pwsh7.6.10及v3激活/identity/deadline四SHA匹配，无CLI预热，异步排空stdoutstderr，2MiB预算。

唯一正常启动12:28:40.2784802Z，app15044/start2026-11-15T12:28:40.9291635Z/固定原HWND1315940，标题HUB · Plan08 V3 验收。固定18分钟Stopwatch总截止12:46:40.2703470Z未延长。native stderr为begin→child-spawned23108→hello-ready→finished ready→snapshot connected（session615cbf5e-d80b-4a63-abac-db65e1b950f3 seq1），全部在输入之前；证明正常启动，不证明业务操作。

12:29:20.8857741Z只截本app caption-before.png并实际查看，screen rect190,190,2132,1446，DPI144，client1920x1200；不当CSS1280/375验收。已阅标题栏空白点screen900,212，实图hash/时间/geometry存caption-evidence.json。12:29:34.8066670Z唯一激活预验拒绝，原文：Activation rejected; zero input: PointOwnerMatches。

WindowFromPoint点归属未匹配目标PID，发送任何输入前失败；没有取得HTCAPTION可点击证明。PrintWindow能截内容不证明该screen点未被遮挡；没有读取他窗内容/身份或确认遮挡者，不能归因MuMu或产品。没有改点重试/强抢前台/另开第二轮。activated.png因此不存在，查看该文件失败只是无产物。P2-A ready1、P2-B运行侧栏、双语切换、Add/Refresh/install/start/invoke/uninstall/storage/正常UI退出全部未执行，旧V2已过范围不移作V3证据。

收束：核daemon23108为本轮app子进程且精确candidate image/SHA；同home固定hub stop PID4692 exit0并wait daemon结束；cleanup.signal触发原启动器app Process kill/wait，非正常GUI退出。已记录app15044、daemon23108、WebView34732/26404/29784/35708/21560/38112最终均结束；主执行器session7991 exit0，流全部关闭，外部集成/IME不操作。无Child/端口/observer遗留。

完整日志docs/plans/reports/logs/plan08-review-candidate3-前缀：identity.log、build-review.log、coverage.log、prepare.log、executor.log、stdout.log、stderr.log、caption.log、activation.log、ownership.log、cleanup.log、owned-final.log、postidentity.log、pre/post.json。原图位于上述fixture initial.png/cold25.png/caption-before.png。命令准备阶段一次PowerShell数组语法错误发生在执行前，未启动产品，修正后仅启动上述一次。

终态：构建身份可收、冷启动通过；点归属证据不足阻断输入，两P2新GUI未验，无新确定产品缺陷。runtimeAssetsLoadedVerified仍false，customUI gate未开放，未新增iframe/Mac/公网/OS签收。后续如继续须另行安排可信可点击目标窗口环境，本轮已结束，不循环协调或重复启动。

### 2026-11-15 手动会话第一步：窗口消失只读核验

用户在KooPC找不到手动验收窗口。14:26:24Z至14:26:41Z实际核验：原app28776和daemon5768不存在；原HWND331474 IsWindow=false、owner=0；执行器session15607返回Unknown process id 15607。原总截止15:07:10.1632439Z尚未到，不能归因为45分钟到期。原执行器3696、UIA记录的WebView34128/35384也均不存在（详见executor核验日志）。

原transcript和stderr最后写于14:22:35Z，只有启动ready/connected与初始UIA记录，无正常退出、finally收束或transcript结束记录；fixture无cleanup.signal、cleanup stdout/stderr、owned.json、after.json。因此先前“保留会话”在当前已不成立，不能继续用旧截图证明窗口存在。工具会话和进程同时消失且缺finally，与宿主作业被回收相容，但没有明确宿主销毁receipt或退出码，尚不能确定turn结束自动回收为唯一原因，也不把它报产品缺陷/正常GUI退出。

当前读取器SessionId1、WTS active console SessionId1；原app已不存在，无法补证原app/执行器当时所在desktop/monitor/virtualdesktop/cloak/实时标题。未对他窗正文/标题、MuMu或用户进程执行查询或操作，无截图/自动输入/移动/ShowWindow/激活/重启/cleanup。三候选exe仍原SHA且readonly。最短用户定位结论：该窗口已退出，无需继续在桌面寻找；后续应先确认可跨turn保留的会话生命周期，再另行安排启动，本单不重启。

证据：docs/plans/reports/logs/plan08-review-v3-manual-window-locate-initial.log、final.log、executor.log（各文件均完整前缀plan08-review-v3-manual-window-locate-）。本单结束，不延长原截止，不签任何业务/P2验收。

## 2026-11-15 用户Explorer持有V3手动会话：仅退出界面终态

入口D:/HUB/target/test-tmp/plan08-v3-user-launcher-2b8eb063/Open-HUB-V3.cmd，由用户亲自启动，真实app28240/创建FILETIME134392274251203112（14:43:45.1203112Z）/V3 app EB51E221…，父物理Python41212；不是旧toolmanual实例，也非testOnly。用户操作、reviewer全程只读，未注入/CLI代操作/自动输入/关闭/cleanup/重启。

本次实际步骤：用户看到HUB，依次手动进入运行监控、设置连接状态、打开当前HUB托盘菜单、点击退出…并确认仅退出界面。step1–3实图均显示本地服务离线；监控当前调用0/已连接工具0，设置“尚未连接”，无具体错误码或恢复按钮，退出与后台服务未提供。step4凭popup#32768 HWND988226/PID28240及GetGUIThreadInfo同线程menuOwner464160/PID28240双证据确认菜单归属，再仅截菜单；可见HUB离线、更新0/0、打开HUB、退出…。step5确认框明确“原生报告该服务并非本壳独占或当前离线；本窗口不会停止服务，服务由其所有者管理。”只有“仅退出界面”和“取消”。不能由合并提示判断一定reused，更不能建议stop-owned。

用户选择“仅退出界面”后，run/final.json于2026-11-15T15:27:30.361683Z记录state=app_exited_waited、pid28240、exitCode0、waitCompleted=true、captureThreadsComplete=true、noAutomaticCleanupOrRestart=true。stdout rawBytesDrained0，stderr655；两流completePipeEOF=true、pipeReadFailed=false、safeLogWriteFailed=false。stderr.safe.log为710字节，4行未知原始输出只保留摘要，overlong/budgetOmitted均0。没有反推或读取未知原始内容。由此本次正常UI“仅退出界面”及launcher wait/EOF可收；不是X隐藏，也不是stop-owned退出验收。final明确daemonStoppedVerified=false。

15:29:42Z独立只读核验：原app28240、父Python41212及安全启动日志记录的child42860均已不存在；原HWND2364168失效、owner0。仅对ParentProcessId28240作一次限定查询，发现1项SGTool.exe PID43676，创建时间15:13:57Z处于本次app生命周期，属于输入法集成进程，不操作/kill。未广扫全部进程或递归追踪未知后代，不能写“全体相关进程全部结束”。已知产品app与启动Child现已不存在，但无stop-owned因果证明；helper cmd当前可能停在pause，未猜测或查询他窗。Python已wait并结束、日志已落盘，可以告诉用户关闭明确标题的辅助console（HUB Plan08 V3 manual helper - keep this window open），不用再找HUB按钮或重新双击单次入口。

EOF后安全日志确认本次startup begin→child-spawned pid42860→finished outcome=unavailable→snapshot-changed seq1；没有公开hello-ready成功记录或具体error code。足以确认本次确已尝试启动且最终unavailable，与离线画面一致；不足以确定启动失败根因。先前0字节safe日志是活跃期间捕获可见性限制，不能当startup没执行；本轮未patch运行线程或追踪秘密摘要。后端另行只读诊断不在本报告中假签。

三exe/manifest/final及native269+config2/F161冻结保护实际核对无变化，旧候选/Mac不操作。完整证据为docs/plans/reports/logs/plan08-review-v3-user-manual-step1至step6各组日志/截图；本步receipts.log与final-state.log保存完整收据、安全输出及OS终态。原始safe日志D:/HUB/target/test-tmp/plan08-v3-user-launcher-2b8eb063/run/stderr.safe.log，最终收据同目录final.json。所有本步短辅助Child已wait，无新observer或产品启动。

结论：用户手动导航、归属确认的托盘退出请求、真实UI仅退出界面/wait0/EOF通过；本次服务启动unavailable原因仍待安全证据定位。未执行添加/刷新/安装/调用/卸载/Measure；F161两处显示P2的新V3 GUI仍未验，runtimeAssets加载字节仍未证，customUI门仍关闭，不签完整Plan08。

## 2026-11-16 新Explorer启动器v2离线独立复核

结论：USERNAME保留及read1即时安全日志修正通过，但发现一个可重复的异常收束P2，暂不建议交用户双击。仅需修启动器错误路径的capture线程join，再定向复核；未改产品/候选，本轮没有真实启动或GUI结果。

新目录D:/HUB/target/test-tmp/hub-v3-manual2-55d8e21a。入口.cmd SHA EA5FBF6ABC9A099B40149F6F4CB4839A8E07F97643A98694CB43903B643D1430；launcher.py 2C514D177142D90848BD5245DE3553CEB22444214E461795ED91ABBD2A05AE01；test_launcher.py C74EB267F41012691BB6B7633EB831ED6716FD54BBC33DBE809FC514DAF0C29B；README8D13A59052C159BC3667D52ABF48F979D4F3A81A66E9A9612AD48F817F8A1B54；deliveryreceipt9AB86E6A0075564D881CF8283435089FC4E0417DD0C8163283703988A4BDA4B8均匹配。固定物理Python3.14.4 SHA7CA24F26D6E3F463419EE4F537DDD3ACD312C38FE45E678CCE08572F26A8BD1A核实。

### 通过范围

完整审.cmd/launcher及冻结native transport_tcp.rs：USERNAME为必需父环境原值，DOMAIN native可选，未提供不编造、提供含空值则保持。缺失/空/空白USERNAME在preflight阶段typed拒绝，未建立claim/run或spawn。独立测试只使用公开合成账户，未读取或输出真实账户值；元数据仅presence/preserved布尔，父环境不变。HOME/HUB_HOME/USERPROFILE/AppData/temp/WebView/HOMEDRIVE/HOMEPATH子环境隔离；HUB/TAURI/CDP/proxy/token覆盖不继承，不以整env透传替代修复。

生产read1+完整行flush经真实匿名pipe独立验证：写端保持打开、线程尚未EOF时，已能从磁盘读到小于8192字节的hello-ready整行；关闭写端后线程join、raw SHA/EOF/flush计数匹配。typed startup/snapshot白名单与冻结源码字段对应，UUID、canonical u64、非零u32及状态枚举边界/额外token等字段拒绝；未知仅摘要。原20项离线回归通过，包含预算、write/flush失败持续drain及正常路径wait/join。独立额外环境/管道/typed负例3项也通过。

默认preflight只读；新生产目录无claim/run。永久x模式/O_EXCL单次claim，不删除/覆盖旧claim，无重复启动。未来.cmd仅固定物理Python -I -B launcher.py --launch，紧邻spawn重核精确V3五文件身份/readonly，直接app无shell、CLI预热、工具turn watcher、kill或重启。目录祖先/reparse检查仍是明确静态边界，不冒句柄级抗并发替换。用户退出后正常路径wait、捕获有界join、final和辅助pause保持；离线通过不等新入口已跨turn真实运行。

### 确定P2：process.json写失败跳过日志线程join

最小触发：monitor_child已建立两个daemon capture线程后，launcher.py:364的write_new(run/'process.json',...)发生OSError。异常离开monitor_child，跳过:388的两个thread.join；run_once:342-349 finally只执行child.wait，没有持有/收束这两个线程。

独立直接调用生产run_once，用内存FakeChild及可控read1流、注入仅process.json写失败；结果fakeChildWaits=1、captureThreadsCreated=2、productionJoinCalls=0、captureThreadsAliveWhenErrorReturned=2、realPopen=0。断言原文：metadata write failure bypasses both capture joins。探针finally自行释放流并join全部测试线程，无遗留。此不是真实产品启动、不是用户磁盘已故障，也不是空想安全扩展；是本单要求的错误路径wait/join缺口。真实入口在该记录异常下最终返回时仍可能带未完成daemon捕获线程，导致尾部日志丢失且无可核对捕获终态。

开发20测试中test_record_failure_after_fake_spawn_still_waits只验wait，其tearDownClass另行join测试线程，未证明生产路径join。修复建议仅把已有线程收束放入所有post-spawn出口可达的finally，在app wait之后有界join并诚实保留失败/未EOF状态；不能因此kill/restart、覆盖旧记录或误称capture完整。改完需保留原红灯，复验正常20及该异常探针，不扩产品测试。

### 门禁、保护与交付边界

所有日志docs/plans/reports/logs/plan08-review-user-launcher2-前缀：start.log/end.log及json（388旧保护+5新入口记录=393项，前后完全一致）、compare.log、20tests.log（20/20）、independent.log（4例3通过1失败，上述P2）、static.log（完整静态输入/native对照/工具身份/Git）。探针位于D:/HUB/target/test-tmp/review-user-launcher2/；开发测试仅新增新入口offline-tests文件，未误作生产run。新目录launch.claim/run始终不存在，真实Popen绑定在测试导入前封禁，所有模拟run显式FakeChild。无产品Child/GUI/WebView/CLI/Cargo/网络，短辅助Child均wait、测试线程均join。

旧388保护覆盖候选/native/F161/旧user run公开收据/安全日志/Mac封包等，与新入口当前清单一起前后零漂移；未读旧run/home秘密或未知原始输出。此结果不声称修正了产品、旧unavailable唯一根因或新GUI通过。待上述P2定向关闭后才可交用户新.cmd亲自双击一次；本轮不启动、不提示用户现在运行，不签完整Plan08。

### 2026-11-16 launcher3 独立定向复核：metadata异常capture join P2关闭

结论：新入口 D:/HUB/target/test-tmp/hub-v3-manual3-61f420bc/Open-HUB-V3.cmd 可交用户作未来一次Explorer手动启动。本单没有执行入口或任何产品。此前launcher2 metadata异常wait1/join0的失败历史保留；此次是验收工具生命周期修复，不是产品修复或GUI通过。

- 独立复用原production run_once/FakeChild/DeferredStream触发点：process.json写异常后，函数抛回前wait1、productionJoinCalls2、alive2；0.06秒共享预算后final如实为incomplete，两流still_running/pipeEOFfalse。断言发生在测试cleanup之前，最后探针自行release/join，无线程遗留。
- 原20+新12离线回归32通过；另4项独立生产函数探针通过，包含真实匿名pipe写端未EOF时safe完整行已flush可读、typed正负边界、secret额外键拒绝、缺USERNAME preclaim拒绝。所有导入前封禁真实Popen，公开合成parentenv，产品Child=0。
- 静态核唯一finally：context预备于spawn前；metadata/窗口记录/观察/partial thread-start异常均先wait原Child，再对已started线程join；两流共用单调默认5秒预算。正常EOF才complete，final写失败typed fallback保原异常且不覆盖既有收据。未发现本定向范围确定残余。
- 原11环境/身份/preflight/read1/过滤函数AST逐一未变。固定物理Python3.14.4及SHA吻合；.cmd没有自动重启、kill、CLI预热或工具turn watcher。默认只读preflight；新生产launch.claim/run不存在。
- 后端538保护实际包含原393；本轮550文件清单起止SHA/size/readonly完全相同，包含新交付文件、物理解释器、原V3候选、native/F161/旧入口公开证据及Mac保护。三exe及manifest/final保持原身份，未改候选属性。

独立日志（完整输出）：
- docs/plans/reports/logs/plan08-review-user-launcher3-identity-start.log
- docs/plans/reports/logs/plan08-review-user-launcher3-identity-end.log
- docs/plans/reports/logs/plan08-review-user-launcher3-tests32.log
- docs/plans/reports/logs/plan08-review-user-launcher3-independent.log
- docs/plans/reports/logs/plan08-review-user-launcher3-original-red.log
- docs/plans/reports/logs/plan08-review-user-launcher3-static-review.log
- docs/plans/reports/logs/plan08-review-user-launcher3-probe-hashes.log
- docs/plans/reports/logs/plan08-review-user-launcher3-git-status.log

交付入口SHA B999FBAB2793EAAA3D6F196E23696DA613A91AFBA772C2FF5D390EEF0FC7F700；launcher.py SHA26550D6DD3C05CDD2BD585B6B06AD7AEC49BBE1A421303D05D570404A716E88E；receipt SHA7011A029FA1C906AB099A17417135A00F06219B3E98E66068D65EAFA5F1EF3DF。独立脚本在D:/HUB/target/test-tmp/review-user-launcher3。短Python辅助进程均已wait返回，测试线程全部join。

下一步仅由Lead指导用户亲自双击上述新.cmd一次，保留辅助console，先核ready/connected；本轮不代启动。真实新入口跨turn存活/connected尚未验，原离线唯一根因不据此扩称全链证明；V3显示P2真实GUI仍未验，runtimeAssets实际字节仍未证，整Plan08未完成。

### 2026-11-16 Windows托盘四行修复独立复核：固定输入可收

结论：托盘显式图像输入缺口在代码层关闭，未发现本定向范围确定残余。新索引 docs/plans/reports/logs/plan08-windows-tray-fix-native-input-index.json（SHA 0D324958DC5E801808BEEB5F4B62726051EA2FE18AE193EE5249F80A5A975581）可作为下一candidate固定构建输入；本单未构建或运行新candidate，没有实际托盘/GUI验证。

1. main当前SHA 9988B00F34A7867DED34FBD68ADD97F44BF921BCBC2A5692AA45844A0A22AD60。独立按原字节移除default_window_icon/cloned/NotFound三行及.icon(icon)一行，精确恢复旧SHA 5DD4FB02768B8D16A55CA94BFF4B46099FB69CFBF044A6A27FB402800FBAD8C1。原菜单、事件、close-hide、退出确认和owned路径因此未变；无新依赖/前端/config修改。
2. 已读取锁定缓存Tauri2.8.5、tauri-codegen2.4.0、tray-icon0.21.3实际实现。default_window_icon返回manager默认Image引用，clone可供builder.icon；std::io::Error经Error::Io #[from]转换。Windows codegen取配置ICO或默认icons/icon.ico，存在则decode首entry成RGBA并嵌入，流程不依赖bundle.active。配置未显式icon不意味着默认图标缺失。
3. PNG原SHA7AFB3EA2D0E8BFB5B2BF8AF3785D214D0147E477C6D97106247F74C1C5DACF20、ICO原SHA3C4C0AA5FD5B307917AF69755246D412AA59134DF2E8A3838F395C0CC2B78F9B均保持；静态解析证ICO唯一32x32/32bpp entry嵌入同PNG，PNG为32x32 RGBA8、chunk CRC与zlib/行长度有效。不是镜像实现单测或Shell可见性测试。tray默认icon=None；显式.icon进入TryFrom<Image>/from_rgba/with_icon，Windows有HICON才设置NIF_ICON。框架转换使用.ok()，OS资源分配成功仍需真实运行；这不是已证新缺陷，也不声称此次修复证明此前唯一Shell根因。
4. 原索引77C6DB2F完整SHA保持；新269集合及roles与旧相同，仅main授权变化，其余268逐SHA匹配。按原角色集合（包含root/lock）独立重算source176聚合27CEA9741E8CDE31F8D0F348310606A465744F765170F00951293A1412753149；vendor79聚合351287F0895A8E9D1BB28BE7B0FC402BF1C2C9E57C7B67BDBB915DDA056723E5不变。config2、F16167、完整dist恰3文件吻合。后端798保护仅main历史授权变化，本轮加入索引/收据/物理工具的808项start/end完全相同；旧候选/launcher3根交付/公开固定收据/Mac包保护保持，活跃safe日志仅stat，不纳全run零漂移。
5. 独立核8份工具收据及完整日志SHA/waitExitCode0，含物理Rust/cargo1.89版本、定向fmt、features、desktop check/Clippy。命令经scripts/cargo.py，--locked --offline -j1，显式reviewer-target/原cargo-home/RUSTC/RUSTDOC，dev1/test0/incremental0，default+desktop、无test-hooks、本地Wry0.53.5。check与Clippy各保留已有mismatched_lifetime_syntaxes警告，不称零warning。本单未重跑Cargo或占构建窗口。原source聚合集合两次预检AssertionError及修正通过证据保留。

独立证据：docs/plans/reports/logs/plan08-review-windows-tray-fix-{start,end,gates,static,git-status,probe-hashes}.log；完整start/end清单同前缀.json。自有target/test-tmp/review-windows-tray-fix探针仅读文件/哈希，短辅助Python全部wait完成，无产品Child、线程或端口遗留。static探针最初使用系统GBK读UTF-8失败，原日志保留static-encoding-failure.log，显式UTF-8后通过；一次工具编排JS语法错误未执行shell。均非产品失败。

用户当前candidate3仍是旧EB51E221...原生字节，未包含本修复，本单未查询或操作其进程/GUI。后续须新candidate真实验证托盘图像/隐藏区、最小化与X关闭差别、Open/双击恢复、退出确认/stop-owned及图标撤销。新check产物不是candidatebuilt，运行资产字节未证；不签Windows或完整Plan08完成，Mac仍暂缓。

### 2026-11-16 candidate V4及手动入口独立复核：两阶段均可收，未启动

身份结论：D:/HUB/target/acceptance/plan08-1a12fff0-02f5-452a-a986-7299eda859a8 可收为包含已审托盘修复的新固定候选。hub 23036928B/SHA826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED、hubd22999040B/SHA5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3、app32564736B/SHA0946986346D8A18E78DF8E7443AEBFFDC8EA77D24F3A98281BE288F9A49399C1均逐字节核实。三新副本readonly、nlink1；实际source/copy fileID与copy收据一致、不同fileID、samefile=false，origin nlink2保持。origin app由EB51E...授权重写为094698...，旧candidate3独立副本仍EB51E...；未修改任何属性。copy收据readonly字段对应新副本；当前origin为可写，没有把source误报readonly。

manifest SHA0B7AA8634A0125A0E49B2C512390D7321EC1CECEA25CDF0AE382A9EE1C2DA0F9、final SHA052E097B36DF5BB0F9F6AE393F3D02A491BD913152B58CC1A94AF02B02A105FF、external SHA E5321EC60DE3F5F5B572D3A446E50FA0501BFCFEB056702A31C77EA72C78F68A通过。收据链由external指final/manifest，final指manifest/copy，manifest指inputs/commands/logs/producer，无自hash循环。新nativeindex0D324958...、main9988...、source176聚合27CEA974.../vendor79聚合351287...、root/lock/config及F16167/dist恰3逐实际匹配。

输入覆盖：497 source及507 allInput集合/聚合与扫描根实际文件相符；独立从原preflight/build-run/package完整日志抽取9个阶段（preflight、tools-pre、CLI/app build pre/post、package-pre、copy-post、candidate-final），每阶段各507条SHA均精确对应inputs，而非只读计数声明。797旧保护当前核实；唯一矩阵授权append已按原111094字节前缀恢复D1ADE83B...及追加片段SHA验证，当前完整SHA269012CDCDFA23E55350FF4E38323D4643884B3D79D822D97AC932244C01F62B。没有称当前507全为原字节。本轮综合876项身份清单start/end完全一致，包含新候选/入口/收据及旧候选、launcher3固定公开记录和Mac保护；活跃safe日志仅stat，不纳全run零漂移。

构建证据：独立核12份已有命令收据wait0、完整合并stdout/stderr及log SHA，物理Python3.14.4/Rustcargo1.89的路径/字节、显式reviewer-target和原cargo-home、scripts/cargo.py --locked --offline -j1、dev1/test0/incremental0、CLI默认无test-hooks/app默认+desktop和本地Wry0.53.5均一致。保留app构建已有mismatched_lifetime_syntaxes警告；不称zero-warning。本单未运行Cargo/link/distbuild。owned/reused prepared目录仅空目录，reuseReady=false，recipe固定throw未执行，candidateBuilt=true与gui/product/runtimeAssets/customgate=false仅表述封包时历史，不因未来用户启动追写旧receipt。

helper结论：D:/HUB/target/test-tmp/hub-v4-manual-52158cda/Open-HUB-V4.cmd 可收为未来用户Explorer单次入口。cmd SHA0999162DC657E0E0061940BFF5B6008E4D83144B5C96D281FFECE4728D81E433、launcher SHA FDCC31AC0A77EDDE24E9C170F8ADC35120D70B9FF12F5F40948457AA455FF066、delivery SHA8AACD4D6957E6253DD3E401290F4C917C72BE69DD85F52116CDF20787100FC88通过。相对已审launcher3，20函数AST完全相同，preflight仅version3→4，顶层仅candidate路径及相关SHA映射，.cmd只改V4名称，12项lifecycle测试逐字节相同；原20项测试仅对应版本断言变化。V4映射真实五文件及manifestversion4吻合，不会仍选择V3。

独立原20+生命周期12+mapping2共34项离线全部通过。全部模块导入前封真实Popen、公开合成parentenv；逐五文件错SHA均在claim/run/spawn前拒绝，默认preflight只读。USERNAME原值必需/DOMAIN可选、环境隔离、read1完整行flush/typed秘密过滤、永久claim、postspawn wait后共享5秒预算join、异常保真及final拒覆盖均保持。所有Fake线程已release/join，remainingThreads=[]；短辅助Python已wait，生产Child=0，新生产claim/run不存在。没有执行.cmd/真实--launch，没有查询/操作用户GUI或进程。

完整独立日志：docs/plans/reports/logs/plan08-review-candidate4-identity-start.log、identity-end.log、build-audit.log、helper34.log、git-status.log、probe-hashes.log（各文件均同plan08-review-candidate4-前缀）；start/end.json保存876项。脚本位于target/test-tmp/review-candidate4。本单两部分均无确定阻断。

后续由Lead安排用户先在旧V3内正常结束当前验收会话，核旧app退出后再亲自双击新V4入口一次并保留辅助console；本单不替用户关闭或启动。实际V4启动/ready/跨turn、Windows托盘与隐藏区图像/最小化与X差别/Open或双击恢复/退出撤销、GUI显示P2和runtimeAssets实际字节仍待验证，不签Windows或整Plan08完成，Mac暂缓。

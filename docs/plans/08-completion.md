# Plan08 完成矩阵

本文件是原 [Plan08](08-desktop-ui.md) 的唯一开发完成矩阵，后端维护。2026-11-14 起按用户“请先把08部分开发完整”扩展实施；不是整项完成声明。独立标准见 [完整范围验收](reports/review-plan08-full.md)，已有证据以 [个人 Windows 独立报告最后固定快照结论](reports/review-personal-windows.md) 为准。

## 基线与设计决定

- 固定只读 target/acceptance/gui6-7af3e305-7d594f3a6a7547f0824a37b43e115b88/bin 永不覆盖。7AF3 仅 Windows 本地个人 Debug 核心有条件接收，不代表新工作区代码或完整08已验。R1–R5、PC1、PB1–3、GUI1–6、NB2 已独立关闭；NB1 原无注入历史失败唯一原因未知，受控占用诊断/恢复已接收。
- 继续 React/TypeScript/Vite、自有 @hub/ui 与 CSS token 明暗系统；没有采用原文 shadcn/ui/TanStack Query。按已有系统优先保留等价组件，补齐共享表单/日志/Schema 和组件测试，不为库名迁移。
- 仅 Plan08：Server 只设置入口，登录/团队、安装包/自更新、代码签名发布不在此批实施。MIT 已定。
- native 保留 hub_ui_snapshot、hub_ui_execute({request})、hub-ui-event；实际失效事件 snapshot.changed。普通快照纯读，不启动/重启/发事件；新能力真实接通才列入 settings.capabilities。
- 四份此前被 policy 拒绝文档保持 DOCUMENT_UPDATE_PENDING，本轮不重试、不代写；本矩阵和新原生合同准确记本轮事实。

## 原范围逐项映射

当前收口状态（2026-11-15）：F12–16接线及其全部已知P2已由Lead转达独立Node/契约范围关闭，151tests/type/rootfmt/lint及三份真实Rust快照通过；不等于GUI/E2E。普通原生冻结与F16完整固定dist已构建为新只读candidate，绝对路径/三exe/manifest身份见末尾第十八阶段。candidate尚未启动，仍待独立身份、真实GUI/OS/Mac/公网及iframe功能安全双门；UI固定禁用。

“已有独立”不是同一新 candidate 全项通过；新实现必须另有冻结快照证据。B=后端，F=前端，R=独立验收。18范围项与 reviewer 编号一致。

| ID / 原文要求 | 已有实现及新增开发状态 | 具体缺项 / owner | Windows 证据 | macOS 证据 / 验法 |
| --- | --- | --- | --- | --- |
| 01 进程分离；复用或拉起；关窗继续调用 | owned cold、严格PID/token/port、close-hide、只读snapshot已实现 | B/R：关窗后真实A→B，不用直接B代替 | 固定7AF3 cold 720ms；早期reused/隐藏有限证据 | 尚无本轮GUI receipt；核owned/reused/A→B |
| 02 托盘状态、开窗、退出询问 | native统一app.request-exit确认与app.exit归属复核；更新提示已接；阶段13已接持久语言与全部托盘状态双语 | F新语言合同已接；R：组合后的真实恢复/确认/更新提示，不重做已有按钮 | 原生退出/更新旧限定证据保持，阶段13见本节门禁；真实托盘OS显示未验 | 主壳代码接线，真实桌面待验 |
| 03 开机自启 | 显式get/set、Windows Run/macOS LaunchAgent provider、状态复核/失败回滚及前端入口已有 | R：隔离账号登录/真实OS显示；不再列F尚无入口 | 自动回归只用替代provider，快照不读系统，不算OS验收 | 生产代码存在，受控账户/runner真实登录未有receipt |
| 04 typed管理命令/内核事件 | 3入口、strict ID/字段/序号/有界台账已有 | B/F新合同已实接；R：当前固定候选按钮/拒绝路径，不以枚举占位声明能力 | 既有核心独立过；新接口另测按钮/拒绝路径 | 新接口平台实测待验 |
| 05 iframe/受限postMessage/禁直接Tauri | 清单/core及可信发行/撤销已独立接收，插件P2已关闭；阶段6/7管理器headless与Wry补丁/独立origin指定范围已接收，启用门固定关闭；阶段12补mac安全读取源码 | B/F/R：opaque合法JS/CSS、双有效frame资源/IPC/导航代际及真实MessagePort/WebView攻击负例仍待验 | reviewer阶段7指定范围通过；frame-src none且ui.mount/request固定unavailable，无GUI安全接收 | openat/O_NOFOLLOW与身份/字节变化检测源码已接，Mac编译/平台回归未有receipt |
| 06 共享组件/主题/布局/表格/表单/日志/Schema | @hub/ui Field/DataTable/LogViewer/SchemaForm/主题已实际使用，前端789四P2 Node范围均独立关闭 | R：真实组件交互/布局/E2E；自有组件非shadcn的选择差异保持 | Node22/纯校验/SSR不等于真实交互验收 | 布局/主题/键盘实际平台待验 |
| 07 中英文全部资源化 | 前端资源和切换已有，阶段13持久语言/原生托盘全状态双语已实接 | F持久语言联动已接；R：六视图/错误/系统交互查漏 | Node/原生文本测试不当真实全量GUI无漏译 | 全量双语GUI待验 |
| 08 工具库已装/可装、分类/置顶/排序/搜索 | 已装目录/搜索/安装升级已有；DataProvider持久偏好及前端controller已接；阶段15真实local/GitHub可安装目录/显式来源与精确候选安装已独立限定接收 | F阶段15真实来源/候选已接；R：真实分类/隐藏搜索/排序GUI；不做Server市场 | 阶段8/15原生限定已验，前端Node不当GUI | 同视图GUI待验 |
| 09 工具启动/打开目录 | hub.admin.tool.start等待真实注册及toolId→current受控目录，App实际按钮已接 | R：当前组合的真实GUI/OS文件管理器核验，不再列F按钮缺失 | 默认hub/hubd真实bridge过start→connectedTools且calls仍空；非OS窗口验收 | /usr/bin/open代码存在，平台按钮/链接负例待验 |
| 10 详情说明/历史/能力Schema/依赖/配置/试调 | 真实详情/历史/Schema/依赖/试调已有；阶段14新增工具配置适用descriptor：当前清单无工具设置Schema，不读取/编辑私有值 | F适用状态展示已接；R：真实GUI/Schema非法输入；不把插件配置当工具配置 | 新字段随真实bridge验证，非GUI | Mac实际编译/配置GUI待验 |
| 11 local/GitHub安装进度失败 | local与底层GitHub来源/签名已有 | R：同candidate匿名模式、公网两ref、坏ref/断网安全失败的真实GUI | local真按钮独立过；公网GUI未验 | A1全流程未验 |
| 12 连接/调用/历史caller-target-time-result/取消日志 | 真实反馈/取消/错误/截断已有；阶段12受管CPU及阶段17原Child当前/峰值工作集生产链均已独立限定接收 | F资源字段/独立memoryState/时间戳/未知态已接；R：监控GUI与关窗A→B；OS时间不是原文硬项 | 工作集限owned-process，含shared/private驻留页，不是Job树或独占物理；不当GUI | MacCPU/内存明确unknown，Mac类型/运行未验 |
| 13 插件列表/状态/启停/贡献设置 | 阶段11普通Schema设置与阶段16三kind可信描述/受限宿主均已独立限定接收，隔离门仍关闭 | F三kind禁用入口/信息性toolId父receipt-bound握手已接，Host未App挂且gate关闭；R：真实GUI/WebView，版本/binding不交frame | 阶段16指定39Rust/真实tool+plugin通过，仅冻结原生范围；旧daemon binary未联测 | 阶段12安全读取源码；完整插件/设置GUI仍待Mac实际编译运行 |
| 14 存储路径/占用/GC | HUB_HOME路径/既有GC已接；阶段14storage.usage固定六目录安全有界统计、缓存/未知与原子退出屏障已接 | F显式查询/partial/时间/逻辑字节语义已接；R：真实GUI GC/平台安全，非全home物理空间 | 真实CLI两包安装/卸载/GC后CAS减少且已装内容保持，阶段14原生限定独立接收 | FD相对源码/平台测试已接但未类型check/运行 |
| 15 GitHub令牌/日志级别 | 设置白名单/原子保存、显式credential接口、来源auto/anonymous与前端入口已有 | R：隔离OS存储/真实设置GUI/公网，不再列F尚无入口 | 替代凭据provider/匿名loopback过，不触当前系统store | Keychain源码不等于UI/OS实测 |
| 16 语言/Server入口 | 页面语言/Server占位已有；阶段13native持久语言和托盘路由已接 | F新语言合同联动已接；R：同home重启及组合GUI；Server仅入口 | 旧浏览器偏好证据不代native，阶段13新原生证据分列 | 同项待验 |
| 17 目录来自DataProvider视图 | 已装成员/个人偏好与阶段15来源候选/分类均由DataProvider持久视图确定；旧Appcontroller已接 | F阶段15显式来源管理/完整目录已接；R：真实GUI，不在前端重造排序权限 | 阶段15原生+loopback独立限定接收，不代全目录GUI验收 | 同项待验 |
| 18 新版本卡片/托盘提示 | tool.check-update完整原生链/三值状态、App卡片按钮和托盘信号均已接；阶段9/10 headless限定已验 | R：同候选卡片/托盘真实GUI及公网两ref | 独立Rust/loopback GitHub过，不是公网或GUI | 发现/提示平台运行待验 |

## 原验收与交付物

| 原验收/交付 | 当前证据 | 尚须完成 |
| --- | --- | --- |
| A1 双平台全新状态仅GUI GitHub安装→试调→历史日志→升级→回滚→卸载 | Windows local限定独立闭环 | 两平台各受控公网两ref全GUI；先准备可审阅fixture，发布需明确授权 |
| A2 关主窗口后CLI跨工具调用 | 隐藏/daemon存活有限证据 | 同candidate真实A→B，非直接B或强制kill |
| A3 面板显示且未授权接口拒绝 | manifest/core底座已有独立证据；hubd发行/撤销与Windows资源安全函数开发回归过 | native scheme/context+iframe面板、S01–S06真实WebView攻击负例；不得用后端socket替代面板显示 |
| A4 组件测试/关键E2E | 状态函数/真实核心GUI有证据 | web/ui渲染交互、系统/iframe/Schema E2E；空测试不算通过 |
| A5 中英文无漏译 | 切换/保存有证据 | 全页面、Schema错误、托盘、系统/插件空错忙对账 |
| hub-app/web/ui/web/hub/docs/ui-plugins.md | 工程存在，插件文档为未启用规范 | 实际method/schema/错误/资源/CSP/权限/示例一致；不以文件存在算全验 |

## 阶段与验证

最小原生合同见 [桌面接口](../desktop-api.md)。先给Lead协调前端字段，不跨写TS/pnpm。

1. 系统基础：设置白名单/原子保存→受控open-folder/tool-start→退出询问/托盘→自启动provider。
2. 来源与设置：凭据显式操作/匿名、占用/版本检查、DataProvider个人目录、Schema配置。
3. 安全UI：对齐PluginManifest.ui与ToolManifest.requires归属，再最小扩展manifest、native资源/上下文/授权；前端接隔离MessagePort。
4. F-NORMAL/F-CATALOG/F-UI-GOOD-BAD/F-SCHEMA/F-SYSTEM/F-GITHUB与双语、独立固定candidate验收。

自启/凭据自动回归仅替换provider，不触当前用户系统项。本机Windows可用，尚无本轮macOS桌面runner/隔离账户receipt，不能推断不存在设备。CI声明不是实跑；公网两ref尚未获外部发布授权，先准备文件。

## 本批开发证据

下列分阶段文字保留当时交付边界；后续阶段明确覆盖较早的“尚未实施”状态。阶段2/3已由review-plan08-full.md独立接受headless/真实hubd/fake OS范围；不把这些旧门禁外推到第四阶段新增protocol/core，也不当成真实OS或完整08验收。

- settings.update已写原生实现，仅logLevel/idleTimeoutMs；未知字段拒绝、保留其它DaemonConfig、独占写锁/同目录原子替换；成功一次snapshot.changed，不启动或重启后台。Lead最新同步前端已接严格请求/即时回执/pending释放；仍待Node22/独立与冻结native组合真实UI。gate结果记录logs/plan08-complete-backend-*和阶段报告。
- 不重构前端，不替换7AF3，不启动用户Debug数据。原08仍未完成/未整项验收；代码/开发回归/独立Windows/macOS/公网/隔离账户分别给证据。

第一阶段最终源码门禁（本机Windows，非真实设置按钮验收）：

| 命令/操作 | 结果 | 完整日志（reports/logs/） |
| --- | --- | --- |
| scripts/cargo.py test -p hub-app -p hub-cli --lib --locked --offline -j1 | 通过：app 10、CLI 27；新增配置保留/非法与并发锁拒绝、原生strict/快照纯读/写锁先释放回归 | plan08-complete-backend-settings-tests-final2.log |
| scripts/cargo.py clippy -p hub-app -p hub-cli --lib --tests --locked --offline -j1 -- -D warnings | 通过 | plan08-complete-backend-settings-clippy-final.log |
| scripts/cargo.py fmt -p hub-app -p hub-cli -- --check | 通过 | plan08-complete-backend-settings-fmt-check.log |
| 首轮Clippy | 失败后已修复：error: adding items after statements is confusing, since items exist from the start of the scope | plan08-complete-backend-settings-clippy.log |

第一阶段当时没有重建桌面exe或重嵌资产，c04/7AF3原产物不能冒称包含设置代码；当时仅补CLI配置保存适配，未改core/SDK。第二阶段的新增core管理方法与生成类型见下，不能套用第一阶段“不变”的描述。前端现已完成设置接线，但真实设置UI和后台正常重启生效仍待新冻结组合与独立验证。

### 第二阶段：工具/目录/退出原生源码

- 已接tool.start（UUID accepted→terminal、受控current清单、真实注册后完成，非试调）、tool.open-folder（current目录/身份/链接校验、Win/mac明确OS打开请求）。新hub.admin.tool.start只接受既有可信management会话；15秒总启动预算，缺失/attached离线/不注册均准确失败。旧status缺management_capabilities保持空且不宣告tool.start，新daemon才明确广告该方法。
- 已接app.request-exit与app.exit；托盘退出只恢复主窗口后发同一确认请求；确认UI尚待前端。原生重新校验owned/reused，drain期间不接新写操作但允许取消/查日志；失败/撤销退出释放屏障。取消settings IPC不能提前释放真实写入锁或丢持久化后的失效通知。
- schema新增admin-tool-start-params并兼容扩展admin-status-result；Python/TypeScript生成类型已同步，SDK运行时未动。ToolManifest.ui/PluginManifest.requires及受限caller的批准方案仍未实施；自启动/凭据/iframe仍明确待做，不提前广告。
- 本机app16/core37/protocol18开发回归通过；含真实本轮owned daemon停服/复用拒停（Rust桥路径，不是托盘GUI）、设置取消/退出写入屏障、目录替身/中文空格、core可控启动/无调用历史/不注册超时。Windows未自动打开文件管理器/访问凭据或开机项。Unix链接负例已写但本机不执行，Windows重解析点攻击/真实OS打开仍待验。
- 第二阶段源码初审时，bridge_real新增真实tool.start→connectedTools且不新增calls断言仅编译；其后Lead授权reviewer-target短窗口，默认hub/hubd与provider定向构建、bridge三项动态已通过（日志见下），并回收本轮Child。c04未知owner的app/daemon与只读7AF3未停止或覆盖。PID仅各次只读审计事实，不授权后续按旧PID操作。

| 命令/操作 | 结果 | 完整日志（reports/logs/） |
| --- | --- | --- |
| scripts/cargo.py test -p hub-app -p hub-core -p hub-protocol --lib --locked --offline -j1 | 通过：16+37+18；native-only源码起止一致，不含并行前端资产/候选验收 | plan08-complete-backend-system-lib-audit-final.log |
| scripts/cargo.py clippy -p hub-app -p hub-core -p hub-protocol -p hub-cli --features hub-app/desktop --lib --bins --tests --locked --offline -j1 -- -D warnings | 通过；含真实main和新增bridge断言编译，不覆盖运行exe | plan08-complete-backend-system-clippy-bridge-final.log |
| scripts/cargo.py run -p hub-protocol --example schemas --locked --offline -j1 -- --check | 通过 | plan08-complete-backend-system-schemas-check.log |
| python -I -B sdks/python/tools/generate_protocol.py --check | 通过 | plan08-complete-backend-system-sdk-types-check.log |
| scripts/cargo.py fmt -p hub-app -p hub-core -p hub-protocol -p hub-cli -- --check | 通过 | plan08-complete-backend-system-fmt-check.log |
| 首轮desktop Clippy | 失败已修复：error: adding items after statements is confusing, since items exist from the start of the scope | plan08-complete-backend-system-desktop-clippy.log |
| 第一轮最终lib日志收尾 | Cargo测试71项过；外层资产审计失败：FileNotFoundError: index-DcnIST4v.js，前端并行构建替换旧文件 | plan08-complete-backend-system-lib-final.log及system-lib-final-audit-error.log |
| 执行格式化后的严格源码审计 | Cargo fmt退出0，审计因格式化预期改bridge_real.rs返回86；后续fmt --check已过。新helper对显式writes-source操作单列预期变更，不放宽候选漂移门禁 | plan08-complete-backend-system-fmt4.log |

第二阶段源码初审没有新desktop/hub/hubd；后续reviewer-target的开发CLI产物与c04原用户exe明确分开，不能说旧用户exe/7AF3包含新代码。前端资产正在独立更新，本批native-only门禁显式NOT A DESKTOP CANDIDATE；不拿混合dist、mtime或旧binary补身份。真实UI按钮/托盘、OS打开、macOS仍待后续冻结组合与独立验收，动态bridge也不冒充独立或OS验证。

### 第三阶段：显式自启动/凭据与匿名来源

- 实现autostart.get/set：可替换provider、Windows当前用户Run/macOS LaunchAgents，当前exe+home限定归属、完整内容复核、写后读取核验、失败回滚/无法确认回滚明确报错；仅显式操作触系统，snapshot零访问。启动命令携带--hub-home，Windows参数引号/260字符限制，macOS参数数组/XML转义；不经shell、不停止其它实例。OS调用超时仍保留真实任务退出写屏障。自动测试只用内存provider，没读写本机真实开机项/账号。
- 实现credential.status/save/remove：复用07系统存储，严格GitHub仓库命名空间、请求token脱敏Debug与限长、原始错误不穿透；回执只有present，不进入快照/事件/台账或普通配置。save/remove写后重新核对。系统调用30秒预算、超时不假取消或自动重试，真实OS调用结束前退出仍受屏障保护。
- GitHub source新增可选authMode：旧请求/旧来源缺省auto，优先级兼容；anonymous构造时跳过env和系统存储，native子CLI移除token环境并明确设置模式，升级继承保存的非secret模式。loopback HTTP验证无Authorization，不代表公网成功安装。
- 唯一合同已将这些操作移到“已实现”而非future；前端接线由Lead协调。ToolManifest.ui/PluginManifest.requires、受限UI caller、hub-ui protocol/iframe、个人DataProvider视图/版本检查/贡献设置等尚未实接，不提前广告，08仍未整项完成。

| 命令/操作 | 结果/证据边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| reviewer-target默认hub/hubd/plugin fixture定向build | 通过；非test-hooks，不覆盖c04 | plan08-complete-backend-system-reviewer-build-cli.log |
| reviewer-target desktop_provider example定向build | 通过；非desktop组合 | plan08-complete-backend-system-reviewer-build-provider.log |
| reviewer-target bridge_real --test-threads=1 | 通过3项，新增start真实connectedTools且calls空；动态归属当时冻结源，不套到后续新GUI | plan08-complete-backend-system-reviewer-bridge.log |
| 子进程与source/binary起止审计 | 通过；结束只剩原c04实例，本轮Child已回收 | plan08-complete-backend-system-reviewer-window-end.log |
| 首轮自启app --lib/desktop Clippy | 通过；provider替身，不是OS登录验证 | plan08-complete-backend-autostart-tests.log、autostart-desktop-clippy.log |
| GitHub来源8项回归 | 修正确定性取消观察后通过；匿名不读系统/环境、不发认证头 | plan08-complete-backend-credential-github-tests-deterministic.log |
| CredentialStore既有优先级/命名空间回归 | 通过；显式隔离CI系统roundtrip仍ignored，未访问当前用户真实存储 | plan08-complete-backend-credential-store-tests.log |
| 新原生与CLI --lib | 通过24+27，含OS超时屏障、secret不回显、不落配置、匿名来源持久化和旧请求默认auto | plan08-complete-backend-credential-tests-final2.log |
| 最终原生与CLI --lib | 通过24+27；补Windows原始REG_SZ核验及锁句柄先关闭的本地review修正 | plan08-complete-backend-auth-system-lib-final.log |
| 当前认证源码reviewer-target默认CLI定向build与bridge | 通过build和bridge三项；自启锁guard后续review调整不影响该桥操作路径，其本身另经最终lib/Clippy | plan08-complete-backend-auth-system-reviewer-build-final.log、auth-system-reviewer-bridge-final.log |
| 失败历史：GitHub取消下载测试 | 原Elapsed(())保留；把文件长度轮询改为真实生产write后Notify，删除无关文件保护断言保留，不增加睡眠跑到通过 | plan08-complete-backend-credential-github-tests.log |
| 失败历史：来源持久化新测试 | 原storage_error保留；测试未创建安装后应存在的data目录，修正仅fixture准备，不放宽生产provider | plan08-complete-backend-credential-tests-final.log |
| 失败历史：desktop Clippy | doc_markdown及新测试Default::default写法已修，后续定向Clippy通过 | plan08-complete-backend-credential-desktop-clippy.log、credential-desktop-clippy2.log |

依赖仅增加hub-app→已缓存/锁定winreg0.56.0的Windows直接边，无新包下载或profile调整。源与最终门禁/构建hash按本批后端审计日志记录；OS登录/Keychain/CredentialManager/macOS、公网两ref/全GUI和独立验收都另列待验，不能拿替身填“通过”。

### 第四阶段：清单兼容与内核受限UI会话底座

- 已实现ToolManifest.ui缺省空、PluginManifest.requires缺省空，使用既有UiContribution/RequiredCapability结构。新增空字段不序列化，保留旧PluginManifest.ui本来输出空数组的行为；先记录旧Tool/Plugin完整JSON golden，再验证缺省/显式空往返字节完全相同。非空UI仍走原路径校验，requires仍校验SemVer，不默认授权。所有查到的Rust构造器已补合理空值，包括reviewer指出external_plugin.rs编译阻断点；没有以通配符过编译。
- Rust Schema与Python/TypeScript生成类型已同步；CAS旧签名包真正安装后清单原始字节不变、描述符signing_bytes相同且Ed25519签名仍通过，tamper拒绝保留。未改SDK运行时、既有签名协议/安装逻辑或lock/profile。
- core新增宿主专用restricted_ui_caller和RPC边界，独立ui:owner:UUID审计身份，不注册provider、不复用工具token、不借CLI身份调用。仅scope内catalog.list/describe、invoke与本会话cancel可用；管理/data/事件/注册/provider反馈拒绝。UUID不可重用，8在途、60请求/秒、累计1024请求，输入256KiB、消息/响应512KiB，timeout_ms只接受1..30000。请求预算耗尽/断开通过既有R5清退自己的调用；scope授予、版本撤销、nonce/frame/session发行仍由后续可信hubd/native主链实现。
- 实际serve_peer+remote endpoint回归覆盖Schema缺required不抵达provider、2progress(started.25→finished1)+1log先于terminal、独立caller审计、跨frame取消拒绝、断开取消/permit归还、在途上限、invoke后立刻cancel不丢失和输出大小边界。接收请求时先登记取消令牌，避免子任务尚未调度导致取消丢失；旧R5慢读/超时/取消/溢出测试仍过。
- 目前没有新的desktop ui.mount/request/unmount能力，hubd未接可信发行/撤销、资源protocol未接、CSP仍禁止iframe。以上不是iframe/WebView隔离验收，也未实现30秒端到端总期限（core当前按阶段使用请求预算）。后续须完成当前安装/启用状态和版本交集、frame绑定、撤权、资源安全与真实WebView攻击负例，不能以本批内核分支代替。

| 命令/操作 | 结果/证据边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| 原旧manifest JSON golden基线 | 通过，扩展字段前记录旧字节 | plan08-complete-backend-ui-manifest-legacy-baseline.log |
| core cli_identity_alone_cannot_authorize_management | 指定回归通过1项；此前reviewer编译阻断已修；后续core全项仍覆盖 | plan08-complete-backend-ui-manifest-core-permission.log |
| protocol/core/CAS/plugins --lib | 通过20/42/14/41；系统凭据真实roundtrip仍ignored 1 | plan08-complete-backend-ui-manifest-caller-lib-final.log |
| 最终core --lib | 通过43；新增输出512KiB边界，源码起止一致 | plan08-complete-backend-ui-caller-core-review-final.log |
| protocol/core/CAS/plugins/CLI/app desktop Clippy --lib --bins --tests -D warnings | 通过；只检查不覆盖运行三exe | plan08-complete-backend-ui-manifest-caller-clippy-fixed.log |
| Rust schemas --check / SDK生成 --check | 均通过，Rust生成同步不是以Python检查代替 | plan08-complete-backend-ui-manifest-caller-schema-final.log、ui-manifest-caller-sdk-final.log |
| 六个受影响crate fmt --check | 通过 | plan08-complete-backend-ui-manifest-caller-fmt-final.log |
| 首轮新增core编译/测试代码检查 | 失败历史保留：遗漏内部测试ui_restricted字段、误用不存在的InvalidInput枚举；已修正测试构造器/真实Schema错误码，未放宽生产断言 | plan08-complete-backend-ui-caller-core-initial.log、ui-caller-core-tests.log |
| 首轮Clippy | too_many_lines测试时序与单variant匹配告警已修，后续门禁通过 | plan08-complete-backend-ui-manifest-caller-clippy.log |

本阶段仅现有c04-target lib/test/Schema example/Clippy；未写reviewer-target，未构建或启动desktop/hub/hubd三exe，没有新增OS app/daemon Child。c04与只读7AF3仍为旧基线，绝不冒称包含新代码。未改autostart/credential稳定实现，四份policy拒绝文档保持pending；本阶段源码/依赖精确hash与起止一致性见上述native-only日志。

### 第五阶段：可信hubd发行、撤销与Windows包资源底座

- 阶段4随后指定10项独立动态全部通过，见review-plan08-full.md的2026-11-15 00:09终态。范围为可信scope前提下内核身份/权限/Schema/在途/取消/permit、旧清单canonical与真实签名安装；不扩大成发行或WebView验收。reviewer发现的本阶段新schema缺失、fmt与missing-docs三门现已补齐并定向复验，原失败记录保留。
- 已实接hub.admin.ui.mount/unmount：可信bootstrap管理连接注入parent session，发行独立single-use UI socket/caller/token；可信current/运行版本、owner/contribution/插件enabled与清单字节决定scope，不接受UI自报requires。工具自身provides与插件仅requires区分，通配与管理能力不授予，仍走真实core权限/Schema/并发/审计。私有凭据只给native，desktop三入口尚不广告UI能力。
- 每管理会话32/daemon128 context；单次listener30秒、hello5秒；每帧授权核验与100ms维护撤销current/依赖版本、卸载、插件停用、父断开和unmount；serve_peer取消后真实排空，shutdown15秒预算，不select丢弃清退future。frame导航/nonce与renderer绑定仍须native主链，不能以管理frame_id字段冒称已完成。参数/权限/不可用错误均不携带secret/本机路径。
- Windows资源函数逐级无reparse打开并持有不共享write/delete的目录/文件句柄；一次percent解码、路径/设备名/ADS/大小/MIME白名单。真实target junction跨包读取拒绝；句柄持有期间父目录rename与文件write拒绝，释放后rename成功。其它平台暂明确fail-closed，需句柄相对openat实现和真实平台回归；没有注册Tauri scheme或打开frame-src。
- 新整serve_peer超大result/describe回归覆盖UiConnection→BoundedConnection关闭该frame、provider pending清空/permit归还及其它frame继续可用；不再只引用wrapper Sink测试。progress保持本通道源顺序，progress/log反馈闭合先于terminal，不承诺跨类型全局FIFO。512KiB超限可能断线，native必须有界结束该context全部pending/撤销资源与port并明确呈现失败，不自动重发；该呈现尚未实施。1024累计预算仍只有guard分支证据，不称连续1024 RPC负载已测。
- reviewer-target定向build默认无test-hooks的hub/hubd及desktop_provider，真实本轮home/source测试通过：CLI local安装、可信发行、独立token不可冒充bootstrap、UI管理/data拒绝、Schema缺required拒绝、真实两progress一log、跨frame unmount拒绝、正确unmount断开与新frame同concurrency=1 provider成功、父断开撤权。本轮hubd PID34756仅为该次归属记录，管理stop后exit0，后续禁止按旧PID操作。没有启动桌面或操作OS账号/凭据/自启。

| 命令/操作 | 结果/证据边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| CLI/core --lib及后续plugins/protocol --lib | CLI30/core44通过；Windows资源夹具首次失败后修仅夹具，plugins44+ignored1/protocol20补过；不是系统credential OS roundtrip | plan08-complete-backend-ui-issuer-lib-final.log、ui-resource-protocol-final.log |
| 重构后的issuer三项真实TCP/serve_peer | 3通过；scope/单次凭据/frame-parent绑定、manifest drift/生产provider卸载/父断开、32实际context预算 | plan08-complete-backend-ui-issuer-post-refactor-tests.log |
| 受影响CLI/core/protocol/plugins/app desktop Clippy -D warnings | 通过，含main编译检查；未build desktop或重嵌dist | plan08-complete-backend-ui-issuer-clippy-refactored.log |
| Rust schemas --check / SDK生成 --check / fmt --check | 通过；SDK只生成类型，运行时未改 | plan08-complete-backend-ui-issuer-schemas-check-final.log、ui-issuer-sdk-check-final.log、ui-issuer-fmt-final.log |
| reviewer-target默认hub/hubd/provider定向build | 通过，locked/offline/-j1/dev1/incremental0；不覆盖c04或7AF3 | plan08-complete-backend-ui-issuer-reviewer-build.log、ui-issuer-reviewer-provider-build.log |
| 真实hubd私有发行/撤销socket smoke | 通过，源码/三测试产物起止一致；无WebView/OS/macOS或公网结论 | plan08-complete-backend-ui-issuer-real-hubd.log |
| 失败历史：首轮issuer/资源夹具 | 路径含..被拒、junction创建参数错误；修自有fixture绝对路径及固定mklink参数，不放宽生产路径校验 | plan08-complete-backend-ui-issuer-tests.log、ui-issuer-lib-final.log |
| 失败历史：首轮Clippy | view/issue过长与get().is_none告警已拆分/修复，不关闭lint | plan08-complete-backend-ui-issuer-clippy.log |
| 进程元数据检查 | 首轮无匹配名字导致退出1；第二轮PowerShell外层展开变量造成.ProcessName错误且显式exit0错误掩盖状态，不计通过；去除变量及强制exit后的独立检查通过 | plan08-complete-backend-ui-issuer-window-processes.log、ui-issuer-process-metadata.log、ui-issuer-process-metadata-corrected.log |

此阶段只交私有后端发行与资源安全底座；原08仍未整项完成。下一批是native ui.mount/request/unmount、context/nonce/session/version、受控scheme与真实WebView无Tauri/跨frame负例。目录DataProvider个人偏好、显式版本发现、插件贡献Schema设置、真实CPU/内存未知值语义与安全占用仍在原矩阵跟踪，不以localStorage或固定假值代交付。前端三项P2（复合default真实提交、嵌套enum JSON类型、repo/.git scope pending与未知query保护）已由reviewer独立关闭；其后双语/六视图仍在开发，本阶段不组合变化dist。四份policy拒绝文档不重试，稳定系统四模块/lock/profile不变，所有动态仅归当前native-only日志记录的冻结源码。

### 阶段5后续：插件运行身份P2修复（已独立定向关闭）

独立阶段5已接受tool-owner发行、资源/受限caller/鉴权与真实hubd脚本的对应范围，但发现插件分支按当前磁盘manifest读取权限、未绑定真实运行manifest；这是静态可达P2，不声称已发生实际越权。此前新schema/fmt/docs Clippy缺口已由独立补绿。此处按新证据修正较早“插件实际运行清单已完整绑定”的表述，不重开tool-owner或阶段4。

- ExternalPluginProcess保存实际启动时规范根；PluginSupervisor仅在真实握手/start/扩展注册成功后记录该进程完整descriptor、根/版本和session。退出/停用/daemon停止先撤身份；正式重新启用已停止插件会重新加载登记路径/清单，运行对象不因磁盘变化热更新授权。不是把磁盘新内容复制到旧运行身份。
- UI新mount必须同时符合实际运行身份、当前DB登记根/版本、当前可信磁盘descriptor。只比较版本不足，descriptor含requires/UI/implements等完整类型字段。同version权限改变、DB仅relink或换root均拒绝；旧lease核原字节和运行generation，原descriptor不变的正式重载也使旧lease失效。
- 新真实hubd脚本plan08_ui_plugin_binding.py：真实原生插件运行1.0空scope→源改1.1加requires→旧EOF/新mount拒绝→正式dev link仅改DB仍拒绝→显式停用启用后A可用/B拒绝→同version改requires到B→旧EOF/新拒绝→重载后B可用/A拒绝；另验同descriptor重载generation和DB改登记root，再正式重载才可用。管理接口始终拒绝。本轮fixtures全target，无OS/浏览器动作。
- unmount ack仅stop.cancel已设置，并未await整个serve_peer；现合同明确“请求撤销”与EOF/closed/最终有界shutdown的区别。原真实脚本本来已在ack后等EOF，再以同concurrency=1 provider的新frame成功证明permit恢复，未以ack冒充排空。

| 命令/操作 | 结果/边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| reviewer-target默认hub/hubd/原生插件fixture定向build | 通过，未覆盖c04三exe，非desktop组合 | plan08-complete-backend-ui-plugin-binding-reviewer-build.log |
| 真实插件版本/同版本权限/root与重载generation敏感回归 | 通过；真实hubd+插件Child+provider，旧socket必须EOF，新scope真实调用；不是替身运行清单 | plan08-complete-backend-ui-plugin-binding-real-final.log |
| 原tool-owner真实发行/撤销回归 | 通过，保留工具路径兼容 | plan08-complete-backend-ui-plugin-binding-tool-regression.log |
| CLI/plugins --lib | 通过30/44；真实系统凭据roundtrip仍ignored1，不计OS验收 | plan08-complete-backend-ui-plugin-binding-lib-tests.log |
| CLI/plugins --lib --bins --tests Clippy -D warnings / fmt --check | 通过 | plan08-complete-backend-ui-plugin-binding-clippy.log、ui-plugin-binding-fmt-check.log |
| Python AST及fixture实际TOML解析 | 通过，无源码缓存写入 | plan08-complete-backend-ui-plugin-binding-driver-syntax.log |

本修复当时未改protocol/schema/SDK生成/锁/profile，沿用同hash阶段5独立Schema/生成证据；当时ui_transport.rs仍是草稿，其后阶段6接入与证据如下，不能把后续源码反归阶段5。Lead已同步独立真实plugin/tool脚本+4项Rust通过，插件P2关闭，见review-plan08-full.md的“阶段5插件owner运行清单绑定P2定向关闭”。未启动任何被policy拒绝的Chrome/WebView动作；六视图/真实iframe仍待合规执行条件，前端Bj90uMam未native组合。目录偏好/发现/贡献设置/占用仍未交付，08未完成。

### 第六阶段：native管理器、UUID传输与资源scheme（开发冻结，启用关闭）

- ui_api/ui_manager/ui_transport/ui_assets/ui_scheme已接lib实际mod；Operation已解码ui.mount/request/unmount，main注册异步受控scheme，app.exit显式等待shutdown。公开合同与私有管理发行类型分离；native独占bootstrap/UI token和socket端点，公开receipt不含secret/本机包根。精确binding/call/receipt/events/error见desktop-api.md“阶段6”。
- 真实hubd/provider管理器回归覆盖：安装可信owner、独立management父连接、resource MIME、错nonce/frame/session/version/context、越权方法/能力、Schema非法输入、重放、两progress/一log、pending时unmount、资源撤销/旧binding拒绝、同concurrency=1新context调用及正常stop0。不是WebView或OS替身冒充GUI。
- raw UUID transport真实TCP测试覆盖格式错误hello、端到端50ms超时关闭且不重发、超过512KiB响应使所有pending offline而其它frame仍可用；native总期限在外层实现，不把core阶段预算冒称总期限。unmount仍区分hubd cancel ack与实际连接闭合；新provider调用是permit恢复证据。
- shutdown总预算15秒，mount/close/OS读取未完成不丢JoinHandle；定向可控任务验证timeout保留真实运行句柄，释放后可再次shutdown。resource在DB核验前限8并发无队列，读后再次核当前manifest，包变化撤权。
- 桌面启用门固定拒绝ui.mount/ui.request，无env旁路；snapshot不广告，主CSP仍frame-src none。MessagePort/导航代际适配尚待前端接线。静态已确认锁定Wry Windows忽略main-frame-only标记，会把Tauri初始化也注入子frame；现有authorize(window)不能证明主frame来源。必须先修注入/IPC隔离再真实WebView负例，不以Local能力/sandbox字符串过关。依赖源码证据另记日志，未改缓存/厂商化Wry，需Lead确定最小依赖补丁方案。
- 仅reviewer-target，hub/hubd默认features与provider定向build；desktop只Clippy编译检查，没有组合Bj90uMam或覆盖用户c04/只读7AF3。hub-app新增直接url边复用锁定2.5.8，Cargo.lock当前407F6A4B...；无下载/SDK运行时/公共协议shape变化。mac安全读取仍fail-closed，openat及真实Mac/OS/公网/托盘都未验。

| 命令/操作 | 结果/边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| reviewer-target hub/hubd默认定向build、provider example | 通过；dev1/incremental0/locked/offline/-j1，非desktop组合 | plan08-complete-backend-ui-native-runtime-build.log、ui-native-provider-build.log |
| app --lib与ui_manager_real | 通过30+1；真实hubd stop0，无浏览器；最终增补拒绝不兼容/空session hello | plan08-complete-backend-ui-native-tests-frozen2.log |
| app desktop Clippy lib/bins/tests -D warnings / fmt --check | 通过；含main与scheme handler实际编译 | plan08-complete-backend-ui-native-clippy-frozen.log、ui-native-fmt-frozen.log |
| 首轮编译/真实测试/Clippy失败历史 | E0507模式守卫移动已修；测试误读InvokeResult.output层已修；lint逐项拆分/修复，无关闭lint | plan08-complete-backend-ui-native-lib-initial.log、ui-native-real-initial.log、ui-native-clippy-initial.log、ui-native-clippy-fixed.log、ui-native-clippy-final.log |
| Windows注入静态边界与自持进程元数据 | Wry明确忽略main-only；项目进程只读image/PID检查无本轮遗留，不读secret命令行 | plan08-complete-backend-ui-native-webview-isolation-static.log、ui-native-child-metadata.log |

阶段6只交可编译headless底层与精确禁用态合同，不交已启用iframe。剩余原矩阵未因本阶段缩减，整08仍未完成，等待独立复核及安全主链后续实现。

### 第七阶段：仓库内Wry补丁与独立context origin（开发冻结，独立headless接收，仍禁用）

Lead批准精确缓存Wry0.53.5完整复制到vendor/wry-0.53.5：保留许可证/构建文件，78原文件/801328字节逐文件核验；只修改Windows生产mod与一行文档，新增script_scope生产helper。缓存不改、无下载升级；根patch只替换该精确包。旧锁407F6A4B...经重建验证只有Wry source/checksum移除，新锁8B19E71175C78F4CDC0086CFF1B4C6FFDD1138FD86CDA881CDB0466E96544B8F。

- init循环与循环外window.ipc均要求可信主origin且top===window；不是只guard循环。raw原生Source需与可信顶层地址一致，直接ipc fetch先核浏览器Origin，Tauri仍核key；消息/body8MiB边界。Source/地址一致不是frameId证明，内建chrome.webview仍可能存在，不能宣称API对象完全消失。实际Tauri依赖features无tracing，不启用可能打印key的调试trace。
- 主窗导航只允许可信应用origin，新窗Deny；about/srcdoc/data/blob/插件顶层/重定向与合法冷启动、语言偏好、close-hide的真实行为仍待验。Wry本地分支限定HUB主origin，不是通用上游升级；main-only脚本if块语义差异与以后all-frame脚本引入的复核点见wry-windows-patch.md。
- entryUrl改为Windows http://hub-ui.<contextUUID>.localhost/<entry>，协议等价hub-ui://<contextUUID>.localhost/<entry>；源Wry前缀映射支持保留host，两个有效context不同origin，旧共享host+UUID路径拒绝。无CORS放行/CORP same-origin/CSP self/connect none/frame none和仅可信主站frame-ancestors是严格待验策略，不是完整浏览器授权。
- iframe无allow-same-origin仍必须；opaque origin与CORP可能冲突、导致合法子资源也被拒，必须先证明正常JS/CSS/字体/图片可用，再验两有效context跨读/嵌套导航。handler仍无initiator frameId；外层自导航到B的port代际撤权/可能短暂显示均未验。不得以全失败当隔离通过，不能静默放宽策略。
- native binding的nonce/session/version只留可信父页；iframe握手nonce必须是另生成channelNonce。MessagePort/导航代际由前端禁用门下继续接，完整新合同在desktop-api.md。公开ui.mount/request仍unavailable，frame-src none，无env后门；没有启动浏览器或重嵌资产。

| 命令/操作 | 结果/边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| 精确缓存全复制/逐文件核验、最小diff、锁字节复原核验 | 通过；仅指定包本地patch，原缓存不变 | plan08-complete-backend-wry-copy.log、wry-upstream-files.json、wry-minimal-frozen.patch、wry-lock-diff.log |
| app desktop check/Clippy lib/bins/tests -D warnings | 通过；真实Windows依赖生产路径编译，不build桌面exe | plan08-complete-backend-wry-desktop-initial.log、wry-clippy-frozen.log |
| app lib + ui_manager_real + wry_script_scope | 通过31+1+2；真实hubd正常stop0；Node22虚拟机执行生产helper，不是WebView | plan08-complete-backend-wry-tests-frozen.log |
| Tauri实际feature树 | 无tauri/tracing；没有更换版本/宽松ACL | plan08-complete-backend-wry-tauri-features.log |
| 首轮Clippy | 测试raw-string多余hash与文档markdown告警已修，无关闭lint；Wry未改的id签名lifetime warning保留，不称零告警 | plan08-complete-backend-wry-clippy-initial.log、wry-clippy-frozen.log |

来源、特权全通路、策略相容性、真实WebView六组待验、升级复核点与独立无Tauri WebView备选均见 [补丁说明](../wry-windows-patch.md)。本轮仅reviewer-target编译/测试，c04用户三exe/只读7AF3未动；系统账户/凭据/自启/浏览器/未知进程未操作。Mac openat、目录DataProvider/发现/贡献设置/真实占用与原平台/公网/GUI验收在本阶段仍未完，后续实施见阶段8，整08未关闭。

Lead随后转达review-plan08-full.md阶段7独立结论：provenance/tar/锁复原/vendor与缓存不变、10项非零UI测试（lib7+real manager1+scope2）、fmt/desktop Clippy/实际features通过。仅补丁与native headless范围接收，未启用真实iframe。8MiB WebMessage检查发生在复制成String之后，不能称COM预分配限制；Source同URL不证明frame身份，if块对let/strict语义、opaque合法JS/CSS、双有效context的资源/IPC/key/core:event、导航/port代际与正常退出仍需真实WebView。closed只证明本地闭合，不能替代hubd permit清退，JoinHandle/Notify受控测试也不代OS卡死。Wry既有lifetime warning保留；policy拒绝的浏览器动作没有重试。

### 第八阶段：DataProvider 持久个人目录（原生/偏好范围独立接收）

- 新增 data_local/directory.rs，实际接入 SqliteDataProvider 初始化与 query(kind=desktop-directory)。个人偏好使用独立附加表，不改旧KV/config/安装历史格式或schema 3，不影响旧canonical签名；没有迁移/重写旧工具数据。原目录kind=directory格式保持。当前安装成员由DB决定，置顶/排序/可见性由DataProvider表达，前端不能只把localStorage显示规则换个名字。
- directory.get/set-preferences已接Operation/execute；严格白名单、null/非法ID/空更新/越界拒绝，只有当前安装成员可写。SQLite IMMEDIATE事务合并未指定字段，卸载再装保留显式偏好，普通data.set即使自报com.hub.cli也写不到此表。偏好记录和返回目录各有10000项预算，不静默截断。成功写入后一次snapshot.changed；读取不start/emit，写任务取消/退出保护沿用真实持久化屏障。
- snapshot.tools新增preference并沿用DataProvider顺序；隐藏项保留便于恢复，隐藏后真实启动/调用/升级仍走原权限与生命周期。前端旧localStorage选择不被native偷偷读取/删除/覆盖，需接线时按用户选择显式迁移，保留已存在的native值。唯一合同见desktop-api.md“DataProvider个人目录”。
- 本轮只使用已释放reviewer-target；未build三exe/desktop、未组合新资产。真实bridge复用该根现有hub/hubd/provider/插件fixture，完整hash起止另存；结论归于新native库对现有真实daemon的兼容路径，不冒称新daemon二进制或GUI验收。测试均target隔离，正常管理stop与Child wait完成，无本轮遗留；没有启动被policy拒绝的浏览器动作。

| 命令/操作 | 结果/边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| hub-app --lib | 32 passed，0ignored；生产源码与本批最终一致，后续仅补强测试同步/endpoint路径断言 | plan08-complete-backend-directory-app-tests-frozen.log |
| hub-plugins --lib data_local | 10 passed，0ignored；含命名空间、journal/历史、持久偏好与拒写原子性 | plan08-complete-backend-directory-provider-tests-frozen.log |
| bridge_real 真实目录/启动/调用/升级/回滚/卸载 | 1 passed，0ignored；新增snapshot偏好/隐藏不撤权/升级保留断言，两个其它无变更case未重跑 | plan08-complete-backend-directory-real-frozen.log |
| 补强测试后的app/plugins --lib directory | 1+3 passed，0ignored；三连接Barrier同步后合并不丢字段，拒写保留旧状态；原生endpoint路径断言使用run/endpoint.json | plan08-complete-backend-directory-tests-final.log |
| app/plugins desktop Clippy lib/bins/tests -D warnings | 通过，含真实main/新增Operation穷尽性；Wry既有lifetime依赖告警保留，不称零warning | plan08-complete-backend-directory-desktop-clippy-final.log |
| app/plugins fmt --check | 通过，无关闭lint/格式门禁 | plan08-complete-backend-directory-fmt-check-final.log |
| 新接口初轮Clippy | 文档反引号/测试数字分隔符/similar_names已逐项修正，无关闭lint | plan08-complete-backend-directory-clippy.log、clippy-final.log、clippy-final2.log、clippy-frozen.log |

本批不实现或广告tool.check-update/plugin.settings；installable目录来源、版本发现/提示、贡献Schema设置、受管资源采样、mac openat与原平台/公网/GUI待验继续推进。整08仍未完成。

Lead随后转达review-plan08-full.md阶段8独立结论：9项定向测试、真实bridge、fmt/Clippy通过，7冻结源/合同FDACFBFC/root/lock无漂移，本轮Child正常收束；只接收原生目录/偏好范围。directory owned fence已静态确认，但中途IPC abort+退出动态专项针对settings共享屏障，不能当目录SQLite阻塞提交专项证据；10000/10001容量分支也仍是静态边界，未声称实际负载通过。可装目录/分类与原17整项验收没有因此关闭。

### 第九阶段：可信面板描述与来源发现底座（开发冻结，待独立复验）

- ui_sessions/contributions.rs、source_discovery.rs已接实际mod，本阶段才可计编译/执行，不倒算进阶段8独立门禁。hubd已有管理status接可信面板列表，native snapshot.uiContributions已实接；工具绑定DB current/daemon装配版本/可信安装清单，插件绑定实际运行descriptor/root/version/session、启用状态及当前DB/磁盘一致性。读前后复核，不发行lease或带出entry/路径/凭据；真实来源变化与正式重载的描述断言见下。
- 桌面每项为owner{kind,id}/ownerVersion/contributionId/kind=panel/title/mountable=false/disabledReason=isolation-pending；只服务可信父页的禁用态入口。没有新增公开capability；ui.mount/ui.request固定unavailable、主CSP frame-src none、无env旁路，面板声明不等于资源实际存在/可加载。预算与静态错误字段见desktop-api.md，256/64等容量上限是静态边界，本批未做超限负载专项。
- 安全包读取尚仅Windows，非Windows显式contributionsError=unavailable，不伪造已确认无贡献。mac openat仍未实施/未运行，真实WebView/六视图/两个有效frame/opaque合法JS/CSS/IPC/导航/正常托盘退出仍无本轮动态证据，原policy拒绝未绕过。
- 来源发现Rust函数复用Source::list真实清单，匹配同toolId的最高发布优先级；不把tag或build metadata当新发布，无匹配latestVersion=null、不安装/切current。真实本地来源改1.0→1.1、构建元数据不升级、无匹配工具已测；新GitHub发现/公网、desktop tool.check-update与节流/托盘提示未接未验，不广告该能力。发现不代安装签名/依赖校验，30秒异步超时不宣称能强制中断OS阻塞文件读取。
- 协议仅兼容新增只读status描述字段及UiPanelDescriptor，旧status缺省空/省略新空字段的回归通过；Rust Schema导出与Python/TS唯一生成类型同步，SDK运行时/Cargo依赖/锁未改。PluginManifest/ToolManifest形状和旧签名字节不在本批更改。
- 只在reviewer-target默认features无hooks定向build hub/hubd并用新实际exe做headless生产回归，不build桌面exe/不嵌前端dist。实际source/四测试exe起止hash及c04三exe不变另存；只本轮Child正常管理stop0/wait收束，无未知PID/OSstore/用户数据操作。新source hash范围不包含前端资产或已接收7AF3，旧独立接收不外推新candidate。

| 命令/操作 | 结果/边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| hub-cli --lib ui_sessions | 5 passed/0ignored，新增只读/无lease、current变化、DB伪running/同version requires漂移拒绝描述；保留原issuer真实socket范围 | plan08-complete-backend-contributions-issuer-final.log |
| hub-plugins --lib source_discovery | 1 passed/0ignored；实际本地清单而非固定latest假值，不代表公网 | plan08-complete-backend-contributions-discovery-tests-final.log |
| hub-app + hub-protocol --lib | 32+21 passed/0ignored；含NB2/GUI6既有库路径与旧status shape兼容、旧manifest golden；非GUI启动 | plan08-complete-backend-contributions-app-protocol-tests.log |
| hub/hubd默认features定向build | 通过；新Windows显式平台边界版本准确receipt，不覆盖c04 | plan08-complete-backend-contributions-build-final.log |
| ui_manager_real | 1 passed/0ignored；真实daemon→snapshot descriptor及公开mount仍拒绝，保留pending/反馈/撤权/permit范围 | plan08-complete-backend-contributions-manager-final.log |
| plan08_ui_plugin_binding.py | 通过；真实插件1.0→磁盘1.1及同version requires漂移时声明移除，正式重载恢复；管理/scope拒绝和真实EOF保留 | plan08-complete-backend-contributions-plugin-final.log |
| Rust schemas --check / Python生成 --check | 通过；不以Python单独检查代Rust导出 | plan08-complete-backend-contributions-rust-schemas-check.log、contributions-sdk-check.log |
| desktop Clippy lib/bins/tests / fmt --check / Python fixture AST | 通过；Wry既有lifetime依赖warning保留，未关闭lint；最终版本含非Windows显式unavailable | plan08-complete-backend-contributions-clippy-platform-final.log、contributions-fmt-platform-final.log、contributions-driver-syntax.log |
| 首轮编译/测试历史 | snapshot行数经拆出转换helper修复；新增测试构造器漏ui_contributions已补；本地夹具漏必填runtime.mode已修，断言没放宽 | plan08-complete-backend-contributions-clippy-initial.log、clippy-final.log、discovery-tests.log |

stage9只交可信贡献入口数据和Rust发现底座，未交已启用iframe/桌面版本检查/插件Schema设置/CPU内存采样/mac安全资源实现，整08仍未完成。已实接字段可交前端，完整合同唯一归desktop-api.md，独立结论须另有明确scope。

### 第十阶段：桌面选定来源更新检查（开发冻结，阶段9+10 headless范围已独立接收）

本节接续阶段9底座，取代阶段9历史段落里“桌面检查未接”的当前状态；不倒改当时证据。唯一实接合同见desktop-api.md“阶段10”。Operation/execute→updates实际mod→受控CLI check-update→Source::list已贯通；settings.capabilities新增tool.check-update，snapshot.tools实接latestVersion/updateAvailable/updateCheck，main托盘接结果/失效信号及恢复主窗入口。只沿已保存local/GitHub来源/ref/authMode检查真实清单，不安装、不切current、不启动/重启daemon，不拿tag或build metadata造新版本。

- 查询成功无候选为unknown且latestVersion/updateAvailable均null；失败为error，只有明确候选不高于已装才为current/false。来源不存在、离线/限流、严格响应不符都有稳定失败类别，不把错误变无更新，不透传原始stderr或secret。受控CLI新命令输出严格VersionDiscovery JSON，不再使用添加ok/message的通用action函数。
- 会话内4096项缓存，成功含unknown 60秒/失败15秒；无force，重复UUID拒绝，不同ID串行后可复用。缓存绑定tool/current version/artifactHash/完整保存来源（含ref/authMode）；原生事务变更后失效，返回前再核身份，snapshot重读也核身份，旧结果不能覆盖升级后的版本。过期呈stale，不后台联网；availableCount只表示本会话最近缓存观察，不是完整目录扫描。
- Source内部30秒异步等待与native查询Child总35秒分开；35秒后请求结束本轮Child并等2秒，仍未确认退出则保留Child句柄，阻止继续spawn查询，最终drain仍等真实清退，95秒超时拒绝退出。accepted查询不因IPC等待被撤销而丢任务。真实accepted任务阻塞→退出等待已确定性测试；强制OS卡住且kill/wait未完成的retainer是生产防护路径，尚未做OS故障注入，不把普通退出通过外推为OS卡死证明。
- 托盘显示最近观察及snapshot中可用/未确认计数，点击只开主窗，不自动检查或升级。main经过desktop编译检查；未构建新desktop.exe、未嵌入前端dist、未启动托盘GUI。卡片/按钮前端接线、真实Windows/macOS托盘、公网GitHub仍待独立证据。
- 阶段7独立指定10项UI测试/provenance/tar/vendor-cache不变/锁复原/fmt/desktop Clippy/tree已由Lead明确接收对应headless/patch范围；不是WebView闭环。8MiB发生在String复制后、Source URL并非frame证明、opaque正常JS/CSS与双有效context/导航/IPC/key/core:event/port代际仍未验。Chrome policy拒绝没有换入口重试，UI门固定关闭。stage9可信贡献描述仍独立待验，panel不代表menu/tool_action或完整自定义UI。

| 命令/操作 | 结果/准确范围 | 完整日志（reports/logs/） |
| --- | --- | --- |
| reviewer-target hub/hubd默认features --locked --offline -j1定向build | 通过；dev debug1/test debug0/incremental0，既有空间预检，无新target/下载，不覆盖c04 | plan08-complete-backend-update-build-final.log |
| hub-app --test bridge_real real_bridge_ | 2 passed/0ignored：真实local清单1.0→1.1检查、并发缓存、snapshot/事件、升级失效和新版本current；无候选/失败缓存/来源变化/secret不穿透，不改安装/不start。保留既有真实启动/调用/取消/日志/升级回滚卸载路径 | plan08-complete-backend-update-bridge-final.log |
| plan08_update_discovery.py --bin reviewer-target/debug/hub.exe | 通过；真实CLI→loopback GitHub API→归档清单，固定ref/latest、tag99不代版本1.1、build metadata、未知候选、限流、anonymous无Authorization；安装/current/journal起止一致。不是公网 | plan08-complete-backend-update-github-final.log |
| hub-app --lib冻结回归 | 35 passed/0ignored；含新identity/expiry/error/strict请求、旧结果丢弃/退出等真实任务屏障，保留NB2/冷启动库回归 | plan08-complete-backend-update-app-frozen.log |
| hub-plugins --lib source_discovery | 1 passed/0ignored；真实local manifest/read-only安装状态，不等于平台GUI | plan08-complete-backend-update-discovery-frozen.log |
| app/cli/plugins desktop Clippy lib/bins/tests -D warnings；fmt --check | 通过；不关闭lint，Wry原mismatched_lifetime_syntaxes依赖warning仍存在 | plan08-complete-backend-update-clippy-frozen.log、update-fmt-check.log |
| 源码/实际四exe/c04三exe/root锁起止 | 最终16项source依赖0漂移、4项实际exe0漂移；受保护c04三exe及Cargo根/锁共5项0变化。仅新fixture Child/loopback observer收束，窗口已释放 | plan08-complete-backend-update-source-frozen-{start,end}.json、update-runtime-frozen-{start,end}.json、update-freeze.log、update-child-end.log |
| 定向自查与git diff --check | 通过；不是独立reviewer结论；没有提交/发布 | plan08-complete-backend-update-self-review.log、update-diff-check.log |
| 保留失败历史 | 首轮fixture缺data父目录；初轮Clippy snapshot101行/默认枚举写法已拆helper修复；真实链首轮通用action额外ok/message被严格响应拒绝，修正CLI输出而未放宽native校验或测试断言 | plan08-complete-backend-update-tests.log、update-clippy-initial.log、update-github-real.log、update-bridge-real.log |

最终source/实际bin完整hash见上述JSON；本批未更改Rust协议schema形状/SDK运行时/根Cargo依赖或锁，阶段9Rust schemas与唯一生成同步证据保留，不以Python代Rust导出。插件Schema设置get/set、受管CPU/内存或unknown、mac openat、installable分类/native托盘双语仍未完；真实GUI/OS/公网证据分开，整08未关闭。

阶段9/10随后已由Lead同步独立终态：11Rust、真实CLI loopback GitHub与真实插件两脚本、Rust Schema/唯一生成/冻结Rust格式通过，对应headless生产范围可接收，无新功能阻断。该证据不包含随后并行加入的plugin_settings模块；当时其包级fmt/Clippy失败保留，不能以冻结16source无漂移外推全部依赖同瞬间质量绿。旧daemon联测、真实tray/card、公网GitHub、OS/平台GUI仍未验。

### 第十一阶段：插件普通 Schema 配置（原生生产链已独立限定接收）

唯一精确合同见desktop-api.md阶段11。新模块plugin_settings实际进入hub-plugins/hub-protocol/hub-app的mod图，hubd management dispatcher/PluginSupervisor与Operation/execute/真实snapshot都已接线，不是helper占位。清单缺省空settings数组省略序列化，新增声明/请求/结果均由Rust Schema和唯一SDK生成器同步，SDK生命周期运行时不改；根Cargo/lock/vendor/前端资产本批未改。

- 设置贡献来自可信DB登记/包内清单；运行时再核实际Child完整descriptor/规范根，沿已关闭插件P2保护，不以磁盘重读冒充运行身份。Windows安全函数读取封闭Schema，拒引用、开放对象/未知字段、敏感/只读标记、预算超限；普通值独立SQLite保存，不经工具KV，不主动写入普通snapshot/event/log。
- get显式返回Schema/保存值/valid/schemaMatches/revision/实际applyState；set要求ownerVersion/expectedRevision/完整expectedSchema，原子整值保存，不丢旧配置。native只在真实hubd广告管理支持时暴露capability，snapshot只放id/title描述和安全错误，不给iframe设置权限。
- 正式启用时实际Child只接收已校验的HUB_PLUGIN_SETTINGS JSON；无settings旧插件移除同名继承环境。保存不热改、不自动重启，restartRequired对比真实启动身份。用户显式停用启用后新Child才应用；未满足required时拒启动，default不暗填。
- accepted任务在独立台账/真实写屏障下运行；撤销IPC等待不取消提交，最终退出仍等待。timeout/断线/无效回执/存储任务异常为unknown，明确拒绝为failed，不自动重发。提交后不再以可能失败的后读把已保存误报未保存。20/25秒是RPC等待，不是强杀OS IO。

| 命令/操作 | 真实结果/边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| reviewer-target定向build默认hub/hubd/plugin fixture | 通过；dev1/test0/no incremental、locked/offline/-j1，无desktop组合，不覆盖c04 | plan08-complete-backend-plugin-settings-build-stable.log |
| bridge_real精确插件设置测试 | 1过；真实Operation→hubd→安全Schema→SQLite→插件Child，保存后旧行为/显式重启应用、修订与Schema冲突、未知字段/贡献拒绝、snapshot/event/KV不带值 | plan08-complete-backend-plugin-settings-real-frozen.log |
| 同一真实回归中的持久屏障 | target内自持Python Child持SQLite写锁；accepted后abort等待方，exit持续等待，释放锁后真实提交/reopen修订3/唯一终态；不是OS卡死故障注入 | 同上；夹具保留本轮home/hubd.log，Child管理stop/wait收束 |
| hub-plugins设置库定向测试 | 2过；真实SQLite/reopen/双连接revision冲突/非法值不改旧值、Schema改变保留值、Debug脱敏及敏感/开放/引用负例 | plan08-complete-backend-plugin-settings-store-stable.log |
| protocol manifest定向测试 | 11过；含旧canonical JSON golden/显式空settings同字节、新声明strict/唯一/路径/预算 | plan08-complete-backend-plugin-settings-manifest-tests.log |
| core cli_identity_alone_cannot_authorize_management | 1过；方法表加入真实settings get/set，CLI身份不能冒用管理权限 | plan08-complete-backend-plugin-settings-permission.log |
| app lib | 36过；含保存断线unknown/明确拒绝failed、原共享持久屏障/退出/归属回归 | plan08-complete-backend-plugin-settings-app-lib-frozen.log |
| Rust Schema / 唯一Python+TS生成check | 首次字段说明更新后Schema不一致，已重新生成再check通过；失败历史不抹除 | plan08-complete-backend-plugin-settings-schemas-check.log、schemas-regenerate.log、schemas-check-final.log、sdk-check-final.log |
| 原包级Clippy失败修复 | HUB_HOME/doc关键词反引号、Copy参数、Result错误文档逐项修复；没有关lint；最终精确门禁见本批frozen日志 | plan08-complete-backend-plugin-settings-clippy.log、clippy-integrated.log、clippy-frozen.log |
| 最后release源码定向门禁 | app36与真实插件1再次通过；含desktop的五包lib/bins/tests Clippy -D warnings、五包fmt --check通过；Wry既有mismatched_lifetime_syntaxes依赖warning保留，不称零warning | plan08-complete-backend-plugin-settings-app-lib-release.log、real-release.log、clippy-release.log、fmt-release-check.log |

阶段11只交可接线普通插件设置后端；前端表单未组合，独立与真实设置GUI/macOS仍待验。受管CPU/内存真实采样或unknown、安全mac openat、installable目录分类、menu/tool_action、native托盘双语与原全部真实GUI/OS/公网验收继续开放。Wry/iframe启用门固定关闭，Chrome policy拒绝未换入口重试，整08未关闭。

阶段11随后独立终态已同步：7项非零Rust、真实middleware+SQLite锁下IPC/exit、Schema50/生成、五包fmt与默认Clippy通过，普通插件配置原生生产链限定可接收，无新确定阻断；阶段9/10包质量门也已补齐，旧失败保留。独立172项相关源依赖/合同零漂移，开发158集合中仅明确授权重建的provider字节变化，实际runtime稳定，不把二者不同集合混成同一次全依赖快照。深度/节点/16KiB临界负载、无声明env_remove未动态刷；core内存通道/Session测试不称真实网络超时，设置仍无GUI/Mac/OS验收。

### 第十二阶段：受管CPU观察/明确未知与macOS句柄读取（Windows限定独立接收，Mac待平台验证）

唯一完整字段见desktop-api.md阶段12。生产链是ProcessMeter随真实Child记录生成→ProcessRuntime.resource_status→hubd管理status→匹配当前安装版本的snapshot.resources；没有renderer自报PID入口，没有全系统扫描、工具暗启动或采样事件流。旧daemon/attached或外部runtime无本地Child、版本错配、采样预算遗漏均明确unknown/null。Windows按保留Child句柄/PID/活性和独立runtimeId绑定，不按DB猜运行版本；spawnObservedAtMs只为spawn观察时间，OS创建时间未有安全适配、osStartedAtMs:null，不以观察值伪造starttime验证。

- Windows只用既有win32job实际Job累计user+kernel CPU，范围为受管进程树（含结束后代）；每Child至多1Hz、每状态128记录。首个百分比null，后续CPU差/单调墙钟差*100，单核100%、树可超100%，不按机器核数归一或截断。内存/RSS明确null，memorySupported:false；Mac CPU也明确unknown。不是所有指标都已测到。
- cpuTimeMs和cpuPercent可为真实0，与未知区分。版本升级但reused daemon仍旧Child时不借catalog同名猜新版本，资源视图拒挂旧样本；新代际重新预热。sampledAtMs及reconciling保留观察时效，UI尚未接线，真实监控GUI仍待验。
- macOS安全读取源码已接ui_resource_macos/openat/O_NOFOLLOW，根/中间/末级链接和非普通文件拒绝，FD相对遍历/持有目录链，原字节双读+size/mtime/ctime（纳秒）变化检测与当前路径dev/inode链复核；公共读取上限2MiB。POSIX FD不禁止同用户原地写入，本实现不冒称强制冻结或跨进程绝对原子快照。Mac私有贡献/设置/发行接该适配，公开iframe门保持固定关闭；其它无适配OS仍fail-closed。
- 必要依赖仅hub-plugins/macOS→已缓存已锁rustix=1.1.6/features fs；锁差异严格仅hub-plugins dependencies增加rustix，无包版本/校验和/其它边变化，无下载。已记录本机installed target只有Windows；现CI含macos-latest且新Mac测试已接入其默认包测试，不把CI配置存在说成实际Mac receipt。

| 命令/操作 | 真实开发证据/边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| process_metrics生产模块测试 | 3过，其中2项有意义回归+1自持CPU Child入口；真实Job产生CPU样本、首样本null/间隔缓存、错Child/退出清退；纯算术另验150%/计数回退/新代际，不称多核负载实测 | plan08-complete-backend-resources-metrics-final.log |
| Windows资源生产函数定向测试 | 3过；原编码/MIME/真实junction/父目录替换/文件写入保护，加usize::MAX预算拒绝；不代Mac运行 | plan08-complete-backend-resources-windows-path-final.log |
| 旧status兼容 | 1过；缺resource_status仍按旧JSON省略序列化，不当零占用 | plan08-complete-backend-resources-status-compatibility.log |
| app lib | 37过，含未知/真实0/旧daemon/运行版本错配视图及既有退出屏障 | plan08-complete-backend-resources-app-final.log |
| 真实bridge（新增资源断言） | 真实start后取得受管PID/UUID/时间/CPU，second sample有效，内存/OS创建时间null；升级后仍运行旧代际返回runtime-version-mismatch；原设置/调用/取消/升级回滚/卸载闭环保持 | plan08-complete-backend-resources-bridge-frozen.log |
| Windows四包desktop Clippy -D warnings | 通过；Wry既有依赖lifetime warning保留，Mac cfg分支不在本次类型检查范围 | plan08-complete-backend-resources-clippy-final.log |
| 初次Clippy | snapshot104/100行失败，提取status_views生产helper后通过，未关闭lint | plan08-complete-backend-resources-clippy-initial.log |
| 锁/缓存最小差异 | 检查通过；root Cargo不改、锁仅一个既有依赖边，原锁保留target证明文件 | plan08-complete-backend-resources-rustix-before.log、resources-lock-diff.log |
| Rust Schema/唯一生成/fmt | Rust52 schemas --check、Python/TS生成 --check及四包fmt通过，Mac源码仅经语法/格式检查，不算平台类型检查 | plan08-complete-backend-resources-schemas-check.log、resources-sdk-check.log、resources-fmt-check.log |
| 源/实际bin冻结与Child | 源和实际CLI/fixture/c04保护产物起止零漂移；完整hash及最终文档hash以最终proof为准；只本轮Child有界收束 | plan08-complete-backend-resources-source-{start,end}.json、resources-freeze-final.log、resources-child-final.log |

阶段12开发冻结当时尚无新desktop组合/前端资源视图/独立验收或Mac实际编译运行；后续独立结论见下。OS创建时间与真实RSS接口未实现，128/129集合边界仅静态，不虚构负载证据。原installable分类、menu/tool_action、native托盘双语、存储占用/GC专项、Mac/OS/公网/全部真实GUI仍开放；无浏览器policy绕行，不覆盖c04/7AF3、不处理未知PID，不宣布整08完成。


阶段12后续独立终态：Windows受管Child/Job CPU与诚实unknown视图限定可接收，9入口中含1父侧no-op fixture/1纯算术/1真实CPU等准确范围，不能把9入口都称真实负载。Rust52 Schema/唯一生成/fmt/四包desktop Clippy通过，Wry既有依赖warning保留；Mac仅静态未类型check。228源/vendor/依赖起止无漂移；开发freeze164仅授权provider重build字节改变，其余不变，不将不同集合写成所有字节都未变。Child收束。真实RSS/OS创建时间尚未交，但不是原08逐字硬验收，不阻塞普通桌面缺口收口。

### 第十三阶段：持久语言与原生托盘双语（headless/类型检查限定独立接收，GUI待验）

实际desktop_language/language_api进入lib mod/Operation/白名单/execute/snapshot，main实际托盘接TrayText，不是helper草稿。唯一完整合同为desktop-api.md阶段13：settings.set-language即时持久回执、settings.language-changed+一次snapshot.changed、settings.language/languageError及准确capability。只写当前home专用语言文件，保持daemon配置与凭据不变，暂存sync/原子替换/并发拒绝/退出屏障已接；默认旧home中文，坏文件明确null/error。前端App目前尚未调用新接口，不能称页面与托盘已动态联动。

托盘状态/打开/退出/所有更新状态都按持久zh/en重绘；启动和snapshot观察不反向覆盖新语言事件，非相关高频log/progress事件不反复写OS菜单。原close-hide/恢复/询问及owned/reused校验不变。真实OS菜单set_text与正常退出/跨PID显示仍待验，headless文本测试和main Clippy不换名为GUI通过。无WebView启动/前端资产嵌入/新desktop候选，禁用iframe门不变。

| 命令/操作 | 开发结果/实际范围 | 完整日志（reports/logs/） |
| --- | --- | --- |
| hub-app --lib | 39过/0ignored；含新真实Operation持久/重建bridge/快照/capability、严格输入/锁失败保留/退出拒写，保留原核心库测试 | plan08-complete-backend-tray-app-frozen.log |
| 同生产新模块rustc测试harness | 2过/0ignored；语言文件持久与全状态双语重渲染，未运行Tauri主main或OS菜单 | plan08-complete-backend-tray-text-compile-frozen.log、tray-text-frozen.log |
| app desktop lib/bins/tests Clippy -D warnings | 最终通过；含main实际mod/接线类型检查，Wry原lifetime warning保留 | plan08-complete-backend-tray-clippy-reviewed.log |
| 初轮门禁/定向自查修复 | 新Operation入口白名单漏接已修；同体match合并、main提取install_tray后不关lint；自查避免所有反馈事件都重绘四菜单 | plan08-complete-backend-tray-language-tests.log、tray-clippy-initial.log、tray-clippy-final.log、tray-self-review.log |
| fmt/源保护/Child | 最终scope与保护hash见冻结日志；只lib测试及编译，不重build三exe/不启动浏览器 | plan08-complete-backend-tray-fmt-frozen.log、tray-freeze-final.log、tray-child-final.log |

本批不改protocol/Rust schemas/SDK/root-lock/vendor；阶段12对应生成证据保持，不用重复不受影响全量。safe内存评估已找到现有win32job::utils::get_process_memory_info可借原Child句柄读当前/峰值工作集，尚未接生产，memoryBytes继续null；OS创建时间暂无现成安全接口。遵照原08优先级先收可装目录/来源、真实占用、适用工具配置与贡献，不将资源扩展当阻塞原条款。


阶段13后续独立终态：生产语言API/托盘双语文本和接线headless/类型检查限定可接收，无新确定阻断；语言2测试+harness2包含重复持久行为，不称4项独立行为。fmt/desktop Clippy通过，238相关源/保护起止零漂移且开发167参考匹配。两个成功事件在同session中依次递增sequence，绝不是同seq；5秒timeout/语言中途abort、link/非普通/超限未做专门动态注入，文件校验/屏障仍按静态事实记录，不能外推资源句柄级防替换。OS set_text和前端新接口联动仍待验。

### 第十四阶段：只读存储占用与详情配置适用性（Windows原生限定独立接收，GUI/Mac待验）

storage_usage进入hub-plugins实际mod，native storage进入hub-app实际mod/Operation/execute/白名单/capability及snapshot。固定store/tools/data/plugins/logs/desktop六范围，真实逻辑Length与缺失零值/不安全或不完整null区分，100000条/32层/2秒协作预算；不是整个home、物理分配空间或GC可释放量。Windows持祖先目录读句柄拒reparse、禁止替换；Mac已用FD枚举/openat/NOFOLLOW，使用现有rustix边，尚无Mac类型或运行证据。无路径参数/文件内容读取/扫描其它盘/构建根/旧fixture。

统计显式即时等待、单会话不重入、不发事件；snapshot只读带时间缓存，5秒/本壳操作后陈旧、完整未陈旧才有storageUsedBytes。真实blocking任务持有扫描/退出屏障，取消等待不取消已开始FS工作。GC继续既有真实CLI→CAS安全策略；本批生产回归制造未引用对象，只在新target fixture执行，未清理任何旧现场。ToolView.configuration真实给出当前无工具设置Schema的适用状态，不读私有KV、不冒充插件配置或假Schema，不称已经实现任意工具配置编辑。

| 命令/操作 | 开发证据/准确边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| hub-plugins --lib storage_usage | 2过/0ignored；真实metadata/小预算/零时间/未创建目录、junction拒绝/根链拒绝/防rename，非100000完整负载 | plan08-complete-backend-storage-metadata-frozen.log |
| hub-app --lib | 新统计2项及原库共41过/0ignored；显式只读/公开快照/缓存失效、任务阻塞→abort/exit屏障；不是FS/OS卡死注入 | plan08-complete-backend-storage-app-frozen.log |
| bridge_real storage_usage_and_real_gc... | 1过；真实CLI两工具安装→卸载其一→统计→既有GC→刷新，CAS逻辑66177→456字节，保留已装全部对象/文件；不暗启daemon/统计不发事件 | plan08-complete-backend-storage-gc-frozen.log |
| bridge_real real_bridge_queries... | 1过；现真实核心回归，含配置适用字段、旧资源未知/启动/调用/管理/目录/升级/回滚/卸载，Child自持收束 | plan08-complete-backend-storage-core-frozen.log |
| 默认hub/hubd定向构建 | reviewer-target、locked/offline/-j1、dev1/test0/no incremental，不build桌面/不嵌dist | plan08-complete-backend-storage-build-release.log |
| app/plugins/cli desktop Clippy与fmt | 最终定向通过，Wry既有lifetime warning保留；Mac cfg未在Windows类型检查 | plan08-complete-backend-storage-clippy-frozen.log、storage-fmt-frozen.log |
| 开发失败/修复保留 | fixture含..和cmd正斜线修正；零访问句柄未阻rename改真实读句柄；wildcard/let-else逐条修复，不关lint | storage-metadata-tests.log、storage-metadata-tests-final.log、storage-metadata-tests-junction.log、storage-clippy-initial.log |
| 源/产物/自查/Child | 实际source/runtime/c04保护身份及文档SHA见最终freeze；有界本轮Child收束，不动未知进程 | plan08-complete-backend-storage-source-{start,end}.json、storage-freeze-final.log、storage-self-review.log、storage-child-final.log |

本批不改Rust protocol/schema、唯一SDK生成/运行时、根Cargo/lock/vendor。可安装目录/受控来源仍下一优先未完，menu/tool_action实际宿主行为与iframe安全启用仍未交；真实资源前端、GUI存储统计/GC、Mac/OS/公网/原五验收继续待证据，整08不关闭。


阶段14后续独立终态：Windows固定目录只读占用/缓存/取消退出屏障/真实GC与configuration descriptor限定可接收，无新确定阻断；6定向测试及fmt/desktop Clippy通过。246源码/依赖/保护runtime起止零漂移，169开发冻结匹配。真实GC只新fixture CAS66177→456，已装字节不变；abort扫描等待、重入conflict及退出等待已过。logical-per-path允许并发写/非原子，不等物理空间或可释放量；100000/32临界负载与5秒自然到期仅静态，Mac仅静态未编运行。工具configuration:false仅未声明HUB Schema，不表示工具无私有配置。真实GUI/前端接线另验，历史失败不覆盖。


### 第十五阶段：真实可安装目录与显式受控来源（开发冻结记录；独立结论见后）

实际生产链：hub-plugins catalog + data_local/catalog进入mod/DB幂等附加表，hub-cli catalog-list/catalog-install进入真实CommandKind/run，hub-app catalog进入mod/Operation/白名单/submit/run_operation/snapshot，普通读写均有实接路径。不是仅helper、安装SQLite目录或单工具latest检查。唯一合同desktop-api.md阶段15含5操作、即时get/accepted写回执、catalog.refreshed事件、明确错误状态和snapshot.settings.catalog摘要；settings.installSources新增catalog，tools仍仅已装成员。

用户仅添加明确local目录或GitHub repo/ref/authMode，无token/API endpoint参数。添加不暗刷，不后台索引；local只选定根或直接子包，catalog模式不扫描工具根的兄弟目录，旧07默认来源/依赖范围不变。来源/最近成功观察/普通偏好真实持久，installed/current/installable和category由实际Source清单+安装记录派生，不把错误/未知/陈旧当空目录。全库32来源总上限、1000候选/256KiB、全库10000候选/1MiB记录；15秒节流/5分钟陈旧、revision比较交换、失败保留旧观察和删除不复活均有代码。完整预算临界负载/5分钟自然到期/OS不可终止IO/4未退出Child预算未动态注入，不以小fixture当负载或OS清退验收。

目录安装须sourceId+observationId+toolId+version，重读来源精确选择并继续原签名/依赖/CAS lease/journal/原子安装；缓存不授予调用权限、不绕过验签。成功记录实际local/GitHub来源，后续更新沿07；删除来源不卸载已装工具，不重写已装来源。配置更改明确删除再添加新身份。偏好以toolId跨已装/候选共享并保留隐藏项，旧directory即时回执合同不变。来源普通写经既有accepted独立任务/退出屏障，查询Child不因IPC等待终止而被假称取消；无未验证UI能力开放。

| 命令/操作 | 开发结果/准确范围 | 完整日志（reports/logs/） |
| --- | --- | --- |
| hub-app + hub-cli --lib | 42+32过/0ignored；新严格来源请求/匿名配置只持久不联网/重建bridge/snapshot offline与固定UI门、旧系统/取消/退出/反馈/期限回归保持 | plan08-complete-backend-catalog-libs-frozen.log |
| hub-plugins --lib catalog | 3过/0ignored；真实SQLite持久/分类/共享偏好/失败保留/空成功区别、revision旧结果/删除拒、触发器提交失败原子回滚与普通KV隔离；synthetic时间不是自然到期 | plan08-complete-backend-catalog-provider-frozen.log |
| hub-plugins --lib source_local | 7过/0ignored；原07本地/签名可信与拒绝/依赖/失败回退/两种归档/穿越拒绝兼容 | plan08-complete-backend-catalog-local-compat-frozen.log |
| 真实桌面catalog_real | 1过/0ignored；实际reviewer-target hub CLI，多包分类/未装候选/精确安装/签名拒绝/持久隐藏排序/重复ID不同来源/根包不扫兄弟、真实16秒节流到期后失败保留、重新刷新拒旧observation及删源不卸载；全程无daemon | plan08-complete-backend-catalog-real-frozen.log |
| 真实CLI loopback GitHub | 1脚本过；实际清单版本非release tag、显式ref/默认latest、匿名无认证头、限流不伪空、精确指定候选安装/错版本拒绝、成功空目录区别；不称公网 | plan08-complete-backend-catalog-github-frozen.log |
| hub CLI默认定向构建 | reviewer-target、locked/offline/-j1、dev1/test0/no incremental；仅hub，不重建hubd/desktop、不嵌dist、不覆c04 | plan08-complete-backend-catalog-build-release.log |
| 三包desktop Clippy/fmt | 最终通过，无新增lint豁免，Wry既有lifetime依赖warning保留 | plan08-complete-backend-catalog-clippy-frozen.log、catalog-fmt-frozen.log |
| 失败历史与修复 | 文档格式/函数拆分/冗余借用逐条修正；最初真实fixture工具ID含下划线被严格loader正确拒绝，修fixture不松清单；原CLI期限测试暴露Windows socket提前不足1ms的TimedOut/WouldBlock误分exit1，按明确读期限映射113并保留IO原因，32测试补绿 | catalog-clippy-{initial,second,third,fourth,fifth,sixth,seventh}.log、catalog-real-initial.log、catalog-cli-frozen.log、catalog-cli-timeout-fix.log |
| 冻结/定向自查/Child | 暖机基线后只CLI期限分类/合同文字/授权hub重建改变；release冻结精确源码/依赖/合同/运行及c04保护176项见日志；无未知PID处理 | plan08-complete-backend-catalog-source-frozen-{start,end}.json、catalog-freeze-final.log、catalog-self-review.log、catalog-child-final.log |

本批无新增依赖/根Cargo.lock/vendor/Rust protocol/schema/SDK修改；不以Python检查冒充Rust schema同步。阶段14已独立限定接收，本阶段仅开发回归，前端尚待Lead按唯一合同接线。menu/tool_action完整宿主动作/权限、iframe合法功能与真实WebView隔离/启用、OS托盘/语言显示/正常退出、Mac类型/运行、双平台公网GUI及原五正式验收仍开放。RSS/OS创建时间诚实unknown不阻原scope；不改四pending文档、不绕Chrome policy、不下载清理提交，不宣布整08完成。

阶段15后续独立终态：Windows原生+loopback可安装目录/受控源/精确观察安装及CLI期限限定可接收，无新确定阻断；13项Rust、真实CLI loopback、fmt/desktop Clippy通过，271相关源/保护起止零漂移，176开发参考匹配，Child收束。来源provider专用表在同一data DB内、与普通KV隔离，不是独立DB文件。PC1通知120ms总期限typed113/<270ms通过，但没有证明独立该次触发不足1ms SO_RCVTIMEO早分支；原exit1失败历史保留。35s killwait留句柄/4未退池、大容量临界未注入；前端必须把refresh completed+output.status:error显示失败。阶段15前端/GUI/Mac/公网尚未验，不扩大到所有环境。

### 第十六阶段：三类贡献的统一受限宿主（开发可接线，独立/前端/GUI待验）

原manifest的panel/menu/tool_action都是包内页面，没有OS动作字段；不新增清单字段或shell/FS白名单。新增protocol ui_contribution类型实际进mod/Schema导出，hubd在可信hub.admin.status一次生成三类描述并保留旧panel四字段；native实际snapshot按新字段优先/旧字段缺失兼容映射。UiMountRequest→真实UiManager→可信发行→资源→raw UUID transport均带精确kind/ownerVersion/toolContext，不是仅接受清单。menu=主界面扩展菜单位置，tool_action=工具上下文位置；前端实际位置渲染尚待接，后端不冒称已显示原生OS菜单。唯一精确合同见desktop-api.md阶段16。

工具action仅自身，插件action仅可信实际运行manifest明确requires并已装配/catalog存在的目标；空或星号不获目标。非panel须当前ownerVersion，action再绑定用户选中工具current/装配版本，非action不能带上下文。贡献ID+kind精确匹配，kind/context进入lease/package，持续检查current/运行session/原字节/停用卸载，目标升级也撤权；不借原provider或管理身份。新descriptor有placement/eligibleToolIds但仍mountable:false，ui.mount/request固定unavailable、CSP frame-src none、无env旁路。

| 命令/操作 | 开发结果/准确范围 | 完整日志（reports/logs/） |
| --- | --- | --- |
| protocol --lib | 24过/0ignored；旧清单golden及旧panel mount/status序列化兼容、新kind/上下文严格形状，Some空列表区别旧字段缺失 | plan08-complete-backend-contribution-kinds-protocol-frozen.log |
| CLI --lib ui_sessions | 最终7过/0ignored；新增三kind真实发行/socket/同scope、错kind/版本/上下文拒绝、同版本kind原字节漂移EOF、插件空/星号拒绝及目标current升级撤权；测试registry不是实际插件进程 | plan08-complete-backend-contribution-kinds-issuer-reviewed.log |
| app --lib | 最终43过/0ignored；新旧descriptor映射/错误不降级/禁用门、语义化版本metadata保留，原库回归保持 | plan08-complete-backend-contribution-kinds-app-reviewed.log |
| 真实native manager/hubd/provider | 1过/0ignored；同一测试含menu/action真实资源/调用/Schema/权限及unmount，再跑旧panel绑定/重放/反馈/慢调用排空与同concurrency=1调用成功；无浏览器 | plan08-complete-backend-contribution-kinds-manager-reviewed.log |
| 真实插件运行生产脚本 | 1脚本过；三kind可信descriptor、空requires不能挂action、menu空scope、正式重载新requires后menu/action实际调用与越权拒绝/ack后EOF；原运行完整清单/同version改requires/重link/运行代际撤权保持 | plan08-complete-backend-contribution-kinds-plugin-real.log |
| 原真实tool-owner脚本 | 1脚本过；新protocol下旧panel凭据隔离/权限/Schema/反馈/跨frame拒绝、EOF后同provider permit恢复与parent断开撤权 | plan08-complete-backend-contribution-kinds-tool-real.log |
| core restricted_ui + CLI身份管理拒绝 | 5+1过/0ignored；新依赖树上scope/Schema/取消/在途/超大result与describe只断自身、管理身份不借权；core源码未改，不重跑无关全量 | plan08-complete-backend-contribution-kinds-core-frozen.log、contribution-kinds-management-frozen.log |
| 唯一Rust Schema/SDK | Rust实际生成并check55个Schema，Python唯一生成/--check同步TS/Python；新增3类型和受影响Admin协议，SDK运行时不改 | plan08-complete-backend-contribution-kinds-schemas-regenerate.log、contribution-kinds-schemas-check.log、contribution-kinds-sdk-regenerate.log、contribution-kinds-generated-check.log |
| 默认定向build/质量 | reviewer-target默认hub/hubd/provider/fixture；最终fmt/desktop Clippy见最终日志，Wry既有lifetime warning保留；无desktop新组合/嵌dist | plan08-complete-backend-contribution-kinds-build-reviewed.log、contribution-kinds-provider-build.log、contribution-kinds-build.log、contribution-kinds-clippy-reviewed.log、contribution-kinds-fmt-check.log |
| 开发失败/定向复核 | 文档反引号、函数拆分与match/if逐项修；未关闭lint。复核修正把version误作ID导致有效metadata描述被过滤，目标版本仍与可信DB/装配精确比对 | contribution-kinds-clippy-{initial,second,third,fourth,fifth,sixth}.log、plan08-complete-backend-contribution-kinds-self-review.log |
| 冻结与保护/Child | 第一次gate后只有明确三文件版本兼容修正，授权hub/hubd重build；最终final-start/end才是本批正式冻结，不能混用早期start。完整source/schema/generated/vendor/root/lock/runtime和c04/7AF3保护见JSON；Child与窗口见终态日志 | plan08-complete-backend-contribution-kinds-source-final-{start,end}.json、contribution-kinds-freeze-final.log、contribution-kinds-child-final.log |

父页保留完整native binding/工具上下文版本，不向iframe泄漏管理token/endpoint/callerId/包根。当前未新增frame握手字段；若action页面需获知选中工具，仅信息性toolId的握手须与前端协调，本批不能把iframe自报toolId当授权。真实unmount ack仅请求cancel；EOF、本地closed与core permit归还仍按各自证据区分，超大输出可能断线、pending有界失败不重发，log/progress不称跨类型FIFO。

独立复核、前端入口渲染/iframe最小上下文握手、opaque合法JS/CSS、双有效frame资源/IPC/key/core:event、导航/port代际、OS托盘/正常退出、Mac编译/运行和双平台公网GUI/原五验收仍开放。safe memory仅现有原句柄helper已评估、尚未接生产，RSS/OS时间继续unknown且不是原文硬阻断。不改前端/独立报告/四pending，不绕Chrome policy、不覆盖c04/7AF3/用户数据，不宣布整08完成。

阶段16后续独立终态：Windows headless三kind可信descriptor/私有挂载context/受限调用撤销限定可接收，无新确定阻断；指定39非零Rust、真实tool+plugin脚本、Schema55/唯一生成/fmt/desktop Clippy通过。366起止仅授权provider/fixture两产物变，其余364不变，hub6E7AD9A2/hubdC0848C21稳定，Child正常stop0全收束；不写成366全部字节不变。旧daemon新kind拒降级仅源码/协议证据，未跑历史daemon binary。ack只cancel、实际EOF/本地closed/permit证据分开，跨log/progress非全序；真实WebView、菜单位置、GUI/OS/Mac/公网仍待验。后续阶段17改了资源协议/模块，不把阶段16冻结树门禁外推当前全部依赖。

### 第十七阶段：原句柄当前/峰值工作集与普通原生收口（开发冻结记录；独立结论见后）

先在阶段16短冻结期仅新增独立process_memory.rs，以唯一c04 deps harness验证，不改生产mod/协议/268冻结项；之后Lead释放窗口才实际接plugins lib/process_metrics/runtime、protocol process_resources及native resources/snapshot。现不是未入mod helper。仅复用已缓存/已锁win32job2.1.0安全API和原Child handle，不重开PID、不扫描其它进程、不加unsafe/依赖。

current memoryBytes和独立peakWorkingSetBytes均为原Child工作集字节、范围owned-process；CPU仍Job进程树/单核归一，不能把peak/私有提交或树内存填current。不可变UUID/version/PID/handle前后和缓存命中前校验，原秒级缓存/128上限保持；CPU失败不吞掉真实内存，新增memoryState独立于CPU state。身份/退出/查询不可确认两值均null，不假0/保留旧代。osStartedAtMs继续null、Mac无安全内存适配仍unknown。唯一完整合同见desktop-api.md阶段17；没有新增Operation/capability/event或snapshot自驱。

| 命令/操作 | 开发结果/准确边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| 短冻结期原模块harness rustc/clippy-driver | 单真实用例过；只新c04 deps唯一exe/缓存tokio+win32job链接，原三exe不重编；不是mod/生产证据 | plan08-complete-backend-memory-preparation-{compile,clippy,test-final,fmt-check,input-hashes}.log |
| hub-plugins原句柄适配最终用例 | 1过/0ignored；真实Child分配/释放32MiB，current40148992→6643712、独立peak40202240，version/UUID/otherChild拒绝、明确wait回收；不称所有分配器必下降 | plan08-complete-backend-memory-handle-frozen.log |
| hub-plugins process_metrics最终 | 4入口/0ignored，其中1父侧no-op fixture、1纯算术、2真实Child/Job：缓存/退出/跨Child/CPU未知但内存真实/缓存版本UUID拒绝；不把4都称负载 | plan08-complete-backend-memory-metrics-frozen.log |
| hub-app + protocol --lib | 最终43+25过/0ignored；新旧字段/旧shape省略兼容、原生视图CPU与内存独立、版本失配null，原库回归保持 | plan08-complete-backend-memory-libs-frozen.log |
| 真实bridge/hubd/provider | 1过；实际新reviewer-target默认hub/hubd、原Child样本到snapshot含current/peak/scope/memoryState，升级后旧运行代际两内存值null；保留启动不试调/权限/真实调用/管理/历史/退出与重启、安装升级回滚卸载证据 | plan08-complete-backend-memory-bridge-frozen.log |
| 定向默认build/Schema/生成 | 最终hub/hubd默认无hooks；Rust实际导出并check55个既有Schema，唯一生成同步TS/Python；SDK运行时/root/lock/vendor不改 | plan08-complete-backend-memory-build-frozen.log、memory-schemas-{generate,check}.log、memory-sdk-{generate,check}.log |
| 最终fmt/四包desktop Clippy | 通过；含新mod/协议/native/main/测试编译，Wry既有lifetime warning保留，未build完整desktop或嵌dist | plan08-complete-backend-memory-fmt-check.log、memory-clippy-frozen.log |
| 定向/review与源码/Child | 仅开发期多加一个cached UUID断言，随后重新fmt/build再正式freeze，不混最初prebuild身份。最终269列项起止/保护产物与合同SHA见日志；只本轮Child收束、窗口释放 | plan08-complete-backend-memory-self-review.log、memory-source-final-{start,end}.json、memory-freeze-final.log、memory-child-final.log |

原scope只读收口结论与最终fixed候选receipt流程见reports/logs/plan08-complete-backend-memory-closeout-audit.log：排除F已排12–16接线、真实GUI/平台条件与iframe安全门后，本轮未发现额外确定尚未写的普通原生硬scope；这不是未知缺陷不存在或原五验收完成。可安装目录/来源/GC/open-folder/详情配置适用/语言/系统API不再重复列“待写”。工具清单未声明HUB工具配置Schema，诚实descriptor不扩私有KV/新清单支持。

下一步等F最终source/bundle固定SHA与Lead构建窗口，在既有reviewer-target精确默认/desktop features构建；只复制本轮产物到新的只读acceptance目录并生成三exe/source/资产/依赖receipt，绝不覆盖c04或7AF3，不新第三Cargo根。当前未组合desktop、未嵌dist或生成新candidate，未运行被拒浏览器。UI mount/request与CSP固定禁用保持；历史daemon binary、OS创建时间、Mac类型/运行、真实OS/托盘/公网/全部GUI/隔离安全与原五验收继续未验，整08不关闭。

阶段17后续独立终态：Windows原Child句柄current/peak生产/协议/native snapshot headless限定可接收，无新确定阻断。9个Rust入口/0ignored中明确含1父侧no-op fixture、1算术及实际Child/Job、兼容/视图和真实bridge，不把9都称真实负载。实际32MiB夹具current40157184→6651904字节、peak40210432；身份失效、CPU失败但内存独立、缓存前UUID/版本校验、旧runtime current/peak双null通过。工作集含shared/private驻留页，限owned-process，不是Job树总内存或独占物理；peak不冒充current。Schema55/唯一生成/fmt/desktop Clippy通过，Wry既有warning保留。独立343条记录含重复枚举，对应269唯一路径，仅授权provider/fixture重build两项变、其余267无漂移，不能说269全字节不变。Child按各自wait/管理stop收束；未输出后代PID不编造逐PID清单。

独立边界：OSstart仍null，spawnObservedAtMs不冒充OS时间；128临界负载/真实安全API失败注入未验；历史daemon binary未联测。Mac没有本轮类型或动态证据，不能用Windows/fmt推断Mac，也不据本机无target断言外部无runner。真实GUI/OS/公网/iframe启用及原五验收保持未验；四pending与原失败历史保留。

普通原生代码现进入最终冻结/文档收口，不再新增模块或重复未变门禁。最终源码/锁/vendor/实际CLI和测试runtime准确索引见[普通原生冻结与候选步骤](08-native-freeze.md)及reports/logs/plan08-complete-backend-native-final-index.json；本轮只读核对原阶段17身份，授权provider/fixture新字节单列，不把旧desktop/bundle当最终组合。等Lead给F最终固定source/JS/CSS身份后才另行组合，步骤、非hardlink复制和receipt闭环均以该索引为准。


### 第十八阶段：固定F16输入的普通桌面只读candidate（已构建，未运行/待独立核验）

本阶段由Lead明确授权，只做固定输入构建/复制，不运行任何三exe、GUI或浏览器，不新增业务代码/前端/协议/锁/vendor。F12–16接线及全部已知前端问题已按Lead转达的独立Node/契约结果关闭；151tests/type/rootfmt/lint与三份真实Rust JSON通过，不把它们改称真实WebView或GUI通过。Host未App挂，公开ui.mount/request仍固定unavailable、CSP frame-src none。

唯一新candidate：D:/HUB/target/acceptance/plan08-e25a193d-8c44-40c4-a922-c5733d266782/bin。旧c04与gui6-7af3快照不覆盖、不改属性、不启动。三份普通独立副本均与源file id不同、samefile=false、候选link count=1，并仅给新exe设ReadOnly；Cargo源产物自身与deps的link count=2如实保留，不能误要求源产物无内部硬链接。

| 程序 | 字节数 | 新副本SHA256 |
| --- | --- | --- |
| hub.exe | 23036928 | 826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED |
| hubd.exe | 22999040 | 5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3 |
| hub-app.exe | 32563712 | FE721AEF76B99FBE0482D9D786C0D9658B8B4C828447B3F830E001A3172B519C |

manifest.json SHA256=03AD3FFDDF6E75B2DF7D6104C008CBE41FCDD79A601E8E3EDFE70277FFB47801；final-receipt.json SHA256=1E1F4CC5D47D9C6346C42C2FAB17D717D0819C8B319EE752BD3A56F9D902A739（均在candidate根，收据自hash另记外部日志，无循环）。manifest保存全部source/config/F源与完整dist逐路径hash、features/profile/toolchain/构建与复制命令收据及原生baseline。candidateBuilt=true、guiExecuted=false、anyProductLaunched=false、customUiGateEnabled=false、runtimeAssetsLoadedVerified=false。

冻结核验：原生final-index仍77C6DB2F5A06B0871C4B929416623C8893BA31CA0EC34EF3DE0DA20D9816C9A5，176源码/Schema/SDK/root-lock聚合C6E3FABD5C2EBF8CEAB41EE647CCC39E0EF0873338328CDE4AF452BB45586334，vendor79聚合351287F0895A8E9D1BB28BE7B0FC402BF1C2C9E57C7B67BDBB915DDA056723E5。原269+2构建配置pre逐hash通过；构建后只允许reviewer-target可重建产物变化，其余source/config/lock/vendor/保护路径及全部F输入保持一致。另完整记录本轮387输入（含额外当前源码/构建配置，不冒称原269独立门禁覆盖），聚合FB0F119920AE4D6986504BCDF7B7A9EF60289C2F983201DDAA6CBB66782097C2；算法与逐项表在inputs.json。

F冻结清单plan08-complete-frontend-f16-source-bundle-hashes.log SHA256=73BBDD489CB431A471050273FAF28D83CB2A206621707B3245C1104AA953BE3F，62项全部匹配。完整dist恰3文件、前后内容/成员集合均匹配，不只核两个entry：JS index-Co21srPC.js=07F8403C81661651006932188F0422F2D878844B0E9EAA99B6D873851B311193；CSS index-C7T36h1w.css=9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8；index.html=D1227DAF45434DCF8DE396DEDD530D0DCA3DACE269E07022198698AB923E1593。固定输入构建收据不证明运行时实际加载这些资产。

| 操作 | 实际结果/边界 | 完整日志（reports/logs/） |
| --- | --- | --- |
| preflight/占用/工具链/features | 通过；精确reviewer-target路径查询和exclusive open仅核占用，不停进程；空间足够。rustc/cargo1.89.0、Python3.14.4、Node22.14.0/pnpm9.15.5现有缓存；actual tree证默认CLI无test-hooks、app default/desktop及本地Wry0.53.5 | plan08-candidate-preflight.log、tools.log、occupancy-*.log、*-features.log、*-version.log |
| 默认CLI构建 | python -I -B scripts/cargo.py build --locked --offline -j1 -p hub-cli --bin hub --bin hubd通过；只子进程指定reviewer-target，未运行产物 | plan08-candidate-build-cli.log、cli-stage.log |
| desktop构建 | 同入口 -p hub-app --features desktop --bin hub-app通过；dev debug1/incrementalfalse，不release、不tauri dev、无前端重建/新target/下载。首次必要依赖对象编译7m12s，Wry既有mismatched_lifetime_syntaxes 1 warning保留 | plan08-candidate-build-app.log、app-stage.log |
| post/source/copy/只读 | 全输入/完整dist/保护路径核验、源副本多次SHA、不同file id/samefile/单链接/fsutil/新exe只读通过 | plan08-candidate-package.log、hardlink-*.log、verify.log |

新owned/reused home、TEMP及WebView profile均只prepared-only，未启动daemon或产品；normalLaunch.prepared.ps1固定停止行且Process.Start仅注释，不能自动执行。未来只能在合规条件/另行许可后直接调用这个新snapshot exe，子进程HOME/HUB_HOME/TEMP/profile隔离，不调用默认Debug启动器重编/启动c04，不注入CDP。reused目录目前reuseReady=false，不冒称已经验证复用。

所有构建/工具辅助Child均由本轮持有并wait0；无产品/GUI Child生成，无待回收窗口，reviewer-target已释放。新的candidate仍待独立身份核验、GUI/正常托盘/关窗A→B、iframe合法资源与安全双门、Mac类型/运行、真实OS登录/store、双平台公网GitHub及原五验收。Chrome policy拒绝继续有效，不换入口绕过；四pending与历史失败保持，整08不关闭。


## 第十九阶段：F157普通Windows candidate V2组合身份（未运行）

本次承接Lead明确组合授权；F157合作GUI发现的两项前端代码P2已独立关闭（目录source/event共用helper，非法事件三项拒绝、合法A、五真实JSON/provider与13定向等限定证据），保留旧e25a合作GUI失败历史。代码修复不代表新候选GUI通过。本轮只构建/复制，没有启动任何产品或WebView。

候选根：D:\HUB\target\acceptance\plan08-4b28f841-81d9-45e0-b459-831e702f5c62。CLI默认无test-hooks，app default/desktop；物理Python调用scripts/cargo.py，locked/offline/-j1，显式唯一reviewer-target，dev debug1/test0/incrementalfalse。物理Rust/cargo1.89.0、Node22.14.0/pnpm9.15.5和Python版本及hash见候选工具链收据；不走rustup/corepack代理、无前端build/devUrl/新第三Cargo根。

| 新只读副本 | 字节 | SHA256 |
| --- | ---: | --- |
| hub.exe | 23036928 | 826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED |
| hubd.exe | 22999040 | 5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3 |
| hub-app.exe | 32563712 | 550289D3EA021B1683FD4ADA34CC910F7D7DE631F1F1E60AAC90AFF9D67068A7 |

manifest.json SHA256=9D4C115F30DA6BAEC5A47AE09AAEA47113A983E95550EBFA6D04347E63A1E346；final-receipt.json SHA256=87901EDC3F95B8CCE186DF1D88C33339FC8E17319CEA210CDDD1EF67FC3EAC53。外部reports/logs/plan08-candidate2-final-closeout.json另记manifest/final/输入/工具链/完整日志hash，无自引用。三副本nlink=1、不同file id、samefile=false，仅新副本readonly；Cargo原产物自身link2保留。

pre核native269+config2、F157 freeze15行、Mac源码494成员、完整dist3及额外源码集合；实际529输入/293保护项构建与复制前后全匹配，root/lock/native176与vendor79聚合不变。F JS index-1IBaubkA.js=A6D960C1009D7BF794C6B7F678F9B6D7FE2FF929B8B4BD35A3DFF776C1FC4A0C，CSS index-C7T36h1w.css=9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8，index.html=6EDE7DA5A2F9AF47E079084224A591C6C45218FB48F86B792C86BF74CF332EA7。c04/7AF3/e25a/旧NOT-FINAL和新Mac包保持原字节。V2构建身份不证明运行时实际加载资产。

| 命令/核验 | 结果 | 完整日志（reports/logs/） |
| --- | --- | --- |
| preflight | 首次临时保护收据alias误当文件路径，FileNotFoundError: D:/HUB/native-final-index，未启动构建；仅修临时路径映射后通过，历史失败保留 | plan08-candidate2-preflight.log、preflight-retry.log、receipt-alias-fix.log |
| 工具链/features/空间/占用 | 通过，无未知占用，不停进程；pre余量46869954560字节；app default/desktop、CLI无hooks、本地Wry0.53.5 | plan08-candidate2-tools.log、*-version.log、*-features.log、occupancy-*.log |
| scripts/cargo.py build --locked --offline -j1 -p hub-cli --bin hub --bin hubd | 通过，无产品smoke | plan08-candidate2-build-cli.log、cli-stage.log |
| scripts/cargo.py build --locked --offline -j1 -p hub-app --features desktop --bin hub-app | 通过；Wry既有mismatched_lifetime_syntaxes 1 warning，不称零warning | plan08-candidate2-build-app.log、app-stage.log |
| source/assets/副本/readonly/收据 | 通过，构建辅助Child均wait0、产品Child=0 | plan08-candidate2-package.log、verify-closeout.log、hardlink-*.log |

prepared-only owned/reused home/temp/profile均空，reuseReady=false；normalLaunch.prepared.ps1固定停止，未来独立授权只直指此snapshot，不用默认Debug/c04、不CDP/注入。candidateBuilt=true、guiExecuted=false、runtimeAssetsLoadedVerified=false、customUiGateEnabled=false、frame-src none。reviewer-target窗口释放，无待回收产品Child。

Mac F157源码ZIP原字节不变，独立通过只另加external addendum，不覆盖包内当时待独立历史；仍未跨机传输/下载/安装。新候选还待独立身份、真实GUI/OS托盘/关窗A到B、iframe功能与隔离双门、Mac类型/运行、真实OS登录/store、双平台公网GitHub与原五验收。四pending与全部历史保留，整08未完成。


## 第二十阶段：F161普通Windows candidate V3组合身份（新显示修复待GUI）

V2真实安装/Schema/call/uninstall/Measure/stop-owned退出已有Lead给出的独立GUI限定通过结论；F161独立关闭“有候选仍空观察”、“侧栏运行版本未提供”两显示P2及双语memory label，证据见review-plan08-full.md最新节及plan08-review-v3-display-p2-*。前述原GUI闭环、新显示修复代码门禁与本次V3 GUI是不同证据；新显示修复仍待此候选真实GUI，不重写任何旧失败，不签整08。

新根：D:\HUB\target\acceptance\plan08-0b0e3dfb-9bbd-427e-9a1a-082eea9c1659。仅现有reviewer-target，物理Python与Rust/cargo1.89.0、Node22.14.0/pnpm9.15.5，显式RUSTC与原target/cargo-home，无代理/下载。CLI default nohooks/app default desktop/local Wry0.53.5；locked/offline/-j1、dev debug1/test0/incrementalfalse；无release/tauri dev/devUrl/前端build/第三target。

| 新只读副本 | 字节 | SHA256 |
| --- | ---: | --- |
| hub.exe | 23036928 | 826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED |
| hubd.exe | 22999040 | 5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3 |
| hub-app.exe | 32563712 | EB51E221DCFF2E9F7F8B2231E711037AA151C5AC2BDB620FCEF514DE6E2B5960 |

manifest.json SHA256=8601D209F26B89AF54D982EBABDCE08FF9A0EFB403F5ADF383A574745A452E27；final-receipt.json SHA256=F06C39BCCF77009621ACEC1BFC0AD08EF7E68AA996D8ECDCB350B1B66B9EBBAE。外部reports/logs/plan08-candidate3-final-closeout.json另记输入/日志/收据/工具链等hash，无自hash循环。源Cargo link2保持，三copy均普通独立副本、different fileid/samefile=false/nlink1、SHA和size同源，仅新exe readonly。

F161 freeze67唯一路径全部匹配、当前授权source497成员、native269+config2、完整dist3及额外扫描集合均核。566输入/327保护项pre→build前后→copy→final一致；额外观察集合不是原动态门禁集合。F157至F161授权差异12项在候选authorized-F157-to-F161-diff.json；包括F161精确freeze覆盖的源码/测试/新增helper/JS/index/report，以及原矩阵阶段推进文档。旧Mac F157不充当前源码，不重新打包；所有已封Mac包及旧V2/e25a/7AF3/c04副本/recipe/receipt原字节保护。

native final-index仍77C6DB2F5A06B0871C4B929416623C8893BA31CA0EC34EF3DE0DA20D9816C9A5，source176 C6E3FABD5C2EBF8CEAB41EE647CCC39E0EF0873338328CDE4AF452BB45586334/vendor79 351287F0895A8E9D1BB28BE7B0FC402BF1C2C9E57C7B67BDBB915DDA056723E5/root4FBDC0B6/lock06F0081D不变。F161 JS index-BNj9hQrJ.js=53752CEA98D49E4494BCC3E7AA0AF76415E0E17D6F1646124E309AAF865C3EA6；CSS9D3A975515B7154DAF4D07781794834E79A3588345364F0F4916946F0DCD21D8；index.html=59916929749EC24831F9F89BD958E9BA23EBE2946F338E278A8468FE0FE0C062。完整dist集合严格3文件，构建身份不能证明运行时加载资产。

| 门禁 | 结果 | 完整日志（reports/logs/） |
| --- | --- | --- |
| preflight/物理工具链/features/空间/占用 | 通过；无未知占用、不停进程；physical-tools-pre/post hash一致 | plan08-candidate3-preflight.log、tools.log、physical-tools-pre.log、*-features.log、*-version.log、occupancy-*.log |
| scripts/cargo.py build --locked --offline -j1 -p hub-cli --bin hub --bin hubd | 通过，无产品smoke | plan08-candidate3-build-cli.log、cli-stage.log |
| scripts/cargo.py build --locked --offline -j1 -p hub-app --features desktop --bin hub-app | 通过；Wry既有mismatched_lifetime_syntaxes 1 warning保留 | plan08-candidate3-build-app.log、app-stage.log |
| copy/只读/完整身份/收据及静态review | 通过；辅助Child均wait0，产品Child=0 | plan08-candidate3-package.log、verify-closeout.log、hardlink-*.log |

candidateBuilt=true/guiExecuted=false/anyProductLaunched=false/runtimeAssetsLoadedVerified=false/customUiGateEnabled=false，frame-src none。新owned/reused home/temp/profile仅prepared且空，reuseReady=false；recipe固定throw、不执行，不用默认Debug/c04、不CDP/注入。reviewer-target窗口释放，无本轮存活产品或辅助Child。仅在全部身份复核后允许追加本节，矩阵单项前后hash另记external receipt，不宣称最后全source未改。

仍待新候选独立身份和显示GUI、原五验收未覆盖项、iframe功能与隔离双门、Mac类型/运行、真实OS登录/store与公网平台证据；四pending及所有历史保持。未启动任何产品CLI/GUI/WebView/预热，没有新下载、跨机传输或安装。


## Windows托盘图像输入修复后的candidate V4：构建与入口准备，未运行

原生托盘4行修复已独立限定收，真实Shell图像/隐藏后恢复仍待新候选GUI。新native输入索引plan08-windows-tray-fix-native-input-index.json SHA0D324958DC5E801808BEEB5F4B62726051EA2FE18AE193EE5249F80A5A975581；main9988B00F34A7867DED34FBD68ADD97F44BF921BCBC2A5692AA45844A0A22AD60，source17627CEA9741E8CDE31F8D0F348310606A465744F765170F00951293A1412753149/vendor79原351287F0不变，旧77C6DB2F索引/原候选不覆。F16167项及完整dist3与独立冻结一致，旧V2真实安装/Schema/call/uninstall/Measure/stop-owned退出与F161显示修复独立代码结论仍限定原范围，不外推V4 GUI或当前V3手动链已完成。

V4独立根：D:\HUB\target\acceptance\plan08-1a12fff0-02f5-452a-a986-7299eda859a8。物理Python3.14.4/Rustcargo1.89、显式RUSTC/RUSTDOC、原CARGO_HOME和既有reviewer-target；CLI默认nohooks、app默认desktop、本地Wry0.53.5；locked/offline/-j1/dev1test0/incrementalfalse。没有release/tauri dev/devUrl/前端build/网络或第三target；既有Wry lifetime警告保留。

| 新只读副本 | 字节 | SHA256 |
| --- | ---: | --- |
| hub.exe | 23036928 | 826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED |
| hubd.exe | 22999040 | 5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3 |
| hub-app.exe | 32564736 | 0946986346D8A18E78DF8E7443AEBFFDC8EA77D24F3A98281BE288F9A49399C1 |

manifest SHA 0B7AA8634A0125A0E49B2C512390D7321EC1CECEA25CDF0AE382A9EE1C2DA0F9；final SHA 052E097B36DF5BB0F9F6AE393F3D02A491BD913152B58CC1A94AF02B02A105FF。普通独立copy均different fileid/samefilefalse/nlink1，只新exe readonly；Cargo源nlink2保留。全部pre/buildprepost/copypost/candidate-final输入核验通过，origin reviewer-target三exe是本轮授权重写输出，旧独立V3/c04/7AF3/Mac包和旧receipt不变。矩阵此单项追加前后SHA另记external receipt，不能称最终全部输入文档字节未变；业务/config/lock/vendor/F/assets稳定。

新手动入口：D:\HUB\target\test-tmp\hub-v4-manual-52158cda/Open-HUB-V4.cmd；launcher SHA FDCC31AC0A77EDDE24E9C170F8ADC35120D70B9FF12F5F40948457AA455FF066；入口 SHA 0999162DC657E0E0061940BFF5B6008E4D83144B5C96D281FFECE4728D81E433；helper receipt SHA 8AACD4D6957E6253DD3E401290F4C917C72BE69DD85F52116CDF20787100FC88。严格复用已审launcher3生命周期/USERNAME与可选DOMAIN/read1flush/typedsecret/永久claim/不kill重启，20个函数AST不变、preflight仅版本3→4、候选和EXPECTED改为V4；原32与新增2映射测试均FakeChild/pipe离线通过。生产claim/run不存在，未执行.cmd/真实--launch。用户当前V3未操作，新入口待独立identity+helper review后由Lead安排用户Explorer操作，不能称新helper跨turn或托盘显示已过。

candidateBuilt=true/guiExecuted=false/anyProductLaunched=false/runtimeAssetsLoadedVerified=false/customUiGateEnabled=false，CSP frame-src none；owned/reused home/temp/profile为空prepared-only，reuseReady=false且recipe固定throw未运行。辅助Child全部wait、测试线程release/join，产品Child=0，reviewer-target窗口释放。完整日志plan08-candidate4-*及plan08-v4-user-launcher-*；仍待新候选独立身份/Windows托盘与close/restore、原五验收未覆盖项/iframe功能和隔离双门/OS/Mac/公网，四pending与全部失败历史保留，整08不关闭。

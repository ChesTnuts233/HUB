# V3 用户 Explorer 启动持续 offline：只读诊断

本轮只读诊断，不改启动器、业务源码、候选、配置、矩阵、四pending或旧收据；没有启动任何产品、网络、Cargo、GUI、CLI、注入或进程操作。仅新增本报告与 plan08-v3-user-launch-diagnose-* 日志。没有读取 endpoint.json/token/SQLite/个人配置、旧home或未知原始输出；没有用未知行长度/hash反推内容。

## 结论与证据强度

1. **确认存在启动器必要环境缺陷**：child_environment 白名单删除 USERNAME/USERDOMAIN，而精确候选所对应的 Windows TCP endpoint ACL 初始化必读 USERNAME。缺失时该必经初始化返回 PermissionDenied，hubd 启动失败。这是足以独立阻断服务就绪的可审机制，与本轮真实 child-spawned → unavailable 相容；无需先改前端或重建候选。
2. **本轮真实 native startup 已失败**：安全日志明确 outcome=unavailable，不能再沿用旧轮 ready，也不能解释为“仅日志尚未出现”。保留的证据尚未区分新daemon提前退出与Child状态读取失败，也未证明本次最早错误唯一是 USERNAME；daemon exitCode/详细typed原因未保存，未知四行不能恢复。
3. **确认日志观察本身有延迟和过滤缺口**：BufferedReader.read(8192) 与未逐行flush的输出缓冲会让小输出在活跃期间不可见；safe_line 还屏蔽了若干已知非秘密阶段。这两个日志问题不能直接等同于 native offline 根因。

## 本轮已公开事实

固定入口目录：D:/HUB/target/test-tmp/plan08-v3-user-launcher-2b8eb063；以下均来自其 run 下允许读取的公开记录。

| 项目 | 本轮事实 |
| --- | --- |
| app | PID 28240；image 为精确 V3 acceptance/bin/hub-app.exe；SHA256 EB51E221DCFF2E9F7F8B2231E711037AA151C5AC2BDB620FCEF514DE6E2B5960 |
| OS 创建身份 | FILETIME 134392274251203112；父物理 Python PID 41212 |
| 请求/终态时间 | 2026-11-15T14:43:45.119385Z → 2026-11-15T15:27:30.361683Z，约43分45秒；不是先前工具会话的旧PID |
| final | app_exited_waited，exitCode=0，waitCompleted=true，captureThreadsComplete=true |
| daemon 终态边界 | daemonStoppedVerified=false；不能把仅退出界面解释为 stop-owned 已验证，也没有在本单独立查进程是否absent |
| stdout | 原始排空0字节，EOF=true |
| stderr | 原始排空655字节，安全日志710字节，4行仅摘要；EOF=true；无读/写失败、超长或预算丢弃 |
| preflight | 三exe/SHA/readonly及manifest、final SHA符合指定V3；不是候选选择错误的证据 |

stderr.safe.log 保留的实际顺序：

- desktop.startup stage=begin，sequence=0。
- desktop.startup stage=child-spawned pid=42860。
- desktop.startup stage=finished outcome=unavailable。
- desktop.startup stage=snapshot-changed，sequence=1。
- 其后四行只有长度与SHA摘要，内容未知。本报告不猜测它们对应哪条错误或snapshot。

run/final.json SHA256=C9E1C480132C430060A726C881F332C7F72D5AAF16D85369C82775BB9E386B07；stderr.safe.log SHA256=5A83418117922473C33F82180ABDAC402550F2C19A9EE81C8077FE4004540094。完整允许记录的原样读取及SHA见 plan08-v3-user-launch-diagnose-run-read.log。

## 冻结生产链的错误层

main.rs、daemon.rs、snapshot.rs、lib.rs、contract.rs 以及 transport_tcp.rs 的当前SHA均与V3 manifest实际构建输入一致，见 native-source.log 与 required-user-identity.log；本分析不是引用未接线helper。

- main.rs:260–299 的 setup 顺序为 bridge.new → WebView build → app.manage → install_tray → spawn bridge.startup。当前startup阶段日志证明这次确实走到了 setup 后的原生异步startup；不能把此次失败只归为 renderer 尚未invoke/初始化未开始。
- daemon.rs:55–99 先尝试已有连接，再启动相邻固定hubd；child-spawned标记位于成功spawn且拿到PID之后。因此本轮不是“从未尝试启动daemon”、缺相邻exe、CreateProcess返回失败或拿不到PID的同一分支。
- daemon.rs:109–142 的就绪循环，在此marker之后返回 unavailable 的直接路径为 Child.try_wait 失败或发现新daemon退出；正常等不到握手的自然到期映射为 timeout。本轮没有保存更细的退出码/OS错误，因此仍保留这两个直接分支的区别。
- hubd.rs:207 调用 transport.start；transport_tcp.rs:169–205 写发现文件后，Windows必调 restrict_endpoint_acl。该函数:29 必读 USERNAME，:32 以 USERDOMAIN 形成可选域限定账户；缺USERNAME在调用icacls之前就失败，:201–202传播endpoint初始化错误，hubd.rs 的 ? 结束启动。
- daemon.rs:38–43 无论成功/失败均发 snapshot.changed。它是缓存失效通知，**不表示ready**。main 的tray connection根据startup结果设Offline。
- snapshot.rs:84–94 仅尝试连接；offline/timeout返回真实offline snapshot，不自动ensure_daemon/restart。导航或重复snapshot不能修复已失败startup。main.rs:91–93 的invoke还需通过主origin授权；本轮被过滤的snapshot日志不足以单独证明每次invoke已到达，但原生服务失败已有独立证据。

hubd.rs:38–48 会把启动错误写到同home的 logs/hubd.log。本单只stat已知路径：文件存在、73字节；**没有打开、hash或读取该未知原始日志内容**。不能依据73字节猜测其文本。

## 与旧成功executor的必要参数比较

只读比较了 V2 GUI v3 与 candidate3 的 observe-once.ps1；没有读取旧home、旧stdout/stderr或旧endpoint。脚本参数证据在 success-recipe-parameters-retry.log 与 environment-source.log。

| 参数/环境 | 旧成功自动executor | 本轮用户入口 | 可支持的结论 |
| --- | --- | --- | --- |
| 精确exe | acceptance的固定app，验证三exe | 固定V3 app，三exe/两receipt核验 | 不是Debug/c04选择器；V2与V3资产身份本来不同，不能把旧GUI替代新GUI |
| cwd | 新fixture根 | 新run根 | 都以cwd下home/temp/profile隔离；HUB_HOME绝对路径，未证cwd本身造成失败 |
| CreateNoWindow | true | CREATE_NO_WINDOW | Windows标志同类；原生hubd也固定0x08000000，不能把它说成本轮独有根因 |
| HOME/HUB_HOME/USERPROFILE/AppData/TEMP | 显式隔离 | 同类显式隔离；另设HOMEDRIVE/HOMEPATH | 未触默认用户home；没有据此证明profile实际落点 |
| WebView | WEBVIEW2_USER_DATA_FOLDER=fixture/profile；native home/desktop/webview | 同类两处配置 | 没有新CDP/注入或profile参数语义差异；不是现有证据指向的首个阻断 |
| 父环境继承 | ProcessStartInfo默认继承，删除少量HUB/WebView覆盖 | 白名单重建，仅保留Windows部分键 | **确定删除了native ACL必需的USERNAME及可选USERDOMAIN**；旧脚本没有删除它们。没有保存历史完整环境，不能声称逐值比对了旧父环境 |
| stdin | 未显式重定向 | DEVNULL | native hubd始终自行stdin=null；未发现app读取stdin的生产入口。没有证据把stdin差异认定根因 |
| stdout/stderr | CopyToAsync至文件，并周期Flush | PIPE → BufferedReader.read(8192) → 安全过滤后普通缓冲文件 | 本轮live日志空可由读取/写入两层缓冲解释 |
| 生命周期 | 工具启动executor，含截止/清理 | 用户Explorer.cmd→物理Python，等待真实app退出 | 本轮确有跨多轮存活事实；不据此替旧轮宿主回收下唯一因果结论 |

### D1：必要环境被过滤（确定缺陷）

位置：launcher.py:106–120、:268–270；缺USERNAME/USERDOMAIN于白名单，明确env传入Popen；app启动相邻hubd时仅覆盖HUB_HOME，未补这些键。冻结 transport_tcp.rs:29–42 明确依赖它们。

纯内存、公开合成环境输入验证：父输入含USERNAME/USERDOMAIN时，两键在child_environment输出都为false；SystemRoot/PATH为true。不读取或倾倒真实父环境值。该结果证明缺陷不依赖Explorer是否实际带某个用户名字符串：当前入口无论父值是什么都删除了它。

最小建议（**本单未实施**）：只显式保留同一父环境的USERNAME/USERDOMAIN；USERNAME缺失/空时preflight typed拒绝，值不写日志；不要恢复整个父环境或绕过ACL，不构造假账户，也不改变候选/权限机制。离线回归覆盖这两键保留、凭据覆盖仍删除、父环境不变、缺USERNAME拒绝且零spawn。

证据边界：D1足以独立解释必经Windows初始化失败，但当前655字节仅保留通用unavailable，没有实际最早错误分类/daemon exitCode。因此不能声称已动态读取到“missing USERNAME”或排除了更早的其他错误。

### D2：live日志延迟（确定观察缺陷，不等于offline根因）

位置：launcher.py:177 使用 BufferedReader.read(8192)；:165 output.write没有每行flush，文件也不是无缓冲打开。

本轮stderr最终仅655字节。写端仍打开且不足8192字节时，read可能持续等待更多字节/EOF；读到后还有文件输出缓冲，外部观察仍可能看不到行。纯内存合成验证仅在本解释器创建管道、写22字节公开测试行并保持写端打开：read(8192)在150ms内未返回，关闭写端后返回；没有产品/其他子进程。EOF后本轮确有4条有效startup阶段，故live空日志不能再当“没有启动”的证据。

最小建议（**本单未实施**）：read1(8192)或等价单次可用字节读取，并对完整安全行flush或使用无缓冲写；保留现有单行/总量上限和超限继续排空。离线回归必须保持写端打开，验证小的完整公开行在EOF前可见；不能只用立即EOF的BytesIO。另保留日志写失败继续排空、最终EOF/总字节/SHA测试。

### D3：白名单丢弃已知阶段（确定观察缺口）

位置：launcher.py:132–139 只保4种startup格式；静态公开合成行验证 hello-ready、desktop.snapshot read-start、return status=offline 都被摘要化。它们分别有冻结生产发出点 daemon.rs:131、snapshot.rs:80/144/160。main.rs:297 的详细连接错误也不在白名单，但不能因此无条件开放任意错误字符串。

本轮四条未知行到底是哪种仍未知，不能用合成测试给未知行贴标签，也不能只因未见hello-ready就推断未ready；本轮的失败结论来自已公开outcome=unavailable。

最小建议（**本单未实施**）：精确加入已知typed stage、UUID/数值sequence、固定status/cause枚举及hello-ready pid；保留未知行摘要，禁止宽松放行任意带endpoint/token/value的错误文本。离线回归分别证明公开阶段保留、未知敏感样例仍隐藏，并与EOF前流式测试组合。

## 最小后续步骤（本单只提出，不执行）

1. Lead审准后，仅在**全新入口目录**实施D1及D2/D3，不改当前claim、run、旧receipt或EB51候选；先做上述无产品离线回归。D1是现有证据中最小且有明确native依赖的修正目标，不需重建Rust或前端。
2. 若需在重开GUI前确认本次实际最早错误，下一只读任务可明确授权对本fixture已知hubd.log做受控、固定错误类别提取，只输出typed类别；本单没有该内容读取授权，所以没有做。不得读取endpoint/token/SQLite，也不得猜hash文本。
3. 入口通过审查后最多安排一次用户Explorer手动新home启动，只先观察live startup typed结果和是否connected；不CLI预热、不多轮GUI空跑。仍unavailable时先按已保存typed分支补最小观察，不先改业务/CSP/IPC或绕权限。

## 本单验证与保护

375项已知候选/原生源/旧包、启动器及允许run记录的SHA/size/readonly形成前后保护清单；终态另见对应protection-after与verify日志。没有新增产品进程或操作旧/未知PID；所有本轮物理Python工具调用已结束，合成管道reader线程join完成。没有实施任何修正或重新双击。

| 命令/核验 | 结果 | 完整日志（reports/logs/） |
| --- | --- | --- |
| 允许run记录与安全日志读取/hash | 通过 | plan08-v3-user-launch-diagnose-run-read.log |
| 当前native源对照候选manifest与路由 | 通过 | plan08-v3-user-launch-diagnose-native-source.log、connection-and-acl.log、required-user-identity.log |
| 旧成功recipe非秘密参数 | 通过 | plan08-v3-user-launch-diagnose-success-recipe-parameters-retry.log、environment-source.log |
| 环境键遗漏/白名单/BufferedReader纯内存分析 | 通过；无产品 | plan08-v3-user-launch-diagnose-pure-analysis.log |
| 两次检索正则 | 失败后字面关键词重查通过；error: unclosed group；原stderr从工具回执完整恢复保留 | plan08-v3-user-launch-diagnose-regex-errors.log、bridge-locations-retry.log |
| 保护/hash/git/本报告终态 | 见最终收据 | plan08-v3-user-launch-diagnose-verify.log、git-status.log |

诊断不等于修复，未关闭新的真实GUI验收或整08；之前成功GUI与本次offline证据保持分开。

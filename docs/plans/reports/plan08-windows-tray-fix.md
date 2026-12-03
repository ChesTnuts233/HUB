# Windows托盘最小源修复：开发冻结、待独立复核

仅crates/hub-app/src/main.rs的install_tray新增4行：读取并克隆app.default_window_icon，None时返回固定公开NotFound消息“HUB托盘默认图标不可用”，随后显式.icon(icon)。原menu/events、CloseRequested隐藏、退出确认及服务所有权路径原样。逐字节移除这4行后复算恰好等于原main SHA，见minimal-diff日志；没有为镜像实现增加单测。

main旧SHA 5DD4FB02768B8D16A55CA94BFF4B46099FB69CFBF044A6A27FB402800FBAD8C1

main新SHA 9988B00F34A7867DED34FBD68ADD97F44BF921BCBC2A5692AA45844A0A22AD60

新索引：docs/plans/reports/logs/plan08-windows-tray-fix-native-input-index.json，SHA 0D324958DC5E801808BEEB5F4B62726051EA2FE18AE193EE5249F80A5A975581。原77C6DB2F5A06B0871C4B929416623C8893BA31CA0EC34EF3DE0DA20D9816C9A5索引保留未改。原269成员仅main授权变化、其余268相同；source176按原生成脚本含root/lock且不含contract的集合重算，旧C6E3FABD5C2EBF8CEAB41EE647CCC39E0EF0873338328CDE4AF452BB45586334→新27CEA9741E8CDE31F8D0F348310606A465744F765170F00951293A1412753149。vendor79仍351287F0895A8E9D1BB28BE7B0FC402BF1C2C9E57C7B67BDBB915DDA056723E5；root/lock/config2/F161的67项和完整dist3未改。保护798项仅main变化，包含旧candidate/收据/Mac包/launcher3根交付及不可变公开run记录；主矩阵未更新。

物理Python3.14.4、Rust/cargo1.89，显式RUSTC/RUSTDOC/CARGO_HOME和子CARGO_TARGET_DIR=D:/HUB/target/reviewer-target；dev1/test0/incrementalfalse。定向rustfmt --edition 2024 --check、cargo tree locked/offline、hub-app default+desktop check/Clippy --locked --offline -j1均exit0。feature tree未启test-hooks，本地Wry0.53.5；check和Clippy各保留既有vendor/wry-0.53.5/src/webview2/mod.rs:1394 mismatched_lifetime_syntaxes警告，不称zero-warning。每个工具Child均wait并记录PID/命令/时间/退出码/完整stdout+stderr及日志SHA。窗口前后无build进程或reviewer-target产品映像占用，短窗口释放。

预检辅助脚本最初两次未选对原source176聚合集合，分别保留preflight.log/preflight-final.log的AssertionError。269/config/F逐文件核验始终匹配；找到原plan08-native-final-freeze.py后按其准确集合重算，preflight-corrected.log通过，非业务源码漂移，不抹失败历史。实际fmt/check/Clippy均首次通过。

现PNG/ICO、默认图标/PE来源及原SHA不变；无新依赖/config/协议/权限/前端/资产修改。当前用户运行V3 app仍EB51E221DCFF2E9F7F8B2231E711037AA151C5AC2BDB620FCEF514DE6E2B5960原候选，不含本修复；没有link/复制新candidate、没有产品CLI/app/GUI/WebView启动或操作用户会话，也没有网络/下载。运行中run日志仅采样stat，允许自然增长，不称全run零漂移。

剩余：独立定向review此最小diff/类型验证后，另单固定输入构建新的只读candidate，再实际验Windows托盘及隐藏图标区图像、分别最小化与X关闭、托盘Open/双击恢复同窗口、退出确认/stop-owned与图标撤销。当前是源码图像输入缺口修复，不认定用户此前唯一Shell根因，不擅加最小化隐藏/Shell策略；UI gate/frame-src none保持。Mac/OS/公网/整08不借此关闭。

完整日志：docs/plans/reports/logs/plan08-windows-tray-fix-{preflight,preflight-final,preflight-corrected,minimal-diff,toolchain,cargo-version,rustfmt-version,rustdoc-version,fmt,features,check,clippy,window-preflight,window-released,freeze}.log。辅助收据在target/test-tmp/plan08-tray-fix-b3e62a10/，本报告是开发记录，不是独立验收报告。

# Windows托盘图标只读诊断与最小修复建议

本轮仅静态源码、已有公共缓存、公共图标和已封存PE资源读取。没有产品CLI/app/GUI/WebView启动、当前窗口/托盘读取、网络、Cargo、系统或用户进程操作；当前用户运行的candidate3继续保持原字节。本报告属于开发诊断，不替代独立review或GUI验收。

## 已确定事实

1. crates/hub-app/src/main.rs:196的install_tray创建菜单和hub-tray对象；:214起只设置menu及事件，没有.icon(...)，也没有后续set_icon。退出菜单/双击恢复处理已经存在（:216–249），不能写成没有托盘对象。Lead提供的上一轮同PID托盘popup/退出菜单事实与此相容，本轮未重查旧窗口或当前桌面。
2. Tauri2.8.5的src/tray/mod.rs:226/240构造内部tray-icon builder；:361–378的build_inner直接build这个builder，没有从AppHandle.default_window_icon补图标。tray-icon0.21.3的src/lib.rs:201–210将attrs.icon默认设None。Windows实现src/platform_impl/windows/mod.rs:93保持attrs.icon；:125附近从该Option得到hicon；:529–563仅Some时设置NIF_ICON和hIcon，否则NIM_ADD不提交图标句柄。该手写托盘路径没有使用exe资源/默认窗口图标的fallback。菜单/事件注册与图标像素来源是不同路径。
3. 不能因为tauri.conf.json未写bundle.icon就判断默认窗口图标为None。锁定tauri-codegen2.4.0的src/context.rs:211–242对Windows优先取bundle.icon中的ICO或缺省icons/icon.ico；:486–499的find_icon明确缺省路径。当前该ICO存在，因此生成Some(CachedIcon)；PNG为ICO不存在时的另一路径。配置bundle.active=false不关闭这里的图标生成。main.rs:309仍generate_context!()；tauri manager/mod.rs:287将该图标放入window.default_icon，manager/window.rs:70–73在窗口builder未给图标时应用它。app.rs:874的getter可取得这一默认图标。此为冻结源码/构建输入结论，不是本轮从运行进程调用getter的实测。
4. tauri-build2.4.1默认Windows资源图标也使用现有icons/icon.ico；本项目build.rs调用try_build，并未覆盖图标路径。V3 app的静态PE资源实际含RT_ICON(3)/id1/语言1033，127B，SHA与公共PNG一致；RT_GROUP_ICON(14)/id32512也存在。即exe内已有Windows图标资源，不能写成构建完全没有图标。资源存在不等于托盘builder会自动取用。
5. 现有资产有效且非透明：icon.png为127B、32×32、8bit RGBA，PNG所有chunk CRC/deflate/scanline校验通过，1024像素全部alpha255、零透明/半透明、非空双色图（832像素RGBA38,42,48,255；192像素240,240,240,255）。icon.ico为149B、单32×32/32bit目录项，内嵌的127B PNG逐字节等于icon.png，尺寸和边界一致。未引入图像库或改资产。

| 公开资产 | SHA256 |
| --- | --- |
| crates/hub-app/icons/icon.png | 7AFB3EA2D0E8BFB5B2BF8AF3785D214D0147E477C6D97106247F74C1C5DACF20 |
| crates/hub-app/icons/icon.ico | 3C4C0AA5FD5B307917AF69755246D412AA59134DF2E8A3838F395C0CC2B78F9B |

V2/V3现有manifest均记录app default+desktop/no-test-hooks、本地Wry0.53.5；V3 build-app-receipt记录locked/offline-j1成功，app是EB51E221DCFF2E9F7F8B2231E711037AA151C5AC2BDB620FCEF514DE6E2B5960。上述证据证明固定输入和exe资源，不证明Windows Shell实际显示。

## 确定缺口与仍未知的层

确定缺口是当前手写hub-tray创建路径没有传入图标；Windows库源码在该路径不会从窗口/PE资源补入。它是可以最小修复的原生托盘图像输入缺口。尚未取得当前窗口Shell实际呈现、隐藏图标区位置、NIM_ADD返回与其他环境因素的对应证据，不能将该缺口签成用户该轮不可见的最早或唯一根因，也不能反过来归咎用户Shell策略。

源码只有main.rs:303–305的CloseRequested.prevent_close+hide，并无最小化事件转托盘实现。用户口中的“最小化”尚未核实具体操作，不能把系统最小化与点击关闭隐藏混为同一已测路径。托盘建立在setup中，独立于关窗事件。

## 最小实施路线（本轮未改）

优先仅改main.rs的install_tray，从已有app.default_window_icon()克隆Image并明确传入.icon；图标缺失时用固定公开错误返回，不静默再建无图标托盘：

```rust
let icon = app.default_window_icon().cloned().ok_or_else(|| {
    std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "HUB default tray icon unavailable",
    )
})?;
tauri::tray::TrayIconBuilder::with_id("hub-tray")
    .icon(icon)
    // 沿用现有menu/events/build，不在此增加其它行为。
```

上面只是可审建议，不是已提交代码。缓存tauri/error.rs:54支持From<std::io::Error>；现有Image为有效32×32 RGBA，Tauri tray.icon已具备转换API。无需新依赖、下载、运行时任意路径读取、bundle/icon配置迁移或重绘资产。现有tauri tray.icon转换内部用try_into().ok()，故仍需确认既有有效Image转换和实际显示，不以API调用取代GUI验收。

预期业务冻结输入只变main.rs，其SHA/source aggregate及新native/source索引和candidate收据需按新身份生成；Cargo.toml/lock/vendor、PNG/ICO、tauri.conf.json、前端/dist、协议/权限/CSP不需变。若后续实施发现必须改这些输入，应明确列最小原因，不能静默扩大。当前candidate3/只读副本与旧包不得覆写，修复须另建新candidate，不能把当前用户V3视为已带修复。

## 另单需要的验证

- Windows既有reviewer-target独占短窗口，定向hub-app fmt、desktop check/Clippy（locked/offline/default+desktop/no-hooks，既有物理工具链与环境），核现有图标/默认图标路径仍有效；没有协议变化不要求重跑无关大suite。构建及复制仍按另单批准的固定输入/新UUID只读candidate流程，保留全部warning和身份收据。
- 新candidate实际GUI：先核本轮image/hash/owned PID，用正常启动观察系统托盘及隐藏图标区的HUB图形；分开测试系统最小化与点击X关闭隐藏，点击托盘Open/双击可恢复同一窗口，再确认退出选择/stop-owned语义及图标撤销。无需改Shell策略、CDP/注入或预热，不触当前用户会话。
- 图标显示、close-to-tray恢复、GUI/OS行为只有实际新candidate观察后才能关闭；旧托盘菜单存在的证据不能代替这项显示验收。

## 身份与边界收据

只读核验native-final-index SHA77C6DB2F5A06B0871C4B929416623C8893BA31CA0EC34EF3DE0DA20D9816C9A5，269原成员全部匹配；candidate3的566输入仅docs/plans/08-completion.md与构建时不同，该完成矩阵后续记录已在原构建订单允许，非业务源码/资产漂移，单列不冒566全同。原538保护起始无漂移；本轮追加native/config/F161/candidate/launcher3根公开交付及不可变run收据形成798项保护。当前run的safe日志只stat大小/mtime，允许自然增长，final.json初始不存在，不把全run称零漂移；不读取home/endpoint/token/SQLite、窗口记录或原始输出。终态逐项核验见plan08-windows-tray-diagnose-final.log及收据。

证据：docs/plans/reports/logs/plan08-windows-tray-diagnose-{source,dependencies,icon-source,fallback,artifact-input,manifest-detail,input-icons,pe-resources,critical-lines}.log；结构化解析产物在target/test-tmp/plan08-tray-diagnose-7c4e19ab/。一次静态API检索因正则转义失败（error: unclosed group）保留api-proof.log，改用固定字符串检索后api-proof-retry.log通过；不是产品或图标解析失败。没有修源码/构建/运行或当前用户GUI观测。

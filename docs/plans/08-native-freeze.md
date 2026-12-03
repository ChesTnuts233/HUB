# Plan08 普通原生最终冻结与候选收据步骤

本记录只冻结普通原生代码及当前实际 CLI/runtime 身份，不代表整08、最终 desktop 组合或 GUI 验收。阶段17独立结论及历史边界保存在[完成矩阵](08-completion.md)，普通 scope 对账复用[既有收口清单](reports/logs/plan08-complete-backend-memory-closeout-audit.log)，不再扩展业务模块。

## 冻结身份

- [机器索引](reports/logs/plan08-complete-backend-native-final-index.json)：逐路径 SHA256、角色、开发/独立基线、两项授权测试产物变化和源码/vendor聚合身份。仅覆盖所列路径，不冒称整个仓库或外部缓存都已冻结。
- [文档收据](reports/logs/plan08-complete-backend-native-final-receipt.json)：上述索引、本记录、矩阵及[唯一桌面合同](../desktop-api.md)的准确 SHA256；收据自身 SHA 记入 freeze 日志，避免自引用。
- 原阶段17开发269路径与独立343条记录按规范绝对路径去重后核对；后者269唯一路径。仅 provider、plugin fixture 两项授权重建采用独立终态字节，其余267路径须保持开发冻结身份。
- Cargo.toml：4FBDC0B6CFD6ECC8AFA3DD6126263B5DB0BF2EF5805D0BD8F51CE255490C7786；Cargo.lock：06F0081DFAB9216C8EBEB3A642EE814D423A7B3D939AA629E2BDA603775FEDFB。vendor逐文件及聚合算法见机器索引，provenance与最小patch审计沿既有阶段7记录，不据此宣称真实WebView隔离通过。
- reviewer-target/debug/hub.exe：826435214BF4434634DEF0E9E82065E47CF69726C6311A37A63804647E64E7ED；hubd.exe：5D406C1DCB9BDB72E9B76920926D4C6C214BA1C91E15C3B73B0D42BDBFEA9DC3。这是实际默认CLI产物，不是最终三exe候选。
- 最新独立测试产物 provider：97EB0F90C3FCA002910AE57081F73E76A1CE299F5F87013292FB0CB4F071D9D3；plugin fixture：DCDEB8EAE9FED221679940D5D80E02C4D08B91DEE9F8C410C0E5AC21DF017988。测试产物不能冒充产品desktop。
- c04与7AF3只作保护身份读取，旧desktop/bundle不作为最终组合。新增记录的构建配置另列，不冒称原269门禁覆盖。

## 阶段17独立范围与尚欠条件

Windows headless原Child句柄当前/峰值工作集生产链限定接收；9入口含fixture/算术，并非9项真实负载。真实32MiB夹具current40157184→6651904、peak40210432字节，含shared/private驻留页，限owned-process，非Job树/独占物理。OSstart仍null；Mac无本轮类型或动态证据。详情、失败历史及四pending保留于矩阵。

普通原生对账未发现额外确定缺代码的硬scope；仍待F12–16接线及最终source/bundle固定身份、真实WebView功能与安全双门、真实GUI/关窗A→B/OS托盘和系统账户store、Mac类型/运行、双平台公网GUI与原五验收。未知缺陷不能据此排除。ui.mount/request固定禁用、CSP frame-src none，不设环境变量后门。Chrome已被policy拒绝，不换入口或工具重试。

## 后续候选步骤（本轮未执行）

以下仅供Lead另发具体稳定hash与组合窗口后执行；本轮没有测试、构建、嵌入dist、复制候选或启动浏览器。未来每步输出须完整落reports/logs，失败即停，不复制残缺产物。

1. Lead给最终前端完整source与dist路径→SHA表、精确features及窗口。表为空/任一文件不符即停止；不能用现有旧JS/CSS替代。核对机器索引中的普通原生source/root/lock/vendor及保护产物，任何非授权漂移先交Lead重新冻结。
2. 只读核reviewer-target三exe是否有占用；若有未知实例就停止，不杀进程。使用既有reviewer-target、原Cargo缓存，独立target新fixture作为TEMP/home/profile；不新增第三Cargo根，不修改用户HOME或系统store。空间预检由scripts/cargo.py执行，不下载、不清理。
3. 在仓库根设置以下精确构建环境；运行前核缓存位置并沿用既有值，不猜另一个Cargo home。仅这两个命令生成产品，不能以Clippy代build：

       $env:CARGO_TARGET_DIR = 'D:/HUB/target/reviewer-target'
       $env:CARGO_PROFILE_DEV_DEBUG = '1'
       $env:CARGO_PROFILE_TEST_DEBUG = '0'
       $env:CARGO_INCREMENTAL = '0'
       python -I -B scripts/cargo.py build -p hub-cli --bin hub --bin hubd --locked --offline -j1
       python -I -B scripts/cargo.py build -p hub-app --features desktop --bin hub-app --locked --offline -j1

   每条命令单独捕获全量日志并检查LASTEXITCODE。CLI默认无test-hooks；记录实际features tree、profile和Windows工具链身份。desktop仍嵌固定关闭UI门。
4. 前后核最终前端全部路径hash、机器索引postBuildHashes及构建配置身份；只有本批reviewer-target产品/测试产物允许按命令重建。记录三exe确切源路径、SHA256与size，核三个文件均来自本次成功构建。失败不复制、不用旧exe补缺。
5. 新建target/acceptance/08-<新UUID>/bin，只用Copy-Item普通复制hub.exe/hubd.exe/hub-app.exe，不移动、不hardlink、不覆盖任何旧路径；核源/副本SHA与size，逐个fsutil hardlink list留单链接证据，仅给新副本设ReadOnly。这是产物快照而非Cargo构建根。所有测试home/TEMP/profile另放本批target新fixture，未获执行条件不启动GUI。
6. receipt.json写native索引SHA、最终F完整source/assets SHA表、三exe源/副本路径与SHA/size、构建命令/features/profile/工具链/日志、保护路径前后身份及GUI=false、UIgate=disabled。收据自身SHA另写日志，不自引用；三exe读取权限/只读属性同收据记录。生成收据不是验收通过。
7. 最后交Lead安排独立只读候选验证。任何未来被允许的自持Child须有PID/image/starttime/退出或stop收据，未知PID不碰。已拒浏览器动作仍不得重试，GUI/OS/Mac/公网均按实际证据另记。

当前无本轮Child、Cargo窗口或候选占用需要回收；不运行无变更39/43等重复门禁，等待Lead最终固定资产订单。

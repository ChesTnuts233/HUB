//! 仅记录本壳启动的 Child；不按进程名或历史PID处理daemon。
use crate::{BridgeError, DesktopBridge};
use hub_sdk_rust::EndpointInfo;
use serde_json::{Value, json};
use std::{process::Stdio, time::Duration};
pub(crate) struct OwnedDaemon {
    child: tokio::process::Child,
    endpoint: EndpointInfo,
}
impl DesktopBridge {
    /// 桌面setup异步启动路径；不在只读snapshot中启动daemon。
    /// 每次显式启动尝试结束（成功或失败）后发布一次snapshot.changed缓存失效通知；
    /// 它不表示ready/connected，状态必须重新读取snapshot确认。
    /// # Errors
    /// 返回有界启动/握手的原始typed错误，不伪造已连接状态。
    pub async fn startup(&self) -> Result<(), BridgeError> {
        let (session, sequence, _, _) = self.session.snapshot();
        eprintln!("desktop.startup stage=begin session={session} sequence={sequence}");
        #[cfg(test)]
        {
            let gate = self
                .startup_gate
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            if let Some(gate) = gate {
                gate.entered.notify_one();
                gate.release.notified().await;
            }
        }
        let result = self.ensure_daemon().await;
        eprintln!(
            "desktop.startup stage=finished outcome={}",
            result
                .as_ref()
                .map_or_else(|error| error.code.as_str(), |()| "ready")
        );
        // 真实启动尝试结束（含失败）后发一次缓存失效通知；这不是ready事件。
        // renderer若先读到offline，可据此补一次读取；若晚订阅则首次read直接查真实状态。
        self.session.changed();
        let (session, sequence, _, _) = self.session.snapshot();
        eprintln!("desktop.startup stage=snapshot-changed session={session} sequence={sequence}");
        result
    }
    pub(crate) async fn endpoint(&self) -> Result<EndpointInfo, BridgeError> {
        serde_json::from_slice(
            &tokio::fs::read(self.home.join("run/endpoint.json"))
                .await
                .map_err(|_| BridgeError::new("offline", "hubd未运行或发现文件不可读"))?,
        )
        .map_err(|_| BridgeError::new("invalid_response", "hubd发现文件无效"))
    }
    /// # Errors
    /// 随附程序缺失、已有实例冲突或15秒内未就绪时失败，仅回收本次Child。
    pub async fn ensure_daemon(&self) -> Result<(), BridgeError> {
        let mut owned = self.daemon.lock().await;
        if let Ok(client) = self.connect().await {
            client.close().await;
            return Ok(());
        }
        // 已记录但发现文件暂时不可读时，不能盲目再启动同home第二个实例。
        if let Some(daemon) = owned.as_mut() {
            if daemon
                .child
                .try_wait()
                .map_err(|_| BridgeError::new("unavailable", "无法检查本壳daemon状态"))?
                .is_none()
            {
                return Err(BridgeError::new(
                    "offline",
                    "本壳daemon仍存活但不可连接，请稍后重试",
                ));
            }
            *owned = None;
        }
        let executable = self
            .cli
            .with_file_name(if cfg!(windows) { "hubd.exe" } else { "hubd" });
        if !executable.is_absolute() || !executable.is_file() {
            return Err(BridgeError::new(
                "unavailable",
                "缺少随附的相邻hubd可执行文件",
            ));
        }
        let mut command = tokio::process::Command::new(executable);
        command
            .env("HUB_HOME", &self.home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        command.creation_flags(0x0800_0000);
        let mut child = command
            .spawn()
            .map_err(|_| BridgeError::new("unavailable", "无法启动随附hubd"))?;
        let pid = child
            .id()
            .ok_or_else(|| BridgeError::new("unavailable", "新daemon缺少PID"))?;
        eprintln!("desktop.startup stage=child-spawned pid={pid}");
        let ready_budget = Duration::from_secs(15);
        #[cfg(test)]
        let ready_budget = self.startup_ready_budget.unwrap_or(ready_budget);
        let ready = tokio::time::timeout(ready_budget, async {
            #[cfg(test)]
            if let Some(gate) = &self.ready_probe_gate {
                gate.entered.notify_one();
                gate.release.notified().await;
            }
            loop {
                if child
                    .try_wait()
                    .map_err(|_| BridgeError::new("unavailable", "新daemon状态不可读"))?
                    .is_some()
                {
                    return Err(BridgeError::new("unavailable", "新daemon启动后退出"));
                }
                if let Ok(endpoint) = self.endpoint().await {
                    if endpoint.process_id == pid {
                        if let Ok(client) = self.connect().await {
                            client.close().await;
                            return Ok(endpoint);
                        }
                    }
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await;
        match ready {
            Ok(Ok(endpoint)) => {
                eprintln!("desktop.startup stage=hello-ready pid={pid}");
                *owned = Some(OwnedDaemon { child, endpoint });
                Ok(())
            }
            failure => {
                // 仅回收刚才持有的Child，不接触竞争启动的其他实例。
                let _ = child.start_kill();
                let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
                Err(failure
                    .ok()
                    .and_then(Result::err)
                    .unwrap_or_else(|| BridgeError::new("timeout", "本壳daemon启动超时")))
            }
        }
    }
    pub async fn daemon_info(&self) -> Value {
        let mut owned = self.daemon.lock().await;
        if let Some(daemon) = owned.as_mut() {
            if daemon.child.try_wait().is_ok_and(|status| status.is_none()) {
                let matches = self.endpoint().await.is_ok_and(|endpoint| {
                    endpoint.process_id == daemon.endpoint.process_id
                        && endpoint.token == daemon.endpoint.token
                        && endpoint.port == daemon.endpoint.port
                });
                return json!({"ownership":if matches {"owned"}else{"unknown"},"processId":daemon.endpoint.process_id,"canStop":matches});
            }
        }
        json!({"ownership":"reused-or-offline","processId":self.endpoint().await.ok().map(|endpoint|endpoint.process_id),"canStop":false})
    }
    /// 不允许调用方用任意PID停止进程；复用实例明确拒绝。
    /// # Errors
    /// 非本壳启动、实例标识变化或停止超时则拒绝停止/宣称成功。
    pub async fn stop_owned_daemon(&self) -> Result<(), BridgeError> {
        let _exclusive = tokio::time::timeout(Duration::from_secs(5), self.runtime_gate.write())
            .await
            .map_err(|_| {
                BridgeError::new("conflict", "仍有工具调用，请先取消或等待完成后再停止")
            })?;
        self.stop_owned_inner().await
    }
    async fn stop_owned_inner(&self) -> Result<(), BridgeError> {
        let mut owned = self.daemon.lock().await;
        let daemon = owned.as_mut().ok_or_else(|| {
            BridgeError::new("permission", "此daemon由其他实例启动，只能退出界面")
        })?;
        if daemon
            .child
            .try_wait()
            .map_err(|_| BridgeError::new("unavailable", "本壳daemon状态不可读"))?
            .is_some()
        {
            *owned = None;
            return Ok(());
        }
        let endpoint = self.endpoint().await?;
        if endpoint.process_id != daemon.endpoint.process_id
            || endpoint.token != daemon.endpoint.token
            || endpoint.port != daemon.endpoint.port
        {
            return Err(BridgeError::new(
                "conflict",
                "daemon实例标识已变化，拒绝停止其它HUB实例",
            ));
        }
        let client = self.connect().await?;
        let result = client
            .request("hub.admin.stop", json!({}), Duration::from_secs(5))
            .await;
        client.close().await;
        result.map_err(BridgeError::from)?;
        match tokio::time::timeout(Duration::from_secs(10), daemon.child.wait()).await {
            Ok(Ok(_)) => {
                *owned = None;
                Ok(())
            }
            _ => Err(BridgeError::new(
                "timeout",
                "本壳daemon尚未退出；保留实例归属，不伪称停止成功",
            )),
        }
    }
    pub(crate) async fn prepare_uninstall(&self) -> Result<bool, BridgeError> {
        let _exclusive = tokio::time::timeout(Duration::from_secs(5), self.runtime_gate.write())
            .await
            .map_err(|_| {
                BridgeError::new("conflict", "仍有工具调用，请先取消或等待完成后再卸载")
            })?;
        if self.daemon_info().await["canStop"] == true {
            self.stop_owned_inner().await?;
            return Ok(true);
        }
        if let Ok(client) = self.connect().await {
            client.close().await;
            return Err(BridgeError::new(
                "conflict",
                "此HUB由其他实例启动；请关闭该实例后再卸载，桌面不会替你停止它",
            ));
        }
        Ok(false)
    }
    /// 供系统托盘右键「退出」直接调用：有界时间内关闭 UI 会话、通知并回收当前 `HUB_HOME` 的 `hubd` 及其子工具进程。
    pub async fn quit_immediately(&self) {
        self.closing
            .store(true, std::sync::atomic::Ordering::Release);
        let _ = tokio::time::timeout(Duration::from_secs(2), self.ui_manager.shutdown()).await;
        if let Ok(Ok(client)) =
            tokio::time::timeout(Duration::from_millis(1200), self.connect()).await
        {
            let _ = client
                .request("hub.admin.stop", json!({}), Duration::from_millis(1800))
                .await;
            client.close().await;
        }
        let run_dir = self.home.join("run");
        if run_dir.join("endpoint.json").is_file() {
            let _ = tokio::fs::write(run_dir.join("stop"), b"quit\n").await;
        }
        let mut owned = self.daemon.lock().await;
        if let Some(daemon) = owned.as_mut() {
            if tokio::time::timeout(Duration::from_millis(1500), daemon.child.wait())
                .await
                .is_err()
            {
                let _ = daemon.child.start_kill();
                let _ = tokio::time::timeout(Duration::from_millis(500), daemon.child.wait()).await;
            }
            *owned = None;
        }
    }

    pub(crate) async fn refresh_owned_runtime(&self) -> bool {
        // DB提交后runtime重新装配只重启本壳持有的daemon；其它实例保留并提示重启。
        let Ok(_exclusive) =
            tokio::time::timeout(Duration::from_secs(5), self.runtime_gate.write()).await
        else {
            return false;
        };
        if self.daemon_info().await["canStop"] != true {
            return false;
        }
        if self.stop_owned_inner().await.is_err() {
            return false;
        }
        self.ensure_daemon().await.is_ok()
    }
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct TestGate {
    pub entered: tokio::sync::Notify,
    pub release: tokio::sync::Notify,
}

#[cfg(test)]
mod startup_tests {
    use super::*;
    use crate::{EventSink, UiEvent};
    use std::{
        path::{Path, PathBuf},
        sync::{Arc, Mutex},
    };

    struct OwnedStartup(DesktopBridge);
    impl Drop for OwnedStartup {
        fn drop(&mut self) {
            let bridge = self.0.clone();
            std::thread::spawn(move || {
                tokio::runtime::Runtime::new()
                    .unwrap()
                    .block_on(async move {
                        if bridge.daemon_info().await["canStop"] == true {
                            bridge.stop_owned_daemon().await.unwrap();
                            eprintln!("GUI6_OWNED_STARTUP_REAPED");
                        }
                    });
            })
            .join()
            .unwrap();
        }
    }

    fn fixture() -> (PathBuf, PathBuf) {
        let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let root = workspace
            .join("target/test-tmp")
            .join(format!("gui6-startup-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let bin = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("debug");
        assert!(
            bin.canonicalize()
                .unwrap()
                .starts_with(workspace.join("target"))
        );
        eprintln!("GUI6_FIXTURE {}", root.display());
        (root, bin)
    }

    fn capture() -> (Arc<Mutex<Vec<UiEvent>>>, EventSink) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let captured = events.clone();
        (
            events,
            Arc::new(move |event| captured.lock().unwrap().push(event)),
        )
    }

    fn executable(bin: &Path, name: &str) -> PathBuf {
        bin.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    }

    async fn entered(gate: &TestGate) {
        tokio::time::timeout(Duration::from_secs(5), gate.entered.notified())
            .await
            .expect("可控启动/读取gate必须在有限时间内到达");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cold_start_publishes_ready_after_renderer_observed_offline() {
        let (root, bin) = fixture();
        let (events, sink) = capture();
        let owner = OwnedStartup(DesktopBridge::new(
            root.join("home"),
            executable(&bin, "hub"),
            sink,
        ));
        let gate = Arc::new(TestGate::default());
        *owner.0.startup_gate.lock().unwrap() = Some(gate.clone());
        let worker = owner.0.clone();
        let startup = tokio::spawn(async move { worker.startup().await });
        entered(&gate).await;
        let offline = serde_json::to_value(owner.0.snapshot().await.unwrap()).unwrap();
        assert_eq!(offline["status"], "offline");
        assert!(!root.join("home/run/endpoint.json").exists());
        gate.release.notify_one();
        tokio::time::timeout(Duration::from_secs(25), startup)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(owner.0.daemon_info().await["ownership"], "owned");
        let ready = events
            .lock()
            .unwrap()
            .iter()
            .find(|event| event.kind == "snapshot.changed")
            .cloned();
        assert!(
            ready.is_some(),
            "GUI6: 真实daemon ready后必须通知已读offline的renderer，不靠手动刷新"
        );
        let ready = ready.unwrap();
        let connected = serde_json::to_value(owner.0.snapshot().await.unwrap()).unwrap();
        assert_eq!(connected["status"], "connected");
        assert_eq!(connected["sessionId"], offline["sessionId"]);
        assert!(ready.sequence > offline["sequence"].as_u64().unwrap());
        assert!(connected["sequence"].as_u64().unwrap() >= ready.sequence);
        let sequence = connected["sequence"].clone();
        owner.0.stop_owned_daemon().await.unwrap();
        // 只读snapshot不能把用户已经主动停止的服务重新启动。
        let stopped = serde_json::to_value(owner.0.snapshot().await.unwrap()).unwrap();
        assert_eq!(stopped["status"], "offline");
        assert_eq!(stopped["sequence"], sequence);
        assert_eq!(owner.0.daemon_info().await["canStop"], false);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn offline_read_in_flight_cannot_absorb_the_later_ready_event() {
        let (root, bin) = fixture();
        let (events, sink) = capture();
        let owner = OwnedStartup(DesktopBridge::new(
            root.join("home"),
            executable(&bin, "hub"),
            sink,
        ));
        let startup_gate = Arc::new(TestGate::default());
        let offline_gate = Arc::new(TestGate::default());
        *owner.0.startup_gate.lock().unwrap() = Some(startup_gate.clone());
        *owner.0.offline_snapshot_gate.lock().unwrap() = Some(offline_gate.clone());
        let worker = owner.0.clone();
        let startup = tokio::spawn(async move { worker.startup().await });
        entered(&startup_gate).await;
        let reader = owner.0.clone();
        let initial = tokio::spawn(async move { reader.snapshot().await });
        entered(&offline_gate).await;
        // 已经观察到connect失败，暂停返回；真实hubd随后ready并发事件。
        startup_gate.release.notify_one();
        tokio::time::timeout(Duration::from_secs(25), startup)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let ready = events
            .lock()
            .unwrap()
            .iter()
            .find(|event| event.kind == "snapshot.changed")
            .unwrap()
            .clone();
        offline_gate.release.notify_one();
        let offline = serde_json::to_value(initial.await.unwrap().unwrap()).unwrap();
        assert_eq!(offline["status"], "offline");
        assert!(
            offline["sequence"].as_u64().unwrap() < ready.sequence,
            "GUI6: 就绪前已观察到的旧offline不能套ready的新seq，否则renderer会忽略唯一就绪通知：{offline:?}"
        );
        let connected = serde_json::to_value(owner.0.snapshot().await.unwrap()).unwrap();
        assert_eq!(connected["status"], "connected");
        assert_eq!(connected["sequence"], ready.sequence);
        assert_eq!(
            events.lock().unwrap().len(),
            1,
            "只读补读不生成事件/重启循环"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn startup_failure_is_offline_and_an_explicit_retry_can_start_once() {
        let (root, bin) = fixture();
        let missing = root.join("bin");
        std::fs::create_dir(&missing).unwrap();
        let (events, sink) = capture();
        let owner = OwnedStartup(DesktopBridge::new(
            root.join("home"),
            executable(&missing, "hub"),
            sink,
        ));
        assert_eq!(owner.0.startup().await.unwrap_err().code, "unavailable");
        let failed = serde_json::to_value(owner.0.snapshot().await.unwrap()).unwrap();
        assert_eq!(failed["status"], "offline");
        assert_eq!(failed["sequence"], 1);
        assert!(!root.join("home/run/endpoint.json").exists());
        assert_eq!(events.lock().unwrap().len(), 1);
        for _ in 0..3 {
            let reread = serde_json::to_value(owner.0.snapshot().await.unwrap()).unwrap();
            assert_eq!(reread["status"], "offline");
            assert_eq!(reread["sequence"], 1);
            assert_eq!(
                events.lock().unwrap().len(),
                1,
                "失败读取不得自驱新事件/重启链"
            );
            assert!(!root.join("home/run/endpoint.json").exists());
        }
        // 修复本轮随附exe，再显式调用同生产启动入口；不是snapshot自动重启。
        std::fs::copy(executable(&bin, "hubd"), executable(&missing, "hubd")).unwrap();
        owner.0.startup().await.unwrap();
        let connected = serde_json::to_value(owner.0.snapshot().await.unwrap()).unwrap();
        assert_eq!(connected["status"], "connected");
        assert_eq!(connected["sequence"], 2);
        assert_eq!(events.lock().unwrap().len(), 2);
        let before = owner.0.daemon_info().await;
        let (_, reused_sink) = capture();
        let reused = DesktopBridge::new(root.join("home"), executable(&bin, "hub"), reused_sink);
        reused.startup().await.unwrap();
        assert_eq!(reused.daemon_info().await["processId"], before["processId"]);
        assert_eq!(reused.daemon_info().await["canStop"], false);
        assert_eq!(
            reused.stop_owned_daemon().await.unwrap_err().code,
            "permission"
        );
        assert_eq!(owner.0.daemon_info().await["canStop"], true);
        assert_eq!(
            reused
                .execute(crate::Operation::AppExit { stop_owned: true })
                .await
                .unwrap_err()
                .code,
            "permission"
        );
        assert_eq!(
            reused
                .execute(crate::Operation::AppExit { stop_owned: false })
                .await
                .unwrap()["kind"],
            "exit-ready"
        );
        assert_eq!(
            owner.0.daemon_info().await["processId"],
            before["processId"]
        );
        assert_eq!(owner.0.daemon_info().await["canStop"], true);
        assert_eq!(
            owner
                .0
                .execute(crate::Operation::AppExit { stop_owned: true })
                .await
                .unwrap()["kind"],
            "exit-ready"
        );
        assert_eq!(owner.0.daemon_info().await["canStop"], false);
        assert_eq!(
            serde_json::to_value(owner.0.snapshot().await.unwrap()).unwrap()["status"],
            "offline",
            "显式停止后读快照不能自动重启"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn actual_spawn_timeout_publishes_offline_and_reaps_only_its_child() {
        let (root, bin) = fixture();
        let (events, sink) = capture();
        let mut owner = OwnedStartup(DesktopBridge::new(
            root.join("home"),
            executable(&bin, "hub"),
            sink,
        ));
        owner.0.ready_probe_gate = Some(Arc::new(TestGate::default()));
        owner.0.startup_ready_budget = Some(Duration::from_millis(30));
        // 真实spawn后仅阻塞就绪探测，短测试预算确定性耗尽；不靠sleep竞速/OOM。
        assert_eq!(owner.0.startup().await.unwrap_err().code, "timeout");
        assert_eq!(owner.0.daemon_info().await["canStop"], false);
        let failed = serde_json::to_value(owner.0.snapshot().await.unwrap()).unwrap();
        assert_eq!(failed["status"], "offline");
        assert_eq!(failed["sequence"], 1);
        assert_eq!(events.lock().unwrap().len(), 1);
    }
}

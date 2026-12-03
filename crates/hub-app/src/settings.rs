//! 底层本地设置白名单；目录偏好另由 `DataProvider` 保存，不接受路径或任意配置键。
use crate::{BridgeError, DesktopBridge};
use hub_cli::config::{DaemonConfig, LogLevel};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalSettingsPatch {
    pub log_level: Option<LogLevel>,
    pub idle_timeout_ms: Option<u64>,
}
impl DesktopBridge {
    pub(crate) async fn update_settings(
        &self,
        patch: LocalSettingsPatch,
    ) -> Result<Value, BridgeError> {
        if patch.log_level.is_none() && patch.idle_timeout_ms.is_none() {
            return Err(BridgeError::new(
                "invalid_input",
                "至少需要一个可写设置字段",
            ));
        }
        if patch
            .idle_timeout_ms
            .is_some_and(|value| !(1..=86_400_000).contains(&value))
        {
            return Err(BridgeError::new(
                "invalid_input",
                "idleTimeoutMs 必须在1..=86400000毫秒之间",
            ));
        }
        let transaction = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            self.transactions.clone().write_owned(),
        )
        .await
        .map_err(|_| BridgeError::new("conflict", "工具事务尚未完成，请稍后保存设置"))?;
        let home = self.home.clone();
        self.check_closing()?;
        let session = self.session.clone();
        #[cfg(test)]
        let gate = self.settings_gate.clone();
        let config = tokio::task::spawn_blocking(move || {
            #[cfg(test)]
            if let Some(gate) = gate {
                gate.wait();
            }
            let result =
                DaemonConfig::update_desktop(&home, patch.log_level, patch.idle_timeout_ms);
            // 锁随真实文件写入走，不随IPC Future取消提前释放；退出仍须等持久化完成。
            drop(transaction);
            if result.is_ok() {
                session.changed();
            }
            result
        })
        .await
        .map_err(|_| BridgeError::new("storage_error", "设置写入任务失败"))?
        .map_err(|_| {
            BridgeError::new(
                "storage_error",
                "设置保存失败，原配置未被截断；请检查配置格式、写入权限或并发设置操作",
            )
        })?;
        Ok(
            json!({"kind":"settings-updated","settings":{"logLevel":config.log_level.as_str(),"idleTimeoutMs":config.idle_timeout_ms},"restartRequired":true}),
        )
    }
    pub(crate) fn local_settings(&self) -> Value {
        match DaemonConfig::load(&self.home) {
            Ok(config) => {
                json!({"configuredLogLevel":config.log_level.as_str(),"idleTimeoutMs":config.idle_timeout_ms})
            }
            Err(_) => {
                json!({"settingsError":{"code":"storage_error","message":"本地配置不可读或格式无效"}})
            }
        }
    }
}

#[cfg(test)]
pub(crate) struct SettingsGate {
    entered: tokio::sync::Notify,
    release: (std::sync::Mutex<bool>, std::sync::Condvar),
}
#[cfg(test)]
impl SettingsGate {
    fn wait(&self) {
        self.entered.notify_one();
        let guard = self.release.0.lock().unwrap();
        let (released, _) = self
            .release
            .1
            .wait_timeout_while(guard, std::time::Duration::from_secs(3), |ready| !*ready)
            .unwrap();
        assert!(*released, "controlled settings gate timed out");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::{Arc, Mutex},
    };
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancelling_ipc_cannot_release_write_fence_before_persistence_and_invalidation() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!(
                "plan08-cancelled-settings-{}",
                uuid::Uuid::new_v4()
            ));
        let events = Arc::new(Mutex::new(Vec::new()));
        let captured = events.clone();
        let changed = Arc::new(tokio::sync::Notify::new());
        let observed_change = changed.clone();
        let mut bridge = DesktopBridge::new(
            root.clone(),
            root.join("unused-hub.exe"),
            Arc::new(move |event| {
                captured.lock().unwrap().push(event);
                observed_change.notify_one();
            }),
        );
        let gate = Arc::new(SettingsGate {
            entered: tokio::sync::Notify::new(),
            release: (Mutex::new(false), std::sync::Condvar::new()),
        });
        bridge.settings_gate = Some(gate.clone());
        let worker = bridge.clone();
        let request = tokio::spawn(async move {
            worker
                .execute_request(json!({"type":"settings.update","settings":{"logLevel":"error"}}))
                .await
        });
        tokio::time::timeout(std::time::Duration::from_secs(2), gate.entered.notified())
            .await
            .unwrap();
        request.abort();
        assert!(request.await.unwrap_err().is_cancelled());
        assert!(bridge.transactions.try_read().is_err());
        assert!(events.lock().unwrap().is_empty());
        let mut exiting = Box::pin(bridge.prepare_exit(false));
        tokio::select! { biased; _ = &mut exiting => panic!("write still in flight"), () = tokio::task::yield_now() => {} }
        *gate.release.0.lock().unwrap() = true;
        gate.release.1.notify_one();
        assert_eq!(exiting.await.unwrap()["kind"], "exit-ready");
        assert_eq!(
            DaemonConfig::load(&root).unwrap().log_level.as_str(),
            "error"
        );
        tokio::time::timeout(std::time::Duration::from_secs(2), changed.notified())
            .await
            .unwrap();
        assert_eq!(events.lock().unwrap().len(), 1);
        assert_eq!(events.lock().unwrap()[0].kind, "snapshot.changed");
    }
    #[tokio::test]
    async fn settings_bridge_is_strict_durable_and_does_not_start_daemon() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("plan08-settings-bridge-{}", uuid::Uuid::new_v4()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let captured = events.clone();
        let transaction = Arc::new(tokio::sync::RwLock::new(()));
        let observed_transaction = transaction.clone();
        let mut bridge = DesktopBridge::new(
            root.clone(),
            root.join("missing-hub.exe"),
            Arc::new(move |event| {
                assert!(
                    observed_transaction.try_read().is_ok(),
                    "changed必须在写锁释放之后发布"
                );
                captured.lock().unwrap().push(event);
            }),
        );
        bridge.transactions = transaction;
        for settings in [
            json!({}),
            json!({"logLevel":"verbose"}),
            json!({"idleTimeoutMs":0}),
            json!({"storagePath":"C:/outside"}),
            json!({"logLevel":"info","token":"do-not-store"}),
        ] {
            assert_eq!(
                bridge
                    .execute_request(json!({"type":"settings.update","settings":settings}))
                    .await
                    .unwrap_err()
                    .code,
                "invalid_input"
            );
        }
        assert!(!root.exists());
        let receipt = bridge.execute_request(json!({"type":"settings.update","settings":{"logLevel":"debug","idleTimeoutMs":4567}})).await.unwrap();
        assert_eq!(receipt["kind"], "settings-updated");
        assert_eq!(receipt["restartRequired"], true);
        assert_eq!(bridge.local_settings()["configuredLogLevel"], "debug");
        assert_eq!(DaemonConfig::load(&root).unwrap().idle_timeout_ms, 4567);
        let snapshot = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
        assert_eq!(snapshot["status"], "offline");
        assert_eq!(snapshot["settings"]["logLevel"], "unknown");
        assert_eq!(snapshot["settings"]["configuredLogLevel"], "debug");
        assert!(
            snapshot["settings"]["capabilities"]
                .as_array()
                .unwrap()
                .contains(&json!("settings.update"))
        );
        {
            let events = events.lock().unwrap();
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].kind, "snapshot.changed");
        }
        assert!(!root.join("run/endpoint.json").exists());
        assert_eq!(bridge.daemon_info().await["canStop"], false);
    }
}

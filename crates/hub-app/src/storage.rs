//! 显式只读统计与时间戳缓存；普通snapshot不遍历磁盘。
use crate::{BridgeError, DesktopBridge};
use hub_plugins::storage_usage::{self, StorageUsage};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Observation {
    view: Value,
    finished: Instant,
    invalidated: bool,
}
#[derive(Default)]
pub(crate) struct StorageState {
    scan: Arc<tokio::sync::Mutex<()>>,
    observation: Mutex<Option<Observation>>,
}
impl StorageState {
    pub(crate) fn invalidate(&self) {
        if let Some(observation) = self
            .observation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
        {
            observation.invalidated = true;
        }
    }
    pub(crate) fn view(&self) -> Value {
        let observation = self
            .observation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match observation.as_ref() {
            Some(observation) => {
                let stale = observation.invalidated
                    || observation.finished.elapsed() > Duration::from_secs(5);
                let mut view = observation.view.clone();
                view["stale"] = json!(stale);
                json!({"storageUsedBytes": if stale {Value::Null} else {view["usedBytes"].clone()},"storageUsage":view})
            }
            None => {
                json!({"storageUsedBytes":null,"storageUsage":{"state":"not-measured","usedBytes":null,"stale":true,"scope":storage_usage::DIRECTORIES}})
            }
        }
    }
}
fn receipt(usage: &StorageUsage) -> Value {
    json!({"kind":"storage-usage","state":if usage.logical_bytes.is_some(){"complete"}else{"partial"},
        "usedBytes":usage.logical_bytes,"observedBytes":usage.observed_bytes,"startedAtMs":usage.started_at_ms,
        "finishedAtMs":usage.finished_at_ms,"elapsedMs":usage.elapsed_ms,"stale":false,
        "byteSemantics":"logical-per-path","atomicSnapshot":false,"scope":storage_usage::DIRECTORIES,
        "maximumEntries":storage_usage::MAX_ENTRIES,"maximumDepth":storage_usage::MAX_DEPTH,
        "cooperativeBudgetMs":2000,"visitedEntries":usage.visited_entries,
        "items":usage.items.iter().map(|item|json!({"key":item.key,"state":item.state,"reason":item.reason,
            "logicalBytes":item.logical_bytes,"observedBytes":item.observed_bytes,"files":item.files,
            "directories":item.directories,"rejected":item.rejected})).collect::<Vec<_>>()})
}
impl DesktopBridge {
    pub(crate) async fn storage_usage(&self) -> Result<Value, BridgeError> {
        if !cfg!(any(windows, target_os = "macos")) {
            return Err(BridgeError::new(
                "unavailable",
                "此平台尚无安全存储统计适配",
            ));
        }
        let scan = self
            .storage
            .scan
            .clone()
            .try_lock_owned()
            .map_err(|_| BridgeError::new("conflict", "本会话已有存储统计尚未结束"))?;
        let fence = tokio::time::timeout(
            Duration::from_secs(5),
            self.transactions.clone().read_owned(),
        )
        .await
        .map_err(|_| BridgeError::new("conflict", "持久事务尚未完成，稍后再统计"))?;
        self.check_closing()?;
        let home = self.home.clone();
        let state = self.storage.clone();
        #[cfg(test)]
        let gate = self.storage_test_gate.clone();
        tokio::task::spawn_blocking(move || {
            let (_scan, _fence) = (scan, fence);
            #[cfg(test)]
            if let Some(gate) = gate {
                gate.wait();
            }
            let view = receipt(&storage_usage::measure(&home));
            *state
                .observation
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Observation {
                view: view.clone(),
                finished: Instant::now(),
                invalidated: false,
            });
            view
        })
        .await
        .map_err(|_| BridgeError::new("storage_error", "存储观察任务异常，未得到完整统计"))
    }
}

#[cfg(test)]
pub(crate) struct TestGate {
    entered: tokio::sync::Notify,
    release: (Mutex<bool>, std::sync::Condvar),
}
#[cfg(test)]
impl TestGate {
    fn wait(&self) {
        self.entered.notify_one();
        let held = self.release.0.lock().unwrap();
        let (released, _) = self
            .release
            .1
            .wait_timeout_while(held, Duration::from_secs(3), |ready| !*ready)
            .unwrap();
        assert!(*released, "storage test gate did not release");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    fn bridge() -> DesktopBridge {
        let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("target/test-tmp")
            .join(format!("native-storage-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(home.join("store")).unwrap();
        std::fs::write(home.join("store/object"), b"1234").unwrap();
        DesktopBridge::new(
            home.clone(),
            home.join("must-not-launch.exe"),
            Arc::new(|_| panic!("read-only observation cannot emit events")),
        )
    }
    #[cfg(windows)]
    #[tokio::test]
    async fn explicit_usage_is_read_only_and_snapshot_only_reads_timestamped_cache() {
        let bridge = bridge();
        assert_eq!(
            bridge.storage.view()["storageUsage"]["state"],
            "not-measured"
        );
        assert_eq!(
            bridge
                .execute_request(json!({"type":"storage.usage","path":"D:/other"}))
                .await
                .unwrap_err()
                .code,
            "invalid_input"
        );
        let result = bridge
            .execute_request(json!({"type":"storage.usage"}))
            .await
            .unwrap();
        assert_eq!(result["usedBytes"], 4);
        assert_eq!(result["state"], "complete");
        assert_eq!(bridge.storage.view()["storageUsedBytes"], 4);
        let snapshot = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
        assert_eq!(snapshot["settings"]["storageUsedBytes"], 4);
        assert!(
            snapshot["settings"]["capabilities"]
                .as_array()
                .unwrap()
                .iter()
                .any(|capability| capability == "storage.usage")
        );
        std::fs::write(bridge.home.join("store/another"), b"12").unwrap();
        assert_eq!(
            bridge.storage.view()["storageUsedBytes"],
            4,
            "snapshot不会暗扫磁盘"
        );
        bridge.storage.invalidate();
        assert!(bridge.storage.view()["storageUsedBytes"].is_null());
        assert_eq!(bridge.storage.view()["storageUsage"]["stale"], true);
        let new = bridge
            .execute_request(json!({"type":"storage.usage"}))
            .await
            .unwrap();
        assert_eq!(new["usedBytes"], 6);
        assert!(!bridge.home.join("run").exists());
        bridge.prepare_exit(false).await.unwrap();
        assert_eq!(
            bridge
                .execute_request(json!({"type":"storage.usage"}))
                .await
                .unwrap_err()
                .code,
            "conflict"
        );
    }
    #[cfg(windows)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn aborting_stats_waiter_keeps_scan_and_exit_fences_until_actual_completion() {
        let mut bridge = bridge();
        let gate = Arc::new(TestGate {
            entered: tokio::sync::Notify::new(),
            release: (Mutex::new(false), std::sync::Condvar::new()),
        });
        bridge.storage_test_gate = Some(gate.clone());
        let worker = bridge.clone();
        let waiting = tokio::spawn(async move {
            worker
                .execute_request(json!({"type":"storage.usage"}))
                .await
        });
        tokio::time::timeout(Duration::from_secs(2), gate.entered.notified())
            .await
            .unwrap();
        waiting.abort();
        assert!(waiting.await.unwrap_err().is_cancelled());
        assert!(bridge.transactions.try_write().is_err());
        assert_eq!(
            bridge
                .execute_request(json!({"type":"storage.usage"}))
                .await
                .unwrap_err()
                .code,
            "conflict"
        );
        let mut exit = Box::pin(bridge.prepare_exit(false));
        tokio::select! { biased; _ = &mut exit => panic!("stats still running"), () = tokio::task::yield_now() => {} }
        *gate.release.0.lock().unwrap() = true;
        gate.release.1.notify_one();
        assert_eq!(exit.await.unwrap()["kind"], "exit-ready");
        assert_eq!(bridge.storage.view()["storageUsedBytes"], 4);
        assert!(bridge.transactions.try_write().is_ok());
    }
}

//! 选定来源更新检查；会话内有界缓存，不安装、不猜版本、不自动重试。
use crate::{BridgeError, DesktopBridge, cli_process};
use hub_plugins::{data_local::InstalledVersion, source_discovery::VersionDiscovery};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MAX_ENTRIES: usize = 4_096;
const SUCCESS_TTL: Duration = Duration::from_secs(60);
const ERROR_TTL: Duration = Duration::from_secs(15);

#[derive(Clone, PartialEq)]
pub(crate) struct UpdateIdentity {
    version: String,
    artifact_hash: Option<String>,
    source: Value,
}
impl UpdateIdentity {
    pub(crate) fn new(row: &InstalledVersion, source: &Value) -> Self {
        Self {
            version: row.version.clone(),
            artifact_hash: row.artifact_hash.clone(),
            source: source.clone(),
        }
    }
}
#[derive(Clone)]
struct Entry {
    identity: UpdateIdentity,
    result: Result<VersionDiscovery, BridgeError>,
    observed: Instant,
    checked_at: u64,
}
impl Entry {
    fn ttl(&self) -> Duration {
        if self.result.is_ok() {
            SUCCESS_TTL
        } else {
            ERROR_TTL
        }
    }
    fn fresh(&self) -> bool {
        self.observed.elapsed() < self.ttl()
    }
    fn view(&self) -> Value {
        let fresh = self.fresh();
        let (status, latest, available, error) = match &self.result {
            _ if !fresh => ("stale", None, None, None),
            Ok(found) => (
                if found.latest_version.is_none() {
                    "unknown"
                } else if found.update_available {
                    "available"
                } else {
                    "current"
                },
                found.latest_version.as_deref(),
                Some(found.update_available).filter(|_| found.latest_version.is_some()),
                None,
            ),
            Err(error) => ("error", None, None, Some(error)),
        };
        json!({"latestVersion":latest,"updateAvailable":available,"updateCheck":{
            "status":status,"checkedAt":self.checked_at,"expiresAt":self.checked_at.saturating_add(self.ttl().as_secs()*1000),
            "error":error.map(|error|json!({"code":error.code,"message":error.message}))
        }})
    }
}
#[derive(Default)]
pub(crate) struct UpdateCache {
    entries: HashMap<String, Entry>,
    pub(crate) children: cli_process::PendingChildren,
}
impl UpdateCache {
    pub(crate) fn children_drained(&mut self) -> bool {
        let mut children = self
            .children
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        children.retain_mut(|child| !matches!(child.try_wait(), Ok(Some(_))));
        children.is_empty()
    }
    pub(crate) fn view(&self, tool: &str, identity: &UpdateIdentity) -> Value {
        self.entries.get(tool).filter(|entry| entry.identity == *identity).map_or_else(
            ||json!({"latestVersion":null,"updateAvailable":null,"updateCheck":{"status":"not-checked","checkedAt":null,"expiresAt":null,"error":null}}), Entry::view)
    }
    fn cached(&self, tool: &str, identity: &UpdateIdentity) -> Option<Entry> {
        self.entries
            .get(tool)
            .filter(|entry| entry.identity == *identity && entry.fresh())
            .cloned()
    }
    fn insert(&mut self, tool: &str, entry: Entry) {
        if self.entries.len() >= MAX_ENTRIES && !self.entries.contains_key(tool) {
            if let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.observed)
                .map(|(id, _)| id.clone())
            {
                self.entries.remove(&oldest);
            }
        }
        self.entries.insert(tool.into(), entry);
    }
}
impl DesktopBridge {
    pub(crate) fn invalidate_updates(&self) {
        self.updates
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entries
            .clear();
        self.session.notify("tool.updates-invalidated", json!({}));
    }
    async fn update_identity(&self, tool: &str) -> Result<UpdateIdentity, BridgeError> {
        let row = self
            .provider()?
            .directory_query()
            .await
            .map_err(|_| BridgeError::new("storage_error", "更新检查无法读取已装目录"))?
            .into_iter()
            .find(|row| row.current && row.tool_id == tool)
            .ok_or_else(|| BridgeError::new("not_found", "只能检查当前已安装工具"))?;
        Ok(UpdateIdentity::new(&row, &self.source(tool).await?))
    }
    pub(crate) async fn check_update(&self, tool: &str) -> Result<Value, BridgeError> {
        // submit持有真实事务写屏障，IPC返回accepted后即由本会话任务负责收束。
        let identity = self.update_identity(tool).await?;
        let cached = self
            .updates
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .cached(tool, &identity);
        let (entry, was_cached) = if let Some(entry) = cached {
            (entry, true)
        } else {
            let result = self.discover_update(tool, &identity).await;
            #[cfg(test)]
            if let Some(gate) = &self.update_result_gate {
                gate.entered.notify_one();
                gate.release.notified().await;
            }
            // 其它进程也可能改同一个home；旧检查不得覆盖不同current/hash/source。
            if self.update_identity(tool).await? != identity {
                self.invalidate_updates();
                return Err(BridgeError::new(
                    "conflict",
                    "已装版本或来源已改变，丢弃旧检查结果",
                ));
            }
            let entry = Entry {
                identity: identity.clone(),
                result,
                observed: Instant::now(),
                checked_at: epoch_ms(),
            };
            self.updates
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(tool, entry.clone());
            (entry, false)
        };
        let mut output = entry.view();
        output["kind"] = json!("update-checked");
        output["toolId"] = json!(tool);
        output["installedVersion"] = json!(identity.version);
        output["cached"] = json!(was_cached);
        output["availableCount"] = json!(
            self.updates
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .entries
                .values()
                .filter(|entry| entry.fresh()
                    && entry
                        .result
                        .as_ref()
                        .is_ok_and(|found| found.update_available))
                .count()
        );
        // 明确只是上次观察；托盘不能把无候选或失败说成“已是最新”。
        self.session.notify("tool.update-checked", output.clone());
        entry.result.map(|_| output)
    }
    async fn discover_update(
        &self,
        tool: &str,
        identity: &UpdateIdentity,
    ) -> Result<VersionDiscovery, BridgeError> {
        let source = &identity.source;
        if !matches!(source["kind"].as_str(), Some("local" | "github")) {
            return Err(BridgeError::new(
                "unavailable",
                "此工具没有可检查的明确来源",
            ));
        }
        let location = source["location"]
            .as_str()
            .ok_or_else(|| BridgeError::new("unavailable", "来源登记缺少位置"))?;
        // 复核已保存的受控来源，不能把任意配置字符串变成网络/路径能力。
        let validated = match source["kind"].as_str() {
            Some("github") => {
                let (url, revision) = location
                    .split_once('#')
                    .map_or((location, None), |(url, revision)| {
                        (url, Some(revision.to_owned()))
                    });
                crate::InstallSource::Github {
                    url: url.into(),
                    revision,
                    auth_mode: hub_plugins::source_github::GithubAuthMode::Auto,
                }
                .github_source()?
            }
            _ => crate::validate_source(&crate::InstallSource::Local {
                path: location.into(),
            })?,
        };
        if !source["authMode"].is_null()
            && source["authMode"] != "auto"
            && source["authMode"] != "anonymous"
        {
            return Err(BridgeError::new("invalid_input", "来源认证模式无效"));
        }
        let pending = {
            let mut cache = self
                .updates
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !cache.children_drained() {
                return Err(BridgeError::new(
                    "unavailable",
                    "上次检查子进程尚未确认退出",
                ));
            }
            cache.children.clone()
        };
        let response = cli_process::run_update(
            &self.cli,
            &self.home,
            &["check-update".into(), tool.into()],
            &validated,
            source["authMode"] == "anonymous",
            pending,
        )
        .await?;
        let found: VersionDiscovery = serde_json::from_value(response)
            .map_err(|_| BridgeError::new("invalid_response", "来源版本响应无效"))?;
        if found.tool_id != tool
            || found.installed_version != identity.version
            || !found.is_consistent()
            || found
                .latest_version
                .as_ref()
                .is_some_and(|version| version.len() > 200)
        {
            return Err(BridgeError::new(
                "invalid_response",
                "来源版本响应与已装工具不一致",
            ));
        }
        Ok(found)
    }
}
fn epoch_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX - 60_000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    fn identity() -> UpdateIdentity {
        UpdateIdentity {
            version: "1.0.0".into(),
            artifact_hash: Some("artifact-a".into()),
            source: json!({"kind":"local","location":"source-a"}),
        }
    }
    fn entry(result: Result<VersionDiscovery, BridgeError>) -> Entry {
        Entry {
            identity: identity(),
            result,
            observed: Instant::now(),
            checked_at: 42,
        }
    }
    #[test]
    fn unknown_failure_expiry_and_changed_identity_never_claim_current() {
        let mut cache = UpdateCache::default();
        let found = VersionDiscovery {
            tool_id: "com.example.update".into(),
            installed_version: "1.0.0".into(),
            latest_version: None,
            update_available: false,
        };
        cache.insert("com.example.update", entry(Ok(found)));
        let unknown = cache.view("com.example.update", &identity());
        assert_eq!(unknown["updateCheck"]["status"], "unknown");
        assert_eq!(unknown["updateAvailable"], Value::Null);
        let mut changed = identity();
        changed.version = "1.1.0".into();
        assert!(cache.cached("com.example.update", &changed).is_none());
        changed = identity();
        changed.artifact_hash = Some("artifact-b".into());
        assert!(cache.cached("com.example.update", &changed).is_none());
        changed = identity();
        changed.source["authMode"] = json!("anonymous");
        assert!(cache.cached("com.example.update", &changed).is_none());
        let mut failed = entry(Err(BridgeError::new("offline", "来源不可用")));
        cache.insert("com.example.update", failed.clone());
        assert_eq!(
            cache.view("com.example.update", &identity())["updateCheck"]["status"],
            "error"
        );
        assert_eq!(
            cache.view("com.example.update", &identity())["latestVersion"],
            Value::Null
        );
        failed.observed -= ERROR_TTL;
        cache.insert("com.example.update", failed);
        assert!(cache.cached("com.example.update", &identity()).is_none());
        let stale = cache.view("com.example.update", &identity());
        assert_eq!(stale["updateCheck"]["status"], "stale");
        assert_eq!(stale["updateAvailable"], Value::Null);
    }
    #[tokio::test]
    async fn result_from_old_current_is_discarded_and_exit_waits_for_real_task() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("update-race-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("data")).unwrap();
        let gate = Arc::new(crate::daemon::TestGate::default());
        let mut bridge =
            DesktopBridge::new(root.clone(), root.join("absent-cli"), Arc::new(|_| {}));
        bridge.update_result_gate = Some(gate.clone());
        let provider = bridge.provider().unwrap();
        provider
            .record_install("com.example.update", "1.0.0", None, true)
            .await
            .unwrap();
        let operation = uuid::Uuid::new_v4().to_string();
        bridge.execute_request(json!({"type":"tool.check-update","operationId":operation,"toolId":"com.example.update"})).await.unwrap();
        tokio::time::timeout(Duration::from_secs(3), gate.entered.notified())
            .await
            .unwrap();
        // 另一合法进程修改同home；受检结果是旧identity，即使失败也不得存入新版本缓存。
        provider
            .record_install("com.example.update", "1.1.0", None, true)
            .await
            .unwrap();
        let exit_bridge = bridge.clone();
        let exit = tokio::spawn(async move { exit_bridge.prepare_exit(false).await });
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert!(!exit.is_finished(), "退出必须等待已accepted的真实查询任务");
        gate.release.notify_one();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(3), exit)
                .await
                .unwrap()
                .unwrap()
                .unwrap()["kind"],
            "exit-ready"
        );
        let record = bridge
            .session
            .snapshot()
            .3
            .into_iter()
            .find(|record| record["id"] == operation)
            .unwrap();
        assert_eq!(record["error"]["code"], "conflict");
        assert!(bridge.updates.lock().unwrap().entries.is_empty());
    }
    #[tokio::test]
    async fn public_update_request_rejects_extra_fields_paths_and_non_uuid() {
        let bridge = DesktopBridge::new(
            std::path::PathBuf::new(),
            std::path::PathBuf::new(),
            Arc::new(|_| {}),
        );
        for request in [
            json!({"type":"tool.check-update","operationId":uuid::Uuid::new_v4().to_string(),"toolId":"../x"}),
            json!({"type":"tool.check-update","operationId":"wrong","toolId":"com.example.update"}),
            json!({"type":"tool.check-update","operationId":uuid::Uuid::new_v4().to_string(),"toolId":"com.example.update","source":"C:/private"}),
        ] {
            assert_eq!(
                bridge.execute_request(request).await.unwrap_err().code,
                "invalid_input"
            );
        }
        assert!(bridge.tasks.lock().unwrap().is_empty());
    }
}

//! 可安装目录生产宿主；只显式刷新网络，安装仍走原CLI签名/依赖/事务路径。
use crate::{BridgeError, DesktopBridge, InstallSource, cli_process};
use hub_plugins::{
    catalog::CatalogSourceConfig,
    data_local::{CatalogFailure, CatalogSourceRecord, CatalogStatus, DirectoryPreferencePatch},
};
use serde_json::{Value, json};

fn storage_error(error: &str) -> BridgeError {
    match error {
        "目录来源已存在" => return BridgeError::new("conflict", "相同目录来源已存在"),
        "目录来源已达32项上限" => {
            return BridgeError::new("resource_limit", "目录来源已达32项上限");
        }
        "工具不是来源目录候选" => {
            return BridgeError::new("not_found", "工具不是来源目录候选");
        }
        _ => {}
    }
    BridgeError::new(
        "storage_error",
        "可安装目录持久数据不可读或提交失败，未返回伪空目录",
    )
}

fn now_ms() -> u64 {
    u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX)
}
fn platform() -> &'static str {
    std::env::consts::OS
}
fn summary(records: &[CatalogSourceRecord], now: u64) -> Value {
    json!({"state":"loaded","sourceCount":records.len(),"itemCount":records.iter().map(|record|record.items.len()).sum::<usize>(),
        "notRefreshedCount":records.iter().filter(|record|record.status==CatalogStatus::NotRefreshed).count(),
        "errorCount":records.iter().filter(|record|record.status==CatalogStatus::Error).count(),
        "staleSourceCount":records.iter().filter(|record|record.stale(now)).count(),
        "explicitRefreshOnly":true,"maximumSources":32,"maximumSourceItems":1000,"maximumCachedItems":10000,
        "maximumCachedBytes":1_048_576,"refreshThrottleMs":15000,"freshnessMs":300_000})
}
impl DesktopBridge {
    pub(crate) async fn install_source(&self, source: InstallSource) -> Result<Value, BridgeError> {
        if let InstallSource::Catalog {
            source_id,
            observation_id,
            tool_id,
            version,
        } = &source
        {
            return self
                .install_catalog(source_id, observation_id, tool_id, version)
                .await;
        }
        let location = crate::validate_source(&source)?;
        let anonymous = matches!(
            &source,
            InstallSource::Github {
                auth_mode: hub_plugins::source_github::GithubAuthMode::Anonymous,
                ..
            }
        );
        let result = cli_process::run(
            &self.cli,
            &self.home,
            &["install".into(), location.clone()],
            None,
            anonymous,
        )
        .await?;
        if let Some(tool) = result["id"].as_str() {
            self.save_source(tool, &source, location).await?;
        }
        Ok(result)
    }

    pub(crate) async fn catalog_summary(&self) {
        let bridge = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let value = tokio::task::spawn_blocking(move || {
            let provider = bridge.provider()?;
            let records = runtime
                .block_on(provider.catalog_sources())
                .map_err(|error| storage_error(&error))?;
            Ok::<_, BridgeError>(summary(&records, now_ms()))
        })
        .await;
        *self.catalog_summary.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = value.ok().and_then(Result::ok)
            .unwrap_or_else(||json!({"state":"error","sourceCount":null,"itemCount":null,"error":{"code":"storage_error","message":"目录来源不可读；不表示目录为空"},"explicitRefreshOnly":true}));
    }

    pub(crate) async fn catalog_get(&self) -> Result<Value, BridgeError> {
        let fence = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            self.transactions.clone().read_owned(),
        )
        .await
        .map_err(|_| BridgeError::new("conflict", "目录事务尚未完成"))?;
        let bridge = self.clone();
        let runtime = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            let _fence = fence;
            let provider = bridge.provider()?;
            let view = runtime
                .block_on(provider.catalog_view(now_ms(), platform()))
                .map_err(|error| storage_error(&error))?;
            let records = runtime
                .block_on(provider.catalog_sources())
                .map_err(|error| storage_error(&error))?;
            *bridge
                .catalog_summary
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = summary(&records, now_ms());
            let mut result = serde_json::to_value(view)
                .map_err(|_| BridgeError::new("invalid_response", "目录视图不可序列化"))?;
            result["kind"] = json!("catalog");
            Ok(result)
        })
        .await
        .map_err(|_| BridgeError::new("storage_error", "目录读取任务失败"))?
    }

    pub(crate) async fn catalog_add(
        &self,
        mut source: CatalogSourceConfig,
    ) -> Result<Value, BridgeError> {
        source
            .validate()
            .map_err(|_| BridgeError::new("invalid_input", "目录来源字段无效"))?;
        // 路径仅由可信父页显式提供；归一一次，不从iframe或系统搜索推断来源。
        match &mut source {
            CatalogSourceConfig::Local { location } => {
                let path = std::path::Path::new(location);
                if !path.is_dir() {
                    return Err(BridgeError::new(
                        "invalid_input",
                        "本地来源必须是用户明确提交的现有绝对目录",
                    ));
                }
                *location = path
                    .canonicalize()
                    .map_err(|_| BridgeError::new("invalid_input", "本地目录来源不可读"))?
                    .to_str()
                    .ok_or_else(|| BridgeError::new("invalid_input", "目录路径必须是Unicode"))?
                    .into();
            }
            CatalogSourceConfig::Github {
                location,
                reference,
                auth_mode,
            } => {
                let argument = InstallSource::Github {
                    url: location.clone(),
                    revision: reference.clone(),
                    auth_mode: *auth_mode,
                }
                .github_source()?;
                *location = argument.split('#').next().expect("repository").into();
            }
        }
        let bridge = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let record = tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(bridge.home.join("data"))
                .map_err(|_| BridgeError::new("storage_error", "目录数据库根不可创建"))?;
            runtime
                .block_on(bridge.provider()?.add_catalog_source(source))
                .map_err(|error| storage_error(&error))
        })
        .await
        .map_err(|_| BridgeError::new("storage_error", "目录来源保存任务失败"))??;
        self.catalog_summary().await;
        Ok(
            json!({"kind":"catalog-source-added","sourceId":record.source_id,"revision":record.revision,"status":record.status}),
        )
    }

    pub(crate) async fn catalog_remove(
        &self,
        id: String,
        revision: String,
    ) -> Result<Value, BridgeError> {
        let bridge = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let id_copy = id.clone();
        tokio::task::spawn_blocking(move || {
            runtime
                .block_on(
                    bridge
                        .provider()?
                        .remove_catalog_source(&id_copy, &revision),
                )
                .map_err(|error| {
                    if error == "目录来源修订冲突" {
                        BridgeError::new("conflict", "目录来源已变化或删除，请重新读取目录")
                    } else {
                        storage_error(&error)
                    }
                })
        })
        .await
        .map_err(|_| BridgeError::new("storage_error", "目录来源删除任务失败"))??;
        self.catalog_summary().await;
        Ok(json!({"kind":"catalog-source-removed","sourceId":id,"uninstalled":false}))
    }

    async fn catalog_record(&self, source_id: &str) -> Result<CatalogSourceRecord, BridgeError> {
        let bridge = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let records = tokio::task::spawn_blocking(move || {
            runtime
                .block_on(bridge.provider()?.catalog_sources())
                .map_err(|error| storage_error(&error))
        })
        .await
        .map_err(|_| BridgeError::new("storage_error", "来源读取任务失败"))??;
        records
            .into_iter()
            .find(|record| record.source_id == source_id)
            .ok_or_else(|| BridgeError::new("not_found", "目录来源不存在"))
    }

    pub(crate) async fn catalog_refresh(&self, source_id: &str) -> Result<Value, BridgeError> {
        let record = self.catalog_record(source_id).await?;
        let cached = record.throttled(now_ms());
        let record = if cached {
            record
        } else {
            let argument = record
                .config
                .source_argument()
                .map_err(|_| BridgeError::new("invalid_input", "目录来源配置无效"))?;
            let pending = self
                .updates
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .children
                .clone();
            {
                let mut children = pending
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                children.retain_mut(|child| !matches!(child.try_wait(), Ok(Some(_))));
                if children.len() >= 4 {
                    return Err(BridgeError::new(
                        "conflict",
                        "仍有来源查询子进程未确认退出，不再创建新查询",
                    ));
                }
            }
            let result = cli_process::run_update(
                &self.cli,
                &self.home,
                &["catalog-list".into(), argument.clone()],
                &argument,
                record.config.anonymous(),
                pending,
            )
            .await
            .and_then(|value| {
                let items: Vec<hub_plugins::catalog::CatalogCandidate> =
                    serde_json::from_value(value).map_err(|_| {
                        BridgeError::new("invalid_response", "目录CLI未返回合法候选清单")
                    })?;
                hub_plugins::catalog::validate_candidates(&items).map_err(|_| {
                    BridgeError::new("invalid_response", "目录候选超过预算或身份无效")
                })?;
                Ok(items)
            });
            let result = result.map_err(|error| match error.code.as_str() {
                "timeout" => CatalogFailure::Timeout,
                "invalid_response" => CatalogFailure::InvalidResponse,
                "rate_limited" => CatalogFailure::RateLimited,
                "permission" => CatalogFailure::Permission,
                _ => CatalogFailure::SourceUnavailable,
            });
            let bridge = self.clone();
            let runtime = tokio::runtime::Handle::current();
            tokio::task::spawn_blocking(move || {
                runtime
                    .block_on(bridge.provider()?.commit_catalog_refresh(
                        &record.source_id,
                        &record.revision,
                        result,
                        now_ms(),
                    ))
                    .map_err(|error| {
                        if error == "目录来源修订冲突" {
                            BridgeError::new("conflict", "来源或观察已改变，丢弃旧检查结果")
                        } else {
                            storage_error(&error)
                        }
                    })
            })
            .await
            .map_err(|_| BridgeError::new("storage_error", "目录观察持久化任务失败"))??
        };
        self.catalog_summary().await;
        let output = json!({"kind":"catalog-refreshed","sourceId":record.source_id,"revision":record.revision,
            "status":record.status,"observationId":record.observation_id,"attemptedAtMs":record.attempted_at_ms,"observedAtMs":record.observed_at_ms,
            "stale":record.stale(now_ms()),"cached":cached,"error":record.error,"itemCount":record.items.len()});
        // 来源失败是查询的明确错误状态，仍成功持久了观察；不伪称目录为空或已最新。
        self.session.notify("catalog.refreshed", output.clone());
        Ok(output)
    }

    pub(crate) async fn catalog_preference(
        &self,
        tool: String,
        preference: DirectoryPreferencePatch,
    ) -> Result<Value, BridgeError> {
        let bridge = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let saved_tool = tool.clone();
        tokio::task::spawn_blocking(move || {
            runtime
                .block_on(
                    bridge
                        .provider()?
                        .set_catalog_preference(&saved_tool, preference),
                )
                .map_err(|error| storage_error(&error))
        })
        .await
        .map_err(|_| BridgeError::new("storage_error", "目录偏好保存任务失败"))??;
        Ok(json!({"kind":"catalog-preferences-updated","toolId":tool}))
    }

    pub(crate) async fn install_catalog(
        &self,
        source_id: &str,
        observation: &str,
        tool: &str,
        version: &str,
    ) -> Result<Value, BridgeError> {
        let record = self.catalog_record(source_id).await?;
        if record.stale(now_ms()) || record.observation_id.as_deref() != Some(observation) {
            return Err(BridgeError::new(
                "conflict",
                "来源观察已过期、失败或改变，请显式刷新后重选候选",
            ));
        }
        let candidate = record
            .items
            .iter()
            .find(|item| item.tool_id == tool && item.version == version)
            .ok_or_else(|| BridgeError::new("not_found", "所选版本不是该来源观察的候选"))?;
        if !candidate.platforms.is_empty()
            && !candidate.platforms.iter().any(|value| value == platform())
        {
            return Err(BridgeError::new("unavailable", "候选清单不支持当前平台"));
        }
        let argument = record
            .config
            .source_argument()
            .map_err(|_| BridgeError::new("invalid_input", "来源配置无效"))?;
        let result = cli_process::run(
            &self.cli,
            &self.home,
            &[
                "catalog-install".into(),
                argument.clone(),
                tool.into(),
                version.into(),
            ],
            None,
            record.config.anonymous(),
        )
        .await?;
        if result["id"] != tool || result["version"] != version {
            return Err(BridgeError::new(
                "invalid_response",
                "目录安装回执与指定身份不一致，请重查已装目录",
            ));
        }
        let source = match record.config {
            CatalogSourceConfig::Local { location } => InstallSource::Local { path: location },
            CatalogSourceConfig::Github {
                location,
                reference,
                auth_mode,
            } => InstallSource::Github {
                url: location,
                revision: reference,
                auth_mode,
            },
        };
        self.save_source(tool, &source, argument).await?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn catalog_native_strict_contract_persistence_and_snapshot_remain_offline() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("catalog-native-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("data")).unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let capture = events.clone();
        let bridge = DesktopBridge::new(
            root.clone(),
            root.join("must-not-launch.exe"),
            Arc::new(move |event| capture.lock().unwrap().push(event)),
        );
        for request in [
            json!({"type":"catalog.get","path":"C:/"}),
            json!({"type":"catalog.source.add","operationId":uuid::Uuid::new_v4(),"source":{"kind":"github","location":"https://user:secret@github.com/a/b"}}),
            json!({"type":"catalog.source.add","operationId":uuid::Uuid::new_v4(),"source":{"kind":"github","location":"https://github.com/a/b","apiBase":"http://127.0.0.1"}}),
            json!({"type":"catalog.refresh","operationId":uuid::Uuid::new_v4(),"sourceId":"not-a-uuid"}),
            json!({"type":"catalog.set-preferences","operationId":uuid::Uuid::new_v4(),"toolId":"com.example.test","preference":{"order":null}}),
            json!({"type":"tool.install","operationId":uuid::Uuid::new_v4(),"source":{"kind":"catalog","toolId":"com.example.test"}}),
        ] {
            assert_eq!(
                bridge.execute_request(request).await.unwrap_err().code,
                "invalid_input"
            );
        }
        assert!(events.lock().unwrap().is_empty());
        let operation = uuid::Uuid::new_v4().to_string();
        let accepted=bridge.execute_request(json!({"type":"catalog.source.add","operationId":operation,"source":{"kind":"github","location":"https://github.com/example/catalog.git","ref":"main","authMode":"anonymous"}})).await.unwrap();
        assert_eq!(accepted["kind"], "accepted");
        bridge.drain().await.unwrap();
        let view = bridge
            .execute_request(json!({"type":"catalog.get"}))
            .await
            .unwrap();
        assert_eq!(view["sources"].as_array().unwrap().len(), 1);
        assert_eq!(
            view["sources"][0]["config"]["location"],
            "https://github.com/example/catalog"
        );
        assert_eq!(view["sources"][0]["status"], "not-refreshed");
        assert!(view["items"].as_array().unwrap().is_empty());
        assert!(!root.join("releases").exists());
        assert!(!root.join("run/endpoint.json").exists());
        let snapshot = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
        assert_eq!(snapshot["status"], "offline");
        assert_eq!(snapshot["settings"]["catalog"]["sourceCount"], 1);
        assert!(
            snapshot["settings"]["capabilities"]
                .as_array()
                .unwrap()
                .contains(&json!("catalog.refresh"))
        );
        assert!(
            !snapshot["settings"]["capabilities"]
                .as_array()
                .unwrap()
                .contains(&json!("ui.mount"))
        );
        assert_eq!(snapshot["settings"]["customUi"]["enabled"], false);
        let same = DesktopBridge::new(
            root.clone(),
            root.join("must-not-launch.exe"),
            Arc::new(|_| {}),
        );
        assert_eq!(
            same.catalog_get().await.unwrap()["sources"],
            view["sources"]
        );
        assert_eq!(
            events
                .lock()
                .unwrap()
                .iter()
                .filter(|event| event.kind == "snapshot.changed")
                .count(),
            1
        );
    }
}

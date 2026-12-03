//! 桌面目录偏好：可信主页面增量写入，`DataProvider` 决定完整显示顺序。
use crate::{BridgeError, DesktopBridge};
use hub_plugins::data_local::{DirectoryPreferencePatch, SqliteDataProvider};
use serde_json::{Value, json};

impl DesktopBridge {
    pub(crate) async fn directory(
        &self,
        patch: Option<(String, DirectoryPreferencePatch)>,
    ) -> Result<Value, BridgeError> {
        if let Some((tool_id, patch)) = &patch {
            crate::validate_id(tool_id)?;
            patch
                .validate()
                .map_err(|message| BridgeError::new("invalid_input", &message))?;
        }
        let home = self.home.clone();
        let runtime = tokio::runtime::Handle::current();
        if let Some((tool_id, patch)) = patch {
            let fence = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                self.transactions.clone().write_owned(),
            )
            .await
            .map_err(|_| BridgeError::new("conflict", "目录事务尚未完成"))?;
            self.check_closing()?;
            let session = self.session.clone();
            let storage = self.storage.clone();
            // IPC 被撤销也不释放真实持久化/退出屏障；任务自行完成后失效一次。
            tokio::task::spawn_blocking(move || {
                let provider = SqliteDataProvider::open(home.join("data/hub.sqlite3"))
                    .map_err(|_| BridgeError::new("storage_error", "目录数据库不可读"))?;
                runtime.block_on(async {
                    let in_releases = provider
                        .current_version(&tool_id)
                        .await
                        .map_err(|_| BridgeError::new("storage_error", "目录查询失败"))?
                        .is_some();
                    let repo = hub_plugins::tool_layout::repo_dir(&home, &tool_id);
                    let in_repos = !hub_plugins::tool_layout::is_reparse_or_symlink(&repo)
                        && repo.join("hub.tool.toml").is_file();
                    if !in_releases && !in_repos {
                        return Err(BridgeError::new(
                            "not_found",
                            "工具不是当前已安装或托管开发的目录成员",
                        ));
                    }
                    let items = provider
                        .set_known_tool_directory_preference(&tool_id, patch)
                        .await
                        .map_err(|_| {
                            BridgeError::new("storage_error", "目录偏好保存失败，未写入部分更新")
                        })?;
                    drop(fence);
                    storage.invalidate();
                    session.changed();
                    Ok(json!({"kind":"directory-updated","toolId":tool_id,"items":items}))
                })
            })
            .await
            .map_err(|_| BridgeError::new("storage_error", "目录持久化任务失败"))?
        } else {
            let fence = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                self.transactions.clone().read_owned(),
            )
            .await
            .map_err(|_| BridgeError::new("conflict", "目录事务尚未完成"))?;
            tokio::task::spawn_blocking(move || {
                let _fence = fence;
                let provider = SqliteDataProvider::open(home.join("data/hub.sqlite3"))
                    .map_err(|_| BridgeError::new("storage_error", "目录数据库不可读"))?;
                let items = runtime
                    .block_on(provider.directory_view())
                    .map_err(|_| BridgeError::new("storage_error", "目录查询失败"))?;
                Ok(json!({"kind":"directory","items":items}))
            })
            .await
            .map_err(|_| BridgeError::new("storage_error", "目录读取任务失败"))?
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn native_directory_is_strict_persistent_and_does_not_start_daemon() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("native-directory-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("data")).unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let captured = events.clone();
        let bridge = DesktopBridge::new(
            root.clone(),
            root.join("must-not-execute.exe"),
            Arc::new(move |event| captured.lock().unwrap().push(event)),
        );
        bridge
            .provider()
            .unwrap()
            .record_install("tool.a", "1.0.0", None, true)
            .await
            .unwrap();
        let initial = bridge
            .execute_request(json!({"type":"directory.get"}))
            .await
            .unwrap();
        assert_eq!(
            initial["items"][0]["preference"],
            json!({"pinned":false,"order":0,"visible":true})
        );
        for request in [
            json!({"type":"directory.set-preferences","toolId":"tool.a"}),
            json!({"type":"directory.set-preferences","toolId":"tool.a","visible":null}),
            json!({"type":"directory.set-preferences","toolId":"tool.a","order":1_000_001}),
            json!({"type":"directory.set-preferences","toolId":"tool.a","visible":true,"token":"x"}),
            json!({"type":"directory.set-preferences","toolId":"../escape","visible":true}),
        ] {
            assert_eq!(
                bridge.execute_request(request).await.unwrap_err().code,
                "invalid_input"
            );
        }
        assert_eq!(
            bridge
                .execute_request(
                    json!({"type":"directory.set-preferences","toolId":"missing","visible":true})
                )
                .await
                .unwrap_err()
                .code,
            "not_found"
        );
        assert!(events.lock().unwrap().is_empty());
        let saved = bridge.execute_request(json!({"type":"directory.set-preferences","toolId":"tool.a","pinned":true,"visible":false})).await.unwrap();
        assert_eq!(saved["kind"], "directory-updated");
        assert_eq!(events.lock().unwrap().len(), 1);
        assert_eq!(events.lock().unwrap()[0].kind, "snapshot.changed");
        let reopened = DesktopBridge::new(root.clone(), root.join("unused.exe"), Arc::new(|_| {}));
        let view = reopened
            .execute_request(json!({"type":"directory.get"}))
            .await
            .unwrap();
        assert_eq!(view["items"], saved["items"]);
        assert!(!root.join("run/endpoint.json").exists());
        assert!(bridge.daemon.lock().await.is_none());
        // 真正退出屏障生效后不得再写偏好；已有偏好保持。
        bridge.prepare_exit(false).await.unwrap();
        assert_eq!(
            bridge
                .execute_request(
                    json!({"type":"directory.set-preferences","toolId":"tool.a","visible":true})
                )
                .await
                .unwrap_err()
                .code,
            "conflict"
        );
        assert_eq!(
            reopened
                .execute_request(json!({"type":"directory.get"}))
                .await
                .unwrap()["items"],
            view["items"]
        );
    }
}

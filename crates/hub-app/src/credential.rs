//! 只由主界面显式调用的系统凭据操作；secret不进入快照、事件或台账。
use crate::{BridgeError, DesktopBridge, InstallSource};
use hub_plugins::{credentials::CredentialScope, source_github::GithubAuthMode};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(transparent)]
pub struct SecretToken(String);
impl std::fmt::Debug for SecretToken {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}
fn scope(repository: String) -> Result<CredentialScope, BridgeError> {
    let repository = InstallSource::Github {
        url: repository,
        revision: None,
        auth_mode: GithubAuthMode::Auto,
    }
    .github_source()?;
    let repository = repository
        .strip_prefix("https://github.com/")
        .ok_or_else(|| BridgeError::new("invalid_input", "GitHub仓库地址无效"))?;
    Ok(CredentialScope {
        service: "com.hub.github".into(),
        account: format!("https://api.github.com/repos/{repository}"),
    })
}
fn storage_error() -> BridgeError {
    BridgeError::new(
        "storage_error",
        "系统凭据操作未能确认，请检查安全存储权限后显式重新查询；不会回显凭据",
    )
}

pub(crate) enum CredentialAction {
    Status,
    Save(SecretToken),
    Remove,
}
impl DesktopBridge {
    pub(crate) async fn credential(
        &self,
        repository: String,
        action: CredentialAction,
    ) -> Result<Value, BridgeError> {
        let scope = scope(repository)?;
        if let CredentialAction::Save(token) = &action {
            if token.0.is_empty()
                || token.0.len() > 16_384
                || !token.0.bytes().all(|byte| byte.is_ascii_graphic())
            {
                return Err(BridgeError::new(
                    "invalid_input",
                    "GitHub token须为1..16384字节且不含空白或控制字符",
                ));
            }
        }
        // 使用同一退出写屏障；Future取消后真实OS调用结束之前也不能允许退出。
        let transaction = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            self.transactions.clone().write_owned(),
        )
        .await
        .map_err(|_| BridgeError::new("conflict", "事务尚未完成，请稍后操作凭据"))?;
        self.check_closing()?;
        let provider = self.credential_store.clone();
        let budget = std::time::Duration::from_secs(30);
        #[cfg(test)]
        let budget = self.system_operation_budget.unwrap_or(budget);
        let task = tokio::task::spawn_blocking(move || {
            let _transaction = transaction;
            match &action {
                CredentialAction::Status => {}
                CredentialAction::Save(token) => provider
                    .save(&scope, &token.0)
                    .map_err(|_| storage_error())?,
                CredentialAction::Remove => provider.remove(&scope).map_err(|_| storage_error())?,
            }
            let actual = provider.load(&scope).map_err(|_| storage_error())?;
            if match &action {
                CredentialAction::Status => false,
                CredentialAction::Save(token) => actual.as_deref() != Some(token.0.as_str()),
                CredentialAction::Remove => actual.is_some(),
            } {
                return Err(storage_error());
            }
            let present = actual.is_some();
            Ok(json!({"kind":"credential-status","present":present}))
        });
        tokio::time::timeout(budget, task)
            .await
            .map_err(|_| {
                BridgeError::new(
                    "timeout",
                    "系统凭据操作超时，结果尚未确定；不自动重试，完成前仍保留退出写屏障",
                )
            })?
            .map_err(|_| storage_error())?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_plugins::credentials::CredentialStore;
    use std::{
        path::PathBuf,
        sync::{
            Arc, Mutex,
            atomic::{AtomicUsize, Ordering},
        },
    };
    #[derive(Default)]
    struct Memory {
        values: Mutex<std::collections::HashMap<String, String>>,
        reads: AtomicUsize,
    }
    impl CredentialStore for Memory {
        fn load(&self, scope: &CredentialScope) -> Result<Option<String>, String> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            Ok(self.values.lock().unwrap().get(&scope.account).cloned())
        }
        fn save(&self, scope: &CredentialScope, token: &str) -> Result<(), String> {
            self.values
                .lock()
                .unwrap()
                .insert(scope.account.clone(), token.into());
            Ok(())
        }
        fn remove(&self, scope: &CredentialScope) -> Result<(), String> {
            self.values.lock().unwrap().remove(&scope.account);
            Ok(())
        }
    }
    #[tokio::test]
    async fn explicit_secret_operations_are_scoped_redacted_and_snapshot_never_reads_system() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("plan08-credential-{}", uuid::Uuid::new_v4()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let observed = events.clone();
        let mut bridge = DesktopBridge::new(
            root.clone(),
            root.join("unused.exe"),
            Arc::new(move |event| observed.lock().unwrap().push(event)),
        );
        let store = Arc::new(Memory::default());
        bridge.credential_store = store.clone();
        bridge.snapshot().await.unwrap();
        assert_eq!(store.reads.load(Ordering::SeqCst), 0);
        let save = json!({"type":"credential.save","repository":"https://github.com/owner/repo.git","token":"test-secret-never-echo"});
        let parsed: crate::Operation = serde_json::from_value(save.clone()).unwrap();
        assert!(!format!("{parsed:?}").contains("test-secret"));
        let receipt = bridge.execute_request(save).await.unwrap();
        assert_eq!(receipt, json!({"kind":"credential-status","present":true}));
        assert_eq!(
            store.values.lock().unwrap()["https://api.github.com/repos/owner/repo"],
            "test-secret-never-echo"
        );
        assert_eq!(bridge.execute_request(json!({"type":"credential.status","repository":"https://github.com/owner/other"})).await.unwrap()["present"], false);
        assert_eq!(
            bridge
                .execute_request(
                    json!({"type":"credential.remove","repository":"https://github.com/owner/repo"})
                )
                .await
                .unwrap()["present"],
            false
        );
        assert!(events.lock().unwrap().is_empty());
        assert_eq!(bridge.session.snapshot().3.len(), 0);
        assert!(!root.join("data/hub.sqlite3").exists());
        assert!(!root.join("config.toml").exists());
        for request in [
            json!({"type":"credential.save","repository":"https://github.com/owner/repo","token":"bad\nsecret"}),
            json!({"type":"credential.save","repository":"https://github.com/owner/repo","token":"x".repeat(16_385)}),
            json!({"type":"credential.save","repository":"https://user:secret@github.com/owner/repo","token":"x"}),
            json!({"type":"credential.status","repository":"https://github.com/owner/repo","token":"unexpected"}),
            json!({"type":"credential.status","repository":"https://evil.example/owner/repo"}),
            json!({"type":"credential.status","repository":"https://github.com/owner/repo/../other"}),
            json!({"type":"credential.status","repository":"https://github.com/owner/%72epo"}),
        ] {
            assert_eq!(
                bridge.execute_request(request).await.unwrap_err().code,
                "invalid_input"
            );
        }
    }
    #[tokio::test]
    async fn provider_failure_never_exposes_raw_secret_diagnostics() {
        struct Broken;
        impl CredentialStore for Broken {
            fn load(&self, _: &CredentialScope) -> Result<Option<String>, String> {
                Err("raw secret=PRIVATE".into())
            }
            fn save(&self, _: &CredentialScope, _: &str) -> Result<(), String> {
                Err("raw secret=PRIVATE".into())
            }
            fn remove(&self, _: &CredentialScope) -> Result<(), String> {
                Err("raw secret=PRIVATE".into())
            }
        }
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("plan08-credential-fail-{}", uuid::Uuid::new_v4()));
        let mut bridge =
            DesktopBridge::new(root.clone(), root.join("unused.exe"), Arc::new(|_| {}));
        bridge.credential_store = Arc::new(Broken);
        for kind in ["credential.status", "credential.remove", "credential.save"] {
            let mut request = json!({"type":kind,"repository":"https://github.com/owner/repo"});
            if kind.ends_with("save") {
                request["token"] = json!("PRIVATE");
            }
            let error = bridge.execute_request(request).await.unwrap_err();
            assert_eq!(error.code, "storage_error");
            assert!(!serde_json::to_string(&error).unwrap().contains("PRIVATE"));
        }
    }

    #[tokio::test]
    async fn legacy_source_defaults_to_auto_and_anonymous_mode_is_persisted_without_secret() {
        let legacy: InstallSource = serde_json::from_value(
            json!({"kind":"github","url":"https://github.com/owner/repo","revision":null}),
        )
        .unwrap();
        assert!(matches!(
            legacy,
            InstallSource::Github {
                auth_mode: GithubAuthMode::Auto,
                ..
            }
        ));
        assert!(serde_json::from_value::<InstallSource>(json!({"kind":"github","url":"https://github.com/owner/repo","authMode":"arbitrary"})).is_err());
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("plan08-source-mode-{}", uuid::Uuid::new_v4()));
        let bridge = DesktopBridge::new(root.clone(), root.join("unused.exe"), Arc::new(|_| {}));
        std::fs::create_dir_all(root.join("data")).unwrap();
        let anonymous: InstallSource = serde_json::from_value(
            json!({"kind":"github","url":"https://github.com/owner/repo","authMode":"anonymous"}),
        )
        .unwrap();
        bridge
            .save_source(
                "com.example.source",
                &anonymous,
                "https://github.com/owner/repo".into(),
            )
            .await
            .unwrap();
        let saved = bridge.source("com.example.source").await.unwrap();
        assert_eq!(saved["authMode"], "anonymous");
        assert!(saved.get("token").is_none());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn os_timeout_is_bounded_but_cannot_release_the_real_operation_exit_fence() {
        struct Delayed {
            entered: tokio::sync::Notify,
            release: (Mutex<bool>, std::sync::Condvar),
        }
        impl CredentialStore for Delayed {
            fn load(&self, _: &CredentialScope) -> Result<Option<String>, String> {
                self.entered.notify_one();
                let guard = self.release.0.lock().unwrap();
                let (released, _) = self
                    .release
                    .1
                    .wait_timeout_while(guard, std::time::Duration::from_secs(3), |value| !*value)
                    .unwrap();
                assert!(*released, "controlled OS provider release timed out");
                Ok(None)
            }
            fn save(&self, _: &CredentialScope, _: &str) -> Result<(), String> {
                panic!("not a save test");
            }
            fn remove(&self, _: &CredentialScope) -> Result<(), String> {
                panic!("not a remove test");
            }
        }
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("plan08-os-budget-{}", uuid::Uuid::new_v4()));
        let mut bridge =
            DesktopBridge::new(root.clone(), root.join("unused.exe"), Arc::new(|_| {}));
        let provider = Arc::new(Delayed {
            entered: tokio::sync::Notify::new(),
            release: (Mutex::new(false), std::sync::Condvar::new()),
        });
        bridge.credential_store = provider.clone();
        bridge.system_operation_budget = Some(std::time::Duration::from_millis(100));
        let worker = bridge.clone();
        let request = tokio::spawn(async move {
            worker.execute_request(json!({"type":"credential.status","repository":"https://github.com/owner/repo"})).await
        });
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            provider.entered.notified(),
        )
        .await
        .unwrap();
        assert_eq!(request.await.unwrap().unwrap_err().code, "timeout");
        assert!(bridge.transactions.try_read().is_err());
        *provider.release.0.lock().unwrap() = true;
        provider.release.1.notify_one();
        let _released = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            bridge.transactions.read(),
        )
        .await
        .unwrap();
    }
}

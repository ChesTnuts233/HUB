//! 可信主页面语言设置；真实写任务持有退出屏障。
use crate::{BridgeError, DesktopBridge, desktop_language};
use serde_json::{Value, json};

impl DesktopBridge {
    pub(crate) async fn set_language(&self, value: &str) -> Result<Value, BridgeError> {
        let language = desktop_language::Language::parse(value)
            .ok_or_else(|| BridgeError::new("invalid_input", "language只能是zh或en"))?;
        let fence = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            self.transactions.clone().write_owned(),
        )
        .await
        .map_err(|_| BridgeError::new("conflict", "持久事务尚未完成"))?;
        self.check_closing()?;
        let home = self.home.clone();
        let session = self.session.clone();
        tokio::task::spawn_blocking(move || {
            let _fence = fence;
            desktop_language::save(&home, language)
                .map_err(|_| BridgeError::new("storage_error", "语言保存失败，原选择未被截断"))?;
            session.notify(
                "settings.language-changed",
                json!({"language":language.key()}),
            );
            session.changed();
            Ok(json!({"kind":"language-updated","language":language.key(),"restartRequired":false}))
        })
        .await
        .map_err(|_| BridgeError::new("storage_error", "语言持久化任务异常，需重读状态"))?
    }
    pub(crate) fn language_settings(&self) -> Value {
        match desktop_language::read(&self.home) {
            Ok(language) => json!({"language":language.key(),"languageError":null}),
            Err(_) => {
                json!({"language":null,"languageError":{"code":"storage_error","message":"桌面语言不可读，托盘暂用中文"}})
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn language_operation_is_native_persistent_strict_and_obeys_exit_fence() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("native-language-{}", uuid::Uuid::new_v4()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let captured = events.clone();
        let bridge = DesktopBridge::new(
            root.clone(),
            root.join("must-not-start.exe"),
            Arc::new(move |event| captured.lock().unwrap().push(event)),
        );
        for request in [
            json!({"type":"settings.set-language","language":"en-US"}),
            json!({"type":"settings.set-language","language":null}),
            json!({"type":"settings.set-language","language":"en","path":"x"}),
        ] {
            assert_eq!(
                bridge.execute_request(request).await.unwrap_err().code,
                "invalid_input"
            );
        }
        assert!(!root.exists());
        let receipt = bridge
            .execute_request(json!({"type":"settings.set-language","language":"en"}))
            .await
            .unwrap();
        assert_eq!(
            receipt,
            json!({"kind":"language-updated","language":"en","restartRequired":false})
        );
        let reopened = DesktopBridge::new(
            root.clone(),
            root.join("must-not-start.exe"),
            Arc::new(|_| {}),
        );
        assert_eq!(reopened.language_settings()["language"], "en");
        let snapshot = serde_json::to_value(reopened.snapshot().await.unwrap()).unwrap();
        assert_eq!(snapshot["settings"]["language"], "en");
        assert!(
            snapshot["settings"]["capabilities"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value == "settings.set-language")
        );
        {
            let events = events.lock().unwrap();
            assert_eq!(events.len(), 2);
            assert_eq!(events[0].kind, "settings.language-changed");
            assert_eq!(events[1].kind, "snapshot.changed");
        }
        std::fs::write(root.join(".desktop-language.lock"), "other").unwrap();
        assert_eq!(
            bridge
                .execute_request(json!({"type":"settings.set-language","language":"zh"}))
                .await
                .unwrap_err()
                .code,
            "storage_error"
        );
        assert_eq!(events.lock().unwrap().len(), 2);
        assert_eq!(reopened.language_settings()["language"], "en");
        assert!(!root.join("run/endpoint.json").exists());
        assert!(bridge.daemon.lock().await.is_none());
        bridge.prepare_exit(false).await.unwrap();
        assert_eq!(
            bridge
                .execute_request(json!({"type":"settings.set-language","language":"zh"}))
                .await
                .unwrap_err()
                .code,
            "conflict"
        );
    }
}

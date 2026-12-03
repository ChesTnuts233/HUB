//! GitHub 凭据接口与系统安全存储；不自动把 token 写入磁盘。
use std::sync::Arc;

/// 按 API 地址和仓库命名空间隔离的凭据标识，不包含 secret。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialScope {
    pub service: String,
    pub account: String,
}

/// 可注入的安全凭据后端。生产使用系统实现，测试使用内存替身。
pub trait CredentialStore: Send + Sync {
    /// # Errors
    /// 系统存储不可用或拒绝访问时返回不含 secret 的错误。
    fn load(&self, scope: &CredentialScope) -> Result<Option<String>, String>;
    /// # Errors
    /// token 格式无效或系统写入失败时返回错误。
    fn save(&self, scope: &CredentialScope, token: &str) -> Result<(), String>;
    /// # Errors
    /// 系统拒绝删除时返回错误；不存在视为成功。
    fn remove(&self, scope: &CredentialScope) -> Result<(), String>;
}

/// Windows Credential Manager / macOS Keychain 的安全适配。
pub struct SystemCredentialStore;

#[cfg(any(windows, target_os = "macos"))]
impl CredentialStore for SystemCredentialStore {
    fn load(&self, scope: &CredentialScope) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new(&scope.service, &scope.account)
            .map_err(|_| "无法创建系统凭据读取项".to_owned())?;
        match entry.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err("系统凭据读取失败；请检查凭据存储是否可用".into()),
        }
    }

    fn save(&self, scope: &CredentialScope, token: &str) -> Result<(), String> {
        validate_token(token)?;
        keyring::Entry::new(&scope.service, &scope.account)
            .and_then(|entry| entry.set_password(token))
            .map_err(|_| "系统凭据保存失败".into())
    }

    fn remove(&self, scope: &CredentialScope) -> Result<(), String> {
        let result = keyring::Entry::new(&scope.service, &scope.account)
            .and_then(|entry| entry.delete_credential());
        match result {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err("系统凭据删除失败".into()),
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
impl CredentialStore for SystemCredentialStore {
    fn load(&self, _: &CredentialScope) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn save(&self, _: &CredentialScope, _: &str) -> Result<(), String> {
        Err("当前平台没有配置系统凭据后端".into())
    }
    fn remove(&self, _: &CredentialScope) -> Result<(), String> {
        Err("当前平台没有配置系统凭据后端".into())
    }
}

struct EmptyStore;
impl CredentialStore for EmptyStore {
    fn load(&self, _: &CredentialScope) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn save(&self, _: &CredentialScope, _: &str) -> Result<(), String> {
        Err("此来源不使用系统凭据存储".into())
    }
    fn remove(&self, _: &CredentialScope) -> Result<(), String> {
        Err("此来源不使用系统凭据存储".into())
    }
}

pub(crate) fn default_store(secure_api: bool) -> Arc<dyn CredentialStore> {
    // 仅显式测试 feature 包含内存替身入口；正常构建没有 token 文件/环境替身。
    #[cfg(feature = "test-hooks")]
    if let Ok(token) = std::env::var("HUB_TEST_CREDENTIAL_TOKEN") {
        struct FixtureStore(String);
        impl CredentialStore for FixtureStore {
            fn load(&self, _: &CredentialScope) -> Result<Option<String>, String> {
                Ok((self.0 != "__none__").then(|| self.0.clone()))
            }
            fn save(&self, _: &CredentialScope, _: &str) -> Result<(), String> {
                Err("只读测试替身".into())
            }
            fn remove(&self, _: &CredentialScope) -> Result<(), String> {
                Err("只读测试替身".into())
            }
        }
        return Arc::new(FixtureStore(token));
    }
    if secure_api {
        Arc::new(SystemCredentialStore)
    } else {
        Arc::new(EmptyStore)
    }
}

/// 只检查格式，错误信息不包含 token。
pub(crate) fn validate_token(token: &str) -> Result<(), String> {
    if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("GitHub token 不能为空或包含空白/控制字符".into());
    }
    Ok(())
}

/// 明确的优先级：显式 > 环境 > 系统存储；不会自动保存任何来源的 token。
/// # Errors
/// token 格式无效或安全存储读取失败时返回不含 secret 的错误。
pub fn resolve_token(
    explicit: Option<&str>,
    environment: Option<&str>,
    store: &dyn CredentialStore,
    scope: &CredentialScope,
) -> Result<Option<String>, String> {
    let token = match explicit.or(environment.filter(|value| !value.is_empty())) {
        Some(token) => Some(token.to_owned()),
        None => store.load(scope)?,
    };
    if let Some(token) = &token {
        validate_token(token)?;
    }
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    };

    #[derive(Default)]
    struct MemoryStore {
        values: Mutex<std::collections::HashMap<String, String>>,
        reads: AtomicUsize,
    }
    impl CredentialStore for MemoryStore {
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

    #[test]
    fn injected_storage_priority_scope_and_no_automatic_save() {
        let store = MemoryStore::default();
        let scope = CredentialScope {
            service: "com.hub.github".into(),
            account: "https://api.github.com/repos/a/b".into(),
        };
        store.save(&scope, "stored-secret").unwrap();
        assert_eq!(
            resolve_token(Some("explicit"), Some("environment"), &store, &scope)
                .unwrap()
                .as_deref(),
            Some("explicit")
        );
        assert_eq!(
            resolve_token(None, Some("environment"), &store, &scope)
                .unwrap()
                .as_deref(),
            Some("environment")
        );
        assert_eq!(store.reads.load(Ordering::SeqCst), 0);
        assert_eq!(
            resolve_token(None, None, &store, &scope)
                .unwrap()
                .as_deref(),
            Some("stored-secret")
        );
        let other = CredentialScope {
            account: "https://api.github.com/repos/a/other".into(),
            ..scope.clone()
        };
        assert!(resolve_token(None, None, &store, &other).unwrap().is_none());
        assert!(
            !resolve_token(Some("bad\nsecret"), None, &store, &scope)
                .unwrap_err()
                .contains("secret")
        );
        store.remove(&scope).unwrap();
        assert!(resolve_token(None, None, &store, &scope).unwrap().is_none());
    }

    #[test]
    #[ignore = "只允许显式隔离 GitHub-hosted CI 账号执行，不在开发机运行"]
    #[cfg(any(windows, target_os = "macos"))]
    fn isolated_ci_system_credential_roundtrip() {
        struct Cleanup(CredentialScope);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = SystemCredentialStore.remove(&self.0);
            }
        }
        assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
        assert_eq!(
            std::env::var("RUNNER_ENVIRONMENT").as_deref(),
            Ok("github-hosted")
        );
        assert_eq!(
            std::env::var("HUB_CREDENTIAL_ROUNDTRIP").as_deref(),
            Ok("isolated-ci")
        );
        let home =
            std::path::PathBuf::from(std::env::var_os("HUB_HOME").expect("需要隔离 HUB_HOME"))
                .canonicalize()
                .unwrap();
        let target = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        assert!(home.starts_with(target));
        let scope = CredentialScope {
            service: format!("com.hub.ci.{}", uuid::Uuid::new_v4()),
            account: "owned-roundtrip".into(),
        };
        assert!(SystemCredentialStore.load(&scope).unwrap().is_none());
        let _cleanup = Cleanup(scope.clone());
        SystemCredentialStore
            .save(&scope, "ci-only-nonproduction-token")
            .unwrap();
        assert_eq!(
            SystemCredentialStore.load(&scope).unwrap().as_deref(),
            Some("ci-only-nonproduction-token")
        );
        SystemCredentialStore.remove(&scope).unwrap();
        assert!(SystemCredentialStore.load(&scope).unwrap().is_none());
    }
}

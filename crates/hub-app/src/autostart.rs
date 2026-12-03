//! 显式用户操作的开机项；快照不查询系统，测试只使用可替换provider。
use crate::{BridgeError, DesktopBridge};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) trait AutostartProvider: Send + Sync {
    fn read(&self, name: &str) -> Result<Option<String>, BridgeError>;
    fn write(&self, name: &str, value: Option<&str>) -> Result<(), BridgeError>;
}
pub(crate) struct NativeAutostart;

fn storage_error() -> BridgeError {
    BridgeError::new(
        "storage_error",
        "系统开机项读写失败，请检查权限后显式重新查询",
    )
}

/// 命名不作为权限凭证；修改仍核完整命令，碰撞也不覆盖他人项。
fn record_name(executable: &Path, home: &Path) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for part in [executable.as_os_str(), home.as_os_str()] {
        for byte in part.as_encoded_bytes().iter().copied().chain([0]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("com.hub.desktop.{hash:016x}")
}

// Windows引号/反斜杠规则；启动项不经过shell。
#[cfg(any(windows, test))]
fn windows_argument(value: &str) -> String {
    let mut result = String::from("\"");
    let mut slashes = 0;
    for character in value.chars() {
        if character == '\\' {
            slashes += 1;
            continue;
        }
        result.extend(std::iter::repeat_n(
            '\\',
            if character == '"' {
                slashes * 2 + 1
            } else {
                slashes
            },
        ));
        result.push(character);
        slashes = 0;
    }
    result.extend(std::iter::repeat_n('\\', slashes * 2));
    result.push('"');
    result
}

#[cfg(any(target_os = "macos", test))]
fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn payload(executable: &Path, home: &Path, name: &str) -> Result<String, BridgeError> {
    if !executable.is_absolute() || !home.is_absolute() {
        return Err(BridgeError::new(
            "invalid_input",
            "开机项仅接受本程序与数据目录的绝对路径",
        ));
    }
    let executable = executable
        .to_str()
        .ok_or_else(|| BridgeError::new("unavailable", "程序路径无法编码为系统开机项"))?;
    let home = home
        .to_str()
        .ok_or_else(|| BridgeError::new("unavailable", "数据路径无法编码为系统开机项"))?;
    if [executable, home]
        .iter()
        .any(|value| value.chars().any(char::is_control))
    {
        return Err(BridgeError::new(
            "invalid_input",
            "开机项路径不能包含控制字符",
        ));
    }
    #[cfg(windows)]
    {
        let _ = name;
        let command = format!(
            "{} --hub-home {}",
            windows_argument(executable),
            windows_argument(home)
        );
        if command.encode_utf16().count() > 260 {
            return Err(BridgeError::new(
                "invalid_input",
                "程序及数据路径超过Windows Run开机项260字符限制，未写入",
            ));
        }
        Ok(command)
    }
    #[cfg(target_os = "macos")]
    {
        Ok(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>{}</string><key>ProgramArguments</key><array><string>{}</string><string>--hub-home</string><string>{}</string></array><key>RunAtLoad</key><true/></dict></plist>\n",
            xml(name),
            xml(executable),
            xml(home)
        ))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (executable, home, name);
        Err(BridgeError::new("unavailable", "当前平台没有开机自启适配"))
    }
}

#[cfg(windows)]
impl AutostartProvider for NativeAutostart {
    fn read(&self, name: &str) -> Result<Option<String>, BridgeError> {
        use winreg::{
            RegKey,
            enums::{HKEY_CURRENT_USER, KEY_READ, REG_SZ},
            types::FromRegValue,
        };
        let key = match RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            KEY_READ,
        ) {
            Ok(key) => key,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(storage_error()),
        };
        match key.get_raw_value(name) {
            Ok(value) if value.vtype == REG_SZ && value.bytes.len() <= 65_536 => {
                String::from_reg_value(&value)
                    .map(Some)
                    .map_err(|_| storage_error())
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            _ => Err(storage_error()),
        }
    }
    fn write(&self, name: &str, value: Option<&str>) -> Result<(), BridgeError> {
        use winreg::{
            RegKey,
            enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE},
        };
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey_with_flags(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                KEY_READ | KEY_WRITE,
            )
            .map_err(|_| storage_error())?;
        let result = if let Some(value) = value {
            key.set_value(name, &value)
        } else {
            key.delete_value(name)
        };
        match result {
            Ok(()) => Ok(()),
            Err(error) if value.is_none() && error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(storage_error()),
        }
    }
}

#[cfg(target_os = "macos")]
fn agent_path(name: &str) -> Result<PathBuf, BridgeError> {
    let account = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(storage_error)?;
    let directory = account.join("Library/LaunchAgents");
    for path in [&account, &account.join("Library"), &directory] {
        if let Ok(metadata) = fs::symlink_metadata(path) {
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return Err(storage_error());
            }
        }
    }
    Ok(directory.join(format!("{name}.plist")))
}
#[cfg(target_os = "macos")]
impl AutostartProvider for NativeAutostart {
    fn read(&self, name: &str) -> Result<Option<String>, BridgeError> {
        let path = agent_path(name)?;
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Ok(metadata)
                if metadata.is_file()
                    && !metadata.file_type().is_symlink()
                    && metadata.len() <= 65_536 =>
            {
                fs::read_to_string(path)
                    .map(Some)
                    .map_err(|_| storage_error())
            }
            _ => Err(storage_error()),
        }
    }
    fn write(&self, name: &str, value: Option<&str>) -> Result<(), BridgeError> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let path = agent_path(name)?;
        if let Some(value) = value {
            let directory = path.parent().ok_or_else(storage_error)?;
            fs::create_dir_all(directory).map_err(|_| storage_error())?;
            let temporary = directory.join(format!(".{name}.{}.tmp", uuid::Uuid::new_v4()));
            let result = (|| {
                let mut output = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&temporary)?;
                output.write_all(value.as_bytes())?;
                output.sync_all()?;
                fs::rename(&temporary, &path)
            })();
            if result.is_err() {
                let _ = fs::remove_file(&temporary);
            }
            result.map_err(|_| storage_error())
        } else {
            match fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(_) => Err(storage_error()),
            }
        }
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
impl AutostartProvider for NativeAutostart {
    fn read(&self, _: &str) -> Result<Option<String>, BridgeError> {
        Err(BridgeError::new("unavailable", "当前平台没有开机自启适配"))
    }
    fn write(&self, _: &str, _: Option<&str>) -> Result<(), BridgeError> {
        Err(BridgeError::new("unavailable", "当前平台没有开机自启适配"))
    }
}

struct LockFile {
    path: PathBuf,
    file: Option<fs::File>,
}
impl Drop for LockFile {
    fn drop(&mut self) {
        // 包括provider异常路径，Windows也先关闭本次独占句柄再删除自己的锁。
        drop(self.file.take());
        let _ = fs::remove_file(&self.path);
    }
}
fn apply(
    provider: &dyn AutostartProvider,
    name: &str,
    expected: &str,
    enabled: Option<bool>,
) -> Result<(Value, bool), BridgeError> {
    let before = provider.read(name)?;
    if before.as_deref().is_some_and(|value| value != expected) {
        return Err(BridgeError::new(
            "permission",
            "同名开机项不属于当前程序与数据目录，未覆盖或删除",
        ));
    }
    let desired = enabled.map(|enabled| enabled.then_some(expected));
    let changed = desired.is_some_and(|value| value != before.as_deref());
    if let Some(desired) = desired.filter(|_| changed) {
        let result = provider.write(name, desired).and_then(|()| {
            if provider.read(name)?.as_deref() == desired {
                Ok(())
            } else {
                Err(storage_error())
            }
        });
        if let Err(error) = result {
            if provider
                .write(name, before.as_deref())
                .and_then(|()| provider.read(name))
                .is_ok_and(|value| value == before)
            {
                return Err(error);
            }
            return Err(BridgeError::new(
                "storage_error",
                "开机项保存失败，无法确认回滚；请显式重新查询系统状态",
            ));
        }
    }
    Ok((
        json!({"kind":"autostart-status","enabled":enabled.unwrap_or(before.is_some()),"available":true}),
        changed,
    ))
}

impl DesktopBridge {
    pub(crate) async fn autostart(&self, enabled: Option<bool>) -> Result<Value, BridgeError> {
        let transaction = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            self.transactions.clone().write_owned(),
        )
        .await
        .map_err(|_| BridgeError::new("conflict", "事务尚未完成，请稍后查询开机项"))?;
        self.check_closing()?;
        let home = self.home.clone();
        let provider = self.autostart_provider.clone();
        let session = self.session.clone();
        let budget = std::time::Duration::from_secs(10);
        #[cfg(test)]
        let budget = self.system_operation_budget.unwrap_or(budget);
        let task = tokio::task::spawn_blocking(move || {
            let executable = std::env::current_exe().map_err(|_| storage_error())?;
            let name = record_name(&executable, &home);
            let expected = payload(&executable, &home, &name)?;
            let desktop = home.join("desktop");
            fs::create_dir_all(&desktop).map_err(|_| storage_error())?;
            let path = desktop.join(".autostart.lock");
            let file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|_| BridgeError::new("conflict", "另一个开机项操作正在进行或锁不可写"))?;
            let lock = LockFile {
                path,
                file: Some(file),
            };
            let result = apply(provider.as_ref(), &name, &expected, enabled);
            drop(lock);
            drop(transaction);
            if result.as_ref().is_ok_and(|(_, changed)| *changed) {
                session.changed();
            }
            result.map(|(value, _)| value)
        });
        tokio::time::timeout(budget, task)
            .await
            .map_err(|_| {
                BridgeError::new(
                    "timeout",
                    "系统开机项操作超时，结果尚未确定；不自动重试，完成前仍保留退出写屏障",
                )
            })?
            .map_err(|_| storage_error())?
    }
}

/// 仅应用启动参数使用；不修改进程或用户环境。
/// # Errors
/// 未知、多余参数或相对目录被拒绝。
pub fn desktop_home(
    arguments: impl IntoIterator<Item = std::ffi::OsString>,
) -> Result<PathBuf, BridgeError> {
    let mut arguments = arguments.into_iter();
    let Some(first) = arguments.next() else {
        return Ok(hub_cli::home());
    };
    if first != "--hub-home" {
        return Err(BridgeError::new(
            "invalid_input",
            "桌面仅接受 --hub-home <绝对目录>",
        ));
    }
    let home = arguments
        .next()
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| BridgeError::new("invalid_input", "--hub-home 需要绝对目录"))?;
    if arguments.next().is_some() {
        return Err(BridgeError::new("invalid_input", "桌面启动参数多余"));
    }
    Ok(home)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    };
    #[derive(Default)]
    struct Memory {
        value: Mutex<Option<String>>,
        fail: AtomicUsize,
        reads: AtomicUsize,
    }
    impl AutostartProvider for Memory {
        fn read(&self, _: &str) -> Result<Option<String>, BridgeError> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            Ok(self.value.lock().unwrap().clone())
        }
        fn write(&self, _: &str, value: Option<&str>) -> Result<(), BridgeError> {
            *self.value.lock().unwrap() = value.map(str::to_owned);
            if self
                .fail
                .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |value| {
                    value.checked_sub(1)
                })
                .is_ok()
            {
                Err(storage_error())
            } else {
                Ok(())
            }
        }
    }
    #[test]
    fn verified_state_failure_rollback_and_foreign_entry_protection() {
        let provider = Memory::default();
        assert_eq!(
            apply(&provider, "key", "command", None).unwrap().0["enabled"],
            false
        );
        assert!(apply(&provider, "key", "command", Some(true)).unwrap().1);
        assert!(!apply(&provider, "key", "command", Some(true)).unwrap().1);
        provider.fail.store(1, Ordering::SeqCst);
        assert!(apply(&provider, "key", "command", Some(false)).is_err());
        assert_eq!(provider.read("key").unwrap().as_deref(), Some("command"));
        provider.fail.store(2, Ordering::SeqCst);
        assert!(
            apply(&provider, "key", "command", Some(false))
                .unwrap_err()
                .message
                .contains("无法确认回滚")
        );
        *provider.value.lock().unwrap() = Some("foreign".into());
        assert_eq!(
            apply(&provider, "key", "command", Some(false))
                .unwrap_err()
                .code,
            "permission"
        );
        assert_eq!(provider.read("key").unwrap().as_deref(), Some("foreign"));
    }
    #[test]
    fn paths_are_arguments_not_shell_and_home_is_explicit() {
        assert_eq!(
            windows_argument("C:\\中文 space\\"),
            "\"C:\\中文 space\\\\\""
        );
        assert_eq!(windows_argument("a\\\"b"), "\"a\\\\\\\"b\"");
        assert_eq!(xml("<&\"'>"), "&lt;&amp;&quot;&apos;&gt;");
        assert!(desktop_home(["--hub-home".into(), "relative".into()]).is_err());
        assert!(desktop_home(["--run".into()]).is_err());
        let path = std::env::current_dir().unwrap().join("target/中文 space");
        assert_eq!(
            desktop_home(["--hub-home".into(), path.clone().into_os_string()]).unwrap(),
            path
        );
    }
    #[tokio::test]
    async fn explicit_bridge_only_snapshot_never_reads_system() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("plan08-autostart-{}", uuid::Uuid::new_v4()));
        let mut bridge =
            DesktopBridge::new(root.clone(), root.join("unused.exe"), Arc::new(|_| {}));
        let provider = Arc::new(Memory::default());
        bridge.autostart_provider = provider.clone();
        bridge.snapshot().await.unwrap();
        assert_eq!(provider.reads.load(Ordering::SeqCst), 0);
        for request in [
            json!({"type":"autostart.set","enabled":"true"}),
            json!({"type":"autostart.set","enabled":true,"command":"bad"}),
            json!({"type":"autostart.get","path":"bad"}),
        ] {
            assert_eq!(
                bridge.execute_request(request).await.unwrap_err().code,
                "invalid_input"
            );
        }
        assert_eq!(
            bridge
                .execute_request(json!({"type":"autostart.set","enabled":true}))
                .await
                .unwrap()["enabled"],
            true
        );
        let entry = provider.value.lock().unwrap().clone().unwrap();
        assert!(entry.contains("--hub-home"));
        assert_eq!(
            bridge
                .execute_request(json!({"type":"autostart.get"}))
                .await
                .unwrap()["enabled"],
            true
        );
        assert_eq!(
            bridge
                .execute_request(json!({"type":"autostart.set","enabled":false}))
                .await
                .unwrap()["enabled"],
            false
        );
    }
}

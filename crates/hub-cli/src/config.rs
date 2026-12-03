//! 守护进程配置；SQLite 保存 desired，文件中的插件条目是本次进程的显式约束。
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::{collections::BTreeMap, fs, path::Path};

struct OwnedSettingsFile(std::path::PathBuf);
impl Drop for OwnedSettingsFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct DaemonConfig {
    /// 来源归档网络接收与解包的压缩字节上限；只能收紧既有CAS限额。
    pub source_archive_max_bytes: u64,
    pub idle_timeout_ms: u64,
    pub log_level: LogLevel,
    pub plugins: BTreeMap<String, bool>,
}
impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            source_archive_max_bytes: hub_cas::transfer::TransferLimits::default()
                .max_archive_bytes,
            idle_timeout_ms: 900_000,
            log_level: LogLevel::Info,
            plugins: BTreeMap::new(),
        }
    }
}
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Off,
}
impl LogLevel {
    #[must_use]
    pub fn permits(self, level: &str) -> bool {
        let rank = |level: &str| match level {
            "trace" => 0,
            "debug" => 1,
            "info" => 2,
            "warn" => 3,
            "error" => 4,
            _ => 5,
        };
        let threshold = match self {
            Self::Trace => 0,
            Self::Debug => 1,
            Self::Info => 2,
            Self::Warn => 3,
            Self::Error => 4,
            Self::Off => 5,
        };
        threshold < 5 && rank(level) < 5 && rank(level) >= threshold
    }
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Off => "off",
        }
    }
}
impl DaemonConfig {
    /// 桌面只允许修改日志级别和空闲超时；保留其余已有配置。
    /// 用独占写入锁与同目录原子替换，失败时不截断现有配置。
    /// # Errors
    /// 配置非法、并发修改、链接路径或持久化失败时拒绝写入。
    pub fn update_desktop(
        home: &Path,
        log_level: Option<LogLevel>,
        idle_timeout_ms: Option<u64>,
    ) -> Result<Self> {
        if log_level.is_none() && idle_timeout_ms.is_none() {
            bail!("至少需要一个可写设置字段");
        }
        if idle_timeout_ms.is_some_and(|value| !(1..=86_400_000).contains(&value)) {
            bail!("idleTimeoutMs 必须在 1..=86400000 毫秒之间");
        }
        fs::create_dir_all(home).context("设置目录不可写")?;
        let lock = home.join(".desktop-config.lock");
        let lock_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock)
            .context("配置正由另一次设置操作写入；请先确认该操作已完成")?;
        // Windows删除文件前必须先释放自己的句柄。
        let _lock_cleanup = OwnedSettingsFile(lock);
        drop(lock_file);
        let config_path = home.join("config.toml");
        let before = read_regular_config(&config_path)?;
        let mut config = Self::load(home)?;
        if let Some(level) = log_level {
            config.log_level = level;
        }
        if let Some(timeout) = idle_timeout_ms {
            config.idle_timeout_ms = timeout;
        }
        let encoded = toml::to_string_pretty(&config).context("配置序列化失败")?;
        let temporary = home.join(format!(".desktop-config-{}.tmp", uuid::Uuid::new_v4()));
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .context("无法创建本次设置暂存文件")?;
        let _temporary_cleanup = OwnedSettingsFile(temporary.clone());
        let written = output
            .write_all(encoded.as_bytes())
            .context("设置暂存写入失败")
            .and_then(|()| output.sync_all().context("设置暂存同步失败"));
        drop(output);
        written?;
        // 外部编辑器不遵守桌面锁；发现变化则拒绝覆盖。
        if read_regular_config(&config_path)? != before {
            bail!("配置在保存期间被外部修改，请重新读取");
        }
        fs::rename(&temporary, &config_path).context("设置原子替换失败；原配置未被截断")?;
        Ok(config)
    }
    /// 读取配置并校验范围。
    /// # Errors
    /// 读取、TOML 字段或取值无效时返回带字段的错误。
    pub fn load(home: &Path) -> Result<Self> {
        let path = home.join("config.toml");
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => {
                return Err(error).with_context(|| format!("读取 {} 失败", path.display()));
            }
        };
        let config: Self =
            toml::from_str(&text).with_context(|| format!("配置 {} 无效", path.display()))?;
        if !(1..=86_400_000).contains(&config.idle_timeout_ms) {
            bail!("config.toml idle_timeout_ms 必须在 1..=86400000 毫秒之间");
        }
        if config.source_archive_max_bytes == 0
            || config.source_archive_max_bytes
                > hub_cas::transfer::TransferLimits::default().max_archive_bytes
        {
            bail!("config.toml source_archive_max_bytes 必须在 1..=8657043456 字节之间");
        }
        if config.plugins.keys().any(|id| {
            id.is_empty()
                || !id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        }) {
            bail!("config.toml plugins 的键必须是插件 ID（ASCII 字母、数字、点、连字符）");
        }
        Ok(config)
    }
    #[must_use]
    pub fn effective(&self, id: &str, desired: bool) -> bool {
        self.plugins.get(id).copied().unwrap_or(desired)
    }
    /// 检查本次修改是否与配置约束冲突。
    /// # Errors
    /// 与显式配置冲突时拒绝修改。
    pub fn check_change(&self, id: &str, enabled: bool) -> Result<()> {
        if self.plugins.get(id).is_some_and(|value| *value != enabled) {
            bail!("插件 {id} 受 config.toml plugins 显式约束；修改配置并重启 hubd 后再试");
        }
        Ok(())
    }
}

fn read_regular_config(path: &Path) -> Result<Option<Vec<u8>>> {
    let info = match fs::symlink_metadata(path) {
        Ok(info) => info,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).context("设置元数据不可读"),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if info.file_attributes() & 0x400 != 0 {
            bail!("拒绝通过重解析点写入配置");
        }
    }
    if !info.is_file() || info.file_type().is_symlink() || info.len() > 64 * 1024 {
        bail!("配置必须是64KiB内的普通文件");
    }
    Ok(Some(fs::read(path).context("设置内容不可读")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn isolated_settings_root() -> std::path::PathBuf {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("plan08-settings-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        root
    }
    #[test]
    fn desktop_settings_preserve_constraints_and_survive_reopen() {
        let root = isolated_settings_root();
        fs::write(root.join("config.toml"),
            "source_archive_max_bytes=32\nidle_timeout_ms=999\nlog_level='warn'\n[plugins]\n'com.example.disabled'=false\n").unwrap();
        DaemonConfig::update_desktop(&root, Some(LogLevel::Debug), Some(1234)).unwrap();
        let stored = DaemonConfig::load(&root).unwrap();
        assert_eq!(stored.log_level.as_str(), "debug");
        assert_eq!(stored.idle_timeout_ms, 1234);
        assert_eq!(stored.source_archive_max_bytes, 32);
        assert_eq!(stored.plugins.get("com.example.disabled"), Some(&false));
        assert!(!root.join(".desktop-config.lock").exists());
    }
    #[test]
    fn desktop_settings_reject_invalid_locked_and_non_file_config_without_overwrite() {
        let root = isolated_settings_root();
        let path = root.join("config.toml");
        let original = b"log_level='warn'\n";
        fs::write(&path, original).unwrap();
        for timeout in [0, 86_400_001, u64::MAX] {
            assert!(DaemonConfig::update_desktop(&root, None, Some(timeout)).is_err());
            assert_eq!(fs::read(&path).unwrap(), original);
        }
        assert!(DaemonConfig::update_desktop(&root, None, None).is_err());
        fs::write(root.join(".desktop-config.lock"), "other writer").unwrap();
        assert!(DaemonConfig::update_desktop(&root, Some(LogLevel::Info), None).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        // 不删除别人的锁；另一个隔离现场验证坏配置不能被默认值覆盖。
        let bad = isolated_settings_root();
        fs::write(bad.join("config.toml"), "unknown_setting=1").unwrap();
        assert!(DaemonConfig::update_desktop(&bad, Some(LogLevel::Info), None).is_err());
        assert_eq!(
            fs::read_to_string(bad.join("config.toml")).unwrap(),
            "unknown_setting=1"
        );
        assert!(!bad.join(".desktop-config.lock").exists());
        let directory = isolated_settings_root();
        fs::create_dir(directory.join("config.toml")).unwrap();
        assert!(DaemonConfig::update_desktop(&directory, Some(LogLevel::Info), None).is_err());
        assert!(directory.join("config.toml").is_dir());
    }
    #[test]
    fn strict_fields_defaults_and_log_filter() {
        let defaults: DaemonConfig = toml::from_str("").unwrap();
        assert_eq!(defaults.idle_timeout_ms, 900_000);
        assert!(defaults.log_level.permits("info"));
        assert!(!defaults.log_level.permits("debug"));
        assert!(!LogLevel::Off.permits("error"));
        assert!(toml::from_str::<DaemonConfig>("idle_timeot_ms=1").is_err());
        assert!(toml::from_str::<DaemonConfig>("log_level='verbose'").is_err());
    }

    #[test]
    fn source_archive_limit_only_allows_positive_tightening() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("07-r1-config-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        for bytes in [
            0_u64,
            hub_cas::transfer::TransferLimits::default().max_archive_bytes + 1,
            u64::MAX,
        ] {
            fs::write(
                root.join("config.toml"),
                format!("source_archive_max_bytes={bytes}"),
            )
            .unwrap();
            assert!(DaemonConfig::load(&root).is_err());
        }
        fs::write(root.join("config.toml"), "source_archive_max_bytes=32").unwrap();
        assert_eq!(
            DaemonConfig::load(&root).unwrap().source_archive_max_bytes,
            32
        );
    }
}

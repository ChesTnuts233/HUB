//! 桌面语言的封闭持久值；不修改daemon配置，也不读取浏览器localStorage。
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// 与前端语言资源的两个合法键保持一致。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    /// 简体中文，未设置时的兼容默认值。
    #[default]
    Zh,
    /// 英文。
    En,
}
impl Language {
    /// 只接受公开合同中的精确键；不猜测任意系统locale。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "zh" => Some(Self::Zh),
            "en" => Some(Self::En),
            _ => None,
        }
    }
    /// 用于请求回执和快照的稳定键。
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Zh => "zh",
            Self::En => "en",
        }
    }
}

fn ordinary(metadata: &fs::Metadata, directory: bool) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !metadata.file_type().is_symlink()
        && if directory {
            metadata.is_dir()
        } else {
            metadata.is_file()
        }
}
fn raw(home: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(home) {
        Ok(metadata) if !ordinary(&metadata, true) => {
            return Err(io::Error::other("桌面语言home不是普通目录"));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    let path = home.join("desktop-language");
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !ordinary(&metadata, false) || metadata.len() > 3 {
        return Err(io::Error::other("桌面语言文件类型或大小无效"));
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(4).read_to_end(&mut bytes)?;
    if bytes.len() > 3 {
        return Err(io::Error::other("桌面语言文件超限"));
    }
    Ok(Some(bytes))
}
/// 未保存时返回中文；损坏文件返回错误，不把损坏当默认选择覆盖。
///
/// # Errors
/// 文件不可读、非普通文件或内容不是精确语言键时失败。
pub fn read(home: &Path) -> io::Result<Language> {
    match raw(home)?.as_deref() {
        None | Some(b"zh\n") => Ok(Language::Zh),
        Some(b"en\n") => Ok(Language::En),
        _ => Err(io::Error::other("桌面语言文件内容无效")),
    }
}
struct OwnedFile(PathBuf);
impl Drop for OwnedFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// 只写当前home中的专用语言文件，同目录暂存后原子替换。
/// 调用方必须把真实写入任务纳入IPC取消/退出屏障。
///
/// # Errors
/// 无效旧值、并发锁、路径类型变化或持久化失败时拒绝，原文件不截断。
pub fn save(home: &Path, language: Language) -> io::Result<()> {
    fs::create_dir_all(home)?;
    let before = raw(home)?;
    // 非法旧值需要用户先修复，不能静默抹掉未知格式。
    read(home)?;
    let lock = home.join(".desktop-language.lock");
    let guard = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock)?;
    let _lock = OwnedFile(lock);
    drop(guard);
    let temporary = home.join(format!(
        ".desktop-language-{}-{}.tmp",
        std::process::id(),
        TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let _temporary = OwnedFile(temporary.clone());
    let written = file
        .write_all(format!("{}\n", language.key()).as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    written?;
    if raw(home)? != before {
        return Err(io::Error::other("桌面语言在保存期间改变"));
    }
    fs::rename(temporary, home.join("desktop-language"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_is_strict_persistent_and_failed_saves_preserve_previous_value() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("desktop-language-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let home = root.join(format!(
            "case-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert_eq!(read(&home).unwrap(), Language::Zh);
        assert!(!home.exists(), "读取默认值不创建home");
        save(&home, Language::En).unwrap();
        assert_eq!(read(&home).unwrap(), Language::En);
        assert_eq!(fs::read(home.join("desktop-language")).unwrap(), b"en\n");
        fs::write(home.join(".desktop-language.lock"), b"other owner").unwrap();
        assert!(save(&home, Language::Zh).is_err());
        assert_eq!(read(&home).unwrap(), Language::En);
        assert_eq!(
            fs::read(home.join(".desktop-language.lock")).unwrap(),
            b"other owner"
        );
        // 只删除本测试创建的单文件锁，生产函数从不回收非自持锁。
        fs::remove_file(home.join(".desktop-language.lock")).unwrap();
        save(&home, Language::Zh).unwrap();
        assert_eq!(read(&home).unwrap(), Language::Zh);
        fs::write(home.join("desktop-language"), b"xx\n").unwrap();
        assert!(save(&home, Language::En).is_err());
        assert_eq!(fs::read(home.join("desktop-language")).unwrap(), b"xx\n");
        for invalid in ["", "en-US", "zh-CN", "ZH", " en", "en\n"] {
            assert_eq!(Language::parse(invalid), None);
        }
        assert_eq!(Language::parse("en"), Some(Language::En));
    }
}

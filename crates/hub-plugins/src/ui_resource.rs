//! 已安装UI包的有界资源读取；主壳注册protocol之前仍需真实WebView隔离验收。
#[cfg(windows)]
use std::fs::OpenOptions;
#[cfg(windows)]
use std::path::Component;
use std::path::Path;
#[cfg(not(target_os = "macos"))]
use std::{fs::File, io::Read};
#[cfg(target_os = "macos")]
#[path = "ui_resource_macos.rs"]
mod macos;
pub const RESOURCE_BYTES: usize = 2 * 1024 * 1024;
pub const RESOURCE_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'none'; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'; sandbox allow-scripts";
pub struct UiResource {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

/// 只解码一次；二次编码、编码分隔符、ADS、外部URL和空/穿越分量拒绝。
/// # Errors
/// 不符合包内资源相对路径时返回静态错误，不携带本机路径。
pub fn decode_path(raw: &str) -> Result<String, String> {
    if raw.is_empty() || raw.len() > 2048 {
        return Err("invalid UI resource path".into());
    }
    let mut bytes = Vec::with_capacity(raw.len());
    let mut source = raw.as_bytes().iter().copied();
    while let Some(byte) = source.next() {
        let byte = if byte == b'%' {
            let hi = source
                .next()
                .and_then(|value| (value as char).to_digit(16))
                .ok_or("invalid UI path encoding")?;
            let lo = source
                .next()
                .and_then(|value| (value as char).to_digit(16))
                .ok_or("invalid UI path encoding")?;
            let decoded = u8::try_from(hi * 16 + lo).map_err(|_| "invalid UI path encoding")?;
            if matches!(decoded, b'/' | b'\\' | b'%') {
                return Err("encoded UI separator or second encoding is forbidden".into());
            }
            decoded
        } else {
            byte
        };
        if byte.is_ascii_control() || matches!(byte, b'\\' | b':' | b'?' | b'#' | b'%') {
            return Err("invalid UI resource character".into());
        }
        bytes.push(byte);
    }
    let value = String::from_utf8(bytes).map_err(|_| "UI path is not UTF-8")?;
    let parts = value.split('/').collect::<Vec<_>>();
    if parts.len() > 16
        || parts.iter().any(|part| {
            part.is_empty()
                || matches!(*part, "." | "..")
                || part.ends_with(['.', ' '])
                || reserved_component(part)
        })
    {
        return Err("UI path traversal or ambiguous component".into());
    }
    Ok(value)
}
fn reserved_component(value: &str) -> bool {
    let base = value.split('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(base.as_str(), "con" | "prn" | "aux" | "nul")
        || (base.len() == 4
            && (base.starts_with("com") || base.starts_with("lpt"))
            && matches!(base.as_bytes()[3], b'1'..=b'9'))
}
#[cfg(not(target_os = "macos"))]
struct HeldFile {
    file: File,
    _parents: Vec<File>,
}
#[cfg(windows)]
fn checked_open(path: &Path, directory: bool) -> Result<File, String> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    let mut options = OpenOptions::new();
    options
        .read(true)
        .share_mode(1)
        .custom_flags(0x0020_0000 | if directory { 0x0200_0000 } else { 0 });
    let file = options
        .open(path)
        .map_err(|_| "UI package file cannot be opened safely")?;
    let info = file
        .metadata()
        .map_err(|_| "UI package metadata unavailable")?;
    if info.file_attributes() & 0x400 != 0
        || (directory && !info.is_dir())
        || (!directory && !info.is_file())
    {
        return Err("UI symbolic link/reparse or file type denied".into());
    }
    Ok(file)
}
#[cfg(windows)]
fn open_file(root: &Path, relative: &str) -> Result<HeldFile, String> {
    use std::path::Prefix;
    if !root.is_absolute() {
        return Err("UI package root is not absolute".into());
    }
    let mut path = std::path::PathBuf::new();
    let mut parents = Vec::new();
    // 持有各级目录且不共享write/delete，阻止打开后被替换成junction或移出可信根。
    for component in root.components() {
        if matches!(component,Component::Prefix(prefix) if !matches!(prefix.kind(),Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
            || matches!(component, Component::CurDir | Component::ParentDir)
        {
            return Err("UI root component denied".into());
        }
        path.push(component.as_os_str());
        if matches!(component, Component::RootDir | Component::Normal(_)) {
            parents.push(checked_open(&path, true)?);
        }
    }
    let parts = relative.split('/').collect::<Vec<_>>();
    for component in &parts[..parts.len() - 1] {
        path.push(component);
        parents.push(checked_open(&path, true)?);
    }
    path.push(parts[parts.len() - 1]);
    Ok(HeldFile {
        file: checked_open(&path, false)?,
        _parents: parents,
    })
}
#[cfg(not(any(windows, target_os = "macos")))]
fn open_file(_root: &Path, _relative: &str) -> Result<HeldFile, String> {
    // 未接入安全openat句柄API的平台拒绝加载，不能以canonicalize代替抗目录替换保证。
    Err("secure UI package handle traversal unavailable on this platform".into())
}
/// 从可信包根读取普通文件。Windows读取期间持有所有父目录及文件的防替换句柄。
/// # Errors
/// 路径/链接/大小/平台不符合边界时失败。
pub fn read_package_file(root: &Path, raw: &str, limit: usize) -> Result<Vec<u8>, String> {
    if limit > RESOURCE_BYTES {
        return Err("UI file size budget denied".into());
    }
    let relative = decode_path(raw)?;
    #[cfg(target_os = "macos")]
    {
        macos::read_package_file(root, &relative, limit)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let held = open_file(root, &relative)?;
        if held
            .file
            .metadata()
            .map_err(|_| "UI file metadata unavailable")?
            .len()
            > limit as u64
        {
            return Err("UI file size limit exceeded".into());
        }
        let mut bytes = Vec::new();
        held.file
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "UI file read failed")?;
        if bytes.len() > limit {
            return Err("UI file size limit exceeded".into());
        }
        Ok(bytes)
    }
}
/// 资源扩展名只决定白名单MIME；入口HTML不得嗅探成其它内容。
/// # Errors
/// 扩展名未知、路径无效或读取越界时拒绝。
pub fn resource(root: &Path, raw: &str) -> Result<UiResource, String> {
    let relative = decode_path(raw)?;
    let extension = Path::new(&relative)
        .extension()
        .and_then(|value| value.to_str())
        .ok_or("UI resource type denied")?;
    let mime = match extension {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => return Err("UI resource type denied".into()),
    };
    Ok(UiResource {
        bytes: read_package_file(root, &relative, RESOURCE_BYTES)?,
        mime,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_encoded_traversal_and_non_package_resource_paths() {
        assert_eq!(
            decode_path("ui/%E4%B8%AD%E6%96%87.js").unwrap(),
            "ui/中文.js"
        );
        for value in [
            "../x",
            "/%2e%2e/x",
            "ui/%2e%2e/x",
            "ui/%252e%252e/x",
            "ui%2fsecret",
            "ui%5csecret",
            "file:///x",
            "https://example.test/x",
            "ui/x:secret",
            "ui//x",
            "ui/x.",
            "ui/x ",
            "ui/%00x",
            "ui/x?x",
        ] {
            assert!(decode_path(value).is_err(), "{value}");
        }
    }
    #[cfg(windows)]
    #[test]
    fn real_windows_handles_read_mime_limit_and_prevent_parent_replacement() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("ui-resource-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("ui")).unwrap();
        std::fs::write(root.join("ui/index.html"), "<h1>fixture</h1>").unwrap();
        let root = root.canonicalize().unwrap();
        let loaded = resource(&root, "ui/index.html").unwrap();
        assert_eq!(loaded.mime, "text/html; charset=utf-8");
        assert!(read_package_file(&root, "ui/index.html", 2).is_err());
        assert!(read_package_file(&root, "ui/index.html", usize::MAX).is_err());
        let held = open_file(&root, "ui/index.html").unwrap();
        assert!(
            std::fs::rename(root.join("ui"), root.join("moved")).is_err(),
            "父目录持有期间必须无法替换"
        );
        assert!(
            std::fs::write(root.join("ui/index.html"), "replacement").is_err(),
            "读取句柄不共享写入"
        );
        drop(held);
        assert!(std::fs::rename(root.join("ui"), root.join("moved")).is_ok());
        // 本轮夹具保留在target，不清理其它现场。
    }
    #[cfg(windows)]
    #[test]
    fn real_windows_junction_cannot_expose_another_package() {
        use std::os::windows::process::CommandExt;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("ui-junction-{}", uuid::Uuid::new_v4()));
        let package = root.join("package");
        let other = root.join("other-owner");
        std::fs::create_dir_all(&package).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("secret.json"), "{\"secret\":true}").unwrap();
        let result = std::process::Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J", "package\\escape", "other-owner"])
            .current_dir(&root)
            .creation_flags(0x0800_0000)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "controlled target junction fixture failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let package = package.canonicalize().unwrap();
        assert!(resource(&package, "escape/secret.json").is_err());
        assert!(resource(&package, "../other-owner/secret.json").is_err());
    }
}

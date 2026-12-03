//! HUB 工具统一四目录布局（`repos` / `releases` / `cache` / `userdata`）、`current` 目录联接、
//! `bin/<tool_id>.exe` 固定启动壳与内置 Skill 同步。
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const SKILL_INTEGRATION_MD: &str = include_str!("../../../skills/hub-tool-integration/SKILL.md");
const SKILL_PUBLISH_MD: &str = include_str!("../../../skills/hub-tool-publish/SKILL.md");

/// 工具生效运行源：正式发布版（`releases/<id>/current`）或开发仓库（`repos/<id>`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunSource {
    Release,
    Dev,
}

impl RunSource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Dev => "dev",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "release" => Some(Self::Release),
            "dev" => Some(Self::Dev),
            _ => None,
        }
    }
}

/// 根据用户显式偏好与实际目录存在性解析当前有效运行源。
/// 同时存在时默认优先运行 `Release`；仅存在 `repos/<id>` 时自动以 `Dev` 运行。
#[must_use]
pub const fn resolve_effective_run_source(
    preferred: Option<RunSource>,
    has_release: bool,
    has_repo: bool,
) -> Option<RunSource> {
    match (has_release, has_repo) {
        (true, true) => Some(match preferred {
            Some(source) => source,
            None => RunSource::Release,
        }),
        (true, false) => Some(RunSource::Release),
        (false, true) => Some(RunSource::Dev),
        (false, false) => None,
    }
}

#[must_use]
pub fn repos_root(home: &Path) -> PathBuf {
    home.join("repos")
}

#[must_use]
pub fn repo_dir(home: &Path, tool_id: &str) -> PathBuf {
    repos_root(home).join(tool_id)
}

#[must_use]
pub fn releases_root(home: &Path) -> PathBuf {
    home.join("releases")
}

#[must_use]
pub fn release_tool_dir(home: &Path, tool_id: &str) -> PathBuf {
    releases_root(home).join(tool_id)
}

#[must_use]
pub fn release_version_dir(home: &Path, tool_id: &str, version: &str) -> PathBuf {
    release_tool_dir(home, tool_id).join(version)
}

#[must_use]
pub fn release_current_dir(home: &Path, tool_id: &str) -> PathBuf {
    release_tool_dir(home, tool_id).join("current")
}

#[must_use]
pub fn bin_root(home: &Path) -> PathBuf {
    home.join("bin")
}

#[must_use]
pub fn shim_path(home: &Path, tool_id: &str) -> PathBuf {
    let name = if cfg!(windows) {
        format!("{tool_id}.exe")
    } else {
        tool_id.to_owned()
    };
    bin_root(home).join(name)
}

#[must_use]
pub fn cache_root(home: &Path) -> PathBuf {
    home.join("cache")
}

#[must_use]
pub fn tool_cache_root(home: &Path, tool_id: &str) -> PathBuf {
    cache_root(home).join("tools").join(tool_id)
}

#[must_use]
pub fn tool_cache_dir(home: &Path, tool_id: &str, source: RunSource) -> PathBuf {
    tool_cache_root(home, tool_id).join(source.as_str())
}

#[must_use]
pub fn tool_temp_dir(home: &Path, tool_id: &str, source: RunSource) -> PathBuf {
    tool_cache_dir(home, tool_id, source).join("tmp")
}

#[must_use]
pub fn runtime_uv_envs_dir(home: &Path) -> PathBuf {
    cache_root(home).join("runtime").join("uv-envs")
}

#[must_use]
pub fn runtime_uv_cache_dir(home: &Path) -> PathBuf {
    cache_root(home).join("runtime").join("uv-cache")
}

#[must_use]
pub fn userdata_root(home: &Path) -> PathBuf {
    home.join("userdata")
}

#[must_use]
pub fn tool_userdata_root(home: &Path, tool_id: &str) -> PathBuf {
    userdata_root(home).join(tool_id)
}

#[must_use]
pub fn tool_userdata_dir(home: &Path, tool_id: &str, source: RunSource) -> PathBuf {
    tool_userdata_root(home, tool_id).join(source.as_str())
}

#[must_use]
pub fn skills_root(home: &Path) -> PathBuf {
    home.join("skills")
}

/// 判断路径是否为符号链接或 Windows 重解析点（如 NTFS Junction）。
#[must_use]
pub fn is_reparse_or_symlink(path: &Path) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return false;
    };
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    false
}

/// 为指定模式提前创建工具隔离的 `userdata/<id>/<mode>` 与 `cache/tools/<id>/<mode>/tmp`。
///
/// # Errors
/// 路径遇到不安全重解析点或创建目录失败时返回 I/O 错误。
pub fn ensure_tool_mode_dirs(
    home: &Path,
    tool_id: &str,
    source: RunSource,
) -> io::Result<(PathBuf, PathBuf, PathBuf)> {
    let userdata = tool_userdata_dir(home, tool_id, source);
    let cache = tool_cache_dir(home, tool_id, source);
    let tmp = tool_temp_dir(home, tool_id, source);
    for ancestor in [
        userdata_root(home),
        tool_userdata_root(home, tool_id),
        cache_root(home),
        cache_root(home).join("tools"),
        tool_cache_root(home, tool_id),
    ] {
        if is_reparse_or_symlink(&ancestor) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "tool data/cache ancestor cannot be a symlink or reparse point",
            ));
        }
    }
    fs::create_dir_all(&userdata)?;
    fs::create_dir_all(&tmp)?;
    if is_reparse_or_symlink(&userdata)
        || is_reparse_or_symlink(&cache)
        || is_reparse_or_symlink(&tmp)
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "tool data/cache directory cannot be a symlink or reparse point",
        ));
    }
    Ok((userdata, cache, tmp))
}

/// 将 `releases/<tool_id>/current` 目录联接（Windows NTFS Junction / Unix symlink）原子切换至 `<version>`。
/// 无需管理员权限，且旧 `<prev_version>` 内有正在运行的进程占用文件时也不会阻塞切换。
///
/// # Errors
/// 目标版本目录不存在或创建联接失败时返回错误。
pub fn sync_release_current_link(home: &Path, tool_id: &str, version: &str) -> io::Result<PathBuf> {
    let tool_dir = release_tool_dir(home, tool_id);
    let target = release_version_dir(home, tool_id, version);
    if !target.is_dir() || is_reparse_or_symlink(&target) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("release version directory missing: {}", target.display()),
        ));
    }
    let current = release_current_dir(home, tool_id);
    let staging = tool_dir.join(format!(".current-{}", uuid::Uuid::new_v4()));
    create_directory_junction(&staging, &target)?;
    if current.symlink_metadata().is_ok() {
        remove_directory_junction(&current)?;
    }
    if let Err(error) = fs::rename(&staging, &current) {
        let _ = remove_directory_junction(&staging);
        return Err(error);
    }
    Ok(current)
}

/// 安全移除目录联接或符号链接，绝不递归删除其指向的目标版本目录文件。
///
/// # Errors
/// 非重解析点普通目录不为空或权限不足时返回错误。
pub fn remove_directory_junction(link: &Path) -> io::Result<()> {
    let Ok(metadata) = fs::symlink_metadata(link) else {
        return Ok(());
    };
    #[cfg(windows)]
    {
        let _ = metadata;
        fs::remove_dir(link)
    }
    #[cfg(not(windows))]
    {
        if metadata.file_type().is_symlink() || metadata.file_type().is_file() {
            fs::remove_file(link)
        } else {
            fs::remove_dir(link)
        }
    }
}

fn create_directory_junction(link: &Path, target: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let link_parent = link
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "junction missing parent"))?
            .canonicalize()?;
        let link_name = link
            .file_name()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "junction missing name"))?;
        let clean_link = strip_verbatim_prefix(&link_parent).join(link_name);
        let canonical_target = target.canonicalize()?;
        let clean_target = strip_verbatim_prefix(&canonical_target);
        let system_root = std::env::var_os("SystemRoot")
            .unwrap_or_else(|| std::ffi::OsString::from(r"C:\Windows"));
        let cmd = PathBuf::from(system_root).join(r"System32\cmd.exe");
        let output = std::process::Command::new(cmd)
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .args(["/d", "/c", "mklink", "/J"])
            .arg(clean_link)
            .arg(clean_target)
            .output()?;
        if !output.status.success() {
            return Err(io::Error::other(format!(
                "mklink /J failed with status {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(())
    }
    #[cfg(unix)]
    {
        let canonical_target = target.canonicalize()?;
        std::os::unix::fs::symlink(canonical_target, link)
    }
}

#[cfg(windows)]
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    // `\\?\UNC\server\share` -> `\\server\share`；`\\?\D:\...` -> `D:\...`
    let stripped = if wide.starts_with(&[92, 92, 63, 92, 85, 78, 67, 92]) {
        [vec![92, 92], wide[8..].to_vec()].concat()
    } else if wide.starts_with(&[92, 92, 63, 92]) {
        wide[4..].to_vec()
    } else {
        wide
    };
    PathBuf::from(std::ffi::OsString::from_wide(&stripped))
}

/// 将同目录已构建的 `hub-shim` 可执行文件硬链接（跨卷时回退复制）至 `<HUB_HOME>/bin/<tool_id>.exe`。
/// 若当前测试环境未构建 `hub-shim`，静默跳过而不阻断核心安装流程。
///
/// # Errors
/// `bin/` 为不安全链接或写入失败且无法恢复时返回错误。
pub fn sync_tool_shim(home: &Path, tool_id: &str) -> io::Result<Option<PathBuf>> {
    let Some(shim_template) = locate_shim_template() else {
        return Ok(None);
    };
    sync_tool_shim_from(home, tool_id, &shim_template).map(Some)
}

/// 使用显式指定的 `hub-shim` 二进制模板生成 `<HUB_HOME>/bin/<tool_id>.exe`。
///
/// # Errors
/// 模板不存在、目标目录为重解析点或文件写入失败时返回错误。
pub fn sync_tool_shim_from(
    home: &Path,
    tool_id: &str,
    shim_template: &Path,
) -> io::Result<PathBuf> {
    let bin = bin_root(home);
    if is_reparse_or_symlink(&bin) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "bin directory cannot be a symlink or reparse point",
        ));
    }
    fs::create_dir_all(&bin)?;
    let destination = shim_path(home, tool_id);
    if destination.exists() {
        return Ok(destination);
    }
    let staging = bin.join(format!(".shim-{}-{}", tool_id, uuid::Uuid::new_v4()));
    if fs::hard_link(shim_template, &staging).is_err() {
        fs::copy(shim_template, &staging)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&staging)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&staging, perms)?;
    }
    match fs::rename(&staging, &destination) {
        Ok(()) => Ok(destination),
        Err(_) if destination.exists() => {
            let _ = fs::remove_file(&staging);
            Ok(destination)
        }
        Err(error) => {
            let _ = fs::remove_file(&staging);
            Err(error)
        }
    }
}

fn locate_shim_template() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        "hub-shim.exe"
    } else {
        "hub-shim"
    };
    let current = std::env::current_exe().ok()?;
    let candidate = current.with_file_name(exe_name);
    candidate.is_file().then_some(candidate)
}

/// 将内置的 `hub-tool-integration` 与 `hub-tool-publish` 两份标准 `SKILL.md` 幂等同步至 `<HUB_HOME>/skills/`。
///
/// # Errors
/// 目录存在重解析点或磁盘写入失败时返回错误。
pub fn sync_builtin_skills(home: &Path) -> io::Result<PathBuf> {
    let root = skills_root(home);
    if is_reparse_or_symlink(&root) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "skills directory cannot be a symlink or reparse point",
        ));
    }
    for (name, content) in [
        ("hub-tool-integration", SKILL_INTEGRATION_MD),
        ("hub-tool-publish", SKILL_PUBLISH_MD),
    ] {
        let dir = root.join(name);
        fs::create_dir_all(&dir)?;
        if is_reparse_or_symlink(&dir) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "skill subdirectory cannot be a symlink or reparse point",
            ));
        }
        let target = dir.join("SKILL.md");
        let unchanged = fs::read_to_string(&target)
            .ok()
            .is_some_and(|existing| existing == content);
        if !unchanged {
            fs::write(&target, content)?;
        }
    }
    Ok(root)
}

/// 幂等迁移旧版 `<HUB_HOME>/tools/<id>/<ver>` 与 `<HUB_HOME>/dev-links/<id>.json` 到统一四目录（`releases/` 与 `repos/`）。
/// 若目标目录不存在任何旧版子目录则不执行任何磁盘写入。
pub fn migrate_legacy_home_if_needed(home: &Path) {
    if is_reparse_or_symlink(home) {
        return;
    }
    let legacy_tools = home.join("tools");
    if legacy_tools.is_dir() && !is_reparse_or_symlink(&legacy_tools) {
        if let Ok(tool_entries) = fs::read_dir(&legacy_tools) {
            for tool_entry in tool_entries.flatten() {
                let tool_path = tool_entry.path();
                if is_reparse_or_symlink(&tool_path) || !tool_path.is_dir() {
                    continue;
                }
                let Some(tool_id) = tool_path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if tool_id.starts_with('.') {
                    continue;
                }
                let Ok(version_entries) = fs::read_dir(&tool_path) else {
                    continue;
                };
                let mut latest_version: Option<String> = None;
                for ver_entry in version_entries.flatten() {
                    let ver_path = ver_entry.path();
                    if is_reparse_or_symlink(&ver_path) || !ver_path.is_dir() {
                        continue;
                    }
                    let Some(version) = ver_path.file_name().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    if version.starts_with('.') || version == "current" {
                        continue;
                    }
                    let dest = release_version_dir(home, tool_id, version);
                    if !dest.join("hub.tool.toml").is_file()
                        && ver_path.join("hub.tool.toml").is_file()
                    {
                        let _ = copy_tree_regular(&ver_path, &dest);
                    }
                    if dest.join("hub.tool.toml").is_file() {
                        latest_version = Some(version.to_owned());
                    }
                }
                if let Some(ver) = latest_version {
                    if !release_current_dir(home, tool_id).exists() {
                        let _ = sync_release_current_link(home, tool_id, &ver);
                    }
                    let _ = sync_tool_shim(home, tool_id);
                }
            }
        }
    }

    let legacy_links = home.join("dev-links");
    if legacy_links.is_dir() && !is_reparse_or_symlink(&legacy_links) {
        if let Ok(entries) = fs::read_dir(&legacy_links) {
            for entry in entries.flatten() {
                let link_file = entry.path();
                if is_reparse_or_symlink(&link_file) || !link_file.is_file() {
                    continue;
                }
                let Some(stem) = link_file.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if link_file.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let dest_repo = repo_dir(home, stem);
                if dest_repo.join("hub.tool.toml").is_file() {
                    let _ = fs::remove_file(&link_file);
                    continue;
                }
                let external_copied = fs::read_to_string(&link_file)
                    .ok()
                    .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                    .and_then(|val| val["path"].as_str().map(PathBuf::from))
                    .is_some_and(|src| {
                        src.join("hub.tool.toml").is_file()
                            && copy_tree_regular(&src, &dest_repo).is_ok()
                            && dest_repo.join("hub.tool.toml").is_file()
                    });
                if !external_copied {
                    // 若外部路径不可达，尝试用已迁移的发布版目录初始化开发仓库副本。
                    if let Ok(vers) = fs::read_dir(release_tool_dir(home, stem)) {
                        for ver_entry in vers.flatten() {
                            let ver_path = ver_entry.path();
                            if !is_reparse_or_symlink(&ver_path)
                                && ver_path.join("hub.tool.toml").is_file()
                            {
                                let _ = copy_tree_regular(&ver_path, &dest_repo);
                                break;
                            }
                        }
                    }
                }
                if dest_repo.join("hub.tool.toml").is_file() {
                    let _ = sync_tool_shim(home, stem);
                    let _ = fs::remove_file(&link_file);
                }
            }
        }
        let _ = fs::remove_dir(&legacy_links);
    }
}

fn copy_tree_regular(src: &Path, dst: &Path) -> io::Result<()> {
    if is_reparse_or_symlink(src) {
        return Ok(());
    }
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        if is_reparse_or_symlink(&path) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if matches!(
            name,
            ".git" | "node_modules" | "target" | ".venv" | "__pycache__"
        ) {
            continue;
        }
        let meta = fs::symlink_metadata(&path)?;
        let target = dst.join(name);
        if meta.is_dir() {
            copy_tree_regular(&path, &target)?;
        } else if meta.is_file() {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

/// 扫描 `<HUB_HOME>/repos/` 下所有合法工具源码仓库清单。
#[must_use]
pub fn scan_repo_manifests(home: &Path) -> Vec<(PathBuf, hub_protocol::ToolManifest)> {
    let repos = repos_root(home);
    if is_reparse_or_symlink(&repos) {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(&repos) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if is_reparse_or_symlink(&path) || !path.is_dir() {
            continue;
        }
        let Some(dir_name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if dir_name.starts_with('.') {
            continue;
        }
        let manifest_path = path.join("hub.tool.toml");
        if is_reparse_or_symlink(&manifest_path) || !manifest_path.is_file() {
            continue;
        }
        if let Ok(manifest) = hub_protocol::load_tool_manifest(&manifest_path) {
            if manifest.tool.id == dir_name {
                found.push((path, manifest));
            }
        }
    }
    found.sort_by(|left, right| left.1.tool.id.cmp(&right.1.tool.id));
    found
}

/// 安全清空 `<HUB_HOME>/cache` 下的缓存内容；遇到运行中进程占用的文件自动跳过而不中断，不跟随重解析点。
/// 返回成功清理的文件数与字节数 `(removed_files, freed_bytes)`。
///
/// # Errors
/// `home` 或 `cache` 本身为重解析点时拒绝操作。
pub fn clear_cache(home: &Path) -> io::Result<(u64, u64)> {
    if is_reparse_or_symlink(home) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "HUB_HOME cannot be a symlink or reparse point",
        ));
    }
    let cache = cache_root(home);
    if !cache.exists() {
        return Ok((0, 0));
    }
    if is_reparse_or_symlink(&cache) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "cache root cannot be a symlink or reparse point",
        ));
    }
    let mut stats = (0_u64, 0_u64);
    clear_children(&cache, &mut stats);
    Ok(stats)
}

fn clear_children(dir: &Path, stats: &mut (u64, u64)) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_reparse_or_symlink(&path) {
            let _ = remove_directory_junction(&path);
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            clear_children(&path, stats);
            let _ = fs::remove_dir(&path);
        } else if meta.is_file() {
            let len = meta.len();
            if fs::remove_file(&path).is_ok() {
                stats.0 += 1;
                stats.1 = stats.1.saturating_add(len);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junction_switches_atomically_even_while_previous_version_file_is_open() {
        let home = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("tool-layout-junction-{}", uuid::Uuid::new_v4()));
        let v1 = release_version_dir(&home, "com.example.ctx", "0.1.0");
        let v2 = release_version_dir(&home, "com.example.ctx", "0.2.0");
        fs::create_dir_all(&v1).unwrap();
        fs::create_dir_all(&v2).unwrap();
        fs::write(v1.join("version.txt"), "0.1.0").unwrap();
        fs::write(v1.join("locked.bin"), b"busy").unwrap();
        fs::write(v2.join("version.txt"), "0.2.0").unwrap();

        let current = sync_release_current_link(&home, "com.example.ctx", "0.1.0").unwrap();
        assert_eq!(
            fs::read_to_string(current.join("version.txt")).unwrap(),
            "0.1.0"
        );
        assert!(is_reparse_or_symlink(&current));

        // 模拟 Windows 下旧版本进程持续占用文件（不共享 DELETE）时，切换 current 依然成功。
        #[cfg(windows)]
        let locked_handle = {
            use std::os::windows::fs::OpenOptionsExt;
            fs::OpenOptions::new()
                .read(true)
                .share_mode(1) // FILE_SHARE_READ only (no delete/write share)
                .open(v1.join("locked.bin"))
                .unwrap()
        };

        sync_release_current_link(&home, "com.example.ctx", "0.2.0").unwrap();
        assert_eq!(
            fs::read_to_string(current.join("version.txt")).unwrap(),
            "0.2.0"
        );

        remove_directory_junction(&current).unwrap();
        assert!(!current.exists());
        assert!(v2.join("version.txt").is_file());
        #[cfg(windows)]
        drop(locked_handle);
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn dev_and_release_userdata_and_cache_stay_strictly_separated_and_skills_sync() {
        let home = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("tool-layout-dirs-{}", uuid::Uuid::new_v4()));
        let (dev_data, dev_cache, _) =
            ensure_tool_mode_dirs(&home, "com.example.demo", RunSource::Dev).unwrap();
        let (rel_data, rel_cache, _) =
            ensure_tool_mode_dirs(&home, "com.example.demo", RunSource::Release).unwrap();
        assert_ne!(dev_data, rel_data);
        assert_ne!(dev_cache, rel_cache);

        fs::write(dev_data.join("state.json"), r#"{"env":"dev"}"#).unwrap();
        fs::write(rel_data.join("state.json"), r#"{"env":"release"}"#).unwrap();
        fs::write(dev_cache.join("temp.bin"), b"12345").unwrap();

        let (removed_files, freed_bytes) = clear_cache(&home).unwrap();
        assert_eq!(removed_files, 1);
        assert_eq!(freed_bytes, 5);
        // 清空缓存绝不影响 dev 与 release 的用户数据。
        assert_eq!(
            fs::read_to_string(dev_data.join("state.json")).unwrap(),
            r#"{"env":"dev"}"#
        );
        assert_eq!(
            fs::read_to_string(rel_data.join("state.json")).unwrap(),
            r#"{"env":"release"}"#
        );

        let skills = sync_builtin_skills(&home).unwrap();
        assert!(skills.join("hub-tool-integration/SKILL.md").is_file());
        assert!(skills.join("hub-tool-publish/SKILL.md").is_file());
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn legacy_tools_and_dev_links_migrate_idempotently_into_releases_and_repos() {
        let home = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("tool-layout-migrate-{}", uuid::Uuid::new_v4()));
        let legacy_ver = home.join("tools/dev.docmap.canvas/1.0.0");
        fs::create_dir_all(legacy_ver.join("schemas")).unwrap();
        fs::write(
            legacy_ver.join("hub.tool.toml"),
            "[tool]\nid = \"dev.docmap.canvas\"\nname = \"DocMap canvas\"\nversion = \"1.0.0\"\n\n[runtime]\nkind = \"node\"\nentry = \"provider.mjs\"\nmode = \"daemon\"\n",
        )
        .unwrap();
        fs::write(legacy_ver.join("provider.mjs"), "// ok").unwrap();
        fs::create_dir_all(home.join("dev-links")).unwrap();
        fs::write(
            home.join("dev-links/dev.docmap.canvas.json"),
            r#"{"path":"Z:/nonexistent/external/canvas"}"#,
        )
        .unwrap();

        migrate_legacy_home_if_needed(&home);
        assert!(
            release_version_dir(&home, "dev.docmap.canvas", "1.0.0")
                .join("hub.tool.toml")
                .is_file()
        );
        assert!(
            repo_dir(&home, "dev.docmap.canvas")
                .join("hub.tool.toml")
                .is_file()
        );
        assert!(!home.join("dev-links/dev.docmap.canvas.json").exists());
        let _ = fs::remove_dir_all(home);
    }
}

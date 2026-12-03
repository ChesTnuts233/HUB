//! macOS逐级句柄相对读取；拒symlink、非普通文件与观察期间身份/字节变化。
use rustix::fs::{Mode, OFlags, open, openat};
use std::{
    ffi::OsStr,
    fs::{File, Metadata},
    io::{Read, Seek, SeekFrom},
    os::unix::fs::MetadataExt,
    path::{Component, Path},
};

struct PackageFile {
    file: File,
    // 保留祖先目录FD，所有后续openat都绑定原目录，不以字符串canonicalize代替。
    _directories: Vec<File>,
    identities: Vec<(u64, u64)>,
}
fn identity(metadata: &Metadata) -> (u64, u64) {
    (metadata.dev(), metadata.ino())
}
fn stamp(metadata: &Metadata) -> (u64, u64, u64, i64, i64, i64, i64) {
    (
        metadata.dev(),
        metadata.ino(),
        metadata.len(),
        metadata.mtime(),
        metadata.mtime_nsec(),
        metadata.ctime(),
        metadata.ctime_nsec(),
    )
}
fn descend(
    directories: &mut Vec<File>,
    identities: &mut Vec<(u64, u64)>,
    name: &OsStr,
) -> Result<(), String> {
    let next: File = openat(
        directories.last().ok_or("UI root handle unavailable")?,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::DIRECTORY,
        Mode::empty(),
    )
    .map_err(|_| "UI package directory or symlink denied")?
    .into();
    identities.push(identity(
        &next
            .metadata()
            .map_err(|_| "UI directory identity unavailable")?,
    ));
    directories.push(next);
    Ok(())
}
fn open_package(root: &Path, relative: &str) -> Result<PackageFile, String> {
    if !root.is_absolute() || root.as_os_str().len() > 8192 || root.components().count() > 64 {
        return Err("UI package root denied".into());
    }
    let parts = relative.split('/').collect::<Vec<_>>();
    if parts.is_empty()
        || parts.len() > 16
        || parts
            .iter()
            .any(|part| part.is_empty() || matches!(*part, "." | ".."))
    {
        return Err("UI package relative path denied".into());
    }
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let first: File = open("/", flags | OFlags::DIRECTORY, Mode::empty())
        .map_err(|_| "UI package root cannot be opened safely")?
        .into();
    let mut directories = vec![first];
    let mut identities = Vec::new();
    for component in root.components() {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => {
                descend(&mut directories, &mut identities, name)?;
            }
            _ => return Err("UI root component denied".into()),
        }
    }
    for part in &parts[..parts.len() - 1] {
        descend(&mut directories, &mut identities, OsStr::new(part))?;
    }
    let file: File = openat(
        directories.last().ok_or("UI root handle unavailable")?,
        parts[parts.len() - 1],
        flags,
        Mode::empty(),
    )
    .map_err(|_| "UI package file or symlink denied")?
    .into();
    let metadata = file
        .metadata()
        .map_err(|_| "UI file identity unavailable")?;
    if !metadata.is_file() {
        return Err("UI package non-regular file denied".into());
    }
    identities.push(identity(&metadata));
    Ok(PackageFile {
        file,
        _directories: directories,
        identities,
    })
}
fn bounded_read(file: &mut File, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "UI file read failed")?;
    if bytes.len() > limit {
        return Err("UI file size limit exceeded".into());
    }
    Ok(bytes)
}
pub(super) fn read_package_file(
    root: &Path,
    relative: &str,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let mut held = open_package(root, relative)?;
    let before = held
        .file
        .metadata()
        .map_err(|_| "UI file metadata unavailable")?;
    if before.len() > limit as u64 {
        return Err("UI file size limit exceeded".into());
    }
    let bytes = bounded_read(&mut held.file, limit)?;
    held.file
        .seek(SeekFrom::Start(0))
        .map_err(|_| "UI file seek failed")?;
    let verified = bounded_read(&mut held.file, limit)?;
    let after = held
        .file
        .metadata()
        .map_err(|_| "UI file metadata unavailable")?;
    // POSIX FD不禁止同用户写文件；重复读取及mtime/ctime/size核验是变化检测，非强制文件冻结。
    if bytes != verified || stamp(&before) != stamp(&after) || before.len() != bytes.len() as u64 {
        return Err("UI package bytes changed during read".into());
    }
    let current = open_package(root, relative)?;
    if current.identities != held.identities
        || stamp(
            &current
                .file
                .metadata()
                .map_err(|_| "UI file metadata unavailable")?,
        ) != stamp(&after)
    {
        return Err("UI package path identity changed during read".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    fn root() -> std::path::PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("mac-ui-handle-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("package/ui")).unwrap();
        std::fs::create_dir_all(root.join("other")).unwrap();
        std::fs::write(root.join("package/ui/index.html"), b"original").unwrap();
        std::fs::write(root.join("other/secret.html"), b"other owner").unwrap();
        root.canonicalize().unwrap()
    }
    #[test]
    fn handles_read_exact_bytes_and_reject_file_directory_and_root_symlinks() {
        let root = root();
        let package = root.join("package");
        assert_eq!(
            read_package_file(&package, "ui/index.html", 8).unwrap(),
            b"original"
        );
        assert!(read_package_file(&package, "ui/index.html", 7).is_err());
        symlink(root.join("other/secret.html"), package.join("ui/link.html")).unwrap();
        symlink(root.join("other"), package.join("escape")).unwrap();
        symlink(&package, root.join("package-link")).unwrap();
        assert!(read_package_file(&package, "ui/link.html", 64).is_err());
        assert!(read_package_file(&package, "escape/secret.html", 64).is_err());
        assert!(read_package_file(&root.join("package-link"), "ui/index.html", 64).is_err());
        assert!(read_package_file(&package, "ui", 64).is_err());
    }
    #[test]
    fn retained_ancestor_fd_never_follows_replacement_and_old_inode_is_not_new_path() {
        let root = root();
        let package = root.join("package");
        let mut held = open_package(&package, "ui/index.html").unwrap();
        std::fs::rename(package.join("ui"), package.join("moved")).unwrap();
        symlink(root.join("other"), package.join("ui")).unwrap();
        let mut bytes = Vec::new();
        held.file.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"original");
        assert!(open_package(&package, "ui/index.html").is_err());
        std::fs::remove_file(package.join("ui")).unwrap();
        std::fs::create_dir(package.join("ui")).unwrap();
        std::fs::write(package.join("ui/index.html"), b"replacement").unwrap();
        assert_ne!(
            held.identities,
            open_package(&package, "ui/index.html").unwrap().identities
        );
        let before = held.file.metadata().unwrap();
        std::fs::write(package.join("moved/index.html"), b"changed original inode").unwrap();
        assert_ne!(stamp(&before), stamp(&held.file.metadata().unwrap()));
    }
}

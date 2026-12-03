//! 当前home固定存储目录的有界只读统计；不读文件内容，不跟随链接。
use std::{
    ffi::{OsStr, OsString},
    fs::File,
    io,
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// 统计范围只含应用管理的固定目录，不遍历home其它目录或其它盘。
pub const DIRECTORIES: [&str; 9] = [
    "repos", "releases", "store", "cache", "userdata", "data", "plugins", "logs", "desktop",
];
/// 一次显式统计最多访问的目录项数。
pub const MAX_ENTRIES: usize = 100_000;
/// 固定目录以下最多32层；更深目录明确不完整。
pub const MAX_DEPTH: usize = 32;
/// 协作式预算，不宣称能强制取消已进入的操作系统I/O。
pub const MAX_ELAPSED: Duration = Duration::from_secs(2);

/// 一个固定目录的观察；logical bytes按路径累加，非物理空间或GC可回收空间。
pub struct DirectoryUsage {
    /// DIRECTORIES中的稳定键，不返回扫描到的文件名。
    pub key: &'static str,
    /// complete / missing / partial / unavailable。
    pub state: &'static str,
    /// 首个静态不完整原因，无路径/系统原始错误。
    pub reason: Option<&'static str>,
    /// 仅complete或missing时为Some，未知不写成零。
    pub logical_bytes: Option<u64>,
    /// 实际观察到的字节累计；目录可能并发变化，不是原子快照或严格下界。
    pub observed_bytes: u64,
    /// 实际读取元数据的普通文件数；硬链接按目录项分别计。
    pub files: u64,
    /// 实际观察到的子目录数，不含固定目录自身。
    pub directories: u64,
    /// 链接、非普通文件、不可读项等被拒绝的条目数。
    pub rejected: u64,
}
impl DirectoryUsage {
    fn new(key: &'static str) -> Self {
        Self {
            key,
            state: "complete",
            reason: None,
            logical_bytes: Some(0),
            observed_bytes: 0,
            files: 0,
            directories: 0,
            rejected: 0,
        }
    }
    fn partial(&mut self, reason: &'static str) {
        self.state = "partial";
        self.reason.get_or_insert(reason);
        self.logical_bytes = None;
    }
}
/// 本次固定范围的真实观察；缺失目录为零，但无法安全打开不是零。
pub struct StorageUsage {
    /// 统计开始的UTC epoch毫秒。
    pub started_at_ms: u64,
    /// 统计结束的UTC epoch毫秒。
    pub finished_at_ms: u64,
    /// 单调时钟统计耗时毫秒。
    pub elapsed_ms: u64,
    /// 完整范围可观测时的逻辑字节，否则None。
    pub logical_bytes: Option<u64>,
    /// 不完整时也可展示的部分观察字节，必须保留partial标记。
    pub observed_bytes: u64,
    /// 实际消耗的目录项预算。
    pub visited_entries: usize,
    /// 六个固定范围的逐项状态。
    pub items: Vec<DirectoryUsage>,
}
struct Budget {
    began: Instant,
    entries: usize,
    maximum: usize,
    duration: Duration,
    exhausted: bool,
}
impl Budget {
    fn remaining(&mut self) -> bool {
        if self.entries >= self.maximum || self.began.elapsed() >= self.duration {
            self.exhausted = true;
        }
        !self.exhausted
    }
}

struct Node {
    file: File,
    #[cfg(windows)]
    path: std::path::PathBuf,
}
type Names = Box<dyn Iterator<Item = io::Result<OsString>>>;

#[cfg(windows)]
mod platform {
    use super::{File, Names, Node, OsStr, Path, io};
    use std::{
        fs::OpenOptions,
        os::windows::fs::{MetadataExt, OpenOptionsExt},
        path::{Component, PathBuf, Prefix},
    };
    fn open(path: &Path) -> io::Result<Node> {
        // 保留真实读句柄且不共享DELETE，使目录在枚举期间不能被替换。
        // Windows零访问元数据句柄不提供同样的删除共享保护，不能用于目录锁定。
        // 允许其它进程写文件，统计明确是分时观察而非防写快照。
        let file = OpenOptions::new()
            .read(true)
            .share_mode(3)
            .custom_flags(0x0020_0000 | 0x0200_0000)
            .open(path)?;
        let metadata = file.metadata()?;
        if metadata.file_attributes() & 0x400 != 0 || (!metadata.is_dir() && !metadata.is_file()) {
            return Err(io::Error::other("link-or-special-file-denied"));
        }
        Ok(Node {
            file,
            path: path.to_path_buf(),
        })
    }
    pub(super) fn root(home: &Path) -> io::Result<(Node, Vec<File>)> {
        let mut path = PathBuf::new();
        let mut held = Vec::new();
        for component in home.components() {
            if matches!(component, Component::Prefix(p) if !matches!(p.kind(),Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
                || matches!(component, Component::CurDir | Component::ParentDir)
            {
                return Err(io::Error::other("storage-root-denied"));
            }
            path.push(component.as_os_str());
            if matches!(component, Component::RootDir | Component::Normal(_)) {
                let node = open(&path)?;
                if !node.file.metadata()?.is_dir() {
                    return Err(io::Error::other("storage-root-not-directory"));
                }
                held.push(node.file);
            }
        }
        let file = held
            .pop()
            .ok_or_else(|| io::Error::other("storage-root-unavailable"))?;
        Ok((Node { file, path }, held))
    }
    pub(super) fn child(parent: &Node, name: &OsStr) -> io::Result<Node> {
        open(&parent.path.join(name))
    }
    pub(super) fn names(parent: &Node) -> io::Result<Names> {
        Ok(Box::new(
            std::fs::read_dir(&parent.path)?.map(|entry| entry.map(|entry| entry.file_name())),
        ))
    }
}
#[cfg(target_os = "macos")]
mod platform {
    use super::{File, Names, Node, OsStr, Path, io};
    use rustix::fs::{Dir, Mode, OFlags, open, openat};
    use std::{os::unix::ffi::OsStrExt, path::Component};
    fn flags() -> OFlags {
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK
    }
    pub(super) fn root(home: &Path) -> io::Result<(Node, Vec<File>)> {
        let first: File = open("/", flags() | OFlags::DIRECTORY, Mode::empty())?.into();
        let mut held = vec![first];
        for component in home.components() {
            match component {
                Component::RootDir => {}
                Component::Normal(name) => {
                    let next: File = openat(
                        held.last()
                            .ok_or_else(|| io::Error::other("storage-root-unavailable"))?,
                        name,
                        flags() | OFlags::DIRECTORY,
                        Mode::empty(),
                    )?
                    .into();
                    held.push(next);
                }
                _ => return Err(io::Error::other("storage-root-denied")),
            }
        }
        let file = held
            .pop()
            .ok_or_else(|| io::Error::other("storage-root-unavailable"))?;
        Ok((Node { file }, held))
    }
    pub(super) fn child(parent: &Node, name: &OsStr) -> io::Result<Node> {
        Ok(Node {
            file: openat(&parent.file, name, flags(), Mode::empty())?.into(),
        })
    }
    pub(super) fn names(parent: &Node) -> io::Result<Names> {
        Ok(Box::new(Dir::read_from(&parent.file)?.filter_map(
            |entry| match entry {
                Ok(entry) if matches!(entry.file_name().to_bytes(), b"." | b"..") => None,
                Ok(entry) => Some(Ok(
                    OsStr::from_bytes(entry.file_name().to_bytes()).to_owned(),
                )),
                Err(error) => Some(Err(error.into())),
            },
        )))
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use super::{File, Names, Node, OsStr, Path, io};
    pub(super) fn root(_home: &Path) -> io::Result<(Node, Vec<File>)> {
        Err(io::Error::other("storage-platform-unavailable"))
    }
    pub(super) fn child(_parent: &Node, _name: &OsStr) -> io::Result<Node> {
        Err(io::Error::other("storage-platform-unavailable"))
    }
    pub(super) fn names(_parent: &Node) -> io::Result<Names> {
        Err(io::Error::other("storage-platform-unavailable"))
    }
}

fn walk(node: &Node, depth: usize, item: &mut DirectoryUsage, budget: &mut Budget) {
    let Ok(names) = platform::names(node) else {
        item.partial("directory-unreadable");
        return;
    };
    for name in names {
        if !budget.remaining() {
            item.partial("budget-exhausted");
            break;
        }
        budget.entries += 1;
        let Ok(entry_name) = name else {
            item.rejected += 1;
            item.partial("entry-denied-or-unreadable");
            continue;
        };
        // `releases/<tool_id>/current` 是指向同级 `<version>/` 的受控目录联接，不重复计费也不标为异常。
        if item.key == "releases" && depth == 2 && entry_name == OsStr::new("current") {
            #[cfg(windows)]
            if crate::tool_layout::is_reparse_or_symlink(&node.path.join(&entry_name)) {
                continue;
            }
        }
        let next = platform::child(node, &entry_name);
        let Ok(next) = next else {
            #[cfg(target_os = "macos")]
            if item.key == "releases" && depth == 2 && entry_name == OsStr::new("current") {
                continue;
            }
            item.rejected += 1;
            item.partial("entry-denied-or-unreadable");
            continue;
        };
        match next.file.metadata() {
            Ok(metadata) if metadata.is_file() => {
                item.files += 1;
                if let Some(bytes) = item.observed_bytes.checked_add(metadata.len()) {
                    item.observed_bytes = bytes;
                } else {
                    item.partial("byte-count-overflow");
                }
            }
            Ok(metadata) if metadata.is_dir() => {
                item.directories += 1;
                if depth >= MAX_DEPTH {
                    item.partial("depth-exhausted");
                } else {
                    walk(&next, depth + 1, item, budget);
                }
            }
            _ => {
                item.rejected += 1;
                item.partial("entry-denied-or-unreadable");
            }
        }
    }
}
/// 只观察固定六目录，不创建home/文件，不执行GC，不请求任意路径或读内容。
/// Windows保留祖先目录防删除句柄；macOS从根FD逐级openat/NOFOLLOW。
#[must_use]
pub fn measure(home: &Path) -> StorageUsage {
    measure_with_budget(home, MAX_ENTRIES, MAX_ELAPSED)
}
fn measure_with_budget(home: &Path, maximum: usize, duration: Duration) -> StorageUsage {
    let began = Instant::now();
    let started_at_ms = epoch_ms();
    let mut items: Vec<_> = DIRECTORIES.into_iter().map(DirectoryUsage::new).collect();
    let root = if home.is_absolute()
        && home.as_os_str().len() <= 8192
        && home.components().count() <= 64
    {
        platform::root(home)
    } else {
        Err(io::Error::other("storage-root-denied"))
    };
    let mut budget = Budget {
        began,
        entries: 0,
        maximum,
        duration,
        exhausted: false,
    };
    if let Ok((root, _ancestors)) = root {
        for item in &mut items {
            if !budget.remaining() {
                item.partial("budget-exhausted");
                continue;
            }
            match platform::child(&root, OsStr::new(item.key)) {
                Ok(node) if node.file.metadata().is_ok_and(|metadata| metadata.is_dir()) => {
                    walk(&node, 1, item, &mut budget);
                    if item.state == "complete" {
                        item.logical_bytes = Some(item.observed_bytes);
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    item.state = "missing";
                }
                _ => {
                    item.partial("directory-denied-or-unreadable");
                }
            }
        }
    } else {
        for item in &mut items {
            item.state = "unavailable";
            item.reason = Some("home-or-platform-unavailable");
            item.logical_bytes = None;
        }
    }
    let logical_bytes = items
        .iter()
        .try_fold(0_u64, |total, item| total.checked_add(item.logical_bytes?));
    let observed_bytes = items.iter().fold(0_u64, |total, item| {
        total.saturating_add(item.observed_bytes)
    });
    StorageUsage {
        started_at_ms,
        finished_at_ms: epoch_ms(),
        elapsed_ms: u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
        logical_bytes,
        observed_bytes,
        visited_entries: budget.entries,
        items,
    }
}
fn epoch_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX)
}

#[cfg(all(test, any(windows, target_os = "macos")))]
mod tests {
    use super::*;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    fn fixture() -> std::path::PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("target/test-tmp")
            .join(format!(
                "storage-usage-{}-{}-{}",
                std::process::id(),
                epoch_ms(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
        std::fs::create_dir_all(root.join("store")).unwrap();
        std::fs::create_dir_all(root.join("releases/a/1.0.0")).unwrap();
        std::fs::write(root.join("store/blob"), b"abc").unwrap();
        std::fs::write(root.join("releases/a/1.0.0/tool"), b"12345").unwrap();
        root
    }
    #[test]
    fn real_metadata_is_scoped_read_only_and_partial_is_not_zero() {
        let home = fixture();
        std::fs::create_dir_all(home.join("not-a-managed-directory")).unwrap();
        std::fs::write(home.join("not-a-managed-directory/ignored"), [0; 1024]).unwrap();
        let first = measure(&home);
        assert_eq!(first.logical_bytes, Some(8));
        assert_eq!(first.observed_bytes, 8);
        assert_eq!(first.items[5].state, "missing");
        assert!(!home.join("data").exists(), "统计不能创建缺失目录");
        assert_eq!(std::fs::read(home.join("store/blob")).unwrap(), b"abc");
        let partial = measure_with_budget(&home, 1, Duration::from_secs(2));
        assert!(partial.logical_bytes.is_none());
        assert!(
            partial
                .items
                .iter()
                .any(|item| item.reason == Some("budget-exhausted"))
        );
        assert!(partial.visited_entries <= 1);
        let no_time = measure_with_budget(&home, MAX_ENTRIES, Duration::ZERO);
        assert!(no_time.logical_bytes.is_none());
        assert_eq!(no_time.visited_entries, 0);
        let absent = measure(&home.join("never-created"));
        assert!(absent.logical_bytes.is_none());
        assert!(!home.join("never-created").exists());
    }
    #[cfg(windows)]
    #[test]
    fn real_junction_is_not_followed_and_held_directory_cannot_be_replaced() {
        use std::os::windows::process::CommandExt;
        let home = fixture();
        let outside = home.with_file_name(format!("outside-{}", epoch_ms()));
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("must-not-count"), [0; 4096]).unwrap();
        let result = std::process::Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J", r"store\escape"])
            .arg(outside.to_string_lossy().replace('/', "\\"))
            .current_dir(&home)
            .creation_flags(0x0800_0000)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let observation = measure(&home);
        assert!(observation.logical_bytes.is_none());
        assert_eq!(observation.observed_bytes, 8);
        let store_item = observation
            .items
            .iter()
            .find(|item| item.key == "store")
            .unwrap();
        assert_eq!(store_item.rejected, 1);
        let via_link = measure(&home.join("store/escape"));
        assert!(via_link.logical_bytes.is_none());
        assert!(
            via_link
                .items
                .iter()
                .all(|item| item.state == "unavailable")
        );
        let (root, _parents) = platform::root(&home).unwrap();
        let store = platform::child(&root, OsStr::new("store")).unwrap();
        assert!(std::fs::rename(home.join("store"), home.join("moved")).is_err());
        drop(store);
        assert!(std::fs::rename(home.join("store"), home.join("moved")).is_ok());
        assert_eq!(
            std::fs::metadata(outside.join("must-not-count"))
                .unwrap()
                .len(),
            4096
        );
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn real_macos_symlink_is_denied_and_directory_fd_survives_path_replacement() {
        use std::os::unix::fs::symlink;
        let home = fixture();
        let outside = home.with_file_name(format!("outside-{}", epoch_ms()));
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("must-not-count"), [0; 4096]).unwrap();
        symlink(&outside, home.join("store/escape")).unwrap();
        let measured = measure(&home);
        assert_eq!(measured.observed_bytes, 8);
        assert!(measured.logical_bytes.is_none());
        let (root, _parents) = platform::root(&home).unwrap();
        let original_store = platform::child(&root, OsStr::new("store")).unwrap();
        std::fs::rename(home.join("store"), home.join("moved")).unwrap();
        symlink(&outside, home.join("store")).unwrap();
        let mut item = DirectoryUsage::new("store");
        let mut budget = Budget {
            began: Instant::now(),
            entries: 0,
            maximum: MAX_ENTRIES,
            duration: MAX_ELAPSED,
            exhausted: false,
        };
        walk(&original_store, 1, &mut item, &mut budget);
        assert_eq!(
            item.observed_bytes, 3,
            "目录FD枚举只能观察原目录而非新路径外部目标"
        );
        assert_eq!(item.rejected, 1);
        assert!(platform::child(&root, OsStr::new("store")).is_err());
    }
}

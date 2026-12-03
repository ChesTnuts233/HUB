//! BLAKE3 内容寻址文件仓库。
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    sync::Mutex,
};
use thiserror::Error;
mod lease;
pub mod transfer;
pub use lease::CasLease;

/// 仅测试配置写入有 PID 的非阻塞握手，供父进程确认实际到达锁边界。
/// # Panics
/// 测试信号无法创建或写入时终止测试。
#[cfg(feature = "test-hooks")]
pub fn test_signal(stage: &str) {
    if let Some(home) = std::env::var_os("HUB_HOME") {
        let directory = PathBuf::from(home).join("run/test-signals");
        fs::create_dir_all(&directory).expect("创建测试信号目录");
        fs::write(
            directory.join(format!("{}-{stage}", std::process::id())),
            stage,
        )
        .expect("写入测试信号");
    }
}

/// 仅测试构建包含的阶段握手；父测试持有 Child，决定恢复执行或注入进程崩溃。
///
/// # Panics
/// 测试握手目录无法创建或标记无法写入时终止当前测试进程。
#[cfg(feature = "test-hooks")]
pub fn test_checkpoint(stage: &str) {
    if std::env::var("HUB_TEST_STAGE").as_deref() != Ok(stage) {
        return;
    }
    let Some(home) = std::env::var_os("HUB_HOME") else {
        return;
    };
    let directory = PathBuf::from(home).join("run/test-checkpoint");
    fs::create_dir_all(&directory).expect("创建测试握手目录");
    fs::write(
        directory.join("ready"),
        format!("{} {stage}", std::process::id()),
    )
    .expect("写入测试阶段握手");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
    while !directory.join("resume").exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// 仓库操作错误。
#[derive(Debug, Error)]
pub enum CasError {
    /// 文件系统操作失败。
    #[error("CAS 文件操作失败：{0}")]
    Io(#[from] io::Error),
    /// 哈希格式非法。
    #[error("无效的 BLAKE3 哈希：{0}")]
    InvalidHash(String),
    /// 制品清单包含绝对路径或路径穿越。
    #[error("不安全的制品相对路径：{0}")]
    UnsafePath(PathBuf),
    /// 制品文件校验失败。
    #[error("制品文件校验失败：{0}")]
    Integrity(PathBuf),
    /// 互斥锁被毒化。
    #[error("CAS 操作锁不可用")]
    LockPoisoned,
    /// 工具包或安装事务无效。
    #[error("工具包安装失败：{0}")]
    Package(String),
    /// 制品签名缺失、未受信任或校验失败。
    #[error("制品签名验证失败：{0}")]
    Signature(String),
}

/// 制品中的单个文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactFile {
    /// 相对制品根目录的路径。
    pub path: PathBuf,
    /// 文件 BLAKE3 十六进制哈希。
    pub hash: String,
    /// 文件长度。
    pub size: u64,
    /// 物化后是否可执行。
    pub executable: bool,
}

/// 已入库的制品描述。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactManifest {
    /// 文件条目。
    pub files: Vec<ArtifactFile>,
}

/// 制品清单签名；签名为 Ed25519 输出的 128 位十六进制文本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactSignature {
    /// 受信任公钥配置中的 key ID。
    pub key_id: String,
    /// 对规范化制品清单字节的签名。
    pub signature: String,
}

/// 本地制品签名信任策略。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SignaturePolicy {
    /// key ID 到 Ed25519 公钥十六进制字节的映射。
    pub trusted_keys: HashMap<String, String>,
    /// 是否拒绝没有签名的制品。
    pub require_signature: bool,
}

impl ArtifactManifest {
    /// 返回签名使用的稳定 JSON 字节，文件按相对路径排序。
    ///
    /// # Errors
    /// 清单含重复路径、不安全路径或 JSON 序列化失败时返回错误。
    pub fn signing_bytes(&self) -> Result<Vec<u8>, CasError> {
        let mut canonical = self.clone();
        for file in &mut canonical.files {
            validate_relative_path(&file.path)?;
            // 签名字节使用 '/'，避免同一包在 Windows/Unix 上因 PathBuf 序列化不同而漂移。
            let portable = file
                .path
                .components()
                .map(|part| {
                    part.as_os_str()
                        .to_str()
                        .filter(|value| !value.contains('\u{005c}'))
                        .ok_or_else(|| CasError::UnsafePath(file.path.clone()))
                })
                .collect::<Result<Vec<_>, _>>()?
                .join("/");
            file.path = PathBuf::from(portable);
        }
        canonical
            .files
            .sort_by(|left, right| left.path.cmp(&right.path));
        let mut previous: Option<&Path> = None;
        for file in &canonical.files {
            validate_relative_path(&file.path)?;
            if previous == Some(file.path.as_path()) {
                return Err(CasError::Package(format!(
                    "签名清单重复路径：{}",
                    file.path.display()
                )));
            }
            previous = Some(&file.path);
        }
        serde_json::to_vec(&canonical).map_err(|error| CasError::Package(error.to_string()))
    }
}

/// 内容寻址仓库。
pub struct CasStore {
    root: PathBuf,
    writes: Mutex<()>,
}

/// 通过操作系统文件锁协调多个 HUB CLI 进程。
///
/// 锁文件保留在磁盘上；进程正常退出或崩溃时由操作系统释放句柄锁。
pub struct ProcessLock(File);
impl ProcessLock {
    /// 对指定锁文件获取独占锁。
    ///
    /// # Errors
    /// 锁文件无法创建或操作系统锁失败时返回错误。
    pub fn acquire(path: impl AsRef<Path>) -> Result<Self, CasError> {
        if let Some(parent) = path.as_ref().parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        fs4::FileExt::lock(&file)?;
        Ok(Self(file))
    }
}
impl Drop for ProcessLock {
    fn drop(&mut self) {
        let _ = fs4::FileExt::unlock(&self.0);
    }
}

impl CasStore {
    /// 打开或创建仓库。
    ///
    /// # Errors
    /// 创建目录失败时返回 IO 错误。
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, CasError> {
        let root = root.into();
        fs::create_dir_all(root.join("objects"))?;
        fs::create_dir_all(root.join("tmp"))?;
        Ok(Self {
            root,
            writes: Mutex::new(()),
        })
    }

    /// 返回仓库根路径。
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn lock_cross_process(&self) -> Result<File, CasError> {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join(".cas.lock"))?;
        fs4::FileExt::lock(&lock)?;
        Ok(lock)
    }

    /// 将目录中的普通文件写入 CAS，拒绝符号链接。
    ///
    /// # Errors
    /// 目录不可读、对象写入失败或遇到符号链接时返回错误。
    pub fn ingest_directory(&self, root: impl AsRef<Path>) -> Result<ArtifactManifest, CasError> {
        let _lease = self.protect()?;
        let root = root.as_ref();
        let mut files = Vec::new();
        ingest_tree(self, root, root, &mut files)?;
        files.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(ArtifactManifest { files })
    }

    /// 校验并原子安装本地工具包到 `<tools_root>/<id>/<version>`。
    ///
    /// 物化先进入同卷暂存目录，全部成功后通过目录改名提交；失败会移除暂存目录。
    ///
    /// # Errors
    /// 清单无效、目标版本已存在、制品损坏或文件系统操作失败时返回错误。
    pub fn install_directory(
        &self,
        package_root: impl AsRef<Path>,
        tools_root: impl AsRef<Path>,
    ) -> Result<hub_protocol::ToolManifest, CasError> {
        self.install_directory_with_policy(package_root, tools_root, &SignaturePolicy::default())
    }

    /// 应用受信任密钥和签名要求，校验清单旁的 `hub.artifact.sig.json` 后安装。
    ///
    /// # Errors
    /// 清单无效、签名缺失/无效、目标版本已存在、制品损坏或文件系统操作失败时返回错误。
    pub fn install_directory_with_policy(
        &self,
        package_root: impl AsRef<Path>,
        tools_root: impl AsRef<Path>,
        policy: &SignaturePolicy,
    ) -> Result<hub_protocol::ToolManifest, CasError> {
        let _lease = self.protect()?;
        let package_root = package_root.as_ref();
        let manifest = hub_protocol::load_tool_manifest(package_root.join("hub.tool.toml"))
            .map_err(|error| CasError::Package(error.to_string()))?;
        let mut artifact = self.ingest_directory(package_root)?;
        artifact.files.retain(|file| {
            file.path != Path::new("hub.artifact.sig.json")
                && file.path != Path::new("hub.artifact.json")
        });
        let descriptor = package_root.join("hub.artifact.json");
        if descriptor.is_file() {
            let claimed: ArtifactManifest = serde_json::from_slice(&fs::read(&descriptor)?)
                .map_err(|_| CasError::Package("制品清单格式无效".into()))?;
            // Windows 不提供 Unix 执行位；仍按签名元数据保留其含义。
            #[cfg(windows)]
            for file in &mut artifact.files {
                if let Some(expected) = claimed.files.iter().find(|item| item.path == file.path) {
                    file.executable = expected.executable;
                }
            }
            if artifact.signing_bytes()? != claimed.signing_bytes()? {
                return Err(CasError::Package("制品清单与归档实际文件不一致".into()));
            }
        }
        let signature_path = package_root.join("hub.artifact.sig.json");
        let signature = if signature_path.is_file() {
            Some(
                serde_json::from_slice::<ArtifactSignature>(&fs::read(&signature_path)?)
                    .map_err(|error| CasError::Signature(error.to_string()))?,
            )
        } else {
            None
        };
        self.verify_signature(&artifact, signature.as_ref(), policy)?;
        for file in &artifact.files {
            self.verify(&file.hash, Some(file.size))?;
        }
        let id_path = Path::new(&manifest.tool.id);
        if id_path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
            || manifest.tool.id.contains('\\')
            || manifest.tool.version.contains(['/', '\\'])
        {
            return Err(CasError::UnsafePath(id_path.to_owned()));
        }
        let target = tools_root
            .as_ref()
            .join(&manifest.tool.id)
            .join(&manifest.tool.version);
        if target.exists() {
            return Err(CasError::Package(format!(
                "版本已安装：{} {}",
                manifest.tool.id, manifest.tool.version
            )));
        }
        let parent = target
            .parent()
            .ok_or_else(|| CasError::UnsafePath(target.clone()))?;
        fs::create_dir_all(parent)?;
        let staging = parent.join(format!(".staging-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&staging)?;
        let result = (|| {
            self.materialize(&artifact, &staging)?;
            #[cfg(feature = "test-hooks")]
            test_checkpoint("directory-materialized");
            let bytes = serde_json::to_vec_pretty(&artifact)
                .map_err(|error| CasError::Package(error.to_string()))?;
            fs::write(staging.join("hub.artifact.json"), bytes)?;
            #[cfg(feature = "test-hooks")]
            test_checkpoint("cas-root-written");
            fs::rename(&staging, &target)?;
            Ok::<(), CasError>(())
        })();
        if result.is_err() && staging.exists() {
            let _ = fs::remove_dir_all(&staging);
        }
        result?;
        Ok(manifest)
    }

    /// 按本地 trust store 验证制品清单签名。
    ///
    /// # Errors
    /// 签名缺失但策略要求签名、key 未受信任或 Ed25519 验证失败时返回错误。
    pub fn verify_signature(
        &self,
        manifest: &ArtifactManifest,
        signature: Option<&ArtifactSignature>,
        policy: &SignaturePolicy,
    ) -> Result<(), CasError> {
        let Some(signature) = signature else {
            return if policy.require_signature {
                Err(CasError::Signature("策略要求签名，但制品没有签名".into()))
            } else {
                Ok(())
            };
        };
        let public_key = policy.trusted_keys.get(&signature.key_id).ok_or_else(|| {
            CasError::Signature(format!("不受信任的 key ID：{}", signature.key_id))
        })?;
        let public_key_bytes = decode_hex::<32>(public_key)
            .map_err(|error| CasError::Signature(format!("公钥格式无效：{error}")))?;
        let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
            .map_err(|error| CasError::Signature(format!("公钥无效：{error}")))?;
        let signature_bytes = decode_hex::<64>(&signature.signature)
            .map_err(|error| CasError::Signature(format!("签名格式无效：{error}")))?;
        let signature = Signature::from_bytes(&signature_bytes);
        if verifying_key
            .verify(&manifest.signing_bytes()?, &signature)
            .is_ok()
        {
            return Ok(());
        }
        // 兼容此前 Windows 已生成的本机分隔符签名；新签名统一使用可移植格式。
        let mut legacy = manifest.clone();
        legacy
            .files
            .sort_by(|left, right| left.path.cmp(&right.path));
        let legacy =
            serde_json::to_vec(&legacy).map_err(|error| CasError::Signature(error.to_string()))?;
        verifying_key
            .verify(&legacy, &signature)
            .map_err(|_| CasError::Signature("Ed25519 签名不匹配".into()))
    }

    /// 流式写入一个文件并返回内容哈希与大小。相同内容只保存一份。
    ///
    /// # Errors
    /// 读取、写入或原子安装失败时返回 IO 错误。
    pub fn put(&self, source: impl AsRef<Path>) -> Result<(String, u64), CasError> {
        let _lease = self.protect()?;
        let source = source.as_ref();
        let temporary = self
            .root
            .join("tmp")
            .join(format!("{}.part", uuid::Uuid::new_v4()));
        let mut input = File::open(source)?;
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let mut hasher = blake3::Hasher::new();
        let mut size = 0_u64;
        let mut buffer = vec![0_u8; 64 * 1024].into_boxed_slice();
        let result = (|| -> Result<(String, u64), CasError> {
            loop {
                let count = input.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                output.write_all(&buffer[..count])?;
                hasher.update(&buffer[..count]);
                size = size.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
            }
            output.sync_all()?;
            #[cfg(feature = "test-hooks")]
            test_checkpoint("cas-object-written");
            let hash = hasher.finalize().to_hex().to_string();
            let _guard = self.writes.lock().map_err(|_| CasError::LockPoisoned)?;
            let _process_guard = self.lock_cross_process()?;
            let destination = self.object_path(&hash)?;
            let parent = destination
                .parent()
                .ok_or_else(|| CasError::InvalidHash(hash.clone()))?;
            fs::create_dir_all(parent)?;
            if self.verify(&hash, Some(size)).is_ok() {
                fs::remove_file(&temporary)?;
            } else if let Err(error) = fs::rename(&temporary, &destination) {
                if self.verify(&hash, Some(size)).is_ok() {
                    fs::remove_file(&temporary)?;
                } else {
                    return Err(CasError::Io(error));
                }
            }
            #[cfg(feature = "test-hooks")]
            test_checkpoint("cas-object-published");
            Ok((hash, size))
        })();
        if temporary.exists() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    /// 校验一个哈希对应对象的长度和内容。
    ///
    /// # Errors
    /// 哈希无效、对象缺失或内容不匹配时返回错误。
    pub fn verify(&self, hash: &str, expected_size: Option<u64>) -> Result<(), CasError> {
        let _lease = self.protect()?;
        let path = self.object_path(hash)?;
        let mut file = File::open(&path)?;
        let mut hasher = blake3::Hasher::new();
        let mut size = 0_u64;
        let mut buffer = vec![0_u8; 64 * 1024].into_boxed_slice();
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
            size = size.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
        }
        if hasher.finalize().to_hex().as_str() != hash
            || expected_size.is_some_and(|expected| expected != size)
        {
            return Err(CasError::Integrity(path));
        }
        Ok(())
    }

    /// 从对象物化制品文件；优先硬链接，失败时复制。
    ///
    /// # Errors
    /// 相对路径不安全或文件系统操作失败时返回错误。
    pub fn materialize(
        &self,
        manifest: &ArtifactManifest,
        target: impl AsRef<Path>,
    ) -> Result<(), CasError> {
        let _lease = self.protect()?;
        transfer::validate_artifact(manifest, &transfer::TransferLimits::default())?;
        let target = target.as_ref();
        ensure_plain_directory(target)?;
        for entry in &manifest.files {
            validate_relative_path(&entry.path)?;
            let source = self.object_path(&entry.hash)?;
            self.verify(&entry.hash, Some(entry.size))?;
            let destination = target.join(&entry.path);
            if let Some(parent) = destination.parent() {
                ensure_plain_directory(parent)?;
            }
            if destination.symlink_metadata().is_ok() {
                return Err(CasError::Package("物化目标已存在，拒绝覆盖".into()));
            }
            link_or_copy(&source, &destination, entry.executable, |a, b| {
                fs::hard_link(a, b)
            })?;
            set_executable(&destination, entry.executable)?;
        }
        Ok(())
    }

    /// 从引用清单集合执行垃圾回收，返回删除的对象数。
    ///
    /// # Errors
    /// 清单 JSON、对象目录读取或删除失败时返回错误。
    pub fn collect_garbage(&self, roots: &[ArtifactManifest]) -> Result<usize, CasError> {
        let _lease = self.gc_exclusive()?;
        self.collect_garbage_locked(roots)
    }

    fn collect_garbage_locked(&self, roots: &[ArtifactManifest]) -> Result<usize, CasError> {
        let _guard = self.writes.lock().map_err(|_| CasError::LockPoisoned)?;
        let _process_guard = self.lock_cross_process()?;
        for root in roots {
            transfer::validate_artifact(root, &transfer::TransferLimits::default())?;
        }
        #[cfg(feature = "test-hooks")]
        test_checkpoint("cas-gc-locked");
        let reachable: HashSet<&str> = roots
            .iter()
            .flat_map(|manifest| manifest.files.iter().map(|file| file.hash.as_str()))
            .collect();
        let object_root = self.root.join("objects");
        let mut removed = 0;
        for prefix in fs::read_dir(object_root)? {
            let prefix = prefix?;
            if !prefix.file_type()?.is_dir() {
                continue;
            }
            for object in fs::read_dir(prefix.path())? {
                let object = object?;
                let hash = object.file_name().to_string_lossy().into_owned();
                if !reachable.contains(hash.as_str()) {
                    fs::remove_file(object.path())?;
                    removed += 1;
                    #[cfg(feature = "test-hooks")]
                    test_checkpoint("cas-gc-object-removed");
                }
            }
            if fs::read_dir(prefix.path())?.next().is_none() {
                fs::remove_dir(prefix.path())?;
            }
        }
        Ok(removed)
    }

    /// 验证仓库内全部对象的哈希与大小，返回对象数。
    ///
    /// # Errors
    /// 对象目录不可读、对象损坏或哈希名称非法时返回错误。
    pub fn verify_all(&self) -> Result<usize, CasError> {
        let _lease = self.protect()?;
        let mut checked = 0;
        for prefix in fs::read_dir(self.root.join("objects"))? {
            let prefix = prefix?;
            if !prefix.file_type()?.is_dir() {
                continue;
            }
            for object in fs::read_dir(prefix.path())? {
                let object = object?;
                let hash = object.file_name().to_string_lossy().into_owned();
                self.verify(&hash, None)?;
                checked += 1;
            }
        }
        Ok(checked)
    }

    /// 从已物化工具版本中的 artifact 清单收集活动根并执行垃圾回收。
    ///
    /// # Errors
    /// 安装目录清单无效或 CAS 清理失败时返回错误。
    pub fn collect_garbage_from_installations(
        &self,
        tools_root: impl AsRef<Path>,
    ) -> Result<usize, CasError> {
        let _lease = self.gc_exclusive()?;
        let mut roots = Vec::new();
        collect_artifact_manifests(tools_root.as_ref(), &mut roots)?;
        self.collect_garbage_locked(&roots)
    }

    fn object_path(&self, hash: &str) -> Result<PathBuf, CasError> {
        if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(CasError::InvalidHash(hash.into()));
        }
        Ok(self.root.join("objects").join(&hash[..2]).join(hash))
    }
}

#[cfg(test)]
fn encode_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut value, byte| {
            let _ = write!(value, "{byte:02x}");
            value
        })
}

fn decode_hex<const N: usize>(value: &str) -> Result<[u8; N], String> {
    if value.len() != N * 2 {
        return Err(format!("需要 {} 个十六进制字符", N * 2));
    }
    if !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("需要 ASCII 十六进制字符".into());
    }
    let mut output = [0_u8; N];
    for (index, byte) in output.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16)
            .map_err(|error| error.to_string())?;
    }
    Ok(output)
}

fn ingest_tree(
    store: &CasStore,
    root: &Path,
    current: &Path,
    files: &mut Vec<ArtifactFile>,
) -> Result<(), CasError> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(CasError::UnsafePath(entry.path()));
        }
        if kind.is_dir() {
            ingest_tree(store, root, &entry.path(), files)?;
        } else if kind.is_file() {
            let source = entry.path();
            let relative = source
                .strip_prefix(root)
                .map_err(|_| CasError::UnsafePath(source.clone()))?;
            validate_relative_path(relative)?;
            let (hash, size) = store.put(&source)?;
            #[cfg(unix)]
            let executable = {
                use std::os::unix::fs::PermissionsExt;
                fs::metadata(&source)?.permissions().mode() & 0o111 != 0
            };
            #[cfg(not(unix))]
            let executable = false;
            files.push(ArtifactFile {
                path: relative.to_owned(),
                hash,
                size,
                executable,
            });
        }
    }
    Ok(())
}

fn collect_artifact_manifests(
    directory: &Path,
    roots: &mut Vec<ArtifactManifest>,
) -> Result<(), CasError> {
    if !directory.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            continue;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                continue;
            }
        }
        if meta.is_dir() {
            collect_artifact_manifests(&path, roots)?;
        } else if entry.file_name() == "hub.artifact.json" {
            let manifest = serde_json::from_slice(&fs::read(path)?)
                .map_err(|error| CasError::Package(error.to_string()))?;
            roots.push(manifest);
        }
    }
    Ok(())
}

fn validate_relative_path(path: &Path) -> Result<(), CasError> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(CasError::UnsafePath(path.to_owned()));
    }
    Ok(())
}

fn ensure_plain_directory(path: &Path) -> Result<(), CasError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        ensure_plain_directory(parent)?;
    }
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => Ok(()),
        Ok(_) => Err(CasError::UnsafePath(path.to_owned())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::create_dir(path)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

fn link_or_copy(
    source: &Path,
    destination: &Path,
    executable: bool,
    link: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<(), CasError> {
    // 硬链接共享 Unix mode；不同执行位必须复制，不能 chmod 共享 blob/其他工具。
    #[cfg(unix)]
    let same_mode = {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(source)?.permissions().mode() & 0o777 == if executable { 0o755 } else { 0o644 }
    };
    #[cfg(not(unix))]
    let same_mode = {
        let _ = executable;
        true
    };
    if !same_mode || link(source, destination).is_err() {
        fs::copy(source, destination)?;
    }
    Ok(())
}

fn set_executable(path: &Path, executable: bool) -> Result<(), CasError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(path)?.permissions();
        permissions.set_mode(if executable { 0o755 } else { 0o644 });
        fs::set_permissions(path, permissions)?;
    }
    #[cfg(windows)]
    {
        let mut permissions = fs::metadata(path)?.permissions();
        permissions.set_readonly(!executable && permissions.readonly());
        fs::set_permissions(path, permissions)?;
    }
    #[cfg(not(any(unix, windows)))]
    let _ = (path, executable);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    #[test]
    fn non_ascii_signature_hex_is_rejected_without_panicking() {
        assert!(decode_hex::<64>(&("a".repeat(125) + "中")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn materialization_rejects_symlink_ancestors_and_preserves_shared_modes() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = temp_dir();
        let outside = root.join("outside/nested");
        fs::create_dir_all(&outside).unwrap();
        symlink(root.join("outside"), root.join("link")).unwrap();
        let store = CasStore::open(root.join("store")).unwrap();
        let source = root.join("payload");
        fs::write(&source, b"shared mode").unwrap();
        let (hash, size) = store.put(source).unwrap();
        let artifact = ArtifactManifest {
            files: vec![
                ArtifactFile {
                    path: "plain".into(),
                    hash: hash.clone(),
                    size,
                    executable: false,
                },
                ArtifactFile {
                    path: "executable".into(),
                    hash: hash.clone(),
                    size,
                    executable: true,
                },
            ],
        };
        assert!(
            store
                .materialize(&artifact, root.join("link/nested"))
                .is_err()
        );
        assert!(fs::read_dir(outside).unwrap().next().is_none());
        store.materialize(&artifact, root.join("output")).unwrap();
        assert_eq!(
            fs::metadata(root.join("output/plain"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o644
        );
        assert_eq!(
            fs::metadata(root.join("output/executable"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o755
        );
        assert_eq!(
            fs::metadata(store.object_path(&hash).unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o644
        );
    }
    #[test]
    fn injected_exdev_copy_fallback_preserves_bytes_and_permissions() {
        let root = temp_dir();
        let source = root.join("source");
        let destination = root.join("destination");
        fs::write(&source, b"copy payload").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&source, fs::Permissions::from_mode(0o644)).unwrap();
        }
        let invoked = std::cell::Cell::new(false);
        link_or_copy(&source, &destination, false, |_, _| {
            invoked.set(true);
            Err(io::Error::new(
                io::ErrorKind::CrossesDevices,
                "injected EXDEV",
            ))
        })
        .unwrap();
        assert!(invoked.get());
        set_executable(&destination, false).unwrap();
        assert_eq!(fs::read(&source).unwrap(), fs::read(&destination).unwrap());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(destination).unwrap().permissions().mode() & 0o777,
                0o644
            );
        }
    }
    #[test]
    fn signature_paths_are_portable_and_legacy_native_signatures_still_verify() {
        let manifest = ArtifactManifest {
            files: vec![ArtifactFile {
                path: PathBuf::from("schemas").join("input.json"),
                hash: "00".repeat(32),
                size: 0,
                executable: false,
            }],
        };
        let bytes = manifest.signing_bytes().unwrap();
        assert!(
            String::from_utf8(bytes.clone())
                .unwrap()
                .contains("schemas/input.json")
        );
        let root =
            std::env::temp_dir().join(format!("signature-portable-{}", uuid::Uuid::new_v4()));
        let store = CasStore::open(root).unwrap();
        let key = SigningKey::from_bytes(&[3; 32]);
        let policy = SignaturePolicy {
            require_signature: true,
            trusted_keys: HashMap::from([(
                "key".into(),
                encode_hex(&key.verifying_key().to_bytes()),
            )]),
        };
        for payload in [bytes, serde_json::to_vec(&manifest).unwrap()] {
            let signature = ArtifactSignature {
                key_id: "key".into(),
                signature: encode_hex(&key.sign(&payload).to_bytes()),
            };
            store
                .verify_signature(&manifest, Some(&signature), &policy)
                .unwrap();
        }
    }
    fn temp_dir() -> PathBuf {
        let path = std::env::temp_dir().join(format!("hub-cas-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn deduplicates_verifies_materializes_and_collects() {
        let root = temp_dir();
        let input = root.join("input");
        fs::write(&input, b"same bytes").unwrap();
        let cas = CasStore::open(root.join("cas")).unwrap();
        let (hash, size) = cas.put(&input).unwrap();
        let (again, _) = cas.put(&input).unwrap();
        assert_eq!(hash, again);
        assert_eq!(fs::read_dir(cas.root().join("objects")).unwrap().count(), 1);
        cas.verify(&hash, Some(size)).unwrap();
        let manifest = ArtifactManifest {
            files: vec![ArtifactFile {
                path: PathBuf::from("bin/tool"),
                hash: hash.clone(),
                size,
                executable: false,
            }],
        };
        let target = root.join("installed");
        cas.materialize(&manifest, &target).unwrap();
        assert_eq!(fs::read(target.join("bin/tool")).unwrap(), b"same bytes");
        assert_eq!(cas.collect_garbage(&[manifest]).unwrap(), 0);
        assert_eq!(cas.collect_garbage(&[]).unwrap(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_path_traversal() {
        assert!(matches!(
            validate_relative_path(Path::new("../escape")),
            Err(CasError::UnsafePath(_))
        ));
    }

    #[test]
    fn process_lock_serializes_separate_store_instances() {
        let root = std::env::temp_dir().join(format!("hub-cas-lock-{}", uuid::Uuid::new_v4()));
        let first = CasStore::open(&root).unwrap();
        let second = CasStore::open(&root).unwrap();
        let held = first.lock_cross_process().unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let _lock = second.lock_cross_process().unwrap();
            sender.send(()).unwrap();
        });

        assert!(
            receiver
                .recv_timeout(std::time::Duration::from_millis(50))
                .is_err()
        );
        drop(held);
        receiver
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        worker.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn verify_detects_corrupted_object_bytes() {
        let root =
            std::env::temp_dir().join(format!("hub-cas-corruption-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("source.bin");
        std::fs::write(&source, b"original bytes").unwrap();
        let cas = CasStore::open(root.join("cas")).unwrap();
        let (hash, size) = cas.put(&source).unwrap();
        std::fs::write(cas.object_path(&hash).unwrap(), b"corrupted bytes").unwrap();

        assert!(matches!(
            cas.verify(&hash, Some(size)),
            Err(CasError::Integrity(_))
        ));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn artifact_signature_requires_a_trusted_key_and_rejects_tampering() {
        let root = temp_dir();
        let package = root.join("package");
        fs::create_dir_all(&package).unwrap();
        fs::write(package.join("main.exe"), b"signed bytes").unwrap();
        fs::write(
            package.join("hub.tool.toml"),
            "[tool]\nid = \"com.example.signed\"\nname = \"Signed\"\nversion = \"1.0.0\"\n[runtime]\nkind = \"exe\"\nentry = \"main.exe\"\nmode = \"daemon\"\n",
        )
        .unwrap();
        let cas = CasStore::open(root.join("cas")).unwrap();
        let artifact = cas.ingest_directory(&package).unwrap();
        let signing_key = SigningKey::from_bytes(&[7; 32]);
        let signature = ArtifactSignature {
            key_id: "test-key".into(),
            signature: encode_hex(
                &signing_key
                    .sign(&artifact.signing_bytes().unwrap())
                    .to_bytes(),
            ),
        };
        let policy = SignaturePolicy {
            trusted_keys: HashMap::from([(
                "test-key".into(),
                encode_hex(&signing_key.verifying_key().to_bytes()),
            )]),
            require_signature: true,
        };
        cas.verify_signature(&artifact, Some(&signature), &policy)
            .unwrap();
        let mut tampered = artifact;
        tampered.files[0].size += 1;
        assert!(matches!(
            cas.verify_signature(&tampered, Some(&signature), &policy),
            Err(CasError::Signature(_))
        ));
        assert!(matches!(
            cas.verify_signature(&tampered, None, &policy),
            Err(CasError::Signature(_))
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn installation_verifies_signed_manifest_before_materializing() {
        let root = temp_dir();
        let package = root.join("package");
        fs::create_dir_all(&package).unwrap();
        fs::write(package.join("main.exe"), b"trusted payload").unwrap();
        fs::write(
            package.join("hub.tool.toml"),
            "[tool]\nid = \"com.example.signed\"\nname = \"Signed\"\nversion = \"1.0.0\"\n[runtime]\nkind = \"exe\"\nentry = \"main.exe\"\nmode = \"daemon\"\n",
        )
        .unwrap();
        let cas = CasStore::open(root.join("cas")).unwrap();
        let artifact = cas.ingest_directory(&package).unwrap();
        let signing_key = SigningKey::from_bytes(&[19; 32]);
        let signature = ArtifactSignature {
            key_id: "release-2026".into(),
            signature: encode_hex(
                &signing_key
                    .sign(&artifact.signing_bytes().unwrap())
                    .to_bytes(),
            ),
        };
        fs::write(
            package.join("hub.artifact.sig.json"),
            serde_json::to_vec(&signature).unwrap(),
        )
        .unwrap();
        let policy = SignaturePolicy {
            trusted_keys: HashMap::from([(
                signature.key_id.clone(),
                encode_hex(&signing_key.verifying_key().to_bytes()),
            )]),
            require_signature: true,
        };
        let tools = root.join("tools");
        cas.install_directory_with_policy(&package, &tools, &policy)
            .unwrap();
        assert!(tools.join("com.example.signed/1.0.0/main.exe").is_file());
        // 旧签名包没有ui字段；新类型读取不能改写原TOML/CAS描述符/签名字节。
        let installed_manifest = tools.join("com.example.signed/1.0.0/hub.tool.toml");
        assert!(
            hub_protocol::load_tool_manifest(&installed_manifest)
                .unwrap()
                .ui
                .is_empty()
        );
        assert_eq!(
            fs::read(&installed_manifest).unwrap(),
            fs::read(package.join("hub.tool.toml")).unwrap()
        );
        let after: ArtifactManifest = serde_json::from_slice(
            &fs::read(tools.join("com.example.signed/1.0.0/hub.artifact.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            artifact.signing_bytes().unwrap(),
            after.signing_bytes().unwrap()
        );
        cas.verify_signature(&after, Some(&signature), &policy)
            .unwrap();

        fs::write(package.join("main.exe"), b"tampered payload").unwrap();
        let rejected =
            cas.install_directory_with_policy(&package, root.join("tampered-tools"), &policy);
        assert!(matches!(rejected, Err(CasError::Signature(_))));
        assert!(
            !root
                .join("tampered-tools/com.example.signed/1.0.0")
                .exists()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn installs_local_package_atomically_and_rejects_duplicate_version() {
        let root = temp_dir();
        let package = root.join("package");
        fs::create_dir_all(package.join("schemas")).unwrap();
        fs::write(
            package.join("hub.tool.toml"),
            "[tool]\nid = \"com.example.local\"\nname = \"Local\"\nversion = \"1.0.0\"\n\n[runtime]\nkind = \"exe\"\nentry = \"main.exe\"\nmode = \"daemon\"\n\n[[provides]]\nname = \"run\"\ninput = \"schemas/in.json\"\noutput = \"schemas/out.json\"\n",
        )
        .unwrap();
        fs::write(package.join("main.exe"), b"executable").unwrap();
        fs::write(package.join("schemas/in.json"), b"{\"type\":\"object\"}").unwrap();
        fs::write(package.join("schemas/out.json"), b"{\"type\":\"object\"}").unwrap();
        let cas = CasStore::open(root.join("cas")).unwrap();
        let tools = root.join("tools");
        let installed = cas.install_directory(&package, &tools).unwrap();
        let destination = tools.join(&installed.tool.id).join(&installed.tool.version);
        assert_eq!(
            fs::read(destination.join("main.exe")).unwrap(),
            b"executable"
        );
        assert!(destination.join("hub.artifact.json").is_file());
        assert!(cas.install_directory(&package, &tools).is_err());
        assert_eq!(
            fs::read_dir(tools.join(&installed.tool.id))
                .unwrap()
                .count(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }
}

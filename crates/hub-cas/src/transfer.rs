//! HUB CAS v1：tar.zst 中的版本清单与去重 blob；与来源源码归档分别处理。
use crate::{ArtifactManifest, ArtifactSignature, CasError, CasStore, SignaturePolicy};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
};

/// 所有数值都是硬上限，调用方可按可信来源设置更小的边界。
#[derive(Clone, Debug)]
pub struct TransferLimits {
    /// 清单文件数。
    pub max_files: usize,
    /// 单个 blob 的解压后字节数。
    pub max_blob_bytes: u64,
    /// 清单全部文件的解压后总字节数；重复内容的不同路径也计入。
    pub max_total_bytes: u64,
    /// JSON 描述字节数。
    pub max_manifest_bytes: u64,
    /// 输入压缩归档字节数。
    pub max_archive_bytes: u64,
}
impl Default for TransferLimits {
    fn default() -> Self {
        Self {
            max_files: 100_000,
            max_blob_bytes: 1 << 30,
            max_total_bytes: 8 << 30,
            max_manifest_bytes: 16 << 20,
            max_archive_bytes: (8 << 30) + (64 << 20),
        }
    }
}

/// 已有制品描述与签名的版本化传输封装，不是新的协议合同。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferManifest {
    /// 固定 hub-cas。
    pub format: String,
    /// 当前为 1；未知版本拒绝。
    pub version: u32,
    /// 实际 payload，不含自我描述与签名 sidecar。
    pub artifact: ArtifactManifest,
    /// 对 artifact 的既有 Ed25519 签名。
    pub signature: Option<ArtifactSignature>,
}
impl TransferManifest {
    /// 从已有制品生成使用可移植路径的 v1 封装。
    /// # Errors
    /// 制品路径不安全或清单不能序列化时返回错误。
    pub fn new(
        artifact: &ArtifactManifest,
        signature: Option<ArtifactSignature>,
    ) -> Result<Self, CasError> {
        Ok(Self {
            format: "hub-cas".into(),
            version: 1,
            artifact: serde_json::from_slice(&artifact.signing_bytes()?).map_err(invalid)?,
            signature,
        })
    }
}

/// 网络层自备鉴权/重定向与超时，CAS 负责限额、校验及缺失对象选择。
pub trait ArtifactFetcher {
    /// # Errors
    /// 远端清单不可读时返回错误。
    fn manifest(&mut self) -> Result<Box<dyn Read + '_>, CasError>;
    /// 只会为缺失或损坏对象调用；hash 已严格验证。
    /// # Errors
    /// 远端对象不可读时返回错误。
    fn object(&mut self, hash: &str) -> Result<Box<dyn Read + '_>, CasError>;
}

fn invalid(error: impl std::fmt::Display) -> CasError {
    CasError::Package(error.to_string())
}
fn reject(message: &str) -> CasError {
    CasError::Package(message.into())
}

/// 校验完整相对路径集合、冲突、哈希及数量/解压尺寸；不读取对象。
/// # Errors
/// 不安全路径、重复/父子冲突、非法哈希或超出限额时返回错误。
pub fn validate_artifact(
    artifact: &ArtifactManifest,
    limits: &TransferLimits,
) -> Result<(), CasError> {
    if artifact.files.len() > limits.max_files {
        return Err(reject("制品文件数超过限额"));
    }
    let mut paths = HashSet::new();
    let mut blobs = BTreeMap::new();
    let mut total = 0_u64;
    for file in &artifact.files {
        let raw = file
            .path
            .to_str()
            .ok_or_else(|| reject("制品路径不是 UTF-8"))?;
        // 兼容已有 Windows descriptor 分隔符，传输 JSON 另外严格要求 '/'。
        let portable = raw.replace('\\', "/");
        if portable.is_empty()
            || portable.len() > 4096
            || portable.contains(':')
            || portable.starts_with('/')
        {
            return Err(CasError::UnsafePath(file.path.clone()));
        }
        for part in portable.split('/') {
            let stem = part
                .split('.')
                .next()
                .unwrap_or_default()
                .to_ascii_uppercase();
            if part.is_empty()
                || matches!(part, "." | "..")
                || part.len() > 255
                || part.ends_with(['.', ' '])
                || part
                    .chars()
                    .any(|ch| ch.is_control() || "<>\"|?*".contains(ch))
                || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.len() == 4
                    && matches!(stem.as_bytes()[3], b'1'..=b'9'))
            {
                return Err(CasError::UnsafePath(file.path.clone()));
            }
        }
        let key = portable.to_lowercase();
        if !paths.insert(key) {
            return Err(reject("制品路径重复或大小写冲突"));
        }
        if file.hash.len() != 64
            || !file
                .hash
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(CasError::InvalidHash(file.hash.clone()));
        }
        if file.size > limits.max_blob_bytes {
            return Err(reject("制品单对象超过限额"));
        }
        total = total
            .checked_add(file.size)
            .ok_or_else(|| reject("制品总大小溢出"))?;
        if blobs
            .insert(&file.hash, file.size)
            .is_some_and(|size| size != file.size)
        {
            return Err(reject("同一对象的长度冲突"));
        }
    }
    for path in &paths {
        let mut parent = path.as_str();
        while let Some((prefix, _)) = parent.rsplit_once('/') {
            if paths.contains(prefix) {
                return Err(reject("制品文件与父目录冲突"));
            }
            parent = prefix;
        }
    }
    if total > limits.max_total_bytes {
        return Err(reject("制品总大小超过限额"));
    }
    Ok(())
}

fn blob_sizes(manifest: &TransferManifest) -> BTreeMap<&str, u64> {
    manifest
        .artifact
        .files
        .iter()
        .map(|file| (file.hash.as_str(), file.size))
        .collect()
}

fn checked_manifest(bytes: &[u8], limits: &TransferLimits) -> Result<TransferManifest, CasError> {
    // 不接受链接类型或未知文件字段；避免把其他归档合同静默解释为普通文件。
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireFile {
        path: String,
        hash: String,
        size: u64,
        executable: bool,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireArtifact {
        files: Vec<WireFile>,
    }
    let manifest: TransferManifest = serde_json::from_slice(bytes).map_err(invalid)?;
    let json: serde_json::Value = serde_json::from_slice(bytes).map_err(invalid)?;
    let wire: WireArtifact = serde_json::from_value(json["artifact"].clone()).map_err(invalid)?;
    for file in wire.files {
        if file.path.contains('\\') {
            return Err(reject("传输路径必须使用 '/'"));
        }
        let _ = (file.hash, file.size, file.executable);
    }
    if manifest.format != "hub-cas" || manifest.version != 1 {
        return Err(reject("不支持的 CAS 传输格式或版本"));
    }
    validate_artifact(&manifest.artifact, limits)?;
    if manifest.artifact.files.iter().any(|file| {
        matches!(
            file.path.to_str(),
            Some("hub.artifact.json" | "hub.artifact.sig.json")
        )
    }) {
        return Err(reject("传输 payload 不能包含自我描述/签名 sidecar"));
    }
    Ok(manifest)
}

fn read_bounded(reader: impl Read, maximum: u64) -> Result<Vec<u8>, CasError> {
    let mut bytes = Vec::new();
    reader
        .take(maximum.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > maximum {
        return Err(reject("描述超过字节限额"));
    }
    Ok(bytes)
}

impl CasStore {
    /// 读取远端清单，验证签名后仅获取缺失/损坏 blob；成功不代表已安装/已发布根。
    /// 调用方需持有共享使用保护覆盖后续根发布窗口。
    /// # Errors
    /// 远端不可读、清单/签名/内容或限额无效时返回错误。
    pub fn fetch_artifact(
        &self,
        fetcher: &mut impl ArtifactFetcher,
        policy: &SignaturePolicy,
        limits: &TransferLimits,
    ) -> Result<TransferManifest, CasError> {
        let _lease = self.protect()?;
        let bytes = read_bounded(fetcher.manifest()?, limits.max_manifest_bytes)?;
        let manifest = checked_manifest(&bytes, limits)?;
        self.verify_signature(&manifest.artifact, manifest.signature.as_ref(), policy)?;
        for (hash, size) in blob_sizes(&manifest) {
            if self.verify(hash, Some(size)).is_err() {
                self.receive_object(fetcher.object(hash)?, hash, size)?;
            }
        }
        Ok(manifest)
    }

    fn receive_object(&self, reader: impl Read, hash: &str, size: u64) -> Result<(), CasError> {
        let temporary = self
            .root
            .join("tmp")
            .join(format!("transfer-{}.part", uuid::Uuid::new_v4()));
        let result = (|| {
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            let mut reader = reader.take(size.saturating_add(1));
            let mut hasher = blake3::Hasher::new();
            let mut count = 0_u64;
            let mut buffer = vec![0_u8; 65_536].into_boxed_slice();
            loop {
                let read = reader.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                output.write_all(&buffer[..read])?;
                hasher.update(&buffer[..read]);
                count = count.saturating_add(read as u64);
            }
            output.sync_all()?;
            drop(output);
            if count != size {
                return Err(reject("传输对象长度不匹配"));
            }
            if hasher.finalize().to_hex().as_str() != hash {
                return Err(reject("传输对象哈希不匹配"));
            }
            let (actual, actual_size) = self.put(&temporary)?;
            if actual != hash || actual_size != size {
                return Err(reject("传输对象哈希不匹配"));
            }
            Ok(())
        })();
        let _ = fs::remove_file(&temporary);
        result
    }

    /// 导出 hub-cas.json 和 blobs/<hash> 普通文件组成的 tar.zst，重复 blob 只写一次。
    /// # Errors
    /// 清单、对象校验、限额或输出失败时返回错误。
    pub fn export_archive(
        &self,
        manifest: &TransferManifest,
        writer: impl Write,
        limits: &TransferLimits,
    ) -> Result<(), CasError> {
        let _lease = self.protect()?;
        let bytes = serde_json::to_vec(manifest).map_err(invalid)?;
        if bytes.len() as u64 > limits.max_manifest_bytes {
            return Err(reject("描述超过字节限额"));
        }
        let checked = checked_manifest(&bytes, limits)?;
        for (hash, size) in blob_sizes(&checked) {
            self.verify(hash, Some(size))?;
        }
        let encoder = zstd::stream::write::Encoder::new(
            BoundedWriter {
                writer,
                remaining: limits.max_archive_bytes,
            },
            3,
        )?;
        let mut archive = tar::Builder::new(encoder);
        append(
            &mut archive,
            "hub-cas.json",
            bytes.len() as u64,
            bytes.as_slice(),
        )?;
        for (hash, size) in blob_sizes(&checked) {
            append(
                &mut archive,
                &format!("blobs/{hash}"),
                size,
                File::open(self.object_path(hash)?)?,
            )?;
        }
        archive.into_inner()?.finish()?;
        Ok(())
    }

    /// 流式导入 v1 tar.zst；只在全部条目/签名/对象通过后返回可物化描述。
    /// # Errors
    /// 越界/重复/链接/未知对象、内容损坏、截断、签名或限额无效时返回错误。
    pub fn import_archive(
        &self,
        reader: impl Read,
        policy: &SignaturePolicy,
        limits: &TransferLimits,
    ) -> Result<TransferManifest, CasError> {
        let _lease = self.protect()?;
        let compressed = reader.take(limits.max_archive_bytes.saturating_add(1));
        let mut decoder = zstd::stream::read::Decoder::new(compressed)?;
        decoder.window_log_max(27)?;
        let maximum = limits
            .max_total_bytes
            .saturating_add(limits.max_manifest_bytes)
            .saturating_add((limits.max_files as u64).saturating_mul(1024))
            .saturating_add(16_384);
        let mut archive = tar::Archive::new(decoder.take(maximum.saturating_add(1)));
        let mut entries = archive.entries()?.raw(true);
        let mut first = entries
            .next()
            .ok_or_else(|| reject("归档缺少 CAS 描述"))??;
        if !first.header().entry_type().is_file()
            || first.path()?.as_ref() != Path::new("hub-cas.json")
        {
            return Err(reject("CAS 归档首项必须为普通 hub-cas.json"));
        }
        if first.size() > limits.max_manifest_bytes {
            return Err(reject("描述超过字节限额"));
        }
        let manifest = checked_manifest(
            &read_bounded(&mut first, limits.max_manifest_bytes)?,
            limits,
        )?;
        self.verify_signature(&manifest.artifact, manifest.signature.as_ref(), policy)?;
        drop(first);
        let expected = blob_sizes(&manifest);
        let mut seen = HashSet::new();
        for item in entries {
            let mut entry = item?;
            if !entry.header().entry_type().is_file() {
                return Err(reject("CAS 归档拒绝链接/目录/特殊条目"));
            }
            let path = entry.path()?.into_owned();
            let hash = path
                .to_str()
                .and_then(|path| path.strip_prefix("blobs/"))
                .ok_or_else(|| reject("CAS 归档对象路径无效"))?;
            let size = expected
                .get(hash)
                .ok_or_else(|| reject("CAS 归档含未声明对象"))?;
            if !seen.insert(hash.to_owned()) || entry.size() != *size {
                return Err(reject("CAS 归档对象重复或长度不符"));
            }
            self.receive_object(&mut entry, hash, *size)?;
        }
        if seen.len() != expected.len() {
            return Err(reject("CAS 归档缺少对象"));
        }
        let mut remainder = archive.into_inner();
        let mut buffer = [0_u8; 8192];
        loop {
            let count = remainder.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            if buffer[..count].iter().any(|byte| *byte != 0) {
                return Err(reject("CAS 归档含额外尾部数据"));
            }
        }
        if remainder.limit() == 0 {
            return Err(reject("CAS 归档解压超过限额"));
        }
        let decoder = remainder.into_inner();
        let mut compressed = decoder.finish();
        // finish 返回 BufReader；读取剩余压缩字节使输入上限也覆盖尾部/拼接帧。
        io::copy(&mut compressed, &mut io::sink())?;
        if compressed.into_inner().limit() == 0 {
            return Err(reject("CAS 压缩输入超过限额"));
        }
        Ok(manifest)
    }
}

struct BoundedWriter<W> {
    writer: W,
    remaining: u64,
}
impl<W: Write> Write for BoundedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() as u64 > self.remaining {
            return Err(io::Error::other("压缩输出超过限额"));
        }
        let count = self.writer.write(bytes)?;
        self.remaining -= count as u64;
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

fn append<W: Write>(
    archive: &mut tar::Builder<W>,
    path: &str,
    size: u64,
    reader: impl Read,
) -> Result<(), CasError> {
    let mut header = tar::Header::new_gnu();
    header.set_size(size);
    header.set_mode(0o644);
    header.set_cksum();
    archive.append_data(&mut header, path, reader)?;
    Ok(())
}

/// 只读首个 tar header 识别 CAS 封装；不解包、不把未验证内容作为制品。
/// # Errors
/// zstd 解码或 header 无效时返回错误。
pub fn is_transfer_archive(reader: impl Read) -> Result<bool, CasError> {
    let mut decoder = zstd::stream::read::Decoder::new(reader)?;
    decoder.window_log_max(27)?;
    let mut header = [0_u8; 512];
    decoder.read_exact(&mut header)?;
    Ok(tar::Header::from_byte_slice(&header).path()?.as_ref() == Path::new("hub-cas.json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ArtifactFile, encode_hex};
    use ed25519_dalek::{Signer, SigningKey};
    use std::{collections::HashMap, io::Cursor, path::PathBuf};

    fn fresh() -> PathBuf {
        let root = std::env::temp_dir().join(format!("hub-transfer-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        root
    }
    fn fixture(store: &CasStore) -> (TransferManifest, HashMap<String, Vec<u8>>) {
        let mut blobs = HashMap::new();
        let mut files = Vec::new();
        for (path, bytes, executable) in [
            ("schemas/input.json", b"schema".as_slice(), false),
            ("bin/tool", b"binary".as_slice(), true),
            ("copy", b"schema".as_slice(), false),
        ] {
            let source = store.root().join(format!("input-{}", uuid::Uuid::new_v4()));
            fs::write(&source, bytes).unwrap();
            let (hash, size) = store.put(source).unwrap();
            blobs.insert(hash.clone(), bytes.to_vec());
            files.push(ArtifactFile {
                path: path.into(),
                hash,
                size,
                executable,
            });
        }
        (
            TransferManifest::new(&ArtifactManifest { files }, None).unwrap(),
            blobs,
        )
    }
    fn packed(
        manifest: &TransferManifest,
        blobs: &HashMap<String, Vec<u8>>,
        extra: Option<&str>,
        kind: tar::EntryType,
    ) -> Vec<u8> {
        let encoder = zstd::stream::write::Encoder::new(Vec::new(), 1).unwrap();
        let mut archive = tar::Builder::new(encoder);
        let bytes = serde_json::to_vec(manifest).unwrap();
        append(
            &mut archive,
            "hub-cas.json",
            bytes.len() as u64,
            bytes.as_slice(),
        )
        .unwrap();
        for (hash, bytes) in blobs {
            append(
                &mut archive,
                &format!("blobs/{hash}"),
                bytes.len() as u64,
                bytes.as_slice(),
            )
            .unwrap();
        }
        if let Some(path) = extra {
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(kind);
            header.set_size(0);
            header.set_mode(0o644);
            if kind.is_symlink() || kind.is_hard_link() {
                header.set_link_name("../outside").unwrap();
            }
            header.set_cksum();
            archive.append_data(&mut header, path, io::empty()).unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn signed_archive_roundtrip_preserves_metadata_and_blob_deduplication() {
        let root = fresh();
        let store = CasStore::open(root.join("source")).unwrap();
        let (mut manifest, _) = fixture(&store);
        let key = SigningKey::from_bytes(&[11; 32]);
        manifest.signature = Some(ArtifactSignature {
            key_id: "key".into(),
            signature: encode_hex(
                &key.sign(&manifest.artifact.signing_bytes().unwrap())
                    .to_bytes(),
            ),
        });
        let policy = SignaturePolicy {
            trusted_keys: HashMap::from([(
                "key".into(),
                encode_hex(&key.verifying_key().to_bytes()),
            )]),
            require_signature: true,
        };
        let mut bytes = Vec::new();
        store
            .export_archive(&manifest, &mut bytes, &TransferLimits::default())
            .unwrap();
        assert!(is_transfer_archive(Cursor::new(&bytes)).unwrap());
        let decoder = zstd::stream::read::Decoder::new(Cursor::new(&bytes)).unwrap();
        assert_eq!(tar::Archive::new(decoder).entries().unwrap().count(), 3);
        let restored = CasStore::open(root.join("restored")).unwrap();
        let actual = restored
            .import_archive(Cursor::new(bytes), &policy, &TransferLimits::default())
            .unwrap();
        assert_eq!(actual.artifact, manifest.artifact);
        assert_eq!(actual.signature, manifest.signature);
        assert_eq!(restored.verify_all().unwrap(), 2);
        restored
            .materialize(&actual.artifact, root.join("output"))
            .unwrap();
        assert_eq!(fs::read(root.join("output/bin/tool")).unwrap(), b"binary");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(root.join("output/bin/tool"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o755
            );
            assert_eq!(
                fs::metadata(root.join("output/copy"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o644
            );
            assert_eq!(
                fs::metadata(
                    restored
                        .object_path(
                            &manifest
                                .artifact
                                .files
                                .iter()
                                .find(|file| file.executable)
                                .unwrap()
                                .hash
                        )
                        .unwrap()
                )
                .unwrap()
                .permissions()
                .mode()
                    & 0o777,
                0o644
            );
        }
    }

    struct Fetcher {
        manifest: Vec<u8>,
        blobs: HashMap<String, Vec<u8>>,
        requests: Vec<String>,
    }
    impl ArtifactFetcher for Fetcher {
        fn manifest(&mut self) -> Result<Box<dyn Read + '_>, CasError> {
            Ok(Box::new(Cursor::new(&self.manifest)))
        }
        fn object(&mut self, hash: &str) -> Result<Box<dyn Read + '_>, CasError> {
            self.requests.push(hash.into());
            Ok(Box::new(Cursor::new(
                self.blobs
                    .get(hash)
                    .ok_or_else(|| reject("fixture missing"))?,
            )))
        }
    }
    #[test]
    fn fetch_only_missing_or_corrupt_objects_and_reject_before_publication() {
        let root = fresh();
        let source = CasStore::open(root.join("source")).unwrap();
        let (manifest, blobs) = fixture(&source);
        let store = CasStore::open(root.join("destination")).unwrap();
        let mut fetcher = Fetcher {
            manifest: serde_json::to_vec(&manifest).unwrap(),
            blobs,
            requests: Vec::new(),
        };
        store
            .fetch_artifact(
                &mut fetcher,
                &SignaturePolicy::default(),
                &TransferLimits::default(),
            )
            .unwrap();
        assert_eq!(fetcher.requests.len(), 2);
        fetcher.requests.clear();
        store
            .fetch_artifact(
                &mut fetcher,
                &SignaturePolicy::default(),
                &TransferLimits::default(),
            )
            .unwrap();
        assert!(fetcher.requests.is_empty());
        let hash = manifest.artifact.files[0].hash.clone();
        fs::write(store.object_path(&hash).unwrap(), b"corrupt").unwrap();
        store
            .fetch_artifact(
                &mut fetcher,
                &SignaturePolicy::default(),
                &TransferLimits::default(),
            )
            .unwrap();
        assert_eq!(fetcher.requests.as_slice(), std::slice::from_ref(&hash));
        store.verify(&hash, None).unwrap();
        fs::remove_file(store.object_path(&hash).unwrap()).unwrap();
        fetcher.blobs.insert(hash.clone(), b"broken".to_vec());
        assert!(
            store
                .fetch_artifact(
                    &mut fetcher,
                    &SignaturePolicy::default(),
                    &TransferLimits::default()
                )
                .is_err()
        );
        assert!(!store.object_path(&hash).unwrap().exists());
        assert!(
            !store
                .object_path(blake3::hash(b"broken").to_hex().as_str())
                .unwrap()
                .exists()
        );
        let requests = fetcher.requests.len();
        assert!(
            store
                .fetch_artifact(
                    &mut fetcher,
                    &SignaturePolicy {
                        require_signature: true,
                        ..SignaturePolicy::default()
                    },
                    &TransferLimits::default()
                )
                .is_err()
        );
        assert_eq!(fetcher.requests.len(), requests);
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn archives_reject_links_duplicates_missing_extra_corrupt_truncated_and_limits() {
        let root = fresh();
        let source = CasStore::open(root.join("source")).unwrap();
        let (manifest, blobs) = fixture(&source);
        let store = CasStore::open(root.join("destination")).unwrap();
        let limits = TransferLimits::default();
        for kind in [
            tar::EntryType::Symlink,
            tar::EntryType::Link,
            tar::EntryType::Directory,
        ] {
            assert!(
                store
                    .import_archive(
                        Cursor::new(packed(&manifest, &blobs, Some("link"), kind)),
                        &SignaturePolicy::default(),
                        &limits
                    )
                    .is_err()
            );
        }
        for extra in [
            "hub-cas.json".to_owned(),
            "blobs/unknown".into(),
            format!("blobs/{}", manifest.artifact.files[0].hash),
        ] {
            assert!(
                store
                    .import_archive(
                        Cursor::new(packed(
                            &manifest,
                            &blobs,
                            Some(&extra),
                            tar::EntryType::Regular
                        )),
                        &SignaturePolicy::default(),
                        &limits
                    )
                    .is_err()
            );
        }
        let mut missing = blobs.clone();
        missing.remove(&manifest.artifact.files[0].hash);
        assert!(
            store
                .import_archive(
                    Cursor::new(packed(&manifest, &missing, None, tar::EntryType::Regular)),
                    &SignaturePolicy::default(),
                    &limits
                )
                .is_err()
        );
        let mut damaged = blobs.clone();
        damaged.get_mut(&manifest.artifact.files[0].hash).unwrap()[0] ^= 1;
        assert!(
            store
                .import_archive(
                    Cursor::new(packed(&manifest, &damaged, None, tar::EntryType::Regular)),
                    &SignaturePolicy::default(),
                    &limits
                )
                .is_err()
        );
        let bytes = packed(&manifest, &blobs, None, tar::EntryType::Regular);
        assert!(
            store
                .import_archive(
                    Cursor::new(&bytes[..bytes.len() - 4]),
                    &SignaturePolicy::default(),
                    &limits
                )
                .is_err()
        );
        for limited in [
            TransferLimits {
                max_files: 1,
                ..limits.clone()
            },
            TransferLimits {
                max_blob_bytes: 1,
                ..limits.clone()
            },
            TransferLimits {
                max_total_bytes: 1,
                ..limits.clone()
            },
            TransferLimits {
                max_manifest_bytes: 1,
                ..limits.clone()
            },
            TransferLimits {
                max_archive_bytes: 1,
                ..limits.clone()
            },
        ] {
            assert!(
                store
                    .import_archive(Cursor::new(&bytes), &SignaturePolicy::default(), &limited)
                    .is_err()
            );
        }
        assert!(
            source
                .export_archive(
                    &manifest,
                    Vec::new(),
                    &TransferLimits {
                        max_archive_bytes: 1,
                        ..limits
                    }
                )
                .is_err()
        );
    }

    #[test]
    fn manifest_paths_conflicts_versions_and_unknown_link_fields_are_rejected() {
        let root = fresh();
        let store = CasStore::open(root).unwrap();
        let (manifest, _) = fixture(&store);
        for path in [
            "../outside",
            "/absolute",
            "C:/drive",
            "a/../b",
            "a//b",
            "a\\b",
            "a:stream",
            "CON",
            "dir/trailing.",
        ] {
            let mut value = serde_json::to_value(&manifest).unwrap();
            value["artifact"]["files"][0]["path"] = path.into();
            assert!(
                checked_manifest(
                    &serde_json::to_vec(&value).unwrap(),
                    &TransferLimits::default()
                )
                .is_err(),
                "{path}"
            );
        }
        for path in ["bin/tool", "BIN/TOOL", "bin"] {
            let mut changed = manifest.clone();
            changed.artifact.files[1].path = path.into();
            assert!(validate_artifact(&changed.artifact, &TransferLimits::default()).is_err());
        }
        let mut value = serde_json::to_value(&manifest).unwrap();
        value["artifact"]["files"][0]["type"] = "symlink".into();
        assert!(
            checked_manifest(
                &serde_json::to_vec(&value).unwrap(),
                &TransferLimits::default()
            )
            .is_err()
        );
        let mut changed = manifest;
        changed.version = 2;
        assert!(
            checked_manifest(
                &serde_json::to_vec(&changed).unwrap(),
                &TransferLimits::default()
            )
            .is_err()
        );
    }
}

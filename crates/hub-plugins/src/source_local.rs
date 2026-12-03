//! 本地目录工具来源与 CAS 安装适配。
use async_trait::async_trait;
use hub_cas::{ArtifactSignature, CasStore, SignaturePolicy};
use hub_core::{Plugin, PluginMetadata, Source};
use hub_protocol::{ToolManifest, load_tool_manifest};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

/// 从本地目录发现并安装工具包。
pub struct LocalDirectorySource {
    source_root: PathBuf,
    tools_root: PathBuf,
    cas: CasStore,
    signature_policy: SignaturePolicy,
    detached_signature: Option<ArtifactSignature>,
    include_siblings: bool,
    catalog_scope: bool,
    archive_limits: hub_cas::transfer::TransferLimits,
}
impl LocalDirectorySource {
    /// 创建本地来源；CAS 会在指定路径初始化。
    ///
    /// # Errors
    /// CAS 路径不可用时返回错误。
    pub fn open(
        source_root: impl Into<PathBuf>,
        tools_root: impl Into<PathBuf>,
        cas_root: impl Into<PathBuf>,
    ) -> Result<Self, String> {
        Self::open_with_signature_policy(
            source_root,
            tools_root,
            cas_root,
            SignaturePolicy::default(),
        )
    }

    /// 打开本地来源并启用指定的 Ed25519 制品签名策略。
    ///
    /// # Errors
    /// CAS 路径不可用时返回错误。
    pub fn open_with_signature_policy(
        source_root: impl Into<PathBuf>,
        tools_root: impl Into<PathBuf>,
        cas_root: impl Into<PathBuf>,
        signature_policy: SignaturePolicy,
    ) -> Result<Self, String> {
        Ok(Self {
            source_root: source_root.into(),
            tools_root: tools_root.into(),
            cas: CasStore::open(cas_root).map_err(|error| error.to_string())?,
            signature_policy,
            detached_signature: None,
            include_siblings: true,
            catalog_scope: false,
            archive_limits: hub_cas::transfer::TransferLimits::default(),
        })
    }

    /// 将来源单独下载的签名绑定到解包后的唯一工具包，不改变源归档。
    #[must_use]
    pub fn with_detached_signature(mut self, signature: Option<ArtifactSignature>) -> Self {
        self.detached_signature = signature;
        self
    }

    /// 对 CAS 封装和兼容来源归档设置数量、压缩及解压大小上限。
    #[must_use]
    pub fn with_archive_limits(mut self, limits: hub_cas::transfer::TransferLimits) -> Self {
        self.archive_limits = limits;
        self
    }

    /// 仅显式目录及其直接子包，不扫描工具根的兄弟目录；最多4096目录项/1000包。
    /// 原07安装/依赖来源的默认行为不改变，目录卡片安装使用与观察相同的范围。
    #[must_use]
    pub fn with_catalog_scope(mut self) -> Self {
        self.include_siblings = false;
        self.catalog_scope = true;
        self
    }

    fn candidates(&self) -> Result<Vec<PathBuf>, String> {
        let mut candidates = Vec::new();
        if self.source_root.join("hub.tool.toml").is_file() {
            candidates.push(self.source_root.clone());
            if !self.include_siblings {
                return Ok(candidates);
            }
            if let Some(parent) = self.source_root.parent() {
                for entry in fs::read_dir(parent).map_err(|error| error.to_string())? {
                    let entry = entry.map_err(|error| error.to_string())?;
                    let path = entry.path();
                    if path != self.source_root
                        && entry
                            .file_type()
                            .map_err(|error| error.to_string())?
                            .is_dir()
                        && path.join("hub.tool.toml").is_file()
                    {
                        candidates.push(path);
                    }
                }
            }
            return Ok(candidates);
        }
        for (index, entry) in fs::read_dir(&self.source_root)
            .map_err(|error| error.to_string())?
            .enumerate()
        {
            if self.catalog_scope && index >= 4096 {
                return Err("目录来源直接子项超过4096项预算".into());
            }
            let entry = entry.map_err(|error| error.to_string())?;
            if entry
                .file_type()
                .map_err(|error| error.to_string())?
                .is_dir()
            {
                if self.catalog_scope {
                    let metadata =
                        fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
                    #[cfg(windows)]
                    {
                        use std::os::windows::fs::MetadataExt;
                        if metadata.file_attributes() & 0x400 != 0 {
                            return Err("目录来源不跟随子包reparse路径".into());
                        }
                    }
                    if metadata.is_symlink() {
                        return Err("目录来源不跟随子包链接".into());
                    }
                    if candidates.len() >= crate::catalog::MAX_SOURCE_ITEMS {
                        return Err("目录来源候选超过1000项预算".into());
                    }
                }
                if entry.path().join("hub.tool.toml").is_file() {
                    candidates.push(entry.path());
                }
            }
        }
        Ok(candidates)
    }

    fn scoped_manifest_at(&self, path: &Path) -> Result<ToolManifest, String> {
        if self.catalog_scope {
            let metadata = fs::symlink_metadata(path.join("hub.tool.toml"))
                .map_err(|_| "目录来源清单不可读".to_owned())?;
            if metadata.is_symlink() || !metadata.is_file() || metadata.len() > 1024 * 1024 {
                return Err("目录来源清单不是有界普通文件".into());
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if metadata.file_attributes() & 0x400 != 0 {
                    return Err("目录来源清单不允许reparse路径".into());
                }
            }
        }
        Self::manifest_at(path)
    }

    fn manifest_at(path: &Path) -> Result<ToolManifest, String> {
        load_tool_manifest(path.join("hub.tool.toml")).map_err(|error| error.to_string())
    }

    fn extract_archive(&self) -> Result<PathBuf, String> {
        if fs::metadata(&self.source_root)
            .map_err(|error| error.to_string())?
            .len()
            > self.archive_limits.max_archive_bytes
        {
            return Err("来源归档压缩大小超过限额".into());
        }
        let extension = self
            .source_root
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let input: Box<dyn Read> = match extension.as_str() {
            "gz" | "tgz" => Box::new(flate2::read::GzDecoder::new(
                fs::File::open(&self.source_root).map_err(|error| error.to_string())?,
            )),
            "zst" => {
                let mut decoder = zstd::stream::read::Decoder::new(
                    fs::File::open(&self.source_root).map_err(|error| error.to_string())?,
                )
                .map_err(|error| error.to_string())?;
                decoder
                    .window_log_max(27)
                    .map_err(|error| error.to_string())?;
                Box::new(decoder)
            }
            _ => {
                return Err(format!(
                    "不支持的本地来源文件格式：{}",
                    self.source_root.display()
                ));
            }
        };
        let destination = self
            .cas
            .root()
            .join("tmp")
            .join(format!("archive-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
        let result = (|| {
            let _lease = self.cas.protect().map_err(|error| error.to_string())?;
            if extension == "zst"
                && hub_cas::transfer::is_transfer_archive(
                    fs::File::open(&self.source_root).map_err(|error| error.to_string())?,
                )
                .map_err(|error| error.to_string())?
            {
                self.extract_cas_archive(&destination)?;
            } else {
                self.extract_source_archive(input, &destination)?;
            }
            if let Some(signature) = &self.detached_signature {
                let mut extracted = Self::open(&destination, &self.tools_root, self.cas.root())?;
                extracted.include_siblings = false;
                let candidates = extracted
                    .candidates()?
                    .into_iter()
                    .filter(|path| path.starts_with(&destination))
                    .collect::<Vec<_>>();
                if candidates.len() != 1 {
                    return Err("分离签名归档必须包含唯一工具包".into());
                }
                let path = candidates[0].join("hub.artifact.sig.json");
                if path.exists() {
                    let embedded: ArtifactSignature = serde_json::from_slice(
                        &fs::read(&path).map_err(|error| error.to_string())?,
                    )
                    .map_err(|_| "归档内签名格式无效".to_owned())?;
                    if &embedded != signature {
                        return Err("分离签名与归档内签名冲突".into());
                    }
                } else {
                    fs::write(
                        path,
                        serde_json::to_vec(signature).map_err(|error| error.to_string())?,
                    )
                    .map_err(|error| error.to_string())?;
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            let _ = fs::remove_dir_all(&destination);
            return Err(error);
        }
        Ok(destination)
    }

    fn extract_cas_archive(&self, destination: &Path) -> Result<(), String> {
        let mut policy = self.signature_policy.clone();
        if self.detached_signature.is_some() {
            policy.require_signature = false;
        }
        let descriptor = self
            .cas
            .import_archive(
                fs::File::open(&self.source_root).map_err(|error| error.to_string())?,
                &policy,
                &self.archive_limits,
            )
            .map_err(|error| error.to_string())?;
        self.cas
            .materialize(&descriptor.artifact, destination)
            .map_err(|error| error.to_string())?;
        fs::write(
            destination.join("hub.artifact.json"),
            serde_json::to_vec(&descriptor.artifact).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        if let Some(signature) = descriptor.signature {
            fs::write(
                destination.join("hub.artifact.sig.json"),
                serde_json::to_vec(&signature).map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    fn extract_source_archive(
        &self,
        input: Box<dyn Read>,
        destination: &Path,
    ) -> Result<(), String> {
        let mut archive = tar::Archive::new(input);
        let mut total = 0_u64;
        let mut count = 0_usize;
        let mut files = 0_usize;
        let mut paths = std::collections::HashSet::new();
        for entry in archive.entries().map_err(|error| error.to_string())? {
            let mut entry = entry.map_err(|error| error.to_string())?;
            count = count.saturating_add(1);
            files += usize::from(entry.header().entry_type().is_file());
            if files > self.archive_limits.max_files
                || count
                    > self
                        .archive_limits
                        .max_files
                        .saturating_mul(2)
                        .saturating_add(1024)
            {
                return Err("来源归档条目数超过限额".into());
            }
            total = total
                .checked_add(entry.size())
                .ok_or_else(|| "来源归档大小溢出".to_owned())?;
            if entry.size() > self.archive_limits.max_blob_bytes
                || total > self.archive_limits.max_total_bytes
            {
                return Err("来源归档解压大小超过限额".into());
            }
            let kind = entry.header().entry_type();
            let path = entry
                .path()
                .map_err(|error| error.to_string())?
                .into_owned();
            let normalized = path
                .components()
                .collect::<PathBuf>()
                .to_string_lossy()
                .to_lowercase();
            if !paths.insert(normalized) {
                return Err("来源归档路径重复或大小写冲突".into());
            }
            if !(kind.is_file() || kind.is_dir()) {
                return Err(format!(
                    "归档包含不允许的链接或特殊文件：{}",
                    entry.path().map_err(|error| error.to_string())?.display()
                ));
            }
            if !entry
                .unpack_in(destination)
                .map_err(|error| error.to_string())?
            {
                return Err("归档路径越出解包目录".into());
            }
        }
        Ok(())
    }

    fn is_archive(&self) -> bool {
        self.source_root.is_file()
            && self
                .source_root
                .extension()
                .and_then(|value| value.to_str())
                .is_some_and(|value| {
                    matches!(value.to_ascii_lowercase().as_str(), "gz" | "tgz" | "zst")
                })
    }
}

#[async_trait]
impl Plugin for LocalDirectorySource {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            id: "source-local".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            dependencies: vec![],
        }
    }
}

#[async_trait]
impl Source for LocalDirectorySource {
    async fn list(&self) -> Result<Vec<ToolManifest>, String> {
        if self.is_archive() {
            let extracted = self.extract_archive()?;
            let source = Self::open_with_signature_policy(
                &extracted,
                &self.tools_root,
                self.cas.root(),
                self.signature_policy.clone(),
            );
            let result = match source {
                Ok(mut source) => {
                    // 归档仅能发现本次解包树，不能把其他来源的临时包当作依赖。
                    source.include_siblings = false;
                    source.list().await
                }
                Err(error) => Err(error),
            };
            let _ = fs::remove_dir_all(extracted);
            return result;
        }
        self.candidates()?
            .iter()
            .map(|path| self.scoped_manifest_at(path))
            .collect()
    }

    async fn install(&self, id: &str, version: Option<&str>) -> Result<ToolManifest, String> {
        let _lease = self.cas.protect().map_err(|error| error.to_string())?;
        if self.is_archive() {
            let extracted = self.extract_archive()?;
            let source = Self::open_with_signature_policy(
                &extracted,
                &self.tools_root,
                self.cas.root(),
                self.signature_policy.clone(),
            );
            let result = match source {
                Ok(mut source) => {
                    source.include_siblings = false;
                    source.install(id, version).await
                }
                Err(error) => Err(error),
            };
            let _ = fs::remove_dir_all(extracted);
            return result;
        }
        let candidates = self.candidates()?;
        let manifests = candidates
            .iter()
            .map(|path| self.scoped_manifest_at(path))
            .collect::<Result<Vec<_>, _>>()?;
        let root = manifests
            .iter()
            .find(|manifest| {
                manifest.tool.id == id && version.is_none_or(|value| value == manifest.tool.version)
            })
            .cloned()
            .ok_or_else(|| {
                format!(
                    "本地来源中未找到工具 {id} {}",
                    version.unwrap_or("(任意版本)")
                )
            })?;
        let mut plan = crate::dependency::resolve_dependencies(&root, &manifests)
            .map_err(|error| error.to_string())?;
        plan.push(root.clone());
        let mut installed = Vec::new();
        for manifest in plan {
            let target = self
                .tools_root
                .join(&manifest.tool.id)
                .join(&manifest.tool.version);
            if target.is_dir() {
                continue;
            }
            let package = candidates
                .iter()
                .find(|candidate| {
                    Self::manifest_at(candidate).is_ok_and(|item| {
                        item.tool.id == manifest.tool.id
                            && item.tool.version == manifest.tool.version
                    })
                })
                .ok_or_else(|| {
                    format!(
                        "依赖包目录缺失：{} {}",
                        manifest.tool.id, manifest.tool.version
                    )
                })?;
            if let Err(error) = self.cas.install_directory_with_policy(
                package,
                &self.tools_root,
                &self.signature_policy,
            ) {
                for path in installed.into_iter().rev() {
                    let _ = std::fs::remove_dir_all(path);
                }
                return Err(error.to_string());
            }
            installed.push(target);
        }
        Ok(root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn hex(bytes: &[u8]) -> String {
        use std::fmt::Write as _;
        let mut encoded = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            write!(encoded, "{byte:02x}").unwrap();
        }
        encoded
    }

    fn package(root: &Path, id: &str, dependencies: &str) {
        fs::create_dir_all(root.join("schemas")).unwrap();
        fs::write(root.join("main.exe"), b"fixture").unwrap();
        fs::write(root.join("schemas/in.json"), br#"{"type":"object"}"#).unwrap();
        fs::write(root.join("schemas/out.json"), br#"{"type":"object"}"#).unwrap();
        fs::write(root.join("hub.tool.toml"), format!(
            "[tool]\nid=\"{id}\"\nname=\"Fixture\"\nversion=\"1.0.0\"\n[runtime]\nkind=\"exe\"\nentry=\"main.exe\"\nmode=\"daemon\"\n[[provides]]\nname=\"run\"\ninput=\"schemas/in.json\"\noutput=\"schemas/out.json\"\n[dependencies]\ntools={dependencies}\n"
        )).unwrap();
    }

    #[tokio::test]
    async fn lists_and_installs_a_local_package() {
        let root = std::env::temp_dir().join(format!("hub-source-local-{}", uuid::Uuid::new_v4()));
        let package = root.join("sources/demo");
        fs::create_dir_all(package.join("schemas")).unwrap();
        fs::write(package.join("main.exe"), b"fixture").unwrap();
        fs::write(package.join("schemas/in.json"), br#"{"type":"object"}"#).unwrap();
        fs::write(package.join("schemas/out.json"), br#"{"type":"object"}"#).unwrap();
        let manifest = concat!(
            "[tool]\nid = \"com.example.local\"\nname = \"Local\"\nversion = \"1.0.0\"\n",
            "[runtime]\nkind = \"exe\"\nentry = \"main.exe\"\nmode = \"daemon\"\n",
            "[[provides]]\nname = \"run\"\ninput = \"schemas/in.json\"\noutput = \"schemas/out.json\"\n"
        );
        fs::write(package.join("hub.tool.toml"), manifest).unwrap();
        let source =
            LocalDirectorySource::open(root.join("sources"), root.join("tools"), root.join("cas"))
                .unwrap();
        assert_eq!(source.list().await.unwrap().len(), 1);
        let installed = source
            .install("com.example.local", Some("1.0.0"))
            .await
            .unwrap();
        assert_eq!(installed.tool.version, "1.0.0");
        assert!(
            root.join("tools/com.example.local/1.0.0/main.exe")
                .is_file()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn required_signature_accepts_trusted_ed25519_package() {
        let root = std::env::temp_dir().join(format!("hub-source-signed-{}", uuid::Uuid::new_v4()));
        let package_root = root.join("sources/com.example.signed");
        package(&package_root, "com.example.signed", "[]");
        let cas_root = root.join("cas");
        let artifact = CasStore::open(&cas_root)
            .unwrap()
            .ingest_directory(&package_root)
            .unwrap();
        let key = SigningKey::from_bytes(&[7; 32]);
        let signature = key.sign(&artifact.signing_bytes().unwrap());
        fs::write(
            package_root.join("hub.artifact.sig.json"),
            serde_json::to_vec(&hub_cas::ArtifactSignature {
                key_id: "test-key".into(),
                signature: hex(&signature.to_bytes()),
            })
            .unwrap(),
        )
        .unwrap();
        let policy = SignaturePolicy {
            trusted_keys: [("test-key".to_owned(), hex(&key.verifying_key().to_bytes()))]
                .into_iter()
                .collect(),
            require_signature: true,
        };
        let source = LocalDirectorySource::open_with_signature_policy(
            root.join("sources"),
            root.join("tools"),
            cas_root,
            policy,
        )
        .unwrap();

        source.install("com.example.signed", None).await.unwrap();
        assert!(
            root.join("tools/com.example.signed/1.0.0/main.exe")
                .is_file()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn required_signature_rejects_unsigned_package() {
        let root =
            std::env::temp_dir().join(format!("hub-source-unsigned-{}", uuid::Uuid::new_v4()));
        package(
            &root.join("sources/com.example.unsigned"),
            "com.example.unsigned",
            "[]",
        );
        let source = LocalDirectorySource::open_with_signature_policy(
            root.join("sources"),
            root.join("tools"),
            root.join("cas"),
            SignaturePolicy {
                require_signature: true,
                ..SignaturePolicy::default()
            },
        )
        .unwrap();

        let error = source
            .install("com.example.unsigned", None)
            .await
            .unwrap_err();
        assert!(error.contains("策略要求签名"));
        assert!(!root.join("tools/com.example.unsigned/1.0.0").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn dependency_packages_install_before_the_requested_tool() {
        let root =
            std::env::temp_dir().join(format!("hub-source-local-deps-{}", uuid::Uuid::new_v4()));
        package(&root.join("sources/dep"), "com.example.dep", "[]");
        package(
            &root.join("sources/root"),
            "com.example.root",
            "[\"com.example.dep\"]",
        );
        let source =
            LocalDirectorySource::open(root.join("sources"), root.join("tools"), root.join("cas"))
                .unwrap();
        source.install("com.example.root", None).await.unwrap();
        assert!(
            root.join("tools/com.example.dep/1.0.0/hub.tool.toml")
                .is_file()
        );
        assert!(
            root.join("tools/com.example.root/1.0.0/hub.tool.toml")
                .is_file()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn failed_root_install_rolls_back_new_dependency_directories() {
        let root = std::env::temp_dir().join(format!(
            "hub-source-local-rollback-{}",
            uuid::Uuid::new_v4()
        ));
        package(&root.join("sources/dep"), "com.example.dep", "[]");
        package(
            &root.join("sources/root"),
            "com.example.root",
            "[\"com.example.dep\"]",
        );
        let conflicting_version = root.join("tools/com.example.root/1.0.0");
        fs::create_dir_all(conflicting_version.parent().unwrap()).unwrap();
        fs::write(&conflicting_version, b"block version directory").unwrap();
        let source =
            LocalDirectorySource::open(root.join("sources"), root.join("tools"), root.join("cas"))
                .unwrap();

        assert!(source.install("com.example.root", None).await.is_err());
        assert!(!root.join("tools/com.example.dep/1.0.0").exists());
        assert!(conflicting_version.is_file());
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn local_tar_gz_and_tar_zst_archives_list_and_install() {
        let root =
            std::env::temp_dir().join(format!("hub-source-archive-{}", uuid::Uuid::new_v4()));
        let package_root = root.join("package");
        package(&package_root, "com.example.archive", "[]");
        fs::create_dir_all(&root).unwrap();

        let gzip_path = root.join("tool.tar.gz");
        let gzip = flate2::write::GzEncoder::new(
            fs::File::create(&gzip_path).unwrap(),
            flate2::Compression::default(),
        );
        let mut archive = tar::Builder::new(gzip);
        archive.append_dir_all(".", &package_root).unwrap();
        archive.into_inner().unwrap().finish().unwrap();

        let zstd_path = root.join("tool.tar.zst");
        let zstd =
            zstd::stream::write::Encoder::new(fs::File::create(&zstd_path).unwrap(), 0).unwrap();
        let mut archive = tar::Builder::new(zstd);
        archive.append_dir_all("package", &package_root).unwrap();
        archive.into_inner().unwrap().finish().unwrap();

        for (index, path) in [gzip_path, zstd_path].into_iter().enumerate() {
            let unrelated = root.join(format!("cas-{index}/tmp/unrelated"));
            package(&unrelated, "com.example.unrelated", "[]");
            let source = LocalDirectorySource::open(
                &path,
                root.join(format!("tools-{index}")),
                root.join(format!("cas-{index}")),
            )
            .unwrap();
            let manifests = source.list().await.unwrap();
            assert_eq!(manifests.len(), 1);
            assert_eq!(manifests[0].tool.id, "com.example.archive");
            assert!(source.install("com.example.unrelated", None).await.is_err());
            assert!(unrelated.join("hub.tool.toml").is_file());
            let limited = LocalDirectorySource::open(
                &path,
                root.join("limited-tools"),
                root.join("limited-cas"),
            )
            .unwrap()
            .with_archive_limits(hub_cas::transfer::TransferLimits {
                max_files: 0,
                ..hub_cas::transfer::TransferLimits::default()
            });
            assert!(limited.list().await.is_err());
            source
                .install("com.example.archive", Some("1.0.0"))
                .await
                .unwrap();
            assert!(
                root.join(format!("tools-{index}/com.example.archive/1.0.0/main.exe"))
                    .is_file()
            );
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn archive_with_parent_traversal_is_rejected() {
        let root = std::env::temp_dir().join(format!(
            "hub-source-archive-traversal-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let archive_path = root.join("unsafe.tar.gz");
        let gzip = flate2::write::GzEncoder::new(
            fs::File::create(&archive_path).unwrap(),
            flate2::Compression::default(),
        );
        let mut archive = tar::Builder::new(gzip);
        let mut header = tar::Header::new_gnu();
        header.set_size(6);
        header.set_mode(0o644);
        header.set_cksum();
        {
            let path_bytes = header.as_mut_bytes();
            path_bytes[..100].fill(0);
            path_bytes[..9].copy_from_slice(b"../escape");
        }
        header.set_cksum();
        archive.append(&header, &b"escape"[..]).unwrap();
        archive.into_inner().unwrap().finish().unwrap();

        let source =
            LocalDirectorySource::open(&archive_path, root.join("tools"), root.join("cas"))
                .unwrap();
        assert!(source.extract_archive().is_err());
        assert!(!root.parent().unwrap().join("escape").exists());
        fs::remove_dir_all(root).unwrap();
    }
}

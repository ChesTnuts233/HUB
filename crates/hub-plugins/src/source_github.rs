//! GitHub Releases 与源码归档工具来源。
use crate::{
    credentials::{CredentialScope, CredentialStore, default_store, resolve_token},
    source_local::LocalDirectorySource,
};
use async_trait::async_trait;
use hub_cas::{ArtifactSignature, SignaturePolicy};
use hub_core::{Plugin, PluginMetadata, Source};
use hub_protocol::ToolManifest;
use reqwest::{Client, Response, StatusCode, Url};
use serde_json::Value;
use std::{fs, path::PathBuf, sync::Arc, time::Duration};

type Download = (DownloadedArchive, Option<ArtifactSignature>);

/// 显式匿名模式跳过环境和系统凭据；缺省保持既有自动优先级。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GithubAuthMode {
    /// 显式token、环境、系统存储的既有顺序。
    #[default]
    Auto,
    /// 不读取环境token或系统凭据，也不使用显式令牌。
    Anonymous,
}

/// 独占下载文件；错误、取消或消费结束时仅删除本次创建的路径。
#[derive(Debug)]
struct DownloadedArchive(PathBuf);
impl Drop for DownloadedArchive {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// 从 GitHub 仓库读取 release 制品或源码归档。
pub struct GithubSource {
    owner: String,
    repository: String,
    reference: Option<String>,
    api_base: Url,
    token: Option<String>,
    environment_token: Option<String>,
    auth_mode: GithubAuthMode,
    credentials: Arc<dyn CredentialStore>,
    resolved_token: tokio::sync::OnceCell<Option<String>>,
    client: Client,
    tools_root: PathBuf,
    cas_root: PathBuf,
    signature_policy: SignaturePolicy,
    archive_limits: hub_cas::transfer::TransferLimits,
    #[cfg(test)]
    download_chunk_observer: Option<Arc<tokio::sync::Notify>>,
}

impl GithubSource {
    /// 创建 GitHub 工具来源。
    /// # Errors
    /// 仓库地址或 HTTP 配置无效时返回错误。
    pub fn new(
        repository: &str,
        reference: Option<&str>,
        tools_root: impl Into<PathBuf>,
        cas_root: impl Into<PathBuf>,
        signature_policy: SignaturePolicy,
    ) -> Result<Self, String> {
        Self::new_with_api_base(
            repository,
            reference,
            "https://api.github.com",
            tools_root,
            cas_root,
            signature_policy,
        )
    }

    /// 配置 Enterprise API 或仅限 loopback 的 HTTP 模拟服务。
    /// # Errors
    /// URL 含凭据/查询参数、不安全协议、仓库或 client 无效时返回错误。
    pub fn new_with_api_base(
        repository: &str,
        reference: Option<&str>,
        api_base: &str,
        tools_root: impl Into<PathBuf>,
        cas_root: impl Into<PathBuf>,
        signature_policy: SignaturePolicy,
    ) -> Result<Self, String> {
        Self::new_with_api_base_and_auth_mode(
            repository,
            reference,
            api_base,
            tools_root,
            cas_root,
            signature_policy,
            GithubAuthMode::Auto,
        )
    }

    /// 在构造时选择认证模式，匿名模式不会先捕获再丢弃环境凭据。
    /// # Errors
    /// 地址、仓库或HTTP配置无效时返回脱敏错误。
    pub fn new_with_api_base_and_auth_mode(
        repository: &str,
        reference: Option<&str>,
        api_base: &str,
        tools_root: impl Into<PathBuf>,
        cas_root: impl Into<PathBuf>,
        signature_policy: SignaturePolicy,
        auth_mode: GithubAuthMode,
    ) -> Result<Self, String> {
        let (owner, repository) = parse_repository(repository)?;
        let api_base = checked_url(api_base)?;
        if api_base.query().is_some() || api_base.fragment().is_some() {
            return Err("GitHub API base 不允许查询参数或 fragment".into());
        }
        let client = Client::builder()
            .user_agent("HUB-tool-source/0.1")
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| error.without_url().to_string())?;
        Ok(Self {
            owner,
            repository,
            reference: reference.map(str::to_owned),
            credentials: if auth_mode == GithubAuthMode::Auto {
                default_store(api_base.scheme() == "https")
            } else {
                Arc::new(crate::credentials::SystemCredentialStore)
            },
            api_base,
            token: None,
            environment_token: if auth_mode == GithubAuthMode::Auto {
                std::env::var("HUB_GITHUB_TOKEN").ok()
            } else {
                None
            },
            auth_mode,
            resolved_token: tokio::sync::OnceCell::new(),
            client,
            tools_root: tools_root.into(),
            cas_root: cas_root.into(),
            signature_policy,
            archive_limits: hub_cas::transfer::TransferLimits::default(),
            #[cfg(test)]
            download_chunk_observer: None,
        })
    }

    /// 设置单次来源显式 token，不自动写入凭据存储。
    #[must_use]
    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self.resolved_token = tokio::sync::OnceCell::new();
        self
    }

    /// 收紧HTTP接收和后续解包共用的尺寸/数量边界。
    #[must_use]
    pub fn with_archive_limits(mut self, limits: hub_cas::transfer::TransferLimits) -> Self {
        self.archive_limits = limits;
        self
    }

    /// 注入安全存储或测试内存替身，不提供生产文件 token 替身。
    #[must_use]
    pub fn with_credential_store(mut self, store: Arc<dyn CredentialStore>) -> Self {
        self.credentials = store;
        self.resolved_token = tokio::sync::OnceCell::new();
        self
    }

    /// 供已有管理接口写入系统存储时使用的精确命名空间。
    #[must_use]
    pub fn credential_scope(&self) -> CredentialScope {
        CredentialScope {
            service: "com.hub.github".into(),
            account: self.repo_api("").trim_end_matches('/').to_owned(),
        }
    }

    async fn auth_token(&self) -> Result<Option<String>, String> {
        if self.auth_mode == GithubAuthMode::Anonymous {
            return Ok(None);
        }
        self.resolved_token
            .get_or_try_init(|| async {
                let (explicit, environment, store, scope) = (
                    self.token.clone(),
                    self.environment_token.clone(),
                    self.credentials.clone(),
                    self.credential_scope(),
                );
                tokio::task::spawn_blocking(move || {
                    resolve_token(explicit.as_deref(), environment.as_deref(), &*store, &scope)
                })
                .await
                .map_err(|_| "系统凭据读取任务失败".to_owned())?
            })
            .await
            .cloned()
    }

    fn repo_api(&self, suffix: &str) -> String {
        format!(
            "{}/repos/{}/{}/{}",
            self.api_base.as_str().trim_end_matches('/'),
            self.owner,
            self.repository,
            suffix
        )
    }

    async fn response(&self, address: &str, accept: &str) -> Result<Response, String> {
        let mut url = checked_url(address)?;
        let mut authenticated = url.origin() == self.api_base.origin();
        for _ in 0..=5 {
            let mut request = self.client.get(url.clone()).header("Accept", accept);
            if authenticated {
                if let Some(token) = self.auth_token().await? {
                    request = request.bearer_auth(token);
                }
            }
            let response = request
                .send()
                .await
                .map_err(|error| error.without_url().to_string())?;
            if !response.status().is_redirection() {
                return Ok(response);
            }
            let location = response
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "GitHub 重定向缺少有效 Location".to_owned())?;
            let next = redirect_destination(&url, location)?;
            // 跨源后整个链条均不再附加 token，即使随后又跳回原 API。
            authenticated &= next.origin() == url.origin();
            url = next;
        }
        Err("GitHub 重定向超过 5 次".into())
    }

    async fn get(&self, url: &str) -> Result<Response, String> {
        ensure_response(self.response(url, "application/vnd.github+json").await?)
    }

    async fn get_release(&self, reference: Option<&str>) -> Result<Option<Value>, String> {
        let endpoint = reference.map_or_else(
            || "releases/latest".to_owned(),
            |value| format!("releases/tags/{}", encode_path_segment(value)),
        );
        let response = self
            .response(&self.repo_api(&endpoint), "application/vnd.github+json")
            .await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        ensure_response(response)?
            .json::<Value>()
            .await
            .map(Some)
            .map_err(|error| error.without_url().to_string())
    }

    async fn asset_signature(
        &self,
        assets: &[Value],
        archive_name: Option<&str>,
    ) -> Result<Option<ArtifactSignature>, String> {
        let exact = archive_name.map(|name| format!("{name}.sig.json"));
        let asset = exact
            .as_deref()
            .and_then(|name| assets.iter().find(|asset| asset["name"] == name))
            .or_else(|| {
                assets
                    .iter()
                    .find(|asset| asset["name"] == "hub.artifact.sig.json")
            });
        let Some(asset) = asset else {
            return Ok(None);
        };
        let url = asset_url(asset).ok_or_else(|| "GitHub 签名 sidecar 缺少下载地址".to_owned())?;
        let mut response = ensure_response(self.response(url, "application/octet-stream").await?)?;
        if response.content_length().is_some_and(|size| size > 65_536) {
            return Err("GitHub 签名 sidecar 过大".into());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| error.without_url().to_string())?
        {
            if chunk.len() > 65_536 - bytes.len() {
                return Err("GitHub 签名 sidecar 过大".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| "GitHub 签名 sidecar 格式无效".into())
    }

    async fn download_archive(&self, reference: Option<&str>) -> Result<Download, String> {
        if let Some(release) = self.get_release(reference).await? {
            let assets = release["assets"].as_array().map_or(&[][..], Vec::as_slice);
            for asset in assets {
                let name = asset["name"].as_str().unwrap_or_default();
                let lower = name.to_ascii_lowercase();
                let format = if lower.ends_with(".tar.zst") {
                    Some("tar.zst")
                } else if lower.ends_with(".tar.gz")
                    || std::path::Path::new(name)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("tgz"))
                {
                    Some("tar.gz")
                } else {
                    None
                };
                if lower.contains("hub-tool") {
                    if let (Some(format), Some(url)) = (format, asset_url(asset)) {
                        let signature = self.asset_signature(assets, Some(name)).await?;
                        return self.download_bytes(url, format, signature).await;
                    }
                }
            }
            let signature = self.asset_signature(assets, None).await?;
            if let Some(url) = release["tarball_url"].as_str() {
                return self.download_bytes(url, "tar.gz", signature).await;
            }
            let tag = release["tag_name"]
                .as_str()
                .ok_or_else(|| "GitHub release 缺少 tag_name".to_owned())?;
            return self
                .download_bytes(
                    &self.repo_api(&format!("tarball/{}", encode_path_segment(tag))),
                    "tar.gz",
                    signature,
                )
                .await;
        }
        let reference = if let Some(reference) = reference {
            reference.to_owned()
        } else {
            self.get(&self.repo_api(""))
                .await?
                .json::<Value>()
                .await
                .map_err(|error| error.without_url().to_string())?["default_branch"]
                .as_str()
                .ok_or_else(|| "GitHub repository 响应缺少 default_branch".to_owned())?
                .to_owned()
        };
        self.download_bytes(
            &self.repo_api(&format!("tarball/{}", encode_path_segment(&reference))),
            "tar.gz",
            None,
        )
        .await
    }

    async fn download_bytes(
        &self,
        url: &str,
        format: &'static str,
        signature: Option<ArtifactSignature>,
    ) -> Result<Download, String> {
        use tokio::io::AsyncWriteExt;
        let mut response = ensure_response(self.response(url, "application/octet-stream").await?)?;
        let limit = self.archive_limits.max_archive_bytes;
        if response
            .content_length()
            .is_some_and(|length| length > limit)
        {
            return Err(format!(
                "GitHub 归档压缩大小超过限额（max_archive_bytes={limit}）"
            ));
        }
        let temp = self.cas_root.join("tmp");
        tokio::fs::create_dir_all(&temp)
            .await
            .map_err(|error| error.to_string())?;
        let path = temp.join(format!("github-{}.{}", uuid::Uuid::new_v4(), format));
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| error.to_string())?;
        // guard只在create_new成功后取得归属；取消同样回收，不删除其他文件。
        let archive = DownloadedArchive(path);
        let mut file = tokio::fs::File::from_std(file); // guard之后声明，取消时先关闭文件再删除。
        let result = async {
            let mut received = 0_u64;
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(|error| error.without_url().to_string())?
            {
                let length = u64::try_from(chunk.len()).map_err(|_| "GitHub归档长度溢出")?;
                if length > limit.saturating_sub(received) {
                    return Err(format!(
                        "GitHub 归档压缩大小超过限额（max_archive_bytes={limit}）"
                    ));
                }
                received += length;
                file.write_all(&chunk)
                    .await
                    .map_err(|error| error.to_string())?;
                #[cfg(test)]
                if let Some(observer) = &self.download_chunk_observer {
                    observer.notify_one();
                }
            }
            file.flush().await.map_err(|error| error.to_string())?;
            file.sync_all().await.map_err(|error| error.to_string())?;
            Ok(())
        }
        .await;
        drop(file); // Windows先关闭句柄，再让guard清理失败文件。
        result?;
        Ok((archive, signature))
    }

    async fn save_archive(&self, reference: Option<&str>) -> Result<Download, String> {
        self.download_archive(reference).await
    }

    fn local_source(
        &self,
        archive: &PathBuf,
        signature: Option<ArtifactSignature>,
    ) -> Result<LocalDirectorySource, String> {
        Ok(LocalDirectorySource::open_with_signature_policy(
            archive,
            &self.tools_root,
            &self.cas_root,
            self.signature_policy.clone(),
        )?
        .with_detached_signature(signature)
        .with_archive_limits(self.archive_limits.clone()))
    }
}

#[async_trait]
impl Plugin for GithubSource {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            id: "source-github".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            dependencies: Vec::new(),
        }
    }
}

#[async_trait]
impl Source for GithubSource {
    async fn list(&self) -> Result<Vec<ToolManifest>, String> {
        let (archive, signature) = self.save_archive(self.reference.as_deref()).await?;
        match self.local_source(&archive.0, signature) {
            Ok(source) => source.list().await,
            Err(error) => Err(error),
        }
    }

    async fn install(&self, id: &str, version: Option<&str>) -> Result<ToolManifest, String> {
        let (archive, signature) = self.save_archive(self.reference.as_deref()).await?;
        let result = match self.local_source(&archive.0, signature) {
            Ok(source) => source.install(id, version).await,
            Err(error) => Err(error),
        };
        let manifest = result?;
        if manifest.tool.id != id || version.is_some_and(|value| value != manifest.tool.version) {
            return Err("GitHub 清单不匹配请求工具或版本".into());
        }
        Ok(manifest)
    }
}

fn asset_url(asset: &Value) -> Option<&str> {
    // 私有资产优先通过 API asset URL；octet-stream 请求可返回签名 CDN 重定向。
    asset["url"]
        .as_str()
        .or_else(|| asset["browser_download_url"].as_str())
}

fn redirect_destination(current: &Url, location: &str) -> Result<Url, String> {
    let next = current
        .join(location)
        .map_err(|_| "GitHub 重定向地址无效".to_owned())?;
    checked_url(next.as_str())?;
    if current.scheme() == "https" && next.scheme() != "https" {
        return Err("拒绝 GitHub HTTPS 降级重定向".into());
    }
    Ok(next)
}

fn checked_url(address: &str) -> Result<Url, String> {
    let url = Url::parse(address).map_err(|_| "GitHub URL 无效".to_owned())?;
    let loopback = url.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    });
    if !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || !(url.scheme() == "https" || (url.scheme() == "http" && loopback))
    {
        return Err(
            "GitHub URL 必须使用 HTTPS（测试可用 loopback HTTP），且不能含凭据或 fragment".into(),
        );
    }
    Ok(url)
}

fn ensure_response(response: Response) -> Result<Response, String> {
    let status = response.status();
    let header_number = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
    };
    if status == StatusCode::TOO_MANY_REQUESTS
        || (status == StatusCode::FORBIDDEN
            && (header_number("x-ratelimit-remaining") == Some(0)
                || header_number("retry-after").is_some()))
    {
        return Err(format!(
            "GitHub API 限流（HTTP {status}，reset={}，retry-after={} 秒；请在此后重试）",
            header_number("x-ratelimit-reset")
                .map_or_else(|| "unknown".into(), |value| value.to_string()),
            header_number("retry-after")
                .map_or_else(|| "unknown".into(), |value| value.to_string())
        ));
    }
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return Err(format!(
            "GitHub 鉴权失败（HTTP {status}）；请检查 token 和仓库访问权限"
        ));
    }
    if status == StatusCode::NOT_FOUND {
        return Err(
            "GitHub 仓库或制品不存在（HTTP 404）；私有仓库也需检查凭据是否缺失或权限不足".into(),
        );
    }
    if !status.is_success() {
        return Err(format!("GitHub 请求失败：HTTP {status}"));
    }
    Ok(response)
}

fn parse_repository(repository: &str) -> Result<(String, String), String> {
    let path = if repository.contains("://") {
        let url = checked_url(repository)?;
        if !matches!(url.host_str(), Some("github.com" | "api.github.com")) || url.query().is_some()
        {
            return Err("GitHub 仓库 URL host 或查询参数无效".into());
        }
        url.path().to_owned()
    } else {
        repository.to_owned()
    };
    let normalized = path.trim().trim_matches('/').trim_end_matches(".git");
    let normalized = normalized.strip_prefix("repos/").unwrap_or(normalized);
    let Some((owner, repository)) = normalized.split_once('/') else {
        return Err("GitHub 仓库地址必须指向 owner/repository".into());
    };
    if owner.is_empty()
        || repository.is_empty()
        || matches!(repository, "." | "..")
        || !owner
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
        || !repository
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    {
        return Err("GitHub 仓库地址必须只包含 owner/repository".into());
    }
    Ok((owner.to_owned(), repository.to_owned()))
}

fn encode_path_segment(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.') {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        task::JoinHandle,
    };

    fn test_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("07-review-r1-{}", uuid::Uuid::new_v4()))
    }

    #[tokio::test]
    async fn archive_receive_limits_count_chunks_and_clean_partial_files() {
        for (headers, body, accepted, expected_limit_error) in [
            ("Content-Length: 33\r\n", vec![], false, true),
            (
                "Transfer-Encoding: chunked\r\n",
                b"21\r\nabcdefghijklmnopqrstuvwxyz1234567\r\n".to_vec(),
                false,
                true,
            ),
            ("", vec![b'x'; 33], false, true),
            ("Content-Length: 32\r\n", vec![b'x'; 32], true, false),
            (
                "Transfer-Encoding: chunked\r\n",
                b"20\r\nabcdefghijklmnopqrstuvwxyz123456\r\n0\r\n\r\n".to_vec(),
                true,
                false,
            ),
            ("Content-Length: 32\r\n", vec![b'x'; 16], false, false),
        ] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let address = listener.local_addr().unwrap();
            let (release, wait) = tokio::sync::oneshot::channel::<()>();
            let server = tokio::spawn(async move {
                let (mut stream, _) = accept_request(&listener).await;
                stream
                    .write_all(
                        format!("HTTP/1.1 200 OK\r\n{headers}Connection: close\r\n\r\n").as_bytes(),
                    )
                    .await
                    .unwrap();
                let _ = stream.write_all(&body).await;
                if expected_limit_error {
                    // 故意不结束body；下载必须在服务器允许发送剩余内容之前拒绝。
                    let _ = wait.await;
                }
            });
            let root = test_root();
            let source = GithubSource::new_with_api_base(
                "acme/tool",
                None,
                &format!("http://{address}"),
                root.join("tools"),
                root.join("cas"),
                SignaturePolicy::default(),
            )
            .unwrap()
            .with_archive_limits(hub_cas::transfer::TransferLimits {
                max_archive_bytes: 32,
                ..Default::default()
            });
            let result = tokio::time::timeout(
                Duration::from_secs(2),
                source.download_bytes(&format!("http://{address}/archive"), "tar.gz", None),
            )
            .await
            .expect("must reject before complete body is sent");
            if accepted {
                let (archive, _) = result.unwrap();
                assert_eq!(fs::metadata(&archive.0).unwrap().len(), 32);
                let path = archive.0.clone();
                drop(archive);
                assert!(!path.exists());
            } else {
                let error = result.unwrap_err();
                if expected_limit_error {
                    assert!(error.contains("max_archive_bytes=32"), "{error}");
                }
            }
            let temporary = root.join("cas/tmp");
            assert!(!temporary.exists() || fs::read_dir(temporary).unwrap().next().is_none());
            let _ = release.send(());
            finish_server(server).await;
        }
    }

    #[tokio::test]
    async fn cancelling_stream_download_removes_only_its_owned_partial() {
        let root = test_root();
        let temporary = root.join("cas/tmp");
        fs::create_dir_all(&temporary).unwrap();
        fs::write(temporary.join("unrelated.bin"), b"keep").unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let (release, wait) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(async move {
            let (mut stream, _) = accept_request(&listener).await;
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\ndata\r\n")
                .await
                .unwrap();
            let _ = wait.await;
        });
        let mut source = GithubSource::new_with_api_base(
            "acme/tool",
            None,
            &format!("http://{address}"),
            root.join("tools"),
            root.join("cas"),
            SignaturePolicy::default(),
        )
        .unwrap();
        let chunk_written = Arc::new(tokio::sync::Notify::new());
        source.download_chunk_observer = Some(chunk_written.clone());
        let download = tokio::spawn(async move {
            source
                .download_bytes(&format!("http://{address}/archive"), "tar.gz", None)
                .await
        });
        // 观察真实生产download路径接受首chunk的边界，不轮询tokio文件后台写长度。
        tokio::time::timeout(Duration::from_secs(2), chunk_written.notified())
            .await
            .unwrap();
        assert!(
            fs::read_dir(&temporary)
                .unwrap()
                .filter_map(Result::ok)
                .any(|entry| entry.file_name().to_string_lossy().starts_with("github-"))
        );
        download.abort();
        assert!(download.await.unwrap_err().is_cancelled());
        let paths: Vec<_> = fs::read_dir(&temporary)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(paths, vec![std::ffi::OsString::from("unrelated.bin")]);
        assert_eq!(fs::read(temporary.join("unrelated.bin")).unwrap(), b"keep");
        let _ = release.send(());
        finish_server(server).await;
    }

    async fn accept_request(listener: &TcpListener) -> (TcpStream, String) {
        let (mut stream, _) = tokio::time::timeout(Duration::from_secs(4), listener.accept())
            .await
            .expect("mock HTTP accept 超时")
            .expect("mock HTTP accept 失败");
        let request = tokio::time::timeout(Duration::from_secs(4), async {
            let mut request = Vec::new();
            let mut buffer = [0; 1024];
            loop {
                let read = stream.read(&mut buffer).await?;
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..read]);
                if request.windows(4).any(|part| part == b"\r\n\r\n") {
                    break;
                }
            }
            Ok::<_, std::io::Error>(request)
        })
        .await
        .expect("mock HTTP request read 超时")
        .expect("mock HTTP request read 失败");
        (stream, String::from_utf8_lossy(&request).into_owned())
    }

    async fn respond(stream: &mut TcpStream, content_type: &str, body: &[u8]) {
        tokio::time::timeout(Duration::from_secs(4), async {
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(header.as_bytes()).await?;
            stream.write_all(body).await
        })
        .await
        .expect("mock HTTP response write 超时")
        .expect("mock HTTP response write 失败");
    }

    async fn finish_server(mut server: JoinHandle<()>) {
        match tokio::time::timeout(Duration::from_secs(12), &mut server).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => panic!("mock HTTP 服务任务失败：{error}"),
            Err(_) => {
                server.abort();
                let _ = server.await;
                panic!("mock HTTP 服务任务超时，已取消该测试任务");
            }
        }
    }

    #[test]
    fn parses_repository_urls_and_encodes_refs() {
        assert_eq!(
            parse_repository("https://github.com/acme/tool.git").unwrap(),
            ("acme".into(), "tool".into())
        );
        assert_eq!(
            parse_repository("https://api.github.com/repos/acme/tool").unwrap(),
            ("acme".into(), "tool".into())
        );
        assert_eq!(
            encode_path_segment("feature/test branch"),
            "feature%2Ftest%20branch"
        );
        assert!(parse_repository("https://github.com/acme/tool/../../other").is_err());
    }

    #[tokio::test]
    async fn anonymous_source_skips_environment_and_credential_backend_and_never_sends_auth() {
        struct ForbiddenStore;
        impl CredentialStore for ForbiddenStore {
            fn load(&self, _: &CredentialScope) -> Result<Option<String>, String> {
                panic!("anonymous must never read credentials");
            }
            fn save(&self, _: &CredentialScope, _: &str) -> Result<(), String> {
                panic!("source never saves credentials");
            }
            fn remove(&self, _: &CredentialScope) -> Result<(), String> {
                panic!("source never removes credentials");
            }
        }
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, request) = accept_request(&listener).await;
            assert!(!request.to_ascii_lowercase().contains("authorization:"));
            respond(&mut stream, "application/json", br#"{"assets":[]}"#).await;
        });
        let source = GithubSource::new_with_api_base_and_auth_mode(
            "acme/tool",
            None,
            &format!("http://{address}"),
            test_root().join("tools"),
            test_root().join("cas"),
            SignaturePolicy::default(),
            GithubAuthMode::Anonymous,
        )
        .unwrap()
        .with_token("must-ignore-explicit")
        .with_credential_store(Arc::new(ForbiddenStore));
        assert!(source.environment_token.is_none());
        assert!(source.auth_token().await.unwrap().is_none());
        assert!(source.get_release(None).await.unwrap().is_some());
        finish_server(server).await;
    }

    #[test]
    fn rejects_credentials_downgrade_and_untrusted_plain_http_without_echoing_secrets() {
        for url in [
            "https://user:secret@api.github.com",
            "http://example.com/archive",
            "file:///secret",
            "https://api.github.com/#secret",
        ] {
            let error = checked_url(url).unwrap_err();
            assert!(!error.contains("secret"));
        }
        let api = Url::parse("https://api.github.com/releases").unwrap();
        assert!(redirect_destination(&api, "http://127.0.0.1/archive").is_err());
        assert!(redirect_destination(&api, "//user:secret@other.example/a").is_err());
        assert_eq!(
            redirect_destination(&api, "/asset").unwrap().as_str(),
            "https://api.github.com/asset"
        );
        assert_eq!(parse_repository("acme/tool.name").unwrap().1, "tool.name");
        assert!(parse_repository("https://unrelated.example/acme/tool").is_err());
    }

    #[tokio::test]
    async fn release_source_archive_fallback_uses_local_http_api() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let archive = b"test archive bytes".to_vec();
        let response_archive = archive.clone();
        let server = tokio::spawn(async move {
            for (content_type, body) in [
                (
                    "application/json",
                    format!(r#"{{"assets":[],"tarball_url":"http://{address}/archive"}}"#)
                        .into_bytes(),
                ),
                ("application/octet-stream", response_archive),
            ] {
                let (mut stream, request) = accept_request(&listener).await;
                if content_type == "application/json" {
                    assert!(request.starts_with("GET /repos/acme/tool/releases/latest "));
                } else {
                    assert!(request.starts_with("GET /archive "));
                }
                respond(&mut stream, content_type, &body).await;
            }
        });
        let source = GithubSource::new_with_api_base(
            "acme/tool",
            None,
            &format!("http://{address}"),
            test_root().join("tools"),
            test_root().join("cas"),
            SignaturePolicy::default(),
        )
        .unwrap();

        let downloaded = source.download_archive(None).await.unwrap();
        assert_eq!(fs::read(&downloaded.0.0).unwrap(), archive);
        assert!(downloaded.0.0.to_string_lossy().ends_with(".tar.gz"));
        finish_server(server).await;
    }

    #[tokio::test]
    async fn release_asset_is_preferred_and_sends_token() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let archive = b"release asset bytes".to_vec();
        let response_archive = archive.clone();
        let server = tokio::spawn(async move {
            for (content_type, body, expected_path) in [
                (
                    "application/json",
                    format!(
                        r#"{{"assets":[{{"name":"hub-tool.tar.gz","browser_download_url":"http://{address}/asset"}}],"tarball_url":"http://{address}/fallback"}}"#
                    )
                    .into_bytes(),
                    "/repos/acme/tool/releases/latest",
                ),
                (
                    "application/octet-stream",
                    response_archive,
                    "/asset",
                ),
            ] {
                let (mut stream, request) = accept_request(&listener).await;
                assert!(request.starts_with(&format!("GET {expected_path} ")));
                assert!(request.to_ascii_lowercase().contains("authorization: bearer test-token"));
                respond(&mut stream, content_type, &body).await;
            }
        });
        let source = GithubSource::new_with_api_base(
            "acme/tool",
            None,
            &format!("http://{address}"),
            test_root().join("tools"),
            test_root().join("cas"),
            SignaturePolicy::default(),
        )
        .unwrap()
        .with_token("test-token");

        let downloaded = source.download_archive(None).await.unwrap();
        assert_eq!(fs::read(&downloaded.0.0).unwrap(), archive);
        assert!(downloaded.0.0.to_string_lossy().ends_with(".tar.gz"));
        finish_server(server).await;
    }

    #[tokio::test]
    async fn rate_limit_response_is_reported_with_reset_time() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = accept_request(&listener).await;
            tokio::time::timeout(
                Duration::from_secs(4),
                stream.write_all(
                    b"HTTP/1.1 403 Forbidden\r\nx-ratelimit-remaining: 0\r\nx-ratelimit-reset: 12345\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                ),
            )
            .await
            .expect("mock HTTP rate-limit response 超时")
            .unwrap();
        });
        let source = GithubSource::new_with_api_base(
            "acme/tool",
            None,
            &format!("http://{address}"),
            test_root().join("tools"),
            test_root().join("cas"),
            SignaturePolicy::default(),
        )
        .unwrap();

        let error = source.download_archive(None).await.unwrap_err();
        assert!(error.contains("限流"));
        assert!(error.contains("reset=12345"));
        finish_server(server).await;
    }
}

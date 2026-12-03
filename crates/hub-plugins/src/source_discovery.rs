//! 来源清单版本发现；不安装、不切换 current，也不把 release tag 当工具版本。
use hub_core::Source;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// 选定来源/ref 中发现的工具版本；不是整个仓库所有历史版本的保证。
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VersionDiscovery {
    /// 匹配的工具 ID。
    pub tool_id: String,
    /// 调用方提供并校验的已装版本。
    pub installed_version: String,
    /// 同 ID 清单的最高 SemVer；来源没有该工具时为空。
    pub latest_version: Option<String>,
    /// 只有明确发现比已装版本更大的版本才为 true。
    pub update_available: bool,
}
impl VersionDiscovery {
    /// 校验受控CLI输出中的版本及比较结果，拒绝不一致的更新提示。
    #[must_use]
    pub fn is_consistent(&self) -> bool {
        let Ok(installed) = semver::Version::parse(&self.installed_version) else {
            return false;
        };
        match &self.latest_version {
            None => !self.update_available,
            Some(latest) => semver::Version::parse(latest).is_ok_and(|version| {
                self.update_available == version.cmp_precedence(&installed).is_gt()
            }),
        }
    }
}

/// 复用来源的真实 list 路径与认证/下载解包边界，异步等待最多30秒。
/// 发现是选定来源的清单观察，不替代安装时的制品签名与依赖校验。
///
/// # Errors
/// 已装版本无效、来源失败/超时、候选过多或相同ID清单版本无效时返回错误。
/// 这些错误不转换为“已是最新版”，外层不得自动重复有副作用操作。
pub async fn discover_version(
    source: &dyn Source,
    tool_id: &str,
    installed_version: &str,
) -> Result<VersionDiscovery, String> {
    let installed = semver::Version::parse(installed_version)
        .map_err(|_| "已装版本不是有效SemVer".to_owned())?;
    if tool_id.is_empty() || tool_id.len() > 200 {
        return Err("工具ID无效".into());
    }
    let available = tokio::time::timeout(Duration::from_secs(30), source.list())
        .await
        .map_err(|_| "来源版本检查超时".to_owned())??;
    if available.len() > 10_000 {
        return Err("来源候选超过10000项预算".into());
    }
    let mut latest = None;
    for manifest in available
        .into_iter()
        .filter(|manifest| manifest.tool.id == tool_id)
    {
        let candidate = semver::Version::parse(&manifest.tool.version)
            .map_err(|_| "来源工具清单版本无效".to_owned())?;
        if latest
            .as_ref()
            .is_none_or(|version| candidate.cmp_precedence(version).is_gt())
        {
            latest = Some(candidate);
        }
    }
    // 构建元数据不代表可升级的发布优先级，1.0.0+new 不高于 1.0.0+old。
    let update_available = latest
        .as_ref()
        .is_some_and(|version| version.cmp_precedence(&installed).is_gt());
    Ok(VersionDiscovery {
        tool_id: tool_id.into(),
        installed_version: installed_version.into(),
        latest_version: latest.map(|version| version.to_string()),
        update_available,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_local::LocalDirectorySource;

    #[tokio::test]
    async fn discovery_reads_real_local_manifests_without_installing_or_inventing_latest() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("version-discovery-{}", uuid::Uuid::new_v4()));
        let package = root.join("source/tool");
        std::fs::create_dir_all(&package).unwrap();
        std::fs::write(package.join("schema.json"), "{}").unwrap();
        let manifest = "[tool]\nid='com.example.discovery'\nname='Discovery'\nversion='1.0.0'\n[runtime]\nkind='exe'\nentry='tool.exe'\nmode='oneshot'\n[[provides]]\nname='echo'\ninput='schema.json'\noutput='schema.json'\n";
        std::fs::write(package.join("hub.tool.toml"), manifest).unwrap();
        let source =
            LocalDirectorySource::open(&package, root.join("tools"), root.join("store")).unwrap();
        let first = discover_version(&source, "com.example.discovery", "1.0.0")
            .await
            .unwrap();
        assert_eq!(first.latest_version.as_deref(), Some("1.0.0"));
        assert!(!first.update_available);
        std::fs::write(
            package.join("hub.tool.toml"),
            manifest.replace("version='1.0.0'", "version='1.0.0+new'"),
        )
        .unwrap();
        let same = discover_version(&source, "com.example.discovery", "1.0.0+old")
            .await
            .unwrap();
        assert!(!same.update_available, "构建元数据不产生新发布优先级");
        std::fs::write(
            package.join("hub.tool.toml"),
            manifest.replace("version='1.0.0'", "version='1.1.0'"),
        )
        .unwrap();
        let next = discover_version(&source, "com.example.discovery", "1.0.0")
            .await
            .unwrap();
        assert_eq!(next.latest_version.as_deref(), Some("1.1.0"));
        assert!(next.update_available);
        let absent = discover_version(&source, "com.example.absent", "1.0.0")
            .await
            .unwrap();
        assert_eq!(absent.latest_version, None);
        assert!(!absent.update_available);
        assert!(!root.join("tools/com.example.discovery").exists());
        assert!(!root.join("data/hub.sqlite3").exists());
    }
}

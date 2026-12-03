//! 用户显式配置的可安装来源；观察清单不授予安装、文件系统或调用权限。
use crate::source_github::GithubAuthMode;
use hub_protocol::ToolManifest;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path, time::Duration};

/// 单个来源的最多候选数；不是源遍历的OS级抢占保证。
pub const MAX_SOURCE_ITEMS: usize = 1_000;
/// 单来源序列化清单上限，为有界CLI输出保留余量。
pub const MAX_SOURCE_BYTES: usize = 256 * 1024;
/// 来源配置严格白名单；不接受token、任意API endpoint或系统搜索路径。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum CatalogSourceConfig {
    /// 用户明确选中的绝对目录；刷新只读该根或它的直接工具子目录。
    Local {
        /// 本机绝对目录，不接受相对目录或文件。
        location: String,
    },
    /// GitHub仓库的一个显式ref或来源原有默认release/归档策略。
    Github {
        /// 不含认证、查询或fragment的 <https://github.com/owner/repo>。
        location: String,
        /// 可选branch、tag或commit；不拿ref字符串充工具版本。
        #[serde(rename = "ref", default)]
        reference: Option<String>,
        /// anonymous明确跳过环境/系统凭据，auto保持原07来源顺序。
        #[serde(rename = "authMode", default)]
        auth_mode: GithubAuthMode,
    },
}
impl CatalogSourceConfig {
    /// 校验可持久化语法；不联网、不遍历目录，目录存在性由显式添加/刷新路径检查。
    ///
    /// # Errors
    /// 地址、绝对路径、ref或长度不满足白名单时返回固定错误，不回显输入。
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Local { location } => {
                if location.len() > 4096
                    || location.chars().any(char::is_control)
                    || !Path::new(location).is_absolute()
                {
                    return Err("本地目录来源必须是至多4096字节的绝对目录".into());
                }
            }
            Self::Github {
                location,
                reference,
                ..
            } => {
                if location.len() > 500 || location.contains(['\\', '%']) {
                    return Err("GitHub目录来源地址无效".into());
                }
                let parsed = reqwest::Url::parse(location)
                    .map_err(|_| "GitHub目录来源地址无效".to_owned())?;
                let raw_path = location
                    .split_once("://")
                    .and_then(|(_, rest)| rest.find('/').map(|index| &rest[index..]));
                if parsed.scheme() != "https"
                    || parsed.host_str() != Some("github.com")
                    || !parsed.username().is_empty()
                    || parsed.password().is_some()
                    || parsed.port().is_some()
                    || parsed.query().is_some()
                    || parsed.fragment().is_some()
                    || raw_path != Some(parsed.path())
                {
                    return Err("GitHub目录来源仅接受无凭据的https仓库地址".into());
                }
                let repository = parsed.path().trim_matches('/').trim_end_matches(".git");
                let parts: Vec<_> = repository.split('/').collect();
                if parts.len() != 2 || parts.iter().any(|part| !valid_id(part)) {
                    return Err("GitHub目录来源必须包含owner/repo".into());
                }
                if reference.as_ref().is_some_and(|value| {
                    value.is_empty()
                        || value.len() > 200
                        || value.contains("..")
                        || value.split('/').any(|part| part.is_empty() || part == ".")
                        || !value
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || b"._-/".contains(&byte))
                }) {
                    return Err("GitHub目录来源ref无效".into());
                }
            }
        }
        Ok(())
    }

    /// 转换成既有来源factory的固定参数；必须先校验，不接受caller自报endpoint。
    ///
    /// # Errors
    /// 配置语法无效时拒绝。
    pub fn source_argument(&self) -> Result<String, String> {
        self.validate()?;
        Ok(match self {
            Self::Local { location } => location.clone(),
            Self::Github {
                location,
                reference,
                ..
            } => reference.as_ref().map_or_else(
                || location.clone(),
                |reference| format!("{location}#{reference}"),
            ),
        })
    }

    /// 此来源是否显式匿名；本地来源不读取GitHub认证。
    #[must_use]
    pub fn anonymous(&self) -> bool {
        matches!(
            self,
            Self::Github {
                auth_mode: GithubAuthMode::Anonymous,
                ..
            }
        )
    }
}

/// 无运行路径、Schema、requires或secret的候选摘要；安装时必须重新读取并验签。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogCandidate {
    /// 清单工具ID。
    pub tool_id: String,
    /// 清单中的真实语义化版本。
    pub version: String,
    /// 清单显示名，渲染为普通文本。
    pub name: String,
    /// 清单描述，渲染为普通文本。
    pub description: String,
    /// 清单分类，未声明为空；宿主不伪造市场分类。
    pub category: Option<String>,
    /// 清单声明的平台，不等于已在该平台验证。
    pub platforms: Vec<String>,
}
impl CatalogCandidate {
    /// 校验CLI/持久缓存的固定摘要合同及预算。
    ///
    /// # Errors
    /// ID、SemVer、文字或平台列表超过边界时拒绝整次观察。
    pub fn validate(&self) -> Result<(), String> {
        if !valid_id(&self.tool_id)
            || self.version.len() > 200
            || semver::Version::parse(&self.version).is_err()
            || self.name.is_empty()
            || self.name.len() > 256
            || self.description.len() > 2048
            || self
                .category
                .as_ref()
                .is_some_and(|value| value.len() > 128)
            || self.platforms.len() > 16
            || self
                .platforms
                .iter()
                .any(|value| !matches!(value.as_str(), "windows" | "macos"))
        {
            return Err("目录候选清单无效或超过字段预算".into());
        }
        Ok(())
    }
}

pub(crate) fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && !value.starts_with('-')
        && !value.contains("..")
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

/// 校验指定安装候选的严格ID与版本，仅语法检查，不授予安装权限。
///
/// # Errors
/// ID或SemVer无效/过长时拒绝。
pub fn validate_selection(tool_id: &str, version: &str) -> Result<(), String> {
    if !valid_id(tool_id) || version.len() > 200 || semver::Version::parse(version).is_err() {
        Err("目录候选身份无效".into())
    } else {
        Ok(())
    }
}

/// 校验完整观察，不截断候选后假装成功，也不任意覆盖同ID/版本的歧义包。
///
/// # Errors
/// 数量、字节、字段或重复身份越界时失败。
pub fn validate_candidates(items: &[CatalogCandidate]) -> Result<(), String> {
    if items.len() > MAX_SOURCE_ITEMS {
        return Err("目录来源候选超过1000项预算".into());
    }
    let mut identities = HashSet::new();
    for item in items {
        item.validate()?;
        if !identities.insert((&item.tool_id, &item.version)) {
            return Err("目录来源存在重复工具版本身份".into());
        }
    }
    if serde_json::to_vec(items).map_or(true, |bytes| bytes.len() > MAX_SOURCE_BYTES) {
        return Err("目录来源清单超过256KiB预算".into());
    }
    Ok(())
}

/// 通过实际Source trait观察所有候选；不安装、不改current，不将release tag当版本。
/// 30秒仅异步等待期限；外层有界Child负责同步本地IO卡住时的所有权/清退。
///
/// # Errors
/// 来源失败/超时、清单不合法、重复或超过预算时失败，不能解释为空来源。
pub async fn discover_catalog(
    source: &dyn hub_core::Source,
) -> Result<Vec<CatalogCandidate>, String> {
    let manifests = tokio::time::timeout(Duration::from_secs(30), source.list())
        .await
        .map_err(|_| "目录来源检查超时".to_owned())??;
    summarize_catalog(manifests)
}

/// 将来源实际清单转换为有界摘要；包内Schema/路径语义仍由实际来源的严格loader校验。
///
/// # Errors
/// 无效清单、摘要或预算失败时拒绝整次观察。
pub fn summarize_catalog(manifests: Vec<ToolManifest>) -> Result<Vec<CatalogCandidate>, String> {
    if manifests.len() > MAX_SOURCE_ITEMS {
        return Err("目录来源候选超过1000项预算".into());
    }
    let mut items = Vec::with_capacity(manifests.len());
    for manifest in manifests {
        items.push(CatalogCandidate {
            tool_id: manifest.tool.id,
            version: manifest.tool.version,
            name: manifest.tool.name,
            description: manifest.tool.description,
            category: manifest.tool.category,
            platforms: manifest.tool.platforms,
        });
    }
    validate_candidates(&items)?;
    items.sort_by(|left, right| {
        (&left.category, &left.tool_id, &left.version).cmp(&(
            &right.category,
            &right.tool_id,
            &right.version,
        ))
    });
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn catalog_source_contract_rejects_secrets_endpoints_traversal_and_ambiguous_candidates() {
        for input in [
            json!({"kind":"github","location":"https://user:secret@github.com/a/b"}),
            json!({"kind":"github","location":"https://github.com/a/b?token=secret"}),
            json!({"kind":"github","location":"https://github.com/a/../b"}),
            json!({"kind":"github","location":"https://github.com/a/b","ref":"../main"}),
            json!({"kind":"github","location":"https://github.com/a/b","token":"secret"}),
            json!({"kind":"github","location":"http://127.0.0.1/a/b"}),
            json!({"kind":"local","location":"relative"}),
        ] {
            let rejected = serde_json::from_value::<CatalogSourceConfig>(input)
                .map(|source| source.validate().is_err())
                .unwrap_or(true);
            assert!(rejected);
        }
        let candidate = CatalogCandidate {
            tool_id: "com.example.catalog".into(),
            version: "1.0.0".into(),
            name: "Catalog".into(),
            description: String::new(),
            category: None,
            platforms: Vec::new(),
        };
        assert!(validate_candidates(&[candidate.clone(), candidate]).is_err());
    }
}

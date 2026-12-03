//! 工具和插件清单定义、解析及语义校验。
#![allow(missing_docs)]

use schemars::JsonSchema;
use semver::VersionReq;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolManifest {
    pub tool: ToolInfo,
    pub runtime: RuntimeConfig,
    #[serde(default)]
    pub provides: Vec<ProvidedCapability>,
    #[serde(default)]
    pub requires: Vec<RequiredCapability>,
    #[serde(default)]
    pub dependencies: Dependencies,
    #[serde(default)]
    pub events: EventConfig,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ui: Vec<UiContribution>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeKind {
    Python,
    Exe,
    Node,
    Dcc,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    Oneshot,
    Daemon,
    Attached,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeTransport {
    Tcp,
    Stdio,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RuntimeConfig {
    pub kind: RuntimeKind,
    pub entry: String,
    pub mode: RunMode,
    #[serde(default)]
    pub transport: Option<RuntimeTransport>,
    #[serde(default)]
    pub python: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub host_versions: Option<String>,
    #[serde(default)]
    pub max_concurrency: Option<usize>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProvidedCapability {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub input: String,
    pub output: String,
    #[serde(default)]
    pub streaming: bool,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    #[serde(default)]
    pub suggest_ai: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RequiredCapability {
    pub capability: String,
    pub version: String,
    #[serde(default)]
    pub optional: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct Dependencies {
    #[serde(default)]
    pub python: Vec<String>,
    #[serde(default)]
    pub tools: Vec<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct EventConfig {
    #[serde(default)]
    pub publishes: Vec<String>,
    #[serde(default)]
    pub subscribes: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PluginManifest {
    pub plugin: PluginInfo,
    pub implements: Vec<PluginImplementation>,
    #[serde(default)]
    pub runtime: PluginRuntimeKind,
    pub entry: String,
    #[serde(default)]
    pub ui: Vec<UiContribution>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<RequiredCapability>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<PluginSettingsContribution>,
}
/// 插件普通设置贡献；Schema路径相对包根，不用于凭据或授权策略。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PluginSettingsContribution {
    pub id: String,
    pub title: String,
    pub schema: String,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PluginRuntimeKind {
    /// 根据入口扩展名选择 Python、Node 或原生可执行文件，兼容旧清单。
    #[default]
    Auto,
    /// 由 Python 解释器启动入口。
    Python,
    /// 由 Node.js 启动入口。
    Node,
    /// 将入口作为原生可执行文件启动。
    Exe,
}
impl PluginManifest {
    /// 获取明确的插件运行时，旧版 auto 清单按入口扩展名推断。
    #[must_use]
    pub fn effective_runtime(&self) -> PluginRuntimeKind {
        if self.runtime != PluginRuntimeKind::Auto {
            return self.runtime;
        }
        match Path::new(&self.entry)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("py") => PluginRuntimeKind::Python,
            Some("js" | "mjs" | "cjs") => PluginRuntimeKind::Node,
            _ => PluginRuntimeKind::Exe,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionPoint {
    Transport,
    Runtime,
    Source,
    DataProvider,
    Middleware,
    Ui,
    Gateway,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PluginImplementation {
    pub extension: ExtensionPoint,
    pub id: String,
    #[serde(default)]
    pub priority: i32,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UiContribution {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub entry: String,
}

/// 指向字段的清单校验诊断。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestIssue {
    /// 清单文件路径。
    pub file: PathBuf,
    /// TOML 字段路径。
    pub field: String,
    /// 错误描述和修复建议。
    pub message: String,
}
impl std::fmt::Display for ManifestIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.file.display(),
            self.field,
            self.message
        )
    }
}

/// 清单解析或校验失败。
#[derive(Debug, Error)]
pub enum ManifestError {
    /// 文件读取失败。
    #[error("读取清单失败：{0}")]
    Io(#[from] std::io::Error),
    /// TOML 语法或类型错误。
    #[error("清单 TOML 错误：{0}")]
    Toml(String),
    /// 字段级语义错误。
    #[error("清单校验失败：{0:?}")]
    Invalid(Vec<ManifestIssue>),
}

/// 读取并校验工具清单。
///
/// # Errors
/// 文件无法读取、TOML 无效或字段/Schema 校验失败时返回诊断。
pub fn load_tool_manifest(path: impl AsRef<Path>) -> Result<ToolManifest, ManifestError> {
    let path = path.as_ref();
    let source = fs::read_to_string(path)?;
    let manifest = toml::from_str(&source)
        .map_err(|e: toml::de::Error| ManifestError::Toml(format_toml_error(path, &source, &e)))?;
    validate_tool_manifest(path, &manifest)?;
    Ok(manifest)
}
/// 读取并校验插件清单。
///
/// # Errors
/// 文件无法读取、TOML 无效或字段校验失败时返回诊断。
pub fn load_plugin_manifest(path: impl AsRef<Path>) -> Result<PluginManifest, ManifestError> {
    let path = path.as_ref();
    let source = fs::read_to_string(path)?;
    let manifest = toml::from_str(&source)
        .map_err(|e: toml::de::Error| ManifestError::Toml(format_toml_error(path, &source, &e)))?;
    validate_plugin_manifest(path, &manifest)?;
    Ok(manifest)
}
fn format_toml_error(path: &Path, source: &str, error: &toml::de::Error) -> String {
    if let Some(span) = error.span() {
        let prefix = &source[..span.start.min(source.len())];
        let line = prefix.chars().filter(|c| *c == char::from(10)).count() + 1;
        let col = prefix
            .chars()
            .rev()
            .take_while(|c| *c != char::from(10))
            .count()
            + 1;
        format!("{}:{line}:{col}: {error}", path.display())
    } else {
        format!("{}: {error}", path.display())
    }
}
fn issue(
    path: &Path,
    field: impl Into<String>,
    message: impl Into<String>,
    out: &mut Vec<ManifestIssue>,
) {
    out.push(ManifestIssue {
        file: path.to_owned(),
        field: field.into(),
        message: message.into(),
    });
}
fn valid_id(id: &str) -> bool {
    let parts: Vec<_> = id.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
                && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}
fn valid_semver(value: &str) -> bool {
    semver::Version::parse(value).is_ok()
}

/// 清单内部文件路径必须是可移植的包相对路径。
fn valid_package_path(value: &str) -> bool {
    !value.trim().is_empty()
        && !value.contains('\\')
        && !value.contains(':')
        && !Path::new(value).is_absolute()
        && Path::new(value)
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_)))
}

/// 路径存在（或其最深现存父目录）时，拒绝通过符号链接越出 manifest 根目录。
fn reference_escapes_package(manifest_path: &Path, reference: &str) -> bool {
    let package_root = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let Ok(root) = fs::canonicalize(package_root) else {
        return false;
    };
    let mut candidate = package_root.join(reference);
    loop {
        if let Ok(resolved) = fs::canonicalize(&candidate) {
            return !resolved.starts_with(&root);
        }
        if !candidate.pop() {
            return false;
        }
    }
}

/// 校验工具清单和引用的 JSON Schema 文件。
///
/// # Errors
/// 字段、SemVer 约束或引用的 Schema 无效时返回字段级诊断。
#[allow(clippy::too_many_lines)]
pub fn validate_tool_manifest(
    path: impl AsRef<Path>,
    m: &ToolManifest,
) -> Result<(), ManifestError> {
    let path = path.as_ref();
    let mut errors = Vec::new();
    if !valid_id(&m.tool.id) {
        issue(
            path,
            "tool.id",
            "必须是至少两段的反向域名 ID，例如 com.example.tool；请修正 ID。",
            &mut errors,
        );
    }
    if !valid_semver(&m.tool.version) {
        issue(
            path,
            "tool.version",
            "必须是完整语义化版本，例如 1.2.3。",
            &mut errors,
        );
    }
    if m.tool.name.trim().is_empty() {
        issue(path, "tool.name", "名称不能为空。", &mut errors);
    }
    if let Some(icon) = m.tool.icon.as_deref() {
        if !valid_package_path(icon) {
            issue(
                path,
                "tool.icon",
                "图标路径必须是包内相对路径，使用正斜线且不能包含 `..`、绝对前缀或空值。",
                &mut errors,
            );
        } else if reference_escapes_package(path, icon) {
            issue(
                path,
                "tool.icon",
                "图标路径不能通过符号链接解析到工具包目录以外。",
                &mut errors,
            );
        } else {
            let ext = Path::new(icon)
                .extension()
                .and_then(|value| value.to_str())
                .map(str::to_ascii_lowercase);
            if !matches!(
                ext.as_deref(),
                Some("svg" | "png" | "webp" | "ico" | "jpg" | "jpeg")
            ) {
                issue(
                    path,
                    "tool.icon",
                    "图标文件扩展名必须是 svg、png、webp、ico、jpg 或 jpeg。",
                    &mut errors,
                );
            } else if path.is_file() {
                let icon_path = path.parent().unwrap_or_else(|| Path::new(".")).join(icon);
                if !icon_path.is_file() {
                    issue(
                        path,
                        "tool.icon",
                        format!("图标文件 {icon} 不存在；请在工具包内提供该图标文件。"),
                        &mut errors,
                    );
                }
            }
        }
    }
    if !valid_package_path(&m.runtime.entry) {
        issue(
            path,
            "runtime.entry",
            "入口必须是包内相对路径，使用正斜线且不能包含 `..`、绝对前缀或空值。",
            &mut errors,
        );
    } else if reference_escapes_package(path, &m.runtime.entry) {
        issue(
            path,
            "runtime.entry",
            "入口不能通过符号链接解析到工具包目录以外。",
            &mut errors,
        );
    }
    if m.runtime.kind == RuntimeKind::Python && m.runtime.python.is_none() {
        issue(
            path,
            "runtime.python",
            "Python 运行时必须声明 Python 版本范围。",
            &mut errors,
        );
    }
    if m.runtime.kind == RuntimeKind::Dcc && m.runtime.host.as_deref().is_none_or(str::is_empty) {
        issue(
            path,
            "runtime.host",
            "DCC 运行时必须声明宿主，例如 maya 或 blender。",
            &mut errors,
        );
    }
    if m.runtime.kind == RuntimeKind::Dcc
        && m.runtime.host_versions.as_deref().is_none_or(str::is_empty)
    {
        issue(
            path,
            "runtime.host_versions",
            "DCC 运行时必须声明宿主版本范围。",
            &mut errors,
        );
    }
    if m.runtime.max_concurrency == Some(0) {
        issue(
            path,
            "runtime.max_concurrency",
            "并发上限必须大于 0。",
            &mut errors,
        );
    }
    let mut names = HashSet::new();
    for (i, capability) in m.provides.iter().enumerate() {
        if !names.insert(&capability.name) {
            issue(
                path,
                format!("provides[{i}].name"),
                "能力名重复；请为每项提供唯一名称。",
                &mut errors,
            );
        }
        for (field, schema_file) in [("input", &capability.input), ("output", &capability.output)] {
            if !valid_package_path(schema_file) {
                issue(
                    path,
                    format!("provides[{i}].{field}"),
                    "Schema 路径必须是包内相对路径，使用正斜线且不能包含 `..`、绝对前缀或空值。",
                    &mut errors,
                );
                continue;
            }
            let schema_path = path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(schema_file);
            let package_root = path.parent().unwrap_or_else(|| Path::new("."));
            let canonical_inside_package = fs::canonicalize(&schema_path)
                .ok()
                .zip(fs::canonicalize(package_root).ok())
                .is_some_and(|(schema, root)| schema.starts_with(root));
            if !canonical_inside_package {
                issue(
                    path,
                    format!("provides[{i}].{field}"),
                    format!(
                        "Schema 文件 {schema_file} 必须存在于工具包内；请创建文件或修正路径，不能通过符号链接逃出包目录。"
                    ),
                    &mut errors,
                );
                continue;
            }
            match fs::read_to_string(&schema_path) {
                Err(e) => issue(
                    path,
                    format!("provides[{i}].{field}"),
                    format!(
                        "Schema 文件 {} 不存在或不可读（{e}）；请创建该文件。",
                        schema_path.display()
                    ),
                    &mut errors,
                ),
                Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                    Err(e) => issue(
                        path,
                        format!("provides[{i}].{field}"),
                        format!("Schema 文件 {schema_file} 不是合法 JSON（{e}）；请修复 JSON。"),
                        &mut errors,
                    ),
                    Ok(schema) => {
                        if let Err(e) = jsonschema::JSONSchema::compile(&schema) {
                            issue(
                                path,
                                format!("provides[{i}].{field}"),
                                format!(
                                    "Schema 文件 {schema_file} 无效（{e}）；请检查 schema 结构。"
                                ),
                                &mut errors,
                            );
                        }
                    }
                },
            }
        }
    }
    validate_requirements(path, &m.requires, &mut errors);
    validate_ui(path, &m.ui, &mut errors);
    for (i, platform) in m.tool.platforms.iter().enumerate() {
        if !["windows", "macos"].contains(&platform.as_str()) {
            issue(
                path,
                format!("tool.platforms[{i}]"),
                "平台必须是 windows 或 macos。",
                &mut errors,
            );
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ManifestError::Invalid(errors))
    }
}

fn validate_requirements(
    path: &Path,
    requirements: &[RequiredCapability],
    errors: &mut Vec<ManifestIssue>,
) {
    for (i, requirement) in requirements.iter().enumerate() {
        if VersionReq::parse(&requirement.version).is_err() {
            issue(
                path,
                format!("requires[{i}].version"),
                "不是合法的 SemVer 版本范围，例如 ^1.2。",
                errors,
            );
        }
    }
}
/// 校验插件清单字段和声明。
///
/// # Errors
/// 插件身份、扩展点或 UI 贡献点字段无效时返回字段级诊断。
pub fn validate_plugin_manifest(
    path: impl AsRef<Path>,
    m: &PluginManifest,
) -> Result<(), ManifestError> {
    let path = path.as_ref();
    let mut errors = Vec::new();
    if !valid_id(&m.plugin.id) {
        issue(
            path,
            "plugin.id",
            "必须是至少两段的反向域名 ID，例如 com.example.plugin。",
            &mut errors,
        );
    }
    if !valid_semver(&m.plugin.version) {
        issue(
            path,
            "plugin.version",
            "必须是完整语义化版本，例如 1.2.3。",
            &mut errors,
        );
    }
    let mut dependencies = HashSet::new();
    for (index, dependency) in m.plugin.dependencies.iter().enumerate() {
        if !valid_id(dependency) || dependency == &m.plugin.id || !dependencies.insert(dependency) {
            issue(
                path,
                format!("plugin.dependencies[{index}]"),
                "插件依赖必须是唯一、有效且非自身的插件 ID。",
                &mut errors,
            );
        }
    }
    if !valid_package_path(&m.entry) {
        issue(
            path,
            "entry",
            "插件入口必须是包内相对路径，使用正斜线且不能包含 `..`、绝对前缀或空值。",
            &mut errors,
        );
    } else if reference_escapes_package(path, &m.entry) {
        issue(
            path,
            "entry",
            "插件入口不能通过符号链接解析到插件包目录以外。",
            &mut errors,
        );
    }
    if m.implements.is_empty() {
        issue(path, "implements", "至少声明一个扩展点实现。", &mut errors);
    }
    let mut ids = HashSet::new();
    for (i, implementation) in m.implements.iter().enumerate() {
        if !ids.insert((&implementation.extension, &implementation.id)) {
            issue(
                path,
                format!("implements[{i}].id"),
                "同一扩展点的实现 ID 不可重复。",
                &mut errors,
            );
        }
    }
    validate_requirements(path, &m.requires, &mut errors);
    validate_ui(path, &m.ui, &mut errors);
    validate_settings(path, &m.settings, &mut errors);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ManifestError::Invalid(errors))
    }
}

fn validate_settings(
    path: &Path,
    settings: &[PluginSettingsContribution],
    errors: &mut Vec<ManifestIssue>,
) {
    if settings.len() > 32 {
        issue(path, "settings", "设置贡献不能超过32项。", errors);
    }
    let mut ids = HashSet::new();
    for (index, settings) in settings.iter().enumerate() {
        if settings.id.is_empty()
            || settings.id.len() > 200
            || settings.id.starts_with('-')
            || settings.id.contains("..")
            || !settings
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            || !ids.insert(&settings.id)
        {
            issue(
                path,
                format!("settings[{index}].id"),
                "设置贡献ID无效或重复。",
                errors,
            );
        }
        if settings.title.is_empty() || settings.title.len() > 512 {
            issue(
                path,
                format!("settings[{index}].title"),
                "设置贡献标题不能为空且不超过512字节。",
                errors,
            );
        }
        if !valid_package_path(&settings.schema)
            || reference_escapes_package(path, &settings.schema)
        {
            issue(
                path,
                format!("settings[{index}].schema"),
                "设置Schema必须是包内安全相对路径。",
                errors,
            );
        }
    }
}

fn validate_ui(path: &Path, contributions: &[UiContribution], errors: &mut Vec<ManifestIssue>) {
    for (i, ui) in contributions.iter().enumerate() {
        if !["panel", "menu", "tool_action"].contains(&ui.kind.as_str()) {
            issue(
                path,
                format!("ui[{i}].kind"),
                "必须是 panel、menu 或 tool_action。",
                errors,
            );
        }
        if ui.id.trim().is_empty() {
            issue(
                path,
                format!("ui[{i}].id"),
                "UI 贡献点 ID 不能为空。",
                errors,
            );
        }
        if !valid_package_path(&ui.entry) {
            issue(
                path,
                format!("ui[{i}].entry"),
                "UI 贡献点入口必须是包内相对路径，使用正斜线且不能包含 `..`、绝对前缀或空值。",
                errors,
            );
        } else if reference_escapes_package(path, &ui.entry) {
            issue(
                path,
                format!("ui[{i}].entry"),
                "UI 入口不能通过符号链接解析到贡献所属包目录以外。",
                errors,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    #[test]
    fn legacy_manifest_json_bytes_are_a_compatibility_fixture() {
        let tool: ToolManifest = serde_json::from_str(LEGACY_TOOL_JSON).unwrap();
        let plugin: PluginManifest = serde_json::from_str(LEGACY_PLUGIN_JSON).unwrap();
        assert_eq!(serde_json::to_string(&tool).unwrap(), LEGACY_TOOL_JSON);
        assert_eq!(serde_json::to_string(&plugin).unwrap(), LEGACY_PLUGIN_JSON);
    }

    #[test]
    fn tool_icon_validates_package_relative_image_and_preserves_legacy_none() {
        let mut manifest = tool();
        assert_eq!(manifest.tool.icon, None);
        manifest.tool.icon = Some("icon.svg".into());
        let dir = temp();
        fs::write(
            dir.join("icon.svg"),
            "<svg xmlns='http://www.w3.org/2000/svg'/>",
        )
        .unwrap();
        let manifest_path = dir.join("hub.tool.toml");
        fs::write(&manifest_path, toml::to_string(&manifest).unwrap()).unwrap();
        assert!(validate_tool_manifest(&manifest_path, &manifest).is_ok());

        for bad in [
            "../escape.svg",
            "C:/abs/icon.svg",
            "icon.exe",
            "missing.svg",
        ] {
            manifest.tool.icon = Some(bad.into());
            assert!(
                validate_tool_manifest(&manifest_path, &manifest)
                    .unwrap_err()
                    .to_string()
                    .contains("tool.icon"),
                "expected tool.icon error for {bad}"
            );
        }
        let _ = fs::remove_dir_all(dir);
    }
    const LEGACY_TOOL_JSON: &str = r#"{"tool":{"id":"com.example.legacy","name":"Legacy","version":"1.0.0","description":"","platforms":[],"category":null},"runtime":{"kind":"exe","entry":"tool.exe","mode":"daemon","transport":null,"python":null,"host":null,"host_versions":null,"max_concurrency":null},"provides":[],"requires":[],"dependencies":{"python":[],"tools":[]},"events":{"publishes":[],"subscribes":[]}}"#;
    const LEGACY_PLUGIN_JSON: &str = r#"{"plugin":{"id":"com.example.legacy-plugin","name":"Legacy plugin","version":"1.0.0","description":"","dependencies":[]},"implements":[{"extension":"ui","id":"panel","priority":0}],"runtime":"exe","entry":"plugin.exe","ui":[]}"#;
    #[test]
    fn ui_and_plugin_requires_are_optional_empty_and_validate_like_existing_declarations() {
        let mut tool: ToolManifest = serde_json::from_str(LEGACY_TOOL_JSON).unwrap();
        let mut plugin: PluginManifest = serde_json::from_str(LEGACY_PLUGIN_JSON).unwrap();
        assert!(tool.ui.is_empty());
        assert!(plugin.requires.is_empty());
        let mut explicit_tool: serde_json::Value = serde_json::from_str(LEGACY_TOOL_JSON).unwrap();
        explicit_tool["ui"] = serde_json::json!([]);
        assert_eq!(
            serde_json::to_string(&serde_json::from_value::<ToolManifest>(explicit_tool).unwrap())
                .unwrap(),
            LEGACY_TOOL_JSON
        );
        let mut explicit_plugin: serde_json::Value =
            serde_json::from_str(LEGACY_PLUGIN_JSON).unwrap();
        explicit_plugin["requires"] = serde_json::json!([]);
        explicit_plugin["settings"] = serde_json::json!([]);
        assert_eq!(
            serde_json::to_string(
                &serde_json::from_value::<PluginManifest>(explicit_plugin).unwrap()
            )
            .unwrap(),
            LEGACY_PLUGIN_JSON
        );
        tool.ui.push(UiContribution {
            kind: "panel".into(),
            id: "dashboard.main".into(),
            title: "Dashboard".into(),
            entry: "ui/index.html".into(),
        });
        plugin.requires.push(RequiredCapability {
            capability: "com.example.target.run".into(),
            version: "^1".into(),
            optional: false,
        });
        assert!(validate_tool_manifest("hub.tool.toml", &tool).is_ok());
        assert!(validate_plugin_manifest("hub.plugin.toml", &plugin).is_ok());
        let json = serde_json::to_value(&tool).unwrap();
        assert_eq!(json["ui"][0]["entry"], "ui/index.html");
        assert_eq!(
            serde_json::to_value(&plugin).unwrap()["requires"][0]["capability"],
            "com.example.target.run"
        );
        for entry in [
            "../secret.html",
            "C:/secret.html",
            "ui/../../secret.html",
            "ui\\secret.html",
        ] {
            tool.ui[0].entry = entry.into();
            assert!(
                validate_tool_manifest("hub.tool.toml", &tool)
                    .unwrap_err()
                    .to_string()
                    .contains("ui[0].entry")
            );
        }
        plugin.requires[0].version = "not-semver".into();
        assert!(
            validate_plugin_manifest("hub.plugin.toml", &plugin)
                .unwrap_err()
                .to_string()
                .contains("requires[0].version")
        );
    }
    #[test]
    fn plugin_settings_declarations_are_strict_unique_bounded_and_package_relative() {
        let mut plugin: PluginManifest = serde_json::from_str(LEGACY_PLUGIN_JSON).unwrap();
        assert!(plugin.settings.is_empty());
        plugin.settings.push(PluginSettingsContribution {
            id: "display".into(),
            title: "Display".into(),
            schema: "settings/display.json".into(),
        });
        assert!(validate_plugin_manifest("hub.plugin.toml", &plugin).is_ok());
        let mut raw = serde_json::to_value(&plugin).unwrap();
        raw["settings"][0]["extra"] = serde_json::json!(true);
        assert!(serde_json::from_value::<PluginManifest>(raw).is_err());
        plugin.settings.push(plugin.settings[0].clone());
        assert!(validate_plugin_manifest("hub.plugin.toml", &plugin).is_err());
        plugin.settings.pop();
        for path in [
            "../other.json",
            "C:/other.json",
            "settings\\other.json",
            "https://invalid.example/schema",
        ] {
            plugin.settings[0].schema = path.into();
            assert!(
                validate_plugin_manifest("hub.plugin.toml", &plugin).is_err(),
                "{path}"
            );
        }
        plugin.settings[0].schema = "settings.json".into();
        plugin.settings[0].title.clear();
        assert!(validate_plugin_manifest("hub.plugin.toml", &plugin).is_err());
        plugin.settings[0].title = "Display".into();
        plugin.settings = vec![plugin.settings[0].clone(); 33];
        assert!(validate_plugin_manifest("hub.plugin.toml", &plugin).is_err());
    }
    fn temp() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "hub-manifest-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        for name in ["input.json", "output.json"] {
            fs::write(path.join(name), r#"{"type":"object"}"#).unwrap();
        }
        path
    }
    fn tool() -> ToolManifest {
        ToolManifest {
            tool: ToolInfo {
                id: "com.example.exporter".into(),
                name: "Exporter".into(),
                version: "1.2.3".into(),
                description: String::new(),
                platforms: vec!["windows".into(), "macos".into()],
                category: None,
                icon: None,
            },
            runtime: RuntimeConfig {
                kind: RuntimeKind::Python,
                entry: "main.py".into(),
                mode: RunMode::Oneshot,
                transport: None,
                python: Some(">=3.9".into()),
                host: None,
                host_versions: None,
                max_concurrency: None,
            },
            provides: vec![ProvidedCapability {
                name: "export".into(),
                description: String::new(),
                input: "input.json".into(),
                output: "output.json".into(),
                streaming: false,
                timeout_ms: None,
                suggest_ai: false,
            }],
            requires: vec![RequiredCapability {
                capability: "com.example.converter.convert".into(),
                version: "^2".into(),
                optional: false,
            }],
            dependencies: Dependencies::default(),
            events: EventConfig::default(),
            ui: Vec::new(),
        }
    }
    #[test]
    fn legal_manifest_and_schema_files_pass() {
        let dir = temp();
        assert!(validate_tool_manifest(dir.join("hub.tool.toml"), &tool()).is_ok());
        let path = dir.join("hub.tool.toml");
        fs::write(&path, toml::to_string(&tool()).unwrap()).unwrap();
        assert_eq!(
            load_tool_manifest(&path).unwrap().tool.id,
            "com.example.exporter"
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn attached_mode_accepts_generic_python_runtime_without_host_adapter() {
        let dir = temp();
        let mut manifest = tool();
        manifest.runtime.mode = RunMode::Attached;
        assert!(validate_tool_manifest(dir.join("hub.tool.toml"), &manifest).is_ok());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stdio_transport_is_a_valid_optional_runtime_setting() {
        let dir = temp();
        let mut manifest = tool();
        manifest.runtime.transport = Some(RuntimeTransport::Stdio);
        let path = dir.join("hub.tool.toml");
        fs::write(&path, toml::to_string(&manifest).unwrap()).unwrap();
        let decoded = load_tool_manifest(&path).unwrap();
        assert_eq!(decoded.runtime.transport, Some(RuntimeTransport::Stdio));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn id_semver_schema_requirements_and_duplicate_names_report_fields() {
        let dir = temp();
        let mut manifest = tool();
        manifest.tool.id = "bad".into();
        manifest.tool.version = "v1".into();
        manifest.requires[0].version = "bad range".into();
        manifest.provides.push(manifest.provides[0].clone());
        manifest.provides[0].input = "missing.json".into();
        let error = validate_tool_manifest(dir.join("hub.tool.toml"), &manifest)
            .unwrap_err()
            .to_string();
        for field in [
            "tool.id",
            "tool.version",
            "requires[0].version",
            "provides[0].input",
            "provides[1].name",
        ] {
            assert!(error.contains(field), "missing {field}: {error}");
        }
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn runtime_kind_requires_kind_specific_fields() {
        let dir = temp();
        let mut manifest = tool();
        manifest.runtime.python = None;
        assert!(
            validate_tool_manifest(dir.join("tool"), &manifest)
                .unwrap_err()
                .to_string()
                .contains("runtime.python")
        );
        manifest.runtime.kind = RuntimeKind::Dcc;
        manifest.runtime.host = None;
        manifest.runtime.host_versions = None;
        let error = validate_tool_manifest(dir.join("tool"), &manifest)
            .unwrap_err()
            .to_string();
        assert!(error.contains("runtime.host") && error.contains("runtime.host_versions"));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn schema_json_must_be_valid() {
        let dir = temp();
        fs::write(dir.join("input.json"), "not json").unwrap();
        assert!(
            validate_tool_manifest(dir.join("tool"), &tool())
                .unwrap_err()
                .to_string()
                .contains("provides[0].input")
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn package_paths_cannot_escape_the_manifest_directory() {
        let dir = temp();
        let manifest_path = dir.join("hub.tool.toml");
        let mut manifest = tool();
        manifest.runtime.entry = "../outside.py".into();
        manifest.provides[0].input = "../outside.json".into();
        manifest.provides[0].output = "C:/outside.json".into();
        let error = validate_tool_manifest(&manifest_path, &manifest)
            .unwrap_err()
            .to_string();
        for field in ["runtime.entry", "provides[0].input", "provides[0].output"] {
            assert!(error.contains(field), "missing {field}: {error}");
        }

        manifest.runtime.entry = "nested\\entry.py".into();
        assert!(
            validate_tool_manifest(&manifest_path, &manifest)
                .unwrap_err()
                .to_string()
                .contains("runtime.entry")
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn schema_symlink_cannot_escape_the_tool_package() {
        use std::os::unix::fs::symlink;
        let dir = temp();
        let outside = dir.with_extension("outside.json");
        fs::write(&outside, r#"{\"type\":\"object\"}"#).unwrap();
        fs::create_dir(dir.join("schemas")).unwrap();
        symlink(&outside, dir.join("schemas/output.json")).unwrap();
        let mut manifest = tool();
        manifest.provides[0].output = "schemas/output.json".into();
        let error = validate_tool_manifest(dir.join("hub.tool.toml"), &manifest)
            .unwrap_err()
            .to_string();
        assert!(error.contains("provides[0].output"), "{error}");
        fs::remove_dir_all(dir).unwrap();
        fs::remove_file(outside).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn runtime_entry_symlink_cannot_escape_the_tool_package() {
        use std::os::unix::fs::symlink;
        let dir = temp();
        let outside = dir.with_extension("outside.py");
        fs::write(&outside, "pass\n").unwrap();
        symlink(&outside, dir.join("main.py")).unwrap();
        let error = validate_tool_manifest(dir.join("hub.tool.toml"), &tool())
            .unwrap_err()
            .to_string();
        assert!(error.contains("runtime.entry"), "{error}");
        fs::remove_dir_all(dir).unwrap();
        fs::remove_file(outside).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn plugin_entry_and_ui_symlinks_cannot_escape_the_package() {
        use std::os::unix::fs::symlink;
        let dir = temp();
        let outside = dir.with_extension("outside.html");
        fs::write(&outside, "<html></html>").unwrap();
        symlink(&outside, dir.join("main.py")).unwrap();
        symlink(&outside, dir.join("ui.html")).unwrap();
        let manifest = PluginManifest {
            plugin: PluginInfo {
                id: "com.example.plugin".into(),
                name: "Plugin".into(),
                version: "1.0.0".into(),
                description: String::new(),
                dependencies: Vec::new(),
            },
            implements: vec![PluginImplementation {
                extension: ExtensionPoint::Source,
                id: "local".into(),
                priority: 0,
            }],
            runtime: PluginRuntimeKind::Python,
            entry: "main.py".into(),
            ui: vec![UiContribution {
                kind: "panel".into(),
                id: "panel".into(),
                title: "Panel".into(),
                entry: "ui.html".into(),
            }],
            requires: Vec::new(),
            settings: Vec::new(),
        };
        let manifest_path = dir.join("hub.plugin.toml");
        let error = validate_plugin_manifest(&manifest_path, &manifest)
            .unwrap_err()
            .to_string();
        assert!(error.contains("entry"), "{error}");
        assert!(error.contains("ui[0].entry"), "{error}");
        fs::remove_dir_all(dir).unwrap();
        fs::remove_file(outside).unwrap();
    }
    #[test]
    fn plugin_manifest_fields_are_validated() {
        let mut manifest = PluginManifest {
            plugin: PluginInfo {
                id: "com.example.plugin".into(),
                name: "Plugin".into(),
                version: "1.0.0".into(),
                description: String::new(),
                dependencies: Vec::new(),
            },
            implements: vec![PluginImplementation {
                extension: ExtensionPoint::Source,
                id: "local".into(),
                priority: 0,
            }],
            runtime: PluginRuntimeKind::Python,
            entry: "main.py".into(),
            ui: vec![UiContribution {
                kind: "panel".into(),
                id: "tools".into(),
                title: "Tools".into(),
                entry: "ui/index.html".into(),
            }],
            requires: Vec::new(),
            settings: Vec::new(),
        };
        assert!(validate_plugin_manifest("hub.plugin.toml", &manifest).is_ok());
        let dir = temp();
        let path = dir.join("hub.plugin.toml");
        fs::write(&path, toml::to_string(&manifest).unwrap()).unwrap();
        assert!(load_plugin_manifest(&path).is_ok());
        fs::remove_dir_all(dir).unwrap();
        manifest.plugin.id = "bad".into();
        manifest.plugin.version = "v1".into();
        manifest.ui[0].kind = "unknown".into();
        manifest.entry = "../outside.py".into();
        manifest.ui[0].entry = "C:/outside.html".into();
        let error = validate_plugin_manifest("hub.plugin.toml", &manifest)
            .unwrap_err()
            .to_string();
        for field in [
            "plugin.id",
            "plugin.version",
            "entry",
            "ui[0].kind",
            "ui[0].entry",
        ] {
            assert!(error.contains(field), "{error}");
        }
    }
}

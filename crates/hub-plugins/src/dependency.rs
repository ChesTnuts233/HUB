//! 按工具 ID 与能力版本约束解析安装依赖。
use hub_protocol::ToolManifest;
use semver::{Version, VersionReq};
use std::collections::{BTreeMap, HashMap, HashSet};
use thiserror::Error;

/// 依赖解析失败原因。
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DependencyError {
    /// 找不到清单声明的工具。
    #[error("找不到依赖工具 {0}")]
    MissingTool(String),
    /// 找不到非 optional 的能力实现。
    #[error("找不到依赖能力 {0}")]
    MissingCapability(String),
    /// 已找到提供方，但没有版本同时满足全部约束。
    #[error("工具 {tool_id} 的版本无法同时满足：{requirements:?}")]
    VersionConflict {
        tool_id: String,
        requirements: Vec<String>,
    },
    /// 依赖图存在循环。
    #[error("工具依赖形成循环：{0}")]
    Cycle(String),
    /// 清单中的 `SemVer` 范围无效。
    #[error("无效的 SemVer 范围 {value}：{reason}")]
    InvalidVersion { value: String, reason: String },
}

/// 递归解析依赖，按依赖优先顺序返回除根工具外需要安装的清单。
///
/// requires capability 使用完整名 tool-id.local-name；提供方工具版本必须满足声明范围。
///
/// # Errors
/// 缺失依赖、版本冲突、无效范围或循环依赖时返回明确错误。
pub fn resolve_dependencies(
    root: &ToolManifest,
    available: &[ToolManifest],
) -> Result<Vec<ToolManifest>, DependencyError> {
    let mut manifests = available.to_vec();
    manifests.retain(|item| item.tool.id != root.tool.id);
    manifests.push(root.clone());
    let mut chosen = BTreeMap::from([(root.tool.id.clone(), root.clone())]);
    solve(root, &manifests, &mut chosen)?;
    let selected = chosen.into_values().collect::<Vec<_>>();
    let mut visited = HashSet::new();
    let mut active = Vec::new();
    let mut ordered = Vec::new();
    visit(root, &selected, &mut visited, &mut active, &mut ordered)?;
    Ok(ordered)
}

#[derive(Clone)]
struct Constraint {
    version: VersionReq,
    capability: Option<String>,
}
impl Constraint {
    fn matches(&self, manifest: &ToolManifest) -> bool {
        Version::parse(&manifest.tool.version).is_ok_and(|version| self.version.matches(&version))
            && self
                .capability
                .as_ref()
                .is_none_or(|name| provides(manifest, name))
    }
}

// 全图约束与选择一起回溯，避免先访问的共享依赖掩盖另一分支的冲突。
fn solve(
    root: &ToolManifest,
    available: &[ToolManifest],
    chosen: &mut BTreeMap<String, ToolManifest>,
) -> Result<(), DependencyError> {
    let mut constraints = BTreeMap::<String, Vec<Constraint>>::new();
    for manifest in chosen.values() {
        for id in &manifest.dependencies.tools {
            constraints.entry(id.clone()).or_default().push(Constraint {
                version: VersionReq::STAR,
                capability: None,
            });
        }
        for required in &manifest.requires {
            let version = VersionReq::parse(&required.version).map_err(|error| {
                DependencyError::InvalidVersion {
                    value: required.version.clone(),
                    reason: error.to_string(),
                }
            })?;
            let matching = available.iter().find(|item| {
                provides(item, &required.capability)
                    && Version::parse(&item.tool.version).is_ok_and(|value| version.matches(&value))
            });
            if matching.is_none() && required.optional {
                continue;
            }
            let provider = matching
                .or_else(|| {
                    available
                        .iter()
                        .find(|item| provides(item, &required.capability))
                })
                .ok_or_else(|| DependencyError::MissingCapability(required.capability.clone()))?;
            constraints
                .entry(provider.tool.id.clone())
                .or_default()
                .push(Constraint {
                    version,
                    capability: Some(required.capability.clone()),
                });
        }
    }
    let conflict = |id: &str, rules: &[Constraint]| DependencyError::VersionConflict {
        tool_id: id.into(),
        requirements: rules.iter().map(|rule| rule.version.to_string()).collect(),
    };
    for (id, manifest) in chosen.iter() {
        if let Some(rules) = constraints.get(id) {
            if !rules.iter().all(|rule| rule.matches(manifest)) {
                return Err(conflict(id, rules));
            }
        }
    }
    let Some((id, rules)) = constraints.iter().find(|(id, _)| !chosen.contains_key(*id)) else {
        let selected = chosen.values().cloned().collect::<Vec<_>>();
        return visit(
            root,
            &selected,
            &mut HashSet::new(),
            &mut Vec::new(),
            &mut Vec::new(),
        );
    };
    let mut candidates = available
        .iter()
        .filter(|item| item.tool.id == *id)
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Err(DependencyError::MissingTool(id.clone()));
    }
    candidates.retain(|item| rules.iter().all(|rule| rule.matches(item)));
    candidates.sort_by(|left, right| {
        Version::parse(&right.tool.version)
            .unwrap()
            .cmp(&Version::parse(&left.tool.version).unwrap())
    });
    candidates.dedup_by(|left, right| left.tool.version == right.tool.version);
    let mut error = conflict(id, rules);
    for candidate in candidates {
        // 每个候选使用独立选择集，失败分支的间接依赖不会污染下一次尝试。
        let mut branch = chosen.clone();
        branch.insert(id.clone(), candidate.clone());
        match solve(root, available, &mut branch) {
            Ok(()) => {
                *chosen = branch;
                return Ok(());
            }
            Err(failure) => error = failure,
        }
    }
    Err(error)
}

fn visit(
    manifest: &ToolManifest,
    available: &[ToolManifest],
    visited: &mut HashSet<String>,
    active: &mut Vec<String>,
    ordered: &mut Vec<ToolManifest>,
) -> Result<(), DependencyError> {
    let id = manifest.tool.id.as_str();
    if let Some(position) = active.iter().position(|item| item == id) {
        let mut cycle = active[position..].to_vec();
        cycle.push(id.to_owned());
        return Err(DependencyError::Cycle(cycle.join(" -> ")));
    }
    if visited.contains(id) {
        return Ok(());
    }
    active.push(id.to_owned());
    for dependency in select_dependencies(manifest, available)? {
        // 可选能力允许 GUI 工具互调和自调用续租；它们不构成必须先安装的回边。
        // 版本约束已由 solve 校验，显式工具依赖与必需能力依赖仍拒绝循环。
        let mandatory = manifest.dependencies.tools.contains(&dependency.tool.id)
            || manifest
                .requires
                .iter()
                .any(|required| !required.optional && provides(&dependency, &required.capability));
        if !mandatory && active.contains(&dependency.tool.id) {
            continue;
        }
        visit(&dependency, available, visited, active, ordered)?;
        if dependency.tool.id != active[0]
            && !ordered
                .iter()
                .any(|item| item.tool.id == dependency.tool.id)
        {
            ordered.push(dependency);
        }
    }
    active.pop();
    visited.insert(id.to_owned());
    Ok(())
}

fn select_dependencies(
    manifest: &ToolManifest,
    available: &[ToolManifest],
) -> Result<Vec<ToolManifest>, DependencyError> {
    let mut constraints: HashMap<String, Vec<VersionReq>> = HashMap::new();
    for id in &manifest.dependencies.tools {
        constraints.entry(id.clone()).or_default();
    }
    for required in &manifest.requires {
        let requirement = VersionReq::parse(&required.version).map_err(|error| {
            DependencyError::InvalidVersion {
                value: required.version.clone(),
                reason: error.to_string(),
            }
        })?;
        let mut providers = available
            .iter()
            .filter(|candidate| provides(candidate, &required.capability))
            .filter(|candidate| {
                Version::parse(&candidate.tool.version)
                    .ok()
                    .is_some_and(|version| requirement.matches(&version))
            })
            .collect::<Vec<_>>();
        providers.sort_by(|left, right| {
            let left_version = Version::parse(&left.tool.version).unwrap_or(Version::new(0, 0, 0));
            let right_version =
                Version::parse(&right.tool.version).unwrap_or(Version::new(0, 0, 0));
            right_version
                .cmp(&left_version)
                .then_with(|| left.tool.id.cmp(&right.tool.id))
        });
        let Some(provider) = providers.first() else {
            if required.optional {
                continue;
            }
            if let Some(candidate) = available
                .iter()
                .find(|item| provides(item, &required.capability))
            {
                return Err(DependencyError::VersionConflict {
                    tool_id: candidate.tool.id.clone(),
                    requirements: vec![required.version.clone()],
                });
            }
            return Err(DependencyError::MissingCapability(
                required.capability.clone(),
            ));
        };
        constraints
            .entry(provider.tool.id.clone())
            .or_default()
            .push(requirement);
    }
    let mut selected = Vec::new();
    for (tool_id, requirements) in constraints {
        let mut candidates = available
            .iter()
            .filter(|candidate| candidate.tool.id == tool_id)
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| {
            let left_version = Version::parse(&left.tool.version).unwrap_or(Version::new(0, 0, 0));
            let right_version =
                Version::parse(&right.tool.version).unwrap_or(Version::new(0, 0, 0));
            right_version.cmp(&left_version)
        });
        let candidate = candidates.into_iter().find(|candidate| {
            Version::parse(&candidate.tool.version)
                .ok()
                .is_some_and(|version| requirements.iter().all(|item| item.matches(&version)))
        });
        if let Some(candidate) = candidate {
            selected.push(candidate.clone());
        } else if requirements.is_empty() {
            return Err(DependencyError::MissingTool(tool_id));
        } else {
            return Err(DependencyError::VersionConflict {
                tool_id,
                requirements: requirements.iter().map(ToString::to_string).collect(),
            });
        }
    }
    selected.sort_by(|left, right| left.tool.id.cmp(&right.tool.id));
    Ok(selected)
}

fn provides(manifest: &ToolManifest, capability: &str) -> bool {
    manifest
        .provides
        .iter()
        .any(|provided| format!("{}.{}", manifest.tool.id, provided.name) == capability)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_protocol::{Dependencies, EventConfig, RunMode, RuntimeConfig, RuntimeKind, ToolInfo};

    fn tool(id: &str, version: &str, provides: &[&str], dependencies: &[&str]) -> ToolManifest {
        ToolManifest {
            tool: ToolInfo {
                id: id.into(),
                name: id.into(),
                version: version.into(),
                description: String::new(),
                platforms: vec![],
                category: None,
                icon: None,
            },
            runtime: RuntimeConfig {
                kind: RuntimeKind::Exe,
                entry: "main.exe".into(),
                mode: RunMode::Daemon,
                transport: None,
                python: None,
                host: None,
                host_versions: None,
                max_concurrency: None,
            },
            provides: provides
                .iter()
                .map(|name| hub_protocol::ProvidedCapability {
                    name: (*name).into(),
                    description: String::new(),
                    input: "in.json".into(),
                    output: "out.json".into(),
                    streaming: false,
                    timeout_ms: None,
                    suggest_ai: false,
                })
                .collect(),
            requires: vec![],
            dependencies: Dependencies {
                python: vec![],
                tools: dependencies.iter().map(|item| (*item).into()).collect(),
            },
            events: EventConfig::default(),
            ui: Vec::new(),
        }
    }

    #[test]
    fn optional_gui_callbacks_and_self_keepalive_do_not_block_installation() {
        let mut canvas = tool("dev.docmap.canvas", "1.0.0", &["open", "keepalive"], &[]);
        let mut editor = tool("dev.docmap.editor", "1.0.0", &["open"], &[]);
        for capability in ["dev.docmap.canvas.keepalive", "dev.docmap.editor.open"] {
            canvas.requires.push(hub_protocol::RequiredCapability {
                capability: capability.into(),
                version: "^1".into(),
                optional: true,
            });
        }
        editor.requires.push(hub_protocol::RequiredCapability {
            capability: "dev.docmap.canvas.open".into(),
            version: "^1".into(),
            optional: true,
        });
        assert!(resolve_dependencies(&canvas, &[]).unwrap().is_empty());
        assert_eq!(
            resolve_dependencies(&canvas, &[editor.clone()])
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            resolve_dependencies(&editor, &[canvas.clone()])
                .unwrap()
                .len(),
            1
        );
        canvas.dependencies.tools.push(editor.tool.id.clone());
        editor.dependencies.tools.push(canvas.tool.id.clone());
        assert!(matches!(
            resolve_dependencies(&canvas, &[editor]),
            Err(DependencyError::Cycle(_))
        ));
    }

    #[test]
    fn resolves_recursive_dependencies_and_detects_cycles_and_missing_tools() {
        let root = tool("com.example.root", "1.0.0", &[], &["com.example.dep"]);
        let dependency = tool("com.example.dep", "2.0.0", &[], &["com.example.leaf"]);
        let leaf = tool("com.example.leaf", "1.0.0", &[], &[]);
        let resolved = resolve_dependencies(&root, &[dependency.clone(), leaf.clone()]).unwrap();
        assert_eq!(
            resolved
                .iter()
                .map(|item| item.tool.id.as_str())
                .collect::<Vec<_>>(),
            ["com.example.leaf", "com.example.dep"]
        );
        let cyclic = tool("com.example.leaf", "1.0.0", &[], &["com.example.root"]);
        assert!(matches!(
            resolve_dependencies(&root, &[dependency, cyclic]),
            Err(DependencyError::Cycle(_))
        ));
        assert_eq!(
            resolve_dependencies(&root, &[]).unwrap_err(),
            DependencyError::MissingTool("com.example.dep".into())
        );
    }

    #[test]
    fn selects_provider_version_matching_capability_requirement() {
        let mut root = tool("com.example.root", "1.0.0", &[], &[]);
        root.requires.push(hub_protocol::RequiredCapability {
            capability: "com.example.provider.export".into(),
            version: ">=1.2, <2.0".into(),
            optional: false,
        });
        let old = tool("com.example.provider", "1.0.0", &["export"], &[]);
        let current = tool("com.example.provider", "1.5.0", &["export"], &[]);
        let resolved = resolve_dependencies(&root, &[old, current]).unwrap();
        assert_eq!(resolved[0].tool.version, "1.5.0");
    }

    #[test]
    fn reports_conflicting_ranges_for_one_dependency_tool() {
        let mut root = tool("com.example.root", "1.0.0", &[], &[]);
        root.requires = vec![
            hub_protocol::RequiredCapability {
                capability: "com.example.provider.one".into(),
                version: "^1.0".into(),
                optional: false,
            },
            hub_protocol::RequiredCapability {
                capability: "com.example.provider.two".into(),
                version: "^2.0".into(),
                optional: false,
            },
        ];
        let v1 = tool("com.example.provider", "1.5.0", &["one", "two"], &[]);
        let v2 = tool("com.example.provider", "2.1.0", &["one", "two"], &[]);
        assert!(matches!(
            resolve_dependencies(&root, &[v1, v2]),
            Err(DependencyError::VersionConflict { tool_id, .. }) if tool_id == "com.example.provider"
        ));
    }

    #[test]
    fn shared_dependency_constraints_backtrack_across_diamond_branches() {
        let root = tool(
            "com.example.root",
            "1.0.0",
            &[],
            &["com.example.a", "com.example.b"],
        );
        let mut a = tool("com.example.a", "1.0.0", &[], &["com.example.shared"]);
        let mut b = tool("com.example.b", "1.0.0", &[], &[]);
        b.requires.push(hub_protocol::RequiredCapability {
            capability: "com.example.shared.run".into(),
            version: "^1".into(),
            optional: false,
        });
        let v1 = tool("com.example.shared", "1.0.0", &["run"], &[]);
        let v2 = tool("com.example.shared", "2.0.0", &["run"], &[]);
        let resolved =
            resolve_dependencies(&root, &[a.clone(), b.clone(), v1.clone(), v2.clone()]).unwrap();
        assert_eq!(
            resolved
                .iter()
                .find(|item| item.tool.id == v1.tool.id)
                .unwrap()
                .tool
                .version,
            "1.0.0"
        );
        a.requires.push(hub_protocol::RequiredCapability {
            capability: "com.example.shared.run".into(),
            version: "^2".into(),
            optional: false,
        });
        assert!(matches!(
            resolve_dependencies(&root, &[a, b, v1, v2]),
            Err(DependencyError::VersionConflict { .. })
        ));
    }
}

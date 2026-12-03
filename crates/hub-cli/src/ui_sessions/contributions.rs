//! 基于发行同一可信身份前提的只读贡献描述；不发行caller，不返回入口/凭据。
use super::{UiSessions, identifier, unavailable};
use hub_protocol::{
    AdminUiMountParams, RpcError, UiContributionDescriptor, UiContributionKind, UiOwner,
    UiOwnerKind, UiPanelDescriptor,
};

impl UiSessions {
    /// 从实际装配/启用的owner清单返回有界三类入口列表，不代表桌面隔离门已开放。
    ///
    /// # Errors
    /// 目录数据库失败或总描述预算超限时返回脱敏错误。
    pub async fn contribution_descriptors(
        &self,
    ) -> Result<Vec<UiContributionDescriptor>, RpcError> {
        // 仅有句柄安全适配器的平台读取；未接平台不误报成已确认零贡献。
        if !cfg!(any(windows, target_os = "macos")) {
            return Err(unavailable());
        }
        let versions = self
            .provider
            .current_versions()
            .await
            .map_err(|_| unavailable())?;
        let mut owners = versions
            .keys()
            .map(|id| UiOwner {
                kind: UiOwnerKind::Tool,
                id: id.clone(),
            })
            .collect::<Vec<_>>();
        let records = self
            .provider
            .plugin_states()
            .await
            .map_err(|_| unavailable())?;
        owners.extend(records.into_iter().map(|(id, _, _)| UiOwner {
            kind: UiOwnerKind::Plugin,
            id,
        }));
        if owners.len() > 256 {
            return Err(unavailable());
        }
        owners.sort_by(|left, right| {
            let rank = |kind| match kind {
                UiOwnerKind::Tool => 0,
                UiOwnerKind::Plugin => 1,
            };
            rank(left.kind)
                .cmp(&rank(right.kind))
                .then_with(|| left.id.cmp(&right.id))
        });
        let mut result = Vec::new();
        for owner in owners {
            if !identifier(&owner.id) {
                continue;
            }
            // 仅复用owner身份验证；不调用issue，也不创建frame/context或监听。
            let params = AdminUiMountParams {
                contribution_kind: hub_protocol::UiContributionKind::Panel,
                owner_version: None,
                tool_context: None,
                owner: owner.clone(),
                contribution_id: String::new(),
                frame_id: String::new(),
            };
            let Ok((root, version, raw, ui, requires, own, runtime_session)) =
                self.owner_manifest(&params, &versions).await
            else {
                continue;
            };
            if ui.len() > 64 || version.len() > 128 {
                continue;
            }
            let Ok(scope) = self.contribution_scope(&versions, requires, own).await else {
                continue;
            };
            let Some(entries) = Self::describe_entries(&owner, &version, ui, &scope) else {
                continue;
            };
            // 读取清单期间身份可能变化；再核运行session/完整清单/DB版本，不拼混两代。
            let refreshed = self
                .provider
                .current_versions()
                .await
                .map_err(|_| unavailable())?;
            let Ok((next_root, next_version, next_raw, _, _, _, next_session)) =
                self.owner_manifest(&params, &refreshed).await
            else {
                continue;
            };
            if (root, version, raw, runtime_session)
                != (next_root, next_version, next_raw, next_session)
            {
                continue;
            }
            if result.len() + entries.len() > 256 {
                return Err(unavailable());
            }
            result.extend(entries);
            if serde_json::to_vec(&result).map_or(true, |bytes| bytes.len() > 512 * 1024) {
                return Err(unavailable());
            }
        }
        Ok(result)
    }
    fn describe_entries(
        owner: &UiOwner,
        version: &str,
        ui: Vec<hub_protocol::UiContribution>,
        scope: &[String],
    ) -> Option<Vec<UiContributionDescriptor>> {
        let mut seen = std::collections::HashSet::new();
        if ui
            .iter()
            .any(|entry| !identifier(&entry.id) || !seen.insert(entry.id.as_str()))
        {
            return None;
        }
        let mut entries = Vec::new();
        for entry in ui {
            let Ok(kind) = UiContributionKind::try_from(entry.kind.as_str()) else {
                continue;
            };
            if entry.title.is_empty() || entry.title.len() > 512 {
                continue;
            }
            // 只描述已校验清单，不把声明存在误当资源/浏览器可用。
            entries.push(UiContributionDescriptor {
                kind,
                eligible_tool_ids: if kind == UiContributionKind::ToolAction {
                    Self::eligible_tool_ids(owner, scope)
                } else {
                    Vec::new()
                },
                owner: owner.clone(),
                owner_version: version.into(),
                contribution_id: entry.id,
                title: entry.title,
            });
        }
        Some(entries)
    }
    /// 旧宿主的只读panel视图；保留原四字段，不混入新kind。
    ///
    /// # Errors
    /// 同完整可信描述读取失败，不返回伪空列表。
    pub async fn panel_descriptors(&self) -> Result<Vec<UiPanelDescriptor>, RpcError> {
        Ok(self
            .contribution_descriptors()
            .await?
            .into_iter()
            .filter(|entry| entry.kind == UiContributionKind::Panel)
            .map(|entry| UiPanelDescriptor {
                owner: entry.owner,
                owner_version: entry.owner_version,
                contribution_id: entry.contribution_id,
                title: entry.title,
            })
            .collect())
    }
}

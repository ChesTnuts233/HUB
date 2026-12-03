//! 可信宿主入口描述到父页的映射；位置不等于授权，三个kind都保持隔离门关闭。
use hub_protocol::{AdminStatusResult, UiContributionKind};
use serde_json::{Value, json};

pub(crate) fn views(status: &AdminStatusResult, settings: &mut Value) -> Vec<Value> {
    let descriptors = if let Some(descriptors) = &status.ui_contribution_descriptors {
        if status.ui_contribution_descriptors_error.is_some() {
            settings["customUi"]["contributionsError"] = json!("unavailable");
            settings["customUi"]["contributionSource"] = json!("unavailable");
            return Vec::new();
        }
        settings["customUi"]["contributionsError"] = Value::Null;
        settings["customUi"]["contributionSource"] = json!("all-kinds");
        descriptors.clone()
    } else {
        if status.ui_contribution_descriptors_error.is_some()
            || status.ui_panel_descriptors_error.is_some()
        {
            settings["customUi"]["contributionsError"] = json!("unavailable");
            settings["customUi"]["contributionSource"] = json!("unavailable");
            return Vec::new();
        }
        settings["customUi"]["contributionsError"] = Value::Null;
        settings["customUi"]["contributionSource"] = json!("legacy-panels");
        status
            .ui_panel_descriptors
            .iter()
            .map(|entry| hub_protocol::UiContributionDescriptor {
                owner: entry.owner.clone(),
                owner_version: entry.owner_version.clone(),
                contribution_id: entry.contribution_id.clone(),
                kind: UiContributionKind::Panel,
                title: entry.title.clone(),
                eligible_tool_ids: Vec::new(),
            })
            .collect()
    };
    let mut seen = std::collections::HashSet::new();
    if descriptors.len() > 256
        || serde_json::to_vec(&descriptors).map_or(true, |bytes| bytes.len() > 512 * 1024)
        || descriptors.iter().any(|entry| {
            entry.eligible_tool_ids.len() > 64
                || crate::validate_id(&entry.owner.id).is_err()
                || crate::validate_id(&entry.contribution_id).is_err()
                || entry.owner_version.is_empty()
                || entry.owner_version.len() > 128
                || !seen.insert((
                    entry.owner.kind as u8,
                    &entry.owner.id,
                    &entry.contribution_id,
                ))
                || entry.title.is_empty()
                || entry.title.len() > 512
                || entry
                    .eligible_tool_ids
                    .iter()
                    .any(|target| crate::validate_id(target).is_err())
                || (entry.kind != UiContributionKind::ToolAction
                    && !entry.eligible_tool_ids.is_empty())
        })
    {
        settings["customUi"]["contributionsError"] = json!("unavailable");
        settings["customUi"]["contributionSource"] = json!("unavailable");
        return Vec::new();
    }
    descriptors.into_iter().map(|entry|json!({
        "owner":entry.owner,"ownerVersion":entry.owner_version,"contributionId":entry.contribution_id,
        "kind":entry.kind,"title":entry.title,"placement":entry.kind.placement(),"eligibleToolIds":entry.eligible_tool_ids,
        "mountable":false,"disabledReason":"isolation-pending"
    })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trusted_kinds_select_only_parent_locations_and_legacy_panels_stay_compatible() {
        let mut status: AdminStatusResult = serde_json::from_value(
            json!({"connected_tools":[],"plugins":[],"idle_timeout_ms":100,"log_level":"info"}),
        )
        .unwrap();
        let owner = hub_protocol::UiOwner {
            kind: hub_protocol::UiOwnerKind::Tool,
            id: "com.example.owner".into(),
        };
        status
            .ui_panel_descriptors
            .push(hub_protocol::UiPanelDescriptor {
                owner: owner.clone(),
                owner_version: "1.0.0".into(),
                contribution_id: "old".into(),
                title: "Old".into(),
            });
        let mut settings = json!({"customUi":{"enabled":false}});
        let old = views(&status, &mut settings);
        assert_eq!(old[0]["kind"], "panel");
        assert_eq!(old[0]["placement"], "panel");
        status.ui_contribution_descriptors = Some(
            [
                UiContributionKind::Panel,
                UiContributionKind::Menu,
                UiContributionKind::ToolAction,
            ]
            .into_iter()
            .map(|kind| hub_protocol::UiContributionDescriptor {
                owner: owner.clone(),
                owner_version: "1.0.0".into(),
                contribution_id: kind.placement().into(),
                kind,
                title: "Plain title".into(),
                eligible_tool_ids: if kind == UiContributionKind::ToolAction {
                    vec![owner.id.clone()]
                } else {
                    Vec::new()
                },
            })
            .collect(),
        );
        let all = views(&status, &mut settings);
        assert_eq!(all.len(), 3);
        assert_eq!(all[1]["placement"], "main-menu");
        assert_eq!(all[2]["placement"], "tool-context");
        assert!(
            all.iter().all(|entry| entry["mountable"] == false
                && entry["disabledReason"] == "isolation-pending")
        );
        assert!(!serde_json::to_string(&all).unwrap().contains("entryUrl"));
        status.ui_contribution_descriptors.as_mut().unwrap()[0].owner_version =
            "1.0.0+build.1".into();
        assert_eq!(
            views(&status, &mut settings)[0]["ownerVersion"],
            "1.0.0+build.1",
            "描述保留真实语义化版本，不把version误作工具ID过滤"
        );
        status.ui_contribution_descriptors_error = Some("unavailable".into());
        assert!(
            views(&status, &mut settings).is_empty(),
            "全列表失败不静默回退成旧panel成功"
        );
    }
}

//! 在插件独立进程中执行有界扩展操作；仅使用随机测试命名空间。
use anyhow::{Context, Result, bail};
use hub_core::ExternalPluginSession;
use hub_protocol::{ExtensionPoint, PluginManifest};
use serde_json::{Value, json};
use std::time::Duration;

#[allow(clippy::too_many_lines)]
pub async fn verify(session: &ExternalPluginSession, manifest: &PluginManifest) -> Result<()> {
    let namespace = format!("com.hub.conformance.{}", uuid::Uuid::new_v4());
    for implementation in &manifest.implements {
        let point = implementation.extension.clone();
        let id = &implementation.id;
        let invoke = |operation: &str, input: Value| {
            let operation = operation.to_owned();
            let point = point.clone();
            async move {
                session
                    .invoke(point, id, &operation, input, Duration::from_secs(3))
                    .await
                    .map_err(|error| {
                        anyhow::anyhow!(
                            "plugin-test [extension.{id}.{operation}] 失败：{}",
                            error.message
                        )
                    })
            }
        };
        // 不允许用接受一切操作的空壳蒙混过关。
        let unknown = session
            .invoke(
                point.clone(),
                id,
                "__hub_conformance_unknown__",
                json!({}),
                Duration::from_secs(3),
            )
            .await;
        if !unknown.is_err_and(|e| e.code == hub_protocol::ErrorCode::MethodNotFound as i32) {
            bail!(
                "plugin-test [extension.{id}.unknown-operation] 失败：未知操作必须返回 MethodNotFound"
            );
        }
        match point {
            ExtensionPoint::Source => {
                let list = invoke("list", Value::Null).await?;
                let items = list
                    .get("items")
                    .unwrap_or(&list)
                    .as_array()
                    .context(format!(
                        "plugin-test [extension.{id}.list] 失败：必须返回 items 数组"
                    ))?;
                for item in items {
                    serde_json::from_value::<hub_protocol::ToolManifest>(item.clone())
                        .with_context(|| {
                            format!("plugin-test [extension.{id}.list-manifest] 失败")
                        })?;
                }
                if !session
                    .invoke(
                        point,
                        id,
                        "install",
                        json!({"id":namespace,"version":"0.0.0"}),
                        Duration::from_secs(3),
                    )
                    .await
                    .is_err_and(|error| business_rejection(error.code))
                {
                    bail!(
                        "plugin-test [extension.{id}.install-missing] 失败：不存在的工具必须返回错误"
                    );
                }
            }
            ExtensionPoint::DataProvider => {
                let value = json!({"probe":namespace});
                invoke(
                    "set",
                    json!({"tool_id":namespace,"key":"probe","value":value}),
                )
                .await?;
                let got = invoke("get", json!({"tool_id":namespace,"key":"probe"})).await?;
                if got.get("value").unwrap_or(&got) != &value {
                    bail!("plugin-test [extension.{id}.set-get] 失败：写入和读取不一致");
                }
                let other = invoke(
                    "get",
                    json!({"tool_id":format!("{namespace}.other"),"key":"probe"}),
                )
                .await?;
                if !other.get("value").unwrap_or(&other).is_null() {
                    bail!("plugin-test [extension.{id}.namespace] 失败：命名空间泄漏");
                }
                let rows = invoke(
                    "query",
                    json!({"tool_id":namespace,"query":{"prefix":"probe"}}),
                )
                .await?;
                if rows
                    .get("items")
                    .unwrap_or(&rows)
                    .as_array()
                    .is_none_or(Vec::is_empty)
                {
                    bail!("plugin-test [extension.{id}.query] 失败：query 未返回已写入数据");
                }
            }
            ExtensionPoint::Middleware => {
                let output=invoke("before_invoke",json!({"caller_tool":namespace,"caller_session":"conformance","target_tool":namespace,"capability":format!("{namespace}.ping"),"input":{}})).await?;
                if output.get("allow").and_then(Value::as_bool).is_none() {
                    bail!("plugin-test [extension.{id}.before_invoke] 失败：必须返回布尔 allow");
                }
            }
            ExtensionPoint::Runtime => {
                if !session
                    .invoke(
                        point.clone(),
                        id,
                        "ensure_running",
                        json!({"tool_id":namespace}),
                        Duration::from_secs(3),
                    )
                    .await
                    .is_err_and(|error| business_rejection(error.code))
                {
                    bail!(
                        "plugin-test [extension.{id}.ensure-missing] 失败：不存在的工具不能报告已启动"
                    );
                }
                invoke("after_invoke", json!({"tool_id":namespace})).await?;
            }
            ExtensionPoint::Transport => {
                for operation in ["send", "receive"] {
                    if !session.invoke(point.clone(),id,operation,json!({"connection_id":namespace,"message":{"jsonrpc":"2.0","method":"probe"}}),Duration::from_secs(3)).await.is_err_and(|error| business_rejection(error.code)) { bail!("plugin-test [extension.{id}.{operation}-missing] 失败：无效连接必须返回业务错误，不能超时或内部失败"); }
                }
            }
            ExtensionPoint::Gateway => {
                invoke("serve.start", Value::Null).await?;
                invoke("serve.stop", Value::Null).await?;
            }
            ExtensionPoint::Ui => {
                for contribution in &manifest.ui {
                    if contribution.id.is_empty() || contribution.entry.is_empty() {
                        bail!("plugin-test [extension.{id}.ui] 失败：UI 贡献需要 ID 与入口");
                    }
                }
            }
        }
        eprintln!("通过 [extension.{id}.operations]");
    }
    Ok(())
}

fn business_rejection(code: i32) -> bool {
    use hub_protocol::ErrorCode;
    matches!(code, value if value == ErrorCode::ToolNotFound as i32
        || value == ErrorCode::ToolUnavailable as i32
        || value == ErrorCode::InvalidParams as i32)
}

//! 个人桌面隔离回归提供方；不用于产品随附。
use hub_sdk_rust::{
    HubClient,
    hub_protocol::{CapabilityDescriptor, ErrorCode, RpcError},
};
use serde_json::json;
use std::time::Duration;
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = HubClient::connect_from_env().await?;
    let provider = client.clone();
    client.capability(
        CapabilityDescriptor {
            name: "run".into(),
            description: "Desktop bridge regression".into(),
            streaming: true,
        },
        move |input, context| {
            let provider = provider.clone();
            async move {
                let feedback_error =
                    |_| RpcError::business(ErrorCode::ToolUnavailable, "feedback failed");
                context
                    .progress(0.25, Some("started".into()))
                    .await
                    .map_err(feedback_error)?;
                context
                    .log("info", "native-live-log")
                    .await
                    .map_err(feedback_error)?;
                if input["mode"] == "slow" {
                    tokio::time::timeout(Duration::from_secs(10), context.cancellation.cancelled())
                        .await
                        .map_err(|_| {
                            RpcError::business(ErrorCode::InternalError, "missing cancellation")
                        })?;
                    provider
                        .publish_event("desktop.cancelled", json!({"probe":input["probe"]}))
                        .await
                        .map_err(feedback_error)?;
                    context.check_cancelled()?;
                }
                if input["mode"] == "logs" {
                    // 单条17KiB触发native展示截断，序列等下一次反馈被SDK处理后再发。
                    for _ in 0..205 {
                        context
                            .log("info", &"界".repeat(5800))
                            .await
                            .map_err(feedback_error)?;
                        tokio::time::sleep(Duration::from_millis(3)).await;
                    }
                }
                if input["mode"] == "error" {
                    return Err(RpcError::business(
                        ErrorCode::InvalidParams,
                        "expected fixture error",
                    ));
                }
                context
                    .progress(1.0, Some("finished".into()))
                    .await
                    .map_err(feedback_error)?;
                Ok(json!({"echo":input}))
            }
        },
    );
    client.register_capabilities().await?;
    tokio::signal::ctrl_c().await?;
    client.close().await;
    Ok(())
}

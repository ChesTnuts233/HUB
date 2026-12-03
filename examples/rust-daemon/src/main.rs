use hub_sdk_rust::{HubClient, hub_protocol::CapabilityDescriptor};
use serde_json::json;
use std::{error::Error, time::Duration};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let hub = HubClient::connect_from_env().await?;
    hub.capability(
        CapabilityDescriptor {
            name: "echo".into(),
            description: "Echo with progress".into(),
            streaming: true,
        },
        |input, context| async move {
            context.check_cancelled()?;
            // I/O 错误通过协议返回，stdout 只承载协议帧。
            context
                .progress(1.0, Some("完成回显".into()))
                .await
                .map_err(|error| {
                    hub_sdk_rust::hub_protocol::RpcError::business(
                        hub_sdk_rust::hub_protocol::ErrorCode::ToolUnavailable,
                        error.to_string(),
                    )
                })?;
            Ok(json!({"echo": input}))
        },
    );
    hub.register_capabilities().await?;
    loop {
        tokio::select! {
            result = tokio::signal::ctrl_c() => { result?; hub.close().await; break; },
            () = hub.disconnected() => { hub.wait_connected(Duration::from_secs(30)).await?; },
        }
    }
    Ok(())
}

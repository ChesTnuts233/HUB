//! C12 真实 attached provider/caller；本示例由隔离测试持有进程。
use hub_sdk_rust::{
    Cancellation, HubClient, SdkError,
    hub_protocol::{CapabilityDescriptor, ErrorCode, RpcError},
};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

fn metadata(name: &str) -> CapabilityDescriptor {
    CapabilityDescriptor {
        name: name.into(),
        description: "C12 SDK integration".into(),
        streaming: true,
    }
}
fn rpc(error: SdkError) -> RpcError {
    match error {
        SdkError::Rpc {
            code,
            message,
            data,
        } => RpcError {
            code,
            message,
            data,
        },
        SdkError::Timeout => RpcError::business(ErrorCode::Timeout, "SDK timeout"),
        SdkError::Cancelled => RpcError::business(ErrorCode::Cancelled, "SDK cancelled"),
        other => RpcError::business(ErrorCode::ToolUnavailable, other.to_string()),
    }
}
fn register_echo(client: &HubClient) {
    let handler_client = client.clone();
    client.capability(metadata("echo"), move |payload, context| {
        let client = handler_client.clone();
        async move {
            context
                .progress(0.25, Some("rust-started".into()))
                .await
                .map_err(rpc)?;
            context.log("info", "rust-c12-log").await.map_err(rpc)?;
            if payload["mode"] == "error" {
                return Err(
                    RpcError::business(ErrorCode::InvalidParams, "rust expected failure")
                        .with_data(json!({"origin":"rust"})),
                );
            }
            if payload["mode"] == "slow" {
                let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
                while tokio::time::Instant::now() < deadline {
                    if context.cancellation.is_cancelled() {
                        client
                            .publish_event(
                                "c12.cancelled",
                                json!({"origin":"rust","probe":payload["probe"]}),
                            )
                            .await
                            .map_err(rpc)?;
                        context.check_cancelled()?;
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                return Err(RpcError::business(
                    ErrorCode::InternalError,
                    "cancellation was not delivered",
                ));
            }
            context
                .progress(1.0, Some("rust-finished".into()))
                .await
                .map_err(rpc)?;
            Ok(json!({"origin":"rust", "probe":payload["probe"]}))
        }
    });
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = HubClient::connect_from_env().await?;
    let last_event = Arc::new(Mutex::new(Value::Null));
    register_echo(&client);
    let handler_client = client.clone();
    client.capability(metadata("exercise"), move |payload, _context| {
        let client = handler_client.clone();
        async move {
            let case = payload["case"].as_str().unwrap_or("success");
            let cancel = Cancellation::default();
            let progress = Arc::new(AtomicUsize::new(0));
            let logs = Arc::new(AtomicUsize::new(0));
            let count = progress.clone();
            let log_count = logs.clone();
            let on_progress_cancel = cancel.clone();
            let should_cancel = case == "cancel";
            let mode = if matches!(case, "cancel" | "timeout") {
                "slow"
            } else {
                case
            };
            let timeout = Duration::from_millis(if case == "timeout" { 400 } else { 4000 });
            let result = client
                .call_with_options(
                    "com.example.c12-typescript.echo",
                    json!({"mode":mode,"probe":payload["probe"]}),
                    timeout,
                    cancel,
                    Some(Arc::new(move |_| {
                        count.fetch_add(1, Ordering::SeqCst);
                        if should_cancel {
                            on_progress_cancel.cancel();
                        }
                    })),
                    Some(Arc::new(move |_| {
                        log_count.fetch_add(1, Ordering::SeqCst);
                    })),
                )
                .await;
            let mut response = match result {
                Ok(value) => json!({"code":0,"output":value["output"]}),
                Err(error) => {
                    let error = rpc(error);
                    json!({"code":error.code,"data":error.data})
                }
            };
            response["caller"] = json!("rust");
            response["progress"] = json!(progress.load(Ordering::SeqCst));
            response["logs"] = json!(logs.load(Ordering::SeqCst));
            Ok(response)
        }
    });
    let state_client = client.clone();
    let state_event = last_event.clone();
    client.capability(metadata("state"), move |_, _| {
        let state = json!({"pid":std::process::id(),"session":state_client.session_id(),
                           "event":state_event.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()});
        async move { Ok(state) }
    });
    let publish_client = client.clone();
    client.capability(metadata("emit"), move |payload, _| {
        let client = publish_client.clone();
        async move {
            client
                .publish_event("c12.relay", payload)
                .await
                .map_err(rpc)?;
            Ok(json!({"published":true}))
        }
    });
    client.register_capabilities().await?;
    client
        .on_event("c12.relay", move |event| {
            *last_event
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = event.data;
        })
        .await?;
    tokio::signal::ctrl_c().await?;
    client.close().await;
    Ok(())
}

//! 原生独占UI票据/连接；生产能力默认关闭，直到真实WebView隔离验收完成。
use crate::{
    BridgeError,
    ui_api::{UI_METHODS, UiBinding, UiMountReceipt, UiMountRequest, UiRequest, bounded_size},
    ui_transport::FrameClient,
};
use hub_protocol::{AdminUiMountParams, AdminUiMountResult, method};
use hub_sdk_rust::{Cancellation, HubClient};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::task::JoinHandle;

pub type UiNotice = Arc<dyn Fn(&'static str, Value) + Send + Sync>;
struct Context {
    receipt: UiMountReceipt,
    request: UiMountRequest,
    parent: HubClient,
    client: Arc<FrameClient>,
    gate: Arc<Mutex<bool>>,
    revoke: Cancellation,
    closed: Cancellation,
    task: tokio::sync::Mutex<Option<JoinHandle<Result<(), BridgeError>>>>,
    outcome: Mutex<Option<Result<(), BridgeError>>>,
    package: crate::ui_assets::Package,
}
#[derive(Default)]
struct State {
    frames: HashSet<String>,
    contexts: HashMap<String, Arc<Context>>,
    mounts: HashMap<String, JoinHandle<()>>,
}
pub struct UiManager {
    home: PathBuf,
    session: String,
    state: Mutex<State>,
    stopped: Cancellation,
    events: UiNotice,
    resources: tokio::sync::Semaphore,
}
fn denied() -> BridgeError {
    BridgeError::new("permission", "工具界面上下文已失效或绑定不匹配")
}
impl UiManager {
    #[must_use]
    pub fn new(home: PathBuf, session: String, events: UiNotice) -> Arc<Self> {
        Arc::new(Self {
            home,
            session,
            state: Mutex::default(),
            stopped: Cancellation::default(),
            events,
            resources: tokio::sync::Semaphore::new(8),
        })
    }
    /// 仅可信native调用；parent来自本地bootstrap连接，永不返回给renderer。
    /// # Errors
    /// owner/frame/容量、鉴权、RPC与握手失败均不创建可用上下文。
    pub async fn mount(
        self: &Arc<Self>,
        parent: HubClient,
        request: UiMountRequest,
    ) -> Result<UiMountReceipt, BridgeError> {
        let manager = self.clone();
        let (send, receive) = tokio::sync::oneshot::channel();
        let worker_parent = parent.clone();
        let registration = (|| {
            crate::validate_uuid(&request.frame_id)?;
            crate::validate_id(&request.owner.id)?;
            crate::validate_id(&request.contribution_id)?;
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if self.stopped.is_cancelled() || state.frames.len() >= 32 {
                return Err(BridgeError::new(
                    "unavailable",
                    "工具界面上下文容量已满或正在退出",
                ));
            }
            if !state.frames.insert(request.frame_id.clone()) {
                return Err(BridgeError::new("conflict", "此frame已挂载或正在挂载"));
            }
            state.mounts.retain(|_, task| !task.is_finished());
            let frame = request.frame_id.clone();
            // 占位与任务登记共用锁，退出不能漏掉已受理但尚未完成的挂载。
            let task = tokio::spawn(async move {
                let mut reservation = Reservation {
                    manager: manager.clone(),
                    frame: request.frame_id.clone(),
                    committed: false,
                };
                let result = tokio::time::timeout(
                    Duration::from_secs(15),
                    manager.mount_inner(worker_parent.clone(), request),
                )
                .await
                .map_err(|_| BridgeError::new("timeout", "工具界面挂载超时"))
                .and_then(|result| result);
                if result.is_ok() {
                    reservation.committed = true;
                }
                if result.is_err() {
                    worker_parent.close().await;
                }
                if let Err(Ok(receipt)) = send.send(result) {
                    let _ = manager.unmount(&receipt.binding).await;
                }
            });
            state.mounts.insert(frame, task);
            Ok(())
        })();
        if let Err(error) = registration {
            parent.close().await;
            return Err(error);
        }
        receive
            .await
            .map_err(|_| BridgeError::new("offline", "工具界面挂载任务已结束"))?
    }
    async fn mount_inner(
        self: &Arc<Self>,
        parent: HubClient,
        request: UiMountRequest,
    ) -> Result<UiMountReceipt, BridgeError> {
        let package = crate::ui_assets::package(&self.home, &request).await?;
        let grant: AdminUiMountResult = serde_json::from_value(
            parent
                .request(
                    method::ADMIN_UI_MOUNT,
                    serde_json::to_value(AdminUiMountParams {
                        contribution_kind: request.contribution_kind,
                        owner_version: request.owner_version.clone(),
                        tool_context: request.tool_context.clone(),
                        owner: request.owner.clone(),
                        contribution_id: request.contribution_id.clone(),
                        frame_id: request.frame_id.clone(),
                    })
                    .map_err(|_| denied())?,
                    Duration::from_secs(5),
                )
                .await
                .map_err(BridgeError::from)?,
        )
        .map_err(|_| BridgeError::new("invalid_response", "UI发行响应无效"))?;
        if grant.contribution_kind != request.contribution_kind
            || grant.tool_context != request.tool_context
            || grant.frame_id != request.frame_id
            || !crate::ui_transport::canonical_uuid(&grant.context_id)
            || grant.owner_version != package.version
            || grant.entry != package.entry
            || crate::ui_assets::package(&self.home, &request).await? != package
        {
            return Err(denied());
        }
        let receipt = UiMountReceipt {
            contribution_kind: request.contribution_kind,
            placement: request.contribution_kind.placement(),
            tool_context: request.tool_context.clone(),
            kind: "ui-mounted",
            binding: UiBinding {
                context_id: grant.context_id.clone(),
                frame_id: request.frame_id.clone(),
                nonce: format!(
                    "{}{}",
                    uuid::Uuid::new_v4().simple(),
                    uuid::Uuid::new_v4().simple()
                ),
                session_id: self.session.clone(),
                owner_version: grant.owner_version.clone(),
            },
            owner: request.owner.clone(),
            contribution_id: request.contribution_id.clone(),
            entry_url: super::ui_scheme::entry_url(&grant.context_id, &grant.entry)?,
            allowed_methods: UI_METHODS.iter().map(|name| (*name).into()).collect(),
            allowed_capabilities: grant.allowed_capabilities,
        };
        let gate = Arc::new(Mutex::new(true));
        let event_gate = gate.clone();
        let event_binding = receipt.binding.clone();
        let events = self.events.clone();
        let client = FrameClient::connect(&AdminUiMountResult {
allowed_capabilities: receipt.allowed_capabilities.clone(), ..grant }, Arc::new(move |id, method, data| {
            let active = event_gate.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if *active { events("ui.feedback", json!({"contextId":event_binding.context_id,"frameId":event_binding.frame_id,"id":id,"method":if method==hub_protocol::method::PROGRESS {"tool.progress"} else {"tool.log"},"data":data})); }
        })).await?;
        let context = Arc::new(Context {
            receipt: receipt.clone(),
            request,
            parent,
            client,
            gate,
            revoke: Cancellation::default(),
            closed: Cancellation::default(),
            task: tokio::sync::Mutex::new(None),
            outcome: Mutex::new(None),
            package,
        });
        if self.stopped.is_cancelled() {
            context.client.close().await;
            context.parent.close().await;
            return Err(denied());
        }
        let task = self.watch_context(context.clone());
        *context.task.lock().await = Some(task);
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contexts
            .insert(receipt.binding.context_id.clone(), context);
        Ok(receipt)
    }
    fn watch_context(&self, worker: Arc<Context>) -> JoinHandle<Result<(), BridgeError>> {
        let stop = self.stopped.clone();
        let events = self.events.clone();
        tokio::spawn(async move {
            tokio::select! { ()=worker.revoke.cancelled()=>{}, ()=worker.client.disconnected()=>{}, ()=worker.parent.disconnected()=>{}, ()=stop.cancelled()=>{} }
            *worker
                .gate
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = false;
            worker.client.begin_revoke(&denied());
            events(
                "ui.revoked",
                json!({"contextId":worker.receipt.binding.context_id,"frameId":worker.receipt.binding.frame_id,"reason":"context-closed","code":"offline"}),
            );
            let result = close_context(&worker).await;
            *worker
                .outcome
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(result.clone());
            worker.closed.cancel();
            events(
                "ui.closed",
                json!({"contextId":worker.receipt.binding.context_id,"frameId":worker.receipt.binding.frame_id,"closed":result.is_ok()}),
            );
            result
        })
    }
    fn context(&self, binding: &UiBinding) -> Result<Arc<Context>, BridgeError> {
        let context = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contexts
            .get(&binding.context_id)
            .cloned()
            .ok_or_else(denied)?;
        let expected = &context.receipt.binding;
        if binding.frame_id != expected.frame_id
            || binding.nonce != expected.nonce
            || binding.session_id != self.session
            || binding.owner_version != expected.owner_version
        {
            return Err(denied());
        }
        Ok(context)
    }
    /// # Errors
    /// 绑定/重放/权限/预算或RPC失败；失效后从不自动重发。
    pub async fn request(&self, request: UiRequest) -> Result<Value, BridgeError> {
        bounded_size(&request, 512 * 1024)?;
        let context = self.context(&request.binding)?;
        if !*context
            .gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            || context.client.is_closed()
        {
            return Err(denied());
        }
        let (method, params, budget) = request.call.wire(&context.receipt.allowed_capabilities)?;
        let result = context
            .client
            .request(request.call.id.clone(), method, params, budget)
            .await?;
        if !*context
            .gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return Err(denied());
        }
        Ok(
            json!({"kind":"ui-result","contextId":request.binding.context_id,"id":request.call.id,"result":result}),
        )
    }
    /// 仅协议handler调用，不接受owner/本机路径；复核当前包与存活授权后用生产安全读取函数。
    /// # Errors
    /// 非GET/HEAD、过期context、当前包变化、路径/链接/MIME或预算违规均拒绝。
    pub async fn resource(
        &self,
        method: &str,
        uri: &str,
    ) -> Result<hub_plugins::ui_resource::UiResource, BridgeError> {
        // 在DB/清单核验前限流，不让scheme读取排成无界等待队列。
        let _permit = self
            .resources
            .try_acquire()
            .map_err(|_| BridgeError::new("unavailable", "工具界面资源读取容量已满"))?;
        if !matches!(method, "GET" | "HEAD") {
            return Err(denied());
        }
        if self.stopped.is_cancelled() {
            return Err(denied());
        }
        let (id, path) = super::ui_scheme::parse_uri(uri)?;
        let context = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contexts
            .get(&id)
            .cloned()
            .ok_or_else(denied)?;
        if context.client.is_closed()
            || !*context
                .gate
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return Err(denied());
        }
        if crate::ui_assets::package(&self.home, &context.request).await? != context.package {
            context.revoke.cancel();
            return Err(denied());
        }
        let root = context.package.root.clone();
        let resource = crate::ui_assets::blocking(move || {
            hub_plugins::ui_resource::resource(&root, &path).map_err(|_| denied())
        })
        .await?;
        if context.client.is_closed()
            || !*context
                .gate
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return Err(denied());
        }
        if crate::ui_assets::package(&self.home, &context.request).await? != context.package {
            context.revoke.cancel();
            return Err(denied());
        }
        Ok(resource)
    }
    /// ack后等待本地pending及实际socket闭合；不把EOF当daemon端permit已清退的receipt。
    /// # Errors
    /// 绑定错误或有界关闭失败。未结束任务保留句柄，不能假报关闭成功。
    pub async fn unmount(&self, binding: &UiBinding) -> Result<Value, BridgeError> {
        let context = self.context(binding)?;
        context.revoke.cancel();
        *context
            .gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = false;
        context.client.begin_revoke(&denied());
        settle(&context, Duration::from_secs(15)).await?;
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.contexts.remove(&binding.context_id);
        state.frames.remove(&binding.frame_id);
        Ok(json!({"kind":"ui-unmounted","contextId":binding.context_id,"closed":true}))
    }
    /// # Errors
    /// 总预算内未闭合时保留context/任务句柄和失败结果，调用者不得直接退出。
    pub async fn shutdown(&self) -> Result<(), BridgeError> {
        self.shutdown_with_budget(Duration::from_secs(15)).await
    }
    async fn shutdown_with_budget(&self, budget: Duration) -> Result<(), BridgeError> {
        self.stopped.cancel();
        let deadline = tokio::time::Instant::now() + budget;
        let mounts = std::mem::take(
            &mut self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .mounts,
        );
        let mut failed = false;
        for (id, mut task) in mounts {
            match tokio::time::timeout_at(deadline, &mut task).await {
                Ok(Ok(())) => {}
                Ok(Err(_)) => failed = true,
                Err(_) => {
                    failed = true;
                    self.state
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .mounts
                        .insert(id, task);
                }
            }
        }
        if failed {
            return Err(BridgeError::new(
                "timeout",
                "界面挂载任务尚未退出，保留任务句柄",
            ));
        }
        let contexts = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contexts
            .values()
            .cloned()
            .collect::<Vec<_>>();
        for context in contexts {
            context.revoke.cancel();
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            settle(&context, remaining).await?;
        }
        crate::ui_assets::drain(deadline.saturating_duration_since(tokio::time::Instant::now()))
            .await?;
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.contexts.clear();
        state.frames.clear();
        Ok(())
    }
}
async fn close_context(context: &Context) -> Result<(), BridgeError> {
    let revoke = if context.parent.is_connected() {
        context.parent.request(method::ADMIN_UI_UNMOUNT, json!({"context_id":context.receipt.binding.context_id,"frame_id":context.receipt.binding.frame_id}), Duration::from_secs(2)).await.map(|_|()).map_err(BridgeError::from)
    } else {
        Ok(())
    };
    let closed = context.client.wait_closed(Duration::from_secs(10)).await;
    context.client.close().await;
    context.parent.close().await;
    closed?;
    revoke
}
async fn settle(context: &Context, budget: Duration) -> Result<(), BridgeError> {
    let deadline = tokio::time::Instant::now() + budget;
    let mut task = tokio::time::timeout_at(deadline, context.task.lock())
        .await
        .map_err(|_| BridgeError::new("timeout", "工具界面关闭任务忙"))?;
    if let Some(handle) = task.as_mut() {
        let result = tokio::time::timeout_at(deadline, handle)
            .await
            .map_err(|_| BridgeError::new("timeout", "工具界面尚未关闭，保留关闭任务"))?
            .map_err(|_| BridgeError::new("offline", "工具界面关闭任务失败"))?;
        task.take();
        result
    } else {
        context
            .outcome
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .unwrap_or_else(|| Err(denied()))
    }
}
struct Reservation {
    manager: Arc<UiManager>,
    frame: String,
    committed: bool,
}
impl Drop for Reservation {
    fn drop(&mut self) {
        if !self.committed {
            self.manager
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .frames
                .remove(&self.frame);
        }
    }
}
impl Drop for UiManager {
    fn drop(&mut self) {
        self.stopped.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn shutdown_timeout_retains_real_join_handle_until_task_finishes() {
        let manager = UiManager::new(PathBuf::new(), "test-session".into(), Arc::new(|_, _| {}));
        let release = Arc::new(tokio::sync::Notify::new());
        let worker = release.clone();
        let task = tokio::spawn(async move {
            worker.notified().await;
        });
        manager
            .state
            .lock()
            .unwrap()
            .mounts
            .insert("pending-mount".into(), task);
        assert_eq!(
            manager
                .shutdown_with_budget(Duration::from_millis(10))
                .await
                .unwrap_err()
                .code,
            "timeout"
        );
        assert_eq!(manager.state.lock().unwrap().mounts.len(), 1);
        assert!(!manager.state.lock().unwrap().mounts["pending-mount"].is_finished());
        release.notify_one();
        manager
            .shutdown_with_budget(Duration::from_secs(1))
            .await
            .unwrap();
        assert!(manager.state.lock().unwrap().mounts.is_empty());
    }
    #[tokio::test]
    async fn desktop_ui_entry_is_fail_closed_and_contract_rejects_unknown_fields() {
        let bridge = crate::DesktopBridge::new(PathBuf::new(), PathBuf::new(), Arc::new(|_| {}));
        let mount = json!({"type":"ui.mount","owner":{"kind":"tool","id":"com.example.test"},"contributionId":"main","frameId":uuid::Uuid::new_v4().to_string()});
        assert_eq!(
            bridge
                .execute_request(mount.clone())
                .await
                .unwrap_err()
                .code,
            "unavailable"
        );
        let mut unknown = mount;
        unknown["token"] = json!("must-not-be-accepted");
        assert_eq!(
            bridge.execute_request(unknown).await.unwrap_err().code,
            "invalid_input"
        );
        let call = json!({"type":"ui.request","binding":{"contextId":"unused","frameId":"unused","nonce":"unused","sessionId":"unused","ownerVersion":"1"},"call":{"id":uuid::Uuid::new_v4().to_string(),"method":"catalog.list","params":{}}});
        assert_eq!(
            bridge.execute_request(call).await.unwrap_err().code,
            "unavailable"
        );
    }
}

//! 第 7.2 节方法参数和返回类型。
#![allow(missing_docs)]

use crate::ProtocolVersion;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct HelloParams {
    pub token: String,
    pub tool_id: String,
    pub version: ProtocolVersion,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct HelloResult {
    pub version: ProtocolVersion,
    pub session_id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CapabilityDescriptor {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub streaming: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RegisterParams {
    pub provides: Vec<CapabilityDescriptor>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct EmptyResult {}

/// 管理方法的空参数（拒绝未知字段）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminEmptyParams {}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminPluginSetParams {
    pub id: String,
    pub enabled: bool,
}
/// 显式启动已安装工具，不执行其任何业务能力。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminToolStartParams {
    pub id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdminPluginStatus {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings_contributions: Vec<crate::PluginSettingsDescriptor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings_error: Option<String>,
    pub id: String,
    pub desired_enabled: bool,
    pub effective_enabled: bool,
    pub config_override: Option<bool>,
    pub runtime_state: String,
    pub error: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdminStatusResult {
    /// 新宿主完整入口列表；Some([])区别旧daemon缺失字段，仍不表示启用iframe。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_contribution_descriptors: Option<Vec<crate::UiContributionDescriptor>>,
    /// 整体有界描述失败的固定类别，不透传路径或凭据。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_contribution_descriptors_error: Option<String>,
    /// 受管Child资源观察；旧daemon缺省None，不能推断为零占用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_status: Option<crate::ManagedResourceStatus>,
    /// 只读面板声明；旧daemon缺省空，声明不等于可发行/可挂载能力。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ui_panel_descriptors: Vec<crate::UiPanelDescriptor>,
    /// 有界描述读取整体失败时使用静态类别，其它状态仍可返回。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_panel_descriptors_error: Option<String>,
    /// 可选管理操作；旧daemon缺省为空，桌面不能猜测新增操作可用。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub management_capabilities: Vec<String>,
    pub connected_tools: Vec<String>,
    pub plugins: Vec<AdminPluginStatus>,
    pub idle_timeout_ms: u64,
    pub log_level: String,
}
#[cfg(test)]
mod status_compatibility {
    #[test]
    fn absent_panel_descriptors_preserve_legacy_status_shape() {
        let legacy = serde_json::json!({"connected_tools":[],"plugins":[],"idle_timeout_ms":100,"log_level":"info"});
        let parsed: super::AdminStatusResult = serde_json::from_value(legacy.clone()).unwrap();
        assert!(parsed.ui_panel_descriptors.is_empty());
        assert!(parsed.ui_panel_descriptors_error.is_none());
        assert!(parsed.ui_contribution_descriptors.is_none());
        assert!(parsed.ui_contribution_descriptors_error.is_none());
        assert_eq!(serde_json::to_value(parsed).unwrap(), legacy);
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct InvokeParams {
    pub capability: String,
    pub input: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct InvokeResult {
    pub output: Value,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CancelParams {
    pub invocation_id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EventPublishParams {
    pub topic: String,
    pub data: Value,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EventSubscribeParams {
    pub topic: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DataGetParams {
    pub key: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DataSetParams {
    pub key: String,
    pub value: Value,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DataQueryParams {
    pub query: Value,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DataQueryResult {
    pub items: Vec<Value>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct CatalogListParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CatalogListResult {
    pub items: Vec<CatalogEntry>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CatalogDescribeParams {
    pub capability: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CatalogDescribeResult {
    pub capability: String,
    pub description: String,
    pub input_schema: Value,
    pub output_schema: Value,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolInvokeParams {
    pub invocation_id: String,
    pub capability: String,
    pub input: Value,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolCancelParams {
    pub invocation_id: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ShutdownParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProgressParams {
    pub invocation_id: String,
    pub progress: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LogParams {
    pub invocation_id: String,
    pub level: String,
    pub message: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EventParams {
    pub topic: String,
    pub publisher: String,
    pub data: Value,
}

/// 外部插件启动后用于身份确认的握手参数。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PluginHelloParams {
    pub token: String,
    pub plugin_id: String,
    pub version: String,
    pub protocol: ProtocolVersion,
}
/// 插件握手协商结果。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PluginHelloResult {
    pub protocol: ProtocolVersion,
    pub session_id: String,
}
/// 插件声明的扩展实现。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PluginImplementationDescriptor {
    pub extension: crate::ExtensionPoint,
    pub id: String,
    pub priority: i32,
}
/// 插件启动时提交的实现声明。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PluginDescribeParams {
    pub implementations: Vec<PluginImplementationDescriptor>,
}
/// 插件生命周期操作。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PluginLifecycleAction {
    Start,
    Stop,
}
/// 插件生命周期请求。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PluginLifecycleParams {
    pub action: PluginLifecycleAction,
}
/// 调用外部插件扩展实现。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExtensionInvokeParams {
    pub extension: crate::ExtensionPoint,
    pub implementation_id: String,
    pub operation: String,
    #[serde(default)]
    pub input: Value,
}
/// 扩展调用结果。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExtensionInvokeResult {
    #[serde(default)]
    pub output: Value,
}

/// 架构文档第 7.2 节方法名常量。
pub mod method {
    /// 握手。
    pub const HELLO: &str = "hub.hello";
    /// 注册能力。
    pub const REGISTER: &str = "hub.register";
    /// 跨工具调用。
    pub const INVOKE: &str = "hub.invoke";
    /// 取消调用。
    pub const CANCEL: &str = "hub.cancel";
    /// 发布事件。
    pub const EVENT_PUBLISH: &str = "hub.event.publish";
    /// 订阅事件。
    pub const EVENT_SUBSCRIBE: &str = "hub.event.subscribe";
    /// 数据读取。
    pub const DATA_GET: &str = "hub.data.get";
    /// 数据写入。
    pub const DATA_SET: &str = "hub.data.set";
    /// 数据查询。
    pub const DATA_QUERY: &str = "hub.data.query";
    /// 目录列表。
    pub const CATALOG_LIST: &str = "hub.catalog.list";
    /// 目录详情。
    pub const CATALOG_DESCRIBE: &str = "hub.catalog.describe";
    /// 执行工具能力。
    pub const TOOL_INVOKE: &str = "tool.invoke";
    /// 取消工具能力。
    pub const TOOL_CANCEL: &str = "tool.cancel";
    /// 关闭工具。
    pub const TOOL_SHUTDOWN: &str = "tool.shutdown";
    /// 进度通知。
    pub const PROGRESS: &str = "$/progress";
    /// 日志通知。
    pub const LOG: &str = "$/log";
    /// 事件通知。
    pub const EVENT: &str = "$/event";
    /// 本地守护进程关闭（仅命令行管理会话可用）。
    pub const ADMIN_STATUS: &str = "hub.admin.status";
    pub const ADMIN_PLUGIN_SET: &str = "hub.admin.plugin.set";
    pub const ADMIN_PLUGIN_SETTINGS_GET: &str = "hub.admin.plugin.settings.get";
    pub const ADMIN_PLUGIN_SETTINGS_SET: &str = "hub.admin.plugin.settings.set";
    pub const ADMIN_STOP: &str = "hub.admin.stop";
    pub const ADMIN_TOOL_START: &str = "hub.admin.tool.start";
    pub const ADMIN_UI_MOUNT: &str = "hub.admin.ui.mount";
    pub const ADMIN_UI_UNMOUNT: &str = "hub.admin.ui.unmount";
    /// 外部插件身份握手。
    pub const PLUGIN_HELLO: &str = "plugin.hello";
    /// 外部插件提交扩展点声明。
    pub const PLUGIN_DESCRIBE: &str = "plugin.describe";
    /// 请求插件启动或停止。
    pub const PLUGIN_LIFECYCLE: &str = "plugin.lifecycle";
    /// 调用插件声明的扩展实现。
    pub const EXTENSION_INVOKE: &str = "plugin.extension.invoke";
}

#[cfg(test)]
mod serialization_tests {
    use super::*;
    use crate::{Message, Request, RequestId};
    use serde::{Serialize, de::DeserializeOwned};
    #[test]
    fn start_params_are_closed_and_old_status_does_not_gain_capability() {
        assert!(
            serde_json::from_value::<AdminToolStartParams>(
                serde_json::json!({"id":"com.example.tool","path":"outside"})
            )
            .is_err()
        );
        let original = serde_json::json!({"connected_tools":[],"plugins":[],"idle_timeout_ms":100,"log_level":"info"});
        let status: AdminStatusResult = serde_json::from_value(original.clone()).unwrap();
        assert!(status.management_capabilities.is_empty());
        assert_eq!(serde_json::to_value(status).unwrap(), original);
    }

    #[allow(clippy::needless_pass_by_value)]
    fn round_trip<T: Serialize + DeserializeOwned>(value: T) {
        let before = serde_json::to_value(&value).expect("fixture serializes");
        let decoded = serde_json::from_value::<T>(before.clone()).expect("fixture deserializes");
        assert_eq!(
            serde_json::to_value(decoded).expect("decoded value serializes"),
            before
        );
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn every_method_parameter_and_result_type_round_trips() {
        round_trip(PluginHelloParams {
            token: "plugin-token".into(),
            plugin_id: "com.example.plugin".into(),
            version: "1.2.3".into(),
            protocol: ProtocolVersion::new(1, 0),
        });
        round_trip(PluginHelloResult {
            protocol: ProtocolVersion::new(1, 0),
            session_id: "plugin-session".into(),
        });
        round_trip(PluginDescribeParams {
            implementations: vec![PluginImplementationDescriptor {
                extension: crate::ExtensionPoint::Source,
                id: "source-local".into(),
                priority: 10,
            }],
        });
        round_trip(PluginLifecycleParams {
            action: PluginLifecycleAction::Start,
        });
        round_trip(ExtensionInvokeParams {
            extension: crate::ExtensionPoint::Source,
            implementation_id: "source-local".into(),
            operation: "list".into(),
            input: serde_json::json!({}),
        });
        round_trip(ExtensionInvokeResult {
            output: serde_json::json!({"items":[]}),
        });
        round_trip(HelloParams {
            token: "token".into(),
            tool_id: "com.example.tool".into(),
            version: ProtocolVersion::new(1, 2),
        });
        round_trip(HelloResult {
            version: ProtocolVersion::new(1, 2),
            session_id: "session".into(),
        });
        round_trip(CapabilityDescriptor {
            name: "echo".into(),
            description: "Echo input".into(),
            streaming: true,
        });
        round_trip(RegisterParams {
            provides: vec![CapabilityDescriptor {
                name: "echo".into(),
                description: String::new(),
                streaming: false,
            }],
        });
        round_trip(EmptyResult {});
        round_trip(InvokeParams {
            capability: "com.example.tool.echo".into(),
            input: serde_json::json!({"value":1}),
            timeout_ms: Some(250),
        });
        round_trip(InvokeResult {
            output: serde_json::json!({"ok":true}),
        });
        round_trip(CancelParams {
            invocation_id: "call-1".into(),
        });
        round_trip(EventPublishParams {
            topic: "scene.changed".into(),
            data: serde_json::json!({}),
        });
        round_trip(EventSubscribeParams {
            topic: "scene.*".into(),
        });
        round_trip(DataGetParams {
            key: "selection".into(),
        });
        round_trip(DataSetParams {
            key: "selection".into(),
            value: serde_json::json!([]),
        });
        round_trip(DataQueryParams {
            query: serde_json::json!({"limit":10}),
        });
        round_trip(DataQueryResult {
            items: vec![serde_json::json!({"id":1})],
        });
        round_trip(CatalogListParams {
            category: Some("modeling".into()),
        });
        round_trip(CatalogEntry {
            id: "com.example.tool.echo".into(),
            name: "Echo".into(),
            description: Some("Echo input".into()),
        });
        round_trip(CatalogListResult {
            items: vec![CatalogEntry {
                id: "com.example.tool.echo".into(),
                name: "Echo".into(),
                description: None,
            }],
        });
        round_trip(CatalogDescribeParams {
            capability: "com.example.tool.echo".into(),
        });
        round_trip(CatalogDescribeResult {
            capability: "com.example.tool.echo".into(),
            description: "Echo".into(),
            input_schema: serde_json::json!({"type":"object"}),
            output_schema: serde_json::json!({"type":"object"}),
        });
        round_trip(ToolInvokeParams {
            invocation_id: "call-2".into(),
            capability: "echo".into(),
            input: serde_json::json!({}),
        });
        round_trip(ToolCancelParams {
            invocation_id: "call-2".into(),
        });
        round_trip(ShutdownParams {
            reason: Some("requested".into()),
        });
        round_trip(ProgressParams {
            invocation_id: "call-3".into(),
            progress: 0.5,
            message: Some("working".into()),
        });
        round_trip(LogParams {
            invocation_id: "call-3".into(),
            level: "info".into(),
            message: "done".into(),
        });
        round_trip(EventParams {
            topic: "scene.changed".into(),
            publisher: "com.example.tool".into(),
            data: serde_json::json!({}),
        });
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn every_method_envelope_round_trips_with_its_parameter_shape() {
        let requests = [
            Request::new(
                method::HELLO,
                serde_json::json!({"token":"t","tool_id":"a.b","version":{"major":1,"minor":0}}),
                RequestId::Number(1),
            ),
            Request::new(
                method::REGISTER,
                serde_json::json!({"provides":[]}),
                RequestId::Number(2),
            ),
            Request::new(
                method::INVOKE,
                serde_json::json!({"capability":"a.b.c","input":{}}),
                RequestId::Number(3),
            ),
            Request::new(
                method::CANCEL,
                serde_json::json!({"invocation_id":"1"}),
                RequestId::Number(4),
            ),
            Request::new(
                method::EVENT_PUBLISH,
                serde_json::json!({"topic":"a.b","data":{}}),
                RequestId::Number(5),
            ),
            Request::new(
                method::EVENT_SUBSCRIBE,
                serde_json::json!({"topic":"a.*"}),
                RequestId::Number(6),
            ),
            Request::new(
                method::DATA_GET,
                serde_json::json!({"key":"k"}),
                RequestId::Number(7),
            ),
            Request::new(
                method::DATA_SET,
                serde_json::json!({"key":"k","value":1}),
                RequestId::Number(8),
            ),
            Request::new(
                method::DATA_QUERY,
                serde_json::json!({"query":{"limit":2}}),
                RequestId::Number(9),
            ),
            Request::new(
                method::CATALOG_LIST,
                serde_json::json!({}),
                RequestId::Number(10),
            ),
            Request::new(
                method::CATALOG_DESCRIBE,
                serde_json::json!({"capability":"a.b.c"}),
                RequestId::Number(11),
            ),
            Request::new(
                method::TOOL_INVOKE,
                serde_json::json!({"invocation_id":"1","capability":"echo","input":{}}),
                RequestId::Number(12),
            ),
            Request::new(
                method::TOOL_CANCEL,
                serde_json::json!({"invocation_id":"1"}),
                RequestId::Number(13),
            ),
            Request::new(
                method::TOOL_SHUTDOWN,
                serde_json::json!({"reason":"test"}),
                RequestId::Number(14),
            ),
            Request::new(
                method::PLUGIN_HELLO,
                serde_json::json!({"token":"t","plugin_id":"a.b","version":"1.0.0","protocol":{"major":1,"minor":0}}),
                RequestId::Number(15),
            ),
            Request::new(
                method::PLUGIN_DESCRIBE,
                serde_json::json!({"implementations":[]}),
                RequestId::Number(16),
            ),
            Request::new(
                method::PLUGIN_LIFECYCLE,
                serde_json::json!({"action":"start"}),
                RequestId::Number(17),
            ),
            Request::new(
                method::EXTENSION_INVOKE,
                serde_json::json!({"extension":"source","implementation_id":"source-local","operation":"list","input":{}}),
                RequestId::Number(18),
            ),
        ];
        let expected = [
            method::HELLO,
            method::REGISTER,
            method::INVOKE,
            method::CANCEL,
            method::EVENT_PUBLISH,
            method::EVENT_SUBSCRIBE,
            method::DATA_GET,
            method::DATA_SET,
            method::DATA_QUERY,
            method::CATALOG_LIST,
            method::CATALOG_DESCRIBE,
            method::TOOL_INVOKE,
            method::TOOL_CANCEL,
            method::TOOL_SHUTDOWN,
            method::PLUGIN_HELLO,
            method::PLUGIN_DESCRIBE,
            method::PLUGIN_LIFECYCLE,
            method::EXTENSION_INVOKE,
        ];
        for (request, method) in requests.into_iter().zip(expected) {
            assert_eq!(request.method, method);
            let encoded = serde_json::to_value(Message::Request(request)).unwrap();
            assert_eq!(
                serde_json::to_value(serde_json::from_value::<Message>(encoded.clone()).unwrap())
                    .unwrap(),
                encoded
            );
        }
        for (method, params) in [
            (
                method::PROGRESS,
                serde_json::json!({"invocation_id":"1","progress":0.5}),
            ),
            (
                method::LOG,
                serde_json::json!({"invocation_id":"1","level":"info","message":"ok"}),
            ),
            (
                method::EVENT,
                serde_json::json!({"topic":"a.b","publisher":"a.b.c","data":{}}),
            ),
        ] {
            let encoded =
                serde_json::to_value(Message::Request(Request::notification(method, params)))
                    .unwrap();
            assert_eq!(
                serde_json::to_value(serde_json::from_value::<Message>(encoded.clone()).unwrap())
                    .unwrap(),
                encoded
            );
        }
    }
}

// 由 sdks/python/tools/generate_protocol.py 生成，请勿手改。Schema SHA256: c1b8c11f1bf012edd7ebca778b7a07159bae386dd2905a63a7c1c3c916b48b73
// prettier-ignore
export type JsonValue = null | boolean | number | string | JsonValue[] | { [key: string]: JsonValue };

// prettier-ignore
export type AdminEmptyParams = Record<string, JsonValue>;
// prettier-ignore
export type AdminPluginSetParams = { "enabled": boolean; "id": string };
// prettier-ignore
export type AdminPluginSettingsGetParams = { "contribution_id": string; "id": string };
// prettier-ignore
export type AdminPluginSettingsResult = { "apply_state": string; "contribution_id": string; "id": string; "owner_version": string; "restart_required": boolean; "revision": number; "saved_version"?: (string | null); "schema": JsonValue; "schema_matches": boolean; "valid": boolean; "value": JsonValue };
// prettier-ignore
export type AdminPluginSettingsSetParams = { "contribution_id": string; "expected_revision": number; "expected_schema": JsonValue; "id": string; "owner_version": string; "value": JsonValue };
// prettier-ignore
export type AdminPluginStatus = { "config_override"?: (boolean | null); "desired_enabled": boolean; "effective_enabled": boolean; "error"?: (string | null); "id": string; "runtime_state": string; "settings_contributions"?: Array<PluginSettingsDescriptor>; "settings_error"?: (string | null) };
// prettier-ignore
export type AdminStatusResult = { "connected_tools": Array<string>; "idle_timeout_ms": number; "log_level": string; "management_capabilities"?: Array<string>; "plugins": Array<AdminPluginStatus>; "resource_status"?: (ManagedResourceStatus | null); "ui_contribution_descriptors"?: (Array<JsonValue> | null); "ui_contribution_descriptors_error"?: (string | null); "ui_panel_descriptors"?: Array<UiPanelDescriptor>; "ui_panel_descriptors_error"?: (string | null) };
// prettier-ignore
export type AdminToolStartParams = { "id": string };
// prettier-ignore
export type AdminUiMountParams = { "contribution_id": string; "contribution_kind"?: UiContributionKind; "frame_id": string; "owner": UiOwner; "owner_version"?: (string | null); "tool_context"?: (UiToolContext | null) };
// prettier-ignore
export type AdminUiMountResult = { "allowed_capabilities": Array<string>; "caller_id": string; "context_id": string; "contribution_kind"?: UiContributionKind; "entry": string; "frame_id": string; "host": string; "owner_version": string; "port": number; "token": string; "tool_context"?: (UiToolContext | null) };
// prettier-ignore
export type AdminUiUnmountParams = { "context_id": string; "frame_id": string };
// prettier-ignore
export type CancelParams = { "invocation_id": string };
// prettier-ignore
export type CapabilityDescriptor = { "description": string; "name": string; "streaming"?: boolean };
// prettier-ignore
export type CatalogDescribeParams = { "capability": string };
// prettier-ignore
export type CatalogDescribeResult = { "capability": string; "description": string; "input_schema": JsonValue; "output_schema": JsonValue };
// prettier-ignore
export type CatalogEntry = { "description"?: (string | null); "id": string; "name": string };
// prettier-ignore
export type CatalogListParams = { "category"?: (string | null) };
// prettier-ignore
export type CatalogListResult = { "items": Array<CatalogEntry> };
// prettier-ignore
export type DataGetParams = { "key": string };
// prettier-ignore
export type DataQueryParams = { "query": JsonValue };
// prettier-ignore
export type DataQueryResult = { "items": Array<JsonValue> };
// prettier-ignore
export type DataSetParams = { "key": string; "value": JsonValue };
// prettier-ignore
export type Dependencies = { "python"?: Array<string>; "tools"?: Array<string> };
// prettier-ignore
export type ErrorCode = ("ParseError" | "InvalidRequest" | "MethodNotFound" | "InvalidParams" | "InternalError" | "ToolNotFound" | "CapabilityNotFound" | "PermissionDenied" | "Timeout" | "Cancelled" | "ToolStartFailed" | "ToolCrashed" | "ToolUnavailable" | "ProtocolVersionMismatch" | "OfflineUnavailable" | "SchemaValidationFailed");
// prettier-ignore
export type ErrorResponse = { "error": RpcError; "id"?: (RequestId | null); "jsonrpc": string };
// prettier-ignore
export type EventConfig = { "publishes"?: Array<string>; "subscribes"?: Array<string> };
// prettier-ignore
export type EventParams = { "data": JsonValue; "publisher": string; "topic": string };
// prettier-ignore
export type EventPublishParams = { "data": JsonValue; "topic": string };
// prettier-ignore
export type EventSubscribeParams = { "topic": string };
// prettier-ignore
export type ExtensionInvokeParams = { "extension": ExtensionPoint; "implementation_id": string; "input"?: JsonValue; "operation": string };
// prettier-ignore
export type ExtensionInvokeResult = { "output"?: JsonValue };
// prettier-ignore
export type ExtensionPoint = "transport" | "runtime" | "source" | "data_provider" | "middleware" | "ui" | "gateway";
// prettier-ignore
export type HelloParams = { "token": string; "tool_id": string; "version": ProtocolVersion };
// prettier-ignore
export type HelloResult = { "session_id": string; "version": ProtocolVersion };
// prettier-ignore
export type InvokeParams = { "capability": string; "input": JsonValue; "timeout_ms"?: (number | null) };
// prettier-ignore
export type InvokeResult = { "output": JsonValue };
// prettier-ignore
export type LogParams = { "invocation_id": string; "level": string; "message": string };
// prettier-ignore
export type ManagedResourceStatus = { "items": Array<ToolResourceSample>; "memory_supported"?: (boolean | null); "truncated": boolean };
// prettier-ignore
export type Message = (Request_for_AnyValue | Response_for_AnyValue | ErrorResponse);
// prettier-ignore
export type PluginDescribeParams = { "implementations": Array<PluginImplementationDescriptor> };
// prettier-ignore
export type PluginHelloParams = { "plugin_id": string; "protocol": ProtocolVersion; "token": string; "version": string };
// prettier-ignore
export type PluginHelloResult = { "protocol": ProtocolVersion; "session_id": string };
// prettier-ignore
export type PluginImplementation = { "extension": ExtensionPoint; "id": string; "priority"?: number };
// prettier-ignore
export type PluginImplementationDescriptor = { "extension": ExtensionPoint; "id": string; "priority": number };
// prettier-ignore
export type PluginInfo = { "dependencies"?: Array<string>; "description"?: string; "id": string; "name": string; "version": string };
// prettier-ignore
export type PluginLifecycleAction = "start" | "stop";
// prettier-ignore
export type PluginLifecycleParams = { "action": PluginLifecycleAction };
// prettier-ignore
export type PluginManifest = { "entry": string; "implements": Array<PluginImplementation>; "plugin": PluginInfo; "requires"?: Array<RequiredCapability>; "runtime"?: PluginRuntimeKind; "settings"?: Array<PluginSettingsContribution>; "ui"?: Array<UiContribution> };
// prettier-ignore
export type PluginRuntimeKind = ("auto" | "python" | "node" | "exe");
// prettier-ignore
export type PluginSettingsContribution = { "id": string; "schema": string; "title": string };
// prettier-ignore
export type PluginSettingsDescriptor = { "id": string; "title": string };
// prettier-ignore
export type ProgressParams = { "invocation_id": string; "message"?: (string | null); "progress": number };
// prettier-ignore
export type ProtocolVersion = { "major": number; "minor": number };
// prettier-ignore
export type ProvidedCapability = { "description"?: string; "input": string; "name": string; "output": string; "streaming"?: boolean; "suggest_ai"?: boolean; "timeout_ms"?: (number | null) };
// prettier-ignore
export type RegisterParams = { "provides": Array<CapabilityDescriptor> };
// prettier-ignore
export type RequestId = (number | string);
// prettier-ignore
export type Request_for_AnyValue = { "id"?: (RequestId | null); "jsonrpc": string; "method": string; "params"?: JsonValue };
// prettier-ignore
export type RequiredCapability = { "capability": string; "optional"?: boolean; "version": string };
// prettier-ignore
export type Response_for_AnyValue = { "id": RequestId; "jsonrpc": string; "result": JsonValue };
// prettier-ignore
export type RpcError = { "code": number; "data"?: JsonValue; "message": string };
// prettier-ignore
export type RunMode = "oneshot" | "daemon" | "attached";
// prettier-ignore
export type RuntimeConfig = { "entry": string; "host"?: (string | null); "host_versions"?: (string | null); "kind": RuntimeKind; "max_concurrency"?: (number | null); "mode": RunMode; "python"?: (string | null); "transport"?: (RuntimeTransport | null) };
// prettier-ignore
export type RuntimeKind = "python" | "exe" | "node" | "dcc";
// prettier-ignore
export type RuntimeTransport = "tcp" | "stdio";
// prettier-ignore
export type ShutdownParams = { "reason"?: (string | null) };
// prettier-ignore
export type ToolCancelParams = { "invocation_id": string };
// prettier-ignore
export type ToolInfo = { "category"?: (string | null); "description"?: string; "id": string; "name": string; "platforms"?: Array<string>; "version": string };
// prettier-ignore
export type ToolInvokeParams = { "capability": string; "input": JsonValue; "invocation_id": string };
// prettier-ignore
export type ToolManifest = { "dependencies"?: Dependencies; "events"?: EventConfig; "provides"?: Array<ProvidedCapability>; "requires"?: Array<RequiredCapability>; "runtime": RuntimeConfig; "tool": ToolInfo; "ui"?: Array<UiContribution> };
// prettier-ignore
export type ToolResourceSample = { "cpu_percent"?: (number | null); "cpu_scope": string; "cpu_time_ms"?: (number | null); "memory_bytes"?: (number | null); "memory_reason"?: (string | null); "memory_scope"?: (string | null); "os_started_at_ms"?: (number | null); "owner_version": string; "peak_working_set_bytes"?: (number | null); "process_id": number; "reason"?: (string | null); "runtime_id": string; "sampled_at_ms": number; "spawn_observed_at_ms": number; "state": string; "tool_id": string };
// prettier-ignore
export type UiContribution = { "entry": string; "id": string; "kind": string; "title": string };
// prettier-ignore
export type UiContributionDescriptor = { "contribution_id": string; "eligible_tool_ids": Array<string>; "kind": UiContributionKind; "owner": UiOwner; "owner_version": string; "title": string };
// prettier-ignore
export type UiContributionKind = ("panel" | "menu" | "tool_action");
// prettier-ignore
export type UiOwner = { "id": string; "kind": UiOwnerKind };
// prettier-ignore
export type UiOwnerKind = ("tool" | "plugin");
// prettier-ignore
export type UiPanelDescriptor = { "contribution_id": string; "owner": UiOwner; "owner_version": string; "title": string };
// prettier-ignore
export type UiToolContext = { "toolId": string; "version": string };

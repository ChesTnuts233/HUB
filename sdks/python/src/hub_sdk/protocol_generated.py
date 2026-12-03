# 由 sdks/python/tools/generate_protocol.py 生成，请勿手改。Schema SHA256: c1b8c11f1bf012edd7ebca778b7a07159bae386dd2905a63a7c1c3c916b48b73
from __future__ import annotations

from dataclasses import dataclass, fields, is_dataclass
from typing import Any, Dict, List, Optional, Union


class ProtocolModel:
    def to_wire(self):
        def convert(value):
            if is_dataclass(value):
                return {item.name: convert(getattr(value, item.name))
                        for item in fields(value)
                        if getattr(value, item.name) is not None}
            if isinstance(value, list):
                return [convert(item) for item in value]
            if isinstance(value, dict):
                return {key: convert(item) for key, item in value.items()}
            return value
        return convert(self)


AdminEmptyParams = Dict[str, Any]

@dataclass
class AdminPluginSetParams(ProtocolModel):
    enabled: bool
    id: str

@dataclass
class AdminPluginSettingsGetParams(ProtocolModel):
    contribution_id: str
    id: str

@dataclass
class AdminPluginSettingsResult(ProtocolModel):
    apply_state: str
    contribution_id: str
    id: str
    owner_version: str
    restart_required: bool
    revision: int
    schema: Any
    schema_matches: bool
    valid: bool
    value: Any
    saved_version: Optional[Union[str, None]] = None

@dataclass
class AdminPluginSettingsSetParams(ProtocolModel):
    contribution_id: str
    expected_revision: int
    expected_schema: Any
    id: str
    owner_version: str
    value: Any

@dataclass
class AdminPluginStatus(ProtocolModel):
    desired_enabled: bool
    effective_enabled: bool
    id: str
    runtime_state: str
    config_override: Optional[Union[bool, None]] = None
    error: Optional[Union[str, None]] = None
    settings_contributions: Optional[List['PluginSettingsDescriptor']] = None
    settings_error: Optional[Union[str, None]] = None

@dataclass
class AdminStatusResult(ProtocolModel):
    connected_tools: List[str]
    idle_timeout_ms: int
    log_level: str
    plugins: List['AdminPluginStatus']
    management_capabilities: Optional[List[str]] = None
    resource_status: Optional[Union['ManagedResourceStatus', None]] = None
    ui_contribution_descriptors: Optional[Union[List[Any], None]] = None
    ui_contribution_descriptors_error: Optional[Union[str, None]] = None
    ui_panel_descriptors: Optional[List['UiPanelDescriptor']] = None
    ui_panel_descriptors_error: Optional[Union[str, None]] = None

@dataclass
class AdminToolStartParams(ProtocolModel):
    id: str

@dataclass
class AdminUiMountParams(ProtocolModel):
    contribution_id: str
    frame_id: str
    owner: 'UiOwner'
    contribution_kind: Optional['UiContributionKind'] = None
    owner_version: Optional[Union[str, None]] = None
    tool_context: Optional[Union['UiToolContext', None]] = None

@dataclass
class AdminUiMountResult(ProtocolModel):
    allowed_capabilities: List[str]
    caller_id: str
    context_id: str
    entry: str
    frame_id: str
    host: str
    owner_version: str
    port: int
    token: str
    contribution_kind: Optional['UiContributionKind'] = None
    tool_context: Optional[Union['UiToolContext', None]] = None

@dataclass
class AdminUiUnmountParams(ProtocolModel):
    context_id: str
    frame_id: str

@dataclass
class CancelParams(ProtocolModel):
    invocation_id: str

@dataclass
class CapabilityDescriptor(ProtocolModel):
    description: str
    name: str
    streaming: Optional[bool] = None

@dataclass
class CatalogDescribeParams(ProtocolModel):
    capability: str

@dataclass
class CatalogDescribeResult(ProtocolModel):
    capability: str
    description: str
    input_schema: Any
    output_schema: Any

@dataclass
class CatalogEntry(ProtocolModel):
    id: str
    name: str
    description: Optional[Union[str, None]] = None

@dataclass
class CatalogListParams(ProtocolModel):
    category: Optional[Union[str, None]] = None

@dataclass
class CatalogListResult(ProtocolModel):
    items: List['CatalogEntry']

@dataclass
class DataGetParams(ProtocolModel):
    key: str

@dataclass
class DataQueryParams(ProtocolModel):
    query: Any

@dataclass
class DataQueryResult(ProtocolModel):
    items: List[Any]

@dataclass
class DataSetParams(ProtocolModel):
    key: str
    value: Any

@dataclass
class Dependencies(ProtocolModel):
    python: Optional[List[str]] = None
    tools: Optional[List[str]] = None

ErrorCode = str

@dataclass
class ErrorResponse(ProtocolModel):
    error: 'RpcError'
    jsonrpc: str
    id: Optional[Union['RequestId', None]] = None

@dataclass
class EventConfig(ProtocolModel):
    publishes: Optional[List[str]] = None
    subscribes: Optional[List[str]] = None

@dataclass
class EventParams(ProtocolModel):
    data: Any
    publisher: str
    topic: str

@dataclass
class EventPublishParams(ProtocolModel):
    data: Any
    topic: str

@dataclass
class EventSubscribeParams(ProtocolModel):
    topic: str

@dataclass
class ExtensionInvokeParams(ProtocolModel):
    extension: 'ExtensionPoint'
    implementation_id: str
    operation: str
    input: Optional[Any] = None

@dataclass
class ExtensionInvokeResult(ProtocolModel):
    output: Optional[Any] = None

ExtensionPoint = str

@dataclass
class HelloParams(ProtocolModel):
    token: str
    tool_id: str
    version: 'ProtocolVersion'

@dataclass
class HelloResult(ProtocolModel):
    session_id: str
    version: 'ProtocolVersion'

@dataclass
class InvokeParams(ProtocolModel):
    capability: str
    input: Any
    timeout_ms: Optional[Union[int, None]] = None

@dataclass
class InvokeResult(ProtocolModel):
    output: Any

@dataclass
class LogParams(ProtocolModel):
    invocation_id: str
    level: str
    message: str

@dataclass
class ManagedResourceStatus(ProtocolModel):
    items: List['ToolResourceSample']
    truncated: bool
    memory_supported: Optional[Union[bool, None]] = None

Message = Union['Request_for_AnyValue', 'Response_for_AnyValue', 'ErrorResponse']

@dataclass
class PluginDescribeParams(ProtocolModel):
    implementations: List['PluginImplementationDescriptor']

@dataclass
class PluginHelloParams(ProtocolModel):
    plugin_id: str
    protocol: 'ProtocolVersion'
    token: str
    version: str

@dataclass
class PluginHelloResult(ProtocolModel):
    protocol: 'ProtocolVersion'
    session_id: str

@dataclass
class PluginImplementation(ProtocolModel):
    extension: 'ExtensionPoint'
    id: str
    priority: Optional[int] = None

@dataclass
class PluginImplementationDescriptor(ProtocolModel):
    extension: 'ExtensionPoint'
    id: str
    priority: int

@dataclass
class PluginInfo(ProtocolModel):
    id: str
    name: str
    version: str
    dependencies: Optional[List[str]] = None
    description: Optional[str] = None

PluginLifecycleAction = str

@dataclass
class PluginLifecycleParams(ProtocolModel):
    action: 'PluginLifecycleAction'

@dataclass
class PluginManifest(ProtocolModel):
    entry: str
    implements: List['PluginImplementation']
    plugin: 'PluginInfo'
    requires: Optional[List['RequiredCapability']] = None
    runtime: Optional['PluginRuntimeKind'] = None
    settings: Optional[List['PluginSettingsContribution']] = None
    ui: Optional[List['UiContribution']] = None

PluginRuntimeKind = str

@dataclass
class PluginSettingsContribution(ProtocolModel):
    id: str
    schema: str
    title: str

@dataclass
class PluginSettingsDescriptor(ProtocolModel):
    id: str
    title: str

@dataclass
class ProgressParams(ProtocolModel):
    invocation_id: str
    progress: float
    message: Optional[Union[str, None]] = None

@dataclass
class ProtocolVersion(ProtocolModel):
    major: int
    minor: int

@dataclass
class ProvidedCapability(ProtocolModel):
    input: str
    name: str
    output: str
    description: Optional[str] = None
    streaming: Optional[bool] = None
    suggest_ai: Optional[bool] = None
    timeout_ms: Optional[Union[int, None]] = None

@dataclass
class RegisterParams(ProtocolModel):
    provides: List['CapabilityDescriptor']

RequestId = Union[int, str]

@dataclass
class Request_for_AnyValue(ProtocolModel):
    jsonrpc: str
    method: str
    id: Optional[Union['RequestId', None]] = None
    params: Optional[Any] = None

@dataclass
class RequiredCapability(ProtocolModel):
    capability: str
    version: str
    optional: Optional[bool] = None

@dataclass
class Response_for_AnyValue(ProtocolModel):
    id: 'RequestId'
    jsonrpc: str
    result: Any

@dataclass
class RpcError(ProtocolModel):
    code: int
    message: str
    data: Optional[Any] = None

RunMode = str

@dataclass
class RuntimeConfig(ProtocolModel):
    entry: str
    kind: 'RuntimeKind'
    mode: 'RunMode'
    host: Optional[Union[str, None]] = None
    host_versions: Optional[Union[str, None]] = None
    max_concurrency: Optional[Union[int, None]] = None
    python: Optional[Union[str, None]] = None
    transport: Optional[Union['RuntimeTransport', None]] = None

RuntimeKind = str

RuntimeTransport = str

@dataclass
class ShutdownParams(ProtocolModel):
    reason: Optional[Union[str, None]] = None

@dataclass
class ToolCancelParams(ProtocolModel):
    invocation_id: str

@dataclass
class ToolInfo(ProtocolModel):
    id: str
    name: str
    version: str
    category: Optional[Union[str, None]] = None
    description: Optional[str] = None
    platforms: Optional[List[str]] = None

@dataclass
class ToolInvokeParams(ProtocolModel):
    capability: str
    input: Any
    invocation_id: str

@dataclass
class ToolManifest(ProtocolModel):
    runtime: 'RuntimeConfig'
    tool: 'ToolInfo'
    dependencies: Optional['Dependencies'] = None
    events: Optional['EventConfig'] = None
    provides: Optional[List['ProvidedCapability']] = None
    requires: Optional[List['RequiredCapability']] = None
    ui: Optional[List['UiContribution']] = None

@dataclass
class ToolResourceSample(ProtocolModel):
    cpu_scope: str
    owner_version: str
    process_id: int
    runtime_id: str
    sampled_at_ms: int
    spawn_observed_at_ms: int
    state: str
    tool_id: str
    cpu_percent: Optional[Union[float, None]] = None
    cpu_time_ms: Optional[Union[int, None]] = None
    memory_bytes: Optional[Union[int, None]] = None
    memory_reason: Optional[Union[str, None]] = None
    memory_scope: Optional[Union[str, None]] = None
    os_started_at_ms: Optional[Union[int, None]] = None
    peak_working_set_bytes: Optional[Union[int, None]] = None
    reason: Optional[Union[str, None]] = None

@dataclass
class UiContribution(ProtocolModel):
    entry: str
    id: str
    kind: str
    title: str

@dataclass
class UiContributionDescriptor(ProtocolModel):
    contribution_id: str
    eligible_tool_ids: List[str]
    kind: 'UiContributionKind'
    owner: 'UiOwner'
    owner_version: str
    title: str

UiContributionKind = str

@dataclass
class UiOwner(ProtocolModel):
    id: str
    kind: 'UiOwnerKind'

UiOwnerKind = str

@dataclass
class UiPanelDescriptor(ProtocolModel):
    contribution_id: str
    owner: 'UiOwner'
    owner_version: str
    title: str

@dataclass
class UiToolContext(ProtocolModel):
    toolId: str
    version: str

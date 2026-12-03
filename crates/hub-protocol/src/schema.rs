//! JSON Schema 导出、能力输入/输出校验及快照检查。
use schemars::{JsonSchema, schema_for};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};
use thiserror::Error;

/// JSON Schema 编译或实例验证错误。
#[derive(Debug, Error)]
pub enum SchemaValidationError {
    /// Schema 自身无效。
    #[error("无效 JSON Schema：{0}")]
    InvalidSchema(String),
    /// 实例不符合 Schema。
    #[error("实例不符合 JSON Schema：{0}")]
    InvalidInstance(String),
}

/// 将具备 schemars 描述的类型转换为 JSON Schema 值。
///
/// # Panics
/// 该转换假定生成的 schema 总能序列化；若 schemars 违反该保证会触发不可恢复错误。
#[must_use]
pub fn schema_for_type<T: JsonSchema>() -> Value {
    serde_json::to_value(schema_for!(T)).expect("JSON Schema is serializable")
}

/// 供代码生成与发布使用的全部协议及清单 schema。
#[must_use]
pub fn all_schemas() -> BTreeMap<String, Value> {
    use crate::{
        CancelParams, CatalogDescribeParams, CatalogDescribeResult, CatalogListParams,
        CatalogListResult, DataGetParams, DataQueryParams, DataQueryResult, DataSetParams,
        ErrorCode, ErrorResponse, EventParams, EventPublishParams, EventSubscribeParams,
        ExtensionInvokeParams, ExtensionInvokeResult, HelloParams, HelloResult, InvokeParams,
        InvokeResult, LogParams, Message, PluginDescribeParams, PluginHelloParams,
        PluginHelloResult, PluginLifecycleParams, PluginManifest, ProgressParams, ProtocolVersion,
        RegisterParams, Request, RequestId, Response, RpcError, ShutdownParams, ToolCancelParams,
        ToolInvokeParams, ToolManifest, schema_for_type,
    };
    let mut out = BTreeMap::new();
    macro_rules! add { ($($name:literal => $ty:ty),+ $(,)?) => { $(out.insert($name.to_owned(), schema_for_type::<$ty>());)+ }; }
    add! {
        "admin-empty-params.schema.json" => crate::AdminEmptyParams,
        "admin-plugin-set-params.schema.json" => crate::AdminPluginSetParams,
        "admin-plugin-settings-get-params.schema.json" => crate::AdminPluginSettingsGetParams,
        "admin-plugin-settings-set-params.schema.json" => crate::AdminPluginSettingsSetParams,
        "admin-plugin-settings-result.schema.json" => crate::AdminPluginSettingsResult,
        "admin-plugin-status.schema.json" => crate::AdminPluginStatus,
        "admin-status-result.schema.json" => crate::AdminStatusResult,
        "tool-resource-sample.schema.json" => crate::ToolResourceSample,
        "managed-resource-status.schema.json" => crate::ManagedResourceStatus,
        "admin-tool-start-params.schema.json" => crate::AdminToolStartParams,
        "admin-ui-mount-params.schema.json" => crate::AdminUiMountParams,
        "admin-ui-mount-result.schema.json" => crate::AdminUiMountResult,
        "admin-ui-unmount-params.schema.json" => crate::AdminUiUnmountParams,
        "ui-contribution-kind.schema.json" => crate::UiContributionKind,
        "ui-tool-context.schema.json" => crate::UiToolContext,
        "ui-contribution-descriptor.schema.json" => crate::UiContributionDescriptor,
        "ui-panel-descriptor.schema.json" => crate::UiPanelDescriptor,
        "request.schema.json" => Request,
        "response.schema.json" => Response,
        "error-response.schema.json" => ErrorResponse,
        "rpc-error.schema.json" => RpcError,
        "request-id.schema.json" => RequestId,
        "error-code.schema.json" => ErrorCode,
        "message.schema.json" => Message,
        "protocol-version.schema.json" => ProtocolVersion,
        "tool-manifest.schema.json" => ToolManifest,
        "plugin-manifest.schema.json" => PluginManifest,
        "hello-params.schema.json" => HelloParams,
        "hello-result.schema.json" => HelloResult,
        "register-params.schema.json" => RegisterParams,
        "invoke-params.schema.json" => InvokeParams,
        "invoke-result.schema.json" => InvokeResult,
        "cancel-params.schema.json" => CancelParams,
        "event-publish-params.schema.json" => EventPublishParams,
        "event-subscribe-params.schema.json" => EventSubscribeParams,
        "data-get-params.schema.json" => DataGetParams,
        "data-set-params.schema.json" => DataSetParams,
        "data-query-params.schema.json" => DataQueryParams,
        "data-query-result.schema.json" => DataQueryResult,
        "catalog-list-params.schema.json" => CatalogListParams,
        "catalog-list-result.schema.json" => CatalogListResult,
        "catalog-describe-params.schema.json" => CatalogDescribeParams,
        "catalog-describe-result.schema.json" => CatalogDescribeResult,
        "tool-invoke-params.schema.json" => ToolInvokeParams,
        "tool-cancel-params.schema.json" => ToolCancelParams,
        "shutdown-params.schema.json" => ShutdownParams,
        "progress-params.schema.json" => ProgressParams,
        "log-params.schema.json" => LogParams,
        "event-params.schema.json" => EventParams,
        "plugin-hello-params.schema.json" => PluginHelloParams,
        "plugin-hello-result.schema.json" => PluginHelloResult,
        "plugin-describe-params.schema.json" => PluginDescribeParams,
        "plugin-lifecycle-params.schema.json" => PluginLifecycleParams,
        "extension-invoke-params.schema.json" => ExtensionInvokeParams,
        "extension-invoke-result.schema.json" => ExtensionInvokeResult,
    }
    out
}

/// 生成或检查仓库中的 Schema 快照，check 为 true 时不写文件。
///
/// # Errors
/// 目录不可读写、快照缺失或生成结果与快照不一致时返回说明。
pub fn sync_schemas(directory: impl AsRef<Path>, check: bool) -> Result<(), String> {
    let directory = directory.as_ref();
    if !check {
        fs::create_dir_all(directory)
            .map_err(|e| format!("创建 {} 失败：{e}", directory.display()))?;
    }
    for (name, schema) in all_schemas() {
        let rendered = format!(
            "{}\n",
            serde_json::to_string_pretty(&schema).map_err(|e| e.to_string())?
        );
        let path = directory.join(name);
        if check {
            let actual = fs::read_to_string(&path)
                .map_err(|e| format!("Schema 缺失 {}：{e}；请重新生成。", path.display()))?;
            if actual != rendered {
                return Err(format!("Schema 不一致：{}；请重新生成。", path.display()));
            }
        } else {
            fs::write(&path, rendered).map_err(|e| format!("写入 {} 失败：{e}", path.display()))?;
        }
    }
    Ok(())
}

/// 按 JSON Schema 校验任意 JSON 值，并返回定位到实例路径的错误。
///
/// # Errors
/// Schema 无法编译或 JSON 实例不符合 Schema 时返回具体错误。
pub fn validate_json(schema: &Value, instance: &Value) -> Result<(), SchemaValidationError> {
    let compiled = jsonschema::JSONSchema::compile(schema)
        .map_err(|e| SchemaValidationError::InvalidSchema(e.to_string()))?;
    match compiled.validate(instance) {
        Ok(()) => Ok(()),
        Err(errors) => {
            let details = errors
                .map(|e| format!("{}: {}", e.instance_path, e))
                .collect::<Vec<_>>()
                .join("; ");
            Err(SchemaValidationError::InvalidInstance(details))
        }
    }
}

/// 使用能力声明的 input schema 校验调用值。
///
/// # Errors
/// Schema 无效或输入不符合 Schema 时返回业务错误码 -32011。
pub fn validate_capability_input(schema: &Value, input: &Value) -> Result<(), crate::RpcError> {
    validate_json(schema, input).map_err(|e| {
        crate::RpcError::business(crate::ErrorCode::SchemaValidationFailed, e.to_string())
            .with_data(serde_json::json!({"path": schema_error_path(&e), "detail": e.to_string()}))
    })
}
/// 使用能力声明的 output schema 校验返回值。
///
/// # Errors
/// Schema 无效或输出不符合 Schema 时返回业务错误码 -32011。
pub fn validate_capability_output(schema: &Value, output: &Value) -> Result<(), crate::RpcError> {
    validate_json(schema, output).map_err(|e| {
        crate::RpcError::business(crate::ErrorCode::SchemaValidationFailed, e.to_string())
            .with_data(serde_json::json!({"path": schema_error_path(&e), "detail": e.to_string()}))
    })
}
fn schema_error_path(e: &SchemaValidationError) -> String {
    match e {
        SchemaValidationError::InvalidInstance(s) => s
            .split_once(": ")
            .map_or_else(String::new, |(p, _)| p.into()),
        SchemaValidationError::InvalidSchema(_) => "schema".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capability_schema_validation_reports_instance_path_and_protocol_code() {
        let schema = serde_json::json!({"type":"object","required":["name"],"properties":{"name":{"type":"string"}}});
        let invalid = serde_json::json!({"name":7});
        let error = validate_capability_input(&schema, &invalid).unwrap_err();
        assert_eq!(error.code, crate::ErrorCode::SchemaValidationFailed as i32);
        assert!(
            error.data.unwrap()["detail"]
                .as_str()
                .unwrap()
                .contains("/name")
        );
        assert!(validate_capability_output(&schema, &serde_json::json!({"name":"ok"})).is_ok());
    }

    #[test]
    fn exported_schema_inventory_covers_protocol_messages_and_both_manifests() {
        let schemas = all_schemas();
        for name in [
            "request.schema.json",
            "response.schema.json",
            "error-response.schema.json",
            "tool-manifest.schema.json",
            "plugin-manifest.schema.json",
            "hello-params.schema.json",
            "tool-invoke-params.schema.json",
        ] {
            assert!(schemas.contains_key(name), "missing {name}");
        }
    }
}

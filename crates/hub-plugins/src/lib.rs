//! HUB 首批内置扩展的实现。
#![allow(missing_docs)]

pub mod catalog;
pub mod credentials;
pub mod data_local;
pub mod dependency;
pub mod external_extensions;
pub mod external_host;
pub mod plugin_settings;
mod process_memory;
mod process_metrics;
pub mod runtime;
pub mod source_discovery;
pub mod source_github;
pub mod source_local;
pub mod storage_usage;
pub mod tool_layout;
pub mod transport_stdio;
pub mod transport_tcp;
pub mod ui_connection;
pub mod ui_resource;

/// 将版本化工具清单映射为工具全名的能力 ID。
#[must_use]
pub fn capability_id(tool_id: &str, local_name: &str) -> String {
    format!("{tool_id}.{local_name}")
}

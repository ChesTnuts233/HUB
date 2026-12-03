//! 受管进程资源观察；PID只从真实运行时Child派生，不提供任意PID查询。
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 单工具当前运行代际的有界资源观察，缺值与真实零值严格区分。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolResourceSample {
    /// 真实运行时登记的工具ID。
    pub tool_id: String,
    /// 实际spawn使用的版本，不能由随后磁盘/DB版本猜测。
    pub owner_version: String,
    /// 本次实际Child的独立UUID；同PID重新启动也不复用。
    pub runtime_id: String,
    /// 被持有的Child真实PID，不接受renderer/frame自报。
    pub process_id: u32,
    /// spawn成功时宿主观察的UTC epoch毫秒；不是操作系统创建时间。
    pub spawn_observed_at_ms: u64,
    /// 当前没有安全OS创建时间适配器时为null，不伪造为观察时间。
    pub os_started_at_ms: Option<u64>,
    /// 真实采样的UTC epoch毫秒；CPU间隔使用单调时钟。
    pub sampled_at_ms: u64,
    /// available / warming-up / unknown；不把unknown显示为0。
    pub state: String,
    /// 静态不可用类别，不带本机路径或任意进程信息。
    pub reason: Option<String>,
    /// 实际受管Windows Job累计user+kernel CPU毫秒，含已退出后代。
    pub cpu_time_ms: Option<u64>,
    /// 两次Job累计CPU差/单调墙钟差*100，单核100%，树可以超过100%。
    pub cpu_percent: Option<f64>,
    /// 精确为owned-process-tree；外部attached不作本地PID推断。
    pub cpu_scope: String,
    /// 实际原Child当前工作集字节，不含后代；不可用为null，不以峰值或0冒充。
    pub memory_bytes: Option<u64>,
    /// 原Child生命周期峰值工作集字节，与当前工作集独立；旧daemon缺省无字段。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_working_set_bytes: Option<u64>,
    /// 成功读取时为owned-process；与CPU的Job进程树范围不同。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_scope: Option<String>,
    /// 静态内存不可用类别。
    pub memory_reason: Option<String>,
}

/// 一次有界状态观察；不启动工具、不提供用户可控PID参数。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ManagedResourceStatus {
    /// daemon是否具备原句柄内存适配，不保证每个采样成功；旧daemon缺省None。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_supported: Option<bool>,
    /// 最多128个真实Child记录；已退出/无法验证时明确unknown。
    pub items: Vec<ToolResourceSample>,
    /// 受管记录超过本次采样预算时为true，其余项应呈unknown。
    pub truncated: bool,
}

#[cfg(test)]
mod tests {
    #[test]
    fn legacy_resource_status_has_no_memory_adapter_claim_or_added_null_fields() {
        let original = serde_json::json!({"items":[{"tool_id":"com.example.old","owner_version":"1.0.0","runtime_id":"old-generation","process_id":1,"spawn_observed_at_ms":1,"os_started_at_ms":null,"sampled_at_ms":2,"state":"unknown","reason":"not-sampled","cpu_time_ms":null,"cpu_percent":null,"cpu_scope":"owned-process-tree","memory_bytes":null,"memory_reason":"safe-memory-query-unavailable"}],"truncated":false});
        let status: super::ManagedResourceStatus =
            serde_json::from_value(original.clone()).unwrap();
        assert_eq!(status.memory_supported, None);
        assert!(status.items[0].peak_working_set_bytes.is_none());
        assert!(status.items[0].memory_scope.is_none());
        assert_eq!(serde_json::to_value(status).unwrap(), original);
    }
}

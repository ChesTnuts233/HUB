//! 将可信daemon的受管资源映射给当前安装版本；未知不冒充0，旧代际不串版本。
use hub_protocol::ManagedResourceStatus;
use serde_json::{Value, json};

pub(crate) fn view(status: Option<&ManagedResourceStatus>, tool: &str, version: &str) -> Value {
    if let Some(sample) = status.and_then(|status| {
        status
            .items
            .iter()
            .find(|sample| sample.tool_id == tool && sample.owner_version == version)
    }) {
        return json!({
            "state":sample.state,"reason":sample.reason,"ownerVersion":sample.owner_version,
            "runtimeId":sample.runtime_id,"processId":sample.process_id,
            "spawnObservedAtMs":sample.spawn_observed_at_ms,"osStartedAtMs":sample.os_started_at_ms,
            "sampledAtMs":sample.sampled_at_ms,"cpuTimeMs":sample.cpu_time_ms,
            "cpuPercent":sample.cpu_percent,"cpuScope":sample.cpu_scope,
            "memoryBytes":sample.memory_bytes,"peakWorkingSetBytes":sample.peak_working_set_bytes,
            "memoryScope":sample.memory_scope,"memoryState":if sample.memory_bytes.is_some(){"available"}else{"unknown"},"memoryReason":sample.memory_reason
        });
    }
    let reason = status.map_or("daemon-unsupported", |status| {
        if status.items.iter().any(|sample| sample.tool_id == tool) {
            "runtime-version-mismatch"
        } else if status.truncated {
            "sampling-limit"
        } else {
            "not-managed"
        }
    });
    json!({"state":"unknown","reason":reason,"ownerVersion":null,"runtimeId":null,
        "processId":null,"spawnObservedAtMs":null,"osStartedAtMs":null,"sampledAtMs":null,
        "cpuTimeMs":null,"cpuPercent":null,"cpuScope":null,"memoryBytes":null,"peakWorkingSetBytes":null,"memoryScope":null,"memoryState":"unknown","memoryReason":"not-sampled"})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_daemon_missing_owner_and_runtime_version_mismatch_stay_unknown() {
        let absent = view(None, "com.example.metrics", "1.0.0");
        assert_eq!(absent["reason"], "daemon-unsupported");
        assert!(absent["cpuPercent"].is_null() && absent["memoryBytes"].is_null());
        let mut status = ManagedResourceStatus {
            memory_supported: Some(true),
            items: vec![hub_protocol::ToolResourceSample {
                tool_id: "com.example.metrics".into(),
                owner_version: "1.0.0".into(),
                runtime_id: "owned-generation".into(),
                process_id: 123,
                spawn_observed_at_ms: 100,
                os_started_at_ms: None,
                sampled_at_ms: 200,
                state: "available".into(),
                reason: None,
                cpu_time_ms: Some(0),
                cpu_percent: Some(0.0),
                cpu_scope: "owned-process-tree".into(),
                memory_bytes: None,
                peak_working_set_bytes: None,
                memory_scope: None,
                memory_reason: Some("safe-memory-query-unavailable".into()),
            }],
            truncated: false,
        };
        let current = view(Some(&status), "com.example.metrics", "1.0.0");
        assert_eq!(current["cpuPercent"], 0.0, "真实0和unknown不同");
        assert_eq!(current["runtimeId"], "owned-generation");
        assert!(current["osStartedAtMs"].is_null());
        assert_eq!(current["memoryState"], "unknown");
        status.items[0].state = "unknown".into();
        status.items[0].memory_bytes = Some(1000);
        status.items[0].peak_working_set_bytes = Some(2000);
        status.items[0].memory_scope = Some("owned-process".into());
        status.items[0].memory_reason = None;
        let memory = view(Some(&status), "com.example.metrics", "1.0.0");
        assert_eq!(memory["memoryState"], "available");
        assert_eq!(memory["memoryBytes"], 1000);
        assert_eq!(memory["peakWorkingSetBytes"], 2000);
        assert_eq!(
            view(Some(&status), "com.example.metrics", "1.1.0")["reason"],
            "runtime-version-mismatch"
        );
        assert_eq!(
            view(Some(&status), "com.example.other", "1.0.0")["reason"],
            "not-managed"
        );
        status.truncated = true;
        assert_eq!(
            view(Some(&status), "com.example.other", "1.0.0")["reason"],
            "sampling-limit"
        );
    }
}

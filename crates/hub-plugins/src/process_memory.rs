//! 原Child句柄的当前/峰值工作集读取；不按PID重新打开，也不采样子进程树。
use tokio::process::Child;

/// 一次独立内存观察；查询失败不会把历史峰值或0冒充当前工作集。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MemoryObservation {
    pub(crate) working_set_bytes: Option<u64>,
    pub(crate) peak_working_set_bytes: Option<u64>,
    pub(crate) reason: Option<&'static str>,
}
impl MemoryObservation {
    fn unknown(reason: &'static str) -> Self {
        Self {
            working_set_bytes: None,
            peak_working_set_bytes: None,
            reason: Some(reason),
        }
    }
}

/// 由实际spawn建立的不可变身份；调用者不得从后续DB current或请求参数重建。
pub(crate) struct ChildMemory {
    process_id: u32,
    owner_version: String,
    runtime_id: String,
    #[cfg(windows)]
    handle: Option<usize>,
}
impl ChildMemory {
    pub(crate) fn new(child: &Child, owner_version: &str, runtime_id: &str) -> Option<Self> {
        Some(Self {
            process_id: child.id()?,
            owner_version: owner_version.into(),
            runtime_id: runtime_id.into(),
            #[cfg(windows)]
            handle: child.raw_handle().map(|handle| handle as usize),
        })
    }
    pub(crate) fn matches(&self, child: &Child, owner_version: &str, runtime_id: &str) -> bool {
        let identity = child.id() == Some(self.process_id)
            && self.owner_version == owner_version
            && self.runtime_id == runtime_id;
        #[cfg(windows)]
        let identity = identity
            && self.handle.is_some()
            && self.handle == child.raw_handle().map(|handle| handle as usize);
        identity
    }
    fn live_identity(
        &self,
        child: &mut Child,
        owner_version: &str,
        runtime_id: &str,
    ) -> Result<(), &'static str> {
        if !self.matches(child, owner_version, runtime_id) {
            return Err("runtime-identity-mismatch");
        }
        match child.try_wait() {
            Ok(None) => Ok(()),
            Ok(Some(_)) => Err("process-exited"),
            Err(_) => Err("process-liveness-unavailable"),
        }
    }
    /// 由外层 `ProcessMeter` 统一执行一秒缓存；每次读取前后复核身份和活性。
    pub(crate) fn sample(
        &self,
        child: &mut Child,
        owner_version: &str,
        runtime_id: &str,
    ) -> MemoryObservation {
        if let Err(reason) = self.live_identity(child, owner_version, runtime_id) {
            return MemoryObservation::unknown(reason);
        }
        let observation = query_memory(child);
        if let Err(reason) = self.live_identity(child, owner_version, runtime_id) {
            return MemoryObservation::unknown(reason);
        }
        observation
    }
}

#[cfg(windows)]
fn query_memory(child: &Child) -> MemoryObservation {
    let Some(handle) = child.raw_handle() else {
        return MemoryObservation::unknown("runtime-identity-mismatch");
    };
    let Ok(info) = win32job::utils::get_process_memory_info(handle as isize) else {
        return MemoryObservation::unknown("safe-memory-query-unavailable");
    };
    let (Ok(current), Ok(peak)) = (
        u64::try_from(info.working_set_size),
        u64::try_from(info.peak_working_set_size),
    ) else {
        return MemoryObservation::unknown("memory-counter-out-of-range");
    };
    MemoryObservation {
        working_set_bytes: Some(current),
        peak_working_set_bytes: Some(peak),
        reason: None,
    }
}
#[cfg(not(windows))]
fn query_memory(_child: &Child) -> MemoryObservation {
    MemoryObservation::unknown("safe-memory-query-unavailable")
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, Write},
        process::Stdio,
        time::Duration,
    };
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    fn command() -> tokio::process::Command {
        let mut command = tokio::process::Command::new(std::env::current_exe().unwrap());
        let module = module_path!()
            .split_once("::")
            .map_or("tests", |(_, path)| path);
        let fixture = format!("{module}::owned_memory_child_fixture");
        command
            .args(["--exact", &fixture, "--nocapture"])
            .env("HUB_MEMORY_FIXTURE_CHILD", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        command
    }
    #[test]
    fn owned_memory_child_fixture() {
        if std::env::var("HUB_MEMORY_FIXTURE_CHILD").as_deref() != Ok("1") {
            return;
        }
        let mut allocated = vec![0_u8; 32 * 1024 * 1024];
        for byte in &mut allocated {
            *byte = std::hint::black_box(7);
        }
        std::hint::black_box(&allocated);
        println!("MEMORY_READY");
        std::io::stdout().flush().unwrap();
        let mut lines = std::io::stdin().lock().lines();
        assert_eq!(lines.next().unwrap().unwrap(), "release");
        drop(allocated);
        println!("MEMORY_RELEASED");
        std::io::stdout().flush().unwrap();
        assert_eq!(lines.next().unwrap().unwrap(), "quit");
    }
    async fn marker(
        lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
        expected: &str,
    ) {
        tokio::time::timeout(Duration::from_secs(5), async {
            while let Some(line) = lines.next_line().await.unwrap() {
                if line.contains(expected) {
                    return;
                }
            }
            panic!("owned memory fixture exited before marker");
        })
        .await
        .unwrap();
    }
    #[tokio::test]
    async fn real_original_child_handle_reads_current_and_peak_and_rejects_identity_drift() {
        let mut child = command().spawn().unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        marker(&mut lines, "MEMORY_READY").await;
        let sampler = ChildMemory::new(&child, "1.0.0", "owned-runtime").unwrap();
        let first = sampler.sample(&mut child, "1.0.0", "owned-runtime");
        assert_eq!(first.reason, None);
        assert!(first.working_set_bytes.is_some_and(|bytes| bytes > 0));
        assert!(first.peak_working_set_bytes >= first.working_set_bytes);
        assert_eq!(
            sampler.sample(&mut child, "1.1.0", "owned-runtime").reason,
            Some("runtime-identity-mismatch")
        );
        assert_eq!(
            sampler.sample(&mut child, "1.0.0", "other-runtime").reason,
            Some("runtime-identity-mismatch")
        );
        let mut other = command().spawn().unwrap();
        assert_eq!(
            sampler.sample(&mut other, "1.0.0", "owned-runtime").reason,
            Some("runtime-identity-mismatch")
        );
        other.start_kill().unwrap();
        other.wait().await.unwrap();
        input.write_all(b"release\n").await.unwrap();
        marker(&mut lines, "MEMORY_RELEASED").await;
        let released = sampler.sample(&mut child, "1.0.0", "owned-runtime");
        assert!(released.working_set_bytes.is_some());
        assert!(released.peak_working_set_bytes >= first.peak_working_set_bytes);
        println!(
            "OWNED_MEMORY pid={} current_before={:?} current_after={:?} peak={:?}",
            child.id().unwrap(),
            first.working_set_bytes,
            released.working_set_bytes,
            released.peak_working_set_bytes
        );
        input.write_all(b"quit\n").await.unwrap();
        let status = tokio::time::timeout(Duration::from_secs(5), child.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(status.success());
        let ended = sampler.sample(&mut child, "1.0.0", "owned-runtime");
        assert!(ended.working_set_bytes.is_none() && ended.peak_working_set_bytes.is_none());
        println!("OWNED_MEMORY_CLOSED status={status}");
    }
}

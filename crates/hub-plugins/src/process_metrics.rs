//! 仅采样实际持有的Child/Job；无任意PID入口，不扫描其它用户进程。
use hub_protocol::ToolResourceSample;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::process::Child;

#[cfg(windows)]
type SampleJob = win32job::Job;
#[cfg(not(windows))]
type SampleJob = ();

pub(crate) const SAMPLE_LIMIT: usize = 128;
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

/// 与一个真实Child记录同生共灭，绝不按稍后DB版本或可重用PID重新推断身份。
pub(crate) struct ProcessMeter {
    sample: ToolResourceSample,
    memory: crate::process_memory::ChildMemory,
    #[cfg(windows)]
    handle: Option<usize>,
    previous: Option<(Instant, Duration)>,
    last_sample: Option<Instant>,
}
impl ProcessMeter {
    pub(crate) fn new(tool: &str, version: &str, child: &Child) -> Option<Self> {
        let pid = child.id()?;
        let runtime_id = uuid::Uuid::new_v4().to_string();
        Some(Self {
            memory: crate::process_memory::ChildMemory::new(child, version, &runtime_id)?,
            sample: ToolResourceSample {
                tool_id: tool.into(),
                owner_version: version.into(),
                runtime_id,
                process_id: pid,
                spawn_observed_at_ms: epoch_ms(),
                os_started_at_ms: None,
                sampled_at_ms: epoch_ms(),
                state: "unknown".into(),
                reason: Some("not-sampled".into()),
                cpu_time_ms: None,
                cpu_percent: None,
                cpu_scope: "owned-process-tree".into(),
                memory_bytes: None,
                peak_working_set_bytes: None,
                memory_scope: None,
                memory_reason: Some("not-sampled".into()),
            },
            #[cfg(windows)]
            handle: child.raw_handle().map(|handle| handle as usize),
            previous: None,
            last_sample: None,
        })
    }
    pub(crate) fn sample(
        &mut self,
        child: &mut Child,
        job: Option<&SampleJob>,
    ) -> ToolResourceSample {
        // 使用保留的Child句柄和独立runtimeId，不按PID重新打开进程，避免PID复用。
        let matches = child.id() == Some(self.sample.process_id);
        #[cfg(windows)]
        let matches = matches
            && self.handle.is_some()
            && self.handle == child.raw_handle().map(|handle| handle as usize);
        if !matches
            || !self
                .memory
                .matches(child, &self.sample.owner_version, &self.sample.runtime_id)
        {
            return self.unavailable("runtime-identity-mismatch");
        }
        match child.try_wait() {
            Ok(None) => {}
            Ok(Some(_)) => return self.unavailable("process-exited"),
            Err(_) => return self.unavailable("process-liveness-unavailable"),
        }
        let now = Instant::now();
        if self
            .last_sample
            .is_some_and(|last| now.duration_since(last) < SAMPLE_INTERVAL)
        {
            return self.sample.clone();
        }
        let memory = self
            .memory
            .sample(child, &self.sample.owner_version, &self.sample.runtime_id);
        let total = query_cpu(job);
        // 再核实际Child未退出，不能把已退出代际的Job累计值显示为仍运行的工具。
        if !matches!(child.try_wait(), Ok(None)) {
            return self.unavailable("process-exited");
        }
        self.sample.memory_bytes = memory.working_set_bytes;
        self.sample.peak_working_set_bytes = memory.peak_working_set_bytes;
        self.sample.memory_scope = memory.working_set_bytes.map(|_| "owned-process".into());
        self.sample.memory_reason = memory.reason.map(str::to_owned);
        self.last_sample = Some(now);
        let Some(total) = total else {
            return self.cpu_unavailable("safe-cpu-query-unavailable");
        };
        self.observe(now, total);
        self.sample.clone()
    }
    fn unavailable(&mut self, reason: &str) -> ToolResourceSample {
        self.sample.memory_bytes = None;
        self.sample.peak_working_set_bytes = None;
        self.sample.memory_scope = None;
        self.sample.memory_reason = Some(reason.into());
        self.cpu_unavailable(reason)
    }
    fn cpu_unavailable(&mut self, reason: &str) -> ToolResourceSample {
        self.sample.state = "unknown".into();
        self.sample.reason = Some(reason.into());
        self.sample.cpu_time_ms = None;
        self.sample.cpu_percent = None;
        self.sample.sampled_at_ms = epoch_ms();
        self.previous = None;
        self.sample.clone()
    }
    fn observe(&mut self, now: Instant, total: Duration) {
        self.sample.cpu_time_ms = Some(millis(total));
        self.sample.cpu_percent = self.previous.and_then(|(at, before)| {
            let wall = now.checked_duration_since(at)?;
            let cpu = total.checked_sub(before)?;
            if wall < SAMPLE_INTERVAL {
                return None;
            }
            let percent = cpu.as_secs_f64() / wall.as_secs_f64() * 100.0;
            percent.is_finite().then_some(percent)
        });
        self.sample.state = if self.sample.cpu_percent.is_some() {
            "available"
        } else {
            "warming-up"
        }
        .into();
        self.sample.reason = self
            .sample
            .cpu_percent
            .is_none()
            .then(|| "cpu-needs-two-samples".into());
        self.sample.sampled_at_ms = epoch_ms();
        self.previous = Some((now, total));
        self.last_sample = Some(now);
    }
}
#[cfg(windows)]
fn query_cpu(job: Option<&SampleJob>) -> Option<Duration> {
    let info = job?.query_basic_and_io_accounting_info().ok()?;
    info.total_user_time.checked_add(info.total_kernel_time)
}
#[cfg(not(windows))]
fn query_cpu(_job: Option<&SampleJob>) -> Option<Duration> {
    None
}
fn millis(value: Duration) -> u64 {
    u64::try_from(value.as_millis()).unwrap_or(u64::MAX)
}
fn epoch_ms() -> u64 {
    millis(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;

    fn fixture_command() -> tokio::process::Command {
        let mut command = tokio::process::Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--exact",
                "process_metrics::tests::owned_cpu_child_fixture",
                "--nocapture",
            ])
            .env("HUB_METRICS_FIXTURE_CHILD", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        command
    }
    // 父测试时为无操作fixture；仅本测试自己的Child环境开启，不改当前用户全局环境。
    #[test]
    fn owned_cpu_child_fixture() {
        if std::env::var("HUB_METRICS_FIXTURE_CHILD").as_deref() != Ok("1") {
            return;
        }
        let started = Instant::now();
        let mut value = 1_u64;
        while started.elapsed() < Duration::from_secs(4) {
            value = std::hint::black_box(
                value
                    .wrapping_mul(2_864_933_555_777_941_757)
                    .wrapping_add(1),
            );
        }
        std::hint::black_box(value);
    }
    #[tokio::test]
    async fn arithmetic_uses_monotonic_delta_and_resets_on_new_generation_or_counter_reset() {
        let mut child = fixture_command().spawn().unwrap();
        let mut meter = ProcessMeter::new("com.example.metrics", "1.0.0", &child).unwrap();
        let now = Instant::now();
        meter.observe(now, Duration::from_secs(2));
        assert_eq!(meter.sample.state, "warming-up");
        assert!(meter.sample.cpu_percent.is_none());
        meter.observe(now + Duration::from_secs(2), Duration::from_secs(5));
        assert_eq!(
            meter.sample.cpu_percent,
            Some(150.0),
            "单核100%，不除逻辑核数也不截断树占用"
        );
        assert_eq!(meter.sample.cpu_time_ms, Some(5_000));
        meter.observe(now + Duration::from_secs(3), Duration::from_secs(1));
        assert!(meter.sample.cpu_percent.is_none(), "计数回退不能产生负占用");
        let next = ProcessMeter::new("com.example.metrics", "1.1.0", &child).unwrap();
        assert_ne!(next.sample.runtime_id, meter.sample.runtime_id);
        assert_eq!(next.sample.owner_version, "1.1.0");
        child.start_kill().unwrap();
        child.wait().await.unwrap();
    }
    #[cfg(windows)]
    #[tokio::test]
    async fn real_owned_job_samples_cpu_and_rejects_other_child_and_exited_generation() {
        let mut child = fixture_command().spawn().unwrap();
        let mut limits = win32job::ExtendedLimitInfo::new();
        limits.limit_kill_on_job_close();
        let job = win32job::Job::create_with_limit_info(&limits).unwrap();
        job.assign_process(child.raw_handle().unwrap() as isize)
            .unwrap();
        let mut meter = ProcessMeter::new("com.example.metrics", "1.0.0", &child).unwrap();
        let first = meter.sample(&mut child, Some(&job));
        assert_eq!(first.state, "warming-up");
        assert!(first.cpu_time_ms.is_some() && first.cpu_percent.is_none());
        assert!(first.memory_bytes.is_some_and(|bytes| bytes > 0));
        assert!(first.peak_working_set_bytes >= first.memory_bytes);
        assert_eq!(first.memory_scope.as_deref(), Some("owned-process"));
        assert!(first.os_started_at_ms.is_none());
        let cached = meter.sample(&mut child, Some(&job));
        assert_eq!(cached.sampled_at_ms, first.sampled_at_ms);
        assert_eq!(cached.memory_bytes, first.memory_bytes);
        assert_eq!(cached.peak_working_set_bytes, first.peak_working_set_bytes);
        tokio::time::sleep(Duration::from_millis(1_100)).await;
        let second = meter.sample(&mut child, Some(&job));
        assert_eq!(second.runtime_id, first.runtime_id);
        assert_eq!(second.spawn_observed_at_ms, first.spawn_observed_at_ms);
        assert_eq!(second.state, "available");
        assert!(second.cpu_percent.is_some_and(|value| value > 0.0));
        assert!(second.cpu_time_ms > first.cpu_time_ms);
        println!(
            "owned metrics pid={} runtime={} cpu_ms={:?} cpu_percent={:?}",
            second.process_id, second.runtime_id, second.cpu_time_ms, second.cpu_percent
        );
        let mut other = fixture_command().spawn().unwrap();
        assert_eq!(
            meter.sample(&mut other, Some(&job)).reason.as_deref(),
            Some("runtime-identity-mismatch")
        );
        other.start_kill().unwrap();
        other.wait().await.unwrap();
        child.start_kill().unwrap();
        child.wait().await.unwrap();
        let closed = meter.sample(&mut child, Some(&job));
        assert_eq!(closed.state, "unknown");
        assert!(closed.cpu_time_ms.is_none() && closed.cpu_percent.is_none());
        assert!(closed.memory_bytes.is_none() && closed.peak_working_set_bytes.is_none());
    }
    #[cfg(windows)]
    #[tokio::test]
    async fn memory_is_independent_of_cpu_failure_and_cache_checks_runtime_version() {
        let mut child = fixture_command().spawn().unwrap();
        let mut meter = ProcessMeter::new("com.example.metrics", "1.0.0", &child).unwrap();
        let observation = meter.sample(&mut child, None);
        assert_eq!(
            observation.reason.as_deref(),
            Some("safe-cpu-query-unavailable")
        );
        assert!(observation.cpu_time_ms.is_none());
        assert!(observation.memory_bytes.is_some_and(|bytes| bytes > 0));
        assert!(observation.peak_working_set_bytes.is_some());
        let cached = meter.sample(&mut child, None);
        assert_eq!(cached.sampled_at_ms, observation.sampled_at_ms);
        assert_eq!(cached.memory_bytes, observation.memory_bytes);
        meter.sample.owner_version = "1.1.0".into();
        let mismatch = meter.sample(&mut child, None);
        assert_eq!(
            mismatch.reason.as_deref(),
            Some("runtime-identity-mismatch")
        );
        assert!(mismatch.memory_bytes.is_none() && mismatch.peak_working_set_bytes.is_none());
        meter.sample.owner_version = "1.0.0".into();
        meter.sample.runtime_id = "wrong-generation".into();
        let mismatch = meter.sample(&mut child, None);
        assert_eq!(
            mismatch.reason.as_deref(),
            Some("runtime-identity-mismatch")
        );
        assert!(mismatch.memory_bytes.is_none() && mismatch.peak_working_set_bytes.is_none());
        child.start_kill().unwrap();
        child.wait().await.unwrap();
    }
}

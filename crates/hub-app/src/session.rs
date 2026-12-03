//! 会话操作台账：有界历史、去重与事件顺序，不持久化凭据。
use crate::{BridgeError, EventSink, UiEvent};
use hub_sdk_rust::Cancellation;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Mutex,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const MAX_ACTIVE: usize = 32;
const MAX_SEEN: usize = 4096;
const MAX_TERMINAL: usize = 100;
const MAX_LOGS: usize = 200;
const MAX_LOG_BYTES: usize = 256 * 1024;
const MAX_LOG_ENTRY: usize = 16 * 1024;

pub(crate) struct Record {
    pub view: Value,
    pub cancellation: Option<Cancellation>,
    started: Instant,
    logs: VecDeque<Value>,
    log_bytes: usize,
    dropped: usize,
    truncated: bool,
}
pub(crate) struct State {
    session_id: String,
    sequence: u64,
    seen: HashSet<String>,
    records: HashMap<String, Record>,
    terminals: VecDeque<String>,
}
pub(crate) struct Session {
    state: Mutex<State>,
    // 固定次序：dispatch -> state；回调前释放 state，快照不会死锁。
    dispatch: Mutex<()>,
    events: EventSink,
}
impl Session {
    pub fn notify(&self, kind: &'static str, data: Value) {
        self.change(|_| ((), Some((kind, data))));
    }
    pub fn new(events: EventSink) -> Self {
        Self {
            state: Mutex::new(State {
                session_id: uuid::Uuid::new_v4().to_string(),
                sequence: 0,
                seen: HashSet::new(),
                records: HashMap::new(),
                terminals: VecDeque::new(),
            }),
            dispatch: Mutex::new(()),
            events,
        }
    }
    fn change<R>(
        &self,
        change: impl FnOnce(&mut State) -> (R, Option<(&'static str, Value)>),
    ) -> R {
        let _serial = self
            .dispatch
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (result, event) = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let (result, event) = change(&mut state);
            let event = event.map(|(kind, data)| {
                state.sequence += 1;
                UiEvent {
                    kind: kind.into(),
                    session_id: state.session_id.clone(),
                    sequence: state.sequence,
                    data,
                }
            });
            (result, event)
        };
        if let Some(event) = event {
            (self.events)(event);
        }
        result
    }
    pub fn accept(
        &self,
        id: &str,
        name: &str,
        capability: Option<&str>,
        tool: Option<&str>,
    ) -> Result<Value, BridgeError> {
        self.change(|state| {
            let error=if state.seen.contains(id) {Some(("conflict","操作ID已经使用，不会重复执行"))}
                else if state.seen.len()>=MAX_SEEN || state.records.values().filter(|r|r.view["finishedAt"].is_null()).count()>=MAX_ACTIVE {Some(("unavailable","桌面会话操作容量已满"))} else {None};
            if let Some((code,message))=error {return (Err(BridgeError::new(code,message)),None);}
            let invocation=name=="tool.invoke";
            let receipt=json!({"kind":"accepted","operationId":id,"invocationId":if invocation {Some(id)} else {None},"status":"accepted","cancellable":invocation,"cancelReason":if invocation {None} else {Some("transaction-not-cancellable")}});
            state.seen.insert(id.into());
            state.records.insert(id.into(), Record {
                view:json!({"id":id,"operationId":id,"invocationId":if invocation {Some(id)} else {None},"toolId":tool,"type":name,"capability":capability,"status":"accepted","phase":"queued","cancellable":invocation,"cancelReason":receipt["cancelReason"],"startedAt":timestamp(),"finishedAt":null,"output":null,"error":null}),
                cancellation:invocation.then(Cancellation::default), started:Instant::now(), logs:VecDeque::new(),log_bytes:0,dropped:0,truncated:false,
            });
            (Ok(receipt.clone()),Some(("operation.accepted",receipt)))
        })
    }
    pub fn running(&self, id: &str) {
        self.change(|state| {
            let Some(record)=state.records.get_mut(id) else {return ((),None)};
            if record.view["status"]!="cancel-requested" {record.view["status"]=json!("running");}
            record.view["phase"]=json!("running");
            ((),Some(("operation.phase",json!({"operationId":id,"invocationId":record.view["invocationId"],"phase":"running","status":record.view["status"],"cancellable":record.view["cancellable"]}))))
        });
    }
    pub fn cancellation(&self, id: &str) -> Option<Cancellation> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .records
            .get(id)
            .and_then(|r| r.cancellation.clone())
    }
    pub fn cancel(&self, id: &str) -> Result<Value, BridgeError> {
        self.change(|state| {
            let Some(record)=state.records.get_mut(id).filter(|r|r.view["type"]=="tool.invoke") else {return (Err(BridgeError::new("not_found","本会话没有此调用")),None)};
            if !record.view["finishedAt"].is_null() {return (Ok(json!({"kind":"terminal","operationId":id,"invocationId":id,"status":record.view["status"],"cancellable":false})),None);}
            record.cancellation.as_ref().expect("invocation cancellation").cancel();
            record.view["status"]=json!("cancel-requested");record.view["cancellable"]=json!(false);
            let result=json!({"kind":"cancel-requested","operationId":id,"invocationId":id,"status":"cancel-requested","cancellable":false});
            let mut event=result.clone();event["phase"]=json!("running");
            (Ok(result),Some(("operation.phase",event)))
        })
    }
    pub fn feedback(&self, id: &str, kind: &'static str, mut data: Value) {
        self.change(|state| {
            let Some(record) = state
                .records
                .get_mut(id)
                .filter(|r| r.view["finishedAt"].is_null())
            else {
                return ((), None);
            };
            if kind == "operation.log" {
                let original_size = serde_json::to_vec(&data).expect("log JSON").len();
                if original_size > MAX_LOG_ENTRY {
                    let level = data["level"].as_str().unwrap_or_default();
                    data["level"] = json!(truncate(level, 64));
                    let message = data["message"].as_str().unwrap_or_default();
                    data["message"] = json!(truncate(message, MAX_LOG_ENTRY - 512));
                    data["truncated"] = json!(true);
                    record.truncated = true;
                    while serde_json::to_vec(&data).expect("log JSON").len() > MAX_LOG_ENTRY {
                        let message = data["message"].as_str().expect("string log");
                        data["message"] = json!(truncate(message, message.len() / 2));
                    }
                }
                // 参数 JSON 大小计数包含 level 等开销；单条上限还约束未知 level。
                let size = serde_json::to_vec(&data).map_or(MAX_LOG_BYTES + 1, |v| v.len());
                if size > MAX_LOG_BYTES {
                    record.truncated = true;
                    record.dropped += 1;
                    return ((), None);
                }
                while record.logs.len() >= MAX_LOGS || record.log_bytes + size > MAX_LOG_BYTES {
                    if let Some(old) = record.logs.pop_front() {
                        record.log_bytes -= serde_json::to_vec(&old).expect("JSON").len();
                        record.dropped += 1;
                        record.truncated = true;
                    } else {
                        break;
                    }
                }
                record.log_bytes += size;
                record.logs.push_back(data.clone());
            }
            data["operationId"] = json!(id);
            data["invocationId"] = record.view["invocationId"].clone();
            ((), Some((kind, data)))
        });
    }
    pub fn finish(&self, id: &str, result: Result<Value, BridgeError>) {
        self.change(|state| {
            let Some(record)=state.records.get_mut(id) else {return ((),None)};
            if !record.view["finishedAt"].is_null() {return ((),None);}
            let (status,event)=match result {
                Ok(output)=>{record.view["output"]=output;("completed","operation.completed")},
                Err(error)=>{
                    let cancelled=error.code=="cancelled";
                    let unknown=(record.view["type"]!="tool.invoke" && record.view["type"]!="tool.check-update" && matches!(error.code.as_str(),"timeout"|"invalid_response"|"storage_error"))
                        || (record.view["type"]=="plugin.settings.set" && error.code=="offline");
                    record.view["error"]=serde_json::to_value(error).expect("error JSON");
                    if cancelled {("cancelled","operation.cancelled")}else if unknown {("unknown","operation.failed")}else{("failed","operation.failed")}
                },
            };
            record.view["status"]=json!(status);record.view["phase"]=json!(status);record.view["finishedAt"]=json!(timestamp());record.view["cancellable"]=json!(false);record.cancellation=None;
            let data=json!({"operationId":id,"invocationId":record.view["invocationId"],"status":status,"output":record.view["output"],"error":record.view["error"]});
            state.terminals.push_back(id.into());
            while state.terminals.len()>MAX_TERMINAL {if let Some(old)=state.terminals.pop_front(){state.records.remove(&old);}}
            ((),Some((event,data)))
        });
        self.changed();
    }
    pub fn changed(&self) {
        self.change(|_| ((), Some(("snapshot.changed", json!({})))));
    }
    pub fn logs(&self, id: &str) -> Result<Value, BridgeError> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let record = state
            .records
            .get(id)
            .filter(|r| r.view["type"] == "tool.invoke")
            .ok_or_else(|| BridgeError::new("not_found", "本会话没有此调用日志"))?;
        Ok(
            json!({"kind":"logs","operationId":id,"invocationId":id,"entries":record.logs,"truncated":record.truncated,"dropped":record.dropped}),
        )
    }
    pub fn snapshot(&self) -> (String, u64, Vec<Value>, Vec<Value>) {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut operations: Vec<_> = state.records.values().map(|r| r.view.clone()).collect();
        operations.sort_by(|a, b| {
            a["startedAt"]
                .as_str()
                .cmp(&b["startedAt"].as_str())
                .then(a["id"].as_str().cmp(&b["id"].as_str()))
        });
        let active=state.records.values().filter(|r|r.view["type"]=="tool.invoke"&&r.view["finishedAt"].is_null()).map(|r|json!({"id":r.view["id"],"operationId":r.view["operationId"],"invocationId":r.view["invocationId"],"tool":r.view["toolId"],"caller":"desktop","capability":r.view["capability"],"status":r.view["status"],"startedAt":r.view["startedAt"],"durationMs":r.started.elapsed().as_millis(),"cancellable":r.view["cancellable"]})).collect();
        (state.session_id.clone(), state.sequence, active, operations)
    }
}
fn truncate(value: &str, max: usize) -> String {
    let mut end = value.len().min(max);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].into()
}
// 公历 UTC；不用本地时区或新增依赖，保留毫秒便于快照排序。
fn timestamp() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    timestamp_at(duration)
}
fn timestamp_at(duration: std::time::Duration) -> String {
    let seconds = duration.as_secs();
    let days = i64::try_from(seconds / 86_400).expect("u64 seconds / 86_400 fits i64");
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60,
        duration.subsec_millis()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Arc, time::Duration};
    #[test]
    fn active_seen_and_terminal_budgets_are_separate() {
        let session = Session::new(Arc::new(|_| {}));
        let mut ids = Vec::new();
        for _ in 0..MAX_ACTIVE {
            let id = uuid::Uuid::new_v4().to_string();
            session
                .accept(&id, "tool.invoke", Some("a.run"), Some("a"))
                .unwrap();
            ids.push(id);
        }
        let overflow = uuid::Uuid::new_v4().to_string();
        assert_eq!(
            session
                .accept(&overflow, "tool.invoke", Some("a.run"), Some("a"))
                .unwrap_err()
                .code,
            "unavailable"
        );
        assert_eq!(session.snapshot().2.len(), MAX_ACTIVE);
        for id in &ids {
            session.finish(id, Ok(json!({})));
        }
        for _ in MAX_ACTIVE..MAX_SEEN {
            let id = uuid::Uuid::new_v4().to_string();
            session
                .accept(&id, "tool.invoke", Some("a.run"), Some("a"))
                .unwrap();
            session.finish(&id, Ok(json!({})));
        }
        assert_eq!(session.snapshot().3.len(), MAX_TERMINAL);
        assert_eq!(
            session
                .accept(&ids[0], "tool.invoke", None, None)
                .unwrap_err()
                .code,
            "conflict"
        );
        assert_eq!(
            session
                .accept(&overflow, "tool.invoke", None, None)
                .unwrap_err()
                .code,
            "unavailable"
        );
    }
    #[test]
    fn transaction_timeout_remains_unknown_and_never_claims_cancelled() {
        let session = Session::new(Arc::new(|_| {}));
        let id = uuid::Uuid::new_v4().to_string();
        assert_eq!(
            session.accept(&id, "tool.install", None, None).unwrap()["cancellable"],
            false
        );
        session.finish(
            &id,
            Err(BridgeError::new(
                "timeout",
                "owned CLI stopped; journal result unknown",
            )),
        );
        assert_eq!(session.snapshot().3[0]["status"], "unknown");
        assert_eq!(session.cancel(&id).unwrap_err().code, "not_found");
    }
    #[test]
    fn plugin_settings_disconnect_is_unknown_and_explicit_rejection_is_failed() {
        let session = Session::new(Arc::new(|_| {}));
        for (code, expected) in [
            ("offline", "unknown"),
            ("timeout", "unknown"),
            ("invalid_response", "unknown"),
            ("storage_error", "unknown"),
            ("invalid_input", "failed"),
            ("permission", "failed"),
        ] {
            let id = uuid::Uuid::new_v4().to_string();
            assert_eq!(
                session
                    .accept(&id, "plugin.settings.set", None, None)
                    .unwrap()["cancellable"],
                false
            );
            session.finish(
                &id,
                Err(BridgeError::new(code, "fixed error without user value")),
            );
            assert_eq!(
                session
                    .snapshot()
                    .3
                    .iter()
                    .find(|view| view["id"] == id)
                    .unwrap()["status"],
                expected
            );
            assert_eq!(session.cancel(&id).unwrap_err().code, "not_found");
        }
    }
    #[test]
    fn utc_timestamp_handles_epoch_and_leap_day() {
        for (seconds, expected) in [
            (0, "1970-01-01T00:00:00.000Z"),
            (951_782_400, "2000-02-29T00:00:00.000Z"),
            (1_709_164_800, "2024-02-29T00:00:00.000Z"),
        ] {
            assert_eq!(timestamp_at(Duration::from_secs(seconds)), expected);
        }
    }
}

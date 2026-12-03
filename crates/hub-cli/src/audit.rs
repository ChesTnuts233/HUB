//! 有界调用记录订阅。每条记录确认落库，关闭发送端后排空并报告首个数据库错误。
use hub_core::CallAudit;
use hub_plugins::data_local::SqliteDataProvider;
use std::sync::Arc;
use tokio::{sync::mpsc, task::JoinHandle};

pub fn subscribe(
    provider: Arc<SqliteDataProvider>,
) -> (mpsc::Sender<CallAudit>, JoinHandle<Result<(), String>>) {
    let (sender, mut receiver) = mpsc::channel::<CallAudit>(32);
    let task = tokio::spawn(async move {
        let mut failure = None;
        while let Some(event) = receiver.recv().await {
            let result = provider.record_call(&event.record).await;
            if let Err(error) = &result {
                eprintln!("persist call record failed: {error}");
                failure.get_or_insert_with(|| error.clone());
            }
            let _ = event.persisted.send(result);
        }
        failure.map_or(Ok(()), Err)
    });
    (sender, task)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_core::CallRecord;
    use std::time::Duration;
    use tokio::sync::oneshot;

    fn event() -> (CallAudit, oneshot::Receiver<Result<(), String>>) {
        let (persisted, received) = oneshot::channel();
        (
            CallAudit {
                record: CallRecord {
                    caller_session: "session".into(),
                    caller_tool: "caller".into(),
                    target_tool: "target".into(),
                    capability: "target.run".into(),
                    elapsed: Duration::from_millis(1),
                    result_code: None,
                },
                persisted,
            },
            received,
        )
    }

    #[tokio::test]
    async fn bounded_queue_drains_after_last_sender_closes() {
        let provider = Arc::new(SqliteDataProvider::open(":memory:").unwrap());
        let (sender, task) = subscribe(provider.clone());
        // 当前线程尚未让出执行权；队列满时必须向生产者返回背压。
        let mut acknowledgements = Vec::new();
        for _ in 0..32 {
            let (event, ack) = event();
            assert!(sender.try_send(event).is_ok());
            acknowledgements.push(ack);
        }
        assert!(matches!(
            sender.try_send(event().0),
            Err(mpsc::error::TrySendError::Full(_))
        ));
        for _ in 0..200 {
            let (event, ack) = event();
            sender.send(event).await.unwrap();
            acknowledgements.push(ack);
        }
        drop(sender);
        tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        for ack in acknowledgements {
            assert!(ack.await.unwrap().is_ok());
        }
        assert_eq!(provider.call_records(1000).await.unwrap().len(), 232);
    }

    #[tokio::test]
    async fn database_failure_is_acknowledged_and_flush_reports_error() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("audit-{}.sqlite3", uuid::Uuid::new_v4()));
        let provider = Arc::new(SqliteDataProvider::open(&path).unwrap());
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch("DROP TABLE call_records")
            .unwrap();
        let (sender, task) = subscribe(provider);
        let mut acks = Vec::new();
        for _ in 0..3 {
            let (event, ack) = event();
            sender.send(event).await.unwrap();
            acks.push(ack);
        }
        drop(sender);
        for ack in acks {
            assert!(ack.await.unwrap().unwrap_err().contains("call_records"));
        }
        assert!(task.await.unwrap().unwrap_err().contains("call_records"));
    }
}

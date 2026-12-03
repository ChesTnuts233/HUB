//! 独立写任务保证调用 future 的取消不会把帧截断后继续复用连接。
use crate::{Message, SdkError, protocol, write_frame};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::AsyncWrite,
    sync::{mpsc, oneshot, watch},
};

pub(super) type Writer = Arc<FrameWriter>;
pub(super) struct FrameWriter {
    queue: mpsc::Sender<Frame>,
    shutdown: watch::Sender<bool>,
}
struct Frame {
    message: Message,
    limit: usize,
    result: oneshot::Sender<Result<(), SdkError>>,
}
impl FrameWriter {
    pub(super) async fn send(&self, message: Message, limit: usize) -> Result<(), SdkError> {
        if *self.shutdown.borrow() {
            return Err(SdkError::Disconnected);
        }
        let (tx, rx) = oneshot::channel();
        self.queue
            .send(Frame {
                message,
                limit,
                result: tx,
            })
            .await
            .map_err(|_| SdkError::Disconnected)?;
        rx.await.map_err(|_| SdkError::Disconnected)?
    }
    pub(super) fn close(&self) {
        self.shutdown.send_replace(true);
    }
    pub(super) async fn closed(&self) {
        let mut state = self.shutdown.subscribe();
        while !*state.borrow_and_update() {
            if state.changed().await.is_err() {
                break;
            }
        }
    }
}

pub(super) fn make_writer<W>(mut writer: W) -> Writer
where
    W: AsyncWrite + Send + Unpin + 'static,
{
    let (queue, mut receiver) = mpsc::channel::<Frame>(16);
    let (shutdown, mut stopped) = watch::channel(false);
    let terminated = shutdown.clone();
    tokio::spawn(async move {
        loop {
            let frame = tokio::select! {
                frame = receiver.recv() => match frame { Some(frame) => frame, None => break },
                _ = stopped.changed() => break,
            };
            let result = tokio::select! {
                result = tokio::time::timeout(Duration::from_secs(10), write_frame(&mut writer, &frame.message, frame.limit)) => result.map_err(|_| SdkError::Timeout).and_then(|result| result.map_err(protocol)),
                _ = stopped.changed() => break,
            };
            let failed = result.is_err();
            let _ = frame.result.send(result);
            // 发生部分写或写超时时关闭原传输，绝不在半帧后追加新帧。
            if failed {
                break;
            }
        }
        terminated.send_replace(true);
    });
    Arc::new(FrameWriter { queue, shutdown })
}

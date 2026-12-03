//! JSON-RPC 按行帧的 Tokio 异步编解码。
use crate::Message;
use serde_json::Error as JsonError;
use thiserror::Error;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

/// 单帧读取结果错误。
#[derive(Debug, Error)]
pub enum FrameError {
    /// 底层读写错误。
    #[error("帧 IO 失败：{0}")]
    Io(#[from] std::io::Error),
    /// JSON 无法解码为 JSON-RPC 消息。
    #[error("JSON-RPC 帧无效：{0}")]
    Json(#[from] JsonError),
    /// 消息超过上限。
    #[error("JSON-RPC 帧超过大小上限 {max_bytes} 字节")]
    TooLarge {
        /// 配置的字节数上限。
        max_bytes: usize,
    },
    /// EOF 前没有收到换行符。
    #[error("JSON-RPC 帧在换行符前结束")]
    Unterminated,
}

/// 读取一个换行分帧的 JSON-RPC 消息。帧超限时继续丢弃到换行符，以保持流同步。
///
/// # Errors
/// IO 失败、帧超长、未终止或消息不是合法 JSON-RPC 时返回对应错误。
pub async fn read_frame<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    max_bytes: usize,
) -> Result<Option<Message>, FrameError> {
    let mut frame = Vec::with_capacity(max_bytes.min(4096));
    let mut overflow = false;
    let mut saw_any = false;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            if !saw_any {
                return Ok(None);
            }
            if overflow {
                return Err(FrameError::TooLarge { max_bytes });
            }
            return Err(FrameError::Unterminated);
        }
        saw_any = true;
        let newline = available.iter().position(|byte| *byte == b'\n');
        let count = newline.map_or(available.len(), |index| index + 1);
        let content_len = newline.map_or(count, |index| index);
        if !overflow {
            if frame.len().saturating_add(content_len) > max_bytes {
                overflow = true;
            } else {
                frame.extend_from_slice(&available[..content_len]);
            }
        }
        reader.consume(count);
        if newline.is_some() {
            if overflow {
                return Err(FrameError::TooLarge { max_bytes });
            }
            return serde_json::from_slice(&frame)
                .map(Some)
                .map_err(FrameError::Json);
        }
    }
}

/// 序列化并写出一条 JSON-RPC 行帧。
///
/// # Errors
/// IO 失败、序列化失败或帧超过指定大小时返回错误。
pub async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    message: &Message,
    max_bytes: usize,
) -> Result<(), FrameError> {
    let frame = serde_json::to_vec(message)?;
    if frame.len() > max_bytes {
        return Err(FrameError::TooLarge { max_bytes });
    }
    writer.write_all(&frame).await?;
    writer.write_all(b"\n").await?;
    writer.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{JSONRPC_VERSION, Request, RequestId};
    use tokio::io::{BufReader, duplex};

    fn sample(id: i64) -> Message {
        Message::Request(Request::new(
            "hub.ping",
            serde_json::json!({"n":id}),
            RequestId::Number(id),
        ))
    }

    #[tokio::test]
    async fn reads_fragmented_frame_and_multiple_coalesced_frames() {
        let (mut tx, rx) = duplex(128);
        let task = tokio::spawn(async move {
            tx.write_all(b"{\"jsonrpc\":\"2.0\",\"method\":")
                .await
                .unwrap();
            tokio::task::yield_now().await;
            tx.write_all(b"\"x\",\"id\":1}\n{\"jsonrpc\":\"2.0\",\"method\":\"y\",\"id\":2}\n")
                .await
                .unwrap();
        });
        let mut reader = BufReader::new(rx);
        let a = read_frame(&mut reader, 1024).await.unwrap().unwrap();
        let b = read_frame(&mut reader, 1024).await.unwrap().unwrap();
        assert!(matches!(a, Message::Request(_)));
        assert!(matches!(b, Message::Request(_)));
        assert!(read_frame(&mut reader, 1024).await.unwrap().is_none());
        task.await.unwrap();
    }

    #[tokio::test]
    async fn rejects_oversized_frame_and_recovers_at_next_line() {
        let bytes = b"{\"jsonrpc\":\"2.0\",\"method\":\"long\"}\n{\"jsonrpc\":\"2.0\",\"method\":\"ok\",\"id\":1}\n";
        let mut reader = BufReader::new(&bytes[..]);
        assert!(matches!(
            read_frame(&mut reader, 8).await,
            Err(FrameError::TooLarge { max_bytes: 8 })
        ));
        assert!(read_frame(&mut reader, 128).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn round_trip_write_frame() {
        let value = Message::Request(Request::new(
            "x",
            serde_json::json!({}),
            RequestId::String("a".into()),
        ));
        let mut bytes = Vec::new();
        write_frame(&mut bytes, &value, 1024).await.unwrap();
        assert_eq!(bytes.last(), Some(&b'\n'));
        let mut reader = BufReader::new(bytes.as_slice());
        assert_eq!(read_frame(&mut reader, 1024).await.unwrap(), Some(value));
        let _ = JSONRPC_VERSION;
        let _ = sample(5);
    }
}

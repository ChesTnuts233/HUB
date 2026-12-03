//! 端点发现；重连时重新读取端口与令牌。
use super::{DEFAULT_MAX_FRAME_BYTES, Reader, SdkError, Writer, handshake, protocol};
use hub_protocol::{HelloResult, ProtocolVersion};
use serde::{Deserialize, Serialize};
use std::{env, path::PathBuf, time::Duration};
use tokio::io::BufReader;

/// endpoint.json 中的连接参数。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointInfo {
    /// 回环主机地址。
    pub host: String,
    /// TCP 端口。
    pub port: u16,
    /// 当前会话令牌。
    pub token: String,
    /// 守护进程 PID。
    #[serde(default)]
    pub process_id: u32,
    /// 支持的协议版本。
    pub version: ProtocolVersion,
}

/// 从 `HUB_HOME` 取得 endpoint.json 路径。
#[must_use]
pub fn endpoint_file_from_env() -> Option<PathBuf> {
    env::var_os("HUB_HOME")
        .map(PathBuf::from)
        .map(|path| path.join("run/endpoint.json"))
}

#[derive(Clone)]
pub(super) enum Discovery {
    Environment,
    File(PathBuf, String),
}
impl Discovery {
    pub(super) fn discover(&self) -> Result<Options, SdkError> {
        match self {
            Self::Environment => discover(),
            Self::File(path, tool_id) => from_file(path, tool_id),
        }
    }
}
pub(super) struct Options {
    pub address: String,
    pub token: String,
    pub tool_id: String,
}
impl Options {
    pub async fn open(&self) -> Result<(Reader, Writer, HelloResult), SdkError> {
        let stream = tokio::time::timeout(
            Duration::from_secs(10),
            tokio::net::TcpStream::connect(&self.address),
        )
        .await
        .map_err(|_| SdkError::Timeout)??;
        let (reader, writer) = stream.into_split();
        let mut reader: Reader = BufReader::new(Box::new(reader));
        let writer = super::make_writer(writer);
        let hello = handshake(
            &mut reader,
            &writer,
            &self.token,
            &self.tool_id,
            ProtocolVersion::new(1, 0),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .await?;
        Ok((reader, writer, hello))
    }
}
fn from_file(path: &std::path::Path, tool_id: &str) -> Result<Options, SdkError> {
    let info: EndpointInfo = serde_json::from_slice(&std::fs::read(path)?).map_err(protocol)?;
    Ok(Options {
        address: format!("{}:{}", info.host, info.port),
        token: info.token,
        tool_id: tool_id.into(),
    })
}
pub(super) fn discover() -> Result<Options, SdkError> {
    let tool_id = env::var("HUB_TOOL_ID").map_err(protocol)?;
    let endpoint = env::var("HUB_ENDPOINT").ok();
    if let Some(endpoint) = endpoint {
        if std::path::Path::new(&endpoint)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            return from_file(&PathBuf::from(endpoint), &tool_id);
        }
        Ok(Options {
            address: endpoint,
            token: env::var("HUB_TOKEN").map_err(protocol)?,
            tool_id,
        })
    } else {
        let path = endpoint_file_from_env()
            .ok_or_else(|| protocol("HUB_ENDPOINT or HUB_HOME is required"))?;
        from_file(&path, &tool_id)
    }
}

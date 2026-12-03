//! 固定 CLI 子进程的有界 I/O；无 shell、无无限输出收集。
use crate::BridgeError;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::io::{AsyncRead, AsyncReadExt};
pub(crate) type PendingChildren = Arc<Mutex<Vec<tokio::process::Child>>>;
const MAX_OUTPUT: usize = 1024 * 1024;
async fn read_output(reader: impl AsyncRead + Unpin) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take((MAX_OUTPUT + 1) as u64)
        .read_to_end(&mut bytes)
        .await?;
    if bytes.len() > MAX_OUTPUT {
        return Err(std::io::Error::other("CLI output limit exceeded"));
    }
    Ok(bytes)
}
fn command(
    cli: &Path,
    home: &Path,
    args: &[String],
    source: Option<&str>,
    anonymous: bool,
) -> tokio::process::Command {
    let mut command = tokio::process::Command::new(cli);
    command
        .args(args)
        .arg("--json")
        .env("HUB_HOME", home)
        .env_remove("HUB_SOURCE")
        .env(
            "HUB_GITHUB_AUTH_MODE",
            if anonymous { "anonymous" } else { "auto" },
        )
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(source) = source {
        command.env("HUB_SOURCE", source);
    }
    if anonymous {
        command.env_remove("HUB_GITHUB_TOKEN");
    }
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    command
}
pub(crate) async fn run(
    cli: &Path,
    home: &Path,
    args: &[String],
    source: Option<&str>,
    anonymous: bool,
) -> Result<Value, BridgeError> {
    run_with_budget(cli, home, args, source, anonymous, None).await
}
pub(crate) async fn run_update(
    cli: &Path,
    home: &Path,
    args: &[String],
    source: &str,
    anonymous: bool,
    pending: PendingChildren,
) -> Result<Value, BridgeError> {
    run_with_budget(cli, home, args, Some(source), anonymous, Some(pending)).await
}
async fn run_with_budget(
    cli: &Path,
    home: &Path,
    args: &[String],
    source: Option<&str>,
    anonymous: bool,
    pending: Option<PendingChildren>,
) -> Result<Value, BridgeError> {
    let mut command = command(cli, home, args, source, anonymous);
    let mut child = command
        .spawn()
        .map_err(|_| BridgeError::new("unavailable", "无法执行随桌面安装的hub CLI"))?;
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let budget = if pending.is_some() { 35 } else { 90 };
    let result = tokio::time::timeout(Duration::from_secs(budget), async {
        tokio::try_join!(read_output(stdout), read_output(stderr), child.wait())
    })
    .await;
    let (stdout, stderr, status) = match result {
        Ok(Ok(output)) => output,
        error => {
            let _ = child.start_kill();
            let reaped = matches!(
                tokio::time::timeout(Duration::from_secs(2), child.wait()).await,
                Ok(Ok(_))
            );
            if let Some(pending) = pending {
                if !reaped {
                    // 查询已失败，但OS进程未确认退出时保留所有权；退出屏障继续等待。
                    pending
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push(child);
                }
            }
            return Err(BridgeError::new(
                if error.is_err() {
                    "timeout"
                } else {
                    "invalid_response"
                },
                if budget == 35 {
                    "来源检查超时或输出越界；已请求结束本次查询子进程，不表示底层OS I/O已取消"
                } else {
                    "本次CLI超时或输出越界；事务结果待journal恢复后重查，不能视作已取消"
                },
            ));
        }
    };
    if !status.success() {
        let error: Value = serde_json::from_slice(&stderr)
            .or_else(|_| serde_json::from_slice(&stdout))
            .unwrap_or(Value::Null);
        // 不把 CLI 原始消息（可能包含来源凭据、路径、栈）直接穿透至 WebView。
        let code = match error["exit_code"].as_u64() {
            Some(110 | 111) => "not_found",
            Some(112) => "permission",
            Some(113) => "timeout",
            Some(114) => "cancelled",
            Some(115..=117) => "unavailable",
            Some(119) => "offline",
            Some(2 | 103 | 120) => "invalid_input",
            _ if args
                .first()
                .is_some_and(|arg| matches!(arg.as_str(), "check-update" | "catalog-list"))
                && error["error"]
                    .as_str()
                    .is_some_and(|message| message.contains("限流")) =>
            {
                "rate_limited"
            }
            _ => classify_local_failure(error["error"].as_str().unwrap_or_default()),
        };
        return Err(BridgeError::new(
            code,
            &safe_failure_message(args, code, status.code(), &error),
        ));
    }
    serde_json::from_slice(&stdout)
        .map_err(|_| BridgeError::new("invalid_response", "CLI未返回合法JSON"))
}

fn safe_failure_message(
    args: &[String],
    category: &str,
    exit: Option<i32>,
    error: &Value,
) -> String {
    let stage = match args.first().map(String::as_str) {
        Some("install" | "catalog-install") => "install",
        Some("catalog-list") => "catalog-list",
        Some("upgrade") => "upgrade",
        Some("check-update") => "check-update",
        Some("rollback") => "rollback",
        Some("uninstall") => "uninstall",
        Some("store") => "store",
        _ => "other",
    };
    let message = error["error"].as_str().unwrap_or_default();
    // 只生成固定阶段/类别和数值码，不穿透外部stderr、路径或凭据。
    let os_code = message
        .rsplit_once("os error ")
        .and_then(|(_, tail)| {
            let end = tail
                .find(|value: char| !value.is_ascii_digit())
                .unwrap_or(tail.len());
            (end <= 5)
                .then(|| tail[..end].parse::<u16>().ok())
                .flatten()
        })
        .map_or_else(|| "none".into(), |code| code.to_string());
    let sqlite_code = if message.contains("database table is locked") {
        "6"
    } else if message.contains("database is locked") {
        "5"
    } else if message.contains("database or disk is full") {
        "13"
    } else if message.contains("disk I/O error") {
        "10"
    } else {
        "none"
    };
    let result_hint = if matches!(stage, "check-update" | "catalog-list") {
        "检查失败，不表示没有更新"
    } else {
        "事务结果须按journal重查"
    };
    format!(
        "CLI操作失败（stage={stage}; category={category}; os_code={os_code}; sqlite_code={sqlite_code}; exit_code={}）；{result_hint}",
        exit.map_or_else(|| "none".into(), |code| code.to_string())
    )
}

// CLI本地事务暂未提供结构化领域码；只识别已知内部错误前缀，不回传原文。
fn classify_local_failure(message: &str) -> &'static str {
    if message.contains("制品签名验证失败")
        || message.contains("Ed25519")
        || message.contains("不受信任的 key ID")
    {
        "signature_error"
    } else if message.contains("所选工具版本已安装")
        || message.contains("不能卸载")
        || message.contains("目录状态冲突")
    {
        "conflict"
    } else if message.contains("未安装") {
        "not_found"
    } else if message.contains("os error 5")
        || message.contains("os error 32")
        || message.contains("database is locked")
        || message.contains("database table is locked")
        || message.contains("SQLite")
        || message.contains("journal")
    {
        "storage_error"
    } else {
        "operation_failed"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn authentication_mode_is_explicit_and_anonymous_child_cannot_inherit_environment_token() {
        let args = ["install".to_owned(), "https://github.com/owner/repo".into()];
        for anonymous in [true, false] {
            let command = command(
                Path::new("hub.exe"),
                Path::new("isolated"),
                &args,
                None,
                anonymous,
            );
            let environment: std::collections::HashMap<_, _> =
                command.as_std().get_envs().collect();
            assert_eq!(
                environment[std::ffi::OsStr::new("HUB_GITHUB_AUTH_MODE")],
                Some(std::ffi::OsStr::new(if anonymous {
                    "anonymous"
                } else {
                    "auto"
                }))
            );
            assert_eq!(
                environment.contains_key(std::ffi::OsStr::new("HUB_GITHUB_TOKEN")),
                anonymous
            );
            if anonymous {
                assert_eq!(environment[std::ffi::OsStr::new("HUB_GITHUB_TOKEN")], None);
            }
        }
    }

    #[test]
    fn failure_diagnostic_contains_codes_but_no_untrusted_stderr() {
        for (raw, os, sqlite) in [
            (
                "C:/secret/private.exe Access denied (os error 5) token=TOP_SECRET",
                "5",
                "none",
            ),
            (
                "https://user:TOP_SECRET@github.com/x/y sharing violation (os error 32)",
                "32",
                "none",
            ),
            ("database is locked: TOP_SECRET", "none", "5"),
        ] {
            let args = vec!["uninstall".into(), "TOP_SECRET".into()];
            let error = json!({"error":raw,"exit_code":1});
            let message = safe_failure_message(&args, "storage_error", Some(1), &error);
            assert!(message.contains("stage=uninstall"));
            assert!(message.contains(&format!("os_code={os}")));
            assert!(message.contains(&format!("sqlite_code={sqlite}")));
            assert!(
                !message.contains("TOP_SECRET")
                    && !message.contains("github")
                    && !message.contains("private.exe")
            );
            assert!(message.len() < 300);
        }
    }
}

// 外部插件子进程协议 fixture，仅供生产宿主集成测试。
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    process::ExitCode,
};

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("plugin fixture failed: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> Result<(), String> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    let injected_token = std::env::var("HUB_PLUGIN_TOKEN").map_err(|error| error.to_string())?;
    let plugin_id = std::env::var("HUB_PLUGIN_ID").map_err(|error| error.to_string())?;
    let version = std::env::var("HUB_PLUGIN_VERSION").map_err(|error| error.to_string())?;
    let settings:Value=std::env::var("HUB_PLUGIN_SETTINGS").ok().map_or(Ok(json!({})),|value|serde_json::from_str(&value)).map_err(|_|"invalid fixture settings")?;
    let mut implementations: Value = serde_json::from_str(
        &std::env::var("HUB_PLUGIN_IMPLEMENTATIONS").map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let token = if version.ends_with("-bad-token") {
        "incorrect-token".to_owned()
    } else {
        injected_token
    };
    if version.ends_with("-bad-describe")
        && let Some(first) = implementations.as_array_mut().and_then(|items| items.first_mut())
    {
        first["id"] = json!("not-declared-in-manifest");
    }

    send(
        &mut stdout,
        &json!({
            "jsonrpc":"2.0", "id":1, "method":"plugin.hello",
            "params":{
                "token":token,
                "plugin_id":plugin_id,
                "version":version,
                "protocol":{"major":1,"minor":0}
            }
        }),
    )?;
    let _ = receive(&stdin)?;
    send(
        &mut stdout,
        &json!({
            "jsonrpc":"2.0", "id":2, "method":"plugin.describe",
            "params":{"implementations":implementations}
        }),
    )?;
    let _ = receive(&stdin)?;

    while let Some(request) = receive_optional(&stdin)? {
        let method = request["method"].as_str().unwrap_or_default();
        eprintln!("plugin fixture received {method}");
        match method {
            "plugin.lifecycle" => {
                eprintln!(
                    "plugin fixture lifecycle {} {}",
                    request["params"]["action"].as_str().unwrap_or_default(),
                    plugin_id
                );
                let stop = request["params"]["action"] == "stop";
                let crash_after_start = request["params"]["action"] == "start"
                    && std::env::var_os("HUB_PLUGIN_CRASH_ONCE_MARKER").is_some_and(|marker| {
                        let marker = std::path::PathBuf::from(marker);
                        if marker.exists() {
                            false
                        } else {
                            std::fs::write(marker, b"crashed-after-start").is_ok()
                        }
                    });
                send(
                    &mut stdout,
                    &json!({"jsonrpc":"2.0","id":request["id"],"result":{}}),
                )?;
                if stop || crash_after_start {
                    break;
                }
            }
            "plugin.extension.invoke" => {
                let input = &request["params"]["input"];
                let deny = request["params"]["operation"] == "before_invoke"
                    && (input["input"]["deny"].as_bool() == Some(true) || settings["guard"]["denyAll"]==true);
                let output = if deny {
                    json!({"allow":false,"reason":"external fixture denied"})
                } else {
                    json!({"allow":true})
                };
                send(
                    &mut stdout,
                    &json!({"jsonrpc":"2.0","id":request["id"],"result":{"output":output}}),
                )?;
            }
            _ => return Err(format!("unexpected method: {method}")),
        }
    }
    Ok(())
}

fn receive(stdin: &io::Stdin) -> Result<Value, String> {
    receive_optional(stdin)?.ok_or_else(|| "stdin closed during handshake".into())
}

fn receive_optional(stdin: &io::Stdin) -> Result<Option<Value>, String> {
    let mut line = String::new();
    if stdin
        .lock()
        .read_line(&mut line)
        .map_err(|error| error.to_string())?
        == 0
    {
        return Ok(None);
    }
    serde_json::from_str(&line)
        .map(Some)
        .map_err(|error| error.to_string())
}

fn send(stdout: &mut impl Write, message: &Value) -> Result<(), String> {
    serde_json::to_writer(&mut *stdout, &message).map_err(|error| error.to_string())?;
    stdout.write_all(b"\n").map_err(|error| error.to_string())?;
    stdout.flush().map_err(|error| error.to_string())
}

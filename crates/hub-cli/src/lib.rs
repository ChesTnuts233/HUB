//! HUB CLI 的命令解析、清单验证和本地开发辅助。
#![allow(missing_docs)]
pub mod audit;
mod catalog_cli;
mod codegen;
pub mod config;
pub mod daemon_plugins;
mod plugin_conformance;
pub mod ui_sessions;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use hub_plugins::data_local::{InstallOperation, PlannedInstall, SqliteDataProvider};
use hub_protocol::{PluginRuntimeKind, load_plugin_manifest, load_tool_manifest};
use serde_json::json;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command as ProcessCommand, Stdio},
    time::{Duration, Instant},
};

#[derive(Debug, Parser)]
#[command(name = "hub", version, about = "HUB 工具调度命令行")]
pub struct Cli {
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: CommandKind,
}
#[derive(Debug, Subcommand)]
pub enum CommandKind {
    Status {},
    List {},
    Describe {
        capability: String,
    },
    Init {
        #[command(subcommand)]
        command: InitCommand,
    },
    Codegen {
        #[command(subcommand)]
        command: CodegenCommand,
    },
    Dev {
        #[command(subcommand)]
        command: DevCommand,
    },
    Plugin {
        #[command(subcommand)]
        command: PluginCommand,
    },
    Store {
        #[command(subcommand)]
        command: StoreCommand,
    },
    Tool {
        #[command(subcommand)]
        command: ToolCommand,
    },
    Call {
        capability: String,
        #[arg(long)]
        input: Option<String>,
    },
    Start,
    Stop,
    Events {
        topic: String,
        #[arg(long, help = "收到一个事件后退出")]
        once: bool,
    },
    Logs {
        tool: Option<String>,
    },
    Install {
        source: String,
    },
    Upgrade {
        tool: String,
    },
    CatalogList {
        source: String,
    },
    CatalogInstall {
        source: String,
        tool: String,
        version: String,
    },
    CheckUpdate {
        tool: String,
    },
    Rollback {
        tool: String,
    },
    Uninstall {
        tool: String,
        #[arg(long, help = "同时清除工具用户数据目录 userdata/<id>")]
        purge_data: bool,
        #[arg(long, help = "同时清除工具开发仓库目录 repos/<id>")]
        purge_repo: bool,
    },
    Login {
        server: String,
    },
    Logout,
    Whoami,
    Mcp,
    Pack {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    Publish {
        #[arg(long)]
        server: Option<String>,
        #[arg(long)]
        github: bool,
        #[arg(long)]
        dry_run: bool,
    },
}
#[derive(Debug, Subcommand)]
pub enum InitCommand {
    Tool {
        #[arg(long, value_enum)]
        runtime: RuntimeArg,
        #[arg(long, value_enum)]
        mode: ModeArg,
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    Plugin {
        #[arg(long, value_enum)]
        extension: ExtensionArg,
        #[arg(default_value = ".")]
        path: PathBuf,
    },
}
#[derive(Debug, Subcommand)]
pub enum DevCommand {
    Validate {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    Link {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    Call {
        capability: String,
        #[arg(long, default_value = "{}")]
        input: String,
    },
    PluginTest {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
}
#[derive(Debug, Subcommand)]
pub enum CodegenCommand {
    Client {
        capability: String,
        #[arg(long, value_enum)]
        lang: LanguageArg,
        #[arg(long, default_value = ".")]
        output: PathBuf,
    },
    Provider {
        #[arg(long, value_enum)]
        lang: LanguageArg,
        #[arg(long, default_value = ".")]
        output: PathBuf,
    },
}
#[derive(Debug, Subcommand)]
pub enum PluginCommand {
    List {},
    Enable { id: String },
    Disable { id: String },
}
#[derive(Debug, Subcommand)]
pub enum StoreCommand {
    Gc,
    Verify,
    ClearCache,
}
#[derive(Debug, Subcommand)]
pub enum ToolCommand {
    UseRelease { tool: String },
    UseDev { tool: String },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RuntimeArg {
    Python,
    Exe,
    Node,
    Dcc,
}
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum LanguageArg {
    Python,
    Ts,
    Rust,
}
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ModeArg {
    Oneshot,
    Daemon,
    Attached,
}
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ExtensionArg {
    Transport,
    Runtime,
    Source,
    DataProvider,
    Middleware,
    Ui,
    Gateway,
}

pub fn home() -> PathBuf {
    if let Some(path) = std::env::var_os("HUB_HOME") {
        return PathBuf::from(path);
    }
    #[cfg(windows)]
    let base = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let base = std::env::var_os("HOME");
    base.map_or_else(|| PathBuf::from("."), PathBuf::from)
        .join(".hub")
}

/// 将 RPC 错误映射到可由操作系统进程退出码表示的唯一正整数。
#[must_use]
pub fn exit_code_for_error(error: &anyhow::Error) -> u8 {
    const RPC_CODES: [(i32, u8); 16] = [
        (-32700, 100),
        (-32600, 101),
        (-32601, 102),
        (-32602, 103),
        (-32603, 104),
        (-32001, 110),
        (-32002, 111),
        (-32003, 112),
        (-32004, 113),
        (-32005, 114),
        (-32006, 115),
        (-32007, 116),
        (-32008, 117),
        (-32009, 118),
        (-32010, 119),
        (-32011, 120),
    ];
    if error.downcast_ref::<ArgumentError>().is_some() {
        return 2;
    }
    for cause in error.chain() {
        let message = cause.to_string();
        if let Some((_, code)) = RPC_CODES.iter().find(|(rpc, _)| {
            message
                .split("HUB RPC ")
                .nth(1)
                .and_then(|value| value.split_whitespace().next())
                .and_then(|value| value.trim_end_matches(':').parse::<i32>().ok())
                == Some(*rpc)
        }) {
            return *code;
        }
    }
    1
}
fn action(as_json: bool, message: impl AsRef<str>, mut fields: serde_json::Value) -> Result<()> {
    if as_json {
        fields["ok"] = json!(true);
        fields["message"] = json!(message.as_ref());
        println!("{}", serde_json::to_string(&fields)?);
    } else {
        println!("{}", message.as_ref());
    }
    Ok(())
}
fn write_new(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> Result<()> {
    let path = path.as_ref();
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("创建 {} 失败（拒绝覆盖已有文件）", path.display()))?;
    file.write_all(contents.as_ref())?;
    Ok(())
}
fn preflight_new(root: &Path, names: &[&str]) -> Result<()> {
    for name in names {
        if root.join(name).symlink_metadata().is_ok() {
            bail!("拒绝覆盖 {}", root.join(name).display());
        }
    }
    Ok(())
}
fn manifest_path(path: &Path) -> PathBuf {
    if path.is_dir() {
        let plugin_manifest = path.join("hub.plugin.toml");
        if plugin_manifest.is_file() {
            plugin_manifest
        } else {
            path.join("hub.tool.toml")
        }
    } else {
        path.to_owned()
    }
}
fn validate(path: &Path) -> Result<String> {
    let file = manifest_path(path);
    if file.file_name().and_then(|x| x.to_str()) == Some("hub.plugin.toml") {
        let m = load_plugin_manifest(&file)?;
        Ok(format!("插件 {} {} 有效", m.plugin.id, m.plugin.version))
    } else {
        let m = load_tool_manifest(&file)?;
        validate_tool_schemas(&file, &m)?;
        Ok(format!("工具 {} {} 有效", m.tool.id, m.tool.version))
    }
}

fn validate_tool_schemas(file: &Path, manifest: &hub_protocol::ToolManifest) -> Result<()> {
    let root = file.parent().context("清单缺少目录")?.canonicalize()?;
    for (index, capability) in manifest.provides.iter().enumerate() {
        for (field, relative) in [("input", &capability.input), ("output", &capability.output)] {
            let location = format!("{} provides[{index}].{field} ({relative})", file.display());
            let path = root
                .join(relative)
                .canonicalize()
                .with_context(|| format!("{location}：Schema 不存在；请创建该文件或修正路径"))?;
            if !path.starts_with(&root) {
                bail!("{location}：Schema 越出工具目录；请使用包内相对路径");
            }
            let schema: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)
                .with_context(|| format!("{location}：请修正 JSON 语法"))?;
            if let Err(hub_protocol::SchemaValidationError::InvalidSchema(error)) =
                hub_protocol::validate_json(&schema, &serde_json::Value::Null)
            {
                bail!("{location}：无效 Schema：{error}；请修正 type/properties/required 等字段");
            }
        }
    }
    Ok(())
}

fn select_local_install_target(
    source_root: &Path,
    packages: &[hub_protocol::ToolManifest],
) -> Result<(String, String)> {
    let requested_manifest = if source_root.is_dir() {
        let manifest = source_root.join("hub.tool.toml");
        manifest.is_file().then_some(manifest)
    } else if source_root
        .file_name()
        .is_some_and(|name| name == "hub.tool.toml")
    {
        source_root.is_file().then_some(source_root.to_owned())
    } else {
        None
    };
    if let Some(path) = requested_manifest {
        let manifest = load_tool_manifest(path)?;
        return Ok((manifest.tool.id, manifest.tool.version));
    }
    if packages.len() == 1 {
        return Ok((
            packages[0].tool.id.clone(),
            packages[0].tool.version.clone(),
        ));
    }
    bail!(
        "本地来源必须指向含 hub.tool.toml 的工具目录/清单，或只包含一个工具包；发现 {} 个",
        packages.len()
    )
}

fn daemon_rpc(method: &str, params: &serde_json::Value) -> Result<serde_json::Value> {
    daemon_rpc_output(method, params, false)
}

fn daemon_rpc_output(
    method: &str,
    params: &serde_json::Value,
    as_json: bool,
) -> Result<serde_json::Value> {
    let endpoint_path = home().join("run").join("endpoint.json");
    let endpoint: serde_json::Value =
        serde_json::from_slice(&fs::read(&endpoint_path).with_context(|| {
            format!(
                "读取 HUB endpoint 失败：{}；请先运行 hub start",
                endpoint_path.display()
            )
        })?)?;
    let host = endpoint["host"]
        .as_str()
        .context("endpoint.json 缺少 host")?;
    let port = endpoint["port"]
        .as_u64()
        .context("endpoint.json 缺少 port")?;
    let token = endpoint["token"]
        .as_str()
        .context("endpoint.json 缺少 token")?;
    let socket = std::net::TcpStream::connect((host, u16::try_from(port)?))
        .context("连接 hubd 失败；请确认 hub start 已成功")?;
    socket.set_read_timeout(Some(Duration::from_secs(30)))?;
    socket.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(socket);
    let hello_params =
        json!({"token":token,"tool_id":"com.hub.cli","version":{"major":1,"minor":0}});
    let hello = rpc_round_trip(&mut reader, 1, "hub.hello", &hello_params, as_json)?;
    if hello["session_id"].as_str().is_none() {
        bail!("hubd 握手响应缺少 session_id");
    }
    rpc_round_trip(&mut reader, 2, method, params, as_json)
}

fn rpc_round_trip(
    reader: &mut BufReader<std::net::TcpStream>,
    id: i64,
    method: &str,
    params: &serde_json::Value,
    as_json: bool,
) -> Result<serde_json::Value> {
    // 通知不能无限续期；保留socket原有30秒无数据期限，并约束整个请求的总期限。
    let timeout = Duration::from_millis(
        params["timeout_ms"]
            .as_u64()
            .unwrap_or(30_000)
            .clamp(1, 300_000),
    );
    rpc_round_trip_timeout(reader, id, method, params, as_json, timeout)
}

fn rpc_round_trip_timeout(
    reader: &mut BufReader<std::net::TcpStream>,
    id: i64,
    method: &str,
    params: &serde_json::Value,
    as_json: bool,
    timeout: Duration,
) -> Result<serde_json::Value> {
    let deadline = Instant::now() + timeout;
    let request = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
    let mut frame = serde_json::to_vec(&request)?;
    if frame.len() > 8 * 1024 * 1024 {
        bail!("JSON-RPC request exceeds the configured frame limit");
    }
    frame.push(b'\n');
    reader.get_mut().write_all(&frame)?;
    reader.get_mut().flush()?;
    loop {
        let line = read_rpc_frame(reader, deadline)?;
        // 与原read_line保持一致：跨块拼齐后校验UTF-8，编码错误仍是InvalidData。
        let line = std::str::from_utf8(&line)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        let response: serde_json::Value = serde_json::from_str(line)
            .map_err(|error| anyhow::anyhow!("HUB RPC -32700: invalid response JSON: {error}"))?;
        rpc_deadline_remaining(deadline)?;
        if response["jsonrpc"] != "2.0" {
            bail!("HUB RPC -32600: invalid JSON-RPC response version");
        }
        if forward_rpc_feedback(
            &response,
            id,
            method,
            as_json,
            &mut std::io::stderr().lock(),
        )? {
            continue;
        }
        if response["id"] != id {
            bail!("HUB RPC -32600: hubd returned an unexpected JSON-RPC id");
        }
        if response.get("result").is_some() == response.get("error").is_some() {
            bail!("HUB RPC -32600: response must contain exactly one of result/error");
        }
        if let Some(error) = response.get("error") {
            if error["code"].as_i64().is_none() || error["message"].as_str().is_none() {
                bail!("HUB RPC -32600: invalid RPC error object");
            }
            bail!(
                "HUB RPC {}: {}",
                error["code"],
                error["message"].as_str().unwrap_or("request failed")
            );
        }
        rpc_deadline_remaining(deadline)?;
        return response
            .get("result")
            .cloned()
            .context("hubd response has no result");
    }
}

fn rpc_deadline_remaining(deadline: Instant) -> Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|remaining| !remaining.is_zero())
        .context("HUB RPC -32004: CLI request deadline exceeded")
}

fn read_rpc_frame(
    reader: &mut BufReader<std::net::TcpStream>,
    deadline: Instant,
) -> Result<Vec<u8>> {
    const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
    let original_timeout = reader.get_ref().read_timeout()?;
    let result = (|| {
        let mut frame = Vec::new();
        loop {
            let remaining = rpc_deadline_remaining(deadline)?;
            reader
                .get_mut()
                .set_read_timeout(Some(remaining.min(Duration::from_secs(30))))?;
            // fill_buf只在缓冲为空时做块读取，不能用read_line内部不受控的多次read。
            let read = reader.fill_buf();
            // 包含预先缓冲、迟到完整帧和EOF；都不能越过同一个总期限。
            rpc_deadline_remaining(deadline)?;
            let available = match read {
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                    ) =>
                {
                    // Windows的SO_RCVTIMEO可能在单调时钟期限前不足1ms返回；
                    // 保留原IO原因，但仍按本次明确设置的读期限返回typed timeout。
                    return Err(anyhow::Error::new(error)
                        .context("HUB RPC -32004: CLI socket read deadline exceeded"));
                }
                other => other?,
            };
            if available.is_empty() {
                if frame.is_empty() {
                    bail!("hubd closed the connection before responding");
                }
                return Ok(frame);
            }
            let newline = available.iter().position(|byte| *byte == b'\n');
            let take = newline.map_or(available.len(), |index| index + 1);
            if take > MAX_FRAME_BYTES - frame.len() {
                bail!("HUB RPC -32600: hubd response exceeds the configured frame limit");
            }
            frame.extend_from_slice(&available[..take]);
            reader.consume(take);
            if newline.is_some() {
                rpc_deadline_remaining(deadline)?;
                return Ok(frame);
            }
        }
    })();
    // events在订阅后无期限读取；所有成功/失败分支均还原原始socket状态。
    reader.get_mut().set_read_timeout(original_timeout)?;
    result
}

fn forward_rpc_feedback(
    message: &serde_json::Value,
    id: i64,
    request_method: &str,
    as_json: bool,
    output: &mut impl Write,
) -> Result<bool> {
    let Some(method) = message.get("method") else {
        return Ok(false);
    };
    // 只认当前调用的合法通知；带id/结果/错误或未知method不能绕过响应校验。
    if request_method != "hub.invoke"
        || message.get("id").is_some()
        || message.get("result").is_some()
        || message.get("error").is_some()
    {
        bail!("HUB RPC -32600: invalid invocation feedback envelope");
    }
    let (invocation, text) = match method.as_str() {
        Some(hub_protocol::method::PROGRESS) => {
            let params: hub_protocol::ProgressParams =
                serde_json::from_value(message["params"].clone())
                    .context("HUB RPC -32600: invalid progress notification")?;
            (params.invocation_id, params.message)
        }
        Some(hub_protocol::method::LOG) => {
            let params: hub_protocol::LogParams = serde_json::from_value(message["params"].clone())
                .context("HUB RPC -32600: invalid log notification")?;
            (
                params.invocation_id,
                Some(format!("[{}] {}", params.level, params.message)),
            )
        }
        _ => bail!("HUB RPC -32600: unexpected JSON-RPC notification method"),
    };
    if invocation != id.to_string() {
        bail!("HUB RPC -32600: feedback belongs to a different invocation");
    }
    if as_json {
        writeln!(output, "{}", serde_json::to_string(message)?)?;
    } else if let Some(text) = text {
        writeln!(output, "{text}")?;
    }
    Ok(true)
}

#[derive(Debug)]
struct ArgumentError(String);
impl std::fmt::Display for ArgumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ArgumentError {}
fn parse_json_input(input: &str) -> Result<serde_json::Value> {
    if let Some(path) = input.strip_prefix('@') {
        let content =
            fs::read_to_string(path).with_context(|| format!("读取 JSON 输入文件失败：{path}"))?;
        return serde_json::from_str(&content)
            .map_err(|error| ArgumentError(format!("输入文件不是合法 JSON：{error}")).into());
    }
    serde_json::from_str(input).map_err(|error| {
        ArgumentError(format!(
            "--input 必须是合法 JSON，或使用 @文件路径：{error}"
        ))
        .into()
    })
}

fn call_capability(capability: &str, input: &str, pretty: bool) -> Result<()> {
    let input = parse_json_input(input)?;
    start_daemon(false)?;
    let params = json!({"capability":capability,"input":input,"timeout_ms":300_000});
    let result = daemon_rpc_output("hub.invoke", &params, pretty)?;
    let output = result.get("output").cloned().unwrap_or(result);
    if pretty {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("{}", serde_json::to_string(&output)?);
    }
    Ok(())
}

fn dev_call_capability(capability: &str, input: &str) -> Result<()> {
    let input = parse_json_input(input)?;
    start_daemon(false)?;
    let params = json!({"capability":capability,"input":input,"timeout_ms":300_000});
    let started = Instant::now();
    let response = daemon_rpc_output("hub.invoke", &params, true)?;
    let elapsed_ms = started.elapsed().as_millis();
    let logs_directory = home().join("logs");
    let caller_logs = read_log_lines(&logs_directory.join("com.hub.cli.log"))?;
    let target_logs = find_target_log(capability, &logs_directory)
        .map_or_else(|| Ok(Vec::new()), |path| read_log_lines(&path))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "request":{"method":"hub.invoke","params":params},
            "response":response,
            "elapsed_ms":elapsed_ms,
            "caller_logs":caller_logs,
            "target_logs":target_logs
        }))?
    );
    Ok(())
}

fn find_target_log(capability: &str, directory: &Path) -> Option<PathBuf> {
    let mut matches = Vec::new();
    if let Ok(entries) = fs::read_dir(directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|extension| extension == "log") {
                if let Some(id) = path.file_stem().and_then(|name| name.to_str()) {
                    if capability.starts_with(&format!("{id}.")) {
                        matches.push((id.len(), path));
                    }
                }
            }
        }
    }
    matches.sort_by_key(|(length, _)| std::cmp::Reverse(*length));
    matches.into_iter().next().map(|(_, path)| path)
}

fn read_log_lines(path: &Path) -> Result<Vec<String>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    Ok(fs::read_to_string(path)?
        .lines()
        .map(str::to_owned)
        .collect())
}

fn describe_capability(capability: &str, pretty: bool) -> Result<()> {
    let params = json!({"capability":capability});
    let result = daemon_rpc("hub.catalog.describe", &params)?;
    if pretty {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        println!("{}", serde_json::to_string(&result)?);
    }
    Ok(())
}
/// 执行一个 CLI 命令。
///
/// # Errors
/// 参数语义错误、文件操作失败或后端功能未装配时返回可读错误。
pub fn run(cli: Cli) -> Result<()> {
    let as_json = cli.json;
    match cli.command {
        CommandKind::Init { command } => match command {
            InitCommand::Tool {
                runtime,
                mode,
                path,
            } => init_tool(&path, runtime, mode, as_json),
            InitCommand::Plugin { extension, path } => init_plugin(&path, extension, as_json),
        },
        CommandKind::Codegen { command } => codegen(command, as_json),
        CommandKind::Dev { command } => match command {
            DevCommand::Validate { path } => {
                let message = validate(&path)?;
                if as_json {
                    println!(
                        "{}",
                        serde_json::to_string(&json!({"valid":true,"message":message}))?
                    );
                } else {
                    println!("{message}");
                }
                Ok(())
            }
            DevCommand::Link { path } => dev_link(&path, as_json),
            DevCommand::Call { capability, input } => dev_call_capability(&capability, &input),
            DevCommand::PluginTest { path } => plugin_test(&path, as_json),
        },
        CommandKind::List {} => list_tools(as_json),
        CommandKind::Plugin { command } => plugin_command(command, as_json),
        CommandKind::Store { command } => match command {
            StoreCommand::Gc => store_gc(as_json),
            StoreCommand::Verify => store_verify(as_json),
            StoreCommand::ClearCache => store_clear_cache(as_json),
        },
        CommandKind::Tool { command } => tool_command(command, as_json),
        CommandKind::Status {} => status_command(as_json),
        CommandKind::Describe { capability } => describe_capability(&capability, as_json),
        CommandKind::Call { capability, input } => {
            call_capability(&capability, input.as_deref().unwrap_or("{}"), as_json)
        }
        CommandKind::Start => start_daemon_action(as_json),
        CommandKind::Stop => stop_daemon(as_json),
        CommandKind::Events { topic, once } => event_stream(&topic, as_json, once),
        CommandKind::Logs { tool } => show_logs(tool.as_deref(), as_json),
        CommandKind::Install { source } => install_local_source(&source, as_json),
        CommandKind::CatalogList { source } => catalog_cli::list(&source, as_json),
        CommandKind::CatalogInstall {
            source,
            tool,
            version,
        } => install_source_selection(&source, Some((&tool, &version)), as_json),
        CommandKind::Upgrade { tool } => upgrade_local(&tool, as_json),
        CommandKind::CheckUpdate { tool } => check_update(&tool, as_json),
        CommandKind::Rollback { tool } => rollback_local(&tool, as_json),
        CommandKind::Uninstall {
            tool,
            purge_data,
            purge_repo,
        } => uninstall_local(&tool, purge_data, purge_repo, as_json),
        CommandKind::Login { .. } | CommandKind::Logout | CommandKind::Whoami => {
            bail!("团队登录由 Plan 11 接入，目前未实现")
        }
        CommandKind::Mcp => bail!("MCP 网关由 Plan 13 接入，目前未实现"),
        CommandKind::Pack { .. } | CommandKind::Publish { .. } => {
            bail!("发布命令由 Plan 14 接入，目前未实现")
        }
    }
}

fn status_command(as_json: bool) -> Result<()> {
    let endpoint = home().join("run/endpoint.json");
    let catalog = if endpoint.is_file() {
        daemon_rpc("hub.catalog.list", &json!({})).ok()
    } else {
        None
    };
    let running = catalog.is_some();
    let capabilities = catalog
        .as_ref()
        .and_then(|value| value.get("items"))
        .cloned()
        .unwrap_or_else(|| json!([]));
    let management = if running {
        Some(daemon_rpc(hub_protocol::method::ADMIN_STATUS, &json!({}))?)
    } else {
        None
    };
    let plugins = if let Some(management) = &management {
        management["plugins"].clone()
    } else {
        registered_plugins_offline()?
    };
    if as_json {
        println!(
            "{}",
            serde_json::to_string(
                &json!({"running":running,"capabilities":capabilities,"plugins":plugins,"connected_tools":management.as_ref().and_then(|m|m.get("connected_tools")).cloned().unwrap_or_else(||json!([])),"configuration":management})
            )?
        );
    } else {
        println!("HUB {}", if running { "运行中" } else { "未启动" });
        println!("在线能力：{}", capabilities.as_array().map_or(0, Vec::len));
        println!("已登记插件：{}", plugins.as_array().map_or(0, Vec::len));
    }
    Ok(())
}

fn start_daemon_action(as_json: bool) -> Result<()> {
    start_daemon(false)?;
    action(as_json, "hubd 已启动", json!({"running":true}))
}

fn install_local_source(source_path: &str, as_json: bool) -> Result<()> {
    install_source_selection(source_path, None, as_json)
}

fn install_source_selection(
    source_path: &str,
    selection: Option<(&str, &str)>,
    as_json: bool,
) -> Result<()> {
    let source_root = PathBuf::from(source_path);
    let home = home();
    let _lock = hub_cas::ProcessLock::acquire(home.join("install.lock"))?;
    let cas = hub_cas::CasStore::open(home.join("store"))?;
    let _cas_lease = cas.protect()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let provider = open_provider(&home)?;
    recover_install_operations(&home, &provider, &runtime)?;
    let operation_id = uuid::Uuid::new_v4().to_string();
    let releases = hub_plugins::tool_layout::releases_root(&home);
    let staging = releases.join(format!(".install-{operation_id}"));
    let source = if selection.is_some() {
        catalog_cli::source_at(source_path, &home, &staging)?
    } else {
        configured_source_at(source_path, &home, &staging)?
    };
    let packages = runtime
        .block_on(hub_core::Source::list(&*source))
        .map_err(anyhow::Error::msg)?;
    if selection.is_some() {
        hub_plugins::catalog::summarize_catalog(packages.clone()).map_err(anyhow::Error::msg)?;
    }
    let selected = if let Some((tool, version)) = selection {
        if !packages
            .iter()
            .any(|manifest| manifest.tool.id == tool && manifest.tool.version == version)
        {
            bail!("目录所选工具版本已不在当前来源中");
        }
        (tool.to_owned(), version.to_owned())
    } else if source_path.starts_with("https://github.com/")
        || source_path.starts_with("https://api.github.com/repos/")
    {
        if packages.len() != 1 {
            bail!("GitHub 来源必须在归档根目录提供唯一的 hub.tool.toml");
        }
        (
            packages[0].tool.id.clone(),
            packages[0].tool.version.clone(),
        )
    } else {
        select_local_install_target(&source_root, &packages)?
    };
    let root_manifest = packages
        .iter()
        .find(|manifest| manifest.tool.id == selected.0 && manifest.tool.version == selected.1)
        .ok_or_else(|| anyhow::anyhow!("所选来源清单不存在"))?;
    let mut plan = hub_plugins::dependency::resolve_dependencies(root_manifest, &packages)
        .map_err(anyhow::Error::msg)?;
    plan.push(root_manifest.clone());
    validate_current_dependencies(&home, &provider, &runtime, &plan)?;
    let planned = plan
        .iter()
        .map(|manifest| PlannedInstall {
            tool_id: manifest.tool.id.clone(),
            version: manifest.tool.version.clone(),
            existed_before: releases
                .join(&manifest.tool.id)
                .join(&manifest.tool.version)
                .is_dir(),
        })
        .collect::<Vec<_>>();
    if planned.last().is_some_and(|item| item.existed_before) {
        bail!("所选工具版本已安装");
    }
    let previous = runtime
        .block_on(provider.current_version(&selected.0))
        .map_err(anyhow::Error::msg)?;
    let operation = InstallOperation {
        operation_id,
        kind: "install".into(),
        tool_id: selected.0.clone(),
        version: Some(selected.1.clone()),
        previous_version: previous.clone(),
        planned: planned.clone(),
        staged_path: Some(staging.to_string_lossy().into_owned()),
        state: "prepared".into(),
    };
    runtime
        .block_on(provider.begin_install_operation(&operation))
        .map_err(anyhow::Error::msg)?;
    let installed = runtime
        .block_on(hub_core::Source::install(
            &*source,
            &selected.0,
            Some(&selected.1),
        ))
        .map_err(|error| {
            let _ = recover_one_install_operation(&home, &provider, &runtime, &operation);
            anyhow::anyhow!(error)
        })?;

    finish_install_operation(&home, &provider, &runtime, operation, &installed)?;
    action(
        as_json,
        format!("已安装 {} {}", installed.tool.id, installed.tool.version),
        json!({"id":installed.tool.id,"version":installed.tool.version}),
    )?;
    Ok(())
}

fn finish_install_operation(
    home: &Path,
    provider: &SqliteDataProvider,
    runtime: &tokio::runtime::Runtime,
    operation: InstallOperation,
    installed: &hub_protocol::ToolManifest,
) -> Result<()> {
    if let Err(error) = publish_install_plan(home, &operation) {
        recover_one_install_operation(home, provider, runtime, &operation)?;
        return Err(error);
    }
    if let Err(error) = runtime.block_on(provider.commit_install_operation(
        &operation.operation_id,
        &operation.planned,
        &installed.tool.id,
        &installed.tool.version,
        operation.previous_version.as_deref(),
    )) {
        recover_one_install_operation(home, provider, runtime, &operation)?;
        bail!("安装登记提交失败，已回退本次新版本：{error}");
    }
    let planned_items = operation.planned.clone();
    recover_one_install_operation(
        home,
        provider,
        runtime,
        &InstallOperation {
            state: "committed".into(),
            ..operation
        },
    )?;
    for item in &planned_items {
        let current_ver = runtime
            .block_on(provider.current_version(&item.tool_id))
            .ok()
            .flatten()
            .unwrap_or_else(|| item.version.clone());
        let _ =
            hub_plugins::tool_layout::sync_release_current_link(home, &item.tool_id, &current_ver);
        let _ = hub_plugins::tool_layout::ensure_tool_mode_dirs(
            home,
            &item.tool_id,
            hub_plugins::tool_layout::RunSource::Release,
        );
        let _ = hub_plugins::tool_layout::sync_tool_shim(home, &item.tool_id);
    }
    let _ = hub_plugins::tool_layout::sync_builtin_skills(home);
    Ok(())
}

fn publish_install_plan(home: &Path, operation: &InstallOperation) -> Result<()> {
    let staging = Path::new(
        operation
            .staged_path
            .as_deref()
            .context("缺少安装暂存目录")?,
    );
    let releases = hub_plugins::tool_layout::releases_root(home);
    for item in &operation.planned {
        if item.existed_before {
            continue;
        }
        let target = releases.join(&item.tool_id).join(&item.version);
        fs::create_dir_all(target.parent().context("缺少版本父目录")?)?;
        fs::rename(staging.join(&item.tool_id).join(&item.version), target)?;
        #[cfg(feature = "test-hooks")]
        hub_cas::test_checkpoint("install-published");
    }
    Ok(())
}

fn validate_current_dependencies(
    home: &Path,
    provider: &SqliteDataProvider,
    runtime: &tokio::runtime::Runtime,
    plan: &[hub_protocol::ToolManifest],
) -> Result<()> {
    let current = runtime
        .block_on(provider.current_versions())
        .map_err(anyhow::Error::msg)?;
    let releases = hub_plugins::tool_layout::releases_root(home);
    let mut manifests = plan.to_vec();
    for (id, version) in current {
        if !plan.iter().any(|item| item.tool.id == id) {
            manifests.push(hub_protocol::load_tool_manifest(
                releases.join(id).join(version).join("hub.tool.toml"),
            )?);
        }
    }
    for manifest in &manifests {
        hub_plugins::dependency::resolve_dependencies(manifest, &manifests)
            .map_err(anyhow::Error::msg)?;
    }
    Ok(())
}

fn open_provider(home: &Path) -> Result<SqliteDataProvider> {
    hub_plugins::tool_layout::migrate_legacy_home_if_needed(home);
    let data = home.join("data");
    fs::create_dir_all(&data)?;
    SqliteDataProvider::open(data.join("hub.sqlite3")).map_err(anyhow::Error::msg)
}

/// 在操作锁保护下恢复未完成的工具安装事务。
///
/// # Errors
/// 数据库损坏或事务对应的文件系统修复失败时返回错误。
pub fn recover_install_operations(
    home: &Path,
    provider: &SqliteDataProvider,
    runtime: &tokio::runtime::Runtime,
) -> Result<()> {
    runtime.block_on(recover_install_operations_async(home, provider))
}

/// 异步恢复 `SQLite` 中未完成的安装/卸载事务。
///
/// # Errors
/// 数据库损坏或事务对应的文件系统修复失败时返回错误。
pub async fn recover_install_operations_async(
    home: &Path,
    provider: &SqliteDataProvider,
) -> Result<()> {
    let cas = hub_cas::CasStore::open(home.join("store"))?;
    let _cas_lease = cas.protect()?;
    let pending = provider
        .pending_install_operations()
        .await
        .map_err(anyhow::Error::msg)?;
    for operation in pending {
        recover_one_install_operation_async(home, provider, &operation).await?;
    }
    Ok(())
}

fn recover_one_install_operation(
    home: &Path,
    provider: &SqliteDataProvider,
    runtime: &tokio::runtime::Runtime,
    operation: &InstallOperation,
) -> Result<()> {
    runtime.block_on(recover_one_install_operation_async(
        home, provider, operation,
    ))
}

fn validate_journal_operation(tools: &Path, operation: &InstallOperation) -> Result<()> {
    if !valid_component(&operation.tool_id) {
        bail!("journal 工具 ID 不安全");
    }
    if !valid_component(&operation.operation_id)
        || !matches!(
            operation.kind.as_str(),
            "install" | "upgrade" | "rollback" | "uninstall"
        )
        || !matches!(operation.state.as_str(), "prepared" | "committed")
        || operation
            .planned
            .iter()
            .any(|item| !valid_component(&item.tool_id) || !valid_component(&item.version))
    {
        bail!("journal 操作或版本路径不安全");
    }
    if let Some(staged) = operation.staged_path.as_deref() {
        let path = Path::new(staged);
        let valid = if operation.kind == "uninstall" {
            path.parent() == Some(tools)
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(".uninstall-"))
        } else {
            matches!(operation.kind.as_str(), "install" | "upgrade")
                && path == tools.join(format!(".install-{}", operation.operation_id))
        };
        if !valid {
            bail!("journal 暂存目录不属于该操作");
        }
    } else if operation.kind == "uninstall" {
        bail!("journal 卸载缺少暂存目录");
    }
    Ok(())
}

async fn recover_one_install_operation_async(
    home: &Path,
    provider: &SqliteDataProvider,
    operation: &InstallOperation,
) -> Result<()> {
    let tools = hub_plugins::tool_layout::releases_root(home);
    validate_journal_operation(&tools, operation)?;
    if operation.state == "prepared" {
        if operation.kind == "uninstall" {
            if let Some(staged) = operation.staged_path.as_deref() {
                let staged = PathBuf::from(staged);
                let target = tools.join(&operation.tool_id);
                if staged.exists() == target.exists() {
                    bail!("卸载恢复目录状态冲突，保留 journal 待修复");
                }
                if staged.parent() == Some(tools.as_path())
                    && staged
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with(".uninstall-"))
                    && staged.exists()
                    && !target.exists()
                {
                    fs::rename(staged, target)?;
                }
            }
        } else {
            for item in &operation.planned {
                if !item.existed_before
                    && valid_component(&item.tool_id)
                    && valid_component(&item.version)
                {
                    let path = tools.join(&item.tool_id).join(&item.version);
                    if path.starts_with(&tools) && path.exists() {
                        fs::remove_dir_all(path)?;
                    }
                }
            }
        }
    } else if operation.kind == "uninstall" {
        if let Some(staged) = operation.staged_path.as_deref() {
            let staged = PathBuf::from(staged);
            if staged.parent() == Some(tools.as_path())
                && staged
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(".uninstall-"))
                && staged.exists()
            {
                #[cfg(feature = "test-hooks")]
                hub_cas::test_checkpoint("uninstall-committed");
                let _ =
                    hub_plugins::tool_layout::remove_directory_junction(&staged.join("current"));
                fs::remove_dir_all(staged)?;
                #[cfg(feature = "test-hooks")]
                hub_cas::test_checkpoint("uninstall-cleaned");
            }
        }
    }
    if matches!(operation.kind.as_str(), "install" | "upgrade") {
        if let Some(staged) = operation.staged_path.as_deref() {
            let expected = tools.join(format!(".install-{}", operation.operation_id));
            if !valid_component(&operation.operation_id) || Path::new(staged) != expected {
                bail!("journal 安装暂存目录不属于该操作");
            }
            if expected.exists() {
                fs::remove_dir_all(expected)?;
            }
        }
    }
    provider
        .complete_install_operation(&operation.operation_id)
        .await
        .map_err(anyhow::Error::msg)
}

fn valid_component(value: &str) -> bool {
    if value.contains(':') {
        return false;
    }
    !value.is_empty() && !value.contains(['/', '\\']) && value != "." && value != ".."
}

fn configured_local_source() -> Result<String> {
    std::env::var_os("HUB_SOURCE")
        .and_then(|source| source.into_string().ok())
        .ok_or_else(|| anyhow::anyhow!("升级需要设置 HUB_SOURCE 指向本地工具来源"))
}

#[cfg(test)]
fn configured_source(source: &str, home: &Path) -> Result<Box<dyn hub_core::Source>> {
    configured_source_at(source, home, &hub_plugins::tool_layout::releases_root(home))
}

fn configured_source_at(
    source: &str,
    home: &Path,
    tools: &Path,
) -> Result<Box<dyn hub_core::Source>> {
    let policy = signature_policy(home)?;
    let limits = hub_cas::transfer::TransferLimits {
        max_archive_bytes: config::DaemonConfig::load(home)?.source_archive_max_bytes,
        ..Default::default()
    };
    if source.starts_with("https://github.com/")
        || source.starts_with("https://api.github.com/repos/")
    {
        let (repository, reference) = source
            .split_once('#')
            .map_or((source, None), |(repo, reference)| (repo, Some(reference)));
        if reference.is_some_and(str::is_empty) {
            bail!("GitHub ref 不能为空");
        }
        let api_base = std::env::var("HUB_GITHUB_API_BASE")
            .unwrap_or_else(|_| "https://api.github.com".to_owned());
        let auth_mode = match std::env::var("HUB_GITHUB_AUTH_MODE").as_deref() {
            Err(std::env::VarError::NotPresent) | Ok("auto") => {
                hub_plugins::source_github::GithubAuthMode::Auto
            }
            Ok("anonymous") => hub_plugins::source_github::GithubAuthMode::Anonymous,
            _ => bail!("HUB_GITHUB_AUTH_MODE 只能是auto或anonymous"),
        };
        let github = hub_plugins::source_github::GithubSource::new_with_api_base_and_auth_mode(
            repository,
            reference,
            &api_base,
            tools.to_owned(),
            home.join("store"),
            policy,
            auth_mode,
        )
        .map_err(anyhow::Error::msg)?;
        return Ok(Box::new(github.with_archive_limits(limits)));
    }
    let local = hub_plugins::source_local::LocalDirectorySource::open_with_signature_policy(
        PathBuf::from(source),
        tools.to_owned(),
        home.join("store"),
        policy,
    )
    .map_err(anyhow::Error::msg)?;
    Ok(Box::new(local.with_archive_limits(limits)))
}

fn signature_policy(home: &Path) -> Result<hub_cas::SignaturePolicy> {
    let path = home.join("trusted-keys.json");
    if !path.is_file() {
        return Ok(hub_cas::SignaturePolicy::default());
    }
    serde_json::from_slice(&fs::read(&path)?)
        .with_context(|| format!("解析 Ed25519 信任配置失败：{}", path.display()))
}

fn check_update(tool_id: &str, as_json: bool) -> Result<()> {
    if tool_id.is_empty()
        || tool_id.len() > 200
        || tool_id.starts_with('-')
        || tool_id.contains("..")
        || !tool_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        bail!("工具ID无效");
    }
    let home = home();
    // 与安装/GC互斥并保护CAS；仅list，不恢复journal、不安装、不改current。
    let _lock = hub_cas::ProcessLock::acquire(home.join("install.lock"))?;
    let cas = hub_cas::CasStore::open(home.join("store"))?;
    let _cas_lease = cas.protect()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let provider = open_provider(&home)?;
    let version = runtime
        .block_on(provider.current_version(tool_id))
        .map_err(anyhow::Error::msg)?
        .ok_or_else(|| anyhow::anyhow!("工具未安装"))?;
    let source = configured_source_at(
        &configured_local_source()?,
        &home,
        &hub_plugins::tool_layout::releases_root(&home),
    )?;
    let result = runtime
        .block_on(hub_plugins::source_discovery::discover_version(
            &*source, tool_id, &version,
        ))
        .map_err(anyhow::Error::msg)?;
    if as_json {
        // 此查询JSON是严格的VersionDiscovery合同，不添加通用action的ok/message字段。
        println!("{}", serde_json::to_string(&result)?);
        Ok(())
    } else {
        action(
            false,
            "已检查选定来源清单（未安装或切换版本）",
            serde_json::to_value(result)?,
        )
    }
}

fn upgrade_local(tool_id: &str, as_json: bool) -> Result<()> {
    let home = home();
    let _lock = hub_cas::ProcessLock::acquire(home.join("install.lock"))?;
    let cas = hub_cas::CasStore::open(home.join("store"))?;
    let _cas_lease = cas.protect()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let provider = open_provider(&home)?;
    recover_install_operations(&home, &provider, &runtime)?;
    let operation_id = uuid::Uuid::new_v4().to_string();
    let releases = hub_plugins::tool_layout::releases_root(&home);
    let staging = releases.join(format!(".install-{operation_id}"));
    let source = configured_source_at(&configured_local_source()?, &home, &staging)?;
    let available = runtime
        .block_on(hub_core::Source::list(&*source))
        .map_err(anyhow::Error::msg)?;
    let mut versions = available
        .iter()
        .filter(|manifest| manifest.tool.id == tool_id)
        .cloned()
        .collect::<Vec<_>>();
    versions.sort_by(|left, right| {
        semver::Version::parse(&right.tool.version)
            .unwrap()
            .cmp(&semver::Version::parse(&left.tool.version).unwrap())
    });
    let latest = versions
        .first()
        .ok_or_else(|| anyhow::anyhow!("本地来源未找到工具 {tool_id}"))?;
    let latest_version = semver::Version::parse(&latest.tool.version)
        .with_context(|| format!("来源版本不是有效 SemVer：{}", latest.tool.version))?;
    if let Some(current) = runtime
        .block_on(provider.current_version(tool_id))
        .map_err(anyhow::Error::msg)?
    {
        let current_version = semver::Version::parse(&current)
            .with_context(|| format!("已安装版本不是有效 SemVer：{current}"))?;
        if latest_version <= current_version {
            action(
                as_json,
                format!("{tool_id} 已是最新版本 {current}"),
                json!({"id":tool_id,"version":current,"changed":false}),
            )?;
            return Ok(());
        }
    }
    let mut plan = hub_plugins::dependency::resolve_dependencies(latest, &available)
        .map_err(anyhow::Error::msg)?;
    plan.push(latest.clone());
    validate_current_dependencies(&home, &provider, &runtime, &plan)?;
    let planned = plan
        .iter()
        .map(|manifest| PlannedInstall {
            tool_id: manifest.tool.id.clone(),
            version: manifest.tool.version.clone(),
            existed_before: releases
                .join(&manifest.tool.id)
                .join(&manifest.tool.version)
                .is_dir(),
        })
        .collect::<Vec<_>>();
    let operation = InstallOperation {
        operation_id,
        kind: "upgrade".into(),
        tool_id: tool_id.into(),
        version: Some(latest.tool.version.clone()),
        previous_version: runtime
            .block_on(provider.current_version(tool_id))
            .map_err(anyhow::Error::msg)?,
        planned: planned.clone(),
        staged_path: Some(staging.to_string_lossy().into_owned()),
        state: "prepared".into(),
    };
    runtime
        .block_on(provider.begin_install_operation(&operation))
        .map_err(anyhow::Error::msg)?;
    let installed = runtime
        .block_on(hub_core::Source::install(
            &*source,
            tool_id,
            Some(&latest.tool.version),
        ))
        .map_err(|error| {
            let _ = recover_one_install_operation(&home, &provider, &runtime, &operation);
            anyhow::anyhow!(error)
        })?;
    finish_install_operation(&home, &provider, &runtime, operation, &installed)?;
    action(
        as_json,
        format!("已升级 {} 到 {}", installed.tool.id, installed.tool.version),
        json!({"id":installed.tool.id,"version":installed.tool.version}),
    )?;
    Ok(())
}

fn rollback_local(tool_id: &str, as_json: bool) -> Result<()> {
    let home = home();
    let _lock = hub_cas::ProcessLock::acquire(home.join("install.lock"))?;
    let cas = hub_cas::CasStore::open(home.join("store"))?;
    let _cas_lease = cas.protect()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let provider = open_provider(&home)?;
    recover_install_operations(&home, &provider, &runtime)?;
    let current = runtime
        .block_on(provider.current_version(tool_id))
        .map_err(anyhow::Error::msg)?;
    let previous = runtime
        .block_on(provider.rollback_target(tool_id))
        .map_err(anyhow::Error::msg)?
        .ok_or_else(|| anyhow::anyhow!("工具 {tool_id} 没有可回滚版本"))?;
    let releases = hub_plugins::tool_layout::releases_root(&home);
    if !releases.join(tool_id).join(&previous).is_dir() {
        bail!("回滚目标版本 {previous} 的工具目录不存在");
    }
    let available = runtime
        .block_on(provider.directory_query())
        .map_err(anyhow::Error::msg)?
        .into_iter()
        .map(|item| {
            hub_protocol::load_tool_manifest(
                releases
                    .join(item.tool_id)
                    .join(item.version)
                    .join("hub.tool.toml"),
            )
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let root = available
        .iter()
        .find(|item| item.tool.id == tool_id && item.tool.version == previous)
        .context("回滚目标清单不存在")?;
    let mut plan = hub_plugins::dependency::resolve_dependencies(root, &available)
        .map_err(anyhow::Error::msg)?;
    plan.push(root.clone());
    validate_current_dependencies(&home, &provider, &runtime, &plan)?;
    let operation = InstallOperation {
        operation_id: uuid::Uuid::new_v4().to_string(),
        kind: "rollback".into(),
        tool_id: tool_id.into(),
        version: Some(previous.clone()),
        previous_version: current.clone(),
        planned: plan
            .iter()
            .map(|item| PlannedInstall {
                tool_id: item.tool.id.clone(),
                version: item.tool.version.clone(),
                existed_before: true,
            })
            .collect(),
        staged_path: None,
        state: "prepared".into(),
    };
    runtime
        .block_on(provider.begin_install_operation(&operation))
        .map_err(anyhow::Error::msg)?;
    runtime
        .block_on(provider.commit_rollback_operation(
            &operation.operation_id,
            tool_id,
            &previous,
            current.as_deref(),
        ))
        .map_err(anyhow::Error::msg)?;
    runtime
        .block_on(provider.complete_install_operation(&operation.operation_id))
        .map_err(anyhow::Error::msg)?;
    let _ = hub_plugins::tool_layout::sync_release_current_link(&home, tool_id, &previous);
    let _ = hub_plugins::tool_layout::sync_tool_shim(&home, tool_id);
    action(
        as_json,
        format!("已回滚 {tool_id} 到 {previous}"),
        json!({"id":tool_id,"version":previous}),
    )?;
    Ok(())
}

fn ensure_no_reverse_dependents(
    tools_root: &Path,
    tool_id: &str,
    current_versions: &std::collections::HashMap<String, String>,
) -> Result<()> {
    for (id, version) in current_versions {
        if id == tool_id {
            continue;
        }
        let manifest = hub_protocol::load_tool_manifest(
            tools_root.join(id).join(version).join("hub.tool.toml"),
        )?;
        if manifest
            .dependencies
            .tools
            .iter()
            .any(|dependency| dependency == tool_id)
            || manifest.requires.iter().any(|requirement| {
                !requirement.optional
                    && requirement
                        .capability
                        .rsplit_once('.')
                        .is_some_and(|(provider, _)| provider == tool_id)
            })
        {
            bail!("工具 {tool_id} 仍被 {id} 依赖，不能卸载");
        }
    }
    Ok(())
}

fn post_uninstall_cleanup(home: &Path, tool_id: &str, purge_data: bool, purge_repo: bool) {
    // 常规卸载自动清理该工具缓存，但默认保留 userdata/<id> 与 repos/<id>（除非显式指定清除参数）。
    let _ = fs::remove_dir_all(hub_plugins::tool_layout::tool_cache_root(home, tool_id));
    if purge_data {
        let _ = fs::remove_dir_all(hub_plugins::tool_layout::tool_userdata_root(home, tool_id));
    }
    if purge_repo {
        let _ = fs::remove_dir_all(hub_plugins::tool_layout::repo_dir(home, tool_id));
    }
    let repo_exists = hub_plugins::tool_layout::repo_dir(home, tool_id)
        .join("hub.tool.toml")
        .is_file();
    if !repo_exists {
        let _ = fs::remove_file(hub_plugins::tool_layout::shim_path(home, tool_id));
    }
}

fn uninstall_local(tool_id: &str, purge_data: bool, purge_repo: bool, as_json: bool) -> Result<()> {
    if !valid_component(tool_id) {
        bail!("工具 ID 不可用于本地路径");
    }
    let id_path = Path::new(tool_id);
    if id_path.is_absolute()
        || id_path
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
        || tool_id.contains('\\')
    {
        bail!("工具 ID 不可用于本地路径");
    }
    let home = home();
    let _lock = hub_cas::ProcessLock::acquire(home.join("install.lock"))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let provider = open_provider(&home)?;
    let cas = hub_cas::CasStore::open(home.join("store"))?;
    let _cas_lease = cas.protect()?;
    recover_install_operations(&home, &provider, &runtime)?;
    let tools_root = hub_plugins::tool_layout::releases_root(&home);
    let tool_path = tools_root.join(tool_id);
    if !tool_path.exists() {
        bail!("工具 {tool_id} 未安装");
    }
    let current_versions = runtime
        .block_on(provider.current_versions())
        .map_err(anyhow::Error::msg)?;
    ensure_no_reverse_dependents(&tools_root, tool_id, &current_versions)?;
    let staged = tools_root.join(format!(".uninstall-{}", uuid::Uuid::new_v4()));
    let operation = InstallOperation {
        operation_id: uuid::Uuid::new_v4().to_string(),
        kind: "uninstall".into(),
        tool_id: tool_id.into(),
        version: None,
        previous_version: runtime
            .block_on(provider.current_version(tool_id))
            .map_err(anyhow::Error::msg)?,
        planned: Vec::new(),
        staged_path: Some(staged.to_string_lossy().into_owned()),
        state: "prepared".into(),
    };
    runtime
        .block_on(provider.begin_install_operation(&operation))
        .map_err(anyhow::Error::msg)?;
    fs::rename(&tool_path, &staged)?;
    #[cfg(feature = "test-hooks")]
    hub_cas::test_checkpoint("uninstall-staged");
    if let Err(error) =
        runtime.block_on(provider.commit_uninstall_operation(&operation.operation_id, tool_id))
    {
        recover_one_install_operation(&home, &provider, &runtime, &operation)
            .with_context(|| format!("删除安装记录失败：{error}；目录恢复失败，保留 journal"))?;
        bail!("删除安装记录失败，已恢复目录：{error}");
    }
    recover_one_install_operation(
        &home,
        &provider,
        &runtime,
        &InstallOperation {
            state: "committed".into(),
            ..operation
        },
    )?;
    post_uninstall_cleanup(&home, tool_id, purge_data, purge_repo);
    action(as_json, format!("已卸载 {tool_id}"), json!({"id":tool_id}))?;
    Ok(())
}

fn store_gc(as_json: bool) -> Result<()> {
    let home = home();
    let _lock = hub_cas::ProcessLock::acquire(home.join("install.lock"))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let provider = open_provider(&home)?;
    recover_install_operations(&home, &provider, &runtime)?;
    let cas = hub_cas::CasStore::open(home.join("store")).map_err(anyhow::Error::msg)?;
    let removed = cas
        .collect_garbage_from_installations(hub_plugins::tool_layout::releases_root(&home))
        .map_err(anyhow::Error::msg)?;
    action(
        as_json,
        format!("已回收 {removed} 个未引用对象"),
        json!({"removed":removed}),
    )?;
    Ok(())
}

fn store_clear_cache(as_json: bool) -> Result<()> {
    let home = home();
    let (removed_files, freed_bytes) =
        hub_plugins::tool_layout::clear_cache(&home).context("清理统一缓存目录失败")?;
    action(
        as_json,
        format!("已清理缓存文件 {removed_files} 个（释放 {freed_bytes} B）"),
        json!({"removedFiles":removed_files,"freedBytes":freed_bytes}),
    )
}

fn tool_command(command: ToolCommand, as_json: bool) -> Result<()> {
    let (tool_id, target) = match command {
        ToolCommand::UseRelease { tool } => (tool, hub_plugins::tool_layout::RunSource::Release),
        ToolCommand::UseDev { tool } => (tool, hub_plugins::tool_layout::RunSource::Dev),
    };
    if !valid_component(&tool_id) {
        bail!("工具 ID 不合法");
    }
    let home = home();
    let provider = open_provider(&home)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    match target {
        hub_plugins::tool_layout::RunSource::Release => {
            let current = runtime
                .block_on(provider.current_version(&tool_id))
                .map_err(anyhow::Error::msg)?
                .ok_or_else(|| anyhow::anyhow!("工具 {tool_id} 尚无已发布版本"))?;
            let _ = hub_plugins::tool_layout::sync_release_current_link(&home, &tool_id, &current);
        }
        hub_plugins::tool_layout::RunSource::Dev => {
            let repo = hub_plugins::tool_layout::repo_dir(&home, &tool_id);
            if !repo.join("hub.tool.toml").is_file() {
                bail!("工具 {tool_id} 在 repos/{tool_id} 下不存在开发仓库");
            }
        }
    }
    let _ = hub_plugins::tool_layout::ensure_tool_mode_dirs(&home, &tool_id, target);
    let _ = hub_plugins::tool_layout::sync_tool_shim(&home, &tool_id);
    runtime
        .block_on(provider.set_tool_run_source(&tool_id, target))
        .map_err(anyhow::Error::msg)?;
    action(
        as_json,
        format!("已将 {tool_id} 切换至 {} 运行态", target.as_str()),
        json!({"id":tool_id,"runSource":target.as_str()}),
    )
}

fn store_verify(as_json: bool) -> Result<()> {
    let cas = hub_cas::CasStore::open(home().join("store")).map_err(anyhow::Error::msg)?;
    let checked = cas.verify_all().map_err(anyhow::Error::msg)?;
    action(
        as_json,
        format!("已验证 {checked} 个对象"),
        json!({"checked":checked}),
    )?;
    Ok(())
}
#[allow(clippy::too_many_lines)]
fn init_tool(path: &Path, runtime: RuntimeArg, mode: ModeArg, as_json: bool) -> Result<()> {
    if runtime == RuntimeArg::Dcc {
        bail!(
            "宿主专用 DCC runtime 不在当前范围；请使用 python、node 或 exe runtime 配合 attached 模式"
        );
    }
    fs::create_dir_all(path)?;
    preflight_new(
        path,
        &[
            "hub.tool.toml",
            "icon.svg",
            "schemas/ping.input.json",
            "schemas/ping.output.json",
        ],
    )?;
    match runtime {
        RuntimeArg::Python => preflight_new(path, &["main.py", "pyproject.toml"])?,
        RuntimeArg::Node => preflight_new(path, &["main.js", "package.json"])?,
        RuntimeArg::Exe => preflight_new(path, &["Cargo.toml", "src/main.rs", "README.md"])?,
        RuntimeArg::Dcc => unreachable!(),
    }
    let file = path.join("hub.tool.toml");
    if file.exists() {
        bail!("{} 已存在，拒绝覆盖", file.display());
    }
    let folder = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("tool")
        .to_ascii_lowercase()
        .replace([' ', '_'], "-");
    let slug = folder
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect::<String>();
    let slug = if slug.is_empty() {
        "tool".to_owned()
    } else {
        slug
    };
    let id = format!("com.example.{slug}");
    let (kind, entry) = match runtime {
        RuntimeArg::Python => ("python", "main.py"),
        RuntimeArg::Exe => ("exe", "target/release/tool"),
        RuntimeArg::Node => ("node", "main.js"),
        RuntimeArg::Dcc => unreachable!("DCC runtime rejected above"),
    };
    let mode = match mode {
        ModeArg::Oneshot => "oneshot",
        ModeArg::Daemon => "daemon",
        ModeArg::Attached => "attached",
    };
    let python = if matches!(runtime, RuntimeArg::Python) {
        "python = \">=3.7\"\n"
    } else {
        ""
    };
    let host = "";
    let initial = slug.chars().next().unwrap_or('T').to_ascii_uppercase();
    let default_icon = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\" fill=\"none\">\n  <rect width=\"64\" height=\"64\" rx=\"16\" fill=\"#2563EB\"/>\n  <rect x=\"6\" y=\"6\" width=\"52\" height=\"52\" rx=\"12\" stroke=\"#93C5FD\" stroke-opacity=\"0.35\" stroke-width=\"2\"/>\n  <text x=\"32\" y=\"41\" text-anchor=\"middle\" fill=\"#FFFFFF\" font-family=\"system-ui, -apple-system, sans-serif\" font-size=\"28\" font-weight=\"700\">{initial}</text>\n</svg>\n"
    );
    write_new(path.join("icon.svg"), default_icon)?;
    let contents = format!(
        "[tool]\nid = \"{id}\"\nname = \"{folder}\"\nversion = \"0.1.0\"\ndescription = \"Generated HUB tool\"\nplatforms = [\"windows\", \"macos\"]\nicon = \"icon.svg\"\n\n[runtime]\nkind = \"{kind}\"\nentry = \"{entry}\"\nmode = \"{mode}\"\n{python}{host}\n[[provides]]\nname = \"ping\"\ndescription = \"Example capability\"\ninput = \"schemas/ping.input.json\"\noutput = \"schemas/ping.output.json\"\n"
    );
    write_new(&file, contents)?;
    fs::create_dir_all(path.join("schemas"))?;
    write_new(
        path.join("schemas/ping.input.json"),
        "{\"type\":\"object\"}\n",
    )?;
    write_new(
        path.join("schemas/ping.output.json"),
        "{\"type\":\"object\"}\n",
    )?;
    if runtime == RuntimeArg::Python {
        let provider = include_str!("../templates/tool.py");
        let provider = provider.replace("__TOOL_ID__", &id).replace(
            "__ONESHOT__",
            if mode == "oneshot" { "True" } else { "False" },
        );
        write_new(path.join(entry), provider)?;
        write_new(
            path.join("pyproject.toml"),
            format!(
                "[project]\nname = \"{slug}\"\nversion = \"0.1.0\"\nrequires-python = \">=3.7\"\ndependencies = []\n"
            ),
        )?;
    }
    if runtime == RuntimeArg::Node {
        write_new(
            path.join("package.json"),
            include_str!("../templates/tool-package.json"),
        )?;
        let provider = include_str!("../templates/tool.mjs");
        let provider = provider.replace("__TOOL_ID__", &id).replace(
            "__ONESHOT__",
            if mode == "oneshot" { "true" } else { "false" },
        );
        write_new(path.join(entry), provider)?;
    }
    if runtime == RuntimeArg::Exe {
        fs::create_dir_all(path.join("src"))?;
        write_new(
            path.join("Cargo.toml"),
            format!(
                "[package]\nname = \"{slug}-runtime\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[[bin]]\nname = \"tool\"\npath = \"src/main.rs\"\n\n[dependencies]\nserde_json = \"1\"\n\n[workspace]\n"
            ),
        )?;
        let provider = include_str!("../templates/tool.rs");
        let provider = provider.replace("__TOOL_ID__", &id).replace(
            "__ONESHOT__",
            if mode == "oneshot" { "true" } else { "false" },
        );
        write_new(path.join("src/main.rs"), provider)?;
        write_new(
            path.join("README.md"),
            "Run cargo build --release in this directory, then use hub dev validate, hub dev link, and hub call. The manifest resolves target/release/tool (or tool.exe on Windows).\n",
        )?;
    }
    action(
        as_json,
        format!("已生成 {}", file.display()),
        json!({"path":file}),
    )?;
    Ok(())
}
fn init_plugin(path: &Path, extension: ExtensionArg, as_json: bool) -> Result<()> {
    fs::create_dir_all(path)?;
    preflight_new(path, &["hub.plugin.toml", "main.py"])?;
    let file = path.join("hub.plugin.toml");
    if file.exists() {
        bail!("{} 已存在，拒绝覆盖", file.display());
    }
    let ext = match extension {
        ExtensionArg::Transport => "transport",
        ExtensionArg::Runtime => "runtime",
        ExtensionArg::Source => "source",
        ExtensionArg::DataProvider => "data_provider",
        ExtensionArg::Middleware => "middleware",
        ExtensionArg::Ui => "ui",
        ExtensionArg::Gateway => "gateway",
    };
    write_new(
        &file,
        format!(
            "runtime = \"python\"\nentry = \"main.py\"\n\n[plugin]\nid = \"com.example.plugin\"\nname = \"External plugin\"\nversion = \"0.1.0\"\n\n[[implements]]\nextension = \"{ext}\"\nid = \"default\"\n"
        ),
    )?;
    write_new(path.join("main.py"), include_str!("../templates/plugin.py"))?;
    action(
        as_json,
        format!("已生成 {}", file.display()),
        json!({"path":file}),
    )?;
    Ok(())
}
fn dev_link(path: &Path, as_json: bool) -> Result<()> {
    let message = validate(path)?;
    let root = fs::canonicalize(path)?;
    if message.starts_with("插件") {
        let manifest = load_plugin_manifest(root.join("hub.plugin.toml"))?;
        let home = home();
        let provider = open_provider(&home)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let previous = runtime
            .block_on(provider.plugin_state(&manifest.plugin.id))
            .map_err(anyhow::Error::msg)?;
        let enabled = previous.as_ref().is_none_or(|(enabled, _)| *enabled);
        let mut record = previous.map_or_else(|| json!({}), |(_, state)| state);
        record["id"] = json!(manifest.plugin.id);
        record["version"] = json!(manifest.plugin.version);
        record["path"] = json!(root);
        record["enabled"] = json!(enabled);
        runtime
            .block_on(provider.set_plugin_state(&manifest.plugin.id, enabled, &record))
            .map_err(anyhow::Error::msg)?;
        let file = home.join("data/hub.sqlite3");
        if as_json {
            println!(
                "{}",
                serde_json::to_string(&json!({"linked":manifest.plugin.id,"record":file}))?
            );
        } else {
            println!("已登记开发插件 {}", manifest.plugin.id);
        }
        return Ok(());
    }
    let manifest = load_tool_manifest(root.join("hub.tool.toml"))?;
    if !valid_component(&manifest.tool.id) {
        bail!("工具 ID 不合法");
    }
    let home = home();
    let managed_repo = hub_plugins::tool_layout::repo_dir(&home, &manifest.tool.id);
    if !same_directory(&root, &managed_repo) {
        copy_tree_into_managed_repo(&root, &managed_repo)?;
    }
    let _ = hub_plugins::tool_layout::ensure_tool_mode_dirs(
        &home,
        &manifest.tool.id,
        hub_plugins::tool_layout::RunSource::Dev,
    );
    let _ = hub_plugins::tool_layout::sync_tool_shim(&home, &manifest.tool.id);
    let _ = hub_plugins::tool_layout::sync_builtin_skills(&home);
    let provider = open_provider(&home)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime
        .block_on(
            provider
                .set_tool_run_source(&manifest.tool.id, hub_plugins::tool_layout::RunSource::Dev),
        )
        .map_err(anyhow::Error::msg)?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string(
                &json!({"linked":manifest.tool.id,"repo":managed_repo,"runSource":"dev"})
            )?
        );
    } else {
        println!(
            "已托管并启用开发仓库 {} ({})",
            manifest.tool.id,
            managed_repo.display()
        );
    }
    Ok(())
}

fn same_directory(left: &Path, right: &Path) -> bool {
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn copy_tree_into_managed_repo(source: &Path, destination: &Path) -> Result<()> {
    if hub_plugins::tool_layout::is_reparse_or_symlink(source) {
        bail!("拒绝从符号链接或重解析点导入开发仓库");
    }
    fs::create_dir_all(destination)?;
    copy_dir_contents(source, destination)
}

fn copy_dir_contents(source: &Path, destination: &Path) -> Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        if hub_plugins::tool_layout::is_reparse_or_symlink(&path) {
            continue;
        }
        let target = destination.join(entry.file_name());
        let meta = entry.metadata()?;
        if meta.is_dir() {
            fs::create_dir_all(&target)?;
            copy_dir_contents(&path, &target)?;
        } else if meta.is_file() {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn plugin_test(path: &Path, as_json: bool) -> Result<()> {
    let file = manifest_path(path);
    if file.file_name().and_then(|name| name.to_str()) != Some("hub.plugin.toml") {
        bail!("plugin-test [manifest] 失败：需要 hub.plugin.toml");
    }
    let manifest = load_plugin_manifest(&file)?;
    let root = file
        .parent()
        .context("plugin-test [entry] 失败：清单没有父目录")?
        .canonicalize()?;
    let entry = root.join(&manifest.entry);
    let canonical_entry = entry.canonicalize().with_context(|| {
        format!(
            "plugin-test [entry.exists] 失败：入口不存在：{}",
            entry.display()
        )
    })?;
    if !canonical_entry.starts_with(&root) || !canonical_entry.is_file() {
        bail!("plugin-test [entry.package-boundary] 失败：入口必须是包内普通文件");
    }
    eprintln!("通过 [manifest.valid]");
    eprintln!("通过 [entry.exists]");

    let token = uuid::Uuid::new_v4().to_string();
    let implementations = serde_json::to_string(&manifest.implements)?;
    let mut command = match manifest.effective_runtime() {
        PluginRuntimeKind::Python => {
            let python = std::env::var_os("HUB_PYTHON").unwrap_or_else(|| "python".into());
            let mut command = std::process::Command::new(python);
            command.arg(&canonical_entry);
            command
        }
        PluginRuntimeKind::Node => {
            let mut command = std::process::Command::new(
                std::env::var_os("HUB_NODE").unwrap_or_else(|| "node".into()),
            );
            command.arg(&canonical_entry);
            command
        }
        PluginRuntimeKind::Exe | PluginRuntimeKind::Auto => {
            std::process::Command::new(&canonical_entry)
        }
    };
    command
        .current_dir(&root)
        .env("HUB_PLUGIN_TOKEN", &token)
        .env("HUB_PLUGIN_ID", &manifest.plugin.id)
        .env("HUB_PLUGIN_VERSION", &manifest.plugin.version)
        .env("HUB_PLUGIN_IMPLEMENTATIONS", implementations)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let mut child = tokio::process::Command::from(command)
            .kill_on_drop(true)
            .spawn()
            .context("plugin-test [process.start] 失败：无法启动插件入口")?;
        let stdout = child
            .stdout
            .take()
            .context("plugin-test [process.stdout] 失败：插件 stdout 未建立")?;
        let stdin = child
            .stdin
            .take()
            .context("plugin-test [process.stdin] 失败：插件 stdin 未建立")?;
        let connection = std::sync::Arc::new(hub_plugins::transport_stdio::StdioConnection::new(
            stdout,
            stdin,
            hub_plugins::transport_stdio::DEFAULT_MAX_FRAME_BYTES,
        ));
        let session_result = tokio::time::timeout(
            Duration::from_secs(10),
            hub_core::accept_external_plugin(connection, &manifest, &token),
        )
        .await;
        let session = match session_result {
            Ok(Ok(session)) => session,
            Ok(Err(error)) => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                bail!("plugin-test [handshake.describe] 失败：{error}");
            }
            Err(_) => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                bail!(
                    "plugin-test [handshake.timeout] 失败：插件在 10 秒内未完成 handshake/describe"
                );
            }
        };
        eprintln!("通过 [handshake.describe]");
        if let Err(error) = session.start().await {
            let _ = child.kill().await;
            let _ = child.wait().await;
            bail!("plugin-test [lifecycle.start] 失败：{}", error.message);
        }
        eprintln!("通过 [lifecycle.start]");
        if let Err(error) = crate::plugin_conformance::verify(&session, &manifest).await {
            let _ = session.stop().await;
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(error);
        }
        if let Err(error) = session.stop().await {
            let _ = child.kill().await;
            let _ = child.wait().await;
            bail!("plugin-test [lifecycle.stop] 失败：{}", error.message);
        }
        // 保持读端至子进程退出，允许插件刷新 stdout 并完成解释器清理。
        match tokio::time::timeout(std::time::Duration::from_secs(3), child.wait()).await {
            Ok(Ok(status)) if status.success() => eprintln!("通过 [process.exit]"),
            Ok(Ok(status)) => bail!("plugin-test [process.exit] 失败：{status}"),
            Ok(Err(error)) => bail!("plugin-test [process.exit] 失败：{error}"),
            Err(_) => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                bail!("plugin-test [process.exit] 失败：插件未在 stop 后 3 秒内退出");
            }
        }
        action(as_json, "插件一致性测试通过", json!({"valid":true}))
    })
}
fn list_tools(as_json: bool) -> Result<()> {
    let home = home();
    let provider = open_provider(&home)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let run_sources = runtime
        .block_on(provider.tool_run_sources())
        .map_err(anyhow::Error::msg)?;
    let releases = hub_plugins::tool_layout::releases_root(&home);
    let mut release_manifests = std::collections::BTreeMap::new();
    for (id, version) in runtime
        .block_on(provider.current_versions())
        .map_err(anyhow::Error::msg)?
    {
        let manifest = load_tool_manifest(releases.join(&id).join(version).join("hub.tool.toml"))?;
        release_manifests.insert(id, manifest);
    }
    let repo_manifests: std::collections::BTreeMap<String, _> =
        hub_plugins::tool_layout::scan_repo_manifests(&home)
            .into_iter()
            .map(|(_, manifest)| (manifest.tool.id.clone(), manifest))
            .collect();
    let mut all_ids: std::collections::BTreeSet<String> =
        release_manifests.keys().cloned().collect();
    all_ids.extend(repo_manifests.keys().cloned());

    let mut items = Vec::new();
    for id in all_ids {
        let rel = release_manifests.get(&id);
        let dev = repo_manifests.get(&id);
        let Some(effective) = hub_plugins::tool_layout::resolve_effective_run_source(
            run_sources.get(&id).copied(),
            rel.is_some(),
            dev.is_some(),
        ) else {
            continue;
        };
        let manifest = match effective {
            hub_plugins::tool_layout::RunSource::Release => rel.or(dev),
            hub_plugins::tool_layout::RunSource::Dev => dev.or(rel),
        };
        let Some(manifest) = manifest else { continue };
        let mut value = serde_json::to_value(&manifest.tool).expect("tool metadata");
        value["run_source"] = json!(effective.as_str());
        value["capabilities"] = json!(
            manifest
                .provides
                .iter()
                .map(|cap| format!("{}.{}", manifest.tool.id, cap.name))
                .collect::<Vec<_>>()
        );
        items.push(value);
    }
    if as_json {
        println!("{}", serde_json::to_string(&items)?);
    } else {
        for item in items {
            println!(
                "{} {} [{}] — {}",
                item["id"], item["version"], item["run_source"], item["capabilities"]
            );
        }
    }
    Ok(())
}

fn start_daemon(announce: bool) -> Result<()> {
    config::DaemonConfig::load(&home())?;
    let run = home().join("run");
    fs::create_dir_all(&run)?;
    let endpoint = run.join("endpoint.json");
    if endpoint.is_file() && daemon_rpc("hub.catalog.list", &json!({})).is_ok() {
        if announce {
            println!("hubd 已在运行");
        }
        return Ok(());
    }
    let current = std::env::current_exe()?;
    let executable = current.with_file_name(if cfg!(windows) { "hubd.exe" } else { "hubd" });
    let log_directory = home().join("logs");
    fs::create_dir_all(&log_directory)?;
    let log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_directory.join("hubd.log"))?;
    #[cfg(not(windows))]
    let mut command = ProcessCommand::new(&executable);
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        // 标准库当前以 bInheritHandles=TRUE 创建 Windows 子进程；ShellExecute
        // 的独立后台进程不会持有调用方 stdout/stderr 管道。脚本仅传路径，不传令牌。
        let quote = |path: &Path| path.to_string_lossy().replace('\'', "''");
        let script = include_str!("../templates/start-hubd.ps1")
            .replace("{{executable}}", &quote(&executable))
            .replace("{{endpoint}}", &quote(&endpoint));
        let system =
            std::env::var_os("SystemRoot").context("Windows 缺少 SystemRoot，无法启动后台 hubd")?;
        let mut command = ProcessCommand::new(
            PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe"),
        );
        command.args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &script,
        ]);
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW，仅引导器，无可见窗口。
        command
    };
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(log))
        .spawn()
        .context("启动 hubd 失败")?;
    for _ in 0..100 {
        if endpoint.is_file() && daemon_rpc("hub.catalog.list", &json!({})).is_ok() {
            if announce {
                println!("hubd 已启动");
            }
            return Ok(());
        }
        if let Some(status) = child.try_wait()? {
            bail!("hubd 启动失败：{status}；详见 <HUB_HOME>/logs/hubd.log");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    bail!("等待 hubd endpoint 超时；已回收本次启动的进程，详见 <HUB_HOME>/logs/hubd.log")
}
fn stop_daemon(as_json: bool) -> Result<()> {
    let run = home().join("run");
    let endpoint = run.join("endpoint.json");
    if !endpoint.exists() {
        action(as_json, "hubd 未运行", json!({"running":false}))?;
        return Ok(());
    }
    daemon_rpc(hub_protocol::method::ADMIN_STOP, &json!({}))
        .context("向 hubd 发送正常关闭请求失败")?;
    for _ in 0..100 {
        if !endpoint.exists() {
            action(as_json, "hubd 已停止", json!({"running":false}))?;
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    bail!("hubd 停止超时")
}

fn show_logs(tool: Option<&str>, as_json: bool) -> Result<()> {
    let directory = home().join("logs");
    let mut files = Vec::new();
    if let Some(tool) = tool {
        if !tool
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '-'))
        {
            bail!("工具 ID 只能包含 ASCII 字母、数字、点和连字符");
        }
        files.push((tool.to_owned(), directory.join(format!("{tool}.log"))));
    } else if let Ok(entries) = fs::read_dir(&directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|extension| extension == "log") {
                if let Some(name) = path.file_stem().and_then(|name| name.to_str()) {
                    files.push((name.to_owned(), path));
                }
            }
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    let records = files
        .into_iter()
        .map(|(tool, path)| {
            let content = fs::read_to_string(&path)
                .with_context(|| format!("读取日志失败：{}", path.display()))?;
            Ok(json!({"tool":tool,"lines":content.lines().collect::<Vec<_>>() }))
        })
        .collect::<Result<Vec<_>>>()?;
    if as_json {
        println!("{}", serde_json::to_string_pretty(&records)?);
    } else {
        for record in records {
            let tool = record["tool"].as_str().unwrap_or_default();
            for line in record["lines"].as_array().into_iter().flatten() {
                println!("[{tool}] {}", line.as_str().unwrap_or_default());
            }
        }
    }
    Ok(())
}

fn event_stream(topic: &str, as_json: bool, once: bool) -> Result<()> {
    start_daemon(false)?;
    let endpoint_path = home().join("run").join("endpoint.json");
    let endpoint: serde_json::Value = serde_json::from_slice(&fs::read(&endpoint_path)?)?;
    let host = endpoint["host"]
        .as_str()
        .context("endpoint.json 缺少 host")?;
    let port = endpoint["port"]
        .as_u64()
        .context("endpoint.json 缺少 port")?;
    let token = endpoint["token"]
        .as_str()
        .context("endpoint.json 缺少 token")?;
    let socket = std::net::TcpStream::connect((host, u16::try_from(port)?))?;
    socket.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(socket);
    let hello = rpc_round_trip(
        &mut reader,
        1,
        "hub.hello",
        &json!({"token":token,"tool_id":"com.hub.cli","version":{"major":1,"minor":0}}),
        as_json,
    )?;
    if hello["session_id"].as_str().is_none() {
        bail!("hubd 握手响应缺少 session_id");
    }
    rpc_round_trip(
        &mut reader,
        2,
        hub_protocol::method::EVENT_SUBSCRIBE,
        &json!({"topic":topic}),
        as_json,
    )?;
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            bail!("hubd closed the event stream");
        }
        let notification: serde_json::Value = serde_json::from_str(&line)?;
        if notification["method"].as_str() != Some(hub_protocol::method::EVENT) {
            continue;
        }
        let event = &notification["params"];
        if as_json {
            println!("{}", serde_json::to_string(event)?);
        } else {
            println!(
                "{} [{}] {}",
                event["topic"].as_str().unwrap_or_default(),
                event["publisher"].as_str().unwrap_or_default(),
                event["data"]
            );
        }
        if once {
            return Ok(());
        }
    }
}

fn codegen(command: CodegenCommand, as_json: bool) -> Result<()> {
    codegen::generate(command, as_json)
}
fn plugin_command(command: PluginCommand, as_json: bool) -> Result<()> {
    let home = home();
    let directory = home.join("plugins");
    fs::create_dir_all(&directory)?;
    match command {
        PluginCommand::List {} => {
            let plugins = registered_plugins()?
                .as_array()
                .cloned()
                .unwrap_or_default();
            if as_json {
                println!("{}", serde_json::to_string_pretty(&plugins)?);
            } else {
                for plugin in plugins {
                    println!(
                        "{} {} [{}]",
                        plugin["id"],
                        plugin["version"],
                        plugin["runtime_state"].as_str().unwrap_or("stopped")
                    );
                }
            }
            Ok(())
        }
        PluginCommand::Enable { id } => set_plugin_enabled(&home, &id, true, as_json),
        PluginCommand::Disable { id } => set_plugin_enabled(&home, &id, false, as_json),
    }
}

fn registered_plugins() -> Result<serde_json::Value> {
    let home = home();
    if home.join("run/endpoint.json").is_file() {
        return daemon_rpc(hub_protocol::method::ADMIN_STATUS, &json!({}))
            .map(|status| status["plugins"].clone());
    }
    registered_plugins_offline()
}
fn registered_plugins_offline() -> Result<serde_json::Value> {
    let home = home();
    let provider = open_provider(&home)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let config = config::DaemonConfig::load(&home)?;
    let mut records = runtime.block_on(plugin_records(&home, &provider))?;
    for record in &mut records {
        let id = record["id"].as_str().context("插件缺少 ID")?.to_owned();
        record["desired_enabled"] = record["enabled"].clone();
        record["effective_enabled"] = json!(config.effective(&id, record["enabled"] == true));
        record["config_override"] = json!(config.plugins.get(&id));
        record["runtime_state"] = json!("stopped");
    }
    Ok(json!(records))
}

/// `SQLite` 为权威来源；旧 JSON 仅在尚未登记时导入一次，绝不覆盖数据库状态。
///
/// # Errors
/// 兼容记录无法读取、JSON 无效或数据库导入/查询失败时返回错误。
pub async fn plugin_records(
    home: &Path,
    provider: &SqliteDataProvider,
) -> Result<Vec<serde_json::Value>> {
    if let Ok(entries) = fs::read_dir(home.join("plugins")) {
        for entry in entries {
            let path = entry?.path();
            if path.extension().and_then(|value| value.to_str()) != Some("json") {
                continue;
            }
            let id = path
                .file_stem()
                .and_then(|value| value.to_str())
                .context("插件记录名无效")?;
            if provider
                .plugin_state(id)
                .await
                .map_err(anyhow::Error::msg)?
                .is_some()
            {
                continue;
            }
            let record: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
            if record["id"].as_str() != Some(id) {
                bail!("legacy 插件记录 ID 不匹配");
            }
            provider
                .import_plugin_state(id, record["enabled"].as_bool().unwrap_or(false), &record)
                .await
                .map_err(anyhow::Error::msg)?;
        }
    }
    provider
        .plugin_states()
        .await
        .map_err(anyhow::Error::msg)?
        .into_iter()
        .map(|(id, enabled, mut state)| {
            state["id"] = json!(id);
            state["enabled"] = json!(enabled);
            Ok(state)
        })
        .collect()
}

fn set_plugin_enabled(home: &Path, id: &str, enabled: bool, as_json: bool) -> Result<()> {
    if !id
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '-'))
    {
        bail!("插件 ID 只能包含 ASCII 字母、数字、点和连字符");
    }
    if home.join("run/endpoint.json").is_file() {
        let status = daemon_rpc(
            hub_protocol::method::ADMIN_PLUGIN_SET,
            &json!({"id":id,"enabled":enabled}),
        )?;
        return action(
            as_json,
            format!("插件 {id}：{}", status["runtime_state"]),
            status,
        );
    }
    let config = config::DaemonConfig::load(home)?;
    let provider = open_provider(home)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let records = runtime.block_on(plugin_records(home, &provider))?;
    daemon_plugins::validate_change(&config, &records, id, enabled)?;
    runtime
        .block_on(provider.plugin_desired(id, enabled))
        .map_err(anyhow::Error::msg)?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string(&json!({"id":id,"enabled":enabled}))?
        );
    } else {
        println!("插件 {id} {}", if enabled { "已启用" } else { "已停用" });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepared_install_and_uninstall_operations_recover_idempotently() {
        let home = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("recovery-{}", uuid::Uuid::new_v4()));
        let tools = hub_plugins::tool_layout::releases_root(&home);
        let install_target = tools.join("com.example.recovery").join("1.0.0");
        fs::create_dir_all(&install_target).unwrap();
        fs::create_dir_all(home.join("data")).unwrap();
        let provider = SqliteDataProvider::open(home.join("data/hub.sqlite3")).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let install = InstallOperation {
            operation_id: "recover-install".into(),
            kind: "install".into(),
            tool_id: "com.example.recovery".into(),
            version: Some("1.0.0".into()),
            previous_version: None,
            planned: vec![PlannedInstall {
                tool_id: "com.example.recovery".into(),
                version: "1.0.0".into(),
                existed_before: false,
            }],
            staged_path: None,
            state: "prepared".into(),
        };
        runtime
            .block_on(provider.begin_install_operation(&install))
            .unwrap();
        recover_install_operations(&home, &provider, &runtime).unwrap();
        recover_install_operations(&home, &provider, &runtime).unwrap();
        assert!(!install_target.exists());
        assert!(
            runtime
                .block_on(provider.pending_install_operations())
                .unwrap()
                .is_empty()
        );

        let uninstall_target = tools.join("com.example.recovery");
        let staged = tools.join(".uninstall-recovery");
        fs::create_dir_all(&uninstall_target).unwrap();
        fs::rename(&uninstall_target, &staged).unwrap();
        let uninstall = InstallOperation {
            operation_id: "recover-uninstall".into(),
            kind: "uninstall".into(),
            tool_id: "com.example.recovery".into(),
            version: None,
            previous_version: None,
            planned: Vec::new(),
            staged_path: Some(staged.to_string_lossy().into_owned()),
            state: "prepared".into(),
        };
        runtime
            .block_on(provider.begin_install_operation(&uninstall))
            .unwrap();
        recover_install_operations(&home, &provider, &runtime).unwrap();
        assert!(uninstall_target.is_dir());
        assert!(!staged.exists());

        let guarded = InstallOperation {
            operation_id: "guarded".into(),
            staged_path: Some(home.join("unowned-staging").to_string_lossy().into_owned()),
            ..install.clone()
        };
        fs::create_dir_all(&install_target).unwrap();
        runtime
            .block_on(provider.begin_install_operation(&guarded))
            .unwrap();
        assert!(recover_install_operations(&home, &provider, &runtime).is_err());
        assert!(
            install_target.is_dir(),
            "先验证整个 journal，再触碰文件系统"
        );
        assert_eq!(
            runtime
                .block_on(provider.pending_install_operations())
                .unwrap()
                .len(),
            1
        );

        drop(provider);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn configured_source_accepts_a_github_repository_url() {
        let isolated_home = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp/github-source-config");
        let source =
            configured_source("https://github.com/acme/tool#feature/test", &isolated_home).unwrap();
        assert_eq!(hub_core::Plugin::metadata(&*source).id, "source-github");
    }

    #[test]
    fn direct_package_manifest_is_selected_with_dependency_inventory() {
        let directory =
            std::env::temp_dir().join(format!("hub-cli-install-select-{}", uuid::Uuid::new_v4()));
        let dependency = directory.join("dependency");
        fs::create_dir_all(&dependency).unwrap();
        fs::write(
            directory.join("hub.tool.toml"),
            "[tool]\nid = \"com.example.requested\"\nname = \"Requested\"\nversion = \"1.0.0\"\n[runtime]\nkind = \"exe\"\nentry = \"main.exe\"\nmode = \"daemon\"\n",
        )
        .unwrap();
        fs::write(
            dependency.join("hub.tool.toml"),
            "[tool]\nid = \"com.example.dependency\"\nname = \"Dependency\"\nversion = \"1.0.0\"\n[runtime]\nkind = \"exe\"\nentry = \"main.exe\"\nmode = \"daemon\"\n",
        )
        .unwrap();
        let requested = load_tool_manifest(directory.join("hub.tool.toml")).unwrap();
        let dependency = load_tool_manifest(dependency.join("hub.tool.toml")).unwrap();
        assert_eq!(
            select_local_install_target(&directory, &[requested, dependency]).unwrap(),
            ("com.example.requested".to_owned(), "1.0.0".to_owned())
        );
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn cli_parses_dev_validate() {
        let cli = Cli::try_parse_from(["hub", "dev", "validate", "."]).unwrap();
        assert!(matches!(
            cli.command,
            CommandKind::Dev {
                command: DevCommand::Validate { .. }
            }
        ));
    }
    #[test]
    fn cli_parses_tool_init() {
        assert!(
            Cli::try_parse_from([
                "hub",
                "init",
                "tool",
                "--runtime",
                "python",
                "--mode",
                "oneshot"
            ])
            .is_ok()
        );
    }
    #[test]
    fn cli_parses_one_shot_json_event_subscription() {
        assert!(Cli::try_parse_from(["hub", "events", "demo.ready", "--json", "--once"]).is_ok());
    }
    #[test]
    fn cli_has_one_to_one_rpc_exit_code_mapping() {
        let error = anyhow::anyhow!("HUB RPC -32007: tool crashed");
        assert_eq!(exit_code_for_error(&error), 116);
        let error = anyhow::anyhow!("ordinary command error");
        assert_eq!(exit_code_for_error(&error), 1);
    }
    #[test]
    fn cli_feedback_is_separate_from_result_and_json_output_stays_ndjson() {
        let progress = json!({"jsonrpc":"2.0","method":"$/progress","params":{"invocation_id":"2","progress":0.25,"message":"started"}});
        let log = json!({"jsonrpc":"2.0","method":"$/log","params":{"invocation_id":"2","level":"info","message":"line\n界"}});
        let mut output = Vec::new();
        for message in [&progress, &log] {
            assert!(forward_rpc_feedback(message, 2, "hub.invoke", true, &mut output).unwrap());
        }
        let text = String::from_utf8(output).unwrap();
        let values: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(values, [progress, log.clone()]);
        let result = json!({"jsonrpc":"2.0","id":2,"result":{"ok":true}});
        let mut human = Vec::new();
        assert!(!forward_rpc_feedback(&result, 2, "hub.invoke", false, &mut human).unwrap());
        assert!(human.is_empty());
        assert!(forward_rpc_feedback(&log, 2, "hub.invoke", false, &mut human).unwrap());
        assert_eq!(String::from_utf8(human).unwrap(), "[info] line\n界\n");
    }
    #[test]
    fn cli_feedback_rejects_forged_responses_unknown_methods_and_other_calls() {
        let valid = json!({"jsonrpc":"2.0","method":"$/log","params":{"invocation_id":"2","level":"info","message":"small"}});
        let mut cases = Vec::new();
        for (key, value) in [
            ("id", json!(2)),
            ("id", serde_json::Value::Null),
            ("result", json!({})),
            ("error", json!({"code":-32603,"message":"remote failure"})),
            ("method", json!("$/unknown")),
            ("method", serde_json::Value::Null),
        ] {
            let mut bad = valid.clone();
            bad[key] = value;
            cases.push(bad);
        }
        for params in [
            json!({"invocation_id":"other","level":"info","message":"wrong call"}),
            json!({"invocation_id":"2","level":9,"message":"wrong level type"}),
            json!({"invocation_id":"2","level":"info"}),
            serde_json::Value::Null,
        ] {
            let mut bad = valid.clone();
            bad["params"] = params;
            cases.push(bad);
        }
        cases.push(json!({"jsonrpc":"2.0","method":"$/progress","params":{"invocation_id":"2","progress":"invalid"}}));
        for message in cases {
            let mut output = Vec::new();
            let error =
                forward_rpc_feedback(&message, 2, "hub.invoke", true, &mut output).unwrap_err();
            assert_eq!(exit_code_for_error(&error), 101, "{message}");
            assert!(output.is_empty(), "拒绝的帧不能伪装正常日志输出");
        }
        assert!(forward_rpc_feedback(&valid, 2, "hub.hello", true, &mut Vec::new()).is_err());
    }
    #[test]
    fn cli_round_trip_preserves_event_stream_read_timeout_even_on_bad_response() {
        for timeout in [None, Some(Duration::from_secs(2))] {
            for response_id in [2, 99] {
                let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                let client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
                let (mut server, _) = listener.accept().unwrap();
                client.set_read_timeout(timeout).unwrap();
                client
                    .set_write_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                server
                    .set_write_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                // 小帧先进入本地socket缓冲，不依赖线程、sleep或后台进程。
                writeln!(
                    server,
                    "{}",
                    json!({"jsonrpc":"2.0","id":response_id,"result":{}})
                )
                .unwrap();
                let mut reader = BufReader::new(client);
                let result = rpc_round_trip(
                    &mut reader,
                    2,
                    "hub.event.subscribe",
                    &json!({"topic":"test"}),
                    true,
                );
                assert_eq!(result.is_ok(), response_id == 2);
                assert_eq!(reader.get_ref().read_timeout().unwrap(), timeout);
            }
        }
    }
    // 有限本地TCP线程；无产品测试环境变量，不依赖五分钟产品上限。
    fn cli_deadline_drip_case(kind: u8) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let original = Some(Duration::from_secs(2));
        client.set_read_timeout(original).unwrap();
        client.set_write_timeout(original).unwrap();
        server.set_read_timeout(original).unwrap();
        server.set_write_timeout(original).unwrap();
        server.set_nodelay(true).unwrap();
        let worker = std::thread::spawn(move || {
            let mut request = String::new();
            BufReader::new(server.try_clone().unwrap())
                .read_line(&mut request)
                .unwrap();
            // 每30ms一个小块，均短于120ms请求期限；总量只有数百字节。
            for _ in 0..10 {
                let bytes: &[u8] = if kind == 2 {
                    b"{\"jsonrpc\":\"2.0\",\"method\":\"$/log\",\"params\":{\"invocation_id\":\"2\",\"level\":\"info\",\"message\":\"small\"}}\n"
                } else {
                    b" "
                };
                if server.write_all(bytes).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            if kind != 0 {
                let _ = server.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{}}\n");
            }
        });
        let mut reader = BufReader::new(client);
        let started = Instant::now();
        let result = rpc_round_trip_timeout(
            &mut reader,
            2,
            "hub.invoke",
            &json!({}),
            true,
            Duration::from_millis(120),
        );
        let elapsed = started.elapsed();
        let restored = reader.get_ref().read_timeout().unwrap();
        drop(reader);
        worker.join().unwrap();
        assert_eq!(restored, original);
        let error = result.expect_err("deadline后的完整result不得成功");
        assert_eq!(exit_code_for_error(&error), 113, "{error:#}");
        assert!(
            elapsed < Duration::from_millis(270),
            "必须在滴送结束前失败：{elapsed:?}"
        );
    }
    #[test]
    fn cli_deadline_rejects_slow_drip_single_frame() {
        cli_deadline_drip_case(0);
    }
    #[test]
    fn cli_deadline_rejects_result_completed_after_deadline() {
        cli_deadline_drip_case(1);
    }
    #[test]
    fn cli_deadline_is_not_extended_by_complete_notifications() {
        cli_deadline_drip_case(2);
    }
    #[test]
    fn cli_deadline_reader_preserves_buffered_frames_utf8_and_eof_semantics() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        server
            .set_write_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        client
            .set_write_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let valid = json!({"jsonrpc":"2.0","id":2,"result":{"text":"界"}}).to_string();
        write!(server, "{valid}\n{valid}\n").unwrap();
        server.write_all(b"\xff\n").unwrap();
        server.write_all(valid.as_bytes()).unwrap();
        server.shutdown(std::net::Shutdown::Write).unwrap();
        // 小缓冲刻意跨UTF-8字符/JSON帧边界，且到期时已有缓存不能被消费。
        let mut reader = BufReader::with_capacity(7, client);
        assert!(!reader.fill_buf().unwrap().is_empty());
        let cached = reader.buffer().to_vec();
        let error = read_rpc_frame(&mut reader, Instant::now()).unwrap_err();
        assert_eq!(exit_code_for_error(&error), 113);
        assert_eq!(reader.buffer(), cached);
        assert_eq!(reader.get_ref().read_timeout().unwrap(), None);
        for _ in 0..2 {
            let result = rpc_round_trip_timeout(
                &mut reader,
                2,
                "hub.list",
                &json!({}),
                true,
                Duration::from_secs(2),
            )
            .unwrap();
            assert_eq!(result["text"], "界");
        }
        let error = rpc_round_trip_timeout(
            &mut reader,
            2,
            "hub.list",
            &json!({}),
            true,
            Duration::from_secs(2),
        )
        .unwrap_err();
        assert_eq!(exit_code_for_error(&error), 1, "{error:#}");
        assert_eq!(
            error.downcast_ref::<std::io::Error>().unwrap().kind(),
            std::io::ErrorKind::InvalidData
        );
        // 与原read_line一致，EOF前完整JSON可无换行，空EOF必须失败。
        let result = rpc_round_trip_timeout(
            &mut reader,
            2,
            "hub.list",
            &json!({}),
            true,
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(result["text"], "界");
        assert!(
            read_rpc_frame(&mut reader, Instant::now() + Duration::from_secs(2))
                .unwrap_err()
                .to_string()
                .contains("closed the connection")
        );
        assert_eq!(reader.get_ref().read_timeout().unwrap(), None);
    }
    #[test]
    fn cli_deadline_reader_enforces_frame_limit_before_copying_oversized_block() {
        for size in [8 * 1024 * 1024, 8 * 1024 * 1024 + 1] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            server
                .set_write_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let worker = std::thread::spawn(move || {
                let mut frame = vec![b' '; size];
                frame[size - 1] = b'\n';
                // 超限后客户端关闭，发送端的正常断开不应使测试线程泄漏。
                let _ = server.write_all(&frame);
            });
            let mut reader = BufReader::new(client);
            let result = read_rpc_frame(&mut reader, Instant::now() + Duration::from_secs(2));
            let timeout = reader.get_ref().read_timeout().unwrap();
            drop(reader);
            worker.join().unwrap();
            assert_eq!(timeout, None);
            if size == 8 * 1024 * 1024 {
                assert_eq!(result.unwrap().len(), size);
            } else {
                assert_eq!(exit_code_for_error(&result.unwrap_err()), 101);
            }
        }
    }
    #[test]
    fn plugin_state_is_authoritative_and_legacy_json_is_not_rewritten() {
        let home = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!(
                "plugin-state-{}-{}",
                std::process::id(),
                uuid::Uuid::new_v4()
            ));
        let directory = home.join("plugins");
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("com.example.plugin.json"),
            r#"{"id":"com.example.plugin","enabled":true}"#,
        )
        .unwrap();
        set_plugin_enabled(&home, "com.example.plugin", false, true).unwrap();
        let record: serde_json::Value =
            serde_json::from_slice(&fs::read(directory.join("com.example.plugin.json")).unwrap())
                .unwrap();
        assert_eq!(record["enabled"], true);
        let mut expected_state = record.clone();
        expected_state["enabled"] = serde_json::json!(false);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let provider = open_provider(&home).unwrap();
        assert_eq!(
            runtime
                .block_on(provider.plugin_state("com.example.plugin"))
                .unwrap(),
            Some((false, expected_state))
        );
        drop(provider);
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn dev_call_selects_the_longest_tool_id_prefix_for_logs() {
        let directory =
            std::env::temp_dir().join(format!("hub-cli-log-match-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let broad = directory.join("com.example.log");
        let exact = directory.join("com.example.tool.log");
        fs::write(&broad, "broad").unwrap();
        fs::write(&exact, "target").unwrap();
        assert_eq!(
            find_target_log("com.example.tool.echo", &directory),
            Some(exact)
        );
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn generated_python_tool_passes_manifest_validator() {
        let dir = std::env::temp_dir().join(format!("hub-cli-init-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        init_tool(&dir, RuntimeArg::Python, ModeArg::Oneshot, false).unwrap();
        let manifest = load_tool_manifest(dir.join("hub.tool.toml")).unwrap();
        assert_eq!(manifest.provides[0].name, "ping");
        let provider = fs::read_to_string(dir.join("main.py")).unwrap();
        assert!(provider.contains("hub.register"));
        assert!(provider.contains("tool.invoke"));
        assert!(dir.join("pyproject.toml").is_file());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn generated_node_tool_uses_esm_and_passes_manifest_validator() {
        let dir = std::env::temp_dir().join(format!("hub-cli-node-init-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        init_tool(&dir, RuntimeArg::Node, ModeArg::Daemon, false).unwrap();
        let manifest = load_tool_manifest(dir.join("hub.tool.toml")).unwrap();
        assert_eq!(manifest.runtime.entry, "main.js");
        let provider = fs::read_to_string(dir.join("main.js")).unwrap();
        assert!(provider.starts_with("import net from \"node:net\";"));
        assert!(provider.contains("hub.register"));
        assert!(provider.contains("tool.invoke"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn generated_exe_tool_has_a_buildable_rust_project() {
        let dir = std::env::temp_dir().join(format!("hub-cli-exe-init-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        init_tool(&dir, RuntimeArg::Exe, ModeArg::Oneshot, false).unwrap();
        let manifest = load_tool_manifest(dir.join("hub.tool.toml")).unwrap();
        assert_eq!(manifest.runtime.entry, "target/release/tool");
        assert!(dir.join("Cargo.toml").is_file());
        assert!(dir.join("src/main.rs").is_file());
        let provider = fs::read_to_string(dir.join("src/main.rs")).unwrap();
        assert!(provider.contains("hub.hello"));
        assert!(provider.contains("hub.register"));
        assert!(provider.contains("tool.invoke"));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn generated_plugin_manifest_is_valid_toml() {
        let dir = std::env::temp_dir().join(format!("hub-cli-plugin-init-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        init_plugin(&dir, ExtensionArg::Source, false).unwrap();
        let manifest = load_plugin_manifest(dir.join("hub.plugin.toml")).unwrap();
        assert_eq!(manifest.entry, "main.py");
        assert_eq!(
            manifest.implements[0].extension,
            hub_protocol::ExtensionPoint::Source
        );
        let entry = fs::read_to_string(dir.join("main.py")).unwrap();
        assert!(entry.contains("plugin.hello"));
        assert!(entry.contains("plugin.describe"));
        assert!(entry.contains("plugin.lifecycle"));
        fs::remove_dir_all(dir).unwrap();
    }
}

// 外部工具子进程协议 fixture，仅供 hubd 集成测试。
use hub_protocol::{
    CapabilityDescriptor, HelloParams, InvokeParams, InvokeResult, Message, ProtocolVersion,
    RegisterParams, Request, RequestId, Response, ToolInvokeParams, read_frame, write_frame,
};
use serde_json::json;
use std::{
    fs,
    process::{Command, Stdio},
    thread,
    time::Duration,
};
use tokio::{io::BufReader, net::TcpStream};

#[tokio::main]
#[allow(clippy::too_many_lines)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("--tree-grandchild") {
        wait_for_cleanup_signal()?;
        return Ok(());
    }

    let tree_root = std::env::var_os("HUB_TEST_TREE_DIR").map(std::path::PathBuf::from);
    if let Some(root) = &tree_root {
        fs::create_dir_all(root)?;
    }
    let mut grandchild = None;

    let endpoint = std::env::var("HUB_ENDPOINT")?;
    let token = std::env::var("HUB_TOKEN")?;
    let tool_id = std::env::var("HUB_TOOL_ID")?;
    eprintln!("fixture connecting to {endpoint} as {tool_id}");
    let stream = TcpStream::connect(endpoint).await?;
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read);
    write_frame(
        &mut write,
        &Message::Request(Request::new(
            "hub.hello",
            serde_json::to_value(HelloParams {
                token,
                tool_id: tool_id.clone(),
                version: ProtocolVersion::new(1, 0),
            })?,
            RequestId::Number(1),
        )),
        1024 * 1024,
    )
    .await?;
    let _ = read_frame(&mut read, 1024 * 1024).await?;
    eprintln!("fixture hello accepted");
    write_frame(
        &mut write,
        &Message::Request(Request::new(
            "hub.register",
            serde_json::to_value(RegisterParams {
                provides: vec![CapabilityDescriptor {
                    name: "run".into(),
                    description: "test fixture".into(),
                    streaming: false,
                }],
            })?,
            RequestId::Number(2),
        )),
        1024 * 1024,
    )
    .await?;
    let _ = read_frame(&mut read, 1024 * 1024).await?;
    eprintln!("fixture registered");
    while let Some(Message::Request(request)) = read_frame(&mut read, 1024 * 1024).await? {
        if request.method == "tool.invoke" {
            eprintln!("fixture received invoke");
            let params: ToolInvokeParams =
                serde_json::from_value(request.params.unwrap_or_default())?;
            if grandchild.is_none()
                && let Some(root) = &tree_root
            {
                let child = Command::new(std::env::current_exe()?)
                    .arg("--tree-grandchild")
                    .env("HUB_TEST_TREE_DIR", root)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()?;
                fs::write(root.join("tree-parent.pid"), std::process::id().to_string())?;
                fs::write(root.join("tree-grandchild.pid"), child.id().to_string())?;
                grandchild = Some(child);
            }
            let output = if tool_id == "com.example.exe" {
                write_frame(
                    &mut write,
                    &Message::Request(Request::new(
                        "hub.invoke",
                        serde_json::to_value(InvokeParams {
                            capability: "com.example.python.run".into(),
                            input: json!({"callback":true}),
                            timeout_ms: Some(5_000),
                        })?,
                        RequestId::Number(50),
                    )),
                    1024 * 1024,
                )
                .await?;
                let callback = loop {
                    match read_frame(&mut read, 1024 * 1024).await? {
                        Some(Message::Response(response))
                            if response.id == RequestId::Number(50) =>
                        {
                            break response.result;
                        }
                        Some(Message::Error(error))
                            if error.id == Some(RequestId::Number(50)) =>
                        {
                            return Err(format!("Python callback failed: {}", error.error.message).into());
                        }
                        Some(_) => {}
                        None => return Err("HUB disconnected during callback".into()),
                    }
                };
                json!({"exe_called_python":callback})
            } else if tool_id == "com.example.persist" {
                let executable = std::env::current_exe()?;
                let version = executable.parent().and_then(|path| path.file_name()).unwrap().to_string_lossy();
                json!({"echo":params.input,"version":version})
            } else {
                json!({"echo":params.input})
            };
            write_frame(
                &mut write,
                &Message::Response(Response {
                    jsonrpc: "2.0".into(),
                    result: serde_json::to_value(InvokeResult { output })?,
                    id: request.id.ok_or("invoke request has no ID")?,
                }),
                1024 * 1024,
            )
            .await?;
        }
    }
    if let Some(child) = grandchild.as_mut() {
        let _ = child.kill();
        let _ = child.wait();
    }
    Ok(())
}

fn wait_for_cleanup_signal() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::var("HUB_TEST_TREE_DIR")?;
    while !std::path::Path::new(&root).join("cleanup.signal").exists() {
        thread::sleep(Duration::from_millis(25));
    }
    Ok(())
}

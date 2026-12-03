//! Plan 04 的真实运行时进程树和跨语言 TCP 联调。
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn test_root() -> PathBuf {
    repo_root().join("target").canonicalize().unwrap()
}

fn validate_home(home: &Path) -> Result<PathBuf, String> {
    let root = test_root();
    let candidate = if home.is_absolute() {
        home.to_owned()
    } else {
        root.join(home)
    };
    if !candidate.starts_with(&root) {
        return Err("拒绝在 D:/HUB/target 以外启动 HUB 测试".into());
    }
    let resolved = candidate
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !resolved.starts_with(&root) {
        return Err("解析后的 HUB_HOME 越过 D:/HUB/target".into());
    }
    Ok(resolved)
}

fn run_cli(home: &Path, args: &[&str], timeout: Duration) -> Result<Output, String> {
    let home = validate_home(home)?;
    let test_temp = test_root().join("test-tmp");
    let mut child = Command::new(env!("CARGO_BIN_EXE_hub"))
        .args(args)
        .env("HUB_HOME", home)
        .env("TMP", &test_temp)
        .env("TEMP", &test_temp)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().map_err(|error| error.to_string()),
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("检查隔离 CLI 子进程失败：{error}"));
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("CLI 命令超时：{args:?}"));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn wait_for_hubd(home: &Path, child: &mut Child) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if home.join("run/endpoint.json").is_file() {
            return Ok(());
        }
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            return Err(format!("hubd 提前退出：{status}"));
        }
        thread::sleep(Duration::from_millis(25));
    }
    Err("等待 hubd endpoint.json 超时".into())
}

fn write_tool_package(
    home: &Path,
    tool_id: &str,
    entry: &str,
    kind: &str,
    mode: &str,
    requires: &[&str],
) -> Result<PathBuf, String> {
    let root = home.join("releases").join(tool_id).join("1.0.0");
    fs::create_dir_all(root.join("schemas")).map_err(|error| error.to_string())?;
    fs::write(root.join("schemas/input.json"), br#"{"type":"object"}"#)
        .map_err(|error| error.to_string())?;
    fs::write(root.join("schemas/output.json"), br#"{"type":"object"}"#)
        .map_err(|error| error.to_string())?;
    let requires = requires
        .iter()
        .fold(String::new(), |mut output, capability| {
            use std::fmt::Write as _;
            writeln!(
                output,
                "[[requires]]\ncapability = \"{capability}\"\nversion = \"*\""
            )
            .expect("写入 String 不会失败");
            output
        });
    let manifest = format!(
        "[tool]\nid = \"{tool_id}\"\nname = \"C03 fixture\"\nversion = \"1.0.0\"\n\n[runtime]\nkind = \"{kind}\"\nentry = \"{entry}\"\nmode = \"{mode}\"\n\n[[provides]]\nname = \"run\"\ninput = \"schemas/input.json\"\noutput = \"schemas/output.json\"\n\n{requires}"
    );
    fs::write(root.join("hub.tool.toml"), manifest).map_err(|error| error.to_string())?;
    Ok(root)
}

fn copy_exe_fixture(root: &Path) -> Result<(), String> {
    let name = if cfg!(windows) {
        "external_tool_fixture.exe"
    } else {
        "external_tool_fixture"
    };
    fs::copy(
        env!("CARGO_BIN_EXE_hub_cli_external_tool_fixture"),
        root.join(name),
    )
    .map(|_| ())
    .map_err(|error| error.to_string())
}

fn spawn_hubd(home: &Path, extra_env: &[(&str, &Path)]) -> Result<Child, String> {
    let home = validate_home(home)?;
    let test_temp = test_root().join("test-tmp");
    let mut command = Command::new(env!("CARGO_BIN_EXE_hubd"));
    command
        .env("HUB_HOME", home)
        .env("TMP", &test_temp)
        .env("TEMP", &test_temp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (name, value) in extra_env {
        command.env(name, value);
    }
    command.spawn().map_err(|error| error.to_string())
}

fn stop_hubd(home: &Path, child: &mut Child) -> Result<(), String> {
    let output = run_cli(home, &["stop"], Duration::from_secs(15))?;
    if !output.status.success() {
        return Err(format!(
            "hub stop 失败：{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if child
            .try_wait()
            .map_err(|error| error.to_string())?
            .is_some()
        {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err("hubd 未在 10 秒内正常退出".into())
}

fn process_is_alive(pid: u32) -> Result<bool, String> {
    #[cfg(windows)]
    {
        let filter = format!("PID eq {pid}");
        let output = Command::new("tasklist")
            .args(["/FI", &filter, "/FO", "CSV", "/NH"])
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err("tasklist 无法查询本测试创建的 PID".into());
        }
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(text.lines().any(|line| {
            line.split(',')
                .nth(1)
                .is_some_and(|field| field.trim().trim_matches('\"') == pid.to_string())
        }))
    }
    #[cfg(unix)]
    {
        let output = Command::new("kill")
            .args(["-0", &pid.to_string()])
            .output()
            .map_err(|error| error.to_string())?;
        Ok(output.status.success())
    }
}

fn wait_for_tree_pids(root: &Path) -> Result<(u32, u32), String> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let parent = fs::read_to_string(root.join("tree-parent.pid"));
        let grandchild = fs::read_to_string(root.join("tree-grandchild.pid"));
        if let (Ok(parent), Ok(grandchild)) = (parent, grandchild) {
            let parent = parent
                .parse()
                .map_err(|error| format!("invalid parent pid: {error}"))?;
            let grandchild = grandchild
                .parse()
                .map_err(|error| format!("invalid grandchild pid: {error}"))?;
            return Ok((parent, grandchild));
        }
        if Instant::now() >= deadline {
            return Err("工具未在 15 秒内启动孙进程 fixture".into());
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn wait_for_pids_to_exit(pids: &[u32], timeout: Duration) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        let mut alive = Vec::new();
        for pid in pids {
            if process_is_alive(*pid)? {
                alive.push(*pid);
            }
        }
        if alive.is_empty() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!("测试进程树仍存活：{alive:?}"));
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn assert_process_token_rejected(
    home: &Path,
    tool_id: &str,
    stale_token: &str,
) -> Result<(), String> {
    let endpoint: Value = serde_json::from_slice(
        &fs::read(home.join("run/endpoint.json")).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let address = format!(
        "{}:{}",
        endpoint["host"].as_str().ok_or("endpoint host missing")?,
        endpoint["port"].as_u64().ok_or("endpoint port missing")?
    );
    let mut stream = TcpStream::connect(address).map_err(|error| error.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|error| error.to_string())?;
    let request = serde_json::json!({
        "jsonrpc":"2.0",
        "id":71,
        "method":"hub.hello",
        "params":{
            "token":stale_token,
            "tool_id":tool_id,
            "version":{"major":1,"minor":0}
        }
    });
    writeln!(stream, "{request}").map_err(|error| error.to_string())?;
    let mut response = String::new();
    std::io::BufReader::new(stream)
        .read_line(&mut response)
        .map_err(|error| error.to_string())?;
    let response: Value = serde_json::from_str(&response).map_err(|error| error.to_string())?;
    if response["error"]["code"] != -32003 {
        return Err(format!("过期进程令牌未被拒绝：{response}"));
    }
    Ok(())
}

fn run_process_tree_case(abrupt_hubd_exit: bool) -> Result<(), String> {
    let fixture = test_root().join(format!(
        "plan04-process-tree-{}-{}",
        if abrupt_hubd_exit { "abrupt" } else { "normal" },
        uuid::Uuid::new_v4()
    ));
    let home = fixture.join("home");
    fs::create_dir_all(&home).map_err(|error| error.to_string())?;
    let tool_root = write_tool_package(
        &home,
        "com.example.tree",
        "external_tool_fixture",
        "exe",
        "daemon",
        &[],
    )?;
    copy_exe_fixture(&tool_root)?;
    let cleanup_signal = fixture.join("cleanup.signal");
    let mut hubd = spawn_hubd(&home, &[("HUB_TEST_TREE_DIR", &fixture)])?;
    let mut pids = None;
    let result = (|| {
        wait_for_hubd(&home, &mut hubd)?;
        let call = run_cli(
            &home,
            &["call", "com.example.tree.run", "--input", "{}", "--json"],
            Duration::from_secs(20),
        )?;
        if !call.status.success() {
            return Err(format!(
                "真实工具调用失败：{}",
                String::from_utf8_lossy(&call.stderr)
            ));
        }
        let ids = wait_for_tree_pids(&fixture)?;
        pids = Some(ids);
        if abrupt_hubd_exit {
            hubd.kill().map_err(|error| {
                format!("强制结束本测试 Child handle 持有的 hubd 失败：{error}")
            })?;
            hubd.wait().map_err(|error| error.to_string())?;
        } else {
            stop_hubd(&home, &mut hubd)?;
        }
        wait_for_pids_to_exit(&[ids.0, ids.1], Duration::from_secs(8))
    })();

    if hubd.try_wait().ok().flatten().is_none() && stop_hubd(&home, &mut hubd).is_err() {
        let _ = hubd.kill();
        let _ = hubd.wait();
    }
    let _ = fs::write(cleanup_signal, b"cleanup");
    if let Some((parent, grandchild)) = pids {
        if let Err(cleanup_error) =
            wait_for_pids_to_exit(&[parent, grandchild], Duration::from_secs(3))
        {
            return Err(format!(
                "{result:?}; 测试 fixture 清理超时：{cleanup_error}"
            ));
        }
    }
    result
}

#[test]
fn hubd_normal_stop_and_abrupt_exit_reap_tool_and_grandchild() {
    run_process_tree_case(false).expect("hub stop 未回收工具进程树");
    run_process_tree_case(true).expect("hubd 强制结束后工具进程树未退出");
}

fn cross_runtime_manifest(
    tool_id: &str,
    kind: &str,
    entry: &str,
    mode: &str,
    required: &str,
) -> String {
    let python_version = if kind == "python" {
        "python = \">=3.9\"\n"
    } else {
        ""
    };
    format!(
        "[tool]\nid = \"{tool_id}\"\nname = \"Cross runtime fixture\"\nversion = \"1.0.0\"\n\n[runtime]\nkind = \"{kind}\"\nentry = \"{entry}\"\nmode = \"{mode}\"\n{python_version}\n[[provides]]\nname = \"run\"\ninput = \"schemas/input.json\"\noutput = \"schemas/output.json\"\n\n[[requires]]\ncapability = \"{required}\"\nversion = \"*\"\n"
    )
}

fn create_cross_tool(root: &Path, manifest: &str) -> Result<(), String> {
    fs::create_dir_all(root.join("schemas")).map_err(|error| error.to_string())?;
    fs::write(root.join("hub.tool.toml"), manifest).map_err(|error| error.to_string())?;
    fs::write(root.join("schemas/input.json"), br#"{"type":"object"}"#)
        .map_err(|error| error.to_string())?;
    fs::write(root.join("schemas/output.json"), br#"{"type":"object"}"#)
        .map_err(|error| error.to_string())
}

#[test]
#[allow(clippy::too_many_lines)]
fn python_oneshot_and_exe_daemon_call_each_other_over_real_hub_tcp() {
    let fixture = test_root().join(format!("plan04-cross-runtime-{}", uuid::Uuid::new_v4()));
    let home = fixture.join("home");
    fs::create_dir_all(&home).unwrap();
    let python_root = home.join("releases/com.example.python/1.0.0");
    let exe_root = home.join("releases/com.example.exe/1.0.0");
    create_cross_tool(
        &python_root,
        &cross_runtime_manifest(
            "com.example.python",
            "python",
            "main.py",
            "oneshot",
            "com.example.exe.run",
        ),
    )
    .unwrap();
    create_cross_tool(
        &exe_root,
        &cross_runtime_manifest(
            "com.example.exe",
            "exe",
            "external_tool_fixture",
            "daemon",
            "com.example.python.run",
        ),
    )
    .unwrap();
    let python_source = include_str!("fixtures/python_cross_runtime.py");
    fs::write(python_root.join("main.py"), python_source).unwrap();
    fs::write(
        python_root.join("pyproject.toml"),
        "[project]\nname = \"hub-c03-python-fixture\"\nversion = \"1.0.0\"\nrequires-python = \">=3.9\"\ndependencies = []\n",
    )
    .unwrap();
    copy_exe_fixture(&exe_root).unwrap();

    let uv_cache = test_root().join("uv-cache");
    let uv_python = test_root().join("uv-python");
    let output_file = fixture.join("cross-runtime-result.json");
    let token_file = fixture.join("python-process-token.txt");
    let python_pid_file = fixture.join("python-process.pid");
    let mut hubd = spawn_hubd(
        &home,
        &[
            ("UV_CACHE_DIR", &uv_cache),
            ("UV_PYTHON_INSTALL_DIR", &uv_python),
            ("HUB_TEST_CROSS_RESULT", &output_file),
            ("HUB_TEST_CROSS_TOKEN", &token_file),
            ("HUB_TEST_CROSS_PID", &python_pid_file),
            ("HUB_UV", Path::new("uv")),
        ],
    )
    .unwrap();
    let result = (|| {
        wait_for_hubd(&home, &mut hubd)?;
        let call = run_cli(
            &home,
            &["call", "com.example.python.run", "--input", "{}", "--json"],
            Duration::from_secs(90),
        )?;
        if !call.status.success() {
            return Err(format!(
                "Python/exe 双向调用失败：{}",
                String::from_utf8_lossy(&call.stderr)
            ));
        }
        let output = String::from_utf8_lossy(&call.stdout);
        if !output.contains("python_callback") || !output.contains("exe_called_python") {
            return Err(format!("调用结果未包含双向调用证据：{output}"));
        }
        let marker = fs::read_to_string(&output_file).map_err(|error| error.to_string())?;
        let value: Value = serde_json::from_str(&marker).map_err(|error| error.to_string())?;
        if value["python_callback_completed"] != true {
            return Err("Python 没有完成 exe 的回调调用".into());
        }
        let python_pid = fs::read_to_string(&python_pid_file)
            .map_err(|error| error.to_string())?
            .parse()
            .map_err(|error| format!("Python PID 无效：{error}"))?;
        wait_for_pids_to_exit(&[python_pid], Duration::from_secs(8))?;
        let stale_token = fs::read_to_string(&token_file).map_err(|error| error.to_string())?;
        assert_process_token_rejected(&home, "com.example.python", &stale_token)?;
        Ok(())
    })();
    let stopped = stop_hubd(&home, &mut hubd);
    if result.is_err() && hubd.try_wait().ok().flatten().is_none() {
        let _ = hubd.kill();
        let _ = hubd.wait();
    }
    assert!(result.is_ok(), "Python/exe 联调失败：{result:?}");
    assert!(stopped.is_ok(), "联调 hubd 未正常关闭：{stopped:?}");
    let data =
        hub_plugins::data_local::SqliteDataProvider::open(home.join("data/hub.sqlite3")).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let records = runtime.block_on(data.call_records(100)).unwrap();
    assert!(
        records.iter().any(|record| {
            record["caller"] == "com.hub.cli"
                && record["target"] == "com.example.python"
                && record["capability"] == "com.example.python.run"
        }),
        "hubd 必须把完成的跨工具调用写入可重启读取的 SQLite call_records"
    );
    drop(data);
    drop(runtime);
}

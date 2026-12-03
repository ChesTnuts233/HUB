//! CLI 版本生命周期端到端验收。
use flate2::{Compression, write::GzEncoder};
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tar::Builder;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn create_package(root: &Path, version: &str) {
    create_package_for(root, "com.example.lifecycle", version);
}

fn create_package_for(root: &Path, id: &str, version: &str) {
    fs::create_dir_all(root.join("schemas")).unwrap();
    fs::write(root.join("main.exe"), b"fixture executable").unwrap();
    fs::write(root.join("schemas/input.json"), br#"{"type":"object"}"#).unwrap();
    fs::write(root.join("schemas/output.json"), br#"{"type":"object"}"#).unwrap();
    fs::write(
        root.join("hub.tool.toml"),
        format!(
            "[tool]\nid=\"{id}\"\nname=\"{id}\"\nversion=\"{version}\"\n[runtime]\nkind=\"exe\"\nentry=\"main.exe\"\nmode=\"daemon\"\n[[provides]]\nname=\"run\"\ninput=\"schemas/input.json\"\noutput=\"schemas/output.json\"\n"
        ),
    )
    .unwrap();
}

fn validate_test_home(home: &Path) -> Result<PathBuf, String> {
    let root = repo_root()
        .join("target")
        .canonicalize()
        .map_err(|error| format!("项目隔离测试根不可用：{error}"))?;
    let candidate = if home.is_absolute() {
        home.to_owned()
    } else {
        root.join(home)
    };
    if !candidate.starts_with(&root) {
        return Err(format!(
            "HUB_HOME 必须位于项目隔离测试根目录 {}",
            root.display()
        ));
    }
    let resolved = candidate
        .canonicalize()
        .map_err(|error| format!("解析 HUB_HOME 失败：{error}"))?;
    if !resolved.starts_with(&root) {
        return Err(format!(
            "解析后的 HUB_HOME 越出项目隔离测试根目录：{}",
            resolved.display()
        ));
    }
    Ok(resolved)
}

fn run_cli(home: &Path, args: &[&str], extra_env: &[(&str, &str)]) -> Output {
    let resolved_home = validate_test_home(home).expect("拒绝在测试根目录外启动 CLI");
    let mut command = Command::new(env!("CARGO_BIN_EXE_hub"));
    let temp_root = repo_root().join("target/test-tmp");
    fs::create_dir_all(&temp_root).expect("创建项目内 CLI 测试临时目录失败");
    command
        .args(args)
        .env("HUB_HOME", resolved_home)
        .env("TMP", &temp_root)
        .env("TEMP", &temp_root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, value) in extra_env {
        command.env(name, value);
    }
    let mut child = command.spawn().expect("启动隔离 CLI 失败");
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("检查 CLI 状态失败，已回收本测试子进程：{error}");
            }
        }
        if Instant::now() >= deadline {
            // 仅回收此测试刚启动、且已经超过有限时限的 CLI 子进程。
            let _ = child.kill();
            let _ = child.wait();
            let output = child.wait_with_output().expect("读取超时 CLI 输出失败");
            panic!(
                "CLI 超过 20 秒测试时限：{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        thread::sleep(Duration::from_millis(10));
    }
    child.wait_with_output().expect("收集 CLI 输出失败")
}

fn run_hub(home: &Path, source: &Path, args: &[&str]) -> Output {
    let output = run_cli(
        home,
        args,
        &[("HUB_SOURCE", source.to_str().expect("来源路径不是 UTF-8"))],
    );
    assert!(
        output.status.success(),
        "hub {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn rejects_home_outside_test_root_before_spawning_cli() {
    let outside = PathBuf::from("D:/outside-hub-test-home");
    assert!(validate_test_home(&outside).is_err());
}

#[test]
fn independent_cli_recovers_interrupted_upgrade_before_source_work() {
    let home = repo_root()
        .join("target/test-tmp")
        .join(format!("crash-recovery-{}", uuid::Uuid::new_v4()));
    let tools = home.join("releases/com.example.lifecycle");
    let old_version = tools.join("1.0.0");
    let interrupted_version = tools.join("2.0.0");
    fs::create_dir_all(&old_version).unwrap();
    fs::create_dir_all(&interrupted_version).unwrap();
    fs::write(old_version.join("payload"), b"old valid install").unwrap();
    fs::write(interrupted_version.join("payload"), b"partial new install").unwrap();
    let data_path = home.join("data/hub.sqlite3");
    fs::create_dir_all(data_path.parent().unwrap()).unwrap();
    let provider = hub_plugins::data_local::SqliteDataProvider::open(&data_path).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime
        .block_on(provider.record_install("com.example.lifecycle", "1.0.0", None, true))
        .unwrap();
    let operation = hub_plugins::data_local::InstallOperation {
        operation_id: uuid::Uuid::new_v4().to_string(),
        kind: "upgrade".into(),
        tool_id: "com.example.lifecycle".into(),
        version: Some("2.0.0".into()),
        previous_version: Some("1.0.0".into()),
        planned: vec![hub_plugins::data_local::PlannedInstall {
            tool_id: "com.example.lifecycle".into(),
            version: "2.0.0".into(),
            existed_before: false,
        }],
        staged_path: None,
        state: "prepared".into(),
    };
    runtime
        .block_on(provider.begin_install_operation(&operation))
        .unwrap();
    drop(provider);
    drop(runtime);

    let output = run_cli(
        &home,
        &["upgrade", "com.example.lifecycle"],
        &[("HUB_SOURCE", "D:/HUB/target/test-tmp/missing-source")],
    );
    assert!(
        !output.status.success(),
        "upgrade must fail after recovery when its source is unavailable"
    );
    assert!(
        !interrupted_version.exists(),
        "prepared upgrade payload must be rolled back"
    );
    assert!(
        old_version.join("payload").is_file(),
        "old valid version must remain intact"
    );

    let provider = hub_plugins::data_local::SqliteDataProvider::open(&data_path).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    assert_eq!(
        runtime
            .block_on(provider.current_version("com.example.lifecycle"))
            .unwrap()
            .as_deref(),
        Some("1.0.0")
    );
    assert!(
        runtime
            .block_on(provider.pending_install_operations())
            .unwrap()
            .is_empty()
    );
    drop(provider);
    drop(runtime);
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn independent_cli_processes_serialize_installs_without_losing_records() {
    let root = repo_root().join("target/test-tmp");
    let home = root.join(format!("concurrent-installs-{}", uuid::Uuid::new_v4()));
    let source_a = root.join(format!("source-a-{}", uuid::Uuid::new_v4()));
    let source_b = root.join(format!("source-b-{}", uuid::Uuid::new_v4()));
    create_package_for(&source_a, "com.example.concurrent-a", "1.0.0");
    create_package_for(&source_b, "com.example.concurrent-b", "1.0.0");
    fs::create_dir_all(&home).unwrap();
    let first_home = home.clone();
    let first_source = source_a.clone();
    let first = thread::spawn(move || {
        run_cli(
            &first_home,
            &["install", first_source.to_str().unwrap()],
            &[],
        )
    });
    let second_home = home.clone();
    let second_source = source_b.clone();
    let second = thread::spawn(move || {
        run_cli(
            &second_home,
            &["install", second_source.to_str().unwrap()],
            &[],
        )
    });
    let first_output = first.join().unwrap();
    let second_output = second.join().unwrap();
    assert!(
        first_output.status.success(),
        "first install failed: {}",
        String::from_utf8_lossy(&first_output.stderr)
    );
    assert!(
        second_output.status.success(),
        "second install failed: {}",
        String::from_utf8_lossy(&second_output.stderr)
    );
    let provider =
        hub_plugins::data_local::SqliteDataProvider::open(home.join("data/hub.sqlite3")).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let current = runtime.block_on(provider.current_versions()).unwrap();
    assert_eq!(
        current.get("com.example.concurrent-a").map(String::as_str),
        Some("1.0.0")
    );
    assert_eq!(
        current.get("com.example.concurrent-b").map(String::as_str),
        Some("1.0.0")
    );
    assert!(
        home.join("releases/com.example.concurrent-a/1.0.0/main.exe")
            .is_file()
    );
    assert!(
        home.join("releases/com.example.concurrent-b/1.0.0/main.exe")
            .is_file()
    );
    drop(provider);
    drop(runtime);
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(source_a).unwrap();
    fs::remove_dir_all(source_b).unwrap();
}

#[test]
fn independent_cli_finishes_committed_uninstall_cleanup_idempotently() {
    let home = repo_root()
        .join("target/test-tmp")
        .join(format!("committed-uninstall-{}", uuid::Uuid::new_v4()));
    let tools = home.join("releases");
    let tool_root = tools.join("com.example.lifecycle");
    let staged = tools.join(format!(".uninstall-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(tool_root.join("1.0.0")).unwrap();
    fs::write(tool_root.join("1.0.0/payload"), b"valid install").unwrap();
    let data_path = home.join("data/hub.sqlite3");
    fs::create_dir_all(data_path.parent().unwrap()).unwrap();
    let provider = hub_plugins::data_local::SqliteDataProvider::open(&data_path).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime
        .block_on(provider.record_install("com.example.lifecycle", "1.0.0", None, true))
        .unwrap();
    fs::rename(&tool_root, &staged).unwrap();
    let operation = hub_plugins::data_local::InstallOperation {
        operation_id: uuid::Uuid::new_v4().to_string(),
        kind: "uninstall".into(),
        tool_id: "com.example.lifecycle".into(),
        version: None,
        previous_version: Some("1.0.0".into()),
        planned: Vec::new(),
        staged_path: Some(staged.to_string_lossy().into_owned()),
        state: "prepared".into(),
    };
    runtime
        .block_on(provider.begin_install_operation(&operation))
        .unwrap();
    runtime
        .block_on(provider.commit_uninstall_operation(&operation.operation_id, &operation.tool_id))
        .unwrap();
    drop(provider);
    drop(runtime);

    let output = run_cli(
        &home,
        &["upgrade", "com.example.lifecycle"],
        &[("HUB_SOURCE", "D:/HUB/target/test-tmp/missing-source")],
    );
    assert!(
        !output.status.success(),
        "the source failure occurs after committed recovery"
    );
    assert!(!staged.exists());
    assert!(!tool_root.exists());
    let provider = hub_plugins::data_local::SqliteDataProvider::open(&data_path).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    assert_eq!(
        runtime
            .block_on(provider.current_version("com.example.lifecycle"))
            .unwrap(),
        None
    );
    assert!(
        runtime
            .block_on(provider.pending_install_operations())
            .unwrap()
            .is_empty()
    );
    drop(provider);
    drop(runtime);
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn dependency_install_registers_shared_versions_and_queries_persisted_directory() {
    let root = repo_root().join("target/test-tmp");
    let source = root.join(format!("dependency-source-{}", uuid::Uuid::new_v4()));
    let shared = source.join("shared");
    let app_a = source.join("app-a");
    let app_b = source.join("app-b");
    create_package_for(&shared, "com.example.shared", "1.2.0");
    create_package_for(&app_a, "com.example.app-a", "1.0.0");
    create_package_for(&app_b, "com.example.app-b", "1.0.0");
    for package in [&app_a, &app_b] {
        fs::OpenOptions::new()
            .append(true)
            .open(package.join("hub.tool.toml"))
            .unwrap()
            .write_all(b"\n[dependencies]\ntools = [\"com.example.shared\"]\n")
            .unwrap();
    }
    let home = root.join(format!("dependency-home-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&home).unwrap();
    run_hub(&home, &app_a, &["install", app_a.to_str().unwrap()]);
    run_hub(&home, &app_b, &["install", app_b.to_str().unwrap()]);

    let provider =
        hub_plugins::data_local::SqliteDataProvider::open(home.join("data/hub.sqlite3")).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let current = runtime.block_on(provider.current_versions()).unwrap();
    assert_eq!(
        current.get("com.example.shared").map(String::as_str),
        Some("1.2.0")
    );
    assert_eq!(
        current.get("com.example.app-a").map(String::as_str),
        Some("1.0.0")
    );
    assert_eq!(
        current.get("com.example.app-b").map(String::as_str),
        Some("1.0.0")
    );
    assert_eq!(
        fs::read_dir(home.join("releases/com.example.shared"))
            .unwrap()
            .filter(|entry| entry.as_ref().unwrap().file_name() != "current")
            .count(),
        1
    );
    assert_eq!(
        runtime.block_on(provider.directory_query()).unwrap().len(),
        3
    );
    drop(provider);
    drop(runtime);
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(source).unwrap();
}

fn package_archive(package: &Path) -> Vec<u8> {
    let encoder = GzEncoder::new(Vec::new(), Compression::default());
    let mut archive = Builder::new(encoder);
    archive.append_dir_all("package", package).unwrap();
    archive.into_inner().unwrap().finish().unwrap()
}

struct HttpServerCancellation(Arc<AtomicBool>);
impl Drop for HttpServerCancellation {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn accept_http(
    listener: &TcpListener,
    cancelled: &AtomicBool,
) -> std::io::Result<(std::net::TcpStream, std::net::SocketAddr)> {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if cancelled.load(Ordering::SeqCst) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "mock HTTP server cancelled",
            ));
        }
        match listener.accept() {
            Ok((stream, address)) => {
                // Windows accept 可能继承 listener 的 nonblocking；读写超时只适用于阻塞 socket。
                stream.set_nonblocking(false)?;
                return Ok((stream, address));
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "mock HTTP server accept timed out",
                    ));
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(error),
        }
    }
}

fn read_http_request(stream: &mut std::net::TcpStream) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut request = Vec::new();
    let mut buffer = [0; 2048];
    loop {
        let read = stream.read(&mut buffer).unwrap();
        if read == 0 {
            break;
        }
        request.extend_from_slice(&buffer[..read]);
        if request.windows(4).any(|part| part == b"\r\n\r\n") {
            break;
        }
    }
    String::from_utf8(request).unwrap()
}

fn write_http_response(stream: &mut std::net::TcpStream, content_type: &str, body: &[u8]) {
    stream
        .set_write_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
}

#[test]
fn cli_install_upgrade_rollback_and_uninstall_use_isolated_home() {
    let root = repo_root();
    let fixture = root
        .join("target/test-tmp")
        .join(format!("hub-cli-lifecycle-{}", uuid::Uuid::new_v4()));
    let source = fixture.join("sources");
    let home = fixture.join("home");
    assert!(fixture.starts_with(root.join("target")));
    fs::create_dir_all(&source).unwrap();
    create_package(&source.join("v1"), "1.0.0");
    let resolved_home = home.canonicalize().unwrap_or_else(|_| {
        fs::create_dir_all(&home).unwrap();
        home.canonicalize().unwrap()
    });
    assert!(resolved_home.starts_with(root.join("target")));

    run_hub(
        &home,
        &source,
        &["install", source.join("v1").to_str().unwrap()],
    );
    assert!(
        home.join("releases/com.example.lifecycle/1.0.0/main.exe")
            .is_file()
    );
    assert!(
        home.join("releases/com.example.lifecycle/current/main.exe")
            .is_file()
    );

    create_package(&source.join("v2"), "2.0.0");
    run_hub(&home, &source, &["upgrade", "com.example.lifecycle"]);
    assert!(
        home.join("releases/com.example.lifecycle/2.0.0/main.exe")
            .is_file()
    );
    let up_to_date = run_hub(&home, &source, &["upgrade", "com.example.lifecycle"]);
    assert!(String::from_utf8_lossy(&up_to_date.stdout).contains("已是最新版本 2.0.0"));

    run_hub(&home, &source, &["rollback", "com.example.lifecycle"]);
    run_hub(&home, &source, &["uninstall", "com.example.lifecycle"]);
    assert!(!home.join("releases/com.example.lifecycle").exists());
}

#[test]
#[allow(clippy::too_many_lines)]
fn cli_github_install_upgrade_rollback_uninstall_with_isolated_home() {
    let root = repo_root();
    let fixture = root
        .join("target/test-tmp")
        .join(format!("hub-cli-github-install-{}", uuid::Uuid::new_v4()));
    let package_v1 = fixture.join("package-v1");
    let package_v2 = fixture.join("package-v2");
    let home = fixture.join("home");
    create_package(&package_v1, "1.0.0");
    create_package(&package_v2, "2.0.0");
    fs::create_dir_all(&home).unwrap();
    assert!(
        home.canonicalize()
            .unwrap()
            .starts_with(root.join("target"))
    );
    let archive_v1 = package_archive(&package_v1);
    let archive_v2 = package_archive(&package_v2);
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let server_cancelled = Arc::new(AtomicBool::new(false));
    let _server_cancellation = HttpServerCancellation(server_cancelled.clone());
    let server = thread::spawn(move || {
        for (version, archive) in [
            ("1.0.0", archive_v1.clone()),
            ("1.0.0", archive_v1),
            ("2.0.0", archive_v2.clone()),
            ("2.0.0", archive_v2.clone()),
            ("2.0.0", archive_v2.clone()),
        ] {
            let release_body = format!(
                r#"{{"tag_name":"{version}","assets":[{{"name":"hub-tool.tar.gz","browser_download_url":"http://{address}/asset"}}],"tarball_url":"http://{address}/fallback"}}"#
            )
            .into_bytes();
            let (mut stream, _) = accept_http(&listener, &server_cancelled).unwrap();
            let request = read_http_request(&mut stream);
            assert!(request.starts_with("GET /repos/acme/tool/releases/latest "));
            assert!(
                request
                    .to_ascii_lowercase()
                    .contains("authorization: bearer test-token")
            );
            write_http_response(&mut stream, "application/json", &release_body);

            let (mut stream, _) = accept_http(&listener, &server_cancelled).unwrap();
            let request = read_http_request(&mut stream);
            assert!(request.starts_with("GET /asset "));
            assert!(
                request
                    .to_ascii_lowercase()
                    .contains("authorization: bearer test-token")
            );
            write_http_response(&mut stream, "application/octet-stream", &archive);
        }
    });

    let api_base = format!("http://{address}");
    let install = run_cli(
        &home,
        &["install", "https://github.com/acme/tool"],
        &[
            ("HUB_GITHUB_API_BASE", &api_base),
            ("HUB_GITHUB_TOKEN", "test-token"),
        ],
    );
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    assert!(
        home.join("releases/com.example.lifecycle/1.0.0/main.exe")
            .is_file()
    );

    let upgrade = run_cli(
        &home,
        &["upgrade", "com.example.lifecycle"],
        &[
            ("HUB_SOURCE", "https://github.com/acme/tool"),
            ("HUB_GITHUB_API_BASE", &api_base),
            ("HUB_GITHUB_TOKEN", "test-token"),
        ],
    );
    assert!(
        upgrade.status.success(),
        "{}",
        String::from_utf8_lossy(&upgrade.stderr)
    );
    assert!(
        home.join("releases/com.example.lifecycle/2.0.0/main.exe")
            .is_file()
    );

    let already_current = run_cli(
        &home,
        &["upgrade", "com.example.lifecycle"],
        &[
            ("HUB_SOURCE", "https://github.com/acme/tool"),
            ("HUB_GITHUB_API_BASE", &api_base),
            ("HUB_GITHUB_TOKEN", "test-token"),
        ],
    );
    assert!(already_current.status.success());
    assert!(String::from_utf8_lossy(&already_current.stdout).contains("已是最新版本 2.0.0"));

    run_hub(
        &home,
        Path::new("unused"),
        &["rollback", "com.example.lifecycle"],
    );
    run_hub(
        &home,
        Path::new("unused"),
        &["uninstall", "com.example.lifecycle"],
    );
    server.join().unwrap();
    assert!(!home.join("releases/com.example.lifecycle").exists());
}

#[test]
fn cli_install_rolls_back_materialized_tool_when_sqlite_cannot_open() {
    let root = repo_root();
    let fixture = root
        .join("target/test-tmp")
        .join(format!("hub-cli-install-rollback-{}", uuid::Uuid::new_v4()));
    let package = fixture.join("package");
    let home = fixture.join("home");
    create_package(&package, "1.0.0");
    fs::create_dir_all(home.join("data/hub.sqlite3")).unwrap();
    assert!(
        home.canonicalize()
            .unwrap()
            .starts_with(root.join("target"))
    );

    let output = run_cli(&home, &["install", package.to_str().unwrap()], &[]);
    assert!(!output.status.success());
    assert!(!home.join("releases/com.example.lifecycle/1.0.0").exists());
}

#[test]
fn cli_upgrade_rolls_back_new_version_when_sqlite_record_fails() {
    let root = repo_root();
    let fixture = root
        .join("target/test-tmp")
        .join(format!("hub-cli-upgrade-rollback-{}", uuid::Uuid::new_v4()));
    let source = fixture.join("sources");
    let home = fixture.join("home");
    create_package(&source.join("v1"), "1.0.0");
    fs::create_dir_all(&home).unwrap();
    assert!(
        home.canonicalize()
            .unwrap()
            .starts_with(root.join("target"))
    );
    run_hub(
        &home,
        &source,
        &["install", source.join("v1").to_str().unwrap()],
    );

    create_package(&source.join("v2"), "2.0.0");
    let connection = rusqlite::Connection::open(home.join("data/hub.sqlite3")).unwrap();
    connection
        .execute_batch(
            "CREATE TRIGGER fail_new_install BEFORE INSERT ON installed_tools BEGIN SELECT RAISE(ABORT, 'injected install record failure'); END;",
        )
        .unwrap();
    drop(connection);
    let output = run_cli(
        &home,
        &["upgrade", "com.example.lifecycle"],
        &[("HUB_SOURCE", source.to_str().unwrap())],
    );

    assert!(!output.status.success());
    assert!(
        home.join("releases/com.example.lifecycle/1.0.0/main.exe")
            .is_file()
    );
    assert!(!home.join("releases/com.example.lifecycle/2.0.0").exists());
}

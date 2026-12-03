//! hubd 对外部插件的生产启动、注册、调用和关闭验收。
use std::{
    fs::{self, File},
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
        return Err("HUB_HOME 必须位于 D:/HUB/target 项目测试根内".into());
    }
    let resolved = candidate
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !resolved.starts_with(&root) {
        return Err("解析后的 HUB_HOME 越出 D:/HUB/target 项目测试根".into());
    }
    Ok(resolved)
}

fn run_cli(home: &Path, args: &[&str]) -> Result<Output, String> {
    let home = validate_test_home(home)?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_hub"))
        .args(args)
        .env("HUB_HOME", home)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                return child.wait_with_output().map_err(|error| error.to_string());
            }
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("查询 CLI 子进程状态失败：{error}"));
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("CLI 超过 15 秒时限：{args:?}"));
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn invalid_test_home_is_rejected_before_cli_is_spawned() {
    let invalid = repo_root().join("sample executable");
    let error = run_cli(&invalid, &["version"]).unwrap_err();
    assert!(error.contains("HUB_HOME 必须位于 D:/HUB/target"));
}

fn wait_for_hubd(home: &Path, child: &mut Child) -> Result<(), String> {
    let endpoint = home.join("run/endpoint.json");
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if endpoint.is_file() {
            return Ok(());
        }
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            return Err(format!("hubd 提前退出：{status}"));
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err("等待 hubd endpoint.json 超时".into())
}

fn stop_hubd(home: &Path, child: &mut Child) -> Result<(), String> {
    let stop = run_cli(home, &["stop"])?;
    if !stop.status.success() {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!(
            "hub stop 失败：{}",
            String::from_utf8_lossy(&stop.stderr)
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
    let _ = child.kill();
    let _ = child.wait();
    Err("hubd 未在 10 秒内正常退出；已回收本测试创建的守护进程".into())
}

fn invoke(home: &Path, deny: bool) -> Result<Output, String> {
    let input = if deny {
        r#"{"deny":true}"#
    } else {
        r#"{"deny":false,"value":7}"#
    };
    run_cli(
        home,
        &["call", "com.example.target.run", "--input", input, "--json"],
    )
}

#[test]
#[allow(clippy::too_many_lines)]
fn hubd_starts_external_plugin_and_executes_its_middleware() {
    let root = repo_root();
    let fixture = root
        .join("target/test-tmp")
        .join(format!("production-plugin-host-{}", uuid::Uuid::new_v4()));
    let home = fixture.join("home");
    let plugin_root = fixture.join("plugin");
    let tool_root = home.join("releases/com.example.target/1.0.0");
    fs::create_dir_all(&plugin_root).unwrap();
    fs::create_dir_all(tool_root.join("schemas")).unwrap();
    fs::create_dir_all(home.join("plugins")).unwrap();
    assert!(validate_test_home(&home).unwrap().starts_with(&root));

    let plugin_entry_name = if cfg!(windows) {
        "plugin_fixture.exe"
    } else {
        "plugin_fixture"
    };
    fs::copy(
        env!("CARGO_BIN_EXE_hub_cli_external_plugin_fixture"),
        plugin_root.join(plugin_entry_name),
    )
    .unwrap();
    fs::write(
        plugin_root.join("hub.plugin.toml"),
        "runtime = \"exe\"\nentry = \"plugin_fixture\"\n\n[plugin]\nid = \"com.example.external\"\nname = \"External fixture\"\nversion = \"1.0.0\"\n\n[[implements]]\nextension = \"middleware\"\nid = \"guard\"\npriority = 12\n",
    )
    .unwrap();
    fs::write(
        home.join("plugins/com.example.external.json"),
        serde_json::to_vec(&serde_json::json!({
            "id":"com.example.external",
            "version":"1.0.0",
            "path":plugin_root,
            "enabled":true
        }))
        .unwrap(),
    )
    .unwrap();

    let tool_entry_name = if cfg!(windows) {
        "external_tool_fixture.exe"
    } else {
        "external_tool_fixture"
    };
    fs::copy(
        env!("CARGO_BIN_EXE_hub_cli_external_tool_fixture"),
        tool_root.join(tool_entry_name),
    )
    .unwrap();
    fs::write(
        tool_root.join("schemas/input.json"),
        br#"{"type":"object"}"#,
    )
    .unwrap();
    fs::write(
        tool_root.join("schemas/output.json"),
        br#"{"type":"object"}"#,
    )
    .unwrap();
    fs::write(
        tool_root.join("hub.tool.toml"),
        "[tool]\nid=\"com.example.target\"\nname=\"Target fixture\"\nversion=\"1.0.0\"\n[runtime]\nkind=\"exe\"\nentry=\"external_tool_fixture\"\nmode=\"oneshot\"\n[[provides]]\nname=\"run\"\ninput=\"schemas/input.json\"\noutput=\"schemas/output.json\"\n",
    )
    .unwrap();

    let log = File::create(fixture.join("hubd.log")).unwrap();
    let crash_marker = fixture.join("plugin-crashed-once.marker");
    let mut hubd = Command::new(env!("CARGO_BIN_EXE_hubd"))
        .env("HUB_HOME", validate_test_home(&home).unwrap())
        .env("HUB_PLUGIN_CRASH_ONCE_MARKER", &crash_marker)
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .unwrap();
    let ready = wait_for_hubd(&home, &mut hubd);
    let calls = if ready.is_ok() {
        (|| -> Result<(), String> {
            let restart_deadline = Instant::now() + Duration::from_secs(12);
            let mut restarted = false;
            while Instant::now() < restart_deadline {
                let denied = invoke(&home, true)?;
                if !denied.status.success()
                    && String::from_utf8_lossy(&denied.stderr).contains("external fixture denied")
                {
                    restarted = true;
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
            if !crash_marker.is_file() || !restarted {
                return Err("插件崩溃后未按退避策略重启并恢复 middleware 调用".into());
            }
            let allowed = invoke(&home, false)?;
            if !allowed.status.success() {
                return Err(format!(
                    "允许调用失败：{}",
                    String::from_utf8_lossy(&allowed.stderr)
                ));
            }
            Ok(())
        })()
    } else {
        ready
    };
    let stopped = stop_hubd(&home, &mut hubd);
    assert!(calls.is_ok(), "生产插件调用失败：{calls:?}");
    assert!(stopped.is_ok(), "hubd 正常关闭失败：{stopped:?}");
}

#[test]
fn hubd_rejects_external_plugins_with_wrong_tokens_or_descriptions() {
    let root = repo_root();
    let fixture = root
        .join("target/test-tmp")
        .join(format!("production-plugin-reject-{}", uuid::Uuid::new_v4()));
    let home = fixture.join("home");
    let plugin_root = fixture.join("plugins");
    fs::create_dir_all(&plugin_root).unwrap();
    fs::create_dir_all(home.join("plugins")).unwrap();
    assert!(
        validate_test_home(&home)
            .unwrap()
            .starts_with(root.join("target"))
    );

    for (id, version) in [
        ("com.example.bad-token", "1.0.0-bad-token"),
        ("com.example.bad-describe", "1.0.0-bad-describe"),
    ] {
        let package = plugin_root.join(id);
        fs::create_dir_all(&package).unwrap();
        let entry_name = if cfg!(windows) {
            "plugin_fixture.exe"
        } else {
            "plugin_fixture"
        };
        fs::copy(
            env!("CARGO_BIN_EXE_hub_cli_external_plugin_fixture"),
            package.join(entry_name),
        )
        .unwrap();
        fs::write(
            package.join("hub.plugin.toml"),
            format!(
                "runtime = \"exe\"\nentry = \"plugin_fixture\"\n\n[plugin]\nid = \"{id}\"\nname = \"Invalid fixture\"\nversion = \"{version}\"\n\n[[implements]]\nextension = \"middleware\"\nid = \"guard\"\npriority = 0\n"
            ),
        )
        .unwrap();
        fs::write(
            home.join(format!("plugins/{id}.json")),
            serde_json::to_vec(&serde_json::json!({
                "id":id,
                "version":version,
                "path":package,
                "enabled":true
            }))
            .unwrap(),
        )
        .unwrap();
    }

    let log_path = fixture.join("hubd.log");
    let log = File::create(&log_path).unwrap();
    let mut hubd = Command::new(env!("CARGO_BIN_EXE_hubd"))
        .env("HUB_HOME", validate_test_home(&home).unwrap())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .unwrap();
    let ready = wait_for_hubd(&home, &mut hubd);
    let rejected = if ready.is_ok() {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut wrong_token = false;
        let mut wrong_description = false;
        while Instant::now() < deadline {
            let output = run_cli(&home, &["status", "--json"]).unwrap();
            assert!(output.status.success());
            let status: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            for plugin in status["plugins"].as_array().unwrap() {
                if plugin["runtime_state"] != "failed" {
                    continue;
                }
                let error = plugin["error"].as_str().unwrap_or_default();
                wrong_token |=
                    plugin["id"] == "com.example.bad-token" && error.contains("外部插件 token");
                wrong_description |= plugin["id"] == "com.example.bad-describe"
                    && error.contains("plugin.describe implementations must exactly match");
            }
            if wrong_token && wrong_description {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        if wrong_token && wrong_description {
            Ok(())
        } else {
            Err(format!(
                "没有观察到两类握手拒绝：wrong_token={wrong_token}, wrong_description={wrong_description}"
            ))
        }
    } else {
        ready
    };
    let stopped = stop_hubd(&home, &mut hubd);
    assert!(rejected.is_ok(), "生产 hubd 未拒绝无效插件：{rejected:?}");
    assert!(stopped.is_ok(), "hubd 正常关闭失败：{stopped:?}");
}

#[test]
#[allow(clippy::too_many_lines)]
fn hubd_starts_plugins_by_dependencies_and_stops_them_in_reverse() {
    let root = repo_root();
    let fixture = root
        .join("target/test-tmp")
        .join(format!("production-plugin-order-{}", uuid::Uuid::new_v4()));
    let home = fixture.join("home");
    let plugin_root = fixture.join("plugins");
    fs::create_dir_all(&plugin_root).unwrap();
    fs::create_dir_all(home.join("plugins")).unwrap();
    assert!(
        validate_test_home(&home)
            .unwrap()
            .starts_with(root.join("target"))
    );

    for (id, dependency) in [
        ("com.example.lifecycle-dependency", None),
        (
            "com.example.lifecycle-dependent",
            Some("com.example.lifecycle-dependency"),
        ),
    ] {
        let package = plugin_root.join(id);
        fs::create_dir_all(&package).unwrap();
        let entry_name = if cfg!(windows) {
            "plugin_fixture.exe"
        } else {
            "plugin_fixture"
        };
        fs::copy(
            env!("CARGO_BIN_EXE_hub_cli_external_plugin_fixture"),
            package.join(entry_name),
        )
        .unwrap();
        let dependency_field = dependency.map_or_else(String::new, |dependency| {
            format!("dependencies = [\"{dependency}\"]\n")
        });
        fs::write(
            package.join("hub.plugin.toml"),
            format!(
                "runtime = \"exe\"\nentry = \"plugin_fixture\"\n\n[plugin]\nid = \"{id}\"\nname = \"Lifecycle fixture\"\nversion = \"1.0.0\"\n{dependency_field}\n[[implements]]\nextension = \"middleware\"\nid = \"guard\"\npriority = 0\n"
            ),
        )
        .unwrap();
        fs::write(
            home.join(format!("plugins/{id}.json")),
            serde_json::to_vec(&serde_json::json!({
                "id":id,
                "version":"1.0.0",
                "path":package,
                "enabled":true
            }))
            .unwrap(),
        )
        .unwrap();
    }

    let log_path = fixture.join("hubd.log");
    let log = File::create(&log_path).unwrap();
    let mut hubd = Command::new(env!("CARGO_BIN_EXE_hubd"))
        .env("HUB_HOME", validate_test_home(&home).unwrap())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .unwrap();
    let ready = wait_for_hubd(&home, &mut hubd);
    let ordered = if ready.is_ok() {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let log = fs::read_to_string(&log_path).unwrap_or_default();
            let dependency_started =
                log.find("plugin fixture lifecycle start com.example.lifecycle-dependency\n");
            let dependent_started =
                log.find("plugin fixture lifecycle start com.example.lifecycle-dependent\n");
            if dependency_started.is_some() && dependent_started.is_some() {
                break Ok(());
            }
            if Instant::now() >= deadline {
                break Err("hubd 未在时限内启动插件依赖链".into());
            }
            thread::sleep(Duration::from_millis(20));
        }
    } else {
        ready
    };
    let stopped = stop_hubd(&home, &mut hubd);
    let log = fs::read_to_string(&log_path).unwrap_or_default();
    let dependency_start =
        log.find("plugin fixture lifecycle start com.example.lifecycle-dependency\n");
    let dependent_start =
        log.find("plugin fixture lifecycle start com.example.lifecycle-dependent\n");
    let dependent_stop =
        log.find("plugin fixture lifecycle stop com.example.lifecycle-dependent\n");
    let dependency_stop =
        log.find("plugin fixture lifecycle stop com.example.lifecycle-dependency\n");
    assert!(ordered.is_ok(), "hubd 插件启动顺序验证失败：{ordered:?}");
    assert!(stopped.is_ok(), "hubd 正常关闭失败：{stopped:?}");
    assert!(
        dependency_start
            .zip(dependent_start)
            .is_some_and(|(dependency, dependent)| dependency < dependent),
        "hubd 没有按依赖优先顺序启动插件"
    );
    assert!(
        dependent_stop
            .zip(dependency_stop)
            .is_some_and(|(dependent, dependency)| dependent < dependency),
        "hubd 没有按反向依赖顺序停止插件"
    );
}

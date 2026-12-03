//! `<HUB_HOME>/bin/<tool_id>.exe` 固定轻量启动壳（Shim）：
//! 为操作系统右键菜单、文件关联与外部命令行提供永不随版本升级失效的固定入口，
//! 并根据当前激活运行态（`release` / `dev`）自动注入隔离的 `userdata` 与 `cache` 目录。
use anyhow::{Context, Result, bail};
use hub_plugins::{
    data_local::SqliteDataProvider,
    runtime::ProcessRuntime,
    tool_layout::{
        RunSource, ensure_tool_mode_dirs, release_current_dir, release_version_dir, repo_dir,
        resolve_effective_run_source, runtime_uv_cache_dir, runtime_uv_envs_dir, shim_path,
        sync_release_current_link,
    },
};
use hub_protocol::{RuntimeKind, load_tool_manifest};
use std::{
    path::{Component, Path, PathBuf},
    process::{Command, ExitCode},
};

fn main() -> ExitCode {
    match run_shim() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("hub-shim error: {error:#}");
            ExitCode::from(1)
        }
    }
}

fn run_shim() -> Result<u8> {
    let exe = std::env::current_exe().context("无法定位当前启动壳路径")?;
    let stem = exe
        .file_stem()
        .and_then(|s| s.to_str())
        .context("启动壳文件名无效")?;
    if stem == "hub-shim" {
        bail!("hub-shim 是模板二进制，请通过 <HUB_HOME>/bin/<tool_id>.exe 调用具体工具");
    }
    let tool_id = stem.to_owned();
    let home = resolve_home_from_exe(&exe);

    let (preferred, current_ver) = read_sqlite_state(&home, &tool_id);
    if let Some(version) = &current_ver {
        if release_version_dir(&home, &tool_id, version).is_dir()
            && !release_current_dir(&home, &tool_id).exists()
        {
            let _ = sync_release_current_link(&home, &tool_id, version);
        }
    }

    let current_dir = release_current_dir(&home, &tool_id);
    let dev_dir = repo_dir(&home, &tool_id);
    let has_release = current_dir.join("hub.tool.toml").is_file();
    let has_repo = dev_dir.join("hub.tool.toml").is_file();
    let run_source = resolve_effective_run_source(preferred, has_release, has_repo)
        .with_context(|| format!("工具 {tool_id} 既无已发布版本也无开发仓库"))?;

    let tool_root = match run_source {
        RunSource::Release => current_dir,
        RunSource::Dev => dev_dir,
    };
    let manifest = load_tool_manifest(tool_root.join("hub.tool.toml"))
        .map_err(|msg| anyhow::anyhow!("加载工具清单失败：{msg}"))?;
    let entry = validated_entry(&tool_root, &manifest)?;
    let (userdata_dir, cache_dir, temp_dir) = ensure_tool_mode_dirs(&home, &tool_id, run_source)
        .context("初始化工具数据与缓存目录失败")?;

    let mut command = match manifest.runtime.kind {
        RuntimeKind::Exe => Command::new(&entry),
        RuntimeKind::Node => {
            let node = std::env::var_os("HUB_NODE").unwrap_or_else(|| "node".into());
            let mut cmd = Command::new(node);
            cmd.arg(&entry);
            cmd
        }
        RuntimeKind::Python => {
            let uv = std::env::var_os("HUB_UV").unwrap_or_else(|| "uv".into());
            let mut cmd = Command::new(uv);
            cmd.arg("run").arg("--project").arg(&tool_root);
            if let Some(python) = &manifest.runtime.python {
                cmd.arg("--python").arg(python);
            }
            for dependency in &manifest.dependencies.python {
                cmd.arg("--with").arg(dependency);
            }
            cmd.env(
                "UV_PROJECT_ENVIRONMENT",
                runtime_uv_envs_dir(&home).join(ProcessRuntime::python_environment_id(&manifest)),
            );
            cmd.env("UV_CACHE_DIR", runtime_uv_cache_dir(&home));
            cmd.arg(&entry);
            cmd
        }
        RuntimeKind::Dcc => bail!("DCC attached 工具需由对应宿主进程启动"),
    };

    command
        .args(std::env::args_os().skip(1))
        .env("HUB_HOME", &home)
        .env("HUB_TOOL_ID", &tool_id)
        .env("HUB_TOOL_RUN_SOURCE", run_source.as_str())
        .env("HUB_TOOL_DATA_DIR", &userdata_dir)
        .env("HUB_TOOL_CACHE_DIR", &cache_dir)
        .env("HUB_TOOL_BIN", shim_path(&home, &tool_id))
        .env("TMP", &temp_dir)
        .env("TEMP", &temp_dir)
        .env("TMPDIR", &temp_dir);

    if std::env::var_os("HUB_ENDPOINT").is_none() {
        let endpoint_path = home.join("run/endpoint.json");
        if let Ok(raw) = std::fs::read_to_string(endpoint_path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let (Some(host), Some(port)) = (val["host"].as_str(), val["port"].as_u64()) {
                    command.env("HUB_ENDPOINT", format!("{host}:{port}"));
                }
            }
        }
    }

    let status = command.status().context("启动目标工具进程失败")?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok(status.code().unwrap_or(1) as u8)
}

fn resolve_home_from_exe(exe: &Path) -> PathBuf {
    if let Some(bin_dir) = exe.parent() {
        if bin_dir.file_name().and_then(|s| s.to_str()) == Some("bin") {
            if let Some(home) = bin_dir.parent() {
                return home.to_path_buf();
            }
        }
    }
    hub_cli::home()
}

fn read_sqlite_state(home: &Path, tool_id: &str) -> (Option<RunSource>, Option<String>) {
    let db = home.join("data/hub.sqlite3");
    if !db.is_file() {
        return (None, None);
    }
    let Ok(provider) = SqliteDataProvider::open(db) else {
        return (None, None);
    };
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return (None, None);
    };
    let preferred = rt
        .block_on(provider.tool_run_source(tool_id))
        .ok()
        .flatten();
    let current = rt
        .block_on(provider.current_version(tool_id))
        .ok()
        .flatten();
    (preferred, current)
}

fn validated_entry(root: &Path, manifest: &hub_protocol::ToolManifest) -> Result<PathBuf> {
    let relative = Path::new(&manifest.runtime.entry);
    if relative.is_absolute()
        || relative.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        bail!("清单 runtime.entry 必须是工具目录内的相对路径");
    }
    let mut candidate = root.join(relative);
    if cfg!(windows) && manifest.runtime.kind == RuntimeKind::Exe && !candidate.is_file() {
        let with_exe = candidate.with_extension("exe");
        if with_exe.is_file() {
            candidate = with_exe;
        }
    }
    let canonical_root = root.canonicalize().context("工具目录不可读")?;
    let canonical_entry = candidate
        .canonicalize()
        .with_context(|| format!("入口文件不存在：{}", candidate.display()))?;
    if !canonical_entry.starts_with(&canonical_root) {
        bail!("入口文件越出工具目录边界");
    }
    Ok(candidate)
}

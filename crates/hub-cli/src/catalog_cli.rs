//! 桌面可安装目录固定CLI入口；不启动daemon、不改current、不暗中安装。
use super::{
    Path, Result, action, bail, config, configured_source_at, home, json, signature_policy,
};

pub(super) fn source_at(
    source: &str,
    home: &Path,
    tools: &Path,
) -> Result<Box<dyn hub_core::Source>> {
    if source.starts_with("https://github.com/") {
        return configured_source_at(source, home, tools);
    }
    let path = Path::new(source);
    if !path.is_absolute() || !path.is_dir() {
        bail!("目录来源必须是用户明确配置的绝对目录");
    }
    let limits = hub_cas::transfer::TransferLimits {
        max_archive_bytes: config::DaemonConfig::load(home)?.source_archive_max_bytes,
        ..Default::default()
    };
    Ok(Box::new(
        hub_plugins::source_local::LocalDirectorySource::open_with_signature_policy(
            path,
            tools,
            home.join("store"),
            signature_policy(home)?,
        )
        .map_err(anyhow::Error::msg)?
        .with_archive_limits(limits)
        .with_catalog_scope(),
    ))
}

pub(super) fn list(source: &str, as_json: bool) -> Result<()> {
    let home = home();
    let _lock = hub_cas::ProcessLock::acquire(home.join("install.lock"))?;
    let cas = hub_cas::CasStore::open(home.join("store"))?;
    let _lease = cas.protect()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let source = source_at(
        source,
        &home,
        &hub_plugins::tool_layout::releases_root(&home),
    )?;
    let items = runtime
        .block_on(hub_plugins::catalog::discover_catalog(&*source))
        .map_err(anyhow::Error::msg)?;
    if as_json {
        println!("{}", serde_json::to_string(&items)?);
        Ok(())
    } else {
        action(
            false,
            "已读取显式来源清单，未安装或启动工具",
            json!({"items":items}),
        )
    }
}

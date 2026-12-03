//! 仅用于项目 target 内隔离的独立进程竞争/传输验收，不是公开管理 CLI。
use hub_cas::{
    CasStore, SignaturePolicy,
    transfer::{TransferLimits, TransferManifest},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn checked(path: &Path, target: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let path = path.canonicalize()?;
    if !path.starts_with(target) {
        return Err("fixture 路径必须位于项目 target".into());
    }
    Ok(path)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let mode = arguments.next().ok_or("缺少模式")?;
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()?;
    let home = checked(
        &PathBuf::from(std::env::var_os("HUB_HOME").ok_or("缺少 HUB_HOME")?),
        &target,
    )?;
    let store = CasStore::open(home.join("store"))?;
    match mode.to_str().ok_or("模式不是 UTF-8")? {
        "put" => {
            let path = checked(&PathBuf::from(arguments.next().ok_or("缺少输入")?), &target)?;
            let (hash, size) = store.put(path)?;
            println!("{}", serde_json::json!({"hash":hash,"size":size}));
        }
        "gc" => println!(
            "{}",
            store.collect_garbage_from_installations(home.join("releases"))?
        ),
        "verify" => println!("{}", store.verify_all()?),
        "lease-publish" => {
            let _lease = store.protect()?;
            let path = checked(&PathBuf::from(arguments.next().ok_or("缺少输入")?), &target)?;
            let artifact = store.ingest_directory(path)?;
            #[cfg(feature = "test-hooks")]
            hub_cas::test_checkpoint("cas-before-root");
            let root = home.join("releases/fixture/1.0.0");
            store.materialize(&artifact, &root)?;
            fs::write(
                root.join("hub.artifact.json"),
                serde_json::to_vec(&artifact)?,
            )?;
            #[cfg(feature = "test-hooks")]
            hub_cas::test_checkpoint("cas-after-root");
            println!("published");
        }
        "pack" => {
            let _lease = store.protect()?;
            let path = checked(&PathBuf::from(arguments.next().ok_or("缺少输入")?), &target)?;
            let output = PathBuf::from(arguments.next().ok_or("缺少输出")?);
            let parent = checked(output.parent().ok_or("无输出父目录")?, &target)?;
            let output = parent.join(output.file_name().ok_or("无输出文件名")?);
            if output.exists() {
                return Err("输出已存在".into());
            }
            let mut artifact = store.ingest_directory(&path)?;
            artifact.files.retain(|file| {
                file.path != Path::new("hub.artifact.json")
                    && file.path != Path::new("hub.artifact.sig.json")
            });
            let signature = fs::read(path.join("hub.artifact.sig.json"))
                .ok()
                .map(|bytes| serde_json::from_slice(&bytes))
                .transpose()?;
            let manifest = TransferManifest::new(&artifact, signature)?;
            let file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(output)?;
            store.export_archive(&manifest, file, &TransferLimits::default())?;
            println!("{}", serde_json::to_string(&manifest)?);
        }
        "unpack" => {
            let path = checked(&PathBuf::from(arguments.next().ok_or("缺少输入")?), &target)?;
            let manifest = store.import_archive(
                fs::File::open(path)?,
                &SignaturePolicy::default(),
                &TransferLimits::default(),
            )?;
            println!("{}", serde_json::to_string(&manifest)?);
        }
        _ => return Err("未知模式".into()),
    }
    Ok(())
}

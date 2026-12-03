//! 仅测试使用公开固定测试密钥，为真实 CLI 验签 fixture 生成与 CAS 完全相同的清单签名。
use ed25519_dalek::{Signer, SigningKey};
use std::{fmt::Write, path::PathBuf};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut output, byte| {
        write!(output, "{byte:02x}").unwrap();
        output
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let package = PathBuf::from(std::env::args_os().nth(1).ok_or("缺少包路径")?).canonicalize()?;
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()?;
    if !package.starts_with(&target) {
        return Err("fixture 路径必须位于项目 target".into());
    }
    let store = hub_cas::CasStore::open(target.join("test-tmp/c06-signature-cas"))?;
    let mut manifest = store.ingest_directory(&package)?;
    manifest.files.retain(|file| {
        file.path != std::path::Path::new("hub.artifact.sig.json")
            && file.path != std::path::Path::new("hub.artifact.json")
    });
    let key = SigningKey::from_bytes(&[7; 32]);
    let signature = hub_cas::ArtifactSignature {
        key_id: "test-key".into(),
        signature: hex(&key.sign(&manifest.signing_bytes()?).to_bytes()),
    };
    println!(
        "{}",
        serde_json::json!({"signature":signature,"artifact":manifest,"public_key":hex(&key.verifying_key().to_bytes())})
    );
    Ok(())
}

//! 受控UI资源URI解析。未通过真实WebView隔离前主页面CSP仍禁用frame。
use crate::BridgeError;
pub(crate) fn entry_url(context: &str, entry: &str) -> Result<String, BridgeError> {
    if !crate::ui_transport::canonical_uuid(context) {
        return Err(denied());
    }
    let entry = hub_plugins::ui_resource::decode_path(entry).map_err(|_| denied())?;
    let base = if cfg!(windows) {
        format!("http://hub-ui.{context}.localhost/")
    } else {
        format!("hub-ui://{context}.localhost/")
    };
    let mut url = url::Url::parse(&base).map_err(|_| denied())?;
    url.set_path(&entry);
    Ok(url.into())
}
fn denied() -> BridgeError {
    BridgeError::new("permission", "工具界面资源地址被拒绝")
}
pub(crate) fn parse_uri(uri: &str) -> Result<(String, String), BridgeError> {
    if uri.len() > 2304 {
        return Err(denied());
    }
    let parsed = url::Url::parse(uri).map_err(|_| denied())?;
    let host = parsed.host_str().ok_or_else(denied)?;
    let context = match parsed.scheme() {
        "hub-ui" => host.strip_suffix(".localhost"),
        "http" => host
            .strip_prefix("hub-ui.")
            .and_then(|host| host.strip_suffix(".localhost")),
        _ => None,
    }
    .ok_or_else(denied)?;
    if !crate::ui_transport::canonical_uuid(context)
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(denied());
    }
    let raw_path = uri
        .split_once("://")
        .and_then(|(_, authority)| authority.find('/').map(|index| &authority[index..]))
        .ok_or_else(denied)?;
    // URL规范化会折叠dot segment；必须在读取前比较原始串，不能把编码穿越洗成合法路径。
    if raw_path != parsed.path() {
        return Err(denied());
    }
    let path = parsed.path().strip_prefix('/').ok_or_else(denied)?;
    hub_plugins::ui_resource::decode_path(path).map_err(|_| denied())?;
    Ok((context.into(), path.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contexts_have_distinct_origins_and_old_shared_origin_is_rejected() {
        let a = uuid::Uuid::new_v4().to_string();
        let b = uuid::Uuid::new_v4().to_string();
        let a_url = entry_url(&a, "ui/index.html").unwrap();
        let b_url = entry_url(&b, "ui/index.html").unwrap();
        assert_ne!(
            url::Url::parse(&a_url).unwrap().origin(),
            url::Url::parse(&b_url).unwrap().origin()
        );
        assert_eq!(
            parse_uri(&a_url).unwrap(),
            (a.clone(), "ui/index.html".into())
        );
        assert_eq!(
            parse_uri(&format!("hub-ui://{a}.localhost/ui/index.html"))
                .unwrap()
                .0,
            a
        );
        assert!(parse_uri(&format!("http://hub-ui.localhost/{b}/ui/index.html")).is_err());
        assert!(parse_uri(&format!("http://hub-ui.{b}.localhost.evil/ui/index.html")).is_err());
    }
}

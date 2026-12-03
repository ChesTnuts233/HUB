// HUB local patch. Upstream license: Apache-2.0 OR MIT.
// WebView2 injects document-created scripts into every frame. Preserve the
// explicit all-frame option, but do not run privileged main-only scripts there.
pub(crate) fn for_frame(script: String, main_only: bool) -> String {
  if main_only {
    // Keep a newline before the closing brace even with a trailing // comment.
    format!(
            "if (window.top === window && ((window.location.protocol === 'http:' && window.location.host === 'tauri.localhost') || (window.location.protocol === 'tauri:' && window.location.host === 'localhost'))) {{\n{script}\n}}\n"
        )
  } else {
    script
  }
}

// HUB-only fork policy; do not treat same URL as proof of a frame identity.
pub(crate) fn trusted_source(source: &str) -> bool {
  let (rest, expected) = if let Some(rest) = source.strip_prefix("http://") {
    (rest, "tauri.localhost")
  } else if let Some(rest) = source.strip_prefix("tauri://") {
    (rest, "localhost")
  } else {
    return false;
  };
  rest.split(['/', '?', '#']).next() == Some(expected)
}

//! 安全有界读取 HUB 引擎核心日志目录（`<HUB_HOME>/logs/*.log`），不跟随符号链接或重解析点。
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const MAX_FILES: usize = 32;
const MAX_TAIL_BYTES: u64 = 64 * 1024;
const MAX_RETURNED_ENTRIES: usize = 200;
const MAX_LINE_BYTES: usize = 2048;

pub(crate) fn read_recent(home: &Path) -> Vec<Value> {
    let logs_dir = home.join("logs");
    if is_reparse_or_symlink(home) || is_reparse_or_symlink(&logs_dir) {
        return Vec::new();
    }
    let Ok(read_dir) = fs::read_dir(&logs_dir) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in read_dir.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() || !file_type.is_file() {
            continue;
        }
        let path = entry.path();
        if is_reparse_or_symlink(&path) {
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("log") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|name| name.to_str()) else {
            continue;
        };
        if stem.is_empty() || stem.len() > 200 {
            continue;
        }
        let modified = entry.metadata().ok().and_then(|meta| meta.modified().ok());
        files.push((stem.to_owned(), path, modified));
    }
    // 优先保证 hubd 核心日志被包含，其余按最近修改时间倒序取前 MAX_FILES 个。
    files.sort_by(|left, right| {
        let left_hubd = left.0 == "hubd";
        let right_hubd = right.0 == "hubd";
        right_hubd
            .cmp(&left_hubd)
            .then_with(|| right.2.cmp(&left.2))
            .then_with(|| left.0.cmp(&right.0))
    });
    files.truncate(MAX_FILES);

    let mut parsed = Vec::new();
    for (file_source, path, _) in files {
        for (line_index, line) in read_tail_lines(&path).into_iter().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let record = parse_log_line(&file_source, line_index, &line);
            parsed.push(record);
        }
    }
    // 有明确 ISO 时间戳的按时间升序排列；无时间戳的工具历史行保序跟在前面。
    parsed.sort_by(|left, right| left.sort_key.cmp(&right.sort_key));
    if parsed.len() > MAX_RETURNED_ENTRIES {
        parsed.drain(..parsed.len() - MAX_RETURNED_ENTRIES);
    }
    parsed
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            json!({
                "id": format!("engine-log-{index}"),
                "timestamp": entry.timestamp,
                "level": entry.level,
                "source": entry.source,
                "message": entry.message,
            })
        })
        .collect()
}

struct ParsedLine {
    sort_key: (u8, String, usize),
    timestamp: Option<String>,
    level: String,
    source: String,
    message: String,
}

fn parse_log_line(file_source: &str, line_index: usize, raw: &str) -> ParsedLine {
    let trimmed = truncate_utf8(raw.trim_end_matches(['\r', '\n']), MAX_LINE_BYTES);
    // 标准引擎核心日志格式：`2026-12-01T00:20:00.123Z [INFO] [source] message`
    if let Some((first, rest)) = trimmed.split_once(' ') {
        if looks_like_iso_timestamp(first) {
            let rest = rest.trim_start();
            if let Some(after_open) = rest.strip_prefix('[') {
                if let Some((level_raw, remainder)) = after_open.split_once(']') {
                    let level = normalize_level(level_raw);
                    let remainder = remainder.trim_start();
                    let (source, message) = if let Some(source_open) = remainder.strip_prefix('[') {
                        if let Some((src, msg)) = source_open.split_once(']') {
                            (
                                if src.is_empty() {
                                    file_source.to_owned()
                                } else {
                                    truncate_utf8(src, 128)
                                },
                                msg.trim_start().to_owned(),
                            )
                        } else {
                            (file_source.to_owned(), remainder.to_owned())
                        }
                    } else {
                        (file_source.to_owned(), remainder.to_owned())
                    };
                    return ParsedLine {
                        sort_key: (1, first.to_owned(), line_index),
                        timestamp: Some(first.to_owned()),
                        level,
                        source,
                        message,
                    };
                }
            }
        }
    }
    // 工具子进程原始行：`[stderr] ...` 或 `[stdout] ...` 或普通行
    if let Some(msg) = trimmed.strip_prefix("[stderr]") {
        return ParsedLine {
            sort_key: (0, file_source.to_owned(), line_index),
            timestamp: None,
            level: "error".into(),
            source: file_source.to_owned(),
            message: msg.trim_start().to_owned(),
        };
    }
    if let Some(msg) = trimmed.strip_prefix("[stdout]") {
        return ParsedLine {
            sort_key: (0, file_source.to_owned(), line_index),
            timestamp: None,
            level: "info".into(),
            source: file_source.to_owned(),
            message: msg.trim_start().to_owned(),
        };
    }
    let inferred_level = if trimmed.contains("failed") || trimmed.contains("error") {
        "error"
    } else {
        "info"
    };
    ParsedLine {
        sort_key: (0, file_source.to_owned(), line_index),
        timestamp: None,
        level: inferred_level.into(),
        source: file_source.to_owned(),
        message: trimmed,
    }
}

fn normalize_level(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "trace" => "trace".into(),
        "debug" => "debug".into(),
        "warn" | "warning" => "warn".into(),
        "error" | "fatal" => "error".into(),
        _ => "info".into(),
    }
}

fn looks_like_iso_timestamp(token: &str) -> bool {
    let bytes = token.as_bytes();
    bytes.len() >= 20
        && bytes.len() <= 32
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes.ends_with(b"Z")
}

fn read_tail_lines(path: &Path) -> Vec<String> {
    let Ok(mut file) = fs::File::open(path) else {
        return Vec::new();
    };
    let Ok(metadata) = file.metadata() else {
        return Vec::new();
    };
    let len = metadata.len();
    let offset = len.saturating_sub(MAX_TAIL_BYTES);
    if offset > 0 && file.seek(SeekFrom::Start(offset)).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if file.take(MAX_TAIL_BYTES).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    // 截断读取时丢弃可能半截的首行。
    if offset > 0 && !lines.is_empty() {
        lines.remove(0);
    }
    lines
}

fn truncate_utf8(value: &str, max: usize) -> String {
    let mut end = value.len().min(max);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_owned()
}

fn is_reparse_or_symlink(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_structured_and_legacy_tool_log_lines() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("hub-engine-logs-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(dir.join("logs")).unwrap();
        fs::write(
            dir.join("logs/hubd.log"),
            "2026-12-01T00:10:00.100Z [INFO] [hubd] daemon started\n2026-12-01T00:10:02.250Z [WARN] [com.example.tool] slow call\n",
        )
        .unwrap();
        fs::write(
            dir.join("logs/com.example.tool.log"),
            "[stdout] ready\n[stderr] failed to open file\n",
        )
        .unwrap();
        let items = read_recent(&dir);
        assert_eq!(items.len(), 4);
        assert_eq!(items[0]["source"], "com.example.tool");
        assert_eq!(items[0]["level"], "info");
        assert_eq!(items[1]["level"], "error");
        assert_eq!(items[2]["source"], "hubd");
        assert_eq!(items[2]["message"], "daemon started");
        assert_eq!(items[3]["level"], "warn");
        let _ = fs::remove_dir_all(dir);
    }
}

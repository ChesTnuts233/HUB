//! 桌面个人目录视图；写接口仅供可信宿主，不经通用 `DataProvider` KV 暴露。
use super::SqliteDataProvider;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Deserializer, Serialize};

/// 个人显示偏好，不改变安装状态或调用权限。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryPreference {
    /// 同组中置顶优先。
    pub pinned: bool,
    /// 同组内越小越靠前，范围 0..=1000000。
    pub order: u32,
    /// 是否在默认目录可见；隐藏项仍可在管理视图中恢复。
    pub visible: bool,
}
impl Default for DirectoryPreference {
    fn default() -> Self {
        Self {
            pinned: false,
            order: 0,
            visible: true,
        }
    }
}

/// 白名单增量更新；缺省保留，显式 null/未知键拒绝。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectoryPreferencePatch {
    /// 可选置顶选择。
    #[serde(default, deserialize_with = "present")]
    pub pinned: Option<bool>,
    /// 可选排序值。
    #[serde(default, deserialize_with = "present")]
    pub order: Option<u32>,
    /// 可选可见性。
    #[serde(default, deserialize_with = "present")]
    pub visible: Option<bool>,
}
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}
impl DirectoryPreferencePatch {
    /// 在任何数据库操作之前验证白名单值。
    ///
    /// # Errors
    /// 空更新或排序值越界时拒绝。
    pub fn validate(&self) -> Result<(), String> {
        if self.pinned.is_none() && self.order.is_none() && self.visible.is_none() {
            return Err("目录偏好至少需要一个字段".into());
        }
        if self.order.is_some_and(|value| value > 1_000_000) {
            return Err("目录排序值必须在0..=1000000之间".into());
        }
        Ok(())
    }
}

/// `DataProvider` 的已装当前版本及个人视图；包含隐藏项以便恢复。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryEntry {
    /// 当前已安装工具 ID。
    pub tool_id: String,
    /// 当前版本。
    pub version: String,
    /// 已装制品身份，旧登记可为空。
    pub artifact_hash: Option<String>,
    /// 持久化选择或兼容默认值。
    pub preference: DirectoryPreference,
}

pub(super) fn initialize(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS desktop_directory_preferences (
         tool_id TEXT PRIMARY KEY,
         pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN (0,1)),
         sort_order INTEGER NOT NULL DEFAULT 0 CHECK(sort_order BETWEEN 0 AND 1000000),
         visible INTEGER NOT NULL DEFAULT 1 CHECK(visible IN (0,1)));
         CREATE TABLE IF NOT EXISTS tool_run_sources (
         tool_id TEXT PRIMARY KEY,
         run_source TEXT NOT NULL CHECK(run_source IN ('release','dev')),
         updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);",
        )
        .map_err(|error| error.to_string())
}

fn read_view(connection: &Connection) -> Result<Vec<DirectoryEntry>, String> {
    let mut statement = connection.prepare(
        "SELECT ct.tool_id, ct.version, it.artifact_hash,
         COALESCE(p.pinned,0), COALESCE(p.sort_order,0), COALESCE(p.visible,1)
         FROM current_tools ct JOIN installed_tools it ON it.tool_id=ct.tool_id AND it.version=ct.version
         LEFT JOIN desktop_directory_preferences p ON p.tool_id=ct.tool_id
         ORDER BY COALESCE(p.pinned,0) DESC, COALESCE(p.sort_order,0), ct.tool_id LIMIT 10001"
    ).map_err(|error| error.to_string())?;
    let items = statement
        .query_map([], |row| {
            Ok(DirectoryEntry {
                tool_id: row.get(0)?,
                version: row.get(1)?,
                artifact_hash: row.get(2)?,
                preference: DirectoryPreference {
                    pinned: row.get(3)?,
                    order: row.get(4)?,
                    visible: row.get(5)?,
                },
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    if items.len() > 10_000 {
        return Err("目录已超过10000项返回预算".into());
    }
    Ok(items)
}

impl SqliteDataProvider {
    /// 返回由 `DataProvider` 决定顺序的个人目录，绝不隐式删除隐藏工具。
    ///
    /// # Errors
    /// `SQLite` 查询或存储字段损坏时失败。
    pub async fn directory_view(&self) -> Result<Vec<DirectoryEntry>, String> {
        read_view(&*self.connection.lock().await)
    }

    /// 可信宿主原子合并偏好并在同一事务中返回目录；普通 data.set 无法写此表。
    ///
    /// # Errors
    /// 非严格工具 ID、空/越界更新、工具非 current、容量上限或 `SQLite` 错误时失败。
    pub async fn set_directory_preference(
        &self,
        tool_id: &str,
        patch: DirectoryPreferencePatch,
    ) -> Result<Vec<DirectoryEntry>, String> {
        patch.validate()?;
        if tool_id.is_empty()
            || tool_id.len() > 200
            || tool_id.starts_with('-')
            || tool_id.contains("..")
            || !tool_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        {
            return Err("工具ID无效".into());
        }
        let mut connection = self.connection.lock().await;
        // IMMEDIATE 让多个宿主连接的读/改/写在一个数据库事务内串行，不丢增量更新。
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let installed = transaction
            .query_row(
                "SELECT 1 FROM current_tools WHERE tool_id=?1",
                [tool_id],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(|error| error.to_string())?
            .is_some();
        if !installed {
            return Err("工具不是已安装的当前目录成员".into());
        }
        let count: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM desktop_directory_preferences",
                [],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        let exists = transaction
            .query_row(
                "SELECT 1 FROM desktop_directory_preferences WHERE tool_id=?1",
                [tool_id],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(|error| error.to_string())?
            .is_some();
        if count >= 10_000 && !exists {
            return Err("目录偏好记录已达10000项上限".into());
        }
        transaction.execute(
            "INSERT INTO desktop_directory_preferences(tool_id,pinned,sort_order,visible)
             VALUES (?1,COALESCE(?2,0),COALESCE(?3,0),COALESCE(?4,1))
             ON CONFLICT(tool_id) DO UPDATE SET
             pinned=COALESCE(?2,pinned),sort_order=COALESCE(?3,sort_order),visible=COALESCE(?4,visible)",
            params![tool_id,patch.pinned,patch.order,patch.visible],
        ).map_err(|error| error.to_string())?;
        let view = read_view(&transaction)?;
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(view)
    }

    /// 读取所有已登记工具的显示偏好映射（含仅存在于 `repos/<id>` 的开发态工具）。
    ///
    /// # Errors
    /// `SQLite` 查询失败时返回错误。
    pub async fn all_directory_preferences(
        &self,
    ) -> Result<std::collections::HashMap<String, DirectoryPreference>, String> {
        let connection = self.connection.lock().await;
        let mut statement = connection
            .prepare(
                "SELECT tool_id, pinned, sort_order, visible FROM desktop_directory_preferences LIMIT 10001",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    DirectoryPreference {
                        pinned: row.get(1)?,
                        order: row.get(2)?,
                        visible: row.get(3)?,
                    },
                ))
            })
            .map_err(|error| error.to_string())?
            .collect::<Result<std::collections::HashMap<_, _>, _>>()
            .map_err(|error| error.to_string())?;
        Ok(rows)
    }

    /// 为已知存在的工具（已发布版本或开发仓库工具）保存个人目录显示偏好。
    ///
    /// # Errors
    /// 参数非法、容量超限或数据库提交失败时返回错误。
    pub async fn set_known_tool_directory_preference(
        &self,
        tool_id: &str,
        patch: DirectoryPreferencePatch,
    ) -> Result<Vec<DirectoryEntry>, String> {
        patch.validate()?;
        if tool_id.is_empty()
            || tool_id.len() > 200
            || tool_id.starts_with('-')
            || tool_id.contains("..")
            || !tool_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        {
            return Err("工具ID无效".into());
        }
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let count: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM desktop_directory_preferences",
                [],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        let exists = transaction
            .query_row(
                "SELECT 1 FROM desktop_directory_preferences WHERE tool_id=?1",
                [tool_id],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(|error| error.to_string())?
            .is_some();
        if count >= 10_000 && !exists {
            return Err("目录偏好记录已达10000项上限".into());
        }
        transaction
            .execute(
                "INSERT INTO desktop_directory_preferences(tool_id,pinned,sort_order,visible)
                 VALUES (?1,COALESCE(?2,0),COALESCE(?3,0),COALESCE(?4,1))
                 ON CONFLICT(tool_id) DO UPDATE SET
                 pinned=COALESCE(?2,pinned),sort_order=COALESCE(?3,sort_order),visible=COALESCE(?4,visible)",
                params![tool_id, patch.pinned, patch.order, patch.visible],
            )
            .map_err(|error| error.to_string())?;
        let view = read_view(&transaction)?;
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(view)
    }

    /// 读取全部工具持久化的显式运行源选择（`release` 或 `dev`）。
    ///
    /// # Errors
    /// `SQLite` 查询失败时返回错误。
    pub async fn tool_run_sources(
        &self,
    ) -> Result<std::collections::HashMap<String, crate::tool_layout::RunSource>, String> {
        let connection = self.connection.lock().await;
        let mut statement = connection
            .prepare("SELECT tool_id, run_source FROM tool_run_sources")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                let id: String = row.get(0)?;
                let raw: String = row.get(1)?;
                Ok((id, raw))
            })
            .map_err(|error| error.to_string())?;
        let mut map = std::collections::HashMap::new();
        for item in rows {
            let (id, raw) = item.map_err(|error| error.to_string())?;
            if let Some(source) = crate::tool_layout::RunSource::parse(&raw) {
                map.insert(id, source);
            }
        }
        Ok(map)
    }

    /// 查询单个工具的显式运行源偏好。
    ///
    /// # Errors
    /// `SQLite` 查询失败时返回错误。
    pub async fn tool_run_source(
        &self,
        tool_id: &str,
    ) -> Result<Option<crate::tool_layout::RunSource>, String> {
        let connection = self.connection.lock().await;
        let raw: Option<String> = connection
            .query_row(
                "SELECT run_source FROM tool_run_sources WHERE tool_id = ?1",
                [tool_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        Ok(raw
            .as_deref()
            .and_then(crate::tool_layout::RunSource::parse))
    }

    /// 持久化单个工具的显式运行源（`release` 或 `dev`）。
    ///
    /// # Errors
    /// 工具 ID 非法或 `SQLite` 写入失败时返回错误。
    pub async fn set_tool_run_source(
        &self,
        tool_id: &str,
        source: crate::tool_layout::RunSource,
    ) -> Result<(), String> {
        if tool_id.is_empty()
            || tool_id.len() > 200
            || tool_id.starts_with('-')
            || tool_id.contains("..")
            || !tool_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        {
            return Err("工具ID无效".into());
        }
        let connection = self.connection.lock().await;
        connection
            .execute(
                "INSERT INTO tool_run_sources(tool_id, run_source) VALUES (?1, ?2)
                 ON CONFLICT(tool_id) DO UPDATE SET run_source = excluded.run_source, updated_at = CURRENT_TIMESTAMP",
                params![tool_id, source.as_str()],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_core::DataProvider;
    use serde_json::json;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn directory_multiple_connections_merge_and_failed_commit_keeps_all_fields() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("directory-concurrent-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let database = root.join("hub.sqlite3");
        let provider = SqliteDataProvider::open(&database).unwrap();
        provider
            .record_install("tool.a", "1.0.0", None, true)
            .await
            .unwrap();
        let runtime = tokio::runtime::Handle::current();
        let writers_ready = std::sync::Arc::new(std::sync::Barrier::new(3));
        let mut tasks = Vec::new();
        // 真实不同 SQLite 连接同时写不同字段，不借进程内 Mutex 冒充数据库串行。
        for patch in [
            json!({"pinned":true}),
            json!({"visible":false}),
            json!({"order":19}),
        ] {
            let provider = SqliteDataProvider::open(&database).unwrap();
            let runtime = runtime.clone();
            let writers_ready = writers_ready.clone();
            tasks.push(tokio::task::spawn_blocking(move || {
                writers_ready.wait();
                runtime.block_on(
                    provider
                        .set_directory_preference("tool.a", serde_json::from_value(patch).unwrap()),
                )
            }));
        }
        for task in tasks {
            task.await.unwrap().unwrap();
        }
        let before = provider.directory_view().await.unwrap();
        assert_eq!(
            before[0].preference,
            DirectoryPreference {
                pinned: true,
                order: 19,
                visible: false
            }
        );
        {
            let connection = provider.connection.lock().await;
            connection.execute_batch("CREATE TRIGGER deny_preference BEFORE UPDATE ON desktop_directory_preferences BEGIN SELECT RAISE(ABORT,'test reject'); END;").unwrap();
        }
        let patch =
            serde_json::from_value(json!({"pinned":false,"visible":true,"order":0})).unwrap();
        assert!(
            provider
                .set_directory_preference("tool.a", patch)
                .await
                .is_err()
        );
        assert_eq!(provider.directory_view().await.unwrap(), before);
    }

    #[tokio::test]
    async fn preference_is_atomic_durable_isolated_and_survives_reinstall() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("directory-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("hub.sqlite3");
        let provider = SqliteDataProvider::open(&path).unwrap();
        provider
            .record_install("tool.a", "1.0.0", None, true)
            .await
            .unwrap();
        provider
            .record_install("tool.b", "1.0.0", None, true)
            .await
            .unwrap();
        let update = |value| serde_json::from_value(value).unwrap();
        provider
            .set_directory_preference("tool.b", update(json!({"pinned":true,"visible":false})))
            .await
            .unwrap();
        provider
            .set_directory_preference("tool.b", update(json!({"order":42})))
            .await
            .unwrap();
        // 通用 KV 即使冒用 CLI 名称也不能覆盖个人视图表。
        provider
            .set(
                "com.hub.cli",
                "desktop_directory_preferences/tool.b",
                json!({"visible":true}),
            )
            .await
            .unwrap();
        let before = provider.directory_view().await.unwrap();
        assert_eq!(before[0].tool_id, "tool.b");
        assert_eq!(
            before[0].preference,
            DirectoryPreference {
                pinned: true,
                order: 42,
                visible: false
            }
        );
        assert_eq!(before[1].preference, DirectoryPreference::default());
        assert!(
            provider
                .set_directory_preference("tool.a", update(json!({"order":1_000_001})))
                .await
                .is_err()
        );
        assert!(
            provider
                .set_directory_preference("not.installed", update(json!({"pinned":true})))
                .await
                .is_err()
        );
        assert_eq!(provider.directory_view().await.unwrap(), before);
        drop(provider);
        let reopened = SqliteDataProvider::open(&path).unwrap();
        assert_eq!(reopened.directory_view().await.unwrap(), before);
        {
            let connection = reopened.connection.lock().await;
            connection
                .execute("DELETE FROM installed_tools WHERE tool_id='tool.b'", [])
                .unwrap();
        }
        assert_eq!(reopened.directory_view().await.unwrap().len(), 1);
        reopened
            .record_install("tool.b", "2.0.0", None, true)
            .await
            .unwrap();
        let after = reopened.directory_view().await.unwrap();
        assert_eq!(after[0].version, "2.0.0");
        assert_eq!(after[0].preference, before[0].preference);
        assert_eq!(
            reopened
                .query("tool.a", json!({"kind":"desktop-directory"}))
                .await
                .unwrap()[0]["toolId"],
            "tool.b"
        );
    }

    #[tokio::test]
    async fn directory_strict_patch_and_legacy_schema_keep_existing_data() {
        for value in [
            json!({"visible":null}),
            json!({"pinned":true,"path":"/tmp"}),
            json!({"order":-1}),
            json!({"order":1.5}),
            json!({"visible":"false"}),
        ] {
            assert!(serde_json::from_value::<DirectoryPreferencePatch>(value).is_err());
        }
        let empty: DirectoryPreferencePatch = serde_json::from_value(json!({})).unwrap();
        assert!(empty.validate().is_err());
        let provider = SqliteDataProvider::open(":memory:").unwrap();
        provider
            .set("tool.old", "keep", json!({"v":1}))
            .await
            .unwrap();
        {
            let connection = provider.connection.lock().await;
            initialize(&connection).unwrap();
            assert_eq!(
                connection
                    .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
                    .unwrap(),
                3
            );
        }
        assert_eq!(
            provider.get("tool.old", "keep").await.unwrap(),
            Some(json!({"v":1}))
        );
    }

    #[tokio::test]
    async fn tool_run_source_persists_release_and_dev_atomically() {
        let provider = SqliteDataProvider::open(":memory:").unwrap();
        assert_eq!(
            provider.tool_run_source("com.example.tool").await.unwrap(),
            None
        );
        provider
            .set_tool_run_source("com.example.tool", crate::tool_layout::RunSource::Dev)
            .await
            .unwrap();
        assert_eq!(
            provider.tool_run_source("com.example.tool").await.unwrap(),
            Some(crate::tool_layout::RunSource::Dev)
        );
        provider
            .set_tool_run_source("com.example.tool", crate::tool_layout::RunSource::Release)
            .await
            .unwrap();
        assert_eq!(
            provider.tool_run_source("com.example.tool").await.unwrap(),
            Some(crate::tool_layout::RunSource::Release)
        );
        assert!(
            provider
                .set_tool_run_source("../escape", crate::tool_layout::RunSource::Dev)
                .await
                .is_err()
        );
    }
}

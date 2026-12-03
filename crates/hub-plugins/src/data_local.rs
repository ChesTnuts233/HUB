//! `SQLite` 本地数据提供者。
use async_trait::async_trait;
use hub_core::{CallRecord, DataProvider, Plugin, PluginMetadata};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use tokio::sync::Mutex;
mod catalog;
mod directory;
pub use catalog::{
    CatalogFailure, CatalogItemView, CatalogSourceRecord, CatalogSourceView, CatalogStatus,
    CatalogView,
};
pub use directory::{DirectoryEntry, DirectoryPreference, DirectoryPreferencePatch};

/// 一个跨工具安装操作中需要登记或恢复的版本目录。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlannedInstall {
    /// 工具 ID。
    pub tool_id: String,
    /// `SemVer` 版本。
    pub version: String,
    /// 操作开始前该版本目录是否已存在。
    pub existed_before: bool,
}

/// 可在进程崩溃后恢复的安装操作日志。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstallOperation {
    /// 唯一操作 ID。
    pub operation_id: String,
    /// install、upgrade、rollback 或 uninstall。
    pub kind: String,
    /// 操作目标工具。
    pub tool_id: String,
    /// 目标版本（适用于安装、升级和回滚）。
    pub version: Option<String>,
    /// 操作前当前版本。
    pub previous_version: Option<String>,
    /// 操作计划涉及的版本目录。
    pub planned: Vec<PlannedInstall>,
    /// install/upgrade 的独占同卷暂存根，或 uninstall 的暂存目录。
    pub staged_path: Option<String>,
    /// prepared 或 committed。
    pub state: String,
}

/// `SQLite` 已安装版本视图。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledVersion {
    /// 工具 ID。
    pub tool_id: String,
    /// 工具版本。
    pub version: String,
    /// 制品 hash；旧安装记录允许为空。
    pub artifact_hash: Option<String>,
    /// 是否为当前版本。
    pub current: bool,
}

/// 待向订阅者派发的升级通知；运行中的实例在下次启动时使用新版本。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpgradeNotification {
    /// 通知 ID。
    pub notification_id: String,
    /// 工具 ID。
    pub tool_id: String,
    /// 更新前版本。
    pub from_version: Option<String>,
    /// 新版本。
    pub to_version: String,
}

/// 使用 `SQLite` 保存工具隔离的键值数据，并预置 Plan 07 所需本地状态表。
pub struct SqliteDataProvider {
    connection: Mutex<Connection>,
}
impl SqliteDataProvider {
    /// 打开数据库并执行幂等迁移。
    ///
    /// # Errors
    /// 数据库无法打开、迁移失败或 schema 版本高于当前支持版本时返回错误。
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let mut connection = Connection::open(path).map_err(|error| error.to_string())?;
        connection
            .execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
            .map_err(|error| error.to_string())?;
        let current: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|error| error.to_string())?;
        if current > 3 {
            return Err(format!(
                "database schema version {current} is newer than supported version 3"
            ));
        }
        if current == 0 {
            let transaction = connection
                .transaction()
                .map_err(|error| error.to_string())?;
            transaction
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
                     CREATE TABLE IF NOT EXISTS tool_data (tool_id TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, PRIMARY KEY (tool_id, key));
                     CREATE TABLE IF NOT EXISTS tool_config (tool_id TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, PRIMARY KEY (tool_id, key));
                     CREATE TABLE IF NOT EXISTS installed_tools (tool_id TEXT NOT NULL, version TEXT NOT NULL, artifact_hash TEXT, installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, PRIMARY KEY (tool_id, version));
                     CREATE TABLE IF NOT EXISTS plugin_state (plugin_id TEXT PRIMARY KEY, enabled INTEGER NOT NULL DEFAULT 1, state TEXT NOT NULL DEFAULT '{}');
                     CREATE TABLE IF NOT EXISTS call_records (id INTEGER PRIMARY KEY, caller TEXT NOT NULL, target TEXT NOT NULL, capability TEXT NOT NULL, elapsed_ms INTEGER NOT NULL, outcome TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
                     INSERT OR IGNORE INTO schema_migrations(version) VALUES (1);",
                )
                .map_err(|error| error.to_string())?;
            transaction
                .pragma_update(None, "user_version", 1)
                .map_err(|error| error.to_string())?;
            transaction.commit().map_err(|error| error.to_string())?;
        }
        if current <= 1 {
            let transaction = connection
                .transaction()
                .map_err(|error| error.to_string())?;
            transaction
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS current_tools (tool_id TEXT PRIMARY KEY, version TEXT NOT NULL, updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, FOREIGN KEY(tool_id, version) REFERENCES installed_tools(tool_id, version) ON DELETE CASCADE);
                     INSERT OR IGNORE INTO schema_migrations(version) VALUES (2);",
                )
                .map_err(|error| error.to_string())?;
            transaction
                .pragma_update(None, "user_version", 2)
                .map_err(|error| error.to_string())?;
            transaction.commit().map_err(|error| error.to_string())?;
        }
        if current <= 2 {
            let transaction = connection
                .transaction()
                .map_err(|error| error.to_string())?;
            transaction
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS install_operations (operation_id TEXT PRIMARY KEY, kind TEXT NOT NULL, tool_id TEXT NOT NULL, version TEXT, previous_version TEXT, planned_versions TEXT NOT NULL DEFAULT '[]', staged_path TEXT, state TEXT NOT NULL CHECK(state IN ('prepared', 'committed')), created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
                     CREATE TABLE IF NOT EXISTS upgrade_notifications (notification_id TEXT PRIMARY KEY, tool_id TEXT NOT NULL, from_version TEXT, to_version TEXT NOT NULL, delivered INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
                     INSERT OR IGNORE INTO schema_migrations(version) VALUES (3);",
                )
                .map_err(|error| error.to_string())?;
            transaction
                .pragma_update(None, "user_version", 3)
                .map_err(|error| error.to_string())?;
            #[cfg(feature = "test-hooks")]
            hub_cas::test_checkpoint("migration-v3-before-commit");
            transaction.commit().map_err(|error| error.to_string())?;
        }
        // 可选个人视图是向后兼容的附加表；不改旧版本目录/签名字节与 schema 3。
        // 无安装外键：卸载再安装同一工具仍保留用户的显式显示选择。
        directory::initialize(&connection)?;
        catalog::initialize(&connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    /// 原子登记安装版本；`make_current` 时同步切换当前版本指针。
    ///
    /// # Errors
    /// `SQLite` 事务失败时返回错误。
    pub async fn record_install(
        &self,
        tool_id: &str,
        version: &str,
        artifact_hash: Option<&str>,
        make_current: bool,
    ) -> Result<(), String> {
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction()
            .map_err(|error| error.to_string())?;
        transaction
            .execute(
                "INSERT OR IGNORE INTO installed_tools(tool_id, version, artifact_hash) VALUES (?1, ?2, ?3)",
                params![tool_id, version, artifact_hash],
            )
            .map_err(|error| error.to_string())?;
        if make_current {
            transaction
                .execute(
                    "INSERT INTO current_tools(tool_id, version) VALUES (?1, ?2) ON CONFLICT(tool_id) DO UPDATE SET version = excluded.version, updated_at = CURRENT_TIMESTAMP",
                    params![tool_id, version],
                )
                .map_err(|error| error.to_string())?;
        }
        transaction.commit().map_err(|error| error.to_string())
    }

    /// 查询工具当前选中的版本。
    ///
    /// # Errors
    /// `SQLite` 查询失败时返回错误。
    pub async fn current_version(&self, tool_id: &str) -> Result<Option<String>, String> {
        let connection = self.connection.lock().await;
        connection
            .query_row(
                "SELECT version FROM current_tools WHERE tool_id = ?1",
                [tool_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())
    }

    /// 查询当前版本之外最近安装的版本，但不改变当前指针。
    ///
    /// # Errors
    /// `SQLite` 查询失败时返回错误。
    pub async fn rollback_target(&self, tool_id: &str) -> Result<Option<String>, String> {
        let connection = self.connection.lock().await;
        let current: Option<String> = connection
            .query_row(
                "SELECT version FROM current_tools WHERE tool_id = ?1",
                [tool_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        connection
            .query_row(
                "SELECT version FROM installed_tools WHERE tool_id = ?1 AND version != COALESCE(?2, '') ORDER BY installed_at DESC, version DESC LIMIT 1",
                params![tool_id, current],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())
    }

    /// 将当前版本切换为最近安装的另一个版本。
    ///
    /// # Errors
    /// 没有可回滚版本或 `SQLite` 更新失败时返回错误。
    pub async fn rollback_install(&self, tool_id: &str) -> Result<String, String> {
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction()
            .map_err(|error| error.to_string())?;
        let current: Option<String> = transaction
            .query_row(
                "SELECT version FROM current_tools WHERE tool_id = ?1",
                [tool_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        let previous: Option<String> = transaction
            .query_row(
                "SELECT version FROM installed_tools WHERE tool_id = ?1 AND version != COALESCE(?2, '') ORDER BY installed_at DESC, version DESC LIMIT 1",
                params![tool_id, current],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        let previous = previous.ok_or_else(|| format!("工具 {tool_id} 没有可回滚版本"))?;
        transaction
            .execute(
                "INSERT INTO current_tools(tool_id, version) VALUES (?1, ?2) ON CONFLICT(tool_id) DO UPDATE SET version = excluded.version, updated_at = CURRENT_TIMESTAMP",
                params![tool_id, previous],
            )
            .map_err(|error| error.to_string())?;
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(previous)
    }

    /// 删除指定版本登记，并在当前版本被删除时切换到最近的剩余版本。
    ///
    /// # Errors
    /// `SQLite` 事务失败时返回错误。
    pub async fn remove_install(
        &self,
        tool_id: &str,
        version: Option<&str>,
    ) -> Result<Vec<String>, String> {
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction()
            .map_err(|error| error.to_string())?;
        let current: Option<String> = transaction
            .query_row(
                "SELECT version FROM current_tools WHERE tool_id = ?1",
                [tool_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        if let Some(version) = version {
            if current.as_deref() == Some(version) {
                transaction
                    .execute("DELETE FROM current_tools WHERE tool_id = ?1", [tool_id])
                    .map_err(|error| error.to_string())?;
            }
            transaction
                .execute(
                    "DELETE FROM installed_tools WHERE tool_id = ?1 AND version = ?2",
                    params![tool_id, version],
                )
                .map_err(|error| error.to_string())?;
        } else {
            transaction
                .execute("DELETE FROM current_tools WHERE tool_id = ?1", [tool_id])
                .map_err(|error| error.to_string())?;
            transaction
                .execute("DELETE FROM installed_tools WHERE tool_id = ?1", [tool_id])
                .map_err(|error| error.to_string())?;
        }
        let remaining: Vec<String> = {
            let mut statement = transaction
                .prepare("SELECT version FROM installed_tools WHERE tool_id = ?1 ORDER BY installed_at DESC, version DESC")
                .map_err(|error| error.to_string())?;
            let rows = statement
                .query_map([tool_id], |row| row.get(0))
                .map_err(|error| error.to_string())?;
            rows.collect::<Result<Vec<String>, _>>()
                .map_err(|error| error.to_string())?
        };
        if !remaining.is_empty() && (version.is_none() || current.as_deref() == version) {
            transaction
                .execute(
                    "INSERT INTO current_tools(tool_id, version) VALUES (?1, ?2) ON CONFLICT(tool_id) DO UPDATE SET version = excluded.version, updated_at = CURRENT_TIMESTAMP",
                    params![tool_id, remaining[0]],
                )
                .map_err(|error| error.to_string())?;
        }
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(remaining)
    }

    /// 在开始物化/移动文件前持久化操作计划。
    ///
    /// # Errors
    /// `SQLite` 写入或计划序列化失败时返回错误。
    pub async fn begin_install_operation(
        &self,
        operation: &InstallOperation,
    ) -> Result<(), String> {
        let planned =
            serde_json::to_string(&operation.planned).map_err(|error| error.to_string())?;
        let connection = self.connection.lock().await;
        connection
            .execute(
                "INSERT INTO install_operations(operation_id, kind, tool_id, version, previous_version, planned_versions, staged_path, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'prepared')",
                params![
                    operation.operation_id,
                    operation.kind,
                    operation.tool_id,
                    operation.version,
                    operation.previous_version,
                    planned,
                    operation.staged_path,
                ],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// 读取未完成的安装操作，以供启动恢复执行。
    ///
    /// # Errors
    /// `SQLite` 查询或持久化计划解码失败时返回错误。
    pub async fn pending_install_operations(&self) -> Result<Vec<InstallOperation>, String> {
        let connection = self.connection.lock().await;
        let mut statement = connection
            .prepare("SELECT operation_id, kind, tool_id, version, previous_version, planned_versions, staged_path, state FROM install_operations ORDER BY created_at, operation_id")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, String>(7)?,
                ))
            })
            .map_err(|error| error.to_string())?;
        rows.map(|row| {
            let (
                operation_id,
                kind,
                tool_id,
                version,
                previous_version,
                planned,
                staged_path,
                state,
            ) = row.map_err(|error| error.to_string())?;
            Ok(InstallOperation {
                operation_id,
                kind,
                tool_id,
                version,
                previous_version,
                planned: serde_json::from_str(&planned).map_err(|error| error.to_string())?,
                staged_path,
                state,
            })
        })
        .collect()
    }

    /// 原子登记依赖版本、切换根工具 current 并把 journal 标为 committed。
    ///
    /// # Errors
    /// `SQLite` 提交失败时返回错误，文件系统可依据仍为 prepared 的操作日志回退。
    pub async fn commit_install_operation(
        &self,
        operation_id: &str,
        planned: &[PlannedInstall],
        root_tool_id: &str,
        root_version: &str,
        previous_version: Option<&str>,
    ) -> Result<(), String> {
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction()
            .map_err(|error| error.to_string())?;
        for item in planned {
            transaction
                .execute(
                    "INSERT INTO installed_tools(tool_id, version, artifact_hash) VALUES (?1, ?2, NULL) ON CONFLICT(tool_id, version) DO NOTHING",
                    params![item.tool_id, item.version],
                )
                .map_err(|error| error.to_string())?;
            transaction
                .execute(
                    "INSERT INTO current_tools(tool_id, version) VALUES (?1, ?2) ON CONFLICT(tool_id) DO UPDATE SET version = excluded.version, updated_at = CURRENT_TIMESTAMP",
                    params![item.tool_id, item.version],
                )
                .map_err(|error| error.to_string())?;
        }
        transaction
            .execute(
                "INSERT INTO current_tools(tool_id, version) VALUES (?1, ?2) ON CONFLICT(tool_id) DO UPDATE SET version = excluded.version, updated_at = CURRENT_TIMESTAMP",
                params![root_tool_id, root_version],
            )
            .map_err(|error| error.to_string())?;
        transaction
            .execute(
                "UPDATE install_operations SET state = 'committed' WHERE operation_id = ?1 AND state = 'prepared'",
                [operation_id],
            )
            .map_err(|error| error.to_string())?;
        if previous_version.is_some_and(|previous| previous != root_version) {
            transaction
                .execute(
                    "INSERT OR IGNORE INTO upgrade_notifications(notification_id, tool_id, from_version, to_version) VALUES (?1, ?2, ?3, ?4)",
                    params![operation_id, root_tool_id, previous_version, root_version],
                )
                .map_err(|error| error.to_string())?;
        }
        #[cfg(feature = "test-hooks")]
        hub_cas::test_checkpoint("sqlite-before-commit");
        transaction.commit().map_err(|error| error.to_string())?;
        #[cfg(feature = "test-hooks")]
        hub_cas::test_checkpoint("sqlite-committed");
        Ok(())
    }

    /// 原子切换回滚目标并提交相应 journal。
    ///
    /// # Errors
    /// 目标版本不存在或 `SQLite` 提交失败时返回错误。
    pub async fn commit_rollback_operation(
        &self,
        operation_id: &str,
        tool_id: &str,
        target_version: &str,
        previous_version: Option<&str>,
    ) -> Result<(), String> {
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction()
            .map_err(|error| error.to_string())?;
        let installed: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM installed_tools WHERE tool_id = ?1 AND version = ?2)",
                params![tool_id, target_version],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if !installed {
            return Err(format!("回滚目标未登记：{tool_id} {target_version}"));
        }
        let encoded: String = transaction.query_row(
            "SELECT planned_versions FROM install_operations WHERE operation_id = ?1 AND kind = 'rollback' AND state = 'prepared'",
            [operation_id], |row| row.get(0),
        ).map_err(|error| error.to_string())?;
        let planned: Vec<PlannedInstall> =
            serde_json::from_str(&encoded).map_err(|error| error.to_string())?;
        for item in planned {
            // 外键保证所有目标依赖已登记；任一失败会回退整个 current/journal 事务。
            transaction.execute(
                "INSERT INTO current_tools(tool_id, version) VALUES (?1, ?2) ON CONFLICT(tool_id) DO UPDATE SET version = excluded.version, updated_at = CURRENT_TIMESTAMP",
                params![item.tool_id, item.version],
            ).map_err(|error| error.to_string())?;
        }
        transaction
            .execute(
                "INSERT INTO current_tools(tool_id, version) VALUES (?1, ?2) ON CONFLICT(tool_id) DO UPDATE SET version = excluded.version, updated_at = CURRENT_TIMESTAMP",
                params![tool_id, target_version],
            )
            .map_err(|error| error.to_string())?;
        transaction
            .execute(
                "UPDATE install_operations SET state = 'committed' WHERE operation_id = ?1 AND state = 'prepared'",
                [operation_id],
            )
            .map_err(|error| error.to_string())?;
        if previous_version.is_some_and(|previous| previous != target_version) {
            transaction
                .execute(
                    "INSERT OR IGNORE INTO upgrade_notifications(notification_id, tool_id, from_version, to_version) VALUES (?1, ?2, ?3, ?4)",
                    params![operation_id, tool_id, previous_version, target_version],
                )
                .map_err(|error| error.to_string())?;
        }
        #[cfg(feature = "test-hooks")]
        hub_cas::test_checkpoint("rollback-before-commit");
        transaction.commit().map_err(|error| error.to_string())?;
        #[cfg(feature = "test-hooks")]
        hub_cas::test_checkpoint("rollback-committed");
        Ok(())
    }

    /// 原子删除工具全部版本登记并提交卸载 journal。
    ///
    /// # Errors
    /// `SQLite` 提交失败时返回错误，调用方应将暂存目录恢复到原路径。
    pub async fn commit_uninstall_operation(
        &self,
        operation_id: &str,
        tool_id: &str,
    ) -> Result<(), String> {
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction()
            .map_err(|error| error.to_string())?;
        transaction
            .execute("DELETE FROM current_tools WHERE tool_id = ?1", [tool_id])
            .map_err(|error| error.to_string())?;
        transaction
            .execute("DELETE FROM installed_tools WHERE tool_id = ?1", [tool_id])
            .map_err(|error| error.to_string())?;
        transaction
            .execute(
                "UPDATE install_operations SET state = 'committed' WHERE operation_id = ?1 AND state = 'prepared'",
                [operation_id],
            )
            .map_err(|error| error.to_string())?;
        transaction.commit().map_err(|error| error.to_string())
    }

    /// 删除已完成恢复或文件清理的安装 journal。
    ///
    /// # Errors
    /// `SQLite` 写入失败时返回错误。
    pub async fn complete_install_operation(&self, operation_id: &str) -> Result<(), String> {
        let connection = self.connection.lock().await;
        connection
            .execute(
                "DELETE FROM install_operations WHERE operation_id = ?1",
                [operation_id],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// 列出 `SQLite` 中登记的版本历史及当前指针。
    ///
    /// # Errors
    /// `SQLite` 查询失败时返回错误。
    pub async fn directory_query(&self) -> Result<Vec<InstalledVersion>, String> {
        let connection = self.connection.lock().await;
        let mut statement = connection
            .prepare("SELECT it.tool_id, it.version, it.artifact_hash, COALESCE(ct.version = it.version, 0) FROM installed_tools it LEFT JOIN current_tools ct ON ct.tool_id = it.tool_id ORDER BY it.tool_id, it.installed_at DESC, it.version DESC")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok(InstalledVersion {
                    tool_id: row.get(0)?,
                    version: row.get(1)?,
                    artifact_hash: row.get(2)?,
                    current: row.get(3)?,
                })
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    /// 返回所有工具当前版本。
    ///
    /// # Errors
    /// `SQLite` 查询失败时返回错误。
    pub async fn current_versions(
        &self,
    ) -> Result<std::collections::HashMap<String, String>, String> {
        let connection = self.connection.lock().await;
        let mut statement = connection
            .prepare("SELECT tool_id, version FROM current_tools ORDER BY tool_id")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<std::collections::HashMap<_, _>, _>>()
            .map_err(|error| error.to_string())
    }

    /// 写入工具隔离的配置键。
    ///
    /// # Errors
    /// JSON 编码或 `SQLite` 写入失败时返回错误。
    pub async fn set_config(&self, tool_id: &str, key: &str, value: &Value) -> Result<(), String> {
        let raw = serde_json::to_string(value).map_err(|error| error.to_string())?;
        let connection = self.connection.lock().await;
        connection
            .execute(
                "INSERT INTO tool_config(tool_id, key, value) VALUES (?1, ?2, ?3) ON CONFLICT(tool_id, key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP",
                params![tool_id, key, raw],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// 读取工具隔离的配置键。
    ///
    /// # Errors
    /// `SQLite` 查询或 JSON 解码失败时返回错误。
    pub async fn get_config(&self, tool_id: &str, key: &str) -> Result<Option<Value>, String> {
        let connection = self.connection.lock().await;
        let raw = connection
            .query_row(
                "SELECT value FROM tool_config WHERE tool_id = ?1 AND key = ?2",
                params![tool_id, key],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        raw.map(|value| serde_json::from_str(&value).map_err(|error| error.to_string()))
            .transpose()
    }

    /// 查询工具配置键，支持前缀和条数上限。
    ///
    /// # Errors
    /// `SQLite` 查询或 JSON 解码失败时返回错误。
    pub async fn query_config(
        &self,
        tool_id: &str,
        prefix: &str,
        limit: usize,
    ) -> Result<Vec<Value>, String> {
        let connection = self.connection.lock().await;
        let mut statement = connection
            .prepare("SELECT key, value FROM tool_config WHERE tool_id = ?1 ORDER BY key")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([tool_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| error.to_string())?;
        let mut values = Vec::new();
        for row in rows {
            let (key, value) = row.map_err(|error| error.to_string())?;
            if key.starts_with(prefix) && values.len() < limit.min(1000) {
                values.push(serde_json::json!({
                    "key": key,
                    "value": serde_json::from_str::<Value>(&value)
                        .map_err(|error| error.to_string())?
                }));
            }
        }
        Ok(values)
    }

    /// 更新插件启用状态及其兼容链接记录快照。
    ///
    /// # Errors
    /// JSON 编码或 `SQLite` 写入失败时返回错误。
    pub async fn set_plugin_state(
        &self,
        plugin_id: &str,
        enabled: bool,
        state: &Value,
    ) -> Result<(), String> {
        let state = serde_json::to_string(state).map_err(|error| error.to_string())?;
        let connection = self.connection.lock().await;
        connection
            .execute(
                "INSERT INTO plugin_state(plugin_id, enabled, state) VALUES (?1, ?2, ?3) ON CONFLICT(plugin_id) DO UPDATE SET enabled = excluded.enabled, state = excluded.state",
                params![plugin_id, enabled, state],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// 兼容导入旧 JSON，已存在的数据库记录始终优先。
    /// # Errors
    /// 编码或数据库写入失败时返回错误。
    pub async fn import_plugin_state(
        &self,
        id: &str,
        enabled: bool,
        state: &Value,
    ) -> Result<(), String> {
        self.connection
            .lock()
            .await
            .execute(
                "INSERT OR IGNORE INTO plugin_state(plugin_id, enabled, state) VALUES (?1, ?2, ?3)",
                params![
                    id,
                    enabled,
                    serde_json::to_string(state).map_err(|error| error.to_string())?
                ],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// 更新实际运行状态；不修改 desired enabled，也不依赖旧 JSON 文件。
    /// # Errors
    /// 数据库读写失败时返回错误。
    pub async fn plugin_runtime_state(&self, id: &str, status: &str) -> Result<(), String> {
        self.connection.lock().await.execute(
            "UPDATE plugin_state SET state = json_set(state, '$.runtime_state', ?2) WHERE plugin_id = ?1 AND COALESCE(json_extract(state, '$.runtime_state'), '') != ?2",
            params![id, status],
        ).map_err(|error| error.to_string())?;
        Ok(())
    }

    /// 原子更新 desired，不重写运行状态快照。
    /// # Errors
    /// 数据库写入失败或插件不存在时返回错误。
    pub async fn plugin_desired(&self, id: &str, enabled: bool) -> Result<(), String> {
        let changed=self.connection.lock().await.execute(
            "UPDATE plugin_state SET enabled=?2, state=json_set(state,'$.enabled',json(?3)) WHERE plugin_id=?1",
            params![id,enabled,if enabled {"true"} else {"false"}],
        ).map_err(|e|e.to_string())?;
        if changed == 0 {
            return Err("插件尚未登记".into());
        }
        Ok(())
    }
    /// 原子更新运行状态及错误，不影响 desired。
    /// # Errors
    /// 数据库写入失败时返回错误。
    pub async fn plugin_runtime_details(
        &self,
        id: &str,
        status: &str,
        error: Option<&str>,
    ) -> Result<(), String> {
        self.connection.lock().await.execute(
            "UPDATE plugin_state SET state=json_set(state,'$.runtime_state',?2,'$.error',?3) WHERE plugin_id=?1 AND (COALESCE(json_extract(state,'$.runtime_state'),'')!=?2 OR json_extract(state,'$.error') IS NOT ?3)",
            params![id,status,error],
        ).map_err(|e|e.to_string())?;
        Ok(())
    }
    /// 读取一个插件的持久化状态。
    ///
    /// # Errors
    /// `SQLite` 查询或 JSON 解码失败时返回错误。
    pub async fn plugin_state(&self, plugin_id: &str) -> Result<Option<(bool, Value)>, String> {
        let connection = self.connection.lock().await;
        let raw = connection
            .query_row(
                "SELECT enabled, state FROM plugin_state WHERE plugin_id = ?1",
                [plugin_id],
                |row| Ok((row.get::<_, bool>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        raw.map(|(enabled, state)| {
            serde_json::from_str(&state)
                .map(|state| (enabled, state))
                .map_err(|error| error.to_string())
        })
        .transpose()
    }

    /// 返回全部插件状态供启动协调和管理查询使用。
    ///
    /// # Errors
    /// `SQLite` 查询或 JSON 解码失败时返回错误。
    pub async fn plugin_states(&self) -> Result<Vec<(String, bool, Value)>, String> {
        let connection = self.connection.lock().await;
        let mut statement = connection
            .prepare("SELECT plugin_id, enabled, state FROM plugin_state ORDER BY plugin_id")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, bool>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|error| error.to_string())?;
        rows.map(|row| {
            let (plugin_id, enabled, state) = row.map_err(|error| error.to_string())?;
            Ok((
                plugin_id,
                enabled,
                serde_json::from_str(&state).map_err(|error| error.to_string())?,
            ))
        })
        .collect()
    }

    /// 将一条 `HubCore` 完成事件持久化为调用记录。
    ///
    /// # Errors
    /// `SQLite` 写入失败时返回错误。
    pub async fn record_call(&self, record: &CallRecord) -> Result<(), String> {
        let outcome = record
            .result_code
            .map_or_else(|| "success".to_owned(), |code| format!("error:{code}"));
        let elapsed_ms = i64::try_from(record.elapsed.as_millis()).unwrap_or(i64::MAX);
        let connection = self.connection.lock().await;
        connection
            .execute(
                "INSERT INTO call_records(caller, target, capability, elapsed_ms, outcome) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![record.caller_tool, record.target_tool, record.capability, elapsed_ms, outcome],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// 查询持久化调用记录，按时间倒序返回。
    ///
    /// # Errors
    /// `SQLite` 查询失败时返回错误。
    pub async fn call_records(&self, limit: usize) -> Result<Vec<Value>, String> {
        let connection = self.connection.lock().await;
        let mut statement = connection
            .prepare("SELECT id, caller, target, capability, elapsed_ms, outcome, created_at FROM call_records ORDER BY id DESC LIMIT ?1")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map(
                [i64::try_from(limit.clamp(1, 10_000)).unwrap_or(10_000)],
                |row| {
                    Ok(serde_json::json!({
                        "id":row.get::<_,i64>(0)?,
                        "caller":row.get::<_,String>(1)?,
                        "target":row.get::<_,String>(2)?,
                        "capability":row.get::<_,String>(3)?,
                        "elapsed_ms":row.get::<_,i64>(4)?,
                        "outcome":row.get::<_,String>(5)?,
                        "created_at":row.get::<_,String>(6)?
                    }))
                },
            )
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    /// 查询未展示的升级通知。
    ///
    /// # Errors
    /// `SQLite` 查询失败时返回错误。
    pub async fn pending_upgrade_notifications(&self) -> Result<Vec<UpgradeNotification>, String> {
        let connection = self.connection.lock().await;
        let mut statement = connection
            .prepare("SELECT notification_id, tool_id, from_version, to_version FROM upgrade_notifications WHERE delivered = 0 ORDER BY created_at, notification_id")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok(UpgradeNotification {
                    notification_id: row.get(0)?,
                    tool_id: row.get(1)?,
                    from_version: row.get(2)?,
                    to_version: row.get(3)?,
                })
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    /// 标记升级通知已写入持久化日志。
    ///
    /// # Errors
    /// `SQLite` 写入失败时返回错误。
    pub async fn mark_upgrade_notification_delivered(
        &self,
        notification_id: &str,
    ) -> Result<(), String> {
        let connection = self.connection.lock().await;
        connection
            .execute(
                "UPDATE upgrade_notifications SET delivered = 1 WHERE notification_id = ?1",
                [notification_id],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}

#[async_trait]
impl Plugin for SqliteDataProvider {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            id: "data-local-sqlite".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            dependencies: vec![],
        }
    }
}

#[async_trait]
impl DataProvider for SqliteDataProvider {
    async fn get(&self, tool_id: &str, key: &str) -> Result<Option<Value>, String> {
        if let Some(key) = key.strip_prefix("config/") {
            return self.get_config(tool_id, key).await;
        }
        let connection = self.connection.lock().await;
        let raw = connection
            .query_row(
                "SELECT value FROM tool_data WHERE tool_id = ?1 AND key = ?2",
                params![tool_id, key],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        raw.map(|value| serde_json::from_str(&value).map_err(|error| error.to_string()))
            .transpose()
    }

    async fn set(&self, tool_id: &str, key: &str, value: Value) -> Result<(), String> {
        if let Some(key) = key.strip_prefix("config/") {
            return self.set_config(tool_id, key, &value).await;
        }
        let connection = self.connection.lock().await;
        let value = serde_json::to_string(&value).map_err(|error| error.to_string())?;
        connection
            .execute(
                "INSERT INTO tool_data(tool_id, key, value) VALUES (?1, ?2, ?3) ON CONFLICT(tool_id, key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP",
                params![tool_id, key, value],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    async fn query(&self, tool_id: &str, query: Value) -> Result<Vec<Value>, String> {
        if query.get("kind").and_then(Value::as_str) == Some("desktop-directory") {
            return self
                .directory_view()
                .await?
                .into_iter()
                .map(|row| serde_json::to_value(row).map_err(|error| error.to_string()))
                .collect();
        }
        if query.get("kind").and_then(Value::as_str) == Some("directory") {
            return self
                .directory_query()
                .await?
                .into_iter()
                .map(|row| serde_json::to_value(row).map_err(|error| error.to_string()))
                .collect();
        }
        if query.get("kind").and_then(Value::as_str) == Some("config") {
            return self
                .query_config(
                    tool_id,
                    query.get("prefix").and_then(Value::as_str).unwrap_or(""),
                    query
                        .get("limit")
                        .and_then(Value::as_u64)
                        .unwrap_or(100)
                        .min(1000) as usize,
                )
                .await;
        }
        let prefix = query
            .get("prefix")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let limit = query
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(100)
            .min(1000) as usize;
        let connection = self.connection.lock().await;
        let mut statement = connection
            .prepare("SELECT key, value FROM tool_data WHERE tool_id = ?1 ORDER BY key")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map(params![tool_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| error.to_string())?;
        let mut values = Vec::new();
        for row in rows {
            let (key, value) = row.map_err(|error| error.to_string())?;
            if key.starts_with(prefix) && values.len() < limit {
                values.push(serde_json::json!({"key":key,"value":serde_json::from_str::<Value>(&value).map_err(|error| error.to_string())?}));
            }
        }
        Ok(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn data_is_namespaced_and_query_supports_prefix_and_limit() {
        let provider = SqliteDataProvider::open(":memory:").unwrap();
        provider
            .set("tool.a", "scene.name", Value::String("A".into()))
            .await
            .unwrap();
        provider
            .set("tool.a", "scene.version", Value::from(2))
            .await
            .unwrap();
        provider
            .set("tool.b", "scene.name", Value::String("B".into()))
            .await
            .unwrap();
        assert_eq!(
            provider.get("tool.a", "scene.name").await.unwrap(),
            Some(Value::String("A".into()))
        );
        assert_eq!(provider.get("tool.b", "scene.version").await.unwrap(), None);
        let items = provider
            .query("tool.a", serde_json::json!({"prefix":"scene.","limit":1}))
            .await
            .unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["key"], "scene.name");
    }

    #[tokio::test]
    async fn values_survive_reopening_and_newer_schema_is_rejected() {
        let directory = std::env::temp_dir().join(format!(
            "hub-data-local-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("hub.sqlite3");
        let provider = SqliteDataProvider::open(&path).unwrap();
        provider
            .set("tool.a", "persistent", Value::Bool(true))
            .await
            .unwrap();
        drop(provider);
        let reopened = SqliteDataProvider::open(&path).unwrap();
        assert_eq!(
            reopened.get("tool.a", "persistent").await.unwrap(),
            Some(Value::Bool(true))
        );
        drop(reopened);
        let connection = Connection::open(&path).unwrap();
        connection.pragma_update(None, "user_version", 4).unwrap();
        assert!(SqliteDataProvider::open(&path).is_err());
        drop(connection);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn install_versions_and_rollback_are_transactional() {
        let provider = SqliteDataProvider::open(":memory:").unwrap();
        provider
            .record_install("com.example.tool", "1.0.0", Some("hash-a"), true)
            .await
            .unwrap();
        provider
            .record_install("com.example.tool", "2.0.0", Some("hash-b"), true)
            .await
            .unwrap();
        assert_eq!(
            provider
                .current_version("com.example.tool")
                .await
                .unwrap()
                .as_deref(),
            Some("2.0.0")
        );
        assert_eq!(
            provider.rollback_install("com.example.tool").await.unwrap(),
            "1.0.0"
        );
        assert_eq!(
            provider
                .current_version("com.example.tool")
                .await
                .unwrap()
                .as_deref(),
            Some("1.0.0")
        );
    }

    #[tokio::test]
    async fn removing_current_install_selects_remaining_version_atomically() {
        let provider = SqliteDataProvider::open(":memory:").unwrap();
        provider
            .record_install("com.example.tool", "1.0.0", Some("hash-a"), true)
            .await
            .unwrap();
        provider
            .record_install("com.example.tool", "2.0.0", Some("hash-b"), true)
            .await
            .unwrap();

        let remaining = provider
            .remove_install("com.example.tool", Some("2.0.0"))
            .await
            .unwrap();
        assert_eq!(remaining, vec!["1.0.0"]);
        assert_eq!(
            provider
                .current_version("com.example.tool")
                .await
                .unwrap()
                .as_deref(),
            Some("1.0.0")
        );
        assert!(provider.rollback_install("com.example.tool").await.is_err());
        assert_eq!(
            provider
                .current_version("com.example.tool")
                .await
                .unwrap()
                .as_deref(),
            Some("1.0.0")
        );
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn journal_commit_is_atomic_and_survives_reopen() {
        let directory = std::env::temp_dir().join(format!(
            "hub-install-journal-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("hub.sqlite3");
        let provider = SqliteDataProvider::open(&path).unwrap();
        let operation = InstallOperation {
            operation_id: "op-1".into(),
            kind: "install".into(),
            tool_id: "com.example.app".into(),
            version: Some("1.0.0".into()),
            previous_version: None,
            planned: vec![
                PlannedInstall {
                    tool_id: "com.example.dep".into(),
                    version: "2.0.0".into(),
                    existed_before: false,
                },
                PlannedInstall {
                    tool_id: "com.example.app".into(),
                    version: "1.0.0".into(),
                    existed_before: false,
                },
            ],
            staged_path: None,
            state: "prepared".into(),
        };
        provider.begin_install_operation(&operation).await.unwrap();
        assert_eq!(
            provider.pending_install_operations().await.unwrap(),
            vec![operation]
        );
        provider
            .commit_install_operation(
                "op-1",
                &[
                    PlannedInstall {
                        tool_id: "com.example.dep".into(),
                        version: "2.0.0".into(),
                        existed_before: false,
                    },
                    PlannedInstall {
                        tool_id: "com.example.app".into(),
                        version: "1.0.0".into(),
                        existed_before: false,
                    },
                ],
                "com.example.app",
                "1.0.0",
                Some("0.9.0"),
            )
            .await
            .unwrap();
        drop(provider);

        let reopened = SqliteDataProvider::open(&path).unwrap();
        assert_eq!(
            reopened
                .current_version("com.example.app")
                .await
                .unwrap()
                .as_deref(),
            Some("1.0.0")
        );
        assert_eq!(
            reopened
                .current_version("com.example.dep")
                .await
                .unwrap()
                .as_deref(),
            Some("2.0.0")
        );
        assert_eq!(
            reopened.pending_install_operations().await.unwrap()[0].state,
            "committed"
        );
        let notices = reopened.pending_upgrade_notifications().await.unwrap();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].from_version.as_deref(), Some("0.9.0"));
        reopened
            .mark_upgrade_notification_delivered(&notices[0].notification_id)
            .await
            .unwrap();
        assert!(
            reopened
                .pending_upgrade_notifications()
                .await
                .unwrap()
                .is_empty()
        );
        reopened.complete_install_operation("op-1").await.unwrap();
        assert!(
            reopened
                .pending_install_operations()
                .await
                .unwrap()
                .is_empty()
        );
        drop(reopened);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn rollback_switch_and_journal_share_one_sqlite_commit() {
        let provider = SqliteDataProvider::open(":memory:").unwrap();
        provider
            .record_install("com.example.rollback", "1.0.0", None, true)
            .await
            .unwrap();
        provider
            .record_install("com.example.rollback", "2.0.0", None, true)
            .await
            .unwrap();
        let operation = InstallOperation {
            operation_id: "rollback-1".into(),
            kind: "rollback".into(),
            tool_id: "com.example.rollback".into(),
            version: Some("1.0.0".into()),
            previous_version: Some("2.0.0".into()),
            planned: Vec::new(),
            staged_path: None,
            state: "prepared".into(),
        };
        provider.begin_install_operation(&operation).await.unwrap();
        {
            let connection = provider.connection.lock().await;
            connection
                .execute_batch("CREATE TRIGGER block_current_change BEFORE UPDATE ON current_tools BEGIN SELECT RAISE(ABORT, 'injected current failure'); END;")
                .unwrap();
        }
        assert!(
            provider
                .commit_rollback_operation(
                    "rollback-1",
                    "com.example.rollback",
                    "1.0.0",
                    Some("2.0.0")
                )
                .await
                .is_err()
        );
        assert_eq!(
            provider
                .current_version("com.example.rollback")
                .await
                .unwrap()
                .as_deref(),
            Some("2.0.0")
        );
        assert_eq!(
            provider.pending_install_operations().await.unwrap()[0].state,
            "prepared"
        );
        {
            let connection = provider.connection.lock().await;
            connection
                .execute_batch("DROP TRIGGER block_current_change;")
                .unwrap();
        }
        provider
            .commit_rollback_operation("rollback-1", "com.example.rollback", "1.0.0", Some("2.0.0"))
            .await
            .unwrap();
        assert_eq!(
            provider
                .current_version("com.example.rollback")
                .await
                .unwrap()
                .as_deref(),
            Some("1.0.0")
        );
        assert_eq!(
            provider.pending_install_operations().await.unwrap()[0].state,
            "committed"
        );
    }

    #[tokio::test]
    async fn config_plugin_state_and_call_records_are_persisted_and_namespaced() {
        let directory = std::env::temp_dir().join(format!(
            "hub-business-state-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("hub.sqlite3");
        let provider = SqliteDataProvider::open(&path).unwrap();
        provider
            .set_config("tool.a", "theme.color", &Value::String("blue".into()))
            .await
            .unwrap();
        provider
            .set_config("tool.b", "theme.color", &Value::String("red".into()))
            .await
            .unwrap();
        provider
            .set_plugin_state(
                "sample-plugin",
                false,
                &serde_json::json!({"reason":"disabled"}),
            )
            .await
            .unwrap();
        provider
            .record_call(&CallRecord {
                caller_session: "session".into(),
                caller_tool: "tool.a".into(),
                target_tool: "tool.b".into(),
                capability: "echo".into(),
                elapsed: std::time::Duration::from_millis(3),
                result_code: None,
            })
            .await
            .unwrap();
        drop(provider);

        let reopened = SqliteDataProvider::open(&path).unwrap();
        assert_eq!(
            reopened.get_config("tool.a", "theme.color").await.unwrap(),
            Some(Value::String("blue".into()))
        );
        assert_eq!(
            reopened.query_config("tool.b", "theme.", 10).await.unwrap()[0]["value"],
            "red"
        );
        assert_eq!(
            reopened.plugin_state("sample-plugin").await.unwrap(),
            Some((false, serde_json::json!({"reason":"disabled"})))
        );
        assert_eq!(reopened.call_records(10).await.unwrap().len(), 1);
        drop(reopened);
        std::fs::remove_dir_all(directory).unwrap();
    }
}

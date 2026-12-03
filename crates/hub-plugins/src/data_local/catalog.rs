//! 可信桌面来源/观察表；普通DataProvider KV不能改写这些表。
use super::{DirectoryPreference, DirectoryPreferencePatch, SqliteDataProvider};
use crate::catalog::{CatalogCandidate, CatalogSourceConfig, valid_id, validate_candidates};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const MAX_SOURCES: usize = 32;
const MAX_CACHED_ITEMS: usize = 10_000;
const MAX_CACHED_BYTES: usize = 1024 * 1024;

/// 来源最近一次显式检查状态；失败不能等价为空。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CatalogStatus {
    /// 尚未显式刷新，无候选并不代表来源为空。
    NotRefreshed,
    /// 最近一次刷新完整成功，允许零候选。
    Ready,
    /// 最近一次刷新失败，保留上次成功观察并标为陈旧。
    Error,
}
/// 无外部原始错误文本的错误类别。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CatalogFailure {
    /// 来源不可用或未被识别的失败。
    SourceUnavailable,
    /// 有界CLI等待超时。
    Timeout,
    /// 来源返回或序列化超过固定预算。
    InvalidResponse,
    /// GitHub限流，不能据此声称没有候选。
    RateLimited,
    /// 来源目录/账户权限被拒绝。
    Permission,
}
/// 内部持久观察；revision用于比较交换，旧刷新不能覆盖已改变的来源/观察。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogSourceRecord {
    /// 宿主生成的UUID v4。
    pub source_id: String,
    /// 每次成功提交刷新后改变的UUID v4。
    pub revision: String,
    /// 用户明确配置的无secret来源。
    pub config: CatalogSourceConfig,
    /// 最近一次检查状态。
    pub status: CatalogStatus,
    /// 最近一次检查尝试结束时间，UTC epoch ms。
    pub attempted_at_ms: Option<u64>,
    /// 上次成功观察时间，UTC epoch ms。
    pub observed_at_ms: Option<u64>,
    /// 上次成功观察身份；失败保留，但stale=true且安装会拒绝。
    pub observation_id: Option<String>,
    /// 固定错误类别，不含来源文本/凭据/路径/栈。
    pub error: Option<CatalogFailure>,
    /// 上次完整成功的候选。
    pub items: Vec<CatalogCandidate>,
}
impl CatalogSourceRecord {
    /// 仅成功且5分钟内的观察视为新鲜；时间回拨也视为陈旧。
    #[must_use]
    pub fn stale(&self, now_ms: u64) -> bool {
        self.status != CatalogStatus::Ready
            || self.observed_at_ms.is_none_or(|at| {
                now_ms
                    .checked_sub(at)
                    .is_none_or(|elapsed| elapsed >= 300_000)
            })
    }
    /// 显式刷新15秒节流；成功和失败均不自动再次触发网络。
    #[must_use]
    pub fn throttled(&self, now_ms: u64) -> bool {
        self.attempted_at_ms.is_some_and(|at| {
            now_ms
                .checked_sub(at)
                .is_none_or(|elapsed| elapsed < 15_000)
        })
    }
}
/// 可展示的来源状态，不重复携带全部候选。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSourceView {
    /// 用户来源身份。
    pub source_id: String,
    /// 最新持久修订身份。
    pub revision: String,
    /// 公开无secret配置。
    pub config: CatalogSourceConfig,
    /// 最近尝试状态。
    pub status: CatalogStatus,
    /// 成功观察身份，未观察为空。
    pub observation_id: Option<String>,
    /// 最近尝试时间，UTC epoch ms。
    pub attempted_at_ms: Option<u64>,
    /// 成功观察时间，UTC epoch ms。
    pub observed_at_ms: Option<u64>,
    /// 来源失败/过期/未刷新时为true。
    pub stale: bool,
    /// 固定失败类别。
    pub error: Option<CatalogFailure>,
    /// 上次成功观察条目数；失败保留旧条目数。
    pub item_count: usize,
}
/// 真正可安装来源中的候选及当前本机安装分类，不与已装目录混同。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItemView {
    /// 候选属于哪个显式来源。
    pub source_id: String,
    /// 必须与安装请求一起提交的成功观察身份。
    pub observation_id: String,
    /// 无secret工具摘要。
    #[serde(flatten)]
    pub candidate: CatalogCandidate,
    /// 精确版本是否已经安装，不表示是current。
    pub installed: bool,
    /// 同ID当前版本，没有安装为空。
    pub current_version: Option<String>,
    /// 仅来源新鲜、平台声明相符且精确版本未安装时允许点击安装。
    pub installable: bool,
    /// 平台声明是否适用于当前宿主；未声明兼容通用。
    pub platform_status: &'static str,
    /// 旧观察只可展示，不可当新鲜目录安装。
    pub stale: bool,
    /// 持久个人显示偏好，按toolId跨来源共享，不改变权限。
    pub preference: DirectoryPreference,
}
/// 有界的完整目录；sources空仅表示用户没有配置来源。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogView {
    /// 真正持久的显式来源。
    pub sources: Vec<CatalogSourceView>,
    /// 包含隐藏/已装/不兼容候选，不偷偷过滤造成空目录错觉。
    pub items: Vec<CatalogItemView>,
    /// 查询时间，UTC epoch ms，不表示网络刷新时间。
    pub read_at_ms: u64,
}

pub(super) fn initialize(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS desktop_catalog_sources (
        source_id TEXT PRIMARY KEY, revision TEXT NOT NULL, record TEXT NOT NULL);",
        )
        .map_err(|_| "目录来源表初始化失败".into())
}
fn read_records(connection: &Connection) -> Result<Vec<CatalogSourceRecord>, String> {
    let mut statement = connection.prepare("SELECT source_id,revision,record FROM desktop_catalog_sources ORDER BY source_id LIMIT 33")
        .map_err(|_| "目录来源读取失败".to_owned())?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|_| "目录来源读取失败".to_owned())?;
    let mut records = Vec::new();
    let mut total_bytes = 0;
    let mut total_items = 0;
    for row in rows {
        let (id, revision, text) = row.map_err(|_| "目录来源读取失败".to_owned())?;
        if text.len() > crate::catalog::MAX_SOURCE_BYTES + 16_384 {
            return Err("目录来源缓存超过字节预算".into());
        }
        let record: CatalogSourceRecord =
            serde_json::from_str(&text).map_err(|_| "目录来源缓存损坏".to_owned())?;
        validate_uuid(&id)?;
        validate_uuid(&revision)?;
        if record.source_id != id || record.revision != revision {
            return Err("目录来源缓存身份不一致".into());
        }
        record.config.validate()?;
        validate_candidates(&record.items)?;
        if let Some(observation) = &record.observation_id {
            validate_uuid(observation)?;
        }
        if (record.observed_at_ms.is_some() != record.observation_id.is_some())
            || (!record.items.is_empty() && record.observation_id.is_none())
            || (record.status == CatalogStatus::Ready
                && (record.observation_id.is_none() || record.error.is_some()))
            || (record.status == CatalogStatus::Error && record.error.is_none())
        {
            return Err("目录来源缓存状态不一致".into());
        }
        total_bytes += text.len();
        total_items += record.items.len();
        records.push(record);
    }
    if records.len() > MAX_SOURCES
        || total_items > MAX_CACHED_ITEMS
        || total_bytes > MAX_CACHED_BYTES
    {
        return Err("目录来源缓存超过总预算".into());
    }
    Ok(records)
}
fn validate_uuid(value: &str) -> Result<(), String> {
    if uuid::Uuid::parse_str(value)
        .is_ok_and(|id| id.get_version_num() == 4 && id.to_string() == value)
    {
        Ok(())
    } else {
        Err("目录来源身份无效".into())
    }
}
fn write_record(connection: &Connection, record: &CatalogSourceRecord) -> Result<(), String> {
    let text = serde_json::to_string(record).map_err(|_| "目录来源序列化失败".to_owned())?;
    connection
        .execute(
            "INSERT INTO desktop_catalog_sources(source_id,revision,record) VALUES(?1,?2,?3)
        ON CONFLICT(source_id) DO UPDATE SET revision=excluded.revision,record=excluded.record",
            params![record.source_id, record.revision, text],
        )
        .map_err(|_| "目录来源保存失败".to_owned())?;
    // 同一事务内检验全局预算，失败由事务回滚，不能落半次结果。
    read_records(connection)?;
    Ok(())
}
fn read_preferences(
    connection: &Connection,
) -> Result<HashMap<String, DirectoryPreference>, String> {
    let mut preferences = HashMap::new();
    let mut statement = connection.prepare("SELECT tool_id,pinned,sort_order,visible FROM desktop_directory_preferences LIMIT 10001")
            .map_err(|_| "目录偏好读取失败".to_owned())?;
    for row in statement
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
        .map_err(|_| "目录偏好读取失败".to_owned())?
    {
        let (id, preference) = row.map_err(|_| "目录偏好读取失败".to_owned())?;
        preferences.insert(id, preference);
    }
    if preferences.len() > MAX_CACHED_ITEMS {
        return Err("目录偏好超过预算".into());
    }

    Ok(preferences)
}
impl SqliteDataProvider {
    /// 读取显式来源和最近完整成功缓存，不联网、不枚举文件系统。
    ///
    /// # Errors
    /// 数据库/持久字段无效或超过预算时失败，不返回伪空目录。
    pub async fn catalog_sources(&self) -> Result<Vec<CatalogSourceRecord>, String> {
        read_records(&*self.connection.lock().await)
    }

    /// 原子添加来源；配置后仍是not-refreshed，不暗中检查或安装。
    ///
    /// # Errors
    /// 配置非法、重复、超过32项或持久失败时拒绝。
    pub async fn add_catalog_source(
        &self,
        config: CatalogSourceConfig,
    ) -> Result<CatalogSourceRecord, String> {
        config.validate()?;
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| "目录来源事务失败".to_owned())?;
        let records = read_records(&transaction)?;
        if records.len() >= MAX_SOURCES {
            return Err("目录来源已达32项上限".into());
        }
        if records.iter().any(|record| record.config == config) {
            return Err("目录来源已存在".into());
        }
        let record = CatalogSourceRecord {
            source_id: uuid::Uuid::new_v4().to_string(),
            revision: uuid::Uuid::new_v4().to_string(),
            config,
            status: CatalogStatus::NotRefreshed,
            attempted_at_ms: None,
            observed_at_ms: None,
            observation_id: None,
            error: None,
            items: Vec::new(),
        };
        write_record(&transaction, &record)?;
        transaction
            .commit()
            .map_err(|_| "目录来源提交失败".to_owned())?;
        Ok(record)
    }

    /// 原子删除一个精确修订的来源，绝不卸载工具或删原包。
    ///
    /// # Errors
    /// 身份/修订无效、来源已变化/删除或持久失败时拒绝。
    pub async fn remove_catalog_source(
        &self,
        source_id: &str,
        revision: &str,
    ) -> Result<(), String> {
        validate_uuid(source_id)?;
        validate_uuid(revision)?;
        let connection = self.connection.lock().await;
        let changed = connection
            .execute(
                "DELETE FROM desktop_catalog_sources WHERE source_id=?1 AND revision=?2",
                params![source_id, revision],
            )
            .map_err(|_| "目录来源删除失败".to_owned())?;
        if changed != 1 {
            return Err("目录来源修订冲突".into());
        }
        Ok(())
    }

    /// 比较交换整次来源观察；旧网络任务不能复活删除来源或覆盖后来结果。
    ///
    /// # Errors
    /// 来源修订冲突、观察无效、总预算超限或原子提交失败时拒绝。
    pub async fn commit_catalog_refresh(
        &self,
        source_id: &str,
        revision: &str,
        result: Result<Vec<CatalogCandidate>, CatalogFailure>,
        now_ms: u64,
    ) -> Result<CatalogSourceRecord, String> {
        validate_uuid(source_id)?;
        validate_uuid(revision)?;
        if let Ok(items) = &result {
            validate_candidates(items)?;
        }
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| "目录来源事务失败".to_owned())?;
        let mut record = read_records(&transaction)?
            .into_iter()
            .find(|record| record.source_id == source_id && record.revision == revision)
            .ok_or_else(|| "目录来源修订冲突".to_owned())?;
        record.revision = uuid::Uuid::new_v4().to_string();
        record.attempted_at_ms = Some(now_ms);
        match result {
            Ok(items) => {
                record.items = items;
                record.status = CatalogStatus::Ready;
                record.error = None;
                record.observed_at_ms = Some(now_ms);
                record.observation_id = Some(uuid::Uuid::new_v4().to_string());
            }
            Err(error) => {
                record.status = CatalogStatus::Error;
                record.error = Some(error);
            }
        }
        write_record(&transaction, &record)?;
        transaction
            .commit()
            .map_err(|_| "目录来源提交失败".to_owned())?;
        Ok(record)
    }

    /// 读取真正来源候选及已安装/可安装分类；与偏好/安装状态在同一读事务中一致。
    ///
    /// # Errors
    /// 数据库、摘要、安装/偏好表损坏或预算超限时失败。
    pub async fn catalog_view(&self, now_ms: u64, platform: &str) -> Result<CatalogView, String> {
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction()
            .map_err(|_| "目录视图事务失败".to_owned())?;
        let sources = read_records(&transaction)?;
        let mut installed = HashSet::new();
        let mut currents = HashMap::new();
        let mut statement = transaction.prepare("SELECT it.tool_id,it.version,ct.version FROM installed_tools it LEFT JOIN current_tools ct ON ct.tool_id=it.tool_id LIMIT 10001")
            .map_err(|_| "目录安装分类读取失败".to_owned())?;
        for row in statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(|_| "目录安装分类读取失败".to_owned())?
        {
            let (tool, version, current) = row.map_err(|_| "目录安装分类读取失败".to_owned())?;
            if let Some(current) = current {
                currents.insert(tool.clone(), current);
            }
            installed.insert((tool, version));
        }
        if installed.len() > MAX_CACHED_ITEMS {
            return Err("目录安装分类超过预算".into());
        }
        let preferences = read_preferences(&transaction)?;
        let mut view = CatalogView {
            sources: Vec::new(),
            items: Vec::new(),
            read_at_ms: now_ms,
        };
        for record in sources {
            let stale = record.stale(now_ms);
            view.sources.push(CatalogSourceView {
                source_id: record.source_id.clone(),
                revision: record.revision,
                config: record.config,
                status: record.status,
                observation_id: record.observation_id.clone(),
                attempted_at_ms: record.attempted_at_ms,
                observed_at_ms: record.observed_at_ms,
                stale,
                error: record.error,
                item_count: record.items.len(),
            });
            for candidate in record.items {
                let exact =
                    installed.contains(&(candidate.tool_id.clone(), candidate.version.clone()));
                let supported = candidate.platforms.is_empty()
                    || candidate.platforms.iter().any(|value| value == platform);
                view.items.push(CatalogItemView {
                    source_id: record.source_id.clone(),
                    observation_id: record.observation_id.clone().ok_or("目录观察身份缺失")?,
                    current_version: currents.get(&candidate.tool_id).cloned(),
                    preference: preferences
                        .get(&candidate.tool_id)
                        .cloned()
                        .unwrap_or_default(),
                    candidate,
                    installed: exact,
                    installable: !stale && !exact && supported,
                    platform_status: if supported {
                        "supported"
                    } else {
                        "unsupported"
                    },
                    stale,
                });
            }
        }
        view.items.sort_by(|left, right| {
            (
                !left.preference.pinned,
                left.preference.order,
                &left.candidate.category,
                &left.candidate.tool_id,
                &left.source_id,
                &left.candidate.version,
            )
                .cmp(&(
                    !right.preference.pinned,
                    right.preference.order,
                    &right.candidate.category,
                    &right.candidate.tool_id,
                    &right.source_id,
                    &right.candidate.version,
                ))
        });
        Ok(view)
    }

    /// 为实际候选设置持久显示偏好；和已安装目录共享同一toolId偏好，不扩展调用权限。
    ///
    /// # Errors
    /// 非真实缓存候选、偏好非法、容量或事务失败时拒绝。
    pub async fn set_catalog_preference(
        &self,
        tool_id: &str,
        patch: DirectoryPreferencePatch,
    ) -> Result<(), String> {
        patch.validate()?;
        if !valid_id(tool_id) {
            return Err("目录工具ID无效".into());
        }
        let mut connection = self.connection.lock().await;
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| "目录偏好事务失败".to_owned())?;
        if !read_records(&transaction)?
            .iter()
            .any(|record| record.items.iter().any(|item| item.tool_id == tool_id))
        {
            return Err("工具不是来源目录候选".into());
        }
        let count: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM desktop_directory_preferences",
                [],
                |row| row.get(0),
            )
            .map_err(|_| "目录偏好读取失败".to_owned())?;
        let exists = transaction
            .query_row(
                "SELECT 1 FROM desktop_directory_preferences WHERE tool_id=?1",
                [tool_id],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(|_| "目录偏好读取失败".to_owned())?
            .is_some();
        if count >= 10_000 && !exists {
            return Err("目录偏好已达10000项上限".into());
        }
        transaction.execute("INSERT INTO desktop_directory_preferences(tool_id,pinned,sort_order,visible)
            VALUES(?1,COALESCE(?2,0),COALESCE(?3,0),COALESCE(?4,1)) ON CONFLICT(tool_id) DO UPDATE SET
            pinned=COALESCE(?2,pinned),sort_order=COALESCE(?3,sort_order),visible=COALESCE(?4,visible)",
            params![tool_id,patch.pinned,patch.order,patch.visible]).map_err(|_| "目录偏好保存失败".to_owned())?;
        transaction
            .commit()
            .map_err(|_| "目录偏好提交失败".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn candidate() -> CatalogCandidate {
        CatalogCandidate {
            tool_id: "com.example.catalog".into(),
            version: "1.0.0".into(),
            name: "Catalog".into(),
            description: "本地真实候选".into(),
            category: Some("utility".into()),
            platforms: vec!["windows".into()],
        }
    }

    #[tokio::test]
    async fn catalog_persistence_cas_failure_retention_empty_and_install_classification() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("catalog-db-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let database = root.join("hub.sqlite3");
        let provider = SqliteDataProvider::open(&database).unwrap();
        let config = CatalogSourceConfig::Local {
            location: root.to_string_lossy().into(),
        };
        let source = provider.add_catalog_source(config.clone()).await.unwrap();
        assert_eq!(source.status, CatalogStatus::NotRefreshed);
        assert!(provider.add_catalog_source(config).await.is_err());
        let refreshed = provider
            .commit_catalog_refresh(
                &source.source_id,
                &source.revision,
                Ok(vec![candidate()]),
                100_000,
            )
            .await
            .unwrap();
        assert!(
            provider
                .commit_catalog_refresh(
                    &source.source_id,
                    &source.revision,
                    Ok(Vec::new()),
                    100_001
                )
                .await
                .is_err(),
            "旧结果不能覆盖新观察"
        );
        let view = provider.catalog_view(100_001, "windows").await.unwrap();
        assert!(view.items[0].installable);
        assert!(!view.items[0].installed);
        assert_eq!(view.items[0].candidate.category.as_deref(), Some("utility"));
        provider
            .set_catalog_preference(
                "com.example.catalog",
                serde_json::from_value(json!({"pinned":true,"visible":false,"order":17})).unwrap(),
            )
            .await
            .unwrap();
        provider
            .record_install("com.example.catalog", "0.9.0", None, true)
            .await
            .unwrap();
        let reopened = SqliteDataProvider::open(&database).unwrap();
        let view = reopened.catalog_view(100_002, "windows").await.unwrap();
        assert!(!view.items[0].preference.visible);
        assert_eq!(view.items[0].preference.order, 17);
        assert_eq!(view.items[0].current_version.as_deref(), Some("0.9.0"));
        assert!(view.items[0].installable);
        assert_eq!(
            reopened.catalog_view(100_002, "macos").await.unwrap().items[0].platform_status,
            "unsupported"
        );
        provider
            .record_install("com.example.catalog", "1.0.0", None, true)
            .await
            .unwrap();
        let view = provider.catalog_view(100_003, "windows").await.unwrap();
        assert!(view.items[0].installed);
        assert!(!view.items[0].installable);
        assert_failure_retention_and_delete(&provider, &source, &refreshed).await;
    }

    async fn assert_failure_retention_and_delete(
        provider: &SqliteDataProvider,
        source: &CatalogSourceRecord,
        refreshed: &CatalogSourceRecord,
    ) {
        let failed = provider
            .commit_catalog_refresh(
                &source.source_id,
                &refreshed.revision,
                Err(CatalogFailure::Timeout),
                120_000,
            )
            .await
            .unwrap();
        assert_eq!(failed.items, refreshed.items);
        assert_eq!(failed.observation_id, refreshed.observation_id);
        let view = provider.catalog_view(120_001, "windows").await.unwrap();
        assert_eq!(view.sources[0].status, CatalogStatus::Error);
        assert_eq!(view.items.len(), 1);
        assert!(view.items[0].stale);
        let empty = provider
            .commit_catalog_refresh(&source.source_id, &failed.revision, Ok(Vec::new()), 140_000)
            .await
            .unwrap();
        assert_eq!(empty.status, CatalogStatus::Ready);
        assert!(empty.items.is_empty());
        assert!(empty.observation_id.is_some());
        assert!(
            provider
                .remove_catalog_source(&source.source_id, &failed.revision)
                .await
                .is_err()
        );
        provider
            .remove_catalog_source(&source.source_id, &empty.revision)
            .await
            .unwrap();
        assert!(
            provider
                .commit_catalog_refresh(
                    &source.source_id,
                    &empty.revision,
                    Ok(vec![candidate()]),
                    150_000
                )
                .await
                .is_err()
        );
        assert_eq!(
            provider
                .current_version("com.example.catalog")
                .await
                .unwrap()
                .as_deref(),
            Some("1.0.0"),
            "移除来源不卸载工具"
        );
        assert_eq!(
            provider.directory_view().await.unwrap()[0].preference.order,
            17,
            "已装与候选共享偏好"
        );
    }

    #[tokio::test]
    async fn catalog_rejected_commit_keeps_old_revision_and_observation_atomically() {
        let provider = SqliteDataProvider::open(":memory:").unwrap();
        let config = CatalogSourceConfig::Github {
            location: "https://github.com/example/catalog".into(),
            reference: None,
            auth_mode: crate::source_github::GithubAuthMode::Anonymous,
        };
        let source = provider.add_catalog_source(config).await.unwrap();
        provider.connection.lock().await.execute_batch("CREATE TRIGGER reject_refresh BEFORE UPDATE ON desktop_catalog_sources BEGIN SELECT RAISE(ABORT,'fixture reject'); END;").unwrap();
        assert!(
            provider
                .commit_catalog_refresh(
                    &source.source_id,
                    &source.revision,
                    Ok(vec![candidate()]),
                    100_000
                )
                .await
                .is_err()
        );
        let unchanged = provider.catalog_sources().await.unwrap().remove(0);
        assert_eq!(unchanged.revision, source.revision);
        assert_eq!(unchanged.status, CatalogStatus::NotRefreshed);
        assert!(unchanged.items.is_empty());
        assert!(unchanged.observed_at_ms.is_none());
        // 普通KV不能伪造来源表身份。
        provider
            .set_config(
                "com.hub.desktop",
                "desktop_catalog_sources",
                &json!([candidate()]),
            )
            .await
            .unwrap();
        assert!(
            provider
                .catalog_view(100_000, "windows")
                .await
                .unwrap()
                .items
                .is_empty()
        );
    }
}

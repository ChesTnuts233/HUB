//! 插件普通设置的封闭Schema与独立持久层；不接受凭据，不经工具通用KV暴露。
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::path::Path;

const MAX_BYTES: usize = 65_536;

/// 已校验的普通设置Schema；不包含路径或运行时权限。
pub struct SettingsSchema(Value);
impl SettingsSchema {
    /// 从可信安装包读取后的JSON构建；所有object必须显式封闭，禁止外部引用及敏感值。
    ///
    /// # Errors
    /// 非法/过大Schema、开放对象、引用或敏感字段返回固定错误，不包含Schema/值。
    pub fn new(schema: Value) -> Result<Self, &'static str> {
        bounded(&schema)?;
        if schema["type"] != "object" {
            return Err("设置Schema根必须是object");
        }
        let mut budget = 2_048;
        inspect_schema(&schema, 0, &mut budget)?;
        // 编译路径不解析任何$ref；故意不返回可能包含值的原始Schema错误。
        let check = hub_protocol::validate_json(&schema, &Value::Null);
        if matches!(
            check,
            Err(hub_protocol::SchemaValidationError::InvalidSchema(_))
        ) {
            return Err("设置Schema无法编译");
        }
        Ok(Self(schema))
    }
    /// 校验一次完整替换的设置值，不隐式合并或填默认值。
    ///
    /// # Errors
    /// 未知字段、缺required、类型/范围/格式或大小不符返回固定错误。
    pub fn validate(&self, value: &Value) -> Result<(), &'static str> {
        bounded(value)?;
        if !value.is_object() {
            return Err("设置值必须是JSON对象");
        }
        hub_protocol::validate_json(&self.0, value).map_err(|_| "设置值不符合Schema")
    }
    /// 仅用于可信主页面显式get；不能加入普通snapshot或日志。
    #[must_use]
    pub fn json(&self) -> &Value {
        &self.0
    }
}
fn bounded(value: &Value) -> Result<(), &'static str> {
    if serde_json::to_vec(value).map_or(true, |bytes| bytes.len() > MAX_BYTES) {
        return Err("设置JSON超过64KiB预算");
    }
    Ok(())
}
fn inspect_schema(value: &Value, depth: usize, budget: &mut usize) -> Result<(), &'static str> {
    if depth > 16 || *budget == 0 {
        return Err("设置Schema结构超过预算");
    }
    *budget -= 1;
    let object = value.as_object().ok_or("设置Schema必须显式声明类型")?;
    for key in object.keys() {
        if ![
            "$schema",
            "type",
            "title",
            "description",
            "default",
            "enum",
            "const",
            "properties",
            "required",
            "additionalProperties",
            "items",
            "minItems",
            "maxItems",
            "uniqueItems",
            "minLength",
            "maxLength",
            "pattern",
            "format",
            "minimum",
            "maximum",
            "exclusiveMinimum",
            "exclusiveMaximum",
            "multipleOf",
            "writeOnly",
            "readOnly",
            "x-hub-sensitive",
        ]
        .contains(&key.as_str())
        {
            return Err("设置Schema包含不支持的关键字或引用");
        }
    }
    if object.get("$schema").is_some_and(|schema| {
        schema != "http://json-schema.org/draft-07/schema#"
            && schema != "https://json-schema.org/draft-07/schema#"
    }) {
        return Err("设置Schema仅支持内置draft-07");
    }
    if object.get("writeOnly") == Some(&Value::Bool(true))
        || object.get("x-hub-sensitive") == Some(&Value::Bool(true))
        || object.get("format").and_then(Value::as_str) == Some("password")
    {
        return Err("凭据不能存入普通插件设置");
    }
    if object.get("readOnly") == Some(&Value::Bool(true)) {
        return Err("只读字段不能声明为可写插件设置");
    }
    match object.get("type").and_then(Value::as_str) {
        Some("object") => {
            if object.get("additionalProperties") != Some(&Value::Bool(false)) {
                return Err("设置Schema对象必须显式禁止未知字段");
            }
            if let Some(properties) = object.get("properties") {
                for schema in properties
                    .as_object()
                    .ok_or("设置Schema属性声明无效")?
                    .values()
                {
                    inspect_schema(schema, depth + 1, budget)?;
                }
            }
        }
        Some("array") => inspect_schema(
            object.get("items").ok_or("设置Schema数组必须声明items")?,
            depth + 1,
            budget,
        )?,
        Some("string" | "integer" | "number" | "boolean" | "null") => {}
        _ => return Err("设置Schema必须显式声明支持的单一类型"),
    }
    Ok(())
}

/// 由可信宿主从安装清单派生，不从iframe自报的配置命名空间。
#[derive(Clone, Copy)]
pub struct SettingsOwner<'a> {
    /// 插件ID。
    pub plugin: &'a str,
    /// 设置贡献ID。
    pub contribution: &'a str,
    /// 当前清单版本。
    pub version: &'a str,
}

/// 显式设置get结果。value只供可信主页面，不是snapshot字段；Debug不打印值。
pub struct SettingsRecord {
    /// 没有保存记录时为0，写入时须携带此修订号以免覆盖其它编辑。
    pub revision: u64,
    /// 上次保存时的owner版本；未保存时为空。
    pub saved_version: Option<String>,
    /// 本次Schema与上次保存时是否一致。
    pub schema_matches: bool,
    /// 保存值是否仍满足当前可信Schema。
    pub valid: bool,
    /// 整体普通配置值，不含任何宿主管理token。
    pub value: Value,
}
impl std::fmt::Debug for SettingsRecord {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output
            .debug_struct("SettingsRecord")
            .field("revision", &self.revision)
            .field("valid", &self.valid)
            .field("value", &"[REDACTED]")
            .finish_non_exhaustive()
    }
}
/// 独立SQLite表，不允许工具通用KV接口读取；由native阻塞任务持有真实退出屏障。
pub struct SettingsStore(Connection);
impl SettingsStore {
    /// 打开专用数据库；调用方只可传当前`HUB_HOME`内固定路径，不从renderer接收路径。
    ///
    /// # Errors
    /// 打开或表结构初始化失败只返回固定错误。
    pub fn open(path: &Path) -> Result<Self, &'static str> {
        let connection = Connection::open(path).map_err(|_| "插件设置数据库不可读")?;
        connection
            .busy_timeout(std::time::Duration::from_secs(3))
            .map_err(|_| "插件设置数据库不可用")?;
        connection.execute_batch("CREATE TABLE IF NOT EXISTS plugin_settings (plugin_id TEXT NOT NULL, contribution_id TEXT NOT NULL, version TEXT NOT NULL, schema_json TEXT NOT NULL, value_json TEXT NOT NULL, revision INTEGER NOT NULL, PRIMARY KEY(plugin_id,contribution_id));")
            .map_err(|_|"插件设置数据库不可用")?;
        Ok(Self(connection))
    }
    /// 显式读取普通设置；不改变旧值，Schema变化也不静默丢弃用户配置。
    ///
    /// # Errors
    /// ID无效、存储或编码损坏返回固定错误，不返回原始SQL/值。
    pub fn get(
        &self,
        plugin: &str,
        contribution: &str,
        schema: &SettingsSchema,
    ) -> Result<SettingsRecord, &'static str> {
        ids(plugin, contribution)?;
        let saved=self.0.query_row("SELECT version,schema_json,value_json,revision FROM plugin_settings WHERE plugin_id=?1 AND contribution_id=?2",params![plugin,contribution],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,u64>(3)?)))
            .optional().map_err(|_|"插件设置读取失败")?;
        let Some((version, previous, value, revision)) = saved else {
            let value = json!({});
            return Ok(SettingsRecord {
                revision: 0,
                saved_version: None,
                schema_matches: true,
                valid: schema.validate(&value).is_ok(),
                value,
            });
        };
        if previous.len() > MAX_BYTES || value.len() > MAX_BYTES {
            return Err("插件设置记录超过预算");
        }
        let previous: Value = serde_json::from_str(&previous).map_err(|_| "插件设置记录损坏")?;
        let value: Value = serde_json::from_str(&value).map_err(|_| "插件设置记录损坏")?;
        Ok(SettingsRecord {
            revision,
            saved_version: Some(version),
            schema_matches: previous == schema.0,
            valid: schema.validate(&value).is_ok(),
            value,
        })
    }
    /// 在单个IMMEDIATE事务中校验revision并完整替换值/版本/Schema，拒绝部分更新。
    ///
    /// # Errors
    /// 输入、Schema、修订冲突或存储失败不修改旧记录；错误不包含用户值。
    pub fn set(
        &mut self,
        owner: SettingsOwner<'_>,
        schema: &SettingsSchema,
        value: &Value,
        expected_revision: u64,
    ) -> Result<SettingsRecord, &'static str> {
        let SettingsOwner {
            plugin,
            contribution,
            version,
        } = owner;
        ids(plugin, contribution)?;
        if semver::Version::parse(version).is_err() || version.len() > 128 {
            return Err("插件版本无效");
        }
        schema.validate(value)?;
        let schema_raw = serde_json::to_string(&schema.0).map_err(|_| "设置Schema编码失败")?;
        let value_raw = serde_json::to_string(value).map_err(|_| "设置值编码失败")?;
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| "插件设置写入失败")?;
        let current = transaction
            .query_row(
                "SELECT revision FROM plugin_settings WHERE plugin_id=?1 AND contribution_id=?2",
                params![plugin, contribution],
                |row| row.get::<_, u64>(0),
            )
            .optional()
            .map_err(|_| "插件设置读取失败")?
            .unwrap_or(0);
        if current != expected_revision {
            return Err("插件设置修订冲突，请重新读取");
        }
        let next = current
            .checked_add(1)
            .filter(|next| *next <= (u64::MAX >> 1))
            .ok_or("插件设置修订超过预算")?;
        transaction.execute("INSERT INTO plugin_settings(plugin_id,contribution_id,version,schema_json,value_json,revision) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(plugin_id,contribution_id) DO UPDATE SET version=excluded.version,schema_json=excluded.schema_json,value_json=excluded.value_json,revision=excluded.revision",params![plugin,contribution,version,schema_raw,value_raw,next]).map_err(|_|"插件设置写入失败")?;
        transaction.commit().map_err(|_| "插件设置提交失败")?;
        Ok(SettingsRecord {
            revision: next,
            saved_version: Some(version.into()),
            schema_matches: true,
            valid: true,
            value: value.clone(),
        })
    }
}
fn ids(plugin: &str, contribution: &str) -> Result<(), &'static str> {
    for id in [plugin, contribution] {
        if id.is_empty()
            || id.len() > 200
            || id.starts_with('-')
            || id.contains("..")
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        {
            return Err("插件设置ID无效");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn schema() -> SettingsSchema {
        SettingsSchema::new(json!({"type":"object","additionalProperties":false,"required":["label","limit"],"properties":{
            "label":{"type":"string","minLength":1,"maxLength":64},
            "limit":{"type":"integer","minimum":1,"maximum":9},
            "nested":{"type":"object","additionalProperties":false,"properties":{"enabled":{"type":"boolean"}}}
        }})).unwrap()
    }
    fn owner() -> SettingsOwner<'static> {
        SettingsOwner {
            plugin: "com.example.settings",
            contribution: "display",
            version: "1.0.0",
        }
    }
    #[test]
    fn real_sqlite_is_atomic_revisioned_namespaced_and_preserves_values_after_schema_change() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("plugin-settings-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("plugin-settings.sqlite3");
        let mut first = SettingsStore::open(&path).unwrap();
        let mut second = SettingsStore::open(&path).unwrap();
        let schema = schema();
        assert!(
            !first
                .get(owner().plugin, owner().contribution, &schema)
                .unwrap()
                .valid
        );
        let saved = first
            .set(
                owner(),
                &schema,
                &json!({"label":"FIXTURE_PRIVATE","limit":2}),
                0,
            )
            .unwrap();
        assert_eq!(saved.revision, 1);
        assert!(saved.valid);
        assert!(!format!("{saved:?}").contains("FIXTURE_PRIVATE"));
        let stale = second
            .get(owner().plugin, owner().contribution, &schema)
            .unwrap();
        assert_eq!(stale.revision, 1);
        first
            .set(owner(), &schema, &json!({"label":"next","limit":3}), 1)
            .unwrap();
        assert_eq!(
            second
                .set(owner(), &schema, &json!({"label":"lost","limit":4}), 1)
                .unwrap_err(),
            "插件设置修订冲突，请重新读取"
        );
        for invalid in [
            json!({"label":"bad","limit":10}),
            json!({"label":"bad","limit":2,"other":"secret"}),
            json!({"label":"bad","limit":2,"nested":{"unexpected":true}}),
            json!({"limit":2}),
        ] {
            assert!(second.set(owner(), &schema, &invalid, 2).is_err());
        }
        let fresh = SettingsStore::open(&path)
            .unwrap()
            .get(owner().plugin, owner().contribution, &schema)
            .unwrap();
        assert_eq!(fresh.value, json!({"label":"next","limit":3}));
        assert_eq!(fresh.revision, 2);
        assert_eq!(fresh.saved_version.as_deref(), Some("1.0.0"));
        let changed=SettingsSchema::new(json!({"type":"object","additionalProperties":false,"properties":{"only":{"type":"boolean"}}})).unwrap();
        let old = first
            .get(owner().plugin, owner().contribution, &changed)
            .unwrap();
        assert!(!old.schema_matches && !old.valid);
        assert_eq!(old.value, fresh.value, "Schema变动不能静默丢用户值");
        assert_eq!(
            first
                .get("com.example.other", "display", &schema)
                .unwrap()
                .revision,
            0
        );
        assert!(first.get("../outside", "display", &schema).is_err());
        println!("preserved fixture {}", root.display());
    }
    #[test]
    fn schema_rejects_sensitive_fields_open_objects_refs_and_untyped_nested_values() {
        for property in [
            json!({"type":"string","writeOnly":true}),
            json!({"type":"string","readOnly":true}),
            json!({"type":"string","format":"password"}),
            json!({"type":"string","x-hub-sensitive":true}),
            json!({"$ref":"https://invalid.example/schema"}),
            json!({"type":"object","properties":{}}),
            json!({"type":"array","items":true}),
            json!({"type":["string","object"]}),
            json!({"anyOf":[{"type":"object"}]}),
        ] {
            assert!(SettingsSchema::new(json!({"type":"object","additionalProperties":false,"properties":{"x":property}})).is_err());
        }
        let bounded = schema();
        assert!(
            bounded
                .validate(&json!({"label":"x".repeat(MAX_BYTES),"limit":1}))
                .is_err()
        );
        assert!(bounded.validate(&json!({"label":"x","limit":2.5})).is_err());
    }
}

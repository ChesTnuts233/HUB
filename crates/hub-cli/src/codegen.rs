//! 按当前清单或运行目录生成 SDK 桩；业务文件一律 `create_new`。
use crate::{CodegenCommand, LanguageArg, action, daemon_rpc, write_new};
use anyhow::{Context, Result, bail};
use hub_protocol::CatalogDescribeResult;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn identifier(name: &str) -> String {
    let mut out = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>();
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        out.insert_str(0, "cap_");
    }
    if [
        "type", "match", "ref", "self", "async", "await", "loop", "class", "def", "import",
        "return", "fn", "mod", "pub",
    ]
    .contains(&out.as_str())
    {
        out.insert_str(0, "cap_");
    }
    out
}
fn schemas_from_manifest(
    path: &Path,
    requested: Option<&str>,
) -> Result<Vec<CatalogDescribeResult>> {
    let manifest = hub_protocol::load_tool_manifest(path)?;
    crate::validate_tool_schemas(path, &manifest)?;
    let root = path.parent().context("清单缺少目录")?.canonicalize()?;
    let mut result = Vec::new();
    for capability in manifest.provides {
        let name = format!("{}.{}", manifest.tool.id, capability.name);
        if requested.is_some_and(|request| request != manifest.tool.id && request != name) {
            continue;
        }
        let read = |relative: &str| -> Result<Value> {
            let file = root.join(relative).canonicalize()?;
            if !file.starts_with(&root) {
                bail!("Schema 越出工具目录");
            }
            Ok(serde_json::from_slice(&fs::read(file)?)?)
        };
        result.push(CatalogDescribeResult {
            capability: name,
            description: capability.description,
            input_schema: read(&capability.input)?,
            output_schema: read(&capability.output)?,
        });
    }
    Ok(result)
}
fn selected(requested: Option<&str>) -> Result<Vec<CatalogDescribeResult>> {
    let manifest = std::env::current_dir()?.join("hub.tool.toml");
    if manifest.is_file() {
        let items = schemas_from_manifest(&manifest, requested)?;
        if !items.is_empty() || requested.is_none() {
            return Ok(items);
        }
    }
    let request = requested.context("provider codegen 需要当前目录的 hub.tool.toml")?;
    if let Ok(result) = daemon_rpc("hub.catalog.describe", &json!({"capability":request})) {
        return Ok(vec![serde_json::from_value(result)?]);
    }
    let list = daemon_rpc("hub.catalog.list", &json!({}))?;
    let mut result = Vec::new();
    for item in list["items"].as_array().context("目录响应缺少 items")? {
        let name = item["id"].as_str().context("目录条目缺少 id")?;
        if name.starts_with(&format!("{request}.")) {
            result.push(serde_json::from_value(daemon_rpc(
                "hub.catalog.describe",
                &json!({"capability":name}),
            )?)?);
        }
    }
    if result.is_empty() {
        bail!("未找到能力或工具：{request}");
    }
    Ok(result)
}
fn schema_type(schema: &Value, lang: LanguageArg) -> String {
    let kind = schema.get("type").and_then(Value::as_str).unwrap_or("");
    match lang {
        LanguageArg::Ts => match kind {
            "string" => "string".into(),
            "integer" | "number" => "number".into(),
            "boolean" => "boolean".into(),
            "null" => "null".into(),
            "array" => format!("Array<{}>", schema_type(&schema["items"], lang)),
            "object" => {
                let mut fields = Vec::new();
                if let Some(properties) = schema["properties"].as_object() {
                    for (key, value) in properties {
                        let required = schema["required"]
                            .as_array()
                            .is_some_and(|items| items.contains(&json!(key)));
                        fields.push(format!(
                            "{}{}: {}",
                            serde_json::to_string(key).expect("string"),
                            if required { "" } else { "?" },
                            schema_type(value, lang)
                        ));
                    }
                }
                if schema["additionalProperties"] != false {
                    fields.push("[key: string]: unknown".into());
                }
                format!("{{ {} }}", fields.join("; "))
            }
            _ => "unknown".into(),
        },
        LanguageArg::Python => match kind {
            "string" => "str".into(),
            "integer" => "int".into(),
            "number" => "float".into(),
            "boolean" => "bool".into(),
            "null" => "None".into(),
            "array" => format!("List[{}]", schema_type(&schema["items"], lang)),
            "object" => "Dict[str, Any]".into(),
            _ => "Any".into(),
        },
        LanguageArg::Rust => match kind {
            "string" => "String".into(),
            "integer" => "i64".into(),
            "number" => "f64".into(),
            "boolean" => "bool".into(),
            "null" => "()".into(),
            "array" => format!("Vec<{}>", schema_type(&schema["items"], lang)),
            "object" => "serde_json::Map<String, serde_json::Value>".into(),
            _ => "serde_json::Value".into(),
        },
    }
}
fn render(template: &str, values: &[(&str, &str)]) -> Result<String> {
    let mut output = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let tail = &rest[start + 2..];
        let end = tail.find("}}").context("代码模板未闭合")?;
        let key = &tail[..end];
        let value = values
            .iter()
            .find(|(name, _)| *name == key)
            .with_context(|| format!("代码模板变量不存在：{key}"))?
            .1;
        output.push_str(value);
        rest = &tail[end + 2..];
    }
    output.push_str(rest);
    Ok(output)
}

// 模板片段优先保持完整，避免格式参数被拆散。
#[allow(clippy::too_many_lines, clippy::format_push_string)]
pub fn generate(command: CodegenCommand, as_json: bool) -> Result<()> {
    let (provider, requested, lang, output) = match command {
        CodegenCommand::Client {
            capability,
            lang,
            output,
        } => (false, Some(capability), lang, output),
        CodegenCommand::Provider { lang, output } => (true, None, lang, output),
    };
    let capabilities = selected(requested.as_deref())?;
    if capabilities.is_empty() {
        bail!("清单没有 provides 能力");
    }
    let mut names = std::collections::HashSet::new();
    let mut code = match lang {
        LanguageArg::Python => include_str!("../templates/codegen-python.txt").to_owned(),
        LanguageArg::Ts => include_str!("../templates/codegen-ts.txt").to_owned(),
        LanguageArg::Rust => include_str!("../templates/codegen-rust.txt").to_owned(),
    };
    if provider && matches!(lang, LanguageArg::Rust) {
        code.push_str("use hub_sdk_rust::hub_protocol;\n");
    }
    let streaming = if provider {
        hub_protocol::load_tool_manifest(std::env::current_dir()?.join("hub.tool.toml"))?
            .provides
            .into_iter()
            .map(|cap| (cap.name, cap.streaming))
            .collect::<std::collections::HashMap<_, _>>()
    } else {
        std::collections::HashMap::new()
    };
    let mut registrations = String::new();
    for item in &capabilities {
        let local = item.capability.rsplit('.').next().context("能力缺少名称")?;
        let name = identifier(local);
        if !names.insert(name.clone()) {
            bail!("能力名称转换后冲突：{name}");
        }
        let input = schema_type(&item.input_schema, lang);
        let output_type = schema_type(&item.output_schema, lang);
        let function = if capabilities.len() == 1 {
            "call".to_owned()
        } else {
            format!("call_{name}")
        };
        let full = serde_json::to_string(&item.capability)?;
        let local_json = serde_json::to_string(local)?;
        let description = serde_json::to_string(&item.description)?;
        let alias = format!("Cap{}", names.len());
        let full = if matches!(lang, LanguageArg::Rust) {
            format!("{:?}", item.capability)
        } else {
            full
        };
        let local_literal = if matches!(lang, LanguageArg::Rust) {
            format!("{local:?}")
        } else {
            local_json
        };
        let description = if matches!(lang, LanguageArg::Rust) {
            format!("{:?}", item.description)
        } else {
            description
        };
        let streaming = if *streaming.get(local).unwrap_or(&false) {
            if matches!(lang, LanguageArg::Python) {
                "True"
            } else {
                "true"
            }
        } else if matches!(lang, LanguageArg::Python) {
            "False"
        } else {
            "false"
        };
        let values = [
            ("alias", alias.as_str()),
            ("name", name.as_str()),
            ("function", function.as_str()),
            ("full", full.as_str()),
            ("local", local_literal.as_str()),
            ("description", description.as_str()),
            ("streaming", streaming),
        ];
        macro_rules! piece {
            ($file:literal) => {
                render(include_str!(concat!("../templates/", $file)), &values)?
            };
        }
        match lang {
            LanguageArg::Python => {
                code.push_str(&format!(
                    "\n{alias}Input = {input}\n{alias}Output = {output_type}\n"
                ));
                if provider {
                    code.push_str(&piece!("provider-fn.py.txt"));
                    registrations.push_str(&piece!("provider-bind.py.txt"));
                } else {
                    code.push_str(&piece!("client-fn.py.txt"));
                }
            }
            LanguageArg::Ts => {
                code.push_str(&format!("\nexport type {alias}Input = {input};\nexport type {alias}Output = {output_type};\n"));
                if provider {
                    code.push_str(&piece!("provider-fn.ts.txt"));
                    registrations.push_str(&piece!("provider-bind.ts.txt"));
                } else {
                    code.push_str(&piece!("client-fn.ts.txt"));
                }
            }
            LanguageArg::Rust => {
                code.push_str(&format!(
                    "\npub type {alias}Input = {input};\npub type {alias}Output = {output_type};\n"
                ));
                if provider {
                    code.push_str(&piece!("provider-fn.rs.txt"));
                    registrations.push_str(&piece!("provider-bind.rs.txt"));
                } else {
                    code.push_str(&piece!("client-fn.rs.txt"));
                }
            }
        }
    }
    if provider {
        let template = match lang {
            LanguageArg::Python => include_str!("../templates/provider-register.py.txt"),
            LanguageArg::Ts => include_str!("../templates/provider-register.ts.txt"),
            LanguageArg::Rust => include_str!("../templates/provider-register.rs.txt"),
        };
        code.push_str(&render(template, &[("registrations", &registrations)])?);
    }
    if matches!(lang, LanguageArg::Python) {
        let imports = ["Any", "Dict", "List", "cast"]
            .into_iter()
            .filter(|name| {
                code.split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|word| word == *name)
            })
            .collect::<Vec<_>>()
            .join(", ");
        code = code.replace("__TYPING_IMPORTS__", &imports);
    }
    let filename = match (provider, lang) {
        (false, LanguageArg::Python) => "hub_client.py",
        (true, LanguageArg::Python) => "hub_provider.py",
        (false, LanguageArg::Ts) => "hub-client.ts",
        (true, LanguageArg::Ts) => "hub-provider.ts",
        (false, LanguageArg::Rust) => "hub_client.rs",
        (true, LanguageArg::Rust) => "hub_provider.rs",
    };
    fs::create_dir_all(&output)?;
    let path = output.join(filename);
    write_new(&path, code)?;
    action(
        as_json,
        format!("已生成 {}", path.display()),
        json!({"path":path,"capabilities":capabilities.iter().map(|item|&item.capability).collect::<Vec<_>>()}),
    )
}

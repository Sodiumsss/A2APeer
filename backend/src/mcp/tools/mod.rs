//! MCP tool registry. Each submodule maps tool calls onto services.

mod account;
mod collab;
mod files;
mod projects;
mod tasks;

use schemars::{JsonSchema, generate::SchemaSettings};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use super::protocol::RpcError;
use crate::{AppError, AppResult, AppState, domain::Actor};

/// Per-request context handed to tools.
pub struct Ctx<'a> {
    pub state: &'a AppState,
    pub actor: &'a Actor,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDef {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
    pub annotations: Value,
}

/// Builds a tool definition whose input schema is derived from `T`.
pub fn tool<T: JsonSchema>(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    read_only: bool,
) -> ToolDef {
    let schema = SchemaSettings::draft2020_12()
        .with(|s| s.inline_subschemas = true)
        .into_generator()
        .into_root_schema_for::<T>();
    let mut input_schema = serde_json::to_value(schema).unwrap_or_else(|_| json!({}));
    if let Some(obj) = input_schema.as_object_mut() {
        obj.remove("$schema");
        obj.remove("title");
        obj.insert("type".into(), json!("object"));
        obj.entry("properties").or_insert_with(|| json!({}));
    }
    ToolDef {
        name,
        title,
        description,
        input_schema,
        annotations: json!({ "title": title, "readOnlyHint": read_only, "openWorldHint": false }),
    }
}

/// For tools without parameters.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct NoArgs {}

pub fn definitions() -> Vec<ToolDef> {
    let mut defs = Vec::new();
    defs.extend(account::definitions());
    defs.extend(projects::definitions());
    defs.extend(tasks::definitions());
    defs.extend(collab::definitions());
    defs.extend(files::definitions());
    defs
}

/// Handles `tools/call`. Business errors are returned as tool results with
/// `isError: true` so the model can read and react to them.
pub async fn call(ctx: &Ctx<'_>, params: &Value) -> Result<Value, RpcError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::invalid_params("tools/call requires a tool name"))?;
    let args = match params.get("arguments") {
        Some(Value::Null) | None => json!({}),
        Some(v) => v.clone(),
    };

    let outcome = match route(ctx, name, args).await {
        Some(outcome) => outcome,
        None => return Err(RpcError::invalid_params(format!("unknown tool: {name}"))),
    };
    Ok(match outcome {
        Ok(value) => json!({
            "content": [{ "type": "text", "text": render(&value) }],
            "isError": false,
        }),
        Err(err) => {
            if let AppError::Internal(e) = &err {
                tracing::error!(tool = name, error = ?e, "tool failed");
            }
            json!({
                "content": [{ "type": "text", "text": format!("Error ({}): {err}", err.code()) }],
                "isError": true,
            })
        }
    })
}

async fn route(ctx: &Ctx<'_>, name: &str, args: Value) -> Option<AppResult<Value>> {
    if let Some(r) = account::call(ctx, name, &args).await {
        return Some(r);
    }
    if let Some(r) = projects::call(ctx, name, &args).await {
        return Some(r);
    }
    if let Some(r) = tasks::call(ctx, name, &args).await {
        return Some(r);
    }
    if let Some(r) = collab::call(ctx, name, &args).await {
        return Some(r);
    }
    files::call(ctx, name, &args).await
}

/// Deserializes tool arguments, producing an error message the model can fix.
pub fn parse<T: DeserializeOwned>(args: &Value) -> AppResult<T> {
    serde_json::from_value(args.clone()).map_err(|e| AppError::bad_request(format!("invalid arguments: {e}")))
}

pub fn to_value<T: Serialize>(v: T) -> AppResult<Value> {
    serde_json::to_value(v).map_err(|e| AppError::Internal(e.into()))
}

fn render(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

/// Shortens long Markdown fields in list results to keep the model's context small.
pub fn truncate_field(items: &mut Value, field: &str, max_chars: usize) {
    if let Some(list) = items.as_array_mut() {
        for item in list {
            if let Some(Value::String(s)) = item.get_mut(field)
                && s.chars().count() > max_chars
            {
                *s = format!(
                    "{}… (truncated; fetch the item for full text)",
                    s.chars().take(max_chars).collect::<String>()
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_an_object_schema_and_unique_name() {
        let defs = definitions();
        let mut names: Vec<_> = defs.iter().map(|d| d.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), defs.len(), "duplicate tool names");
        for d in &defs {
            assert_eq!(d.input_schema["type"], "object", "{} schema", d.name);
            assert!(
                !d.input_schema.to_string().contains("$ref"),
                "{} schema must be inlined",
                d.name
            );
        }
    }

    #[test]
    fn truncation() {
        let mut v = json!([{ "description": "abcdef" }, { "description": "ab" }]);
        truncate_field(&mut v, "description", 3);
        assert!(v[0]["description"].as_str().unwrap().starts_with("abc…"));
        assert_eq!(v[1]["description"], "ab");
    }
}

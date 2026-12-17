//! Shared strict JSON-RPC parameter extraction helpers for read-only and mutating MCP tools.

use serde_json::{Map, Value, json};

use crate::protocol::error_code;

/// JSON Schema property shared by every tool requiring an explicit workspace `root` (S6).
pub fn root_prop() -> Value {
    json!({
        "type": "string",
        "minLength": 1,
        "description": "Path to the target git repository root."
    })
}

/// Rejects any argument key not listed in `allowed` with JSON-RPC `-32602` (`INVALID_PARAMS`).
pub fn reject_unknown_keys(tool: &str, args: &Map<String, Value>, allowed: &[&str]) -> Result<(), (i64, String)> {
    for key in args.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err((
                error_code::INVALID_PARAMS,
                format!("unexpected parameter '{key}' for tool '{tool}'"),
            ));
        }
    }
    Ok(())
}

/// Extracts a required non-empty string parameter.
pub fn require_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str, (i64, String)> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            (
                error_code::INVALID_PARAMS,
                format!("missing or empty string parameter '{key}'"),
            )
        })
}

/// Extracts an optional string parameter.
pub fn optional_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, (i64, String)> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_str())),
        Some(_) => Err((
            error_code::INVALID_PARAMS,
            format!("parameter '{key}' must be a string"),
        )),
    }
}

/// Extracts an optional string parameter constrained to `allowed`.
pub fn optional_enum<'a>(
    args: &'a Map<String, Value>,
    key: &str,
    allowed: &[&str],
) -> Result<Option<&'a str>, (i64, String)> {
    let Some(value) = optional_str(args, key)? else {
        return Ok(None);
    };
    if allowed.contains(&value) {
        Ok(Some(value))
    } else {
        Err((
            error_code::INVALID_PARAMS,
            format!("parameter '{key}' must be one of {allowed:?}, got '{value}'"),
        ))
    }
}

/// Extracts an optional boolean parameter (defaults to `false` when omitted or null).
pub fn optional_bool(args: &Map<String, Value>, key: &str) -> Result<bool, (i64, String)> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(_) => Err((
            error_code::INVALID_PARAMS,
            format!("parameter '{key}' must be a boolean"),
        )),
    }
}

/// Extracts an optional array-of-strings parameter (defaults to empty when omitted or null).
pub fn optional_str_array(args: &Map<String, Value>, key: &str) -> Result<Vec<String>, (i64, String)> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str().map(str::to_string).ok_or_else(|| {
                    (
                        error_code::INVALID_PARAMS,
                        format!("every entry in '{key}' must be a string"),
                    )
                })
            })
            .collect(),
        Some(_) => Err((
            error_code::INVALID_PARAMS,
            format!("parameter '{key}' must be an array of strings"),
        )),
    }
}

//! Lenient look-ups: a missing or odd value is an empty one, as files can come from other versions.
use serde_json::Value;
pub fn str<'a>(v: &'a Value, key: &str) -> &'a str { v.get(key).and_then(Value::as_str).unwrap_or("") }
pub fn num(v: &Value, key: &str) -> f64 { v.get(key).and_then(Value::as_f64).unwrap_or(0.0) }
pub fn flag(v: &Value, key: &str) -> bool { v.get(key).and_then(Value::as_bool).unwrap_or(false) }
pub fn items<'a>(v: &'a Value, key: &str) -> &'a [Value] { v.get(key).and_then(Value::as_array).map_or(&[], |a| a) }

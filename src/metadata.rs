//! Open plugin settings and extension fields only. Operation records never use this codec.
use super::bindings::{Metadata, Node};
use serde_json::Value;
#[path = "decode.rs"]
mod reader;
pub use reader::deserialize;

pub fn encode(value: Value) -> Result<Metadata, String> {
    encode_ref(&value)
}

/// Lower borrowed configuration into the owned WIT representation once.
pub fn encode_ref(value: &Value) -> Result<Metadata, String> {
    fn push(value: &Value, out: &mut Metadata, depth: usize) -> Result<(), String> {
        if depth > 128 {
            return Err("metadata nesting exceeds 128".into());
        }
        let node = match value {
            Value::Null => Node::NullValue,
            Value::Bool(v) => Node::Boolean(*v),
            Value::Number(v) => {
                if let Some(n) = v.as_u64() {
                    Node::Unsigned(n)
                } else if let Some(n) = v.as_i64() {
                    Node::Signed(n)
                } else {
                    Node::Real(v.as_f64().ok_or("invalid number")?)
                }
            }
            Value::String(s) => Node::Text(s.clone()),
            Value::Array(values) => {
                out.push(Node::Array(
                    values.len().try_into().map_err(|_| "array too long")?,
                ));
                for v in values {
                    push(v, out, depth + 1)?;
                }
                return Ok(());
            }
            Value::Object(values) => {
                out.push(Node::Object(values.keys().cloned().collect()));
                for v in values.values() {
                    push(v, out, depth + 1)?;
                }
                return Ok(());
            }
        };
        out.push(node);
        Ok(())
    }
    let mut out = vec![];
    push(value, &mut out, 0)?;
    Ok(out)
}

pub fn decode(nodes: Metadata) -> Result<Value, String> {
    deserialize(nodes)
}

#[cfg(test)]
#[path = "metadata_tests.rs"]
mod metadata_tests;

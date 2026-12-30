//! # Node order
//!
//! A metadata list stores one value in depth-first order.
//! An array starts with its length. An object starts with its keys, followed
//! by one value per key in the same order.
use super::bindings::{Metadata, Node};
use serde_json::Value;
#[path = "decode.rs"]
mod reader;
pub use reader::deserialize;

/// Consumes a JSON value and returns its owned WIT nodes.
///
/// Use [`encode_ref`] to keep the original value.
///
/// # Errors
///
/// Returns the same depth, length and number errors as [`encode_ref`].
pub fn encode(value: Value) -> Result<Metadata, String> {
    encode_ref(&value)
}

/// Borrows a JSON value and copies its strings and keys into owned nodes.
///
/// Nonnegative integers use unsigned nodes, negative integers use signed
/// nodes, and floating-point values use real nodes.
///
/// # Errors
///
/// Returns a diagnostic if a node exceeds depth 128 (root at zero), an
/// array length exceeds `u32::MAX`, or a number has no supported representation.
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

/// Reconstructs one [`serde_json::Value`] from an owned WIT node list.
///
/// # Errors
///
/// Returns a diagnostic when [`deserialize`] rejects malformed or trailing
/// data, duplicate keys, nonfinite numbers or excessive nesting.
pub fn decode(nodes: Metadata) -> Result<Value, String> {
    deserialize(nodes)
}

#[cfg(test)]
#[path = "metadata_tests.rs"]
mod metadata_tests;

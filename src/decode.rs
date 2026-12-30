//! Deserialize a single prefix-encoded WIT value directly into its consumer.
//! The cursor is shared with nested visitors so no intermediate tree is needed.
use super::{Metadata, Node};
use serde::de::{
    DeserializeOwned, DeserializeSeed, Deserializer, Error as _, IntoDeserializer, MapAccess,
    SeqAccess, Visitor,
    value::{Error, MapAccessDeserializer},
};
use std::vec::IntoIter;

/// Decodes exactly one metadata value into an owned Serde type.
///
/// Pass the nodes from the corresponding WIT world in depth-first order.
/// A container's length or keys precede its children. The decoder moves
/// text and keys into the visitor and checks skipped fields for malformed
/// values. Structs require objects. An enum accepts a variant name or an
/// object with one variant key and its payload.
///
/// # Errors
///
/// Returns a diagnostic string for missing, trailing or unconsumed values,
/// duplicate keys, nonfinite numbers, a depth above 128 or a mismatch with
/// `T`. The root is at depth zero. Serde errors may include input values.
pub fn deserialize<T: DeserializeOwned>(nodes: Metadata) -> Result<T, String> {
    let mut nodes = nodes.into_iter();
    let value = T::deserialize(Cursor {
        nodes: &mut nodes,
        depth: 0,
    })
    .map_err(|e| e.to_string())?;
    if nodes.len() != 0 {
        return Err("trailing metadata values".into());
    }
    Ok(value)
}

struct Cursor<'a> {
    nodes: &'a mut IntoIter<Node>,
    depth: usize,
}

impl Cursor<'_> {
    fn next(&mut self) -> Result<Node, Error> {
        if self.depth > 128 {
            return Err(Error::custom("metadata nesting exceeds 128"));
        }
        self.nodes
            .next()
            .ok_or_else(|| Error::custom("missing metadata value"))
    }

    fn child(&mut self) -> Cursor<'_> {
        Cursor {
            nodes: self.nodes,
            depth: self.depth + 1,
        }
    }
}

impl<'de> Deserializer<'de> for Cursor<'_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(mut self, visitor: V) -> Result<V::Value, Error> {
        match self.next()? {
            Node::NullValue => visitor.visit_unit(),
            Node::Boolean(v) => visitor.visit_bool(v),
            Node::Unsigned(v) => visitor.visit_u64(v),
            Node::Signed(v) => visitor.visit_i64(v),
            Node::Real(v) if v.is_finite() => visitor.visit_f64(v),
            Node::Real(_) => Err(Error::custom("nonfinite metadata")),
            Node::Text(v) => visitor.visit_string(v),
            Node::Array(len) => {
                if len as usize > self.nodes.len() {
                    return Err(Error::custom("incomplete metadata array"));
                }
                let mut array = Array {
                    cursor: self,
                    remaining: len,
                };
                let result = visitor.visit_seq(&mut array)?;
                if array.remaining != 0 {
                    return Err(Error::custom("unconsumed metadata array"));
                }
                Ok(result)
            }
            Node::Object(keys) => {
                let mut object = Object::new(self, keys)?;
                let result = visitor.visit_map(&mut object)?;
                if object.keys.len() != 0 || object.pending {
                    return Err(Error::custom("unconsumed metadata object"));
                }
                Ok(result)
            }
        }
    }

    fn deserialize_option<V: Visitor<'de>>(mut self, visitor: V) -> Result<V::Value, Error> {
        if matches!(self.nodes.as_slice().first(), Some(Node::NullValue)) {
            self.next()?;
            visitor.visit_none()
        } else {
            visitor.visit_some(self)
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        if !matches!(self.nodes.as_slice().first(), Some(Node::Object(_))) {
            return Err(Error::custom("metadata object required"));
        }
        self.deserialize_any(visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        mut self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        match self.next()? {
            Node::Text(s) => visitor.visit_enum(s.into_deserializer()),
            Node::Object(keys) if keys.len() == 1 => {
                visitor.visit_enum(MapAccessDeserializer::new(Object::new(self, keys)?))
            }
            _ => Err(Error::custom("invalid metadata enum")),
        }
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes
        byte_buf unit unit_struct seq tuple tuple_struct map identifier ignored_any
    }
}

struct Array<'a> {
    cursor: Cursor<'a>,
    remaining: u32,
}

impl<'de> SeqAccess<'de> for Array<'_> {
    type Error = Error;
    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Error> {
        if self.remaining == 0 {
            return Ok(None);
        }
        self.remaining -= 1;
        seed.deserialize(self.cursor.child()).map(Some)
    }
}

struct Object<'a> {
    cursor: Cursor<'a>,
    keys: IntoIter<String>,
    pending: bool,
}

impl<'a> Object<'a> {
    fn new(cursor: Cursor<'a>, keys: Vec<String>) -> Result<Self, Error> {
        let mut seen = std::collections::BTreeSet::new();
        if keys.iter().any(|key| !seen.insert(key)) {
            return Err(Error::custom("duplicate metadata key"));
        }
        Ok(Self {
            cursor,
            keys: keys.into_iter(),
            pending: false,
        })
    }
}

impl<'de> MapAccess<'de> for Object<'_> {
    type Error = Error;
    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Error> {
        if self.pending {
            return Err(Error::custom("missing metadata value"));
        }
        let Some(key) = self.keys.next() else {
            return Ok(None);
        };
        self.pending = true;
        seed.deserialize(key.into_deserializer()).map(Some)
    }
    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        if !self.pending {
            return Err(Error::custom("missing metadata key"));
        }
        self.pending = false;
        seed.deserialize(self.cursor.child())
    }
}

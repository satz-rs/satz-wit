use super::bindings::diagram::{Metadata, Node};
#[path = "decode.rs"]
mod reader;
pub use reader::deserialize;

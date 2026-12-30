//! Build WebAssembly plugins for the Satz static site generator.
//!
//! A plugin declares the operations it provides. For each call, Satz passes
//! typed input and any settings and resources granted to that operation.
//! The guest returns a reply or a problem. The WIT contract in `plugin.wit`
//! defines these types and evolves independently of the crate version.
//!
//! # Cargo features
//!
//! - `bindings` (default) provides the generated Rust types, guest traits,
//!   export macros and metadata codec for the Wasm module.
//! - `build` provides native helpers for a Cargo build script. Enable it
//!   under `[build-dependencies]` with `default-features = false`.
//!
//! Enable both features to browse the complete API. With both disabled
//! this crate exports no items.
//!
#![cfg_attr(
    feature = "bindings",
    doc = "Start with the document guest in [`exports!`] and decode its configuration with [`settings`]."
)]
#![cfg_attr(
    feature = "build",
    doc = "In `build.rs`, declare the matching operations with [`build::Plugin`]."
)]
#![cfg_attr(
    feature = "bindings",
    expect(
        clippy::duplicate_mod,
        reason = "The same decoder specializes to two distinct generated WIT node types"
    )
)]
#[cfg(feature = "build")]
pub mod build;
#[cfg(feature = "build")]
pub mod sources;

/// Rust types and guest traits generated from the Satz WIT worlds.
///
/// Most operations share [`bindings::Guest`]. The layout, styles,
/// components, diagram and incremental indexing worlds have their own
/// traits and request types in the corresponding submodules.
#[cfg(feature = "bindings")]
#[allow(clippy::all)]
pub mod bindings;
#[cfg(feature = "bindings")]
mod guest;

/// Convert plugin settings and extension fields between JSON and WIT metadata.
///
/// Use [`crate::settings`] to read the host's settings grant with diagnostics
/// safe to return to the host. For other [`bindings::Metadata`] fields, use
/// [`metadata::deserialize`] for typed values and [`metadata::decode`] for JSON.
///
/// # Examples
///
/// ```
/// use satz_wit::{bindings::Node, metadata};
/// use serde_json::json;
///
/// let value = json!({"tags": ["rust", "wasm"]});
/// let nodes = metadata::encode_ref(&value)?;
/// assert!(matches!(nodes.as_slice(), [
///     Node::Object(_), Node::Array(2), Node::Text(_), Node::Text(_)
/// ]));
/// assert_eq!(metadata::decode(nodes)?, value);
/// assert!(metadata::decode(vec![Node::Array(1)]).is_err());
/// # Ok::<(), String>(())
/// ```
#[cfg(feature = "bindings")]
pub mod metadata;
#[cfg(feature = "bindings")]
pub use guest::{PluginError, settings};

/// Decode settings from the dedicated diagram world.
///
/// Use [`diagram::deserialize`] with [`bindings::diagram::Metadata`].
/// The general plugin world uses [`metadata::deserialize`] instead.
#[cfg(feature = "bindings")]
pub mod diagram;

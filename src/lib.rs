//! Rust guest bindings for the Satz plugin world.
//! Native build scripts can enable `build` without compiling the guest ABI.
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

#[cfg(feature = "bindings")]
#[allow(clippy::all)]
pub mod bindings;
#[cfg(feature = "bindings")]
mod guest;
#[cfg(feature = "bindings")]
pub mod metadata;
#[cfg(feature = "bindings")]
pub use guest::{PluginError, settings};

/// Decode only the settings granted to a typed diagram guest.
#[cfg(feature = "bindings")]
pub mod diagram;

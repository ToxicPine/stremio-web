#![allow(deprecated)]
#![allow(clippy::all)]

pub use stremio_core_contract as contract;

#[cfg(any(feature = "wasm", feature = "native"))]
pub mod model;
#[cfg(any(feature = "wasm", feature = "native"))]
mod runtime;

#[cfg(all(feature = "wasm", feature = "env"))]
mod bindings;
#[cfg(any(feature = "wasm", feature = "native"))]
pub mod env;
#[cfg(any(feature = "wasm", feature = "native"))]
pub mod event;

#[cfg(feature = "native")]
mod native;
#[cfg(feature = "native")]
pub use native::*;
#[cfg(feature = "native")]
uniffi::setup_scaffolding!();

#[cfg(all(feature = "wasm", feature = "env"))]
pub use bindings::*;

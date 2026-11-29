mod core_model;
mod deep_links;
pub mod serialize;

pub use core_model::*;
pub use deep_links::DeepLinksExt;

/// Serializes a model into a platform-specific representation.
pub trait SerializeModel<Out> {
    type Error;

    fn serialize_model(&self) -> Result<Out, Self::Error>;
}

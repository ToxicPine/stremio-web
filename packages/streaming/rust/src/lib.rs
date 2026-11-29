#[cfg(feature = "service")]
pub mod engine;
#[cfg(feature = "service")]
pub mod http;
#[cfg(feature = "service")]
pub use http::StreamingService;

#[cfg(all(feature = "service", target_os = "android"))]
#[path = "../../platform/android/tls.rs"]
mod android_tls;

#[cfg(feature = "media")]
mod media;
#[cfg(feature = "media")]
pub use media::*;
#[cfg(feature = "media")]
uniffi::setup_scaffolding!();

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

#[cfg(all(test, feature = "native"))]
mod streaming_tests {
    #[test]
    fn request_header_proxy_preserves_a_streaming_mount_prefix() {
        let stream: stremio_core::types::resource::Stream = serde_json::from_value(
            serde_json::json!({
                "url": "https://media.example/video.mp4",
                "behaviorHints": { "proxyHeaders": { "request": {"Referer":"https://media.example"}, "response":{} } }
            }),
        ).unwrap();
        for base in [
            "https://app.example/streaming/",
            "https://app.example/streaming",
        ] {
            let base = url::Url::parse(base).unwrap();
            let converted = stream.convert(Some(&base)).unwrap();
            let value = serde_json::to_value(converted).unwrap();
            assert!(value["url"]
                .as_str()
                .unwrap()
                .starts_with("https://app.example/streaming/proxy/"));
        }
    }
}

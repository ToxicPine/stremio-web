use gloo_utils::format::JsValueSerdeExt;
use tracing::Level;
use tracing_wasm::WASMLayerConfigBuilder;
use wasm_bindgen::{prelude::wasm_bindgen, JsValue};

use crate::{contract::CoreRequest, runtime};

#[wasm_bindgen(typescript_custom_section)]
const CONTRACT: &str = r#"
import type { JsonValue, CoreRequest } from './contract';
export type { JsonValue, CoreOptions, CoreRequest } from './contract';
"#;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    let level = if cfg!(any(debug_assertions, feature = "log-trace")) {
        Level::TRACE
    } else {
        Level::ERROR
    };
    tracing_wasm::set_as_global_default_with_config(
        WASMLayerConfigBuilder::default()
            .set_max_level(level)
            .build(),
    );
}

#[wasm_bindgen]
pub async fn initialize_runtime(
    #[wasm_bindgen(unchecked_param_type = "(event: JsonValue) => void")] emit: js_sys::Function,
) -> Result<(), JsValue> {
    runtime::initialize_runtime(move |event| {
        let value = JsValue::from_serde(&event).expect("serialize event");
        if let Err(error) = emit.call1(&JsValue::NULL, &value) {
            tracing::error!(?error, "Core event listener failed");
        }
    })
    .await
    .map_err(|error| JsValue::from_serde(&error).expect("serialize error"))
}

#[wasm_bindgen(unchecked_return_type = "JsonValue")]
pub fn request(
    #[wasm_bindgen(unchecked_param_type = "CoreRequest")] request: JsValue,
) -> Result<JsValue, JsValue> {
    let request: CoreRequest = request
        .into_serde()
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    runtime::request(request)
        .map(|value| JsValue::from_serde(&value).expect("serialize result"))
        .map_err(|error| JsValue::from_serde(&error).expect("serialize error"))
}

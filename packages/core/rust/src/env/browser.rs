use std::{collections::HashMap, sync::RwLock, time::Duration};

use chrono::{offset::TimeZone, DateTime, Utc};
use futures::{future, Future, FutureExt, TryFutureExt};
use gloo_utils::format::JsValueSerdeExt;
use http::{Method, Request};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};

use tracing::trace;

use wasm_bindgen::{closure::Closure, prelude::wasm_bindgen, JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::WorkerGlobalScope;

use stremio_core::{
    models::{ctx::Ctx, streaming_server::StreamingServer},
    runtime::{Env, EnvError, EnvFuture, EnvFutureExt, TryEnvFuture},
    types::remote_config::ClientInfo,
};

use super::analytics;

const UNKNOWN_ERROR: &str = "Unknown Error";
const INSTALLATION_ID_STORAGE_KEY: &str = "installation_id";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["self"], js_name = app_version)]
    static APP_VERSION: String;
    #[wasm_bindgen(js_namespace = ["self"], js_name = shell_version)]
    static SHELL_VERSION: Option<String>;
    #[wasm_bindgen(js_namespace = ["self"], js_name = client_info)]
    static CLIENT_INFO: Option<String>;
    #[wasm_bindgen(catch, js_namespace = ["self"])]
    async fn get_location_hash() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_namespace = ["self"])]
    async fn local_storage_get_item(key: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_namespace = ["self"])]
    async fn local_storage_set_item(key: String, value: String) -> Result<(), JsValue>;
    #[wasm_bindgen(catch, js_namespace = ["self"])]
    async fn local_storage_remove_item(key: String) -> Result<(), JsValue>;
}

pub(super) static INSTALLATION_ID: Lazy<RwLock<Option<String>>> = Lazy::new(Default::default);

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HostClientInfo {
    platform: Option<String>,
    os: Option<String>,
    notification_templates: Option<Vec<String>>,
}

pub enum CoreEnv {}

impl CoreEnv {
    /// Restores storage and starts periodic analytics flushing.
    pub fn init() -> TryEnvFuture<()> {
        CoreEnv::migrate_storage_schema()
            .inspect(|migration_result| trace!("Migration result: {migration_result:?}",))
            .and_then(|_| CoreEnv::get_storage::<String>(INSTALLATION_ID_STORAGE_KEY))
            .inspect(|installation_id_result| trace!("Migration: {installation_id_result:?}"))
            .map_ok(|installation_id| {
                installation_id.or_else(|| Some(hex::encode(CoreEnv::random_buffer(10))))
            })
            .and_then(|installation_id| {
                *INSTALLATION_ID
                    .write()
                    .expect("installation id write failed") = installation_id;
                CoreEnv::set_storage(
                    INSTALLATION_ID_STORAGE_KEY,
                    Some(&*INSTALLATION_ID.read().expect("installation id read failed")),
                )
            })
            .inspect_ok(|_| {
                CoreEnv::set_interval(
                    || CoreEnv::exec_concurrent(CoreEnv::send_next_analytics_batch()),
                    Duration::from_secs(30),
                );
            })
            .boxed_local()
    }

    pub fn get_location_hash() -> EnvFuture<'static, String> {
        get_location_hash()
            .map(|location_hash| {
                location_hash
                    .ok()
                    .and_then(|location_hash| location_hash.as_string())
                    .unwrap_or_default()
            })
            .boxed_env()
    }
    /// Timeout: in milliseconds
    pub fn set_interval<F: FnMut() + 'static>(func: F, timeout: Duration) -> i32 {
        pub const DEFAULT_MILLISECONDS: i32 = 30 * 1000;

        let func = Closure::wrap(Box::new(func) as Box<dyn FnMut()>);
        let interval_id = global()
            .set_interval_with_callback_and_timeout_and_arguments_0(
                func.as_ref().unchecked_ref(),
                i32::try_from(timeout.as_millis()).unwrap_or(DEFAULT_MILLISECONDS),
            )
            .expect("set interval failed");
        func.forget();
        interval_id
    }

    #[allow(dead_code)]
    pub fn clear_interval(id: i32) {
        global().clear_interval_with_handle(id);
    }

    #[allow(dead_code)]
    pub fn clear_timeout(id: i32) {
        global().clear_timeout_with_handle(id);
    }

    pub fn random_buffer(len: usize) -> Vec<u8> {
        let mut buffer = vec![0u8; len];
        getrandom::getrandom(buffer.as_mut_slice()).expect("generate random buffer failed");
        buffer
    }
}

impl Env for CoreEnv {
    fn fetch<IN, OUT>(request: Request<IN>) -> TryEnvFuture<OUT>
    where
        IN: Serialize,
        for<'de> OUT: Deserialize<'de> + 'static,
    {
        let (parts, body) = request.into_parts();
        let url = parts.uri.to_string();
        let method = parts.method.as_str();
        let headers = {
            let mut headers = HashMap::new();
            for (key, value) in parts.headers.iter() {
                let key = key.as_str().to_owned();
                let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
                headers.entry(key).or_insert_with(Vec::new).push(value);
            }
            <JsValue as JsValueSerdeExt>::from_serde(&headers)
                .expect("CoreEnv::fetch: JsValue from Headers failed to be built")
        };

        let body = match serde_json::to_string(&body) {
            Ok(ref body) if body != "null" && parts.method != Method::GET => {
                let js_value = JsValue::from_str(body);
                Some(js_value)
            }
            _ => None,
        };
        let mut request_options = web_sys::RequestInit::new();
        request_options
            .method(method)
            .headers(&headers)
            .body(body.as_ref());

        let request = web_sys::Request::new_with_str_and_init(&url, &request_options)
            .expect("request builder failed");

        let promise = global().fetch_with_request(&request);
        async move {
            let js_fut = JsFuture::from(promise);
            let resp = js_fut.await.map_err(|error| {
                tracing::error!(
                    "{:?}\n Method: {} Url: {} {body_nobody}",
                    error
                        .clone()
                        .dyn_into::<js_sys::Error>()
                        .map(|error| String::from(error.message()))
                        .unwrap_or_else(|_err| {
                            tracing::error!("Failed to dyn_into Js Error, use '{UNKNOWN_ERROR}'");
                            UNKNOWN_ERROR.to_owned()
                        }),
                    parts.method,
                    url,
                    body_nobody = if Method::GET == parts.method {
                        "".to_owned()
                    } else {
                        let body_content = body
                            .map(|js_value| js_value.as_string().unwrap_or_default())
                            .unwrap_or_default();

                        if body_content.is_empty() {
                            "\nNo JSON body".to_owned()
                        } else {
                            format!("\nBody: {}", body_content)
                        }
                    }
                );
                EnvError::Fetch(
                    error
                        .dyn_into::<js_sys::Error>()
                        .map(|error| String::from(error.message()))
                        .unwrap_or_else(|_| UNKNOWN_ERROR.to_owned()),
                )
            })?;

            let resp = resp
                .dyn_into::<web_sys::Response>()
                .expect("CoreEnv::fetch: Response into web_sys::Response failed to be built");
            // status check and JSON extraction from response.
            let resp = if ![200, 201].contains(&resp.status()) {
                return Err(EnvError::Fetch(format!(
                    "Unexpected HTTP status code {}",
                    resp.status(),
                )));
            } else {
                // Response.json() to JSON::Stringify

                JsFuture::from(
                    resp.text()
                        .expect("CoreEnv::fetch: Response text failed to be retrieved"),
                )
                .map_err(|error| {
                    EnvError::Fetch(
                        error
                            .dyn_into::<js_sys::Error>()
                            .map(|error| String::from(error.message()))
                            .unwrap_or_else(|_| UNKNOWN_ERROR.to_owned()),
                    )
                })
                .await
                .and_then(|js_value| {
                    js_value.dyn_into::<js_sys::JsString>().map_err(|error| {
                        EnvError::Fetch(
                            error
                                .dyn_into::<js_sys::Error>()
                                .map(|error| String::from(error.message()))
                                .unwrap_or_else(|_| UNKNOWN_ERROR.to_owned()),
                        )
                    })
                })?
            };

            response_deserialize(resp)
        }
        .boxed_local()
    }

    fn get_storage<T>(key: &str) -> TryEnvFuture<Option<T>>
    where
        for<'de> T: Deserialize<'de> + 'static,
    {
        local_storage_get_item(key.to_owned())
            .map_err(|error| {
                EnvError::StorageReadError(
                    error
                        .dyn_into::<js_sys::Error>()
                        .map(|error| String::from(error.message()))
                        .unwrap_or_else(|_| UNKNOWN_ERROR.to_owned()),
                )
            })
            .and_then(|value| async move {
                value
                    .as_string()
                    .map(|value| serde_json::from_str(&value))
                    .transpose()
                    .map_err(EnvError::from)
            })
            .boxed_local()
    }

    fn set_storage<T: Serialize>(key: &str, value: Option<&T>) -> TryEnvFuture<()> {
        let key = key.to_owned();
        match value {
            Some(value) => future::ready(serde_json::to_string(value))
                .map_err(EnvError::from)
                .and_then(|value| {
                    local_storage_set_item(key, value).map_err(|error| {
                        EnvError::StorageWriteError(
                            error
                                .dyn_into::<js_sys::Error>()
                                .map(|error| String::from(error.message()))
                                .unwrap_or_else(|_| UNKNOWN_ERROR.to_owned()),
                        )
                    })
                })
                .boxed_local(),
            None => local_storage_remove_item(key)
                .map_err(|error| {
                    EnvError::StorageWriteError(
                        error
                            .dyn_into::<js_sys::Error>()
                            .map(|error| String::from(error.message()))
                            .unwrap_or_else(|_| UNKNOWN_ERROR.to_owned()),
                    )
                })
                .boxed_local(),
        }
    }

    fn exec_concurrent<F>(future: F)
    where
        F: Future<Output = ()> + 'static,
    {
        spawn_local(future)
    }

    fn exec_sequential<F>(future: F)
    where
        F: Future<Output = ()> + 'static,
    {
        spawn_local(future)
    }

    fn now() -> DateTime<Utc> {
        let msecs = js_sys::Date::now() as i64;
        let (secs, nsecs) = (msecs / 1000, msecs % 1000 * 1_000_000);
        Utc.timestamp_opt(secs, nsecs as u32)
            .single()
            .expect("Invalid timestamp")
    }

    fn flush_analytics() -> EnvFuture<'static, ()> {
        analytics::flush()
    }

    fn client_info() -> ClientInfo {
        let host = CLIENT_INFO
            .as_deref()
            .and_then(|client_info| serde_json::from_str::<HostClientInfo>(client_info).ok())
            .unwrap_or_default();
        let platform = if cfg!(feature = "theater") {
            "theater"
        } else {
            match host.platform.as_deref() {
                Some("web") => "web",
                Some("desktop") => "desktop",
                _ => "unknown",
            }
        };
        ClientInfo {
            platform: platform.to_owned(),
            os: host.os.map(|os| os.to_lowercase()),
            app_version: Some(app_version()),
            shell_version: shell_version(),
            installation_id: INSTALLATION_ID
                .read()
                .expect("installation id read failed")
                .to_owned(),
            notification_templates: match platform {
                "unknown" => vec![],
                _ => host.notification_templates.unwrap_or_default(),
            },
        }
    }

    fn analytics_context(
        ctx: &Ctx,
        streaming_server: &StreamingServer,
        path: &str,
    ) -> serde_json::Value {
        analytics::context(ctx, streaming_server, path)
    }

    #[cfg(debug_assertions)]
    fn log(message: String) {
        use tracing::info;

        info!("{message}");
        // web_sys::console::log_1();
    }
}

fn global() -> WorkerGlobalScope {
    js_sys::global()
        .dyn_into::<WorkerGlobalScope>()
        .expect("worker global scope is not available")
}

fn response_deserialize<OUT>(response: js_sys::JsString) -> Result<OUT, EnvError>
where
    for<'de> OUT: Deserialize<'de> + 'static,
{
    let response = Into::<String>::into(response);
    let mut deserializer = serde_json::Deserializer::from_str(response.as_str());

    // deserialize into the final OUT struct

    serde_path_to_error::deserialize::<_, OUT>(&mut deserializer)
        .map_err(|error| EnvError::Fetch(error.to_string()))
}

/// > One other difference is that the tests must be in the root of the crate,
/// > or within a pub mod. Putting them inside a private module will not work.
#[cfg(test)]
pub mod tests {
    wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

    use wasm_bindgen_test::wasm_bindgen_test;

    use stremio_core::{
        runtime::EnvError,
        types::{
            addon::ResourceResponse,
            api::{APIResult, CollectionResponse},
        },
    };

    use super::response_deserialize;

    #[wasm_bindgen_test]
    fn test_deserialization_path_error() {
        let json_string = serde_json::json!({
            "result": []
        })
        .to_string();
        let result = response_deserialize::<APIResult<Vec<String>>>(json_string.into());
        assert!(result.is_ok());

        // Bad ApiResult response, non-existing variant
        {
            let json_string = serde_json::json!({
                "unknown_variant": {"test": 1}
            })
            .to_string();
            let result = response_deserialize::<APIResult<CollectionResponse>>(json_string.into());

            assert_eq!(
                result.expect_err("Should be an error"),
                EnvError::Fetch("unknown variant `unknown_variant`, expected `error` or `result` at line 1 column 18".to_string()),
                "Message does not include the text 'unknown variant `unknown_variant`, expected `error` or `result` at line 1 column 18'"
            );
        }

        // Addon ResourceResponse error, bad variant values
        {
            let json_string = serde_json::json!({
                "metas": {"object_key": "value"}
            })
            .to_string();
            let result = response_deserialize::<ResourceResponse>(json_string.into());

            assert_eq!(
                result.expect_err("Should be an error"),
                EnvError::Fetch("invalid type: map, expected a sequence".to_string()),
                "Message does not include the text 'Cannot deserialize as ResourceResponse'"
            );
        }
    }
}

pub(super) fn app_version() -> String {
    APP_VERSION.to_owned()
}
pub(super) fn shell_version() -> Option<String> {
    SHELL_VERSION.to_owned()
}
pub(super) fn system_language() -> Option<String> {
    global()
        .navigator()
        .language()
        .map(|language| language.to_lowercase())
}
